use std::collections::HashSet;

use chrono::{DateTime, Utc};
use color_eyre::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::pricing;
use crate::tools::{
    jsonl, AdapterParse, InteractionMode, ParsedCall, SessionSource, Speed, TimestampQuality,
    TokenQuality,
};

use super::config;

/// Bump when cursor semantics change; a mismatch falls back to a full
/// re-parse of the file, which then stores a current cursor.
const PARSE_VERSION: &str = "1";
/// Bytes hashed immediately before a stored offset so a rewritten prefix
/// (compaction, truncation, editor save) is detected even when the file is
/// at least as long as it was.
const PROBE_BYTES: u64 = 256;
/// Cross-line state entries carried in a file cursor so a resumed tail parse
/// can attribute calls whose run started (or whose tools committed) before
/// the stored offset. Only the most recent entries are kept, bounding the
/// cursor JSON stored per source.
const CURSOR_STATE_CAP: usize = 16;
/// Chars of prompt text kept per carried run, bounding cursor JSON when a
/// run that straddles the sync boundary carried a very large prompt.
const CURSOR_PROMPT_CAP: usize = 16_384;

/// Persisted resume cursor for one `session.jsonl` file: the byte offset
/// just past the last fully parsed (newline-terminated) line, a probe hash
/// guarding against prefix rewrites, and the cross-line state the next tail
/// parse needs for calls that straddle the boundary.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FileCursor {
    v: String,
    offset: u64,
    probe: String,
    #[serde(default)]
    workspace_root: String,
    #[serde(default)]
    session_model: String,
    #[serde(default)]
    stream_id: String,
    #[serde(default)]
    current_response_id: String,
    /// Oldest-first `(run_id, prompt)` pairs.
    #[serde(default)]
    recent_prompts: Vec<(String, String)>,
    #[serde(default)]
    recent_tools: Vec<RecentTools>,
    /// Oldest-first recently emitted calls, for late tool commits.
    #[serde(default)]
    recent_calls: Vec<CarriedCall>,
}

/// Tool activity committed for one response, carried across the resume
/// boundary for responses whose completion lands in the next tail.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RecentTools {
    response_id: String,
    #[serde(default)]
    tools: Vec<String>,
    #[serde(default)]
    bash: Vec<String>,
    #[serde(default)]
    refs: Vec<String>,
}

/// A recently emitted call carried across the resume boundary. Tool-calls
/// commits land after their `model_completed` line, so a commit that arrives
/// in a later tail than its completion would otherwise be dropped: the
/// carried call lets the tail re-emit it with the late activity merged in.
/// Only the most recent few are kept, bounding cursor JSON.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CarriedCall {
    response_id: String,
    run_id: String,
    dedup_key: String,
    model: String,
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
    #[serde(default)]
    cached_input_tokens: u64,
    #[serde(default)]
    reasoning_tokens: u64,
    #[serde(default)]
    timestamp: Option<DateTime<Utc>>,
    #[serde(default)]
    session_id: String,
    #[serde(default)]
    project: String,
    #[serde(default)]
    user_message: String,
    #[serde(default)]
    prompt_chars: Option<u64>,
    #[serde(default)]
    tools: Vec<String>,
    #[serde(default)]
    bash_commands: Vec<String>,
    #[serde(default)]
    referenced_files: Vec<String>,
}

/// Recent calls whose late tool activity may still arrive.
const CARRIED_CALL_CAP: usize = 8;

/// One line of `session.jsonl`: an event-log envelope. Only the fields the
/// parser needs are modeled; everything else is ignored so format additions
/// do not break ingestion.
#[derive(Debug, Deserialize, Default)]
struct Envelope {
    #[serde(default)]
    id: String,
    #[serde(default)]
    sequence: u64,
    #[serde(default)]
    recorded_at: Option<i64>,
    #[serde(default)]
    payload: Value,
    #[serde(default)]
    stream: Option<StreamRef>,
}

#[derive(Debug, Deserialize, Default)]
struct StreamRef {
    #[serde(default)]
    id: String,
}

#[derive(Debug, Deserialize, Default)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_write_tokens: u64,
    #[serde(default)]
    cache_read_tokens: u64,
    #[serde(default)]
    reasoning_tokens: u64,
}

