# Unreleased

Changes that should be included in the next release go here. Keep this file current during normal development; move the relevant notes into `docs/releases/<version>.md` only when preparing a release.

## Added

- In desktop Analytics, open **What changed?** to see which projects, models, tools and sessions moved cost, calls or tokens since the previous period.
- Use **Model simulator** to estimate the cost of the same calls with another model. Pick a source model or all models and see pricing coverage. Your archive stays unchanged.
- Import [Muse Code](../development/tools/muse-code.md) sessions and subagents in the terminal and desktop. Late tool activity keeps repeated calls across syncs. Thanks to [anthonypdawson](https://github.com/russmckendrick/tokenuse/pull/9) for the contribution.
- In desktop Overview, choose **Replay day** to follow spend, calls, tokens and sessions through a local day. Skip idle time, jump to the most expensive minute or open a session and return to the same point.
- Import [Google Antigravity](../development/tools/gemini.md) conversations from local transcripts. Project names come from the local workspace index when available. Searches include user requests and replies.
- Try the [interactive desktop demo](https://tokenuse.app/#dashboard) with synthetic data. Follow project spend through Trace and Matrix, then search a transcript and inspect individual calls.

## Changed

- The Gemini tool now appears as **Antigravity**. Existing Gemini CLI history, filters, plan prices and the `gemini` tool ID carry over. Gemini model names stay the same.

## Fixed

- Linux desktop builds include the upstream fix for an unsafe string iterator in the GTK 3 dependency `glib` ([RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html)).
- CSV reports and dashboard exports quote formula-like text and add a leading tab to reduce accidental formula execution in spreadsheets. Plain signed numbers keep their original representation.
- Empty tool consoles in the terminal show their idle message across the full width.

## Removed

No removals recorded yet.
