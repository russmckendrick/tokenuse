//! Scrollback's search core: full-text queries over the archive's transcript
//! store. Every query opens its own read-only connection so callers on any
//! thread (TUI key handler, Tauri command, MCP server) never contend with the
//! sync writer's connection, and search never mutates the archive.

use color_eyre::Result;
use rusqlite::{params, types::Value as SqlValue, Connection, OpenFlags};
use serde::Serialize;

use crate::config::ConfigPaths;

/// Sessions returned when the caller does not ask for a specific limit.
pub const DEFAULT_SESSION_LIMIT: usize = 20;
/// Hard cap on sessions per query, bounding the number of excerpts returned.
pub const MAX_SESSION_LIMIT: usize = 50;
/// Best-ranked matching turns quoted per session.
pub const SNIPPETS_PER_SESSION: usize = 3;

/// Private-use sentinels wrapped around match terms by `snippet()`; surfaces
/// split on them to render native highlights (TUI spans, desktop `<mark>`).
const HIT_START: char = '\u{E000}';
const HIT_END: char = '\u{E001}';
/// Approximate tokens of context `snippet()` keeps around a match.
const SNIPPET_TOKENS: u32 = 12;
/// bm25 column weights: user prompts count double so prose outranks
/// assistant output (which skews toward code and tool chatter).
const BM25_WEIGHTS: &str = "2.0, 1.0";

