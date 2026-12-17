use std::collections::HashMap;
use std::fs;
use std::path::Path;

use color_eyre::Result;

use crate::tools::SessionSource;

use super::config;

pub fn discover() -> Result<Vec<SessionSource>> {
    let Some(root) = config::root() else {
        return Ok(Vec::new());
    };
    discover_in(&root)
}

fn discover_in(root: &Path) -> Result<Vec<SessionSource>> {
    let mut sources = Vec::new();
    for app in config::ANTIGRAVITY_DIRS {
        let dir = root.join(app);
        let Ok(conversations) = fs::read_dir(dir.join(config::BRAIN_DIR)) else {
            continue;
        };
        let projects = workspace_paths(&dir.join(config::SUMMARIES)).unwrap_or_default();
        for entry in conversations.flatten() {
            let logs = entry.path().join(config::LOG_DIR);
            // Full, compact and chunked transcripts are copies of the same steps.
            if let Some(path) = config::TRANSCRIPTS
                .iter()
                .map(|name| logs.join(name))
                .find(|path| path.is_file())
            {
                let id = entry.file_name();
                let project = projects
                    .get(id.to_string_lossy().as_ref())
                    .map(String::as_str)
                    .unwrap_or(config::FALLBACK_PROJECT);
                sources.push(SessionSource::session(path, project, config::TOOL_ID));
            }
        }
    }
    let tmp = root.join(config::TMP_DIR);
    if tmp.is_dir() {
        discover_legacy(&tmp, &mut sources)?;
    }
    sources.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(sources)
}

// The summaries index is optional. Read only the workspace mapping, never
// the FTS body. A checkpointed WAL database can lack writable sidecars.
fn workspace_paths(path: &Path) -> rusqlite::Result<HashMap<String, String>> {
    use rusqlite::{Connection, OpenFlags};
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY;
    let conn = if path.with_extension("db-wal").exists() {
        Connection::open_with_flags(path, flags)?
    } else {
        let escaped = path
            .to_string_lossy()
            .replace('%', "%25")
            .replace('?', "%3F")
            .replace('#', "%23");
        Connection::open_with_flags(
            format!("file:{escaped}?immutable=1"),
            flags | OpenFlags::SQLITE_OPEN_URI,
        )?
    };
    let mut query = conn.prepare(config::WORKSPACES)?;
    let rows = query.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    Ok(rows
        .flatten()
        .filter_map(|(id, raw)| {
            let uris: Vec<String> = serde_json::from_str(&raw).ok()?;
            let local = uris
                .iter()
                .find_map(|uri| uri.strip_prefix("file://").filter(|p| p.starts_with('/')))?;
            let mut path = crate::tools::paths::percent_decode(local);
            if path.as_bytes().get(2) == Some(&b':') && path.as_bytes().get(3) == Some(&b'/') {
                path.remove(0);
            }
            Some((id, path))
        })
        .collect())
}

fn discover_legacy(root: &Path, sources: &mut Vec<SessionSource>) -> Result<()> {
    for project_entry in fs::read_dir(root)?.flatten() {
        let project_path = project_entry.path();
        if !project_path.is_dir() {
            continue;
        }
        let project = project_entry.file_name().to_string_lossy().to_string();
        let chats_dir = project_path.join(config::CHATS_DIR);
        let Ok(chat_entries) = fs::read_dir(chats_dir) else {
            continue;
        };

        for chat_entry in chat_entries.flatten() {
            let path = chat_entry.path();
            if !path.is_file() || !is_session_file(&path) {
                continue;
            }
            sources.push(SessionSource::session(
                path,
                project.clone(),
                config::TOOL_ID,
            ));
        }
    }
    Ok(())
}

