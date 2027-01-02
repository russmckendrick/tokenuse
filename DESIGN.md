---
version: "beta"
name: "Token Use Console"
description: "A dense dark design system for a token usage analytics dashboard, with a shared root and two deliberately diverged tracks: terminal (TUI) and desktop (Tauri + Svelte)."
colors:
  primary: "#FF8F40"
  secondary: "#62A6FF"
  tertiary: "#4CF2A0"
  surface: "#202438"
  neutral: "#25293D"
  on-surface: "#CBD4F2"
  muted: "#A1A7C3"
  warning: "#FFD60A"
  error: "#FF5F6D"
  cyan: "#4DF3E8"
  magenta: "#F05AF2"
  bar-empty: "#292D42"
  providers:
    anthropic: "#D97757"
    openai: "#9FB8AD"
    google: "#8AB4F8"
    github: "#8B949E"
    cursor: "#7A7FEE"
    xai: "#C8CDD8"
    other: "#A1A7C3"
typography:
  display:
    fontFamily: "JetBrains Mono, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "18px"
    fontWeight: 700
    lineHeight: 1.2
  panel-title:
    fontFamily: "JetBrains Mono, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "16px"
    fontWeight: 700
    lineHeight: 1.25
  body:
    fontFamily: "JetBrains Mono, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "15px"
    fontWeight: 500
    lineHeight: 1.35
  label:
    fontFamily: "JetBrains Mono, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "14px"
    fontWeight: 600
    lineHeight: 1.25
rounded:
  none: "0px"
  sm: "2px"
  md: "4px"
spacing:
  xs: "1px"
  sm: "2px"
  md: "4px"
  lg: "8px"
  xl: "12px"
desktop:
  typography:
    ui:
      fontFamily: "Inter, system-ui, -apple-system, Segoe UI, sans-serif"
      fontSize: "13px"
      fontWeight: 500
      lineHeight: 1.4
    heading:
      fontFamily: "Inter, system-ui, -apple-system, Segoe UI, sans-serif"
      fontSize: "13px"
      fontWeight: 600
      lineHeight: 1.3
      letterSpacing: "0.01em"
    label:
      fontFamily: "Inter, system-ui, -apple-system, Segoe UI, sans-serif"
      fontSize: "11px"
      fontWeight: 600
      lineHeight: 1.2
      letterSpacing: "0.06em"
      textTransform: "uppercase"
    body:
      fontFamily: "Inter, system-ui, -apple-system, Segoe UI, sans-serif"
      fontSize: "13px"
      fontWeight: 400
      lineHeight: 1.5
    numeric:
      fontFamily: "JetBrains Mono, SFMono-Regular, Menlo, Consolas, monospace"
      fontFeatureSettings: "'tnum' 1, 'zero' 1"
    display-lg:
      fontFamily: "JetBrains Mono, SFMono-Regular, Menlo, Consolas, monospace"
      fontSize: "20px"
      fontWeight: 700
      lineHeight: 1.15
      fontFeatureSettings: "'tnum' 1, 'zero' 1"
    display-xl:
      fontFamily: "JetBrains Mono, SFMono-Regular, Menlo, Consolas, monospace"
      fontSize: "28px"
      fontWeight: 700
      lineHeight: 1.1
      fontFeatureSettings: "'tnum' 1, 'zero' 1"
  sidebar:
    width: "184px"
    width-collapsed: "55px"
    item-height: "34px"
    icon-size: "16px"
  lists:
    panel-max-height: "480px"
  charts:
    grid: "#292D42"
    axis-label-size: "10px"
    series:
      - "{colors.primary}"
      - "{colors.cyan}"
      - "{colors.secondary}"
      - "{colors.tertiary}"
      - "{colors.magenta}"
      - "{colors.warning}"
      - "{colors.error}"
      - "{colors.muted}"
  rounded:
    none: "0px"
    sm: "3px"
    md: "3px"
  spacing:
    xs: "2px"
    sm: "4px"
    md: "8px"
    lg: "12px"
    xl: "16px"
    "2xl": "24px"
    "3xl": "32px"
  elevation:
    popover: "0 1px 0 rgba(255,255,255,0.04) inset, 0 8px 24px rgba(0,0,0,0.35)"
  motion:
    durations:
      fast: "120ms"
      base: "180ms"
      slow: "280ms"
    easings:
      standard: "cubic-bezier(.2,.8,.2,1)"
      accel: "cubic-bezier(.4,0,1,1)"
      decel: "cubic-bezier(0,0,.2,1)"
components:
  app-surface:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{typography.body}"
    rounded: "{rounded.none}"
    padding: "{spacing.sm}"
  brand-title:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.primary}"
    typography: "{typography.display}"
    rounded: "{rounded.none}"
    padding: "{spacing.xs}"
  dashboard-panel:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.on-surface}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    padding: "{spacing.md}"
  desktop-sidebar:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{desktop.typography.ui}"
    rounded: "{desktop.rounded.none}"
    padding: "{desktop.spacing.md}"
  desktop-panel:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.on-surface}"
    typography: "{desktop.typography.body}"
    rounded: "{desktop.rounded.md}"
    padding: "{desktop.spacing.lg}"
  summary-panel:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.primary}"
    typography: "{typography.display}"
    rounded: "{rounded.sm}"
    padding: "{spacing.md}"
  desktop-kpi-tile:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.on-surface}"
    typography: "{desktop.typography.display-xl}"
    rounded: "{desktop.rounded.md}"
    padding: "{desktop.spacing.lg}"
  desktop-status-bar:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.muted}"
    typography: "{desktop.typography.label}"
    rounded: "{desktop.rounded.none}"
    padding: "{desktop.spacing.xs} {desktop.spacing.lg}"
  desktop-status-toast:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.muted}"
    typography: "{desktop.typography.label}"
    rounded: "999px"
    padding: "{desktop.spacing.sm} {desktop.spacing.lg}"
  info-panel-title:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.secondary}"
    typography: "{typography.panel-title}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  success-panel-title:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.tertiary}"
    typography: "{typography.panel-title}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  warning-panel-title:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.warning}"
    typography: "{typography.panel-title}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  danger-panel-title:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.error}"
    typography: "{typography.panel-title}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  cyan-panel-title:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.cyan}"
    typography: "{typography.panel-title}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  magenta-panel-title:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.magenta}"
    typography: "{typography.panel-title}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  muted-label:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.muted}"
    typography: "{typography.label}"
    rounded: "{rounded.none}"
    padding: "{spacing.xs}"
  heatbar-empty:
    backgroundColor: "{colors.bar-empty}"
    textColor: "{colors.on-surface}"
    typography: "{typography.label}"
    rounded: "{rounded.none}"
    padding: "{spacing.xs}"
