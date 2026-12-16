# Codex

OpenAI Codex writes one JSONL "rollout" file per session under a year/month/day tree. Every entry has the shape `{ "timestamp": "...", "type": "...", "payload": { ... } }`; the first line is always a `session_meta` envelope and per-turn usage is reported via `event_msg` events of inner type `token_count`. Recent Codex builds also attach local rate-limit snapshots to those token-count events.

> Status: implemented (`src/tools/codex/`).

## Where the data lives

| Path | Notes |
| --- | --- |
| `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl` | One file per session |
| `~/.codex/archived_sessions/rollout-*.jsonl` | Sessions archived from the Codex UI (flat directory) |

**Env var override:** `CODEX_HOME` replaces `~/.codex`.

**Validation:** the parser reads the first line of each file and treats it as a Codex rollout only if `type == "session_meta"` and `payload.originator` contains `"codex"` (case-insensitive — the real desktop app emits `"Codex Desktop"`). Anything else is skipped to avoid ingesting unrelated JSONL.

**Discovery rules** (`src/tools/codex/discovery.rs`):
- Walk `sessions_root()` recursively (no max depth — the date tree is shallow).
- Match files whose name starts with `rollout-` and ends with `.jsonl`.
- Use the relative directory (`YYYY/MM/DD`) as the project label fallback.

```mermaid
flowchart TD
    A[codex sessions root] --> B[rollout jsonl files]
    B --> C[first line session_meta]
    C -->|originator contains codex| D[stream remaining entries]
    D --> E[turn_context updates current model]
    D --> F[response_item buffers tools and bash]
    D --> J2[event_msg user_message, agent_message or completed message item]
    J2 --> G
    D --> G[event_msg token_count]
    D --> I[event_msg rate_limits]
    E --> G
    F --> G
    G -->|derived usage is non-zero| H[emit ParsedCall]
    I --> J[emit LimitSnapshot]
```

## Record format

A rollout is heterogeneous JSONL. The interesting types:

```jsonc
// Envelope (must be the first line)
{ "timestamp": "2026-03-29T15:04:01.475Z", "type": "session_meta",
  "payload": { "id": "...", "cwd": "/Users/me/proj",
               "originator": "Codex Desktop", "model_provider": "openai" } }

// Model selection — emitted at the start and on every model change
{ "timestamp": "...", "type": "turn_context",
  "payload": { "model": "gpt-5.4", "approval_policy": "...", "sandbox_policy": { ... } } }

// Tool calls — payload.type is "function_call" or "custom_tool_call"; arguments is a JSON-encoded string
{ "timestamp": "...", "type": "response_item",
  "payload": { "type": "function_call", "name": "exec_command",
               "arguments": "{\"cmd\":\"cargo test\",\"workdir\":\"/Users/me/proj\"}",
               "call_id": "call_..." } }
{ "timestamp": "...", "type": "response_item",
  "payload": { "type": "custom_tool_call", "name": "apply_patch",
               "arguments": "{ ... }", "call_id": "call_..." } }
{ "timestamp": "...", "type": "response_item",
  "payload": { "type": "custom_tool_call", "name": "exec",
               "input": "const r = await tools.exec_command({cmd:\"cargo test\"}); ...",
               "call_id": "call_..." } }

// Usage events — info may be null on the very first emission of a session
{ "timestamp": "...", "type": "event_msg",
  "payload": { "type": "token_count",
               "info": { "last_token_usage":  { "input_tokens": 18193, "cached_input_tokens": 10624,
                                                "output_tokens": 371, "reasoning_output_tokens": 38,
                                                "total_tokens": 18564 },
                         "total_token_usage": { "input_tokens": 18193, "cached_input_tokens": 10624,
                                                "output_tokens": 371, "reasoning_output_tokens": 38,
                                                "total_tokens": 18564 },
                         "model_context_window": 258400 },
               "rate_limits": {
                 "limit_id": "codex",
                 "limit_name": null,
                 "primary": { "used_percent": 10.0, "window_minutes": 10080,
                              "resets_at": 1784793140 },
                 "secondary": null,
                 "credits": { "has_credits": false, "unlimited": false,
                              "balance": "0" },
                 "individual_limit": null,
                 "plan_type": "prolite",
                 "rate_limit_reached_type": null
               } } }
```

