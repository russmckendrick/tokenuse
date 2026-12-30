use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use chrono::{DateTime, Datelike, Utc};
use color_eyre::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::pricing;
use crate::tools::{
    jsonl, AdapterParse, InteractionMode, ParsedCall, SessionSource, Speed, TimestampQuality,
    TokenQuality,
};

use super::config;

const MAX_LINE: usize = 8 * 1024 * 1024;
const PROBE_BYTES: u64 = 256;
const RECENT_RUNS: usize = 8;

/// Replay a short overlap from a run boundary so commits arriving after a
/// sync can enrich the earlier completion. No prompts, commands or tool
/// arguments need to be copied into the persistent cursor.
#[derive(Default, Deserialize, Serialize)]
struct Cursor {
    version: String,
    offset: u64,
    probe: u64,
    overlap: u64,
    workspace: String,
    model: String,
    stream: String,
}

#[derive(Default)]
struct Run {
    prompt: String,
    prompt_chars: u64,
    transcript: Option<String>,
    response: String,
}

#[derive(Default)]
struct Activity {
    tools: Vec<String>,
    bash: Vec<String>,
    refs: Vec<String>,
    last: u64,
}

impl Activity {
    fn extend(&mut self, calls: &[Value], end: u64) {
        for call in calls {
            let Some(name) = field(call, "name", 256) else {
                continue;
            };
            let name = normalize_tool(name);
            if name == "Bash" {
                if let Some(command) = tool_command(call.get("args")) {
                    self.bash.extend(jsonl::split_bash_commands(&command));
                }
            } else if name == "Read" {
                if let Some(path) = tool_path(call.get("args")) {
                    self.refs.push(path);
                }
            }
            self.tools.push(name);
            self.last = end;
        }
    }
}

fn safe_text(c: char) -> bool {
    !(c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

fn field<'a>(value: &'a Value, name: &str, limit: usize) -> Option<&'a str> {
    value
        .get(name)?
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= limit && s.chars().all(safe_text))
}

// Project grouping checks ancestors for .git. A transcript must not turn
// that lookup into a network share request or a path with thousands of parts.
fn workspace(record: &Value) -> Option<&str> {
    field(record, "workspace_root", 4096).filter(|s| {
        s.trim_start()
            .chars()
            .take_while(|c| matches!(c, '/' | '\\'))
            .count()
            < 2
            && s.split(['/', '\\']).count() <= 128
    })
}

fn open_log(path: &Path) -> Option<File> {
    let before = fs::symlink_metadata(path).ok()?;
    if !before.is_file() {
        return None;
    }
    let file = File::open(path).ok()?;
    let opened = file.metadata().ok()?;
    #[cfg(unix)]
    {
        // Reject a different file substituted between the check and open.
        use std::os::unix::fs::MetadataExt;
        if (before.dev(), before.ino()) != (opened.dev(), opened.ino()) {
            return None;
        }
    }
    opened.is_file().then_some(file)
}

/// Never read past the initial file size or advance over an incomplete
/// last record. Discard oversized lines without allocating the whole line.
fn read_records(
    file: &mut File,
    start: u64,
    end: u64,
    mut visit: impl FnMut(u64, u64, &Value) -> bool,
) -> Result<u64> {
    file.seek(SeekFrom::Start(start))?;
    let mut reader = BufReader::new(file.take(end - start));
    let mut offset = start;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let mut len = 0;
        loop {
            let bytes = reader.fill_buf()?;
            if bytes.is_empty() {
                return Ok(offset);
            }
            let newline = bytes.iter().position(|&c| c == b'\n');
            let count = newline.map_or(bytes.len(), |i| i + 1);
            len += count;
            if len <= MAX_LINE {
                buf.extend_from_slice(&bytes[..count]);
            }
            reader.consume(count);
            if newline.is_some() {
                break;
            }
        }
        let begin = offset;
        offset += len as u64;
        if len <= MAX_LINE {
            if let Ok(record) = serde_json::from_slice::<Value>(&buf) {
                if !visit(begin, offset, &record) {
                    return Ok(offset);
                }
            }
        }
    }
}

// A cheap rewrite check for append-only logs, never used for authentication.
fn probe(file: &mut File, offset: u64) -> Option<u64> {
    let take = offset.min(PROBE_BYTES);
    file.seek(SeekFrom::Start(offset - take)).ok()?;
    let mut buf = vec![0; take as usize];
    file.read_exact(&mut buf).ok()?;
    Some(
        buf.into_iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            }),
    )
}

pub fn parse_session(
    source: &SessionSource,
    seen: &mut HashSet<String>,
) -> Result<Vec<ParsedCall>> {
    Ok(parse_session_with_cursor(source, seen, None)?.calls)
}