---

## Overview

Token Use is a local-only console for people who care about token spend, model behavior, and rate-limit headroom. The interface is dark, dense, and calm, with bright terminal accents used as structural signposts rather than decoration. The desired response is quick orientation: costs, calls, hot spots, and utilisation readable at a glance.

The system has a shared root and **two deliberately diverged tracks**:

- **TUI track** — the terminal renderer. A dense single-dashboard operator console: strict monospace, square corners, flat depth, no animation, three tabs (Overview, Deep Dive, Usage) plus Config and Session sub-pages. Everything below this overview that is not explicitly under "Desktop Track" applies to the TUI.
- **Desktop track** — the Tauri + Svelte app uses a collapsible sidebar and a local light or dark preference. The desktop palette lives in `desktop/src/styles/tokens.css`. Dark uses charcoal surfaces and warm white text. Light uses a white canvas, cool grey rails and navy text. Active controls use orange in dark mode and indigo in light mode. Every chart uses theme tokens.

The Rust core is the data and query layer both tracks render from. It owns filters, aggregation, the model registry (canonical model names, providers, families), and memoized query results.

The brand mark is the orange bars symbol from `desktop/tokenusebars.svg`. Desktop chrome pairs the bars-only mark with the product name `Token Use`; reserve `tokenuse` for command names, package identifiers, URLs, and other literal technical strings.

## Shared Foundation

### Colors