`rate_limits` is parsed even when `info` is null. The Limits page keeps the latest observed snapshot per `(tool, limit_id)` and displays its primary and secondary windows separately, for example `5h` and `weekly`. Codex may encode `credits.balance` as a JSON number, a numeric string such as `"0"`, or `null`; all three forms are accepted, while a non-numeric value is treated as an absent balance.

`response_item` names map to canonical tool labels:

| Codex `payload.name` | Normalized |
| --- | --- |
| `exec_command` | `Bash` |
| `read_file` | `Read` |
| `write_file`, `apply_diff`, `apply_patch` | `Edit` |
| `web_search` | `WebSearch` |
| anything else | passed through unchanged |

**MCP calls.** Codex records MCP tool invocations with the underlying tool name in `payload.name` and the server prefix in a separate `payload.namespace` field shaped like `mcp__<server>__`, e.g. `{"name":"search_graph","namespace":"mcp__codebase_memory_mcp__"}`. The parser joins the two into the canonical `mcp__<server>__<name>` form (matching how Claude Code stores MCP calls in a single string), so `aggregate_mcp` picks them up. Note that Codex namespaces use underscores in server names (e.g. `codebase_memory_mcp`) while Claude Code uses dashes (`codebase-memory-mcp`); the same logical server can therefore appear as two distinct rows in the MCP Servers panel — this mirrors how each tool emits the data and is intentional.

Newer Codex Desktop builds wrap tool orchestration in a `custom_tool_call` named `exec`. Its `input` field is JavaScript containing calls such as `tools.exec_command(...)` and `tools.mcp__codebase_memory_mcp__search_graph(...)`. The adapter treats that wrapper as transparent: it scans executable JavaScript while ignoring strings and comments, records each nested tool, and extracts `cmd` string literals from nested shell calls.

## Token & cost mapping

One `ParsedCall` is emitted per `event_msg/token_count` whose usage is non-null and non-zero. Prefer cumulative `info.total_token_usage` when present: the parser subtracts the previous cumulative total in the same rollout and uses the delta. This avoids double-counting duplicate token-count snapshots that repeat the same cumulative total with a different timestamp. If Codex only writes `info.last_token_usage`, the parser uses that as a fallback.

Token usage and optional rate-limit metadata are deserialized independently. A malformed or newly changed `rate_limits` field therefore cannot suppress the call, session, token, or cost data carried by the same event.