fn is_session_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    name.starts_with(config::SESSION_PREFIX) && matches!(ext, config::JSON_EXT | config::JSONL_EXT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::{Path, PathBuf};

    #[test]
    fn discovers_gemini_chat_sessions() {
        let dir = TempDir::new();
        write_file(
            &dir.path().join("tmp/project-hash/chats/session-a.jsonl"),
            "{}\n",
        );
        write_file(
            &dir.path().join("tmp/project-hash/chats/session-b.json"),
            "{}\n",
        );
        write_file(
            &dir.path().join("tmp/project-hash/chats/notes.jsonl"),
            "{}\n",
        );
        write_file(
            &dir.path().join("tmp/project-hash/other/session-c.jsonl"),
            "{}\n",
        );

        let sources = discover_in(dir.path()).unwrap();

        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].project, "project-hash");
        assert!(sources[0].path.ends_with("session-a.jsonl"));
        assert!(sources[1].path.ends_with("session-b.json"));
        assert!(sources.iter().all(|source| source.tool == config::TOOL_ID));
    }

    #[test]
    fn antigravity_prefers_full_log_and_keeps_legacy_calls_distinct() {
        use crate::tools::{gemini::Gemini, TimestampQuality, TokenQuality, ToolAdapter};
        use std::collections::HashSet;
        let dir = TempDir::new();
        let app = dir.path().join("antigravity");
        let logs = app.join("brain/example/.system_generated/logs");
        let transcript = r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","created_at":"2026-12-12T01:02:01Z","content":"<USER_REQUEST>Run tests</USER_REQUEST><ADDITIONAL_METADATA>private</ADDITIONAL_METADATA>"}
{"step_index":1,"source":"MODEL","type":"GENERIC","content":"tool output"}
{"step_index":2,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-12T01:02:03Z","model":"gemini-4-neon-medium","input_tokens":20,"cache_read_tokens":200,"output_tokens":10,"content":"Done","thinking":"private","tool_calls":[{"name":"run_command","args":{"CommandLine":"cargo test"}},{"name":"read_file","args":{"Path":"lib.rs"}},{"name":"edit_file","args":{"Path":"main.rs"}}]}
{"step_index":3,"source":"MODEL","type":"PLANNER_RESPONSE","status":"RUNNING","model":"gemini-4-neon-medium","input_tokens":7}
bad line
"#;
        write_file(&logs.join("transcript.jsonl"), transcript);
        write_file(&logs.join("chunks/transcript/00000000.jsonl"), transcript);
        let compact = discover_in(dir.path()).unwrap();
        assert_eq!(compact.len(), 1);
        assert_eq!(compact[0].project, config::FALLBACK_PROJECT);
        let conn = rusqlite::Connection::open(app.join("conversation_summaries.db")).unwrap();
        conn.execute_batch(
            r#"CREATE TABLE conversation_summaries(conversation_id TEXT, workspace_uris TEXT);
            INSERT INTO conversation_summaries VALUES('example', '["file:///tmp/My%20Project"]');"#,
        )
        .unwrap();
        drop(conn);
        write_file(&logs.join("transcript_full.jsonl"), transcript);
        write_file(
            &dir.path().join("tmp/old/chats/session-1.json"),
            r#"{"sessionId":"example","messages":[{"id":"2","type":"gemini","model":"gemini-2.5-pro","tokens":{"input":20,"cached":10}}]}"#,
        );
        let sources = discover_in(dir.path()).unwrap();
        assert_eq!(sources.len(), 2);
        assert!(sources[0].path.ends_with("transcript_full.jsonl"));
        let mut seen = HashSet::new();
        let calls = Gemini.parse(&sources[0], &mut seen).unwrap();
        assert_eq!(calls.len(), 1);
        let call = &calls[0];
        assert_eq!(call.project, "/tmp/My Project");
        assert_eq!(call.session_id, "example");
        assert_eq!(call.input_tokens, 20);
        assert_eq!(call.cache_read_input_tokens, 200);
        assert_eq!(call.output_tokens, 10);
        assert_eq!(call.token_quality, TokenQuality::Exact);
        assert_eq!(call.timestamp_quality, TimestampQuality::Exact);
        assert_eq!(call.elapsed_ms, Some(2000));
        assert_eq!(call.transcript_user.as_deref(), Some("Run tests"));
        assert_eq!(call.transcript_assistant.as_deref(), Some("Done"));
        assert_eq!(call.tools, ["Bash", "Read", "Edit"]);
        assert_eq!(call.bash_commands, ["cargo test"]);
        assert_eq!(call.referenced_files, ["lib.rs"]);
        assert_eq!(call.edited_files, ["main.rs"]);
        assert!(call.cost_usd > 0.0);
        assert!(!crate::pricing::uses_fallback(
            call.tool,
            &call.model,
            call.timestamp
        ));
        assert!(Gemini.parse(&compact[0], &mut seen).unwrap().is_empty());
        let legacy = Gemini.parse(&sources[1], &mut seen).unwrap();
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].input_tokens, 10);
    }

    fn write_file(path: &Path, raw: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(raw.as_bytes()).unwrap();
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "tokenuse-gemini-discovery-{}",
                crate::tools::paths::test_run_id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