- **Primary (#FF8F40):** active states, summary borders, brand title text, command keys, and the spend series.
- **Secondary (#62A6FF):** informational panels and secondary series.
- **Tertiary (#4CF2A0):** successful or efficient usage signals.
- **Warning (#FFD60A):** money values and metrics that need attention.
- **Error (#FF5F6D):** risk, saturation, and the hot end of heat ramps.
- **Cyan (#4DF3E8) and Magenta (#F05AF2):** secondary category accents for tools, models, and MCP-like surfaces.
- **Surface and Neutral:** layered dark blue-gray backgrounds; use borders and colour in the terminal and directional light and depth on desktop.
- **Provider accents** (`colors.providers`): one muted brand-adjacent accent per model provider — Anthropic clay, OpenAI sage, Google blue, GitHub gray, Cursor violet, xAI silver. Tuned to sit quietly on the dark surface; they identify, never decorate. Desktop-only; the TUI keeps its five-color accent set.
- **Brand bars:** the icon may use a warm orange gradient within the primary family, but this gradient is limited to the app icon and bars mark.

### Data-derived names

Model names, provider names, and family names come from the model registry (`src/models/registry.json`) and are data, not copy. Panel titles, empty states, and every other shipped string live in `src/copy/copy.json`.

### Density values

Both tracks favor information density over whitespace: right-aligned numerics, left-aligned labels, tabular figures, one-pixel borders. The desktop relaxes density only in hero bands (KPIs, page headers, hero charts) — tables stay tight everywhere.

## TUI Track

The terminal experience is unchanged in philosophy: a compact operator console rendered with native TUI widgets.

- Strict monospace (JetBrains Mono stack), square or nearly square corners (2–4px max), flat depth, no animation, no shadows.
- Tab strip: **Overview, Deep Dive, Usage**. Config and Session are sub-pages reachable from any tab. Footer command hints stay visible at all times.
- Panels use one-pixel borders, a colored title, and dense table content. The summary panel uses the primary border and brighter numeric emphasis.
- Heat bars use stepped color ramps to imply magnitude; gradients are reserved for the brand asset.
- Bold is reserved for the brand title, panel titles, active navigation, and important numeric values. No display-scale type inside the dashboard.
- Layout is a high-density grid with thin gaps and fixed-height summary/nav/footer bands; panels preserve predictable column alignment at common terminal widths, truncating long labels before hiding key metrics.

## Desktop Track

The desktop track inherits the shared foundation and is otherwise its own application. It must read as a native analytics tool — Linear-calm chrome around chart-forward pages — not as a themed web page and not as a terminal emulator.

### Desktop themes

Use `desktop/src/styles/tokens.css` for the desktop palette and `desktop/src/charts/colors.ts` for stable tool and provider accents. Dark mode uses graphite surfaces, warm orange selections and light text. Light mode uses white plots, cool grey chrome, navy text and indigo selections. The brand bars remain orange. The pulse, flow and orchid chart ramps each have light and dark variants. Keep contrast in the line, marker, text and focus outline even where the fill fades away.

### Typography

Dual-font system. Inter (variable, 400/500/600/700) is the UI font; JetBrains Mono is for numbers, IDs, paths, and table data cells. Both are bundled via `@fontsource` — the app never reaches a font CDN at runtime.

- **`desktop.typography.ui`** — base 13px Inter for nav, buttons, dropdown labels, prose.
- **`desktop.typography.heading`** — 13px Inter 600 for panel titles and section headings.
- **`desktop.typography.label`** — 11px Inter 600 uppercase with letter-spacing for KPI labels, table headers, status bar text.
- **`desktop.typography.body`** — 13px Inter 400 for descriptions and modal copy.
- **`desktop.typography.numeric`** — JetBrains Mono with `tabular-nums slashed-zero` for costs, counts, durations, IDs, paths.
- **`desktop.typography.display-lg` (20px) and `display-xl` (28px)** — JetBrains Mono hero numerics. Reserved for the Overview KPI band and per-page hero numbers. Never inside tables, never for prose.

Use the `.mono` utility class (or `font-family: var(--font-mono)`) on any cell or span containing a number or identifier.

### Sidebar rail

The 184px rail collapses to 55px from the brand block in the top toolbar. The toolbar also carries Back, Forward, breadcrumbs, Jump to, refresh, the theme toggle and report export.

- Usage groups Overview, Analytics and Coach. Breakdowns groups Projects, Models and Tools. Flow groups Trace and Matrix. History groups Sessions and Transcript search. Settings stays at the foot.
- Tools opens today's activity across the fleet and exposes individual tools ordered by calls, with a separate disclosure control.
- Use a 16px monochrome icon and a 13px label in each 34px row. Accent text and a quiet background tint identify the current item. Collapse and theme choices persist locally.

### Page anatomy and scrolling

The shell is fixed (sidebar + status bar); each page scrolls vertically on its own. No page may scroll horizontally — wide tables scroll inside their panel.

Sibling cards in the same grid row are always equal height: the tallest card sets the row and every other card stretches to match, so each band ends on one flush bottom edge — no ragged card bottoms, ever. Stretched cards keep their content top-anchored and let calm surface show below; they never pad with filler to fake fullness. Data-list panels cap at 480px; once capped, the panel body owns vertical scrolling and keeps its table header sticky. A capped list may stretch up to its cap to match the row but never drives the row taller than 480px — do not compose a row that pairs a taller-than-cap panel with a capped list, since the cap would break the flush edge.

- **Page controls** keep the period visible and place applicable tool, project and sort controls in Filters. Show any active tool or project scope next to the trigger. Keep refresh and export in the global toolbar.
- Grid zones below the header use `desktop.spacing.xl` between sibling panels and `2xl` between unrelated sections; `3xl` is page padding only.
- Use open sections where the heading and content already form a group. Panels use `desktop-panel` proportions, 3px corners and neutral hairline borders. Never stack a card inside a card.

### Expanding an analytical page

More available data should produce better information architecture, not a taller pile of cards. The Coach workspace is the reference: it keeps one shared filter context, gives distinct analytical jobs their own views, leads each view with orientation, and keeps evidence visible beside the selected item. These rules apply whenever an existing desktop page gains substantial new detail.

#### Choose the smallest structure that fits

Use this escalation order. Move to the next level only when the current level would mix different user questions or make the primary view cramped.

1. **Extend the existing panel** when the new value answers the same question, uses the same filters and grain, and can be read without another heading.
2. **Add a full-width section** when the material is a distinct comparison or trend but still belongs to the same task. A section gets one heading, an optional one-line hint, and one dominant visual or explorer.
3. **Add a local subview** when one analysis has mutually exclusive representations of the same measure, such as language/model/project or hours/calendar/projects. Use a compact segmented control inside the owning section.
4. **Add a page-level tab** when the content is a stable workflow with its own summary, analysis, and detail state. Tabs receive the full content width; they do not squeeze independent workspaces into columns merely to avoid navigation.
5. **Add a route** only when the content has a different primary entity, navigation identity, or filter model and should be directly reachable from the sidebar.

Page-level tabs are for durable jobs, not two small display toggles. Prefer four or fewer; five is the practical maximum before the information architecture needs another pass. Local subviews never masquerade as page tabs. Do not use accordions or expanding cards for primary analytics, evidence, timelines, or ranked data; expansion changes surrounding geometry, hides comparison context, and makes scanning unpredictable. Accordions are reserved for optional explanatory or configuration help.

#### Layer detailed views consistently

An expanded page follows this reading order:

1. **Shared toolbar** — page title and authoritative period/tool/project/sort controls, followed by refresh and export.
2. **View navigation** — full-width page tabs when the page owns multiple workflows.
3. **Orientation** — four to six comparable KPIs or one clear hero summary. Do not repeat a large page-wide hero on every analytical tab.
4. **Primary analysis** — the trend, comparison, or explorer that answers the tab's main question. Give it the full width when labels, time, or selection matter.
5. **Detail and evidence** — a persistent inspector, master/detail workspace, or selected-interval summary that explains the primary analysis without opening an overlay.
6. **Secondary breakdowns** — ranked lists and alternate dimensions below the primary analysis, not competing beside it for hero space.

Each section must have one clear question. If its title, hint, KPIs, and chart describe different grains or entities, split it. A page may be long when the sequence is coherent; it may not be cramped. Vertical scrolling is preferable to shrinking charts, truncating evidence, or fitting three unrelated panels across one row.

#### Summary and KPI guardrails

- Reuse the shared KPI band/tile patterns. Do not invent a new card treatment for each page.
- Keep a KPI row to four to six measures with comparable visual weight. A metric needs a short label, a prominent value, and at most one qualifying line.
- KPIs orient the analysis below them: total, active population, average, peak, and dominant dimensions are a useful sequence. Avoid vanity metrics that have no corresponding detail.
- A KPI must be computed from the complete filtered dataset. Never derive totals, active counts, averages, or peaks from a display-capped `Top N` array.
- If a list is capped for rendering, label it as ranked/Top N and keep its cap separate from the summary and chart data contracts.
- Sibling panels in a shared row are always equal height — the row stretches every card to its tallest member (see Page anatomy and scrolling). Choose row partners so the symmetry reads as intentional: pair panels of comparable content volume, and let a shorter list end with calm empty surface below its rows rather than filler content.

#### Filters, time, and data integrity

- The sticky page toolbar is the single source of truth for period, tool, project, and page sort. Contextual controls sit before refresh/export and collapse to icon + current value at compact widths. Do not repeat global filters inside a tab.
- Local controls may change representation or selection, but never silently override the shared filter context. Their scope must be obvious from placement inside the owning section.
- Every page-scoped query key includes every global input that changes its data, including data generation and currency where relevant. A filter change must produce a new payload and a visibly appropriate chart domain.
- Backend payloads carry the complete data required by summaries and trends. Frontend display limits are for ranked lists only; they must never truncate a time range or become an accidental analytics boundary.
- Time charts preserve the selected range, including zero-activity buckets, so sparse data does not collapse into uniformly spaced active points. The first and last buckets must frame the actual filter period.
- Resolution should produce a readable timeline rather than a fixed number of recent active rows. Use finer buckets for short periods and aggregate long history to a coarser grain. Coach AI Output is the canonical mapping: 30-minute/Today and 24 Hours, hourly/7 Days, daily/30 Days and This Month, monthly/All Time.
- Titles, legends, rolling windows, axis labels, selected details, and accessibility labels all change with the grain. A monthly chart cannot retain “By day” or “3-day average” copy.
- All Time begins with the oldest available signal for that measure, not the oldest row from an unrelated dataset. If a parser or tool cannot provide the signal historically, state that limitation rather than implying zero.
- On payload change, preserve a selected item only when the same identity still exists. Otherwise select the newest interval or first ranked item. Never leave a detail pane describing data outside the active filter.

#### Drill-down and exploration

- Summaries that name an actionable item should navigate to its exact detail, not merely open the destination tab. Priority Findings demonstrates the pattern: clear incompatible local filters, select the rule, then activate Findings.
- Master/detail is the default for evidence-rich collections. Keep the stable list visible, select rows without expanding them, and use the adjacent inspector for rationale, metrics, actions, and samples.
- Use real buttons for selectable cards, chart marks, rows, and tabs. Provide hover, active, focus-visible, keyboard, and `aria-selected`/`aria-pressed` states as appropriate.
- A click should reveal more precision, not merely repeat the visible label in a modal. Overlays are for transient actions; analytical detail stays in the page whenever space permits.
- Selection is a view state, not a layout mode. Selecting an item must not resize neighboring rows, move controls, or collapse the comparison set.

#### Entity drill-in routes

Projects and Models are the reference implementations. When an entity (a project, a model, a session) earns its own detail page, the whole app follows one pattern:

- **Every row that names the entity is a link.** A ranked table naming projects navigates to the project page; a table naming models navigates to the model page — on every page that renders the shared table component, not just the entity's own index. Cross-links are expected: the model page's By Project rows open project pages and vice versa.
- **Detail pages open with an origin-aware back chip.** The first element of the page is the session-view back affordance (`←` + the originating page's title). Opening a drill-in records the current route and scroll position; back returns there and restores scroll — it does not dump the user on the entity's index when they arrived from Overview. Chained drill-ins (project → model → project) unwind step by step.
- **`Esc` pops a drill-in** after call detail, modals, and session, in that order. Plain navigation (sidebar, tabs, nav keys) ends the trail; the session sub-route preserves it across its round trip.
- **The index stays the canonical home.** The sidebar item always leads to the index; the drill-in is a sub-route of it (`Route.project`, `Route.model`), never a separate sidebar entry.

#### Responsive behavior for expanded pages

- Preserve the information hierarchy as width decreases. Collapse toolbar labels before removing context; reduce columns before hiding metrics.
- KPI bands step down predictably (for example six→three→two columns). Values and labels remain aligned and readable; they do not become horizontally scrolling cards.
- Full-width page tabs remain one coherent tab rail. If labels no longer fit, shorten copy or use the established icon + label treatment; do not wrap the rail into a button cluster.
- Master/detail explorers become a narrower split or a list followed by detail at the narrow breakpoint. They do not turn every list row into an accordion.
- Charts keep their plot width and reduce tick frequency responsively. Dense labels are sampled; the underlying buckets and selectable data remain complete.
- The page itself never scrolls horizontally. Wide tables, code, or timelines own their local overflow.

#### Expanded-page acceptance checklist

Before an expanded section is complete, verify:

- every period produces the correct range, grain, title, legend, KPIs, and selected detail;
- tool and project filters affect summaries, charts, rankings, and evidence consistently;
- complete-range totals reconcile with chart buckets, allowing only documented no-signal rows;
- empty, one-point, sparse, dense, and long-history datasets remain legible;
- switching filters cannot leave a stale selection or reuse a capped previous series;
- the primary workflow works without expanding cards or opening a modal;
- tabs, rows, cards, and chart marks are keyboard reachable with visible focus;
- compact-width layouts preserve context without page-level horizontal scrolling;
- all wording comes from `src/copy/copy.json`, all colors from tokens, and all shipped behavior is covered in the unreleased notes.

### Searchable indexes

Projects, Models, Sessions, Tools and Transcript search share a visual order. Start with a compact heading, result count and labelled search field. Place a single interactive trend directly below that row when dated data exists. Align values and labels with the list, and keep the trend and column labels visible while the rows scroll. Use hairlines to separate sections. Avoid a panel around each row.

- `IndexHeader` owns the heading and query field. Related controls can sit beside the field and move to the next line at compact widths. Keep the query usable when a project name is long.
- `FocusTrend` pairs a prominent total with the exact value for a selected interval. `IndexTrend` supplies the spend variant. Hover previews a point. A click or the arrow keys select it. Keep zero buckets on the time axis and count undated entries only in the total.
- When multiple groups have dated activity, stack them in `LayeredTrend` with a shared scale. Combine smaller series into Other, preserve zero buckets and keep the total marker on the upper boundary. Show exact per-layer values in the legend for the selected interval. Hover or focus previews one layer and selecting toggles the highlight. Keep the single-series contour for one group.
- Use `MiniTrend` for repeated, independently scaled series, with numerical values for comparison. Reserve a full-width plot for the shared measure. Long fixed-height lists use `WindowedList` with a small rendering buffer. Variable-height search excerpts wrap inside their own scroll region.
- Show a useful starting view before input. Distinguish a genuinely empty source, an empty filter scope, no text matches and a failed request. Preserve the query, scope and position through a detail visit. Verify both themes with a short list and a list longer than the viewport.

### Screen inventory

Page queries use the visible filter scope. Tools always shows Today and Transcript search has its own archive filters. The background poll checks for changes and leaves rendered data untouched on idle ticks.

- **Overview** — the daily read. A single large number and compact summary sit above the interactive contour chart or bars. The hero value can exceed display-xl. A split view below holds ranked Projects, Models and Tools beside active plan limits. Selecting an interval replaces limits with matching sessions.
- **Replay day** — opens in place from Overview. Reserve a separate row for period and filters above the date and playback controls. The clock ring tracks active minutes. Each metric shows a running total, progress against the full day and the current minute’s contribution. Stack cumulative spend above the axis and show calls below, with the remaining day dimmed. Rank projects once per day and match colours across bands, call strips and rows. Each strip scales to its own peak. Support pointer previews, scrubbing, keyboard steps and jumps to peaks. Pause on a selected row, preserve the minute on return from a session and start paused for reduced motion. Size the windowed history to the remaining height with headings above it.
- **Trace and Matrix** — a dial with two selectable breakdowns and a numeric heatmap share the same scope and selection. Draw the branches with SVG paths and keep their labels interactive. Chart-only gradients distinguish the two sides and indicate magnitude. Matrix uses a logarithmic colour scale across all pages. Each miniature contour scales to its own peak and shares the same time axis as the focused trend.
- **Sessions** — show spend for matching sessions above one searchable list. Keep model mix, call activity, calls and cost aligned. Each small chart spans its own session. A session opens a call ledger with a compact totals strip. Selecting a call opens an adjacent inspector for prompt, commands, tokens and metadata. Preserve the selected row and its timestamp while inspecting calls. Render only the visible rows and a small buffer.
- **Analytics** — keep totals beside a single comparison. Timeline includes linked spend and call tracks, tool mix and the hour-by-weekday heatmap. Distribution links segments to exact shares. Rankings, Activity and Commands pair a chart with a windowed ranking. Use the same explorer on project, model and tool details, with a local switch for the available dimensions. At compact widths put the wider multi-column ranking below the chart.
- **What changed?** and **Model simulator** place the group controls above a net change figure, both totals and a linked plot. The waterfall connects the previous total to the current one through the largest signed changes. The simulator uses ribbons with one cost scale at both ends, recorded on the left and estimated on the right. Include smaller groups in Other. Selecting a named mark has the same action as its row. Anchor signed bars on a shared zero line, use primary for increases and tertiary for decreases, and show signed values independently of colour. Rank by absolute difference. Keep headings visible while the rows scroll. Selecting a group drills into sessions and Back restores the group position. Show both window labels or the simulator's model selectors and pricing coverage. Hide tab icons at compact widths before wrapping the tab row.
- **3D graph** — available through Jump to, a full-width relationship explorer with Projects and AI-stack lenses. Period/tool/project filters scope the graph; Calls/Spend/Tokens controls weight and bound it. Project, desktop-tool, and canonical-model nodes form the default map; Core tools and MCP servers are opt-in layers. Search, zoom/pan/drag, persistent selection, and the side inspector lead to exact project/model/tool detail without exposing prompts, sessions, files, or shell commands.
- **Coach** — underlined tabs for **Report**, **Last 3 hours**, **Findings**, **AI Output**, and **Activity**. Report pairs a compact dial and totals with a list of practices and one selected weekly trend. Flow and pace has its own switch. Report surfaces the three priority findings as direct links to their matching Findings evidence detail, with a separate view for Flow and Pace. Findings uses a severity-filtered master list with a fixed left-aligned badge/title/count grid and a persistent detail workspace with rule rationale, signal metrics, next action, and the captured evidence samples (up to 50) as a 480px-capped scrolling list. Each evidence row is a button into its session (origin-aware back returns to the same finding), and prompt evidence carries a quiet bordered Ignore action, with a Restore all control beside the list heading while any prompts are ignored. AI Output leads with six outcome KPIs, then gives the period-aware output trend full width with bars, a matching rolling average, selection details, and a selectable language/model/project ranking. Activity follows a three-view pattern: Work Hours (hour×weekday intensity, weekday/weekend profile, period trend), Calendar (period-scoped daily-activity bars with trailing context, session table with timeline track, fixed call inspector), and Projects (ranked project rows with spend, calls, sessions, AI LoC, and tool mix).
- **Transcript search** (Scrollback) — open on the latest searchable sessions with an orchid trend of indexed entries. Mark local hours on a 24-cell strip for each session. Use project, tool, entry count and last timestamp for browsing. Show text only after a query, grouped by session with role labels, highlighted words, match count and cost. Keep the tool and project filters available in both views.
- **Tools** — keep sidebar shortcuts free of counts. Default to tools with recorded history or visible limits. On the index show Today for the matching tools, busiest first, with one clock-labelled bucket for each hour since local midnight. Link the aggregate token landscape and row contours to the same hour. Each row opens the tool and shows last use, calls, call share, tokens and cost. Keep idle tools compact. Place plan limits, resets and monthly value beside the busiest tool’s top models. Sort the models in place. At narrower widths stack these sections. Direct tool pages retain their console and period-specific tables.
- **Models** — a single comparison grid grouped by provider. Keep the period headings visible while scrolling. Selecting a heading changes the spend landscape, provider shares, model trends and cache hit rates. Show cost and calls for all six periods. Each canonical model opens a detail page with its per-tool split.
- **Projects** — a searchable list of projects with a spend landscape for all matches. Keep spend shares, dated contours and tool splits aligned in their own columns. Open the project page to browse its sessions, then a session to inspect individual calls. Keep search and scroll position on return.
- **Settings** — searchable task tabs. Lead with the selected currency and exchange rate. Pair manual plan prices with a linked share ring and exact total. Keep connection status beside the relevant tools. Keep the notification switches beside a readable example banner with a fixed-size app icon. Let people select the example and send a test independently of the switches. The currency globe can rotate slowly with an orbiting light. Stop motion off screen, in hidden windows and with reduced motion enabled. Wrap long paths and warnings, and retain the confirmation steps.
- **Recent Coach** — reflect the previous three hours below the current contour on one scale. Link both quarter-hour readouts and place practical advice beside the evidence. Keep the global alert control visible.
- **Runway and Parallel sessions** — give the projection or peak visual priority. Anchor recorded spend to the forecast at today’s value and retain the original pace when testing a change. Stack session contributions in stable order with real elapsed-time gaps. Link the selected minute to session activity in the inspector.
- **Quick View** — lead with spend, a scrubbable hourly cost or calls chart and an exact interval readout. The status bar, Jump to and tray icon share one compact popover. Anchor it to the native status button on macOS. On macOS and Windows, left-click for Quick View and right-click for the native menu. Switch between plan gauges and tool trends, keeping the footer reachable. Dismiss on Escape or click away. The native menu also shows a compact text summary.

### Reports

Keep the export picker’s format groups beside a real, scope-aware preview. The preview shows the share image, or the chosen banner size when Social banner is selected. Give redaction and its disclosure their own row above the folder and export action. Deck headers pair the orange bars with the Token Use wordmark at a fixed gap. Separate the section heading from the brand and align the period and project at the far edge. Move scope below the title on narrow screens.

Visual exports open with the Overview landscape: the headline spend, one ridge through the bucket centres and a marked peak. Keep the ridge clear of the headline and keep contours below the measured silhouette. The 16:9 share image, social banners and workbook cover use graphite. Offline HTML follows the reader’s theme and A4 landscape print uses white. Ranked rows pair a mark, a name and a trend with a share and the exact value. A row without dated calls shows a relative bar instead of a trend. The two independently scaled pulse ridges belong on the Activity page.

Take report colours from `src/reports/theme.rs`, which mirrors `desktop/src/styles/tokens.css` and is tested against it. Set text in the embedded Token Use Sans and Token Use Mono. PDF text inside an SVG cannot use the embedded fonts, so set deck labels in HTML over the drawing.

Social banners are made to be posted in public. Show period totals, the leading model and the leading tool. Never show project, session, command or path names, and leave the project out of the filename. A banner for one project says **One project**. Keep text readable at feed size, and keep story content clear of the top and bottom controls. The Trace ribbons stop at each tool so separate project and model aggregates cannot imply a direct attribution. Keep timestamps on account observations and omit unavailable live-only views in sample reports.

### Chart vocabulary

Charts use SVG, d3 scales, the canvas landscape and the optional WebGL explorer. Every fill, stroke, and ramp comes from chart tokens (`--chart-*`) or provider tokens; **no hex literals inside components**.

- **Landscape motion** — let background particles drift up from active terrain, fading before they recycle. Keep the particle canvas behind the chart and separate from its pointer targets. Reserve moving foreground contours for Overview. Keep the measured ridge and input layer fixed. On Overview use the shared pulse ramp and a lazy Three.js layer on top of the static canvas. Keep the contours moving during pointer and keyboard inspection and interval selection. Stop during period playback, on manual pause, in hidden windows and off screen. Respect reduced motion and retain canvas particles and fixed contours on WebGL failure. The Overview wave button controls motion on all landscape charts.
- **Model scorecard** — group seven gauge buttons in a single row and highlight the selected label and dial. Keep scores, effort and count readable without colour. A dash marks absent results and a real zero stays numeric. The focused point previews its model across tests. Workload shortcuts select a relevant test. Keep LiveBench editions separate.
- **Cost vs quality** — place the simulator scatter plot before the cost ribbons. Each point represents a benchmark configuration priced on the entire filtered workload. The stepped tertiary line tracks the best score at each budget. Use a labelled log axis when positive costs span more than 8×. Keep the selected model ring in primary, dim points below the score threshold and show uncertainty for the focused result. Pointer and keyboard previews share one inspector. Selection updates the target without resetting group filters. Stack the inspector below a narrow plot.
- **Activity Pulse** — spend rises above a common time axis and calls extend below it. Each track scales independently. Landscape and Bars share a focus line and date inspector. The silhouette passes through the bucket centres. Restrict decorative contour lines to the area under each series and keep the pointer overlay separate from the rendered canvas.
- **Stacked bars** — per-tool or per-provider composition over time; segment colors from the series ramp or provider accents, hairline gaps between segments.
- **Activity rings and treemaps** — Keep the same colour on a category’s outer call share, inner spend share and ranked row. The centre reads both percentages. Size treemap rectangles by calls, or by invocations for core tools, commands and servers. Show the remainder with hatching. Keep the table order independent from rectangle area. Preview by pointer or keyboard and retain exact values for areas too small to label.
- **Donut** — share-of-total (spend by provider or tool); 3px-radius corner caps, center label in `display-lg`, legend as a right-hand table, never floating labels.
- **Heatmap** — hour × weekday activity; stepped ramp from `bar-empty` through secondary to primary to error at saturation. Cells square, 1px gaps. The Coach Work Hours grid instead reuses the activity calendar's single-hue primary ramp with a Less→More legend and keeps exact counts in cell tooltips only — no in-cell figures.
- **Activity day picker** — the Coach Calendar's daily-bars strip, sharing the Output-trend bar language: one primary-toned bar per calendar day (turns), continuous from the first shipped day through today so quiet stretches read as gaps, windowed by the selected period (a trailing ~9-week context for scoped periods, the trailing year for All Time). Horizontal hairline gridlines with small turn-count labels and a contrasting 7-day moving-average line (with an Output-trend-style text legend) frame the bars. In-period bars brighten on hover or selection. Out-of-period context bars dim but stay clickable. The moving average has a selected point marker and tooltips lead with the weekday. MM-DD axis labels in 10px muted Inter step to at most ~12 across the strip. Clicking a bar picks the day for the Coach session table; a flat selected-day summary (day in `display-lg` mono with its weekday, session/turn/spend facts) sits beside the strip, and selecting a session row drives the request inspector.
- **Session table** — the Coach Calendar's per-day session view: one 30px single-line row per session with fixed metadata columns (start–end time in mono, short project name, tool dot+label, turns, cost) and a flexible timeline track under a shared whole-hour axis; hairline hour gridlines run through the rows, session blocks are tool-colored 12px bars at 2px radius. The header row is sticky and the list caps at ten rows before scrolling; the selected row has stronger type and a quiet tint.
- **Gauges** — horizontal utilisation bars with threshold tones: tertiary below 60%, warning 60–88%, error above. Track is `bar-empty`; label left, percentage right in mono. Overview uses compact tick meters, remaining capacity and reset times. Coach inverts the tones for its radial grade gauge, practice score bars, practice sparklines, and grade badges, and grades on a curve — green is earned by A-tier only (tertiary ≥90, warning ≥70, error below) — with the letter grade centered in `display-xl` mono. Those surfaces share one threshold helper (`desktop/src/lib/coachTone.ts`, mirroring `GRADE_TONE_*` in `src/coach/score.rs` for the TUI) so a bar never disagrees with the letter beside it; flow badges and the flow trend follow the flow labels instead (≥70 deep, ≥45 moderate).
- **Sparklines** — use compact contours for the Tools list and full plots in the tool console and Coach. Show hourly token totals for live tools and percentage of peak for normalized samples. Weekly practice scores use a fixed 0–100 domain with dated readouts. The selected point uses the grade threshold colour.
- **Output trend** — Coach's code-output chart gets a full plot with horizontal gridlines, exact bucket selection, bars, and a same-scale three-bucket moving-average line. Resolution follows the selected period: 30-minute buckets with a 90-minute average for Today and 24 Hours, hourly buckets with a three-hour average for 7 Days, complete daily timelines for 30 Days and This Month, and monthly buckets across the full history for All Time. The selected interval remains summarized under the chart. Flow uses the more compact score sparkline.
- **Rank fills** — ranked table rows paint their relative magnitude directly across the row background: a quiet secondary-blue wash (`--color-rank-fill`, ~7% alpha) from the row's left edge to the value percentage, plus a 2px magnitude underline of the same length along the row's bottom edge (`--color-rank-edge`, ~55% alpha, lifted 1px so the row border never covers it). There is no vertical terminus: a full-height edge slices through text and reads as a caret. The fill is a hard stop, never a fade — keep gradients within plots and the brand asset — and it must stay quiet enough that a 100% row never reads as hover or selection (selection keeps its own weight and tint). The leading table column belongs to the entity name; there is no meter column. The TUI mirrors the pattern by tinting the entity cell's background for the same proportion of a fixed character budget and underlining that run in the rank-line colour; it has no brighter terminus cell either, and TUI selection uses `SURFACE`, never the rank wash. Exact percentages live in row tooltips and screen-reader text, not extra columns. The old 12-segment stepped meter (`RankBar`) survives only inline in console and tool-card model rows, where the bar sits mid-row and no name column is competing for space.
- **Relationship graph** — a WebGL 3D force layout, rendered by `3d-force-graph` and Three.js, with deterministic starts and type-specific depth planes. Projects, AI tools, models, Core tools, and MCP servers use distinct token-coloured geometries; node radius and edge width use square-root/log-like scaling against the selected Calls/Spend/Tokens measure. The strongest anchor labels remain visible while dense satellites reveal labels on hover, search, or selection. Selecting a node dims non-neighbours, strengthens its exact connections, and drives a persistent inspector. The canvas supports orbit, zoom, node drag, graph-aware fit, and reset; reduced motion settles before first paint. Entity and relationship caps are disclosed rather than silently implying completeness.

Axis and framing rules: gridlines `desktop.charts.grid` hairlines, horizontal only where they aid reading; axis labels 10px muted Inter, no axis titles when the panel title says it; tooltips on `neutral` surface with `popover` elevation, values in mono; legends are text rows, never overlaid on the plot. Series colors are assigned in ramp order and stay stable within a page.

### Provider identity

Vendored SVG marks (from the MIT-licensed lobehub icon set, attribution in `desktop/LICENSES-THIRD-PARTY.md`) identify providers: Anthropic, OpenAI, Google, GitHub, Cursor, xAI, Meta, plus a neutral fallback glyph.

- In tables, the sidebar, and any dense row: **16px, monochrome `currentColor`**, inheriting the row's text color. Never brand-colored inside tables.
- In page headers, Models group headers, and Tools hero bands: **20px+, provider accent color** (`colors.providers.*`).
- Icons always pair with a text label at first use; never icon-only identification in data tables.

### Elevation, shapes, depth

**Desktop screens must have depth.** Start with the one thing the user should see first. Shape that focal point with layered geometry, directional light and a strong type hierarchy. Give analytical charts a foreground, measured marks and a quieter background. Examples include the illuminated crest on Overview, the dimensional score dials and the projection texture on Runway. Every measured edge must still land on the true value. Keep zeros empty.

**Keep decorative lines off top and side edges.** This includes accent strips, inset shadows, bright caps and pseudo-elements on headers, panels, navigation, list rows and selected items. A quiet tint plus weight or icon colour conveys selection. Keep visible keyboard focus, active tab underlines, neutral table separators and data marks such as axes and targets. Reserve shadows for overlays. Cap outer corners at 3px. Reserve full rounding for circles, switches and status pills.

Check synthetic renders in both themes at wide and compact widths. If the screen reads as a flat spreadsheet, a wall of uniform boxes or a row of plain bars, revisit the composition before shipping. Keep depth visible with motion disabled.

### Motion

Built on the `motion` library in `desktop/src/motion.ts`; every animation respects `prefers-reduced-motion`.

- **Route change** — 120ms cross-fade between pages.
- **Sidebar collapse/expand** — 180ms standard width tween; labels fade at 120ms.
- **Panel reveal** — staggered (25ms stagger, 220ms each) on page mount.
- **Hero numerics** — keep the Overview amount stable while scrubbing. Use count-up transitions for detail KPI bands.
- **Charts** — route/panel reveal handles entrance; hover and data updates transition opacity or geometry without replaying a separate chart animation.
- **Gauges, rank fills, and inline rank bars** — fill tween 280ms slow (rank fills animate `--rank-fill` via a registered `@property`).
- **Status toast** — bottom-right event feedback enters translateY 6→0 + fade 180ms, then auto-dismisses with a softer 360ms fade and 6px downward settle; routine refresh state never occupies permanent header space.
- **Hover lift** — background tint via CSS custom property, 120ms; no JS layout reads.

### Empty states

One pattern everywhere: muted 16px icon, one-line explanation from a copy key (`empty.*`), optional single action. Idle tools keep their console frame with the empty pattern inside, so the user still sees the tool was checked. No illustrations, no oversized art.

### Status bar

A slim 24px bottom status bar replaces the TUI-style footer: left — data-source pill (live/sample) and currency; right — contextual keyboard hints for the active page (muted, 11px labels). Desktop shortcuts stay discoverable on-screen while the TUI retains its full `h`/`?` reference.

## Iconography

Use `desktop/tokenusebars.svg` as the source asset for generated app icons. The full icon keeps its dark square background; in app chrome, use only the four orange bars next to `Token Use`. Interface icons are lucide at 16px; provider marks follow the Provider identity rules above.

## Do's and Don'ts

- Do keep the first screen a working dashboard — never a splash, marketing, or onboarding page.
- Do keep metric values right-aligned, labels left-aligned, and numerics in mono with `tabular-nums`.
- Do use color to group panels and encode magnitude, keeping the dark surface dominant.
- Do use `Token Use` for product-facing desktop labels and `tokenuse` only for literal technical identifiers.
- Do generate desktop app icons from `desktop/tokenusebars.svg` and use the bars-only mark in app chrome.
- Do prefer native TUI widgets and layout primitives over custom terminal drawing.
- Do bundle Inter and JetBrains Mono via `@fontsource` so the app never reaches a font CDN at runtime.
- Do route every chart color through chart or provider tokens; a hex literal in a component is a defect.
- Do give a substantial new analytical workflow its own full-width section or page tab instead of compressing it into the existing grid.
- Do connect actionable summaries to the exact matching detail and preserve the surrounding comparison context.
- Do keep summary calculations and time-series payloads independent from ranked-list display caps.
- Do keep sibling cards in a grid row equal height on the desktop — the tallest card sets the row and the others stretch to its flush bottom edge.
- Don't add decorative backgrounds, oversized type outside the hero bands, or large empty hero areas.
- Don't ship flat desktop surfaces, generic rounded cards or indiscriminate glow. Use contrast, scale and layered charts to keep the emphasis on the data.
- Don't use accordions or expanding cards for primary analytics, timelines, findings, or evidence.
- Don't reuse a fixed recent slice for multiple periods; the chart domain and aggregation grain must reflect the active filter.
- Don't show version numbers or live/source badges in the sidebar brand block; provenance lives in the status bar and Config.
- Don't hide keyboard commands behind help text; the status bar keeps them on-screen.
- Don't introduce a third font family, and don't use brand-colored provider icons inside dense tables.
- Don't ship a screen that renders raw model identifiers; every model name flows through the registry.