| `ParsedCall` field | Source |
| --- | --- |
| `input_tokens` | `usage.input_tokens` − `usage.cached_input_tokens` |
| `output_tokens` | `usage.output_tokens` + `usage.reasoning_output_tokens` |
| `cached_input_tokens` | `usage.cached_input_tokens` |
| `cache_read_input_tokens` | `usage.cached_input_tokens` (priced as cache read) |
| `cache_creation_input_tokens` | always `0` (OpenAI doesn't expose cache writes) |
| `reasoning_tokens` | `usage.reasoning_output_tokens` |
| `model` | most recent model hint from `turn_context`, `token_count.info`, or payload metadata; `"gpt-5"` if none has appeared yet |
| `speed` | always `Speed::Standard`. The parser does not infer a service tier from session settings. |

Model breakdown labels preserve the complete GPT identifier. For example, `gpt-5.6-sol` is displayed as `GPT-5.6 Sol`, and `gpt-5.3-codex-spark` as `GPT-5.3 Codex Spark`. Each suffix segment is title-cased instead of matching a broad prefix, so new GPT variants do not collapse into a generic `GPT-5` label.

**Critical quirk:** OpenAI reports cached tokens **inside** `input_tokens`. The parser subtracts `cached_input_tokens` before pricing or the cache read would be double-billed.

GPT-6.1 Sol and Terra, GPT-6.2 Astra and Sol, and GPT-6.3 Astra charge 5% of input for cache reads. GPT-5.6 and the original GPT-6 models charge 10%. The books use the 30-minute cache-write price of 1.25× input. The default estimate uses the short-context tier. An explicit Fast or Ultrafast model id can select a separate row. Archive versions 9, 10 and 12 correct stored costs only when the old fallback formula and the model's launch date match. The internal `codex-auto-review` id remains visibly fallback-priced because OpenAI does not publish the reviewer's routed model or token rate; it is not guessed as Astra or Sol. See [Pricing and cache rates](../pricing.md).

**Reasoning tokens** are folded into `output_tokens` and priced at the output rate, matching the bundled snapshot schema (which has no separate reasoning rate). They are also preserved in `reasoning_tokens` for future per-rate breakouts.

## Deduplication and forked sessions

Keys are addressed by **session lineage**, not file path:

```text
dedup_key = format!("codex:{root_id}:{in}:{cached}:{out}:{reasoning}:{total}")   // cumulative totals present
dedup_key = format!("codex:{root_id}:last:{timestamp}:{in}:{cached}:{out}:{reasoning}")  // last-usage fallback
```

`root_id` is `session_meta.payload.forked_from_id` when present, else `payload.id`, else the file stem. Rollouts forked in the Codex UI replay the parent session's history into the new file with rewritten timestamps; because replays copy the cumulative totals verbatim, a content-addressed key under the parent's namespace collides with the parent's rows no matter which file carries the event. Two defenses work together:

- **Fork cutoff:** in a forked rollout, `token_count` events stamped within 5 seconds of the `session_meta` timestamp are the replay being written out. They advance the cumulative delta state (so post-fork deltas stay correct) but emit nothing — this also covers replays whose parent file has been deleted.
- **Key collision:** replayed events past the cutoff produce the parent's own keys and are dropped by the shared `seen` set or the archive's unique `(tool, dedup_key)` constraint.

Duplicate `token_count` snapshots with unchanged cumulative totals are skipped before deduplication because their derived usage delta is zero. Skipped duplicate snapshots also clear pending tool buffers so tool attribution cannot leak into the next emitted call.

**Archive migration:** every emitted call carries the legacy path-based key(s) it replaces (its own pre-v6 key plus any dropped replays') in the transient `superseded_dedup_keys` list. On insert, the archive deletes those legacy rows in the same transaction and — when the replaced row is the same event (token buckets match) — the fresh row inherits its import-time `cost_usd`, so re-keying never silently reprices history. A forked rollout that contains no post-fork usage emits nothing, and any legacy replay rows from such files remain until the fork does new work; this is rare and self-heals.

## Tools / bash extraction

`response_item` entries between successive `token_count` events are accumulated into `tools` (and `bash_commands` for direct or nested `exec_command`). Direct arguments are JSON-decoded; nested JavaScript `cmd` string literals are decoded by the lightweight wrapper scanner. Both paths split the command via `tools::jsonl::split_bash_commands`. On each emitted `ParsedCall` the buffers are drained (so the next turn starts empty); skipped zero-delta token snapshots and duplicate `token_count` entries that lose to the `seen` dedup set also clear the buffer to avoid leaking tool calls into the following turn.

```mermaid
flowchart LR
    A[response_item] --> B[normalize tool name]
    A -->|exec_command| C[decode arguments json]
    A -->|exec wrapper| H[scan nested tools and cmd strings]
    C --> D[split_bash_commands]
    H --> D
    H --> E
    B --> E[pending tools]
    D --> F[pending bash]
    E --> G[next token_count emits ParsedCall]
    F --> G
```

## Coach signals (archive v4 enrichment)

The parser tags rollouts launched by `codex exec` (`session_meta.payload.originator == "codex_exec"` or `payload.source == "exec"`) with `interaction_mode = headless`. Coach excludes these scripted runs from interactive practice. The parser reads `payload.source` as an untyped value because newer builds write objects there.

These `event_msg` records enrich the next emitted call, except for aborts which mark the previous call. The parser also handles [completed message items](#transcript-capture-archive-v7) from newer rollouts.

```jsonc
{ "type": "event_msg", "payload": { "type": "user_message", "message": "please fix the tests\n" } }
{ "type": "event_msg", "payload": { "type": "agent_message", "message": "Fixing:\n```rust\n...\n```", "phase": "commentary" } }
{ "type": "event_msg", "payload": { "type": "turn_aborted", "turn_id": "...", "reason": "interrupted", "duration_ms": 13921 } }
{ "type": "event_msg", "payload": { "type": "patch_apply_end", "call_id": "...", "success": true,
    "changes": { "/abs/path/file.rs": { "type": "update", "unified_diff": "@@\n+added line\n-removed\n" } } } }
```

| `ParsedCall` field | Source | Notes |
| --- | --- | --- |
| `user_message` / `prompt_chars` | `user_message.message` or completed `UserMessage` text (trimmed) | Truncated to 500 chars for display; `prompt_chars` keeps the full length. Codex session details now show prompts |
| `response_chars` | Total length of `agent_message` and completed `AgentMessage` text since the last emitted call | Excludes reasoning. Rounds without an agent message yield `None` |
| `elapsed_ms` | `token_count` timestamp minus the latest user message timestamp in either format | Dropped when non-positive or ≥ 2 h |
| `is_canceled` | `turn_aborted` | Marks the last **emitted** call of the rollout; an abort before any usage was recorded is lost |
| `code_blocks` | Fenced code in assistant messages from either format and added lines (`+`, excluding `+++` headers) in successful `patch_apply_end` diffs | Language comes from the fence tag or file extension. Blocks are merged by language per call and capped at 32 |
| `edited_files` | `patch_apply_end.changes` keys, only when `success` | Deduped, capped at 64. Failed patches record nothing |

`apply_patch` function-call arguments are **not** parsed for file paths — `patch_apply_end` carries the authoritative applied result, including files the patch actually touched. Rollouts old enough to lack these events simply leave the enrichment fields `NULL`/empty.

The adapter's source fingerprint is `codex-v9-completed-messages`. Version 6 introduced [lineage-based deduplication](#deduplication-and-forked-sessions), version 7 captured transcripts, version 8 identified headless sessions and version 9 added completed message items. The next archive sync reprocesses available rollout files. It keeps the existing usage keys and fills missing searchable text. Deleted source files cannot be reconstructed.

## Transcript capture (archive v7)

Legacy rollouts provide `event_msg` events named `user_message` and `agent_message`. Newer rollouts use `event_msg` with `payload.type = "item_completed"`. The parser recognises `item.type` values `UserMessage` and `AgentMessage` and reads the `text` or `Text` parts of `item.content` in order. Adjacent copies of the same assistant message in the two formats count once. Reasoning, tool output, images and injected context in raw response items stay outside transcript search.

Each emitted call carries the latest full user message and the assistant messages accumulated since the previous call in `transcript_user` and `transcript_assistant`. Sync writes those fields to `transcripts`. The dashboard loads only the shortened prompt for call details. Full-text queries read excerpts directly from the archive.

## Known limitations

- Files use UTC timestamps with millisecond precision — `chrono::DateTime::parse_from_rfc3339` is sufficient.
- `payload.cwd` from `session_meta` is the only reliable project signal; absent that, the parser falls back to the `YYYY/MM/DD` discovery label.
- Codex rolls models mid-session via `turn_context`; the parser tracks the most-recently-set model so each turn is priced correctly. Variants such as `gpt-5.4` resolve through the pricing table's exact, alias, prefix, or fallback lookup path.
- Some Codex builds spell cached input as `cache_read_input_tokens` rather than `cached_input_tokens`; both names map to the same cache-read bucket.
- Cache-creation tokens are not exposed by OpenAI, so `cache_creation_input_tokens` is always zero. The "Cache Written" tile will read 0 for Codex.
- Limit snapshots are not live API reads. They are the latest local values Codex wrote to session JSONL, imported during archive sync.