pub fn parse_session(
    source: &SessionSource,
    seen: &mut HashSet<String>,
) -> Result<Vec<ParsedCall>> {
    Ok(parse_inner(source, seen, None)?.calls)
}

/// Incremental parse: session files are append-only, so a grown file resumes
/// from the stored byte offset instead of re-reading every session. The
/// returned cursor is persisted in `source_state` and handed back on the
/// next sync; `resumed_files` is 1 when the stored prefix was skipped.
///
/// A resumed tail cannot see prefix lines, so two signals degrade at the
/// boundary by design: a run whose `started` prompt (or whose tool-calls
/// commit) landed before the offset keeps only the carried recent state,
/// and a `model_completed` whose tool-calls event arrives in a later tail
/// re-emits with `merge_activity` so the archive unions the late activity
/// into the existing row instead of dropping it.
pub fn parse_session_with_cursor(
    source: &SessionSource,
    seen: &mut HashSet<String>,
    prior: Option<&str>,
) -> Result<AdapterParse> {
    let cursor: Option<FileCursor> = prior
        .and_then(|raw| serde_json::from_str(raw).ok())
        .filter(|cursor: &FileCursor| cursor.v == PARSE_VERSION);
    let parsed = parse_inner(source, seen, cursor.as_ref())?;
    let resumed = parsed.resumed;
    Ok(AdapterParse {
        calls: parsed.calls,
        cursor: serde_json::to_string(&parsed.cursor).ok(),
        resumed_files: usize::from(resumed),
    })
}

struct ParseOutput {
    calls: Vec<ParsedCall>,
    cursor: FileCursor,
    resumed: bool,
}

/// Cross-line state accumulated while scanning: user prompts live on `run
/// started` events keyed by `run_id`, while tool names live on
/// `assistant_tool_calls_committed` events keyed by `response_id`. Neither
/// rides the `model_completed` event itself, so both maps are built in a
/// first streaming pass over the (possibly resumed) byte range, and a second
/// streaming pass emits calls. Streaming keeps peak memory proportional to
/// the maps plus one line — never to the file size.
#[derive(Debug, Default)]
struct ScanState {
    workspace_root: String,
    session_model: String,
    stream_id: String,
    saw_metadata: bool,
    current_response_id: String,
    run_prompts: HashMap<String, String>,
    prompt_order: Vec<String>,
    response_tools: HashMap<String, Vec<String>>,
    response_bash: HashMap<String, Vec<String>>,
    response_refs: HashMap<String, Vec<String>>,
    tools_order: Vec<String>,
    /// Calls emitted by previous syncs, for late tool commits.
    carried: Vec<CarriedCall>,
    /// Calls emitted by this parse, recorded for the next cursor.
    call_trail: Vec<CarriedCall>,
}

impl ScanState {
    fn seeded(cursor: Option<&FileCursor>) -> Self {
        let mut state = Self::default();
        let Some(cursor) = cursor else {
            return state;
        };
        state.workspace_root.clone_from(&cursor.workspace_root);
        state.session_model.clone_from(&cursor.session_model);
        state.stream_id.clone_from(&cursor.stream_id);
        state
            .current_response_id
            .clone_from(&cursor.current_response_id);
        if !state.workspace_root.is_empty() || !state.session_model.is_empty() {
            state.saw_metadata = true;
        }
        for (run_id, prompt) in &cursor.recent_prompts {
            state.run_prompts.insert(run_id.clone(), prompt.clone());
            state.prompt_order.push(run_id.clone());
        }
        for recent in &cursor.recent_tools {
            state
                .response_tools
                .insert(recent.response_id.clone(), recent.tools.clone());
            state
                .response_bash
                .insert(recent.response_id.clone(), recent.bash.clone());
            state
                .response_refs
                .insert(recent.response_id.clone(), recent.refs.clone());
            state.tools_order.push(recent.response_id.clone());
        }
        state.carried = cursor.recent_calls.clone();
        state
    }

