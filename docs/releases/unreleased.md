# Unreleased

Changes that should be included in the next release go here. Keep this file current during normal development; move the relevant notes into `docs/releases/<version>.md` only when preparing a release.

## Added

- A **Today** period in the desktop app, terminal UI and reports. It covers the local calendar day from midnight until now and sits beside the rolling 24 hours. Press `0` to select it. Existing period shortcuts `1`–`5` are unchanged.

## Changed

- Tools, Quick view, the menu-bar summary and the terminal Usage page now show Today, from local midnight, instead of the last 24 hours. Their hourly charts use clock times and gain a point each hour. The sidebar orders tools by today’s calls.
- `tokenuse status` and the MCP `status` tool now count `today` from local midnight. It previously held the last 24 hours, so scripts that read `status --json` will see lower figures early in the day. The field names are unchanged.

## Fixed

- On macOS, a hidden Dock icon no longer comes back and stays when Stream Deck, Spotlight or Finder opens Token Use while it is already running.
- Periods now move on at local midnight even when no new usage has arrived. An app left open overnight could keep showing the previous day’s window until the next recorded call.

## Removed

No removals recorded yet.
