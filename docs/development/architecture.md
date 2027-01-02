# Architecture

`tokenuse` keeps usage ingestion local: read local session files, append normalized records to its own archive, aggregate in memory, and render a dashboard. The TUI is the default frontend, and the Tauri desktop app is a second frontend over the same Rust core. There is no daemon and no file watcher. Network access is limited to explicit confirmed Config-page downloads, Copilot / Claude.ai / ChatGPT (Codex) quota sync, and maintainer refresh flags. The Claude.ai and ChatGPT quota sync features store a session cookie locally in the OS keychain (via the `keyring` crate) and are gated behind the `quota-sync` Cargo feature. Quota sync always starts with an explicit confirmed Config-page action; once a provider is opted in (a stored keychain cookie for Claude/Codex, an existing `limits/copilot.json` sidecar for Copilot) the background refresher re-fetches it every 15 minutes and at the start of each manual reload, and every quota request carries a 20-second timeout so the shared refresher thread cannot hang on a stalled connection.

## Startup Flow

```mermaid
flowchart TD
    A[cargo run] --> B[handle CLI flags]
    B -->|--list-projects| C[sync archive and print inventory]
    B -->|--refresh-prices| D[refresh pricing books and model benchmarks]
    B -->|--generate-currency-json| L[generate embedded currency snapshot]
    B -->|dashboard or --sample| M[load config.json and exchange-rates.json]
    M --> N[open archive.db]
    N --> O{archive has rows?}
    O -->|yes| P[load archive into Ingested]
    O -->|no| Q[import legacy ingest-cache if present]
    Q --> R[sync local tool sources]
    R --> S[append new ParsedCall and LimitSnapshot rows]
    S --> P
    P --> H{any calls or limits?}
    H -->|yes| I[DataSource::Live]
    H -->|no| J[DataSource::Sample]
    I --> U{--sample?}
    U -->|yes| SF[show Sample; retain cached Live]
    U -->|no| K[construct App]
    J --> K
    SF --> K
    K --> V{frontend}
    V -->|terminal| TUI[ratatui event loop]
    V -->|desktop| Desk[Tauri managed state + Svelte shell]
    TUI --> T[background sync every 15 min and on r]
    Desk --> T
```

The durable archive lives at `<config dir>/tokenuse/archive.db`. If it already has rows, startup loads it immediately and queues an incremental background sync so the dashboard opens without reparsing every source. If the archive is empty, startup imports the legacy `~/.cache/tokenuse/ingest-cache.json` snapshot when present, performs one synchronous source sync, then renders from the archive. If the archive cannot be opened or migrated, the app falls back to raw `ingest::load()` for that run.

Both Config pages can also clear local usage data after confirmation. That path deletes `archive.db`, recreates the schema, and immediately syncs local tool sources so per-source fingerprints are rebuilt from scratch. Config files, rates, pricing books, limit sidecars, legacy pricing snapshots, and generated reports are kept; archive-only history is lost if the original source files are no longer present. Since v7 the archive also holds the Scrollback transcript index, so both Config pages lead the Clear Data row's value with the current archive size (`Archive {size} incl. transcript index`, binary units) and Clear Data remains the purge path for captured transcript text.

The startup loader lives in `src/runtime.rs` so both frontends use the same config, currency, archive, fallback, and background refresh setup. `tokenuse --sample` changes the TUI's initial visible source but retains any loaded live snapshot, so `Shift-D` can restore it. The desktop app opens its window while a blocking worker loads the archive and builds the shared `App`. The first query waits for startup, including application of saved desktop preferences. Close and quit remain independent of the data lock. The app keeps a single live archive, moving it aside during sample mode. It stores the `App` instance behind Tauri managed state and exposes narrow commands for filters, pure page queries, session lookup, config actions, refresh, reports, desktop settings, and the tray popover. It also runs a small backend monitor that continues calling `App::poll_reload()` while the webview is hidden, drains queued background usage alerts, and sends native notifications from Rust. See [Desktop app usage](../guides/desktop-usage.md).

New sessions written while either frontend is open are visible after archive sync — press `r` to sync on a background thread. The previous snapshot remains visible during refresh. The TUI reports status in its title treatment; the desktop uses transient bottom-right toasts. Each event loop drains completed results through `App::poll_reload`. The refresher runs one sync at a time; if several results complete between UI ticks, the latest result wins. Failures or empty sync results keep the prior data unchanged.

A refresh reads every archived row but builds only the ones that differ. `ArchiveRows` holds the id and a content hash for each row in memory, in load order. `Archive::load_since` compares the archive with those keys and returns an `ArchiveUpdate`, which `App::apply_update` patches into the live data in place, so a refresh never holds two copies of the history. Comparing content, rather than tracking writes, also picks up cost repairs, deletions and changes made by another tokenuse process. The MCP server refreshes its cache the same way.

An update fits only the rows it was read against. If another sync has replaced them, `apply` refuses the update, clears the held keys and the app asks for a full load. A rebuilt archive that reuses old ids is also loaded in full. Anything that replaces or drops the live data must go through `apply_update` or `drop_live_data` so the keys stay in step.

`Archive::load` counts rows first and allocates each list once, trims decoded lists to their length, and keeps one `SharedText` copy of each prompt for all the calls in its turn. Shell commands are the largest text still held in memory.