#[derive(Debug, Clone, Default)]
pub struct SearchFilters {
    /// Exact match against the archived project identity.
    pub project: Option<String>,
    /// Tool id as archived, e.g. "claude-code".
    pub tool: Option<String>,
    /// Clamped to `1..=MAX_SESSION_LIMIT`; 0 means `DEFAULT_SESSION_LIMIT`.
    pub session_limit: usize,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct SearchResults {
    pub query: String,
    /// Matching sessions before the limit was applied.
    pub total_sessions: u64,
    pub sessions: Vec<SessionSearchResult>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SessionSearchResult {
    /// `"{tool}:{session_id}"` — the same key the session drill-downs use.
    pub key: String,
    pub session_id: String,
    pub tool: String,
    pub project: String,
    pub last_timestamp: Option<String>,
    pub cost_usd: f64,
    /// Display form of `cost_usd`; empty until `format_costs` runs with the
    /// caller's currency.
    pub cost: String,
    pub match_count: u64,
    /// True when every matching row is a migration-seeded 500-char prompt
    /// fallback (the session's source files vanished before full capture).
    pub prompt_only: bool,
    pub matches: Vec<SearchMatch>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SearchMatch {
    pub dedup_key: String,
    pub timestamp: Option<String>,
    pub role: SnippetRole,
    pub snippet: Vec<SnippetPart>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SnippetRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SnippetPart {
    pub text: String,
    pub hit: bool,
}

/// One occupied UTC quarter-hour, split by project so browsing and full-text
/// search can use the same project filter. No message text leaves SQLite.
#[derive(Debug, Serialize)]
pub struct TranscriptBucket {
    pub key: String,
    pub tool: String,
    pub project: String,
    pub label: String,
    pub last_timestamp: Option<String>,
    pub entries: u64,
    pub prompt_only: bool,
}

fn open_index(paths: &ConfigPaths) -> Result<Option<Connection>> {
    if !paths.archive_db_file.try_exists()? {
        return Ok(None);
    }
    let conn = Connection::open_with_flags(
        &paths.archive_db_file,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(transcripts_table_exists(&conn)?.then_some(conn))
}

/// Browse the whole searchable archive independently of dashboard filters.
pub fn transcript_index(paths: &ConfigPaths) -> Result<Vec<TranscriptBucket>> {
    use crate::ingest::projects::{project_identity, project_label_lookup, with_project_roots};

    let Some(conn) = open_index(paths)? else {
        return Ok(Vec::new());
    };
    // Archive timestamps are UTC. Quarter-hours preserve local hour boundaries
    // even for 30- and 45-minute offsets. The desktop localises each bucket,
    // avoiding a system timezone lookup per archived turn. Drop seconds before
    // parsing so sub-millisecond rounding cannot push a turn into the next hour.
    let mut stmt = conn.prepare(
        "SELECT tool, session_id, project, MAX(timestamp), COUNT(*), MIN(origin = 'prompt')
         FROM transcripts
         GROUP BY tool, session_id, project, unixepoch(substr(timestamp, 1, 16)) / 900
         ORDER BY MAX(timestamp) DESC, tool, session_id, project",
    )?;
    let mut buckets = stmt
        .query_map([], |row| {
            let tool: String = row.get(0)?;
            let session: String = row.get(1)?;
            Ok(TranscriptBucket {
                key: format!("{tool}:{session}"),
                tool,
                project: row.get(2)?,
                label: String::new(),
                last_timestamp: row.get(3)?,
                entries: row.get::<_, i64>(4)? as u64,
                prompt_only: row.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    with_project_roots(|| {
        let labels = project_label_lookup(buckets.iter().map(|b| &b.project));
        for bucket in &mut buckets {
            bucket.project = project_identity(&bucket.project);
            bucket.label = labels[&bucket.project].clone();
        }
    });
    Ok(buckets)
}

/// Search the transcript index. Returns empty results (never an error) when
/// the archive or its transcript tables do not exist yet, or when the query
/// contains no searchable tokens.
pub fn search_transcripts(
    paths: &ConfigPaths,
    query: &str,
    filters: &SearchFilters,
) -> Result<SearchResults> {
    let empty = || SearchResults {
        query: query.to_string(),
        ..SearchResults::default()
    };
    let Some(match_expr) = fts_query(query) else {
        return Ok(empty());
    };
    let Some(conn) = open_index(paths)? else {
        return Ok(empty());
    };

    let limit = match filters.session_limit {
        0 => DEFAULT_SESSION_LIMIT,
        n => n.min(MAX_SESSION_LIMIT),
    };

    // The project filter arrives as a project identity (the drill-down
    // grouping key); the archive stores raw per-call project strings, so
    // expand the identity into every raw form it groups.
    let project_variants = match &filters.project {
        None => None,
        Some(filter) => Some(matching_projects(&conn, filter)?),
    };
    if matches!(&project_variants, Some(variants) if variants.is_empty()) {
        return Ok(empty());
    }

    let mut filter_sql = String::new();
    let mut bindings = vec![SqlValue::Text(match_expr)];
    if let Some(tool) = &filters.tool {
        filter_sql.push_str(" AND t.tool = ?");
        bindings.push(SqlValue::Text(tool.clone()));
    }
    if let Some(variants) = project_variants {
        let placeholders = vec!["?"; variants.len()].join(", ");
        filter_sql.push_str(&format!(" AND t.project IN ({placeholders})"));
        bindings.extend(variants.into_iter().map(SqlValue::Text));
    }
    bindings.push(SqlValue::Integer(limit as i64));

    // Drive both passes from FTS. CROSS JOIN fixes the loop order and unary
    // + disqualifies the second rowid equality as an FTS index constraint.
    // Otherwise SQLite can restart a prefix search for each transcript in
    // the project or session. Materialize scores before grouping (bm25 needs
    // the FTS cursor), then call snippet only for the selected turns.
    let mut stmt = conn.prepare(&format!(
        "
        WITH scored AS MATERIALIZED (
            SELECT t.id, t.tool, t.session_id, t.timestamp, t.origin,
                   bm25(transcripts_fts, {BM25_WEIGHTS}) AS score
            FROM transcripts_fts
            CROSS JOIN transcripts t ON t.id = transcripts_fts.rowid
            WHERE transcripts_fts MATCH ?1{filter_sql}
        ), sessions AS MATERIALIZED (
            SELECT tool, session_id, MAX(timestamp) AS last_ts,
                   COUNT(*) AS match_count, MIN(score) AS best_rank,
                   MIN(origin = 'prompt') AS prompt_only, COUNT(*) OVER () AS total
            FROM scored
            GROUP BY tool, session_id
            ORDER BY best_rank, last_ts DESC, tool, session_id
            LIMIT ?
        ), selected AS MATERIALIZED (
            SELECT h.id, s.*, ROW_NUMBER() OVER (
                PARTITION BY h.tool, h.session_id ORDER BY h.score, h.id
            ) AS position
            FROM scored h JOIN sessions s USING (tool, session_id)
        )
        SELECT s.tool, s.session_id, t.project, s.last_ts, s.match_count, s.prompt_only,
               s.total, s.position, t.dedup_key, t.timestamp,
               snippet(transcripts_fts, 0, '{HIT_START}', '{HIT_END}', '…', {SNIPPET_TOKENS}) AS user_snip,
               snippet(transcripts_fts, 1, '{HIT_START}', '{HIT_END}', '…', {SNIPPET_TOKENS}) AS assistant_snip
        FROM transcripts_fts
        CROSS JOIN selected s ON s.id = +transcripts_fts.rowid
        CROSS JOIN transcripts t ON t.id = s.id
        WHERE transcripts_fts MATCH ?1 AND s.position <= {SNIPPETS_PER_SESSION}
        ORDER BY s.best_rank, s.last_ts DESC, s.tool, s.session_id, s.position
        "
    ))?;
    let mut costs = conn.prepare(
        "SELECT COALESCE(SUM(cost_usd), 0) FROM calls WHERE tool = ?1 AND session_id = ?2",
    )?;
    let mut total_sessions = 0;
    let mut sessions = Vec::new();
    let mut rows = stmt.query(rusqlite::params_from_iter(bindings))?;
    while let Some(row) = rows.next()? {
        if row.get::<_, i64>("position")? == 1 {
            let tool: String = row.get("tool")?;
            let session_id: String = row.get("session_id")?;
            let cost_usd = costs.query_row(params![tool, session_id], |row| row.get(0))?;
            total_sessions = row.get::<_, i64>("total")? as u64;
            sessions.push(SessionSearchResult {
                key: format!("{tool}:{session_id}"),
                session_id,
                tool,
                project: row.get("project")?,
                last_timestamp: row.get("last_ts")?,
                cost_usd,
                cost: String::new(),
                match_count: row.get::<_, i64>("match_count")? as u64,
                prompt_only: row.get("prompt_only")?,
                matches: Vec::with_capacity(SNIPPETS_PER_SESSION),
            });
        }
        let user: String = row.get("user_snip")?;
        // Prefer the user's words when both columns match.
        let (role, raw) = if user.contains(HIT_START) {
            (SnippetRole::User, user)
        } else {
            (SnippetRole::Assistant, row.get("assistant_snip")?)
        };
        let session = sessions
            .last_mut()
            .expect("each group starts at position one");
        session.matches.push(SearchMatch {
            dedup_key: row.get("dedup_key")?,
            timestamp: row.get("timestamp")?,
            role,
            snippet: snippet_parts(&raw),
        });
    }

    Ok(SearchResults {
        query: query.to_string(),
        total_sessions,
        sessions,
    })
}

/// Raw archived project strings matched by a filter given as either a
/// project identity (drill-down grouping key) or an exact raw value.
fn matching_projects(conn: &Connection, filter: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT DISTINCT project FROM transcripts")?;
    let rows: Vec<String> = stmt
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter(|raw| raw == filter || crate::ingest::projects::project_identity(raw) == filter)
        .collect())
}

fn transcripts_table_exists(conn: &Connection) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'transcripts_fts'",
        [],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// Split `snippet()` output on the sentinel pair into renderable spans.
fn snippet_parts(raw: &str) -> Vec<SnippetPart> {
    let mut parts = Vec::new();
    let mut rest = raw;
    loop {
        let Some(hit_at) = rest.find(HIT_START) else {
            if !rest.is_empty() {
                parts.push(SnippetPart {
                    text: rest.to_string(),
                    hit: false,
                });
            }
            break;
        };
        if hit_at > 0 {
            parts.push(SnippetPart {
                text: rest[..hit_at].to_string(),
                hit: false,
            });
        }
        rest = &rest[hit_at + HIT_START.len_utf8()..];
        let Some(end_at) = rest.find(HIT_END) else {
            // Unbalanced sentinel (should not happen): keep the tail visible.
            if !rest.is_empty() {
                parts.push(SnippetPart {
                    text: rest.to_string(),
                    hit: false,
                });
            }
            break;
        };
        parts.push(SnippetPart {
            text: rest[..end_at].to_string(),
            hit: true,
        });
        rest = &rest[end_at + HIT_END.len_utf8()..];
    }
    parts
}

/// Plain-text form of a snippet for surfaces without highlighting (MCP).
pub fn snippet_text(snippet: &[SnippetPart]) -> String {
    snippet.iter().map(|part| part.text.as_str()).collect()
}

impl SearchResults {
    /// Fill each session's display `cost` in the caller's currency.
    pub fn format_costs(&mut self, formatter: &crate::currency::CurrencyFormatter) {
        for session in &mut self.sessions {
            session.cost = formatter.format_money(session.cost_usd);
        }
    }
}

/// Turn raw user input into a safe FTS5 MATCH expression: every
/// whitespace-separated token becomes a quoted phrase (neutralising MATCH
/// operators like `-`, `OR`, `NEAR(`), the final token matches by prefix, and
/// tokens are ANDed. `None` when nothing searchable remains.
fn fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|token| token.replace('"', "\"\""))
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty() {
        return None;
    }
    // A token that was only quote characters doubles into quote pairs that
    // FTS5 reads as an empty phrase; drop those too.
    let tokens: Vec<&String> = tokens
        .iter()
        .filter(|token| token.chars().any(|c| c != '"'))
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let last = tokens.len() - 1;
    Some(
        tokens
            .iter()
            .enumerate()
            .map(|(idx, token)| {
                if idx == last {
                    format!("\"{token}\"*")
                } else {
                    format!("\"{token}\"")
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::Archive;
    use crate::ingest::Ingested;
    use crate::tools::ParsedCall;
    use chrono::{TimeZone, Utc};

    fn temp_paths(name: &str) -> ConfigPaths {
        let unique = format!(
            "tokenuse-search-test-{}-{}",
            name,
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        );
        ConfigPaths::new(std::env::temp_dir().join(unique))
    }

    fn call(
        tool: &'static str,
        session: &str,
        key: &str,
        user: &str,
        assistant: &str,
    ) -> ParsedCall {
        ParsedCall {
            tool,
            model: "test-model".into(),
            cost_usd: 0.5,
            timestamp: Some(Utc.with_ymd_and_hms(2026, 7, 17, 12, 0, 0).unwrap()),
            dedup_key: key.into(),
            user_message: crate::tools::jsonl::truncate_chars(user, 500).into(),
            session_id: session.into(),
            project: "/tmp/project-a".into(),
            transcript_user: Some(user.into()),
            transcript_assistant: Some(assistant.into()),
            ..ParsedCall::default()
        }
    }

    fn seeded_paths(name: &str) -> ConfigPaths {
        let paths = temp_paths(name);
        let mut archive = Archive::open(&paths).unwrap();
        let mut other_project = call(
            "codex",
            "sess-b",
            "b1",
            "teach me about lifetimes",
            "Lifetimes describe how long the references live.",
        );
        other_project.project = "/tmp/project-b".into();
        archive
            .insert_ingested(&Ingested {
                calls: vec![
                    call(
                        "claude-code",
                        "sess-a",
                        "a1",
                        "please fix the flaky retry test",
                        "The retry loop was missing a backoff cap; fixed.",
                    ),
                    call(
                        "claude-code",
                        "sess-a",
                        "a2",
                        "now add coverage for the backoff cap",
                        "Added a regression test for the backoff cap.",
                    ),
                    other_project,
                ],
                limits: Vec::new(),
            })
            .unwrap();
        paths
    }

    #[test]
    fn browsing_reports_indexed_rows_without_exposing_text() {
        let paths = seeded_paths("browse");
        let buckets = transcript_index(&paths).unwrap();
        assert_eq!(buckets.len(), 2);
        assert_eq!(buckets[0].key, "claude-code:sess-a");
        assert_eq!(buckets[0].label, "project-a");
        assert_eq!(buckets[0].entries, 2);
        assert!(!buckets[0].prompt_only);
        assert!(!serde_json::to_string(&buckets).unwrap().contains("backoff"));
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn browsing_preserves_quarter_hour_boundaries_and_undated_entries() {
        let paths = temp_paths("browse-offset");
        let mut archive = Archive::open(&paths).unwrap();
        let calls = [
            Some("2026-07-17T12:00:00Z"),
            Some("2026-07-17T12:14:59.999999Z"),
            Some("2026-07-17T12:15:00Z"),
            Some("2026-07-17T12:30:00Z"),
            Some("2026-07-17T12:45:00Z"),
            None,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, stamp)| {
            let mut turn = call("codex", "first", &format!("turn-{i}"), "example", "");
            turn.timestamp = stamp.map(|s| s.parse().unwrap());
            turn
        })
        .collect();
        archive
            .insert_ingested(&Ingested {
                calls,
                limits: vec![],
            })
            .unwrap();
        let buckets = transcript_index(&paths).unwrap();
        assert_eq!(
            buckets.iter().map(|b| b.entries).collect::<Vec<_>>(),
            [1, 1, 1, 2, 1]
        );
        assert_eq!(buckets[4].last_timestamp, None);
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn missing_archive_returns_empty_results() {
        let paths = temp_paths("missing");
        assert!(transcript_index(&paths).unwrap().is_empty());
        assert!(!paths.archive_db_file.exists());
        let results = search_transcripts(&paths, "anything", &SearchFilters::default()).unwrap();
        assert_eq!(
            results,
            SearchResults {
                query: "anything".into(),
                ..SearchResults::default()
            },
            "empty results still echo the submitted query"
        );
    }

    #[test]
    fn groups_matches_by_session_with_snippets() {
        let paths = seeded_paths("grouping");
        let results = search_transcripts(&paths, "backoff cap", &SearchFilters::default()).unwrap();
        assert_eq!(results.total_sessions, 1);
        assert_eq!(results.sessions.len(), 1);
        let session = &results.sessions[0];
        assert_eq!(session.key, "claude-code:sess-a");
        assert_eq!(session.match_count, 2);
        assert!(!session.prompt_only);
        assert!((session.cost_usd - 1.0).abs() < 1e-9, "sums both calls");
        assert!(!session.matches.is_empty());
        let hit_text: String = session.matches[0]
            .snippet
            .iter()
            .filter(|part| part.hit)
            .map(|part| part.text.as_str())
            .collect();
        assert!(hit_text.to_lowercase().contains("backoff"));
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn tool_and_project_filters_narrow_results() {
        let paths = seeded_paths("filters");
        let all = search_transcripts(&paths, "the", &SearchFilters::default()).unwrap();
        assert_eq!(all.total_sessions, 2);

        let codex_only = search_transcripts(
            &paths,
            "the",
            &SearchFilters {
                tool: Some("codex".into()),
                ..SearchFilters::default()
            },
        )
        .unwrap();
        assert_eq!(codex_only.total_sessions, 1);
        assert_eq!(codex_only.sessions[0].tool, "codex");

        let project_a = search_transcripts(
            &paths,
            "the",
            &SearchFilters {
                project: Some("/tmp/project-a".into()),
                ..SearchFilters::default()
            },
        )
        .unwrap();
        assert_eq!(project_a.total_sessions, 1);
        assert_eq!(project_a.sessions[0].project, "/tmp/project-a");
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn filtered_prefix_search_ranks_only_matching_turns_and_caps_excerpts_per_session() {
        let paths = temp_paths("scoped-prefix");
        let mut archive = Archive::open(&paths).unwrap();
        let root = paths.dir.join("example");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        let project = root.to_string_lossy().replace('\\', "/");
        let mut calls = Vec::new();
        for i in 0..25 {
            let session = format!("s{i:02}");
            for j in 0..6 {
                let key = format!("{session}-{j}");
                let mut turn = call("claude-code", &session, &key, "updates from delta?", "");
                turn.project = format!("{project}/subdirectory-{j}");
                calls.push(turn);
            }
            let mut excluded = call(
                "claude-code",
                &session,
                &format!("{session}-other"),
                "del",
                "",
            );
            excluded.project = "/tmp/unrelated".into();
            calls.push(excluded);
        }
        let mut other_tool = call("codex", "s00", "other-tool", "del", "");
        other_tool.project = format!("{project}/subdirectory-0");
        calls.push(other_tool);
        archive
            .insert_ingested(&Ingested {
                calls,
                limits: vec![],
            })
            .unwrap();

        // An exact raw path selects one turn per session, while the repository
        // root selects all six working directories and excludes the unrelated turn.
        let filters = SearchFilters {
            tool: Some("claude-code".into()),
            project: Some(format!("{project}/subdirectory-0")),
            session_limit: 0,
        };
        let narrow = search_transcripts(&paths, "DeL", &filters).unwrap();
        assert_eq!(narrow.total_sessions, 25);
        assert_eq!(narrow.sessions.len(), DEFAULT_SESSION_LIMIT);
        for session in &narrow.sessions {
            assert_eq!(session.tool, "claude-code");
            assert_eq!(session.match_count, 1);
            assert_eq!(session.matches.len(), 1);
            assert!(session.matches[0].dedup_key.ends_with("-0"));
            assert!(session.matches[0]
                .snippet
                .iter()
                .any(|part| part.hit && part.text == "delta"));
            assert_eq!(session.cost_usd, 3.5);
        }
        let broad = search_transcripts(
            &paths,
            "DeL",
            &SearchFilters {
                project: Some(project),
                ..filters
            },
        )
        .unwrap();
        assert_eq!(broad.total_sessions, 25);
        assert_eq!(broad.sessions.len(), DEFAULT_SESSION_LIMIT);
        for session in &broad.sessions {
            assert_eq!(session.match_count, 6);
            assert_eq!(session.matches.len(), SNIPPETS_PER_SESSION);
            assert!(session
                .matches
                .iter()
                .all(|m| m.dedup_key.starts_with(&session.session_id)));
            assert!(session
                .matches
                .iter()
                .all(|m| !m.dedup_key.ends_with("-other")));
        }
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn prefix_matching_covers_partial_final_token() {
        let paths = seeded_paths("prefix");
        let results = search_transcripts(&paths, "lifeti", &SearchFilters::default()).unwrap();
        assert_eq!(results.total_sessions, 1);
        assert_eq!(results.sessions[0].tool, "codex");
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn user_hits_outrank_and_label_the_snippet_role() {
        let paths = seeded_paths("roles");
        let results = search_transcripts(&paths, "flaky", &SearchFilters::default()).unwrap();
        assert_eq!(results.sessions[0].matches[0].role, SnippetRole::User);
        let results = search_transcripts(&paths, "regression", &SearchFilters::default()).unwrap();
        assert_eq!(results.sessions[0].matches[0].role, SnippetRole::Assistant);
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn session_limit_is_clamped_and_total_reported() {
        let paths = temp_paths("limit");
        let mut archive = Archive::open(&paths).unwrap();
        let calls = (0..5)
            .map(|i| {
                call(
                    "codex",
                    &format!("sess-{i}"),
                    &format!("k{i}"),
                    "shared needle phrase",
                    "reply",
                )
            })
            .collect();
        archive
            .insert_ingested(&Ingested {
                calls,
                limits: Vec::new(),
            })
            .unwrap();

        let limited = search_transcripts(
            &paths,
            "needle",
            &SearchFilters {
                session_limit: 2,
                ..SearchFilters::default()
            },
        )
        .unwrap();
        assert_eq!(limited.total_sessions, 5);
        assert_eq!(limited.sessions.len(), 2);
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn prompt_only_flags_migration_seeded_sessions() {
        let paths = temp_paths("prompt-only");
        let _archive = Archive::open(&paths).unwrap();
        Connection::open(&paths.archive_db_file)
            .unwrap()
            .execute(
                "INSERT INTO transcripts (tool, dedup_key, session_id, project, user_text, origin)
                 VALUES ('codex', 'old1', 'sess-old', '/tmp/project-a', 'ancient prompt words', 'prompt')",
                [],
            )
            .unwrap();
        let results = search_transcripts(&paths, "ancient", &SearchFilters::default()).unwrap();
        assert_eq!(results.total_sessions, 1);
        assert!(results.sessions[0].prompt_only);
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn fts_query_sanitises_operators_and_quotes() {
        assert_eq!(fts_query("hello"), Some("\"hello\"*".into()));
        assert_eq!(
            fts_query("hello world"),
            Some("\"hello\" \"world\"*".into())
        );
        assert_eq!(
            fts_query("he said \"do it\""),
            Some("\"he\" \"said\" \"\"\"do\" \"it\"\"\"*".into())
        );
        assert_eq!(fts_query("-flag"), Some("\"-flag\"*".into()));
        assert_eq!(fts_query("OR"), Some("\"OR\"*".into()));
        assert_eq!(fts_query("NEAR(x"), Some("\"NEAR(x\"*".into()));
        assert_eq!(fts_query("don't"), Some("\"don't\"*".into()));
        assert_eq!(fts_query("café"), Some("\"café\"*".into()));
        assert_eq!(fts_query("\""), None);
        assert_eq!(fts_query("   "), None);
        assert_eq!(fts_query(""), None);
    }

    #[test]
    fn hostile_queries_never_error() {
        let paths = seeded_paths("hostile");
        for query in [
            "he said \"do it\"",
            "-flag",
            "OR",
            "NEAR(x",
            "don't",
            "café",
            "\"",
            "a AND b OR c",
            "col:value",
            "*",
            "(((",
        ] {
            let result = search_transcripts(&paths, query, &SearchFilters::default());
            assert!(result.is_ok(), "query {query:?} must not error");
        }
        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn snippet_parts_split_on_sentinels() {
        let raw = format!("before {HIT_START}match{HIT_END} after");
        let parts = snippet_parts(&raw);
        assert_eq!(parts.len(), 3);
        assert!(!parts[0].hit);
        assert_eq!(parts[1].text, "match");
        assert!(parts[1].hit);
        assert_eq!(snippet_text(&parts), "before match after");
    }
}