    /// First pass over one envelope line: metadata, stream identity, run
    /// prompts, tool-calls commits, and response creation markers.
    fn observe(&mut self, envelope: &Envelope) {
        if self.stream_id.is_empty() {
            if let Some(stream) = envelope.stream.as_ref() {
                if !stream.id.is_empty() {
                    self.stream_id.clone_from(&stream.id);
                }
            }
        }
        match envelope.payload.get("kind").and_then(|k| k.as_str()) {
            Some("metadata") => {
                self.saw_metadata = true;
                let record = envelope.payload.get("record").unwrap_or(&Value::Null);
                if let Some(root) = record.get("workspace_root").and_then(|r| r.as_str()) {
                    if !root.is_empty() {
                        self.workspace_root = root.to_string();
                    }
                }
                if self.session_model.is_empty() {
                    if let Some(model) = record.get("model_id").and_then(|m| m.as_str()) {
                        if !model.is_empty() {
                            self.session_model = model.to_string();
                        }
                    }
                }
            }
            Some("run") => {
                let run_id = envelope
                    .payload
                    .get("run_id")
                    .and_then(|r| r.as_str())
                    .unwrap_or("");
                let event = envelope.payload.get("event").unwrap_or(&Value::Null);
                match event.get("kind").and_then(|k| k.as_str()) {
                    Some("model_response_created") => {
                        if let Some(response_id) = event.get("response_id").and_then(|r| r.as_str())
                        {
                            if !response_id.is_empty() {
                                self.current_response_id = response_id.to_string();
                            }
                        }
                    }
                    Some("started") => {
                        if run_id.is_empty() {
                            return;
                        }
                        if let Some(prompt) = event.get("prompt").and_then(|p| p.as_str()) {
                            if !prompt.is_empty() && !self.run_prompts.contains_key(run_id) {
                                self.run_prompts
                                    .insert(run_id.to_string(), prompt.to_string());
                                self.prompt_order.push(run_id.to_string());
                            }
                        }
                    }
                    Some("assistant_tool_calls_committed") => {
                        let response_id = event
                            .get("response_id")
                            .and_then(|r| r.as_str())
                            .unwrap_or("");
                        if response_id.is_empty() {
                            return;
                        }
                        let Some(tool_calls) = event.get("tool_calls").and_then(|t| t.as_array())
                        else {
                            return;
                        };
                        if !self.response_tools.contains_key(response_id) {
                            self.tools_order.push(response_id.to_string());
                        }
                        for tool_call in tool_calls {
                            let raw_name =
                                tool_call.get("name").and_then(|n| n.as_str()).unwrap_or("");
                            if raw_name.is_empty() {
                                continue;
                            }
                            let normalized = normalize_tool(raw_name);
                            self.response_tools
                                .entry(response_id.to_string())
                                .or_default()
                                .push(normalized.clone());
                            if normalized == "Bash" {
                                if let Some(command) = tool_command(tool_call.get("args")) {
                                    self.response_bash
                                        .entry(response_id.to_string())
                                        .or_default()
                                        .extend(jsonl::split_bash_commands(&command));
                                }
                            } else if normalized == "Read" {
                                if let Some(path) = tool_path(tool_call.get("args")) {
                                    self.response_refs
                                        .entry(response_id.to_string())
                                        .or_default()
                                        .push(path);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn carry(call: &ParsedCall, response_id: &str, run_id: &str) -> CarriedCall {
        CarriedCall {
            response_id: response_id.to_string(),
            run_id: run_id.to_string(),
            dedup_key: call.dedup_key.clone(),
            model: call.model.clone(),
            input_tokens: call.input_tokens,
            output_tokens: call.output_tokens,
            cache_creation_input_tokens: call.cache_creation_input_tokens,
            cache_read_input_tokens: call.cache_read_input_tokens,
            cached_input_tokens: call.cached_input_tokens,
            reasoning_tokens: call.reasoning_tokens,
            timestamp: call.timestamp,
            session_id: call.session_id.clone(),
            project: call.project.clone(),
            user_message: call.user_message.clone(),
            prompt_chars: call.prompt_chars,
            tools: call.tools.clone(),
            bash_commands: call.bash_commands.clone(),
            referenced_files: call.referenced_files.clone(),
        }
    }

    fn cursor_parts(&self) -> (Vec<(String, String)>, Vec<RecentTools>, Vec<CarriedCall>) {
        let prompt_skip = self.prompt_order.len().saturating_sub(CURSOR_STATE_CAP);
        let prompts = self
            .prompt_order
            .iter()
            .skip(prompt_skip)
            .filter_map(|run_id| {
                self.run_prompts.get(run_id).map(|prompt| {
                    (
                        run_id.clone(),
                        jsonl::truncate_chars(prompt, CURSOR_PROMPT_CAP),
                    )
                })
            })
            .collect();
        let tools_skip = self.tools_order.len().saturating_sub(CURSOR_STATE_CAP);
        let tools = self
            .tools_order
            .iter()
            .skip(tools_skip)
            .filter_map(|response_id| {
                Some(RecentTools {
                    response_id: response_id.clone(),
                    tools: self.response_tools.get(response_id)?.clone(),
                    bash: self
                        .response_bash
                        .get(response_id)
                        .cloned()
                        .unwrap_or_default(),
                    refs: self
                        .response_refs
                        .get(response_id)
                        .cloned()
                        .unwrap_or_default(),
                })
            })
            .collect();
        let keep = self
            .carried
            .iter()
            .chain(self.call_trail.iter())
            .count()
            .saturating_sub(CARRIED_CALL_CAP);
        let calls = self
            .carried
            .iter()
            .chain(self.call_trail.iter())
            .skip(keep)
            .cloned()
            .collect();
        (prompts, tools, calls)
    }
}

fn parse_inner(
    source: &SessionSource,
    seen: &mut HashSet<String>,
    prior: Option<&FileCursor>,
) -> Result<ParseOutput> {
    let Ok(metadata) = fs::metadata(&source.path) else {
        return Ok(ParseOutput {
            calls: Vec::new(),
            cursor: FileCursor::default(),
            resumed: false,
        });
    };
    let file_len = metadata.len();
    // A stored offset is only valid while the prefix is byte-identical: it
    // must be positive, within the file, and its trailing probe must still
    // match. Anything else (rewrite, truncation, stale version) falls back
    // to a full re-parse, which then stores a fresh cursor.
    let resume = prior.filter(|cursor| {
        cursor.offset > 0
            && cursor.offset <= file_len
            && probe_hash(&source.path, cursor.offset).as_deref() == Some(cursor.probe.as_str())
    });
    let resumed = resume.is_some();
    let start_offset = resume.map(|cursor| cursor.offset).unwrap_or(0);
    let mut state = ScanState::seeded(resume);

    // Pass 1 builds the prompt/tool maps; pass 2 emits completions against
    // them. The file may grow between the passes (a live session writing
    // mid-sync); the cursor keeps the prefix both passes fully processed so
    // the next sync re-covers the seam, and the archive dedups the re-emit.
    let consumed_first = scan_lines(&source.path, start_offset, &mut state)?;
    let mut calls = Vec::new();
    let consumed_second = emit_lines(
        &source.path,
        start_offset,
        &mut state,
        source,
        seen,
        &mut calls,
    )?;
    let consumed = consumed_first.min(consumed_second);

    // `model_completed` carries usage but no `response_id`; the step's
    // response id is the most recent `model_response_created` seen in file
    // order, which the following tool-calls event reuses. A resumed emit
    // tracks this from the cursor-carried response id, so completions whose
    // creation marker predates the offset still resolve their tools.
    // Commits that land a whole tail after their completion re-emit the
    // carried call with the late activity merged in, so the archive unions
    // it instead of dropping it.
    let emitted: HashSet<&str> = calls.iter().map(|call| call.dedup_key.as_str()).collect();
    let mut late = Vec::new();
    for carried in &state.carried {
        if emitted.contains(carried.dedup_key.as_str()) {
            continue;
        }
        let mut tools = carried.tools.clone();
        let mut bash = carried.bash_commands.clone();
        let mut refs = carried.referenced_files.clone();
        let mut user_message = carried.user_message.clone();
        let mut prompt_chars = carried.prompt_chars;
        let mut updated = false;
        if let Some(latest) = state.response_tools.get(&carried.response_id) {
            for tool in latest {
                if !tools.contains(tool) {
                    tools.push(tool.clone());
                    updated = true;
                }
            }
        }
        if let Some(latest) = state.response_bash.get(&carried.response_id) {
            for command in latest {
                if !bash.contains(command) {
                    bash.push(command.clone());
                    updated = true;
                }
            }
        }
        if let Some(latest) = state.response_refs.get(&carried.response_id) {
            for path in latest {
                if !refs.contains(path) {
                    refs.push(path.clone());
                    updated = true;
                }
            }
        }
        if user_message.is_empty() {
            if let Some(prompt) = state.run_prompts.get(&carried.run_id) {
                user_message = jsonl::truncate_chars(prompt, 500);
                prompt_chars = Some(prompt.chars().count() as u64);
                updated = true;
            }
        }
        if updated {
            let mut call = carried_call(carried, &user_message, prompt_chars, &tools, &bash, &refs);
            call.merge_activity = true;
            state.call_trail.push(ScanState::carry(
                &call,
                &carried.response_id,
                &carried.run_id,
            ));
            late.push(call);
        }
    }
    calls.extend(late);
    if resumed {
        for call in &mut calls {
            call.merge_activity = true;
        }
    }

    // Subagent logs carry no working directory of their own; attribute
    // their calls to the parent session's project instead of the
    // date-shard fallback label.
    if state.workspace_root.is_empty() && state.saw_metadata {
        state.workspace_root = parent_workspace_root(source);
        if !state.workspace_root.is_empty() {
            for call in &mut calls {
                call.project.clone_from(&state.workspace_root);
            }
        }
    }

    let (recent_prompts, recent_tools, recent_calls) = state.cursor_parts();
    Ok(ParseOutput {
        calls,
        cursor: FileCursor {
            v: PARSE_VERSION.to_string(),
            offset: consumed,
            probe: probe_hash(&source.path, consumed).unwrap_or_default(),
            workspace_root: state.workspace_root,
            session_model: state.session_model,
            stream_id: state.stream_id,
            current_response_id: state.current_response_id,
            recent_prompts,
            recent_tools,
            recent_calls,
        },
        resumed,
    })
}

/// First pass: stream lines from `start`, feeding prompt/tool/response state.
/// Returns the byte offset just past the last fully parsed line; a trailing
/// partial line (mid-append write) is left for the next sync.
fn scan_lines(path: &Path, start: u64, state: &mut ScanState) -> Result<u64> {
    let mut file = fs::File::open(path)?;
    if start > 0 {
        file.seek(SeekFrom::Start(start))?;
    }
    let mut reader = BufReader::new(file);
    let mut consumed = start;
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        let read = reader.read_until(b'\n', &mut buf)?;
        if read == 0 {
            break;
        }
        if !buf.ends_with(b"\n") {
            // Mid-append partial line: leave it (and the offset) for the
            // next sync so the completed line parses exactly once.
            break;
        }
        consumed += buf.len() as u64;
        let raw = String::from_utf8_lossy(&buf);
        let line = raw.trim_end_matches(['\n', '\r']);
        if line.trim().is_empty() {
            continue;
        }
        let Ok(envelope) = serde_json::from_str::<Envelope>(line) else {
            continue;
        };
        state.observe(&envelope);
    }
    Ok(consumed)
}

/// Rebuild a full call from a carried cursor entry with merged activity.
/// The archive already holds this row (carried entries are only stored for
/// emitted calls), so this re-emit always takes the merge path; the fields
/// mirror `parse_model_completed` so a replay stays identical.
fn carried_call(
    carried: &CarriedCall,
    user_message: &str,
    prompt_chars: Option<u64>,
    tools: &[String],
    bash: &[String],
    refs: &[String],
) -> ParsedCall {
    // `user_message` arrives already truncated to 500 chars (as emitted);
    // `prompt_chars` carries the full pre-truncation length separately.
    let (truncated, transcript) = if user_message.is_empty() {
        (String::new(), None)
    } else {
        (
            jsonl::truncate_chars(user_message, 500),
            Some(user_message.to_string()),
        )
    };
    let mut call = ParsedCall {
        tool: config::TOOL_ID,
        model: carried.model.clone(),
        input_tokens: carried.input_tokens,
        output_tokens: carried.output_tokens,
        cache_creation_input_tokens: carried.cache_creation_input_tokens,
        cache_read_input_tokens: carried.cache_read_input_tokens,
        cached_input_tokens: carried.cached_input_tokens,
        reasoning_tokens: carried.reasoning_tokens,
        timestamp: carried.timestamp,
        dedup_key: carried.dedup_key.clone(),
        session_id: carried.session_id.clone(),
        project: carried.project.clone(),
        token_quality: TokenQuality::Exact,
        timestamp_quality: TimestampQuality::Exact,
        interaction_mode: InteractionMode::Unknown,
        tools: tools.to_vec(),
        bash_commands: bash.to_vec(),
        referenced_files: refs.to_vec(),
        user_message: truncated,
        prompt_chars,
        transcript_user: transcript,
        ..ParsedCall::default()
    };
    call.cost_usd = pricing::cost(&carried.model, &call, Speed::Standard);
    call
}

/// Second pass: stream the same range again, emitting one call per
/// `model_completed` against the state the first pass built.
fn emit_lines(
    path: &Path,
    start: u64,
    state: &mut ScanState,
    source: &SessionSource,
    seen: &mut HashSet<String>,
    calls: &mut Vec<ParsedCall>,
) -> Result<u64> {
    let mut file = fs::File::open(path)?;
    if start > 0 {
        file.seek(SeekFrom::Start(start))?;
    }
    let mut reader = BufReader::new(file);
    let mut consumed = start;
    // Response creation markers advance in file order; seed from the cursor
    // so a tail whose marker predates the offset still resolves.
    let mut current_response_id = state.current_response_id.clone();
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        let read = reader.read_until(b'\n', &mut buf)?;
        if read == 0 {
            break;
        }
        if !buf.ends_with(b"\n") {
            break;
        }
        consumed += buf.len() as u64;
        let raw = String::from_utf8_lossy(&buf);
        let line = raw.trim_end_matches(['\n', '\r']);
        if line.trim().is_empty() {
            continue;
        }
        let Ok(envelope) = serde_json::from_str::<Envelope>(line) else {
            continue;
        };
        if envelope.payload.get("kind").and_then(|k| k.as_str()) != Some("run") {
            continue;
        }
        let run_id = envelope
            .payload
            .get("run_id")
            .and_then(|r| r.as_str())
            .unwrap_or("");
        let event = envelope.payload.get("event").unwrap_or(&Value::Null);
        match event.get("kind").and_then(|k| k.as_str()) {
            Some("model_response_created") => {
                if let Some(response_id) = event.get("response_id").and_then(|r| r.as_str()) {
                    if !response_id.is_empty() {
                        current_response_id = response_id.to_string();
                    }
                }
            }
            Some("model_completed") => {
                if let Some(call) = parse_model_completed(
                    &envelope,
                    event,
                    source,
                    &state.workspace_root,
                    &state.session_model,
                    &state.stream_id,
                    state
                        .run_prompts
                        .get(run_id)
                        .map(String::as_str)
                        .unwrap_or(""),
                    state
                        .response_tools
                        .get(&current_response_id)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]),
                    state
                        .response_bash
                        .get(&current_response_id)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]),
                    state
                        .response_refs
                        .get(&current_response_id)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]),
                    seen,
                ) {
                    state
                        .call_trail
                        .push(ScanState::carry(&call, &current_response_id, run_id));
                    calls.push(call);
                }
            }
            _ => {}
        }
    }
    Ok(consumed)
}

