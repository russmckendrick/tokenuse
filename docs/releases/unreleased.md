# Unreleased

Changes that should be included in the next release go here. Keep this file current during normal development; move the relevant notes into `docs/releases/<version>.md` only when preparing a release.

## Added

- Track Muse Code usage: local `session.jsonl` transcripts (including subagent logs) are ingested as exact per-model-call token usage, priced from new Muse Spark rows, and shown as a first-class tool across the TUI and desktop dashboard.

## Changed

No changes recorded yet.

## Fixed

- Muse Code session view: populate the calls table `tools` and `prompt` columns from `run started` prompts and `assistant_tool_calls_committed` tool calls instead of leaving them blank.

## Removed

No removals recorded yet.
