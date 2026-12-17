# Muse Code

The `muse-code` adapter imports local main sessions and delegated subagents. The initial format and fixtures came from [PR #9](https://github.com/russmckendrick/tokenuse/pull/9). Muse logs can contain prompts, command lines and file names. These become part of the local archive.

## Discovery

The default root is `~/.local/share/muse/sessions`. When set, `XDG_DATA_HOME` supplies the base directory before `muse/sessions`. The `MUSE_SESSIONS` override takes precedence over both and points directly at the sessions directory. Run `tokenuse doctor` to check discovery.

| Relative path | Contents |
| --- | --- |
| `YYYY/MM/DD/<id>/session.jsonl` | Main session |
| `YYYY/MM/DD/<id>/subagent/<child>/session.jsonl` | Delegated session |

Discovery skips symlink entries and unrelated files. The parser checks for regular files, including the parent log used for subagent metadata. It ignores malformed JSON, lines over 8 MiB and incomplete final records. An unfinished line is eligible again after the writer appends a newline. Timestamps outside years 1970–9999 are treated as undated to bound chart ranges.

## Events

Each newline-terminated record has an envelope ID, a sequence, an optional microsecond timestamp and a stream ID. For example, a completion might look like this.

```json
{
  "id": "example-3",
  "sequence": 3,
  "recorded_at": 1794511211509309,
  "stream": { "kind": "session", "id": "example-session" },
  "payload": {
    "kind": "run",
    "run_id": "example-run",
    "event": {
      "kind": "model_completed",
      "model": "muse-spark-1.3-contributor",
      "usage": {
        "input_tokens": 1200, "output_tokens": 150,
        "cached_tokens": 300, "cache_read_tokens": 300,
        "cache_write_tokens": 0, "reasoning_tokens": 32
      }
    }
  }
}
```

- `metadata.record` supplies `workspace_root` and fallback `model_id`. Subagents without a workspace inherit the parent’s workspace when available. The relative directory is the final project fallback.
- `started` supplies the prompt by run ID. A call keeps the first 500 characters and the prompt length. The full prompt is indexed once for a multi-step run. Assistant messages, tool output and reasoning text are excluded.
- `model_response_created` establishes the response ID for that run. A completion uses its explicit response ID when present or consumes the run’s current marker.
- `assistant_tool_calls_committed` associates activity by response ID. Arguments may be JSON objects or encoded JSON strings. The parser normalizes tool names, splits shell commands as text and collects read-file references. Commands never run and referenced files are never opened.
- `model_completed` produces one usage row when it has nonzero valid usage, a model and a stable identity. The sample above yields 900 fresh input, 300 cache-read and 150 output tokens. Cache writes and reasoning are recorded separately. The duplicate `cached_tokens` counter does not enter pricing. Each counter must fit an unsigned 32-bit integer and reads cannot exceed input.

The original model ID selects the local [price book](../pricing.md) rates, including separate Spark Contributor and Standard prices. The display registry groups these billing modes together. Muse exposes session, cache-read and read-file signals to Coach. Cancellation, elapsed time, edited files and subscription limits are unavailable.

## Sync and deduplication

The key is `muse-code:<envelope ID>`, falling back to `muse-code:<stream>:<sequence>`. A versioned file cursor stores the end of the last complete line, a short rewrite probe, the overlap offset and session metadata. It contains no prompt bodies or shell commands. Truncation, a probe mismatch or a new parser version starts a full parse.

On append the parser revisits up to eight recent run starts, then emits new completions and older completions with newly committed activity. A late commit whose marker predates the overlap triggers a full parse. Replayed tool batches with the same envelope ID are ignored. Repeated operations within a batch remain distinct, while file references are deduplicated. Archive updates preserve token counts and cost and only extend activity.

Bump `SOURCE_FINGERPRINT_VERSION` in `src/tools/muse_code/config.rs` when extraction changes. The cursor assumes append-only logs and its short probe cannot detect all in-place changes earlier in the file.
