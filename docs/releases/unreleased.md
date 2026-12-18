# Unreleased

Changes that should be included in the next release go here. Keep this file current during normal development; move the relevant notes into `docs/releases/<version>.md` only when preparing a release.

## Added

- **Coach → Last 3 hours** compares recent interactive work with the previous three hours and offers session links and practical suggestions. Enable optional coaching notifications in Coach or Settings.
- **Analytics → Runway** projects monthly spend and lets you test a different daily pace against a local target.
- **Analytics → Parallel sessions** finds minutes shared by multiple sessions, shows their spend and opens the matching sessions.
- On macOS and Windows, left-click the tray icon for Quick View or right-click for the menu. The status bar and Jump to open the same Quick View, anchored to the menu-bar icon on macOS. Inspect hourly spend or calls alongside plan limits and active tools.
- **Settings → Preferences** can send a test coaching or usage notification with example data. Automatic alert preferences and cooldowns stay unchanged.

## Changed

- **Export report** previews the selected scope on desktop and explains sharing options in the TUI and CLI. HTML and PDF now include the activity pulse, work hours, parallel sessions, recorded AI output, rankings, spend trace and account limits when available. SVG, double-resolution PNG and Excel share a new overview.
- Excel adds native charts, numeric columns and filterable sheets. JSON, CSV and Excel include core tools, time buckets and call quality. Token totals now match the dashboard by counting reasoning separately. Capability spend is shared across invocations. Redaction also hides command rankings and sample project labels.

- Settings now groups controls by task, searches across tabs, shows plan shares and integration status, and keeps long paths and pricing warnings readable. Usage and coaching alerts have independent switches.
- Desktop navigation, selections and panels use tint and type weight in place of decorative top and side stripes. Coach and Quick View use the same interactive contours as Overview.
- Background particles rise and fade across landscape charts. The wave button on Overview pauses chart motion throughout the app.
- The sidebar hides unused tools by default and drops the call counts. Enable **Show all tools** in Preferences to see every tool.
- Settings sizes the notification preview to its text, explains why screen sharing can silence a test banner and animates the currency globe when reduced motion is off.
- Compare sessions by call count or cost in Parallel sessions.

## Fixed

- On macOS, left-clicking the status icon opens Quick View even when the system would normally open the menu. Right-click or Control-click for the menu.
- Quick View refresh now requests an archive refresh and the input figure is labelled as input.

## Removed

No removals recorded yet.