/// FNV-1a of the up-to-`PROBE_BYTES` bytes ending at `offset`. An offset of
/// zero hashes nothing and yields the FNV basis, which is fine: offset zero
/// never resumes.
fn probe_hash(path: &Path, offset: u64) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let take = offset.min(PROBE_BYTES);
    file.seek(SeekFrom::Start(offset - take)).ok()?;
    let mut buf = vec![0u8; take as usize];
    file.read_exact(&mut buf).ok()?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in buf {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some(format!("{hash:016x}"))
}

/// Workspace root of the parent session for a `subagent/` log, or empty
/// when the log is not a subagent one or the parent is unreadable. Streams
/// the parent and stops at the first metadata record that names a root, so
/// a large parent file is never loaded into memory for this lookup.
fn parent_workspace_root(source: &SessionSource) -> String {
    let path = &source.path;
    let is_subagent = path
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        == Some(config::SUBAGENT_DIR);
    if !is_subagent {
        return String::new();
    }
    let Some(parent_log) = path
        .parent()
        .and_then(|child| child.parent())
        .and_then(|subagents| subagents.parent())
        .map(|parent| parent.join(config::SESSION_FILE))
    else {
        return String::new();
    };
    let Ok(file) = fs::File::open(&parent_log) else {
        return String::new();
    };
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(envelope) = serde_json::from_str::<Envelope>(&line) else {
            continue;
        };
        if envelope.payload.get("kind").and_then(|k| k.as_str()) != Some("metadata") {
            continue;
        }
        let root = envelope
            .payload
            .get("record")
            .and_then(|r| r.get("workspace_root"))
            .and_then(|r| r.as_str())
            .unwrap_or("");
        if !root.is_empty() {
            return root.to_string();
        }
    }
    String::new()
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
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn tool_path(args: Option<&Value>) -> Option<String> {
    tool_args_object(args)?
        .get("path")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

#[allow(clippy::too_many_arguments)]
fn parse_model_completed(
    envelope: &Envelope,
    event: &Value,
    source: &SessionSource,
    workspace_root: &str,
    session_model: &str,
    stream_id: &str,
    prompt: &str,
    tools: &[String],
    bash_commands: &[String],
    referenced_files: &[String],
    seen: &mut HashSet<String>,
) -> Option<ParsedCall> {
    let usage: Usage = serde_json::from_value(event.get("usage")?.clone()).ok()?;
    if usage.input_tokens == 0
        && usage.output_tokens == 0
        && usage.cache_write_tokens == 0
        && usage.cache_read_tokens == 0
        && usage.reasoning_tokens == 0
    {
        return None;
    }

    let mut model = event
        .get("model")
        .and_then(|m| m.as_str())
        .unwrap_or("")
        .to_string();
    if model.is_empty() {
        model = session_model.to_string();
    }
    if model.is_empty() {
        return None;
    }

    let dedup_key = if envelope.id.is_empty() {
        format!("{}:{stream_id}:{}", config::TOOL_ID, envelope.sequence)
    } else {
        format!("{}:{}", config::TOOL_ID, envelope.id)
    };
    if !seen.insert(dedup_key.clone()) {
        return None;
    }

    let timestamp = envelope
        .recorded_at
        .and_then(DateTime::<Utc>::from_timestamp_micros);
    let session_id = if stream_id.is_empty() {
        source
            .path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default()
    } else {
        stream_id.to_string()
    };
    let project = if workspace_root.is_empty() {
        source.project.clone()
    } else {
        workspace_root.to_string()
    };

    // Per Meta's token-counting docs, `cache_read_tokens` is a subset of
    // `input_tokens`, not an extra charge — so the cached prefix is
    // subtracted before billing input at the full rate (same shape as the
    // gemini parser). The cached leg is still preserved below for rates.
    let (user_message, prompt_chars, transcript_user) = if prompt.is_empty() {
        (String::new(), None, None)
    } else {
        (
            jsonl::truncate_chars(prompt, 500),
            Some(prompt.chars().count() as u64),
            Some(prompt.to_string()),
        )
    };
    let mut call = ParsedCall {
        tool: config::TOOL_ID,
        model: model.clone(),
        input_tokens: usage.input_tokens.saturating_sub(usage.cache_read_tokens),
        output_tokens: usage.output_tokens,
        cache_creation_input_tokens: usage.cache_write_tokens,
        cache_read_input_tokens: usage.cache_read_tokens,
        cached_input_tokens: usage.cache_read_tokens,
        reasoning_tokens: usage.reasoning_tokens,
        speed: Speed::Standard,
        timestamp,
        dedup_key,
        session_id,
        project,
        token_quality: TokenQuality::Exact,
        timestamp_quality: TimestampQuality::Exact,
        interaction_mode: InteractionMode::Unknown,
        tools: tools.to_vec(),
        bash_commands: bash_commands.to_vec(),
        referenced_files: jsonl::dedup_files(referenced_files.to_vec()),
        user_message,
        prompt_chars,
        transcript_user,
        ..ParsedCall::default()
    };
    call.cost_usd = pricing::cost(&model, &call, Speed::Standard);
    Some(call)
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
}
