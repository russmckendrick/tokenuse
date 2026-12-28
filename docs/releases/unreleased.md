# Unreleased

Changes that should be included in the next release go here. Keep this file current during normal development; move the relevant notes into `docs/releases/<version>.md` only when preparing a release.

## Added

- **Social banner.** Export your headline totals as a PNG to post, at 1200 × 630 for link previews, 1080 × 1080 for square posts or 1080 × 1920 for stories. Project names never appear in the image or its filename. Choose it in the desktop picker, the TUI report picker or `tokenuse report`.

## Changed

- **Exports now look like the app.** The SVG, PNG, HTML, PDF and Excel cover open with the Overview landscape, with the peak marked. Rows show their trend, share and exact value. The activity heatmap and Trace ribbons use the app's colours in light and dark.
- Visual exports embed their fonts, so they look the same on every machine. These files are larger than before.
- HTML reports show the value for each period as you hover over the landscape. They still contain no scripts or remote resources.
- The activity pulse, token mix and task categories moved from the share image into the HTML and PDF reports.
- Shares below 0.1% now read `<0.1%` in visual reports instead of `0.0%`.

## Fixed

- **Commands rankings now count programs.** Lines from inline scripts, shell keywords and closing braces no longer appear as commands, and commands on their own lines, in loops and inside substitutions are now counted. This corrects existing history in the app and in reports without changing stored data.
- Excel exports no longer fail when a call has a prompt or shell command longer than Excel allows in one cell. The workbook shortens that cell. JSON and CSV keep the full text.
- Updated `zbus` to 5.19.1 to clear [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724), a fault that could cut a Linux build off from the system keychain service.

## Removed

No removals recorded yet.