pub fn parse_session_with_cursor(
    source: &SessionSource,
    seen: &mut HashSet<String>,
    prior: Option<&str>,
) -> Result<AdapterParse> {
    let Some(mut file) = open_log(&source.path) else {
        return Ok(AdapterParse::default());
    };
    let size = file.metadata()?.len();
    let mut cursor = prior
        .and_then(|s| serde_json::from_str::<Cursor>(s).ok())
        .filter(|c| {
            c.version == config::SOURCE_FINGERPRINT_VERSION
                && c.offset > 0
                && c.overlap <= c.offset
                && c.offset <= size
                && probe(&mut file, c.offset) == Some(c.probe)
        })
        .unwrap_or_default();
    let previous = cursor.offset;
    let mut starts = VecDeque::new();
    let mut runs = HashMap::<String, Run>::new();
    let mut activity = HashMap::<String, Activity>::new();
    let mut pending = Vec::new();
    let mut markers = HashSet::new();
    let mut commits = HashSet::new();
    let end = read_records(&mut file, cursor.overlap, size, |begin, end, record| {
        if cursor.stream.is_empty() {
            if let Some(id) = field(&record["stream"], "id", 512) {
                cursor.stream = id.into();
            }
        }
        let payload = &record["payload"];
        if payload["kind"] == "metadata" {
            let meta = &payload["record"];
            if let Some(root) = workspace(meta) {
                cursor.workspace = root.into();
            }
            if let Some(model) = field(meta, "model_id", 512) {
                cursor.model = model.into();
            }
            return true;
        }
        if payload["kind"] != "run" {
            return true;
        }
        let run_id = field(payload, "run_id", 512).unwrap_or("");
        let run = runs.entry(run_id.into()).or_default();
        let event = &payload["event"];
        let response = field(event, "response_id", 512);
        match event["kind"].as_str() {
            Some("started") => {
                starts.push_back(begin);
                if starts.len() > RECENT_RUNS {
                    starts.pop_front();
                }
                if let Some(prompt) = event["prompt"].as_str() {
                    let text: String = prompt
                        .chars()
                        .filter(|&c| safe_text(c) || matches!(c, '\n' | '\t'))
                        .collect();
                    run.prompt_chars = text.chars().count() as u64;
                    run.prompt = jsonl::truncate_chars(&text, 500);
                    run.transcript = Some(text);
                }
            }
            Some("model_response_created") => {
                run.response = response.unwrap_or("").into();
                if let Some(id) = response {
                    markers.insert(id.to_owned());
                }
            }
            Some("assistant_tool_calls_committed") => {
                if let (Some(id), Some(calls)) = (response, event["tool_calls"].as_array()) {
                    if let Some(key) = field(record, "id", 512) {
                        if !commits.insert(key.to_owned()) {
                            return true;
                        }
                    }
                    activity.entry(id.into()).or_default().extend(calls, end);
                }
            }
            Some("model_completed") => {
                if let Some(call) = completion(record, event, &cursor) {
                    // Bind now, before a later response can change the marker.
                    let id = response
                        .map(str::to_owned)
                        .unwrap_or_else(|| std::mem::take(&mut run.response));
                    pending.push((end, run_id.to_owned(), id, call));
                }
            }
            _ => {}
        }
        true
    })?;
    // An unusually late commit may refer to a response before the overlap.
    // Re-read once from the start before changing the shared dedup set.
    if cursor.overlap > 0
        && activity
            .iter()
            .any(|(id, a)| a.last > previous && !markers.contains(id))
    {
        return parse_session_with_cursor(source, seen, None);
    }
    if cursor.workspace.is_empty() {
        cursor.workspace = parent_workspace_root(source);
    }
    let project = if cursor.workspace.is_empty() {
        &source.project
    } else {
        &cursor.workspace
    };
    let mut calls = Vec::new();
    for (at, run, response, mut call) in pending {
        if at <= previous && activity.get(&response).is_none_or(|a| a.last <= previous) {
            if let Some(previous_run) = runs.get_mut(&run) {
                previous_run.transcript = None;
            }
            continue;
        }
        if !seen.insert(call.dedup_key.clone()) {
            continue;
        }
        if let Some(a) = activity.remove(&response) {
            call.tools = a.tools;
            call.bash_commands = a.bash;
            call.referenced_files = jsonl::dedup_files(a.refs);
        }
        if let Some(run) = runs.get_mut(&run).filter(|r| !r.prompt.is_empty()) {
            call.user_message = run.prompt.as_str().into();
            call.prompt_chars = Some(run.prompt_chars);
            // A multi-step run has a single prompt. Avoid multiplying large
            // transcript text by the number of model calls it generated.
            call.transcript_user = run.transcript.take();
        }
        call.project.clone_from(project);
        call.session_id = if cursor.stream.is_empty() {
            source
                .path
                .parent()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            cursor.stream.clone()
        };
        call.merge_activity = previous > 0;
        call.cost_usd = pricing::cost(&call.model, &call, Speed::Standard);
        calls.push(call);
    }
    cursor.version = config::SOURCE_FINGERPRINT_VERSION.into();
    cursor.offset = end;
    cursor.overlap = starts.front().copied().unwrap_or(0);
    Ok(AdapterParse {
        calls,
        cursor: probe(&mut file, end).and_then(|hash| {
            cursor.probe = hash;
            serde_json::to_string(&cursor).ok()
        }),
        resumed_files: usize::from(previous > 0),
    })
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Usage {
    input_tokens: u32,
    output_tokens: u32,
    cache_write_tokens: u32,
    cache_read_tokens: u32,
    reasoning_tokens: u32,
}

fn completion(record: &Value, event: &Value, cursor: &Cursor) -> Option<ParsedCall> {
    let usage = Usage::deserialize(event.get("usage")?).ok()?;
    if usage.input_tokens == 0
        && usage.output_tokens == 0
        && usage.cache_write_tokens == 0
        && usage.reasoning_tokens == 0
    {
        return None;
    }
    let model = field(event, "model", 512).unwrap_or(&cursor.model);
    if model.is_empty() {
        return None;
    }
    let dedup_key = if let Some(id) = field(record, "id", 512) {
        format!("{}:{id}", config::TOOL_ID)
    } else {
        if cursor.stream.is_empty() {
            return None;
        }
        format!(
            "{}:{}:{}",
            config::TOOL_ID,
            cursor.stream,
            record["sequence"].as_u64()?
        )
    };
    let timestamp = record["recorded_at"]
        .as_i64()
        .and_then(DateTime::<Utc>::from_timestamp_micros)
        // Absurd dates could otherwise expand All time charts by millions
        // of buckets. Preserve the usage as undated.
        .filter(|t| (1970..=9999).contains(&t.year()));
    Some(ParsedCall {
        tool: config::TOOL_ID,
        model: model.into(),
        input_tokens: usage
            .input_tokens
            .checked_sub(usage.cache_read_tokens)?
            .into(),
        output_tokens: usage.output_tokens.into(),
        cache_creation_input_tokens: usage.cache_write_tokens.into(),
        cache_read_input_tokens: usage.cache_read_tokens.into(),
        cached_input_tokens: usage.cache_read_tokens.into(),
        reasoning_tokens: usage.reasoning_tokens.into(),
        speed: Speed::Standard,
        timestamp,
        dedup_key,
        token_quality: TokenQuality::Exact,
        timestamp_quality: if timestamp.is_some() {
            TimestampQuality::Exact
        } else {
            TimestampQuality::Unknown
        },
        interaction_mode: InteractionMode::Unknown,
        ..ParsedCall::default()
    })
}

fn parent_workspace_root(source: &SessionSource) -> String {
    let Some(dir) = source.path.parent().and_then(Path::parent) else {
        return String::new();
    };
    if dir.file_name().and_then(|s| s.to_str()) != Some(config::SUBAGENT_DIR) {
        return String::new();
    }
    let Some(mut file) = dir
        .parent()
        .and_then(|p| open_log(&p.join(config::SESSION_FILE)))
    else {
        return String::new();
    };
    let size = file.metadata().map(|m| m.len()).unwrap_or_default();
    let mut root = String::new();
    let _ = read_records(&mut file, 0, size, |_, _, record| {
        let payload = &record["payload"];
        if payload["kind"] == "metadata" {
            if let Some(path) = workspace(&payload["record"]) {
                root = path.into();
                return false;
            }
        }
        true
    });
    root
}

fn normalize_tool(name: &str) -> String {
    match name {
        "bash" | "bash_input" => "Bash".to_string(),
        "read_file" => "Read".to_string(),
        "search" => "Grep".to_string(),
        "write_file" | "create_file" => "Write".to_string(),
        "edit_file" => "Edit".to_string(),
        other => other.to_string(),
    }
}

/// Tool args arrive either as a JSON-encoded string or as an object;
/// return the decoded object when possible.
fn tool_args_object(args: Option<&Value>) -> Option<Value> {
    let args = args?;
    if args.is_object() {
        return Some(args.clone());
    }
    let raw = args.as_str()?;
    serde_json::from_str::<Value>(raw).ok()
}

fn tool_command(args: Option<&Value>) -> Option<String> {
    tool_args_object(args)?
        .get("command")
        .and_then(|v| v.as_str())
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 16384
                && s.chars().all(|c| safe_text(c) || matches!(c, '\n' | '\t'))
        })
        .map(ToString::to_string)
}

