# Unreleased

Changes that should be included in the next release go here. Keep this file current during normal development; move the relevant notes into `docs/releases/<version>.md` only when preparing a release.

## Added

No additions recorded yet.

## Changed

- Token Use needs less memory for long histories on desktop, in the terminal and in the MCP server. Background refreshes now load only new or changed calls instead of a second copy of your whole history, and they finish sooner. Your totals, sessions and reports stay the same.

## Fixed

- `zbus` is updated to 5.19.2 and `zvariant` to 5.15.2 to clear [RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740) and [RUSTSEC-2026-0741](https://rustsec.org/advisories/RUSTSEC-2026-0741). On Linux, a faulty message from another program could use up memory or cut Token Use off from system services such as the keychain.

## Removed

No removals recorded yet.