Desktop background alerts use the unfiltered live archive totals as their baseline: cost in USD, activity tokens, and call count across all tools/projects. Automatic refresh deltas accumulate until one configured threshold crosses, then an alert is queued, the baseline resets to the new totals, and the cooldown starts. Manual refreshes reset the baseline without alerting. The thresholds live under `background_alerts` in `config.json`; sample-only startup data does not trigger alerts. Desktop preferences under `desktop` control open-at-login, Dock/taskbar visibility and the independent opt-in `coach_alerts` switch. The desktop snapshot supplies fixed coaching and usage examples. The `send_test_notification` command accepts only the example selector and uses the same formatter and native sender without touching either queue or baseline. The desktop monitor drains both queues and updates native menu items outside the app lock. Menu totals use the all-tool Quick View snapshot and refresh on generation or currency changes. The footer and Jump to call `toggle_quick_view`, which shares the tray’s left-click action. Right-click dismisses Quick View and lets the native tray show its menu on macOS and Windows. On macOS the status button retains its own click action. The app detaches the Tauri menu from the status item so AppKit cannot intercept left-clicks, and presents the live menu explicitly on right-click or Control-click. A transient AppKit popover hosts the Quick View webview and anchors to Tauri’s status button. Its hidden Tauri window keeps the `tray-popover` IPC identity. Other platforms position the borderless tray window within the selected monitor’s work area. See [recent coaching](coach.md#recent-coaching) for the window and alert rules.

Analytics requests `get_runway` on demand. Rust returns current-month daily estimates and 28 complete baseline days in display currency, scoped by tool and project. The frontend stores only the local target and calculates scenarios. Parallel sessions reuses `get_day_replay` with `parallel` enabled to exclude inferred timestamps and calls without a session ID before day selection. The client groups by absolute minute and qualified session key before rendering the list.

Individual adapter discovery or parse errors are skipped so one malformed source does not stop the whole dashboard. If the archive has no calls or limits after sync, the UI shows sample data and a status message. Bundled sample data lives in `src/data/sample_data.json` and is embedded at build time.

## Normalized Record

Every adapter emits `ParsedCall` from `src/tools/types.rs`. The important fields are:

| Field | Meaning |
| --- | --- |
| `tool` | Stable internal tool id such as `claude-code`, `cursor`, `codex`, `copilot`, or `gemini` |
| `model` | Raw or inferred model name before display shortening |
| `input_tokens`, `output_tokens` | Billable input/output buckets after adapter-specific normalization |
| `cache_creation_input_tokens`, `cache_read_input_tokens` | Cache write/read buckets when the tool exposes them |
| `cached_input_tokens` | Cached input reported inside `input_tokens`, currently used for OpenAI-style records |
| `reasoning_tokens` | Reasoning bucket when exposed or estimated |
| `web_search_requests` | Server-side web search request count when exposed |
| `cost_usd` | Calculated from the configured pricing table at import time |
| `tools`, `bash_commands` | Tool call names and split shell commands |
| `timestamp`, `session_id`, `project` | Aggregation and filtering keys |
| `dedup_key` | Per-call key used by the shared run-level dedup set |
| `is_canceled` | Turn was interrupted, where the source records it (see per-tool signal matrices) |
| `prompt_chars`, `response_chars` | Full prompt/response lengths; `None` when the source lacks the signal |
| `elapsed_ms` | User-message to assistant-message turn latency |
| `code_blocks` | AI code output as `{language, loc}` pairs from fences and Write/Edit-style payloads |
| `edited_files`, `referenced_files` | File paths touched/read by the turn's tool calls |
| `interaction_mode` | `agent`, `chat`, `plan`, or `unknown` when locally observable |
| `token_quality` | `exact`, `estimated`, `mixed`, or `unknown` provenance for token totals |
| `timestamp_quality` | `exact`, `session`, `file`, or `unknown` provenance for the timestamp |
| `superseded_dedup_keys` | Transient exact legacy rows replaced by a reconstructed canonical call; never persisted |
| `transcript_user`, `transcript_assistant` | Archive-only full turn text for Scrollback search; written to SQLite during sync and never loaded back into memory |

The cancellation-through-file fields are the archive v4 Coach enrichment; archive v5 adds mode and quality provenance plus safe transient supersession — see [Coach engine](coach.md). The two transcript fields feed the archive v7 transcript store — see [Archive And Sync](#archive-and-sync).

## Model Identity

Adapters retain the raw or inferred `ParsedCall.model`. Aggregation resolves `(tool, model)` through `src/models/registry.json`, producing a canonical id, display name, provider, and family before rows are grouped. The registry is ordered and first-match wins; tool-scoped automatic-router rules precede general rules. `models::canonical_key` lowercases identifiers and removes vendor paths, `@` pins, and trailing `-YYYYMMDD` or `-YYYY-MM-DD` dates, so equivalent ids fold into one row.

Unknown ids use provider-aware readable fallbacks rather than appearing raw. Pricing uses a companion normalization that preserves dated snapshots, because two pins grouped under the same display identity may still have different token rates. See [Model normalisation](models.md) for the schema and update workflow.

## Aggregation

```mermaid
flowchart LR
    A[Vec ParsedCall] --> B[period filter]
    B --> C[tool filter]
    C --> D[project filter]
    D --> E[summary totals]
    D --> F[daily activity]
    D --> G[projects]
    D --> H[project/tool rows]
    D --> I[sessions]
    D --> J[models]
    D --> K[core tools]
    D --> L[shell commands]
    D --> M[MCP servers]
```

The dashboard panels are built from the filtered call set:

- Summary: cost, call count, tool-qualified session count, cache hit rate, input, output, cache reads, and cache writes.
- Daily Activity: cost and calls by local date.
- By Project: projects with cost, average cost per session, and top tool spend mix.
- Top Sessions: sessions keyed by `tool:session_id`.
- Project Spend by Tool: project/tool rows with cost, calls, session count, and average cost per session.
- By Model: model display name, cost, calls, and cache percentage.
- Core Tools: normalized assistant tool calls.
- Shell Commands: the programs a call's shell commands started. `tools::shell` reads the stored command text as shell and skips keywords, assignments, comments, heredoc bodies and functions the script defines. A path counts as its file name. A call's spend is split across the programs it ran, and a call that names none adds no row.
- MCP Servers: tool names shaped like `mcp__server__tool`, grouped by server.
- By Activity: thirteen deterministic task categories (coding, debugging, feature, refactoring, testing, exploration, planning, delegation, git, build/deploy, brainstorming, conversation, general) classified per call in `src/categories.rs` — tool patterns first, then keyword refinement on the stored prompt prefix using first-match-by-position. No LLM; the same call always lands in the same category. Rendered on the desktop Analytics page and in `tokenuse overview`.

`App::sort` is a runtime-only `SortMode` (`Spend`, `Date`, `Tokens`) and defaults to spend on launch. Aggregators carry cost, activity tokens (`input + output + cache_creation + cache_read`), and latest timestamp until rows are ordered; count-style tables split a call's cost/tokens evenly across the row occurrences they emit while keeping occurrence counts unchanged. Dashboard views serialize as `DashboardData`. Live dashboards include `rank_totals` for calls, core tool invocations, shell commands and MCP server invocations before the ranked rows are capped. The smaller tool dashboard includes `total_calls`. Project rows carry call counts and activity categories carry unrounded spend. Desktop charts use these denominators to account for omitted rows. Sample rankings use the supplied fixture population. Desktop-specific pure queries additionally build `AnalyticsData`, `GraphData`, the cross-tool `ModelCatalogEntry` list, `ModelPageDetail`, `ToolPageData`, and `SessionDetailView`. Graph aggregation normalizes project identities and model ids through the same registries as the dashboard, attributes capability cost/tokens across occurrences, and returns deterministic display caps plus honest omitted counts. Reports build a separate `ReportDataset` from raw `Ingested` calls and limits.

### Query Cache And Desktop Polling

`App` owns a `QueryCache` keyed by every input that can affect a result: period, tool, project identity, model canonical id, sort or graph metric, and currency as appropriate. It memoizes dashboard, Usage, model-catalog, model-detail, Analytics, and Graph queries. `data_generation` increments when source data, source selection, currency, pricing, clear-data results, or refresh results change, and when the local date changes; the next query drops the old generation's entries before rebuilding.

The desktop reuses dashboard aggregates and their `&'static str` display values across visits. Page components fetch heavier data only when their scope changes.

```mermaid
flowchart LR
    Poll[3s poll_state] -->|Generation changed| Snap[get_snapshot]
    Q -->|Analytics tables or Coach Projects| Dash[get_dashboard]
    Route[Svelte client route] --> Q{page query}
    Q -->|Analytics charts or Coach trends and hours| A[get_analytics]
    Q -->|What changed or Model simulator| Cmp[get_comparison]
    Q -->|Trace, Matrix, Overview| F[get_flow]
    Q -->|3D graph| G[get_graph]
    Q -->|Projects| PI[get_project_index]
    Q -->|Sessions| SI[get_session_index]
    Q -->|Models| M[get_model_catalog]
    Q -->|model page| MP[get_model_page]
    Q -->|dedicated tool| TP[get_tool_page]
    Q -->|session| S[get_session_detail]
    Snap --> Cache[App QueryCache]
    A --> Cache
    G --> Cache
    M --> Cache
    MP --> Cache
    TP --> Cache
    Cache --> Ingested[Live Ingested or bundled Sample]
    S --> Ingested
    PI --> Ingested
    SI --> Ingested
    Refresh[refresh / source / currency / pricing change] --> Gen[data_generation++]
    Gen --> Cache
```

## Frontends, Pages, And Modals

The TUI is a small state machine over seven pages (Overview, Deep Dive, Usage, Coach, Scrollback, Config, Session) plus picker, confirmation, detail, and help modals. Overview, Deep Dive, Usage, Coach, and Scrollback are reachable through the tab strip via `Tab` / `Shift-Tab` or their direct keys; Config and Session are sub-pages opened from any tab. `g` cycles the global sort mode, and `Shift-D` toggles the visible data source between live and sample data when live data is available. Shortcut definitions, help groups, and footer hints live in `src/keymap/keymap.json`; `src/keymap/mod.rs` validates the embedded JSON and resolves keys to action IDs. `src/app.rs` applies those actions to state, while rendering is dispatched from `src/ui/mod.rs`.

```mermaid
flowchart LR
    O[Overview] -- d / Tab --> DD[Deep Dive]
    O -- u --> U[Usage]
    O -- c --> Cfg[Config]
    O -- s --> SP[Session picker]
    SP -- Enter --> Sess[Session page]
    O -- k --> K[Coach]
    O -- / --> SB[Scrollback]
    SB -- Enter --> Sess
    DD -- o / Shift-Tab --> O
    DD -- u --> U
    DD -- s --> SP
    DD -- c --> Cfg
    U -- o --> O
    U -- d --> DD
    U -- c --> Cfg
    Cfg -- Esc/d --> DD
    Cfg -- o --> O
    Cfg -- u --> O
    Sess -- Esc/d --> Ret[page that opened it]
    O -- p --> Pick[Project picker]
    DD -- p --> Pick
    O -- m --> MPick[Model picker]
    DD -- m --> MPick
    O -- e --> Exp[Report picker]
    DD -- e --> Exp
    Exp -- f/b --> FPick[Report folder picker]
    Cfg -- Enter on currency --> Curr[Currency picker]
    Cfg -- Enter on rates/prices --> DL[Download confirmation]
    Cfg -- Enter on clear data --> Clear[Clear-data confirmation]
    O -- h/? --> Help[Help modal]
    DD -- h/? --> Help
    U -- h/? --> Help
    Sess -- h/? --> Help
    Cfg -- h/? --> Help
```

- **Overview** (`Page::Overview`): default command-center landing page. Compact KPI strip plus a chronological activity pulse, models, project/tool spend, shell commands, and MCP servers. Acts as the at-a-glance landing for everyday use.
- **Deep Dive** (`Page::DeepDive`): analysis workbench with every panel listed under [Aggregation](#aggregation), including a larger chronological activity trend, top sessions, model efficiency, and core tool counts that are not on Overview.
- **Usage** (`Page::Usage`): per-tool console for Today with an activity pulse, optional plan-side rate limit gauges, and top-3 models per tool. Built from `Ingested::limits` over the same `ParsedCall` set plus `LimitSnapshot` records. Entering Usage normalizes the visible period to `Period::Today`; project and model filters are deliberately ignored, while sort mode controls section/model order. See [TUI usage](../guides/tui-usage.md#usage-page).
- **Coach** (`Page::Coach`): the practice report card — overall grade, per-group scores, triggered findings, and the advisory Setup panel, sharing the desktop Coach page's data and copy. See [Coach engine](coach.md).
- **Scrollback** (`Page::Scrollback`): full-text transcript search over the archive (see [Archive And Sync](#archive-and-sync)). `/` from the other pages opens it with the query input focused — the TUI's only page-level text input. Enter runs the search synchronously (FTS5 answers in single-digit milliseconds, so the key handler needs no async plumbing) honouring the global tool and project filters; results group per session, Enter drills into the Session page, and results survive the round trip because `ScrollbackState` lives on `App`. Sample mode still searches the live archive — the sample dataset has no transcript index.
- **Session** (`Page::Session`): drill-down for one `tool:session_id`. Rendered from `SessionDetailView`, computed by filtering `Ingested.calls` by `session_key(call) == key` and sorting calls with the active sort mode. Live data shows per-call timestamp, model, cost, in/out tokens, cache, tools used, and a 120-char single-line prompt snippet; selecting a call opens a modal with the full stored prompt plus reasoning/web-search counts, bash commands, interaction mode, token quality, and timestamp quality. Sample mode shows a privacy note since per-call records are not bundled. Closing the session returns to whichever page opened it (`App::session_return_page`), so Scrollback results and Deep Dive positions both survive the drill-down.
- **Config** (`Page::Config`): currency override, local data refresh actions (rates, pricing books, Claude/Copilot limit sidecars), and clear-data archive rebuild. The desktop frontend adds native-only controls for open-at-login and Dock/taskbar visibility on its Config page without changing the TUI state machine.
- **Project picker, Model picker, Currency picker, Session picker** (`*Modal` structs): each holds `options`, a typeable `query`, and a `filtered: Vec<usize>` mapping; all share the same case-insensitive substring filter pattern. The project and model pickers pin `All` regardless of query; a selected model becomes a `ModelFilter` that scopes the dashboard and session queries alongside the tool and project filters.
- **Report picker** (`ExportModal`): report chooser for format, period, project/all-projects scope, and redaction. It defaults to the current period and project, always includes all tools, and writes HTML, PDF, SVG, PNG, JSON, Excel, a CSV folder or a social banner.
- **Report folder picker** (`FolderPickerModal`): directory-only picker rooted at the current report folder. `Use this folder` updates `App::export_dir` for the running session; `Esc` cancels without saving to `config.json`.
- **Help** (`help_open: bool`): full keybinding reference rendered from the shared keymap, openable from any page with `h` or `?`. Closes with `h`, `?`, or `Esc`.

The modal state is checked in priority order in `App::handle_key`: help, call detail, currency, clear-data confirmation, download confirmation, project, session, report folder picker, then report. The active context is passed to the keymap resolver before `App` applies the returned action. The folder picker is the only nested modal and sits on top of the report picker.

### Desktop Router And Screens

The Svelte router (`desktop/src/lib/router.svelte.ts`) groups Usage, Breakdowns, Flow and History in the sidebar. The app keeps a bounded in-memory route and scroll history. Settings remains pinned. Jump to includes the original 3D Graph route. The sidebar collapse and theme preferences persist locally. The `set_show_all_tools` command persists `desktop.show_all_tools` (default false). The sidebar uses each usage section’s `has_data` flag, set before the Today cutoff or by a visible limit. The Tools index and filters keep the complete tool list.

The main window polls `poll_state` at most once every three seconds while visible. It compares the data generation, status and local MCP service state. A changed generation fetches a new snapshot. The picker lists, copy and configuration stay in the window between changes. Analytics requests `get_dashboard` only for Rankings, Activity and Commands. Coach requests it only for Projects. Work Hours and Period Trend reuse `get_analytics`. The dashboard and reports reuse prompt classifications within each aggregation while evaluating tools and commands on each call. The report picker requests its project options when opened. Each desktop query reuses Git-root resolutions for repeated working directories within that query.

- **Overview, Trace and Matrix** share `get_flow`. The Rust projection groups scoped calls by time bucket, session key, project, tool, canonical model and capability IDs. It omits prompt text, command arguments and transcript bodies. The webview retains only the current scope and uses its numeric amounts, local display currency and bucket labels for the timeline, shares, rankings and linked sessions.
- **Lists** for projects, sessions, transcript browsing and calls share `WindowedList`, which renders fixed-height rows near the viewport and supports keyboard navigation. Session lists on project and model pages share `SessionHistory`. Filtering and inspecting calls use the loaded session data.
- **Analytics** uses `get_analytics` for Timeline and Distribution. The payload includes totals, chronological spend and calls, tool stacks, hour-by-weekday activity and provider/tool shares. All time histories longer than 12 weeks include a second weekly series computed before currency rounding.
- **What changed?** and **Model simulator** use `get_comparison` on demand. The first passes a null target to compare the same two windows as Overview. The second passes an empty string for an initial alternative or a local price-book model ID. Rust scopes live or sample calls by period, tool and project and groups by project, tool, canonical model and session before IPC. Rows have no prompts, transcripts or command text. Simulation runs the shared cost formula per call before grouping and separates unmatched quotes. The desktop filters sources and rolls up complete groups before windowing visible rows. For simulations the same response includes [benchmark scores](pricing.md#model-benchmarks) and a cost vector per project, tool and source model. A missing rate excludes that alternative from the chart for the affected scope. Each source ID must match exactly before a score comparison is shown. The scorecard and scatter plot share those quotes. Archived LiveBench rows are selected by edition before ranking. The maintainer refresh fetches public results. Settings retrieves only the published books.
- **Graph** calls `get_graph` only when its period/tool/project/metric key changes. Projects and AI-stack lenses select different exact relation types from the same bounded payload; optional capability layers remain client-side toggles. Its module-scoped view state preserves the lens, selection, and 3D camera target across entity drill-ins without persisting local names to disk.
- **Coach** calls `get_coach` for practice scores, findings, flow/pace, AI code output, and the day list, plus `get_coach_timeline` for the selected day's session Gantt. The TUI Coach page renders the same data and copy. See [Coach engine](coach.md).
- **Tools** reads the Today sections from the snapshot. `LimitsData.hours` labels one bucket for each hour since local midnight, using the same buckets as Overview. `toolIndex.ts` filters by tool or a displayed top model and sums the matching tools’ full hourly token counts. The shared sort setting orders the model breakdown. Canonical IDs link to model detail. Normalised sample percentages have independent denominators and stay per tool.
- **Transcript search** uses two read-only Tauri commands on the blocking pool, outside the shared `App` lock. `get_transcript_index` groups metadata by tool, session, project and UTC quarter-hour. `transcriptIndex.ts` filters those buckets before combining sessions, counting entries by local hour and filling gaps in the trend. Quarter-hours preserve the local hour boundary in zones with half-hour and quarter-hour offsets. The browse payload excludes message text. `search_transcripts` returns ranked sessions with marked excerpts after a query. The page cancels pending debounce timers and discards late responses when the scope changes. The module in `desktop/src/lib/scrollback.svelte.ts` retains the latest view for Back. Source and data generation invalidate the browse cache. The result key also includes the query, filters and currency.
- **Tools** renders the parent route as a fixed overview of Today from the shared usage snapshot. Each row opens a tool page. Live rows include hourly token counts alongside the normalized terminal buckets. The desktop uses percentages for sample rows that only have normalized buckets. A tool sub-route calls `get_tool_page` for period-aware KPIs, utilisation, projects, models, and sessions. `ToolDashboard` computes the summary and rankings directly, skipping timeline and prompt analysis.
- **Models** requests `get_model_catalog` for all six periods. Each cached reply includes its interval labels and unrounded spend by canonical model. The client joins by canonical ID, groups by provider and switches the active column locally. `Route.model` opens `get_model_page` with a model-filtered dashboard, session options, per-tool split and token composition and pricing details.
- **Sessions** requests `get_session_index` for live data. It shares filters, sort order and session identities with the picker. Only the index collects per-model counts, first and last timestamps, call counts in 24 session-relative bins and spend on the shared period axis. The desktop receives aggregates and requests call details only on drill-down. Sample data uses the snapshot session list.
- **Projects** uses `get_project_index` for the full list and `get_session_detail` for each session. The index returns one time axis shared by all rows, unrounded display amounts for each project and tool, and a spend series per project. Session indices are local to each response and let the list count distinct sessions across search matches. The index reuses the interval boundaries from `get_flow` without loading the relationship graph. Project detail reuses the Coach output and activity calculations on interactive calls without evaluating practice rules or scanning setup files. The tool and project query caches clear on a data generation change.
- **Config** operates on the shared `App` plus desktop settings, updater state, and the live/sample toggle.

Desktop navigation and modal shortcuts resolve in `desktop/src/lib/shortcuts.ts` and `App.svelte`; typed data actions invoke narrow Tauri commands directly. The checked-in keymap still owns TUI behavior and the copy deck used for footer hints, but the desktop no longer calls a backend `handle_shortcut` or serializes TUI page state. Route changes use Motion actions, status changes become temporary toasts, and long page panels scroll internally beneath the sticky header.

Desktop Overview requests `get_day_replay` only when Replay day opens or its scope changes. Rust filters timestamped calls by period, tool and project, lists active local dates and groups one day by absolute minute, session, project, tool and model. Using epoch minutes keeps repeated local clock times separate. This reuses the Flow projection without capability lists, prompts or commands. The desktop computes cumulative totals, distinct sessions and the highest-spend minute before rendering a windowed activity list. It ranks projects by full-day spend and builds up to five series of cumulative spend and calls per minute. The chart, activity strips and history share this ranking. Scrubbing and playback run locally without a query per frame.

Terminal graph primitives live in `src/ui/graphs.rs`. They provide relative block sparklines, ranked bars, and compact gauges without another charting dependency. Overview, Activity Pulse, Tools and Coach share a canvas contour renderer. Live activity plots use unrounded spend for geometry and peak detection. Date and amount readouts use the localized labels. The cursor moves independently of the canvas. Other desktop charts include D3-backed SVG stacks and rings, heatmaps, rank strips and gauges. The relationship explorer is the exception: `3d-force-graph` and Three.js provide the local WebGL scene, orbit controls, and object picking around deterministic positions and D3 forces. Type-specific depth planes, density-aware camera framing, drag, selection, and reduced-motion settling stay in the Svelte component; the library receives only the already-bounded local payload and performs no outbound request. `DashboardData.activity_timeline` is the chronological source for TUI Overview/Deep Dive and desktop Analytics. Desktop Overview uses `get_flow` to group Today and 24 Hours by hour, week and month views by day, and All time by month. On the other screens, Today, 24 Hours and 7 Days use hourly buckets, This Month uses hourly buckets until day 15 and daily buckets afterward, and 30 Days/All Time use daily buckets. `Period::Today` is the local calendar day so far. `Period::Last24Hours` is a rolling filter that usually includes part of yesterday. The tray requests a dedicated Today snapshot and renders compact totals plus urgent utilisation rows without mutating main-window filters. `DashboardData.daily` remains the sort-aware table source.

## Project Identity

Raw project strings come from each tool's local data. Before display, `tokenuse`:

1. normalizes path separators and trims trailing slashes
2. folds absolute paths to the nearest existing Git root when one exists
3. groups costs by that identity across tools
4. displays the shortest unique suffix, such as `tokens` or `dvr/tokens`

`cargo run -- --list-projects` syncs the archive, then prints both the compact project label and the raw project value so ingestion mistakes are easier to spot.

## Archive And Sync

`src/archive.rs` owns the SQLite archive. Schema v13 stores full `ParsedCall` rows, append-only limit snapshots, per-source fingerprints in `source_state`, and the transcript store behind Scrollback search. The v4 migration added Coach enrichment (`is_canceled`, prompt/response chars, elapsed time, code blocks, and file lists); v5 adds `interaction_mode`, `token_quality`, and `timestamp_quality`. Existing timestamped rows migrate as exact, and source fingerprints are cleared once so surviving sources can reparse with stronger metadata. Re-inserted duplicate rows backfill previously empty enrichment/provenance without clobbering stronger archived data. Calls remain unique on `(tool, dedup_key)`.

v6 adds `source_state.cursor_json`: an adapter-owned incremental-parse cursor persisted beside the fingerprint (purely additive — no forced re-parse). The `ToolAdapter::parse_with_cursor` hook receives the stored cursor and returns the next one; the default ignores cursors and parses fully. Claude Code is the only adapter that implements it: its session JSONL files are append-only, so grown files resume from a stored per-file byte offset instead of re-reading every session in the project directory (see the Claude Code tool doc for the mechanism and boundary caveats). The sync status line on both front-ends appends `· N tail-resumed` when any file resumed this way.

Targeted deletion happens only through supersession, where a new call carries the transient exact legacy dedup keys it replaces and those listed rows are deleted in the same transaction after the insert is accepted. Grok Build canonical reconstruction uses it to retire pre-reconstruction rows, and the Codex v6 re-keying uses it to retire legacy path-based rows (inheriting the replaced row's import-time cost when the token buckets match, so migration never reprices history). Historical rows with missing/unreconstructable sources are never bulk-deleted. Ordinary source deletion remains append-preserving.

The source fingerprint hook defaults to file metadata for file-backed sources and recursive directory metadata for directory-backed sources. Sources are tagged as session or limit sources. Session sources must parse calls successfully before their fingerprint is advanced; limit sidecars must parse limit snapshots successfully before their fingerprint is advanced. When a source fingerprint has not changed, sync skips parsing it. When it changes, sync parses the source, inserts only new call keys, stores any new limit snapshots, and updates the fingerprint.

Codex imports limit snapshots from the same rollout JSONL files as calls. Claude Code and Copilot import optional local sidecars from `<config dir>/tokenuse/limits/`: Claude Code reads a status-line JSON capture, while Copilot reads the local `copilot.json` written by the confirmed Config-page sync action. The opt-in `claude_subscription` and `codex_subscription` adapters write `claude_subscription.json` and `codex_subscription.json` sidecars from the same directory; they call Claude.ai's and ChatGPT's user-facing usage endpoints with a session cookie pulled from the OS keychain, and tag the resulting `LimitSnapshot` rows with the existing `claude-code` / `codex` tool IDs so gauges appear inside those sections.

The old JSON ingest cache is now legacy seed input only. New runs do not write `~/.cache/tokenuse/ingest-cache.json`.

### Transcript Store And Scrollback Search

v7 adds the Scrollback transcript store, entirely inside `archive.db`: a `transcripts` table — one row per turn, unique on `(tool, dedup_key)`, with `session_id`, `project`, `timestamp`, `user_text`, `assistant_text`, and an `origin` of `'prompt'` or `'full'` — plus an external-content FTS5 table `transcripts_fts` (`unicode61` tokenizer with `remove_diacritics 2`) kept in sync by `AFTER INSERT`/`DELETE`/`UPDATE` triggers. All five parsers capture full user and assistant turn text through two archive-only `ParsedCall` fields (`transcript_user`, `transcript_assistant`); thinking/reasoning text is excluded everywhere. The fields are written to SQLite during sync and never loaded back — `load_calls()` leaves them `None` — so the resident dataset stays text-free and the display `user_message` stays truncated at 500 chars.

The Antigravity adapter discovers one local transcript per conversation. Its fingerprint includes the workspace mapping from the optional summaries database. If the mapping becomes available later, duplicate call and transcript rows pick up the project while preserving imported token counts and cost.

The v7 migration seeds fallback rows from already-archived truncated prompts with `origin = 'prompt'`, so sessions whose source files were deleted before the upgrade stay prompt-searchable, then clears `source_state` to force one full re-parse that re-reads surviving sources with transcript capture and upgrades their rows to `origin = 'full'` (each adapter's fingerprint version, and Claude Code's incremental-cursor `PARSE_VERSION`, was bumped for the same reason). Transcript upserts are grow-only per column — a fresh parse of an append-only source is a superset of what was archived, so longer text wins and a weaker parse never clobbers captured text — with one exception: Claude tail-resumed continuations append their assistant blocks to the stored row, cooperating with the v6 cursor-based tail parsing. Superseded Grok Build and Codex rows delete their transcript rows in the same transaction as their call rows.

v8 is a one-shot cost repair with no schema change. Calls archived before Claude Opus 5 was priced matched no pricing row and fell through to the books' Sonnet 4.6 fallback, so they were billed at $3/$15 per MTok instead of $5/$25. The migration rescales those rows rather than recomputing them: Opus 5's input, output, cache-write, and cache-read rates are each exactly 5/3 of the Sonnet 4.6 rates they were charged at, so one factor restores the true cost — and unlike a recompute it preserves the 1-hour cache-write premium, which scales with the cache-write rate but is never persisted on the row. Web-search requests bill at $0.01 under both rows and are held out of the rescale; `speed = 'fast'` rows additionally take Opus 5's 2x multiplier, which the fallback row never carried. Rates are frozen literals rather than book lookups, because the repair must reproduce what was actually charged and the books move. Every row is checked against the fallback rates first and skipped if it already carries Opus 5 pricing, so anyone who downloaded corrected books before upgrading the binary cannot be double-charged; model ids are matched through the shared canonicalization, so dated and vendor-prefixed ids fold in while neighbours such as `claude-opus-5-fast` do not. This is a deliberate, versioned correction — archived costs are otherwise frozen at import time on purpose (see `remove_superseded_codex_rows`, which inherits import-time cost so history is never silently repriced).

v9 adds another guarded cost repair with no column change. It corrects September 2026 Fable/Mythos 5.1 cache-read overcharges, the canceled Sonnet 5 price increase, GPT-5.3-Codex Spark rows charged only for web searches while an exact zero-token-rate placeholder shadowed their priced family, and GPT-6 Astra rows whose total exactly matches the former Sonnet fallback formula. A full-history pass runs once during migration; afterward, the same idempotent checks are restricted to the primary-key range inserted by each new source batch plus exact older Cursor rows whose authoritative token reconstruction updated their cost. This prevents stale local pricing books from reintroducing the known errors without rescanning the archive. Already-correct, ambiguous, unrelated, and pre-transition rows remain frozen.

v10 extends that guarded pass for the September 22, 2026 launches and re-runs it once over full history. Claude Opus 5.5 ids inherited the Opus 5 row through longest-prefix matching, so Claude Code and Cursor rows were charged $5/$25 with 0.1x cache reads instead of $4/$20 with 0.05x. The buckets do not share one factor, so the repair recovers the hidden 1-hour cache-write count from the exact Opus 5 hypothesis and recomputes under Opus 5.5, dividing out and re-applying the 2x fast multiplier both rows carry. GPT-6 Sol and Luna Codex rows that exactly match the Sonnet fallback formula are recomputed at their official rates, alongside GPT-6 Astra. Re-running the whole chain also catches Astra rows in archives that reached v9 before the Astra repair joined it; every check proves the stale formula first, so rows that are already correct stay untouched.

v11 extends the same pass for two Claude ids the books lacked rows for, and re-runs it once over full history. Claude Haiku 5.5 matched no row and fell through to the Sonnet 4.6 fallback; every Haiku 5.5 standard-tier bucket ($0.10 input, $0.125 cache write, $0.01 cache read, $0.50 output per MTok) is exactly 1/30 of that fallback, so rows that prove the fallback formula are rescaled with web search held out, which keeps the hidden 1-hour cache-write premium. Any tool can reach the global fallback, so Claude Code, Cursor, and Copilot rows are all eligible. Prompts over 100,000 tokens stay at the standard-tier estimate because the books do not model Haiku 5.5's 5x long-prompt tier either. Claude Code Sonnet 5.5 rows inherited Sonnet 5 through longest-prefix matching and paid $0.20 instead of $0.10 per MTok for cache reads. That move is not proportional, so the repair recovers the 1-hour cache-write count from the exact Sonnet 5 hypothesis (or the canceled September increase, which dotted `claude-sonnet-5.5` ids escaped in v9) and recomputes under Sonnet 5.5. A row must match exactly one stale schedule and not Sonnet 5.5; rows with no cache reads price the same under both, so they are left alone. At the time, Cursor and Copilot still used their tool-specific Sonnet 5 prices for Sonnet 5.5.

v12 keeps the existing tables. It checks exact Codex GPT-6.1 through 6.3 and Gemini 4 Carbon, Hydrogen and Neon ids for the old fallback formula, using the call date to exclude pre-launch usage and select Carbon's introductory rate. It checks Claude Code Fable and Mythos 5.2 against the inherited 5.0 prices and reconstructs the one-hour cache-write count before applying the new rates and any Fast multiplier. It also checks Grok Build and Copilot Sonnet 5.5 against inherited cache-read rates. Copilot Sonnet rows with web searches are skipped because GitHub has no separate search price. As before, the same checks apply to new imports and refreshed Grok Build calls. Ambiguous costs stay unchanged.

v13 keeps the existing tables and extends the v10 and v11 Claude checks to the December 21, 2026 launches. Opus 5.6 and Sonnet 5.6 ids inherited the Opus 5 and Sonnet 5 rows through longest-prefix matching, so calls paid $5/$25 with $0.50 cache reads instead of $4/$20 with $0.20, or $0.20 instead of $0.10 for Sonnet cache reads. The repair proves the inherited price, recovers the one-hour cache-write count and recomputes at the 5.6 rates, keeping the Opus Fast multiplier. It covers Claude Code, Grok Build and Copilot. Copilot calls with web searches are skipped. The same checks run on new imports, so an older local pricing book cannot bring the error back.

`src/search.rs` is the query side. `search_transcripts(paths, query, filters)` opens its own read-only SQLite connection per query, so callers on any thread — the TUI key handler, the desktop `search_transcripts` Tauri command, the MCP `scrollback` tool — never contend with the sync writer's connection and can never mutate the archive. Raw input is sanitised into a safe MATCH expression: each whitespace-separated token becomes a quoted phrase (neutralising FTS5 operators such as `-`, `OR`, and `NEAR(`), the final token matches by prefix, and terms are ANDed. Ranking uses bm25 with user text weighted 2:1 over assistant text (prose outranks code-heavy assistant output); results are grouped per session — 20 by default, capped at 50 — each with up to three snippets carrying highlight spans, a `prompt_only` flag for sessions whose only matches are migration-seeded prompt fallbacks, and the session's summed call cost. The project filter accepts a project identity and is expanded to every raw archived project string it groups. Two full-text scans serve the whole request. The first ranks filtered turns and counts matching sessions before the limit. The second builds excerpts only for the top three turns in each selected session. Keeping the full-text cursor on the outside of both joins avoids repeating the prefix lookup for each archived turn. The unicode61 tokenizer means word/prefix matching only: no infix substring matches and weak CJK segmentation.

## MCP Server

`src/mcp.rs` is a read-only MCP server with a transport-agnostic core: `McpServer::handle_line(&str) -> Option<Value>` parses one JSON-RPC message and returns the response (`None` for notifications), with a 15-minute-TTL data cache fed by `archive::sync_and_load`. Two transports front it:

- **stdio** (`tokenuse mcp`): newline-delimited JSON-RPC on stdin/stdout, spawned per client session. No network, no async runtime.
- **Streamable HTTP** (`src/mcp/http.rs`; `tokenuse mcp --http`, or the desktop app's Config-page toggle): a hand-rolled `std::net::TcpListener` bound to `127.0.0.1` only — still no async runtime and no new dependencies. `POST /mcp` carries one JSON-RPC message per request and answers `application/json` (HTTP 202 for notifications); `GET` is 405 and no `Mcp-Session-Id` is issued, which is the spec's stateless mode. Every request must present `Authorization: Bearer <token>` — the token lives beside the pseudonym salt at `<config dir>/tokenuse/mcp-token` (0600 on Unix; created on first use, deleted to rotate) — and `Host`/`Origin` headers must be localhost, so browsers and DNS-rebinding pages cannot reach the endpoint. One shared `Mutex<McpServer>` serves all connections (thread-per-connection, `Connection: close`), so the TTL cache is shared and tool calls serialize. Shutdown raises an `AtomicBool` and self-connects to unblock the blocking `accept()`.

The desktop backend hosts the listener via `desktop/src-tauri/src/mcp_http.rs` (process-global handle; started at launch when `config.json`'s `mcp.http_enabled` is set, toggled by the `set_mcp_http_enabled` / `set_mcp_http_port` commands). The snapshot carries only `{enabled, port, running, endpoint, last_error}`; the token is fetched on demand by `reveal_mcp_token` and never rides the 3-second poll. The desktop endpoint always pseudonymises project names; `--real-names` exists only on the CLI transports.

See [MCP server](mcp-server.md) for the full transport internals (request lifecycle, security-gate matrix, shutdown, data-freshness cache) and the four tools' input and output schemas, with diagrams.

## Deduplication

A single shared `HashSet<String>` is passed through every adapter during a run. Each parser creates a stable `dedup_key` for the call shape it understands:

- Claude Code: message id, falling back to timestamp; within a file, later streamed lines of the same message id merge into the first line's call instead of being dropped
- Grok Build bubbles: conversation id, timestamp, and token counts
- Grok Build Agent KV: request id
- Grok Build Agent transcripts: transcript path, conversation id, and turn index
- Codex: session lineage (the fork parent's session id when forked, else the session's own id) plus the cumulative token breakdown, so forked rollouts that replay parent history collide instead of double counting
- Copilot: session id and message id
- [Antigravity](tools/gemini.md) uses conversation ID and planner step index. Legacy Gemini CLI uses session ID and message ID. Both share the `gemini` tool ID and use distinct deduplication keys.
- [Muse Code](tools/muse-code.md) uses the envelope ID, or the stream ID and sequence. Its append cursor replays recent run boundaries to match late activity. On conflict, longer ordered lists replace shorter ones without changing usage or cost. The archive cursor holds file positions and session metadata without prompt text or commands.

Session counts are tool-qualified, so `claude-code:s1` and `codex:s1` remain separate sessions even if the raw session id text matches.

## Pricing

Pricing is embedded as two compile-time books under `costs/`. At runtime, `PriceTable::configured()` uses a complete local `pricing-upstream.json`/`pricing-overrides.json` pair only when its latest checked/generated date is at least as new as the embedded pair; otherwise the embedded books win. A legacy local `pricing-snapshot.json` is still accepted for older installs.

```mermaid
flowchart LR
    A[tool + raw model + timestamp] --> B[canonicalize]
    B --> C{tool alias?}
    C -->|yes| D[tool target]
    C -->|no| E[model target]
    D --> F{tool-scoped active date-window row?}
    E --> F
    F -->|yes| G[price row]
    F -->|no| H{global alias or row?}
    H -->|yes| G
    H -->|no| I{prefix match?}
    I -->|yes| G
    I -->|no| J[fallback model]
    G --> K[cost_usd]
    J --> K
```

Pricing canonicalization lowercases model names, drops a vendor prefix such as `anthropic/`, and strips an `@pin` suffix, but deliberately preserves trailing model-snapshot dates so an older exact variant can retain its historical rate. Aliases such as `anthropic-auto`, `openai-auto`, and `gpt-5.6` resolve through the overrides book. Tool aliases are scoped, so Copilot display names and Grok Build Fast-id rewrites do not affect other tools. Price rows may define an inclusive `effective_from` and exclusive `effective_to`; Grok Build's legacy flat Auto rate uses the latter so unresolved calls stop receiving that obsolete estimate when routed-model billing begins.

The pricing formula is:

```text
cost = multiplier * (
    input_tokens * input_rate
  + output_tokens * output_rate
  + cache_creation_input_tokens * cache_write_rate
  + cache_creation_1h_share * cache_write_rate * 0.6
  + cache_read_input_tokens * cache_read_rate
  + web_search_requests * web_search_rate
)
```

Claude fast mode uses the model row's `fast_multiplier` when present. The `cache_creation_1h_share` term is the 1-hour-TTL share of cache writes (currently only reported by Claude Code); Anthropic bills 1h writes at 2x base input versus 1.25x for 5m, so the share adds a 0.6x surcharge on top of the books' 5-minute cache-write rate already charged in the line above. The share is a transient import-time pricing input and is not persisted to the archive. Cache-rate labels in the UI are derived from `cache_read_rate / input_rate`, not from observed cache-hit percentage. The maintainer CLI refresh command reads `pricing-sources.json`, fetches configured upstream feeds and official-source tables, then rewrites both checked-in books:

```bash
cargo run -- --refresh-prices
```

The TUI and desktop configuration pages can also download the published pricing books into the local config directory after confirmation and reload pricing in-process. Because the archive stores `cost_usd` at import time, refreshed pricing normally applies to newly imported calls; existing historical rows keep their original USD cost. The guarded v8 through v12 repairs described under [Archive And Sync](#archive-and-sync) are narrow, versioned exceptions. Builds made with `--no-default-features` compile without these download actions.

See [Pricing and cache rates](pricing.md) for provider source quotes, current cache-read multipliers, and parser caveats.

## Reports

Press `e` on Overview, Deep Dive, Usage, or Session to open the report picker. Output defaults to the user's Downloads folder, falling back to `~/Downloads` and then `<config dir>/tokenuse/reports/` if the platform does not expose a Downloads directory. Press `f` or `b` inside the report picker to choose another folder for the current TUI session. Filenames use a local timestamp including milliseconds and the chosen period and project slug. Social banners use the period and pixel size instead of the project. A CLI batch shares its timestamp and dataset.

Reports are built from raw `Ingested` calls and limits through `ReportDataset`, not from the visible dashboard snapshot. Scope is period plus project or all projects; tools are always included together. Redaction is off by default and, when enabled, replaces prompts, shell commands, raw paths, session IDs, and dedup keys with report-local placeholders while preserving totals and costs.

| Format | Output | Notes |
| --- | --- | --- |
The desktop `report_preview` command uses the same scope resolution and SVG generators as the share image and social banners. It returns an SVG string for an image data URL. Preview and visual-only batches skip raw call serialization. A mixed batch builds the detailed dataset once. Redaction also suppresses command rankings because a script’s file name can identify a project.

| Format | Output | Rendering |
| --- | --- | --- |
| HTML | One self-contained file | Escaped markup, inline vector charts and responsive print, light and dark styles. No scripts or remote resources. |
| PDF | A4 landscape | Fulgur renders the deck with explicit print styles. Spend trace requires live spend. Account pages group up to six latest snapshots each. |
| SVG and PNG | 16:9 share image | A common SVG scene feeds the vector file, desktop preview, 2× PNG and Excel cover. `resvg` rasterises locally. |
| Social banner | PNG at 1200 × 630, 1080 × 1080 or 1080 × 1920 | `banner.rs` draws period totals, the leading model and the leading tool. It must not read project, session, command or path fields. |
| JSON | One file | Pretty-printed full `ReportDataset`. |
| Excel | One workbook | `rust_xlsxwriter` writes the cover, Summary with charts linked to Pulse, and filterable detail sheets. Only known numeric columns become numbers. |
| CSV | One directory | Per-area tables with spreadsheet formula protection, including pulse, work hours and core tools. |

The landscape in visual reports uses Overview's buckets: hours for Today and 24 Hours, days, or calendar months for All Time. `src/reports/charts.rs` ports the `terrain` function in `desktop/src/charts/landscape.ts`. Both are tested against `desktop/tests/fixtures/terrain.json`. After an intended change to the surface, run `node tests/terrainFixture.mjs` from `desktop/` and update the Rust port to match. Row trends share the landscape's buckets. Neither is part of the JSON or CSV output.

`src/reports/theme.rs` mirrors the desktop colour tokens and is tested against `tokens.css`. `src/reports/fonts/` holds static Latin subsets of Inter and JetBrains Mono. HTML and SVG embed them as data URLs, Fulgur receives them as assets, and `resvg` loads them ahead of the system fonts. See its README to rebuild them.

Activity tokens sum input, output, cache reads and cache writes. Reasoning is reported separately. The live pulse keeps empty time buckets, including both partial hours of a rolling 24-hour window. Work hours use ISO weekdays and local hours. Parallel metrics group calls by elapsed minute and distinct tool-qualified session ID. Undated calls can contribute to All Time totals but never enter time charts. Core tools, commands and MCP servers each divide the parent call’s spend and tokens across their own occurrences. Keep these three families separate when totalling costs.

## Configuration And Currency

Runtime settings live in the platform config directory under `tokenuse`:

| File / directory | Purpose |
| --- | --- |
| `config.json` | User overrides, currently the display currency |
| `archive.db` | Durable local usage archive and transcript index loaded by the dashboard |
| `exchange-rates.json` | Locally downloaded copy of the published currency snapshot |
| `rates.json` | Legacy local currency snapshot, accepted for older installs |
| `pricing-upstream.json` | Locally downloaded broad pricing book |
| `pricing-overrides.json` | Locally downloaded official overrides and aliases |
| `pricing-snapshot.json` | Legacy local pricing snapshot, accepted for older installs |
| `mcp-salt` | Persistent salt for MCP project-name pseudonyms |
| `mcp-token` | Bearer token for the opt-in MCP HTTP endpoint (owner-readable only; delete to rotate) |
| `reports/` | Fallback output directory when no Downloads folder can be resolved |

USD is the default display currency. The dashboard still stores calculated spend as `cost_usd`; aggregation sums USD and formats the final display values through the active currency table.

The clear-data Config action deletes and recreates `archive.db`, then reimports local tool history immediately. Rebuilt rows are priced with the current configured pricing table. It intentionally does not delete `config.json`, local `exchange-rates.json`, legacy `rates.json`, local pricing books, legacy `pricing-snapshot.json`, or generated reports.

`costs/exchange-rates.json` is the embedded fallback snapshot. The TUI and desktop configuration pages can download the latest published copy after confirmation from:

```text
https://raw.githubusercontent.com/russmckendrick/tokenuse/refs/heads/main/costs/exchange-rates.json
```

That local rates download writes `<config dir>/tokenuse/exchange-rates.json` and reloads the currency table immediately. Existing local `<config dir>/tokenuse/rates.json` files are still accepted as a legacy fallback. Builds made with `--no-default-features` compile without this download action.

The weekly GitHub Action joins Frankfurter's USD-based v2 rates with the [asset catalogue](https://api.frankfurter.dev/v2/currencies) by currency code. It selects assets of type `currency` before validating three-letter codes and excludes XDR. This keeps crypto assets such as BTC and AAVE and precious metals out of fiat display rates. Run the same refresh locally with

```bash
cargo run -- --generate-currency-json
```
