# Antigravity and Gemini CLI

[Google Antigravity](https://antigravity.google/) and legacy Gemini CLI sessions appear together as **Antigravity**. The adapter in `src/tools/gemini/` keeps the `gemini` tool ID so existing archive rows, pricing scopes, report filters and plan settings continue to work. The model column retains the model name, for example Gemini 4 Neon Medium.

Set `GEMINI_DIR` to replace the entire `~/.gemini` root for both formats. Run `tokenuse doctor` to check which roots contain sessions.

## Antigravity transcripts

The adapter checks `antigravity/brain/` and `antigravity-cli/brain/` beneath the root for this layout. It chooses one transcript per conversation.

| Relative path under each app directory | Purpose |
| --- | --- |
| `brain/<id>/.system_generated/logs/transcript_full.jsonl` | Preferred log with full turn text |
| `brain/<id>/.system_generated/logs/transcript.jsonl` | Compact fallback when the full log is absent. Text may be truncated. |
| `conversation_summaries.db` | Optional workspace mapping from the `conversation_summaries` table |

The importer skips chunk copies, raw conversation databases and generated artifacts. It reads only `conversation_id` and `workspace_uris` from the read-only summaries index. The first local file URI supplies the project. Without one, calls use `antigravity-workspace`. The `antigravity-v1` fingerprint includes the project, so a later mapping can update the project without repricing or duplicating calls.

### Step format

A synthetic user step and model response look like this.

```jsonl
{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","status":"DONE","created_at":"2026-12-12T09:00:00Z","content":"<USER_REQUEST>Run tests</USER_REQUEST>"}
{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-12T09:00:03Z","model":"gemini-4-neon-medium","input_tokens":300,"cache_read_tokens":4500,"output_tokens":80,"tool_calls":[{"name":"run_command","args":{"CommandLine":"cargo test"}}]}
```

- Each completed model planner response with a model and nonzero usage becomes one call. The example contributes 300 fresh input tokens, 4,500 cache reads and 80 output tokens. **Fresh input already excludes cache reads.** The parser also accepts a separate `cache_write_tokens` count when present.
- `created_at` supplies the time. The conversation directory supplies the session ID. The key `antigravity:<id>:<step_index>` stays the same if the full transcript replaces the compact one.
- The latest explicit user request supplies the prompt. Only request text and model reply content enter transcript search. Thinking, tool output, media and additional metadata stay out. Command and file metadata come from `CommandLine` and `Path` on matching tool calls.
- The original model ID selects the [API-equivalent price](../pricing.md) on the call date. A level suffix such as `-medium` can match the underlying model rate by prefix. This estimate does not measure subscription credits.

## Legacy Gemini CLI

Gemini CLI writes project-scoped chat session files under `~/.gemini/tmp/<project_hash>/chats/`. Recent builds use JSONL session files; older or exported sessions can appear as single JSON documents with the same top-level session metadata and `messages` array.

### Where the data lives

| Path | Notes |
| --- | --- |
| `~/.gemini/tmp/<project_hash>/chats/session-*.jsonl` | Current JSONL session format |
| `~/.gemini/tmp/<project_hash>/chats/session-*.json` | Older/exported JSON session format |

**Discovery rules** (`src/tools/gemini/discovery.rs`):
- Read direct child project directories under `~/.gemini/tmp/`.
- Scan each `<project_hash>/chats/` directory.
- Match files whose name starts with `session-` and whose extension is `.json` or `.jsonl`.
- Use `<project_hash>` as the fallback project label.

```mermaid
flowchart TD
    A[gemini tmp root] --> B[project hash dirs]
    B --> C[chats session files]
    C --> D{JSON or JSONL}
    D --> E[session metadata]
    E --> F[user messages update prompt preview]
    E --> G[gemini messages with tokens and model]
    G --> H[emit ParsedCall per message]
```

### Record format

The JSON format is a session object:

```jsonc
{
  "sessionId": "90a6c51d-c8dd-480c-a6a4-30b0265bb001",
  "projectHash": "project-hash",
  "startTime": "2026-05-01T18:34:30.869Z",
  "messages": [
    { "id": "u1", "type": "user", "content": "run tests" },
    {
      "id": "g1",
      "type": "gemini",
      "timestamp": "2026-05-01T18:34:40.000Z",
      "model": "gemini-2.5-pro",
      "tokens": { "input": 120, "output": 30, "cached": 20, "thoughts": 5 },
      "toolCalls": [
        { "name": "run_command", "args": { "command": "cargo test" } }
      ]
    }
  ]
}
```

The JSONL format stores the metadata as one line, followed by message lines. Lines with `$set` are ignored.

### Token & cost mapping

One `ParsedCall` is emitted for each Gemini/model message with both `tokens` and `model`.

| `ParsedCall` field | Source |
| --- | --- |
| `input_tokens` | `tokens.input` - `tokens.cached` |
| `output_tokens` | `tokens.output` + `tokens.tool` + any unallocated `tokens.total` remainder + `tokens.thoughts` |
| `cached_input_tokens` | `tokens.cached` |
| `cache_read_input_tokens` | `tokens.cached` |
| `cache_creation_input_tokens` | always `0` |
| `reasoning_tokens` | `tokens.thoughts` |
| `model` | message `model` |
| `timestamp` | message `timestamp`, falling back to session `startTime` |

Gemini reports cached tokens inside the input total, so the parser subtracts cached input before pricing while still preserving the cache-read bucket. Gemini 4 Carbon, Hydrogen and Neon read cached tokens at 5% of input. From December 1, 2026, Google routes Gemini 2.5 Pro to 3.8 Flash and Gemini 2.5 Flash to 3.5 Flash-Lite. From December 15, [Argon requests route to Carbon](https://aistudio.google.com/docs/changelog.md) at Carbon rates. The Gemini tool scope applies these rates by call date. See [Pricing and cache rates](../pricing.md).

### Tools / bash extraction

Gemini `toolCalls` names map to canonical tool labels:

| Gemini tool | Normalized |
| --- | --- |
| `read_file`, `ReadFile` | `Read` |
| `write_file`, `create_file`, `WriteFile` | `Write` |
| `edit_file`, `EditFile`, `replace` | `Edit` |
| `delete_file` | `Delete` |
| `list_dir`, `ListDir` | `LS` |
| `grep_search`, `search_files`, `SearchText` | `Grep` |
| `find_files` | `Glob` |
| `run_command`, `Shell` | `Bash` |
| `web_search` | `WebSearch` |
| anything else | passed through unchanged |

For `Bash`, the parser reads `args.command` or `args.cmd`, including JSON-encoded string arguments, and splits shell pipelines/separators with `tools::jsonl::split_bash_commands`.

### Deduplication

`dedup_key = format!("gemini:{session_id}:{message_id}")` when a message id exists.

If a message id is missing, the parser falls back to session id, timestamp, model, and token counts. Message-level keys let the archive import newly appended messages from an updated session file without duplicating earlier calls.

### Coach signals (archive v4 enrichment)

Gemini session files carry full message text and per-message timestamps, so the parser populates most of the coach enrichment fields.

| `ParsedCall` field | Source | Notes |
| --- | --- | --- |
| `prompt_chars` | latest user message `content` text length | Measured **before** the 500-char `user_message` truncation; the same user message keeps covering later Gemini replies in the turn |
| `response_chars` | Gemini message `content` text length | `0` when the message carries no text; thoughts exist only as token counts, never text, so nothing needs excluding |
| `code_blocks` | ``` fences in Gemini message `content` | Fence tag → language via `tools::jsonl::normalize_language`; merged per call by language; capped at 32 |
| `elapsed_ms` | Gemini message `timestamp` − latest user message `timestamp` | Uses the message's own timestamp only — never the session `startTime` fallback, which would time the wrong interval; dropped when either side is missing, non-positive, or ≥ 2 h |
| `is_canceled` | — | Always `false`: session files record no interrupt/abort events |
| `edited_files` / `referenced_files` | — | Always empty: `toolCalls[].args` are only read for Bash commands, not mined for file paths |

The adapter prefixes its source fingerprints with `gemini-v3-transcripts`; bumping that constant forces archived sessions back through the parser after an extraction change.

### Transcript capture (archive v7)

Each emitted call also stores its full turn text for Scrollback search: the latest user message `content` untruncated (unlike the 500-char display `user_message`) and the Gemini message's `content` text. Thoughts exist only as token counts in Gemini session files — there is no reasoning text to exclude. The text rides the two archive-only `ParsedCall` fields (`transcript_user` / `transcript_assistant`) into the archive's `transcripts` table during sync and is never loaded back into memory. The `gemini-v3-transcripts` fingerprint bump forces the one-time re-parse that backfills full text into existing archives.

### Known limitations

- Legacy Gemini CLI project names are project hashes unless future session files expose a real working directory.
- Neither transcript format supplies account quota windows. The adapter does not run a CLI or contact Google.
- Unknown future model names are displayed as their raw model string and priced through the normal pricing table fallback path.