fn tool_path(args: Option<&Value>) -> Option<String> {
    tool_args_object(args)?
        .get("path")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty() && s.len() <= 4096 && s.chars().all(safe_text))
        .map(ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source_for(path: &std::path::Path) -> SessionSource {
        SessionSource::session(path.to_path_buf(), "2026/11/12/abc123", config::TOOL_ID)
    }

    fn envelope(id: &str, sequence: u64, recorded_at: i64, payload: Value) -> String {
        serde_json::to_string(&serde_json::json!({
            "id": id,
            "sequence": sequence,
            "recorded_at": recorded_at,
            "payload_type": "runtime.session",
            "payload": payload,
            "stream": {"kind": "session", "id": "abc123"},
        }))
        .unwrap()
    }

    fn fixture(metadata_model: &str) -> String {
        let lines = [
            envelope(
                "e-meta",
                1,
                1794511182796546,
                serde_json::json!({"kind": "metadata", "record": {
                    "workspace_root": "/Users/me/proj",
                    "model_id": metadata_model,
                }}),
            ),
            envelope(
                "e-run-1",
                2,
                1794511211509309,
                serde_json::json!({"kind": "run", "event": {
                    "kind": "model_completed",
                    "usage": {
                        "input_tokens": 38141, "output_tokens": 262,
                        "cached_tokens": 0, "cache_write_tokens": 0,
                        "cache_read_tokens": 0, "reasoning_tokens": 136,
                    },
                    "duration_ms": 4707,
                    "finish_reason": "tool_calls",
                    "model": "muse-spark-1.3-contributor",
                }}),
            ),
            envelope(
                "e-run-2",
                3,
                1794511220000000,
                serde_json::json!({"kind": "run", "event": {
                    "kind": "model_completed",
                    "usage": {
                        "input_tokens": 39669, "output_tokens": 149,
                        "cached_tokens": 37233, "cache_write_tokens": 0,
                        "cache_read_tokens": 37233, "reasoning_tokens": 32,
                    },
                    "finish_reason": "tool_calls",
                }}),
            ),
            envelope(
                "e-other",
                4,
                1794511230000000,
                serde_json::json!({"kind": "run", "event": {
                    "kind": "assistant_message_committed",
                }}),
            ),
            "not json at all".to_string(),
        ];
        lines.join("\n") + "\n"
    }

    fn write_fixture(contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "tokenuse-muse-parser-{}.jsonl",
            crate::tools::paths::test_run_id()
        ));
        std::fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn maps_usage_project_and_model() {
        let path = write_fixture(&fixture("muse-spark-1.3-contributor"));
        let source = source_for(&path);
        let mut seen = HashSet::new();
        let calls = parse_session(&source, &mut seen).unwrap();

        assert_eq!(calls.len(), 2);
        let first = &calls[0];
        assert_eq!(first.tool, "muse-code");
        assert_eq!(first.model, "muse-spark-1.3-contributor");
        assert_eq!(first.input_tokens, 38141);
        assert_eq!(first.output_tokens, 262);
        assert_eq!(first.reasoning_tokens, 136);
        assert_eq!(first.cache_read_input_tokens, 0);
        assert_eq!(first.project, "/Users/me/proj");
        assert_eq!(first.session_id, "abc123");
        assert_eq!(first.token_quality, TokenQuality::Exact);
        assert_eq!(first.timestamp_quality, TimestampQuality::Exact);
        assert!(first.timestamp.is_some());
        // End-to-end through the embedded pricing book at Contributor rates:
        // 38141 input x $0.10 + 262 output x $0.20 per MTok.
        let expected_cost = 38141.0 * 1e-7 + 262.0 * 2e-7;
        assert!(
            (first.cost_usd - expected_cost).abs() < 1e-9,
            "unexpected cost: {}",
            first.cost_usd
        );

        // Second record omits its own model, so the session fallback applies;
        // cached tokens are a subset of input, so only the fresh prefix is
        // billed at the input rate.
        let second = &calls[1];
        assert_eq!(second.model, "muse-spark-1.3-contributor");
        assert_eq!(second.input_tokens, 39669 - 37233);
        assert_eq!(second.cache_read_input_tokens, 37233);
        assert_eq!(second.cached_input_tokens, 37233);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn extracts_prompt_tools_and_bash() {
        let lines = [
            envelope(
                "e-meta",
                1,
                1794511182796546,
                serde_json::json!({"kind": "metadata", "run_id": "run-1", "record": {
                    "workspace_root": "/Users/me/proj",
                    "model_id": "muse-spark-1.3-contributor",
                }}),
            ),
            envelope(
                "e-started",
                2,
                1794511183000000,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "started",
                    "prompt": "Investigate issue 42",
                }}),
            ),
            envelope(
                "e-created-1",
                3,
                1794511184000000,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "model_response_created",
                    "response_id": "resp-1",
                }}),
            ),
            envelope(
                "e-run-1",
                4,
                1794511211509309,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "model_completed",
                    "usage": {
                        "input_tokens": 100, "output_tokens": 10,
                        "cached_tokens": 0, "cache_write_tokens": 0,
                        "cache_read_tokens": 0, "reasoning_tokens": 0,
                    },
                    "model": "muse-spark-1.3-contributor",
                }}),
            ),
            envelope(
                "e-tools-1",
                5,
                1794511211600000,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "assistant_tool_calls_committed",
                    "response_id": "resp-1",
                    "tool_calls": [
                        {"name": "bash", "args": "{\"command\":\"cargo test\",\"description\":\"run tests\"}"},
                        {"name": "read_file", "args": "{\"path\":\"src/a.py\"}"},
                    ],
                }}),
            ),
            envelope(
                "e-created-2",
                6,
                1794511211700000,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "model_response_created",
                    "response_id": "resp-2",
                }}),
            ),
            envelope(
                "e-run-2",
                7,
                1794511220000000,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "model_completed",
                    "usage": {
                        "input_tokens": 200, "output_tokens": 20,
                        "cached_tokens": 0, "cache_write_tokens": 0,
                        "cache_read_tokens": 0, "reasoning_tokens": 0,
                    },
                    "model": "muse-spark-1.3-contributor",
                }}),
            ),
            envelope(
                "e-tools-2",
                8,
                1794511220100000,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "assistant_tool_calls_committed",
                    "response_id": "resp-2",
                    "tool_calls": [
                        {"name": "search", "args": "{\"pattern\":\"foo\",\"paths\":[\"src\"]}"},
                    ],
                }}),
            ),
        ];
        let path = write_fixture(&(lines.join("\n") + "\n"));
        let source = source_for(&path);
        let mut seen = HashSet::new();
        let calls = parse_session(&source, &mut seen).unwrap();
        assert_eq!(calls.len(), 2);

        let first = &calls[0];
        assert_eq!(first.tools, vec!["Bash", "Read"]);
        assert_eq!(first.bash_commands, vec!["cargo test"]);
        assert_eq!(first.referenced_files, vec!["src/a.py"]);
        assert_eq!(first.user_message, "Investigate issue 42");
        assert_eq!(first.prompt_chars, Some(20));
        assert_eq!(
            first.transcript_user.as_deref(),
            Some("Investigate issue 42")
        );

        let second = &calls[1];
        assert_eq!(second.tools, vec!["Grep"]);
        assert!(second.bash_commands.is_empty());
        assert_eq!(second.user_message, "Investigate issue 42");
        assert_eq!(second.prompt_chars, Some(20));
        assert!(second.transcript_user.is_none());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn dedup_key_survives_reparse_and_zero_usage_is_skipped() {
        let path = write_fixture(&fixture("muse-spark-1.3-contributor"));
        let source = source_for(&path);
        let mut seen = HashSet::new();
        let first = parse_session(&source, &mut seen).unwrap();
        assert_eq!(first.len(), 2);
        let second = parse_session(&source, &mut seen).unwrap();
        assert!(second.is_empty());
        let _ = std::fs::remove_file(&path);

        let zero = [
            envelope(
                "e-meta",
                1,
                1794511182796546,
                serde_json::json!({"kind": "metadata", "record": {
                    "workspace_root": "/x", "model_id": "m",
                }}),
            ),
            envelope(
                "e-zero",
                2,
                1794511211509309,
                serde_json::json!({"kind": "run", "event": {
                    "kind": "model_completed",
                    "usage": {"input_tokens": 0, "output_tokens": 0},
                    "model": "m",
                }}),
            ),
        ]
        .join("\n")
            + "\n";
        let zero_path = write_fixture(&zero);
        let zero_source = source_for(&zero_path);
        let mut seen = HashSet::new();
        assert!(parse_session(&zero_source, &mut seen).unwrap().is_empty());
        let _ = std::fs::remove_file(&zero_path);
    }

    #[test]
    fn subagent_calls_inherit_parent_project() {
        let base = std::env::temp_dir().join(format!(
            "tokenuse-muse-subagent-{}",
            crate::tools::paths::test_run_id()
        ));
        let parent = base.join("2026/11/04/parent123/session.jsonl");
        let child = base.join("2026/11/04/parent123/subagent/child456/session.jsonl");
        for path in [&parent, &child] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        }
        std::fs::write(
            &parent,
            envelope(
                "e-meta",
                1,
                1794511182796546,
                serde_json::json!({"kind": "metadata", "record": {
                    "workspace_root": "/Users/me/proj",
                    "model_id": "muse-spark-1.3",
                }}),
            ) + "\n",
        )
        .unwrap();
        std::fs::write(
            &child,
            [
                envelope(
                    "e-meta",
                    1,
                    1794511182796546,
                    serde_json::json!({"kind": "metadata", "record": {
                        "model_id": "muse-spark-1.3",
                    }}),
                ),
                envelope(
                    "e-run",
                    2,
                    1794511211509309,
                    serde_json::json!({"kind": "run", "event": {
                        "kind": "model_completed",
                        "usage": {"input_tokens": 100, "output_tokens": 10},
                        "model": "muse-spark-1.3",
                    }}),
                ),
            ]
            .join("\n")
                + "\n",
        )
        .unwrap();

        let source = source_for(&child);
        let mut seen = HashSet::new();
        let calls = parse_session(&source, &mut seen).unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].project, "/Users/me/proj");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_file_parses_to_nothing() {
        let missing = std::env::temp_dir().join(format!(
            "tokenuse-muse-parser-missing-{}",
            crate::tools::paths::test_run_id()
        ));
        let source = source_for(&missing);
        let mut seen = HashSet::new();
        assert!(parse_session(&source, &mut seen).unwrap().is_empty());
    }

    fn completed_run(run: &str, response: &str, prompt: &str, seq: u64) -> Vec<String> {
        vec![
            envelope(
                &format!("e-started-{run}"),
                seq,
                1794511183000000,
                serde_json::json!({"kind": "run", "run_id": run, "event": {
                    "kind": "started", "prompt": prompt,
                }}),
            ),
            envelope(
                &format!("e-created-{run}"),
                seq + 1,
                1794511184000000,
                serde_json::json!({"kind": "run", "run_id": run, "event": {
                    "kind": "model_response_created", "response_id": response,
                }}),
            ),
            envelope(
                &format!("e-completed-{run}"),
                seq + 2,
                1794511211509309,
                serde_json::json!({"kind": "run", "run_id": run, "event": {
                    "kind": "model_completed",
                    "usage": {"input_tokens": 100, "output_tokens": 10},
                    "model": "muse-spark-1.3",
                }}),
            ),
            envelope(
                &format!("e-tools-{run}"),
                seq + 3,
                1794511211600000,
                serde_json::json!({"kind": "run", "run_id": run, "event": {
                    "kind": "assistant_tool_calls_committed", "response_id": response,
                    "tool_calls": [
                        {"name": "bash", "args": "{\"command\":\"cargo test\"}"},
                    ],
                }}),
            ),
        ]
    }

    fn meta_line() -> String {
        envelope(
            "e-meta",
            1,
            1794511182796546,
            serde_json::json!({"kind": "metadata", "record": {
                "workspace_root": "/Users/me/proj",
                "model_id": "muse-spark-1.3",
            }}),
        )
    }

    #[test]
    fn cursor_resume_emits_only_new_calls() {
        let path = write_fixture(
            &([meta_line()]
                .into_iter()
                .chain(completed_run("run-1", "resp-1", "first prompt", 2))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n"),
        );
        let source = source_for(&path);

        let mut seen = HashSet::new();
        let first = parse_session_with_cursor(&source, &mut seen, None).unwrap();
        assert_eq!(first.calls.len(), 1);
        assert_eq!(first.resumed_files, 0);
        assert!(!first.calls[0].merge_activity);
        assert_eq!(first.calls[0].user_message, "first prompt");
        assert_eq!(first.calls[0].tools, vec!["Bash"]);
        let cursor = first.cursor.clone().expect("full parse stores a cursor");

        // Append a second run: the resumed parse must read only the tail.
        {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .unwrap();
            writeln!(
                file,
                "{}",
                completed_run("run-2", "resp-2", "second prompt", 6).join("\n")
            )
            .unwrap();
        }

        let mut seen = HashSet::new();
        let second = parse_session_with_cursor(&source, &mut seen, Some(cursor.as_str())).unwrap();
        assert_eq!(second.resumed_files, 1);
        assert_eq!(second.calls.len(), 1);
        assert!(second.calls[0].merge_activity);
        assert_eq!(second.calls[0].user_message, "second prompt");
        assert_eq!(second.calls[0].tools, vec!["Bash"]);

        // A quiet sync replays nothing.
        let mut seen = HashSet::new();
        let third =
            parse_session_with_cursor(&source, &mut seen, second.cursor.as_deref()).unwrap();
        assert_eq!(third.resumed_files, 1);
        assert!(third.calls.is_empty());

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn tools_committed_after_completion_merge_on_next_sync() {
        // Sync 1: completion lands before its tool-calls commit.
        let contents = [
            meta_line(),
            envelope(
                "e-started",
                2,
                1794511183000000,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "started", "prompt": "late tools",
                }}),
            ),
            envelope(
                "e-created",
                3,
                1794511184000000,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "model_response_created", "response_id": "resp-1",
                }}),
            ),
            envelope(
                "e-completed",
                4,
                1794511211509309,
                serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                    "kind": "model_completed",
                    "usage": {"input_tokens": 100, "output_tokens": 10},
                    "model": "muse-spark-1.3",
                }}),
            ),
        ]
        .join("\n")
            + "\n";
        let path = write_fixture(&contents);
        let source = source_for(&path);

        let mut seen = HashSet::new();
        let first = parse_session_with_cursor(&source, &mut seen, None).unwrap();
        assert_eq!(first.calls.len(), 1);
        assert!(first.calls[0].tools.is_empty());
        let key = first.calls[0].dedup_key.clone();

        // Sync 2: the tool-calls commit arrives; the same call re-emits with
        // its activity and the merge hint for the archive union.
        {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .unwrap();
            writeln!(
                file,
                "{}",
                envelope(
                    "e-tools",
                    5,
                    1794511211600000,
                    serde_json::json!({"kind": "run", "run_id": "run-1", "event": {
                        "kind": "assistant_tool_calls_committed", "response_id": "resp-1",
                        "tool_calls": [
                            {"name": "read_file", "args": "{\"path\":\"src/a.py\"}"},
                        ],
                    }}),
                )
            )
            .unwrap();
        }

        let mut seen = HashSet::new();
        let second =
            parse_session_with_cursor(&source, &mut seen, first.cursor.as_deref()).unwrap();
        assert_eq!(second.resumed_files, 1);
        assert_eq!(second.calls.len(), 1);
        assert_eq!(second.calls[0].dedup_key, key);
        assert!(second.calls[0].merge_activity);
        assert_eq!(second.calls[0].tools, vec!["Read"]);
        assert_eq!(second.calls[0].referenced_files, vec!["src/a.py"]);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rewritten_prefix_falls_back_to_full_parse() {
        let path = write_fixture(
            &([meta_line()]
                .into_iter()
                .chain(completed_run("run-1", "resp-1", "first prompt", 2))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n"),
        );
        let source = source_for(&path);

        let mut seen = HashSet::new();
        let first = parse_session_with_cursor(&source, &mut seen, None).unwrap();
        assert_eq!(first.calls.len(), 1);

        // Rewrite the file with different content at least as long: the
        // probe must still catch the changed prefix.
        std::fs::write(
            &path,
            [meta_line()]
                .into_iter()
                .chain(completed_run("run-9", "resp-9", "rewritten!", 2))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n",
        )
        .unwrap();

        let mut seen = HashSet::new();
        let second =
            parse_session_with_cursor(&source, &mut seen, first.cursor.as_deref()).unwrap();
        assert_eq!(second.resumed_files, 0);
        assert_eq!(second.calls.len(), 1);
        assert!(!second.calls[0].merge_activity);
        assert_eq!(second.calls[0].user_message, "rewritten!");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn cursor_full_parse_matches_legacy_parse() {
        let contents = [meta_line()]
            .into_iter()
            .chain(completed_run("run-1", "resp-1", "first prompt", 2))
            .chain(completed_run("run-2", "resp-2", "second prompt", 6))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        let path = write_fixture(&contents);
        let source = source_for(&path);

        let mut seen = HashSet::new();
        let legacy = parse_session(&source, &mut seen).unwrap();
        let mut seen = HashSet::new();
        let cursor = parse_session_with_cursor(&source, &mut seen, None).unwrap();
        assert_eq!(cursor.resumed_files, 0);
        assert_eq!(cursor.calls.len(), legacy.len());
        for (a, b) in cursor.calls.iter().zip(legacy.iter()) {
            assert_eq!(a.dedup_key, b.dedup_key);
            assert_eq!(a.tools, b.tools);
            assert_eq!(a.user_message, b.user_message);
            assert_eq!(a.input_tokens, b.input_tokens);
        }

        let _ = std::fs::remove_file(&path);
    }

    fn check_muse_split(at: usize, reads: usize) {
        let mut a = completed_run("a", "a-id", "first", 2);
        let b = completed_run("b", "b-id", "second", 6);
        let mut event: Value = serde_json::from_str(&a[3]).unwrap();
        event["payload"]["event"]["tool_calls"] = Value::Array((0..reads).map(|i| {
            serde_json::json!({"name":"read_file","args":{"path":format!("file{i}.rs")}})
        }).collect());
        a[3] = event.to_string();
        let mut rows = vec![meta_line()];
        rows.extend(a);
        rows.extend(b);
        let path = write_fixture(&(rows[..at].join("\n") + "\n"));
        let src = source_for(&path);
        let first = parse_session_with_cursor(&src, &mut HashSet::new(), None).unwrap();
        std::fs::write(&path, rows.join("\n") + "\n").unwrap();
        let next =
            parse_session_with_cursor(&src, &mut HashSet::new(), first.cursor.as_deref()).unwrap();
        let full = parse_session(&src, &mut HashSet::new()).unwrap();
        let resumed = next
            .calls
            .iter()
            .find(|c| c.dedup_key == full[0].dedup_key)
            .unwrap();
        assert_eq!(next.resumed_files, 1);
        assert_eq!(
            resumed.tools, full[0].tools,
            "resumed vs full import for first response"
        );
        assert_eq!(resumed.referenced_files, full[0].referenced_files);
        assert!(!next.cursor.as_ref().unwrap().contains("first"));
        let quiet =
            parse_session_with_cursor(&src, &mut HashSet::new(), next.cursor.as_deref()).unwrap();
        assert!(quiet.calls.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn split_after_response_creation_keeps_the_correct_tools() {
        check_muse_split(3, 1);
    }

    #[test]
    fn two_reads_committed_after_sync_keep_both_occurrences() {
        check_muse_split(4, 2);
    }

    #[test]
    fn ignores_control_sequences_network_roots_and_missing_identity() {
        let invalid = serde_json::json!({"workspace_root":"\\\\fileserver\\share"});
        assert!(workspace(&invalid).is_none());
        assert!(workspace(&serde_json::json!({"workspace_root":"//host/repo"})).is_none());
        assert!(tool_command(Some(&serde_json::json!({"command":"\u{1b}]52;invalid"}))).is_none());
        assert!(field(&serde_json::json!({"name":"read\u{202e}file"}), "name", 256).is_none());
        let event = serde_json::json!({"model":"muse-spark-1.3","usage":{"input_tokens":50}});
        assert!(completion(&Value::Null, &event, &Cursor::default()).is_none());
        let ancient =
            serde_json::json!({"id":"example","recorded_at":-4_000_000_000_000_000_000_i64});
        assert!(completion(&ancient, &event, &Cursor::default())
            .unwrap()
            .timestamp
            .is_none());
    }

    #[test]
    fn skips_unsafe_and_oversized_records_then_resumes_partial_lines() {
        let mut lines = completed_run("one", "id", "private prompt", 2);
        let valid = lines[2].clone();
        let mut bad: Value = serde_json::from_str(&valid).unwrap();
        bad["payload"]["event"]["usage"]["input_tokens"] = u64::MAX.into();
        lines[2] = bad.to_string();
        let path = write_fixture(
            &(format!("{}\n", "x".repeat(MAX_LINE + 1)) + &lines.join("\n") + "\n" + &valid),
        );
        let src = source_for(&path);
        let first = parse_session_with_cursor(&src, &mut HashSet::new(), None).unwrap();
        assert!(first.calls.is_empty());
        let raw = first.cursor.unwrap();
        assert!(!raw.contains("private prompt") && !raw.contains("cargo test"));
        use std::io::Write;
        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(file).unwrap();
        writeln!(file, "{}", lines[3]).unwrap();
        let next = parse_session_with_cursor(&src, &mut HashSet::new(), Some(&raw)).unwrap();
        assert_eq!(next.calls.len(), 1);
        assert_eq!(next.calls[0].tools, ["Bash"]);
        assert_eq!(next.calls[0].bash_commands, ["cargo test"]);
        assert_eq!(next.calls[0].user_message, "private prompt");
        let _ = fs::remove_file(path);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_session_and_parent_lookup() {
        use std::os::unix::fs::symlink;
        let target = write_fixture(&fixture("muse-spark-1.3"));
        let base = target.with_extension("parent");
        let dir = base.join(config::SUBAGENT_DIR).join("child");
        fs::create_dir_all(&dir).unwrap();
        let link = base.join(config::SESSION_FILE);
        symlink(&target, &link).unwrap();
        assert!(parse_session(&source_for(&link), &mut HashSet::new())
            .unwrap()
            .is_empty());
        assert_eq!(
            parent_workspace_root(&source_for(&dir.join(config::SESSION_FILE))),
            ""
        );
        let _ = fs::remove_dir_all(base);
        let _ = fs::remove_file(target);
    }

    #[test]
    fn interleaved_runs_and_late_commits_are_isolated() {
        let a = completed_run("one", "id1", "one", 2);
        let b = completed_run("two", "id2", "two", 6);
        let mut rows = vec![
            meta_line(),
            a[0].clone(),
            a[1].clone(),
            b[0].clone(),
            b[1].clone(),
            a[2].clone(),
            b[2].clone(),
            b[3].clone(),
        ];
        let path = write_fixture(&(rows.join("\n") + "\n"));
        let src = source_for(&path);
        let first = parse_session_with_cursor(&src, &mut HashSet::new(), None).unwrap();
        assert_eq!(first.calls[0].tools.len(), 0);
        assert_eq!(first.calls[1].tools, ["Bash"]);
        rows.push(a[3].clone());
        fs::write(&path, rows.join("\n") + "\n").unwrap();
        let next =
            parse_session_with_cursor(&src, &mut HashSet::new(), first.cursor.as_deref()).unwrap();
        assert_eq!(next.calls.len(), 1);
        assert_eq!(next.calls[0].user_message, "one");
        assert_eq!(next.calls[0].tools, ["Bash"]);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn archive_sync_appends_and_enriches_once_without_executing_commands() {
        use crate::archive::Archive;
        use crate::config::ConfigPaths;
        use crate::tools::{muse_code::MuseCode, ToolAdapter};
        use std::io::Write;

        // Scope discovery to one fixture without changing process-wide env.
        struct Fixture(SessionSource);
        impl ToolAdapter for Fixture {
            fn id(&self) -> &'static str {
                MuseCode.id()
            }
            fn display_name(&self) -> &'static str {
                MuseCode.display_name()
            }
            fn discover(&self) -> Result<Vec<SessionSource>> {
                Ok(vec![self.0.clone()])
            }
            fn parse(
                &self,
                source: &SessionSource,
                seen: &mut HashSet<String>,
            ) -> Result<Vec<ParsedCall>> {
                MuseCode.parse(source, seen)
            }
            fn parse_with_cursor(
                &self,
                source: &SessionSource,
                seen: &mut HashSet<String>,
                cursor: Option<&str>,
            ) -> Result<AdapterParse> {
                MuseCode.parse_with_cursor(source, seen, cursor)
            }
            fn source_fingerprint(&self, source: &SessionSource) -> Result<String> {
                MuseCode.source_fingerprint(source)
            }
        }
        let paths = ConfigPaths::new(
            std::env::temp_dir().join(format!("muse-sync-{}", crate::tools::paths::test_run_id())),
        );
        let mut archive = Archive::open(&paths).unwrap();
        let file = paths.dir.join(config::SESSION_FILE);
        let marker = paths.dir.join("should-not-exist");
        let mut rows = completed_run("a", "resp", "example'; DROP TABLE calls; --", 2);
        let mut late: Value = serde_json::from_str(&rows.pop().unwrap()).unwrap();
        let command = format!("touch {}", marker.display());
        late["payload"]["event"]["tool_calls"] = serde_json::json!([
            {"name":"bash","args":{"command":command}},
            {"name":"bash","args":{"command":command}},
            {"name":"read_file","args":{"path":"one.rs"}},
            {"name":"read_file","args":{"path":"two.rs"}}
        ]);
        fs::write(&file, format!("{}\n{}\n", meta_line(), rows.join("\n"))).unwrap();
        let adapters: Vec<Box<dyn ToolAdapter>> = vec![Box::new(Fixture(source_for(&file)))];
        assert_eq!(
            archive
                .sync_with_adapters(&adapters)
                .unwrap()
                .calls_inserted,
            1
        );
        let first = archive.load().unwrap().calls.remove(0);
        drop(archive);
        let mut writer = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(writer, "{late}").unwrap();
        let mut archive = Archive::open(&paths).unwrap();
        let stats = archive.sync_with_adapters(&adapters).unwrap();
        assert_eq!(stats.files_resumed, 1);
        assert_eq!(stats.calls_inserted, 0);
        writeln!(writer, "{late}").unwrap();
        assert_eq!(
            archive
                .sync_with_adapters(&adapters)
                .unwrap()
                .calls_inserted,
            0
        );
        assert_eq!(
            archive.sync_with_adapters(&adapters).unwrap().files_resumed,
            0
        );
        let saved = archive.load().unwrap();
        assert_eq!(saved.calls.len(), 1);
        let call = &saved.calls[0];
        assert_eq!(call.user_message, first.user_message);
        assert_eq!(call.cost_usd, first.cost_usd);
        assert_eq!(call.tools, ["Bash", "Bash", "Read", "Read"]);
        assert_eq!(call.bash_commands, [command.clone(), command]);
        assert_eq!(call.referenced_files, ["one.rs", "two.rs"]);
        assert!(!marker.exists());
        drop(writer);
        drop(archive);
        let _ = fs::remove_dir_all(paths.dir);
    }
}
