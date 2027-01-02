# Desktop App Usage

The desktop app is a Tauri v2 and Svelte frontend over the same local Rust core as the TUI. It shares the archive, configuration, currency and pricing books, sample data, refresh worker, session details, quota snapshots, and report generator. It does not send usage telemetry or require provider API keys.

## Try the desktop demo

Open the [interactive demo](https://tokenuse.app/#dashboard) to explore a week of sample activity before installing. Choose any view to explore it yourself, or select **Play tour** for a guided pass. Select **Pause** or use any view to take over. The sample week ends on your local calendar date.

In **Overview**, select a project to see how its spend splits across tools and models in **Trace**. Switch to **Matrix** to compare project and tool pairs. In **Transcript search**, try `calendar` and open the first match. Step through the calls in **Call Detail** to see which commands ran and what each call cost.

In [Runway](https://tokenuse.app/#runway), switch between the 7-day and 28-day averages to see how the forecast changes. Adjust **Future daily spend** to try a different pace for the remaining days. On the last day of the month, the example shows the total so far.

The [Model Simulator](https://tokenuse.app/#simulator) lists the cheapest models that meet a minimum benchmark score for a set of sample calls. The [Quick View preview](https://tokenuse.app/#quick-view) shows a day of activity and weekly plan limits. In [Reports](https://tokenuse.app/#reports), switch on **Hide project names** to see how redaction changes the sample exports.

The website searches synthetic examples in your browser. The installed app searches your local archive even in sample mode.

## Install And Open

Install on Apple Silicon macOS with Homebrew Cask:

```bash
brew install --cask russmckendrick/tap/tokenuse-desktop
open -a "Token Use"
```

The macOS app also ships as a signed and notarized Apple Silicon DMG. Linux builds are published as unsigned AppImage, deb, and rpm assets for AMD64 and ARM64. Windows builds are published as Authenticode-signed AMD64 NSIS and MSI installers. Verify the matching `.sha256` file before running any downloaded asset.

## Application Shell

Use the button beside the Token Use mark to collapse or expand the sidebar. The app remembers this choice and the light or dark theme on this device. Expand **Tools** to see shortcuts for tools with recorded calls or visible plan limits. This list includes older activity regardless of the selected period. Turn on **Settings → Preferences → Desktop → Show all tools** to include unused tools. This switch is off by default and only affects the sidebar.

| Section | Pages |
| --- | --- |
| Usage | Overview, Analytics, Coach |
| Breakdowns | Projects, Models, Tools |
| Flow | Trace, Matrix |
| History | Sessions, Transcript search |

**Settings** lets you search across five groups of controls. Select **Tools** for an overview of today. Its disclosure arrow shows the available tool pages ordered by today’s calls.

Use **Jump to** to find pages, projects, tools, models, the 3D graph and common actions. The arrows in the toolbar move through your navigation history. Refresh and Export report are always available. The period selector and **Filters** apply to the current page. Tools overview always shows today. Transcript search has its own search and filter controls.

The footer shows live or sample source, currency, and context-sensitive shortcut hints: period, tool, sort, and project shortcuts are listed (and only act) on pages that show those controls. Refresh, report, configuration, and sync results appear as temporary bottom-right toasts instead of permanently consuming header space.

Long tables and result lists have bounded heights, sticky column headings, and their own scrollbars. Selecting All Time therefore adds scrollable rows without stretching every panel on the page.

## Screens

### Overview

Select **Estimated spend** to switch between spend, calls and tokens. The chart follows this choice. Use the mountain or bars control to change how it is drawn. The back ridge shows the selected metric at each interval. The contours below add depth. Hover, replay or use the arrow keys to inspect an interval. Selecting one shows its linked sessions in place of Plan limits. Clear the selection to return to limits.

Particles rise and fade behind landscape charts throughout the app. On Overview the foreground contours also move when WebGL is available. The measured values, date markers and pointer targets stay in place. Hovering or selecting an interval keeps motion running. **Replay period** pauses it during playback. The wave button beside Replay period pauses or resumes chart motion across the app and saves your preference on this device. Animation stops off screen, in hidden windows and when reduced motion is enabled.

The chart uses hourly intervals for Today and 24h, daily intervals for 7d, 30d and Month, and monthly intervals for All time. The comparison uses the preceding window of equal length where it has a nonzero baseline. Undated usage counts towards All time totals only. Switch between Projects, Models and Tools below the chart. Each row opens its detail page.

Choose **Replay period** to move through the chart intervals. For a closer look, select a date on a daily chart and choose **Replay day**. Without a selected date, playback starts on the latest active day in scope. Use the date menu or the arrows beside it to switch between active days. Choose **All time** to reach older dates. **Today** has a single date to replay. In **24h**, only the part of each local day inside the rolling window appears.

Playback skips idle minutes. Pause, choose a speed, drag across the plot or focus it and use the arrow keys, Home and End. With reduced motion enabled, press **Play** to start. The clock ring tracks your progress through active minutes. The totals show usage so far, the bars show how much of the day's total you've reached and **This minute** shows what the current minute added.

The upper chart stacks cumulative estimated spend by project. The bars below count calls per active minute. Hover to preview a minute without moving the playhead. Choose **Peak spend** to jump to the largest cost increase or **Calls per minute** to jump to the most calls.

**Project activity** uses the same colours throughout the day. When there are more than five projects, the four with the highest spend get their own strips and the rest share **Other projects**. Each strip shows calls relative to its own busiest minute. Select it to jump there. The amount beside the project is its spend through the selected minute.

The table shows activity through the selected minute, newest first. Calls in the same minute, session, project, tool and model share a row. Open a live row to inspect its session. Back restores your place. Press `Esc` or select **Overview** to leave replay.

Overview, Trace and Matrix use an illustrative sample dataset when sample mode is active. The sample relationships have no matching session transcripts. Open Sessions to browse the separate sample session list.

Plan limits shows current primary windows with remaining capacity and reset times. Open a tool for additional windows, including Claude Extra Usage and Codex Spark.

### Analytics

Open **Analytics** to explore trends, compare models, forecast spend in [Runway](#runway) or inspect [Parallel sessions](#parallel-sessions). The timeline and distribution views keep cost, calls, sessions and cache hit in view.

- **Timeline** switches between Trends, Tool mix and Activity by hour. Trends opens on peak spend. Move over a point to preview it, click to keep it selected or use the arrow keys. Spend rises above the timeline and calls extend below it. Each track has its own scale. Use Landscape or Bars to change the view while keeping the same date selected. Tool mix stacks spend by tool, hourly for Today and 24 Hours and daily otherwise. The weekday grid shows exact activity token counts.
- **Distribution** compares providers or tools. Select a segment or a legend row to inspect spend, calls and share.
- **Rankings** maps calls by project, model or project and tool. Larger rectangles represent more calls. Select one to open its detail page. The adjacent ranking retains costs, session averages or cache metrics.
- **Activity** compares each category’s share of calls in the outer ring with its share of spend in the inner ring. Focus a row or select a segment to inspect both shares. Switch to **Top Sessions** for a map of session calls.
- **Commands** sizes rectangles by invocations of core tools, shell commands or MCP servers. One model call can invoke several commands. Hover to preview a share or select a rectangle to keep it highlighted.
- **What changed?** ranks increases and decreases by the size of the change. Read the waterfall from left to right to see how the largest changes add up to the new total. Choose **Cost**, **Calls** or **Tokens**. Switch between projects, models, tools and sessions to see the same totals from different angles. Select a row to see its sessions, then open a live session for the details. Arrow keys move between rows and Enter selects one.
- **Model simulator** uses the selected period, tool and project. Choose one source model or **All models** under **From**, then choose a priced alternative under **To**. Read each ribbon from recorded cost on the left to estimated cost on the right. A narrower end means a smaller estimate. Select a ribbon or its label to follow a group into its sessions.

### Runway

Open **Analytics → Runway** and enter a monthly target in the display currency. The device remembers one target per currency, with a separate set for sample mode. Clear the field to remove it. Tool and project filters scope the spend being compared with this target. Runway always uses the current local calendar month, regardless of the header period.

The contour shows recorded spend through the latest refresh. The dashed line projects the days from tomorrow to month end. Select **7 days** or **28 days** to set the daily average from complete local dates. Gaps count as zero, including missing logs. The chart withholds the projection if those dates have no spend. Hover or use the arrow keys for cumulative totals.

Move **Change future pace** to try a different daily spend. A dotted line keeps the original pace visible for comparison. The first day over target follows the scenario. The daily allowance divides the remaining target across the remaining full days. It bottoms out at zero and disappears on the last day. This is an estimate of API-equivalent spend. It does not enforce a limit or predict a subscription invoice.

### Parallel sessions

Open **Analytics → Parallel sessions** and pick an active day in the current filters. Each coloured layer represents a distinct session with at least one call in that minute. Switch between **Sessions**, **Calls** and **Cost** to see how much each session contributed. A gap in activity breaks the layer. Only calls with exact timestamps and session IDs count. A shared minute indicates activity close together, without proving simultaneous execution.

The chart starts at the minute with the most sessions, using call count to break ties. **Shared minutes** compares minutes with two or more sessions against all active minutes. Spend in those minutes includes every matching call. Hover for a preview. Click or use the arrow keys to pin a minute, then focus a row to highlight its session across the day. The buttons next to **Peak sessions** jump between shared minutes. Select a live row to open the session. Returning restores the day, minute and list position.

### Compare cost and quality

In **Model simulator**, choose the test closest to the work you do. [LiveBench](https://livebench.ai/) separates fixes to existing repositories (**Coding**) from multi-step development (**Long Agentic**). [MirrorCode](https://epoch.ai/benchmarks/mirrorcode) measures how well agents recreate programs. [Arena Coding](https://arena.ai/leaderboard/agent/code) measures performance in real coding sessions. Arena reports index points. The other charts use a 100-point scale. Compare results within one chart.

**Read the scorecard.** The seven gauges follow the selected model. Hover or focus a chart point to preview its scorecard. Choose **Coding**, **Agentic** or **Terminal** for a relevant test with coverage where possible. Select any gauge to switch tests. A dash means no matched score. The count below each gauge includes distinct models with a published score and complete prices for the selected calls. A score can still appear on a gauge when the chart cannot price that model.

- **Terminal-Bench 2** compares command-line tasks using the same Terminus 2 agent.
- **Aider Polyglot** compares edits across six programming languages. Check the edit format in the inspector.
- **FrontierCode** shows the mean of five runs with the indicated agent. The date is the snapshot check date.
- **LiveBench edition** changes the two LiveBench gauges together. Use one edition at a time. Task difficulty can change between releases.

The Arena gauge scales to the highest matched index in the book. Other gauges run to 100. Gauges default to the highest available effort until you select a specific run. They measure different tasks, so compare models within one test.

1. Start with **All models** or narrow the calls with **From**. Each dot represents one tested model and effort setting. The chart requires a price for every selected call. The **To** menu still includes models with incomplete pricing or no benchmark.
2. Follow the green line to read the highest score available at each cost. Hover or tab to a point for the date, cost and score. The inspector shows MirrorCode standard errors and Arena confidence intervals when available. Filter effort to compare like settings.
3. Raise **Minimum score** and choose the lowest-cost match, or select a point with a click or Enter. The cost ribbons and session estimates follow the new target.
4. When a single exact source ID has a result at the same known effort, the inspector can show the score difference. Otherwise it shows the best score within the target cost. A benchmark reflects its particular test and agent. The cost calculation keeps your recorded token counts fixed, even when comparing different efforts.

The app includes an offline snapshot. Confirm a pricing download in Settings to update it. See [benchmark sources and matching](../development/pricing.md#model-benchmarks) for the data and attribution.

The charts include the full filtered population. **Other** combines contributions outside the labelled groups. **Other or unassigned** also includes calls without a session ID. A map with many items groups smaller rectangles under **Remaining groups** while keeping their individual rows in the ranking. Use the arrow keys to inspect rows and Enter to follow a link.

**Comparison windows.** For Today, the baseline is yesterday from midnight for the same length of time, so a morning isn’t compared with a full day. For 24 Hours, the baseline is the 24 hours immediately before the selected window. For 7 Days and 30 Days, the comparison uses the preceding 7 or 30 local dates. This Month uses the same number of preceding dates as the month has covered so far. Choose a shorter period than All time for **What changed?**. New and stopped rows refer to recorded calls in those two windows. A missing baseline can also mean older logs were unavailable.

**Reading a simulation.** The estimate holds token counts, cache use and web searches constant. It uses the selected model’s standard speed and local prices for the original tool and call date. Undated calls use current rates. Archived cache writes use the default duration because the archive does not keep the one-hour split. Check **Calls priced** for coverage. Calls without a usable target price drop out of both costs. This calculation cannot predict changes to output length, caching, model availability or subscription charges. It never sends a prompt or changes an archived cost.

Top Sessions rows are links: select one (click, `Enter`, or `Space`) to open that session in the full session view, alongside the existing session picker. Closing the session view returns to the page it was opened from, at the scroll position you left. Project rows link too: selecting one on Overview, Analytics, or a tool page opens that project's dedicated page. Model rows behave the same, opening that model's page.

The desktop uses orange controls on charcoal in dark mode and indigo controls on white in light mode. Hovered chart values are exact for that bucket; bars, heat intensity, and row rank fills are relative to the visible dataset. Ranked tables carry that relative magnitude as a quiet wash across each row's background with a thin underline of the same length along the row's bottom edge (hover a row for the exact percentage) rather than a meter column, so the full project and model names keep the space.

### Trace and Matrix

Trace starts with the leading project. Select the centre label to find another project, tool, model, Core tool or MCP server, or choose All usage. The controls on either side choose the breakdowns. Select a branch to narrow the opposite side. A dashed line marks a relationship with zero usage for the chosen measure. Select it again to release it. The dial shows how much of the period total is selected. When counting Core tool or MCP server invocations, the share uses all invocations of the same kind. When both are selected it uses co-occurring invocation pairs. **View sessions** opens the matching list and each entry links to its full session.

Matrix compares two dimensions. Swap axes in the upper-left corner. Cell colour uses a logarithmic scale across the whole matrix. The small charts share a time axis and each uses its own peak. Hover or focus a cell to preview its trend above the grid. Select it to keep that trend visible and explore the dates with the pointer or arrow keys. The selected cell shows its value, its share of each total and its linked sessions. The charts share selections and the Spend, Calls or Tokens measure. Paging large lists preserves their full totals. Core tool and MCP counts represent invocations. Spend and tokens are divided between invocations, so calls without a capability do not contribute to that breakdown. The sample relationship dataset is illustrative and has no archive session links.

### 3D graph

Use **Jump to → 3D graph** to open the original explorer.

Graph turns the same local usage calls into an explorable 3D relationship space. **Projects** connects each project to the AI tools and canonical models it uses; **AI stack** connects tools to their models and the projects driving them. The period, tool, and project filters in the page header scope every node, edge, total, and last-active date.

Calls is the default relationship weight, while Spend and Tokens change node size, edge strength, and which entities survive the display cap. Core tools and MCP servers are optional layers so the initial map stays legible. The explorer shows the strongest 30 projects, 24 models, 12 Core tools, and 12 MCP servers, reports when more detail exists, and recommends narrowing the shared filters rather than presenting a hairball.

Drag the background to orbit, scroll to zoom, and drag a node to pin it temporarily in the force layout. Select a node to hold its immediate neighbourhood in focus and inspect complete totals plus its strongest visible relationships. Search jumps directly to a visible project, tool, model, Core tool, or MCP server; the arrow keys provide an equivalent keyboard path through the canvas. Project and model details use the same origin-aware drill-in as ranked tables; returning restores the lens, metric, layers, selection, and 3D camera. Tool nodes open the matching direct tool page. The graph remains entirely local and never includes prompt text, sessions, file paths, shell commands, or network-derived data.

### Coach

Coach turns your local usage history into a practice report card. It is entirely on-device — the analysis is deterministic Rust over the archive, with no network or AI calls (see [Coach engine](../development/coach.md) for the algorithms and attribution).

- **Report** shows the overall grade, clean rules, findings, streak and code output. Select Prompt Quality, Session Hygiene, Code Review or Tool Mastery to see its weekly scores, changes and top issue. The trend dates identify the local Monday of each active week. Choose **Flow and pace** for focus metrics, recent daily scores, streaks, late-night and weekend shares, and burnout alerts. Priority findings open directly in Findings.
- **Last 3 hours** compares interactive turns in 15-minute intervals with the preceding three hours. The upper chart shows recent activity. The lower chart mirrors the preceding window at the same scale. Hover or use the arrow keys to inspect an interval. Read the suggestion beside each signal and open its linked session when available. This view follows the tool and project filters and uses a fixed window regardless of the header period. The **Coaching alerts** button controls notifications across all live activity.
- **Findings** lets you filter by severity and inspect a rule, its trigger rate, advice and up to 50 evidence samples. Open a session from its evidence and go back to return to the same finding. **Ignore** removes a templated prompt from prompt findings and **Restore all** brings ignored prompts back. Expand the setup section for unscored recommendations.
- **AI Output** shows six summary figures, generated lines and a three-interval moving average alongside a selectable language, model or project ranking. Intervals are 30 minutes for Today and 24 Hours, hourly for 7 Days, daily for 30 Days and This Month, and monthly for All time.
- **Activity** includes Work Hours, Calendar, Projects and Period Trend. Work Hours compares weekday and weekend activity. Period Trend shows spend and calls. Calendar shows a trailing year for All time or about nine weeks for shorter periods. Dimmed days outside the selected period are still selectable. Choose a day, then a session, to search and inspect its calls. Projects pairs a ranked list with hours, tool coverage, AI output, languages, hot files and a link to the project.

Coach grades interactive work only. Scripted runs (`claude -p`, Agent SDK apps, `codex exec`) are left out, and so are messages the agent harness writes on your behalf (system reminders, subagent boilerplate, task notifications, image placeholders, compaction summaries). They still count everywhere else in the app.

Findings respect the header tool and project filters. Rules only count tools that can actually produce a signal — a tool whose logs lack, say, cancellation events never inflates a cancellation rate. Older archived calls whose source files are gone are excluded from rule denominators rather than counted as clean.

### Reading the trends above lists

Projects and Sessions split dated spend by project. Models splits it by model. Tools shows today’s hourly tokens by tool. Transcript search shows indexed entries by tool while browsing. The chart uses every matching row and includes quiet intervals. When several groups contribute, the largest appear as coloured layers and **Other** combines the rest. A single series keeps the landscape view.

Move across the plot to see the total and each layer’s value at that time. Click or use the arrow keys to keep an interval selected. Hover or focus a legend entry to highlight its layer. Select it to keep the highlight and select it again to release it. Highlighting leaves the list and its filters intact.

### Sessions

Search the current period’s sessions by project, tool, model, date, time or session key. Dates work as displayed or in `YYYY-MM-DD` format. The chart and average cost per session cover all matching sessions. A model search includes the whole session, even when several models handled its calls.

In live data, each row shows when the session was last active and its share of matching spend. Hover over **Model mix** in a row for the call counts by model. The small **Call activity** chart divides that session’s own time span into 24 equal intervals, scaled to its busiest interval. Hover for the exact time range. A single mark means all timed calls have the same timestamp. Undated calls count towards All time totals and stay off the charts.

Scroll through the full list, or press `s` for the session picker. Opening a session shows its totals and calls. Filter the calls by time, model, cost, tool, prompt or shell command. Back restores the list search and scroll position.

Select a call to open **Call Detail** alongside the list. The panel shows the complete prompt and any commands, token breakdown, pricing and quality information. Use the previous and next buttons or the up and down arrow keys on a selected row to compare matches. `Esc` closes the panel, then clears an active call filter, then returns to the previous page.

### Transcript search (Scrollback)

Open **Transcript search** from History or press `/`. With the field empty, you can browse searchable sessions across all dates, newest first. The landing page shows project names, tools, counts and times. Prompt and reply text stays hidden until you search.

The chart counts indexed entries by month, or by day when all dated entries fall in one month. Entries without timestamps count towards the total only. An entry is an archived call with saved text. One prompt can span several calls. The 24 marks in **Active hours** run from midnight to midnight in local time. Stronger colour means more entries in that hour of the session. Hover over the strip for counts.

Use **All tools** or **All projects** to narrow either view. The count beside the heading shows browsable sessions until you search. It disappears while the query runs and returns with the number of matching sessions. A tool can have usage in Sessions without any stored transcript text. A **prompt only** label means only saved prompt excerpts are searchable. If recent conversations are missing, use **Refresh archive**. The next sync can backfill newer Codex messages from rollout files still on disk.

Type two or more characters to search after a 300 ms pause, or press `Enter` to search immediately. Each word must match. The final word can be a prefix, so `lifeti` matches `lifetimes`. Search returns the 20 best matching sessions and shows the total number found. Each group shows the tool, project, latest matching time, session cost and match count. Up to three excerpts identify the speaker and highlight matching words.

Select a session or press `Enter` or `Space` on its row. **Back** restores your query, filters and place in the list. Press `Esc` to clear a query and browse again. In sample mode the search still reads the local archive. Switch to live data to open a session. Transcript text lives in `archive.db`. **Clear Data** in Settings deletes the archive and rebuilds it from available files.

### Tools

**Antigravity** includes new [Antigravity transcripts](../development/tools/gemini.md) and legacy Gemini CLI sessions. Existing filters and plan prices use the same `gemini` ID. Use **Refresh archive** to pick up local activity, then select **All time** on Overview for older sessions. These files contain token counts without account quota windows.

**Muse Code** reads [local sessions and subagents](../development/tools/muse-code.md). Set `MUSE_SESSIONS` to the sessions directory if it lives elsewhere, then refresh the archive. The tool includes prompts in transcript search, records commands as text and has no quota sidecar.

**Tools** shows today from local midnight, ordered by calls. It has one point for each hour so far, so the chart starts short and fills in through the day. Filter by tool name or one of its top models. The totals include all activity from the matching tools. Hover over the landscape or a row chart to compare the same hour across tools. Click the landscape or use the arrow keys to keep an hour selected. Each small chart scales to its own peak. The values give exact hourly counts. Sample data shows percentages of each tool’s peak and omits the combined token chart.

Each row shows calls, share of calls, tokens, cost and last use. Select it to open the tool. Idle tools remain visible. **Plan limits** includes current gauges and reset times even for idle tools. **Top models** lists up to three models for the busiest matching tool. Its sort control uses the shared sort setting. Select a model to open its detail page.

When a subscription price is available, **Plan limits** and the tool console compare this calendar month’s API-equivalent spend with the monthly plan price and show the multiple. Enter prices in USD in **Settings** under **Plan Value**. The display uses your chosen currency. Detected ChatGPT Plus, ChatGPT Pro, Copilot Pro and Copilot Pro+ plans have built-in defaults. Organisation-paid tiers use only prices you enter.

The direct tool entries open dedicated pages with the selected time range. Each page has larger cost, call, session and cache summaries and the tool’s current utilisation console. In **Activity**, switch between top projects, models and sessions to see their call shares. Session rows open the full session view, and closing it returns to the tool page. Tool marks are displayed without decorative icon boxes so the summary row has more room for data.

Copilot AI Credits rows show exact used and remaining/total credits, reset time, plan, and additional-usage status. Business or Enterprise payloads that hide per-seat credits show an organization-managed row rather than a blank console. A limit whose reset has passed, or whose reset-less snapshot is over a week old, dims as stale and is hidden one week later.

### Models

Models groups canonical models by provider across all tools. Search by name, canonical ID, family or provider. Equivalent dated IDs and vendor paths fold into one row. Automatic routers keep their provider labels, such as **OpenAI (auto)** or **Anthropic (auto)**.

Compare costs and calls across all five periods. Select a period heading to update the ranking, chart, provider totals and shares, and cache hit rates. The main chart shows spend across matching models. Each small chart uses the same dates and scales to that model’s peak spend. Inactive models remain visible for comparison. Use the arrow keys to move between rows. Click a row or press `Enter` or `Space` to open its model page. Back restores the search and scroll position.

Model rows are links everywhere the shared model table appears — Overview's Top Models, Analytics, the tool pages, and a project page's Top Models all open the model's page.

The **Activity** switch on a model page moves between category rings and projects. The model page scopes everything to that one canonical model across all tools, honouring the period and sort selectors: a KPI band (cost, calls, sessions, cache hit, average cost per call, and output tokens), the chronological activity pulse, the model's session list, a token-composition panel (input, output, cache-read, and cache-write totals), the per-tool split donut, a pricing panel with the model's effective per-Mtok rates, cache rates, and average cost per call, plus which projects and By Activity task categories its spend comes from. When the model's cost was computed via the pricing book's fallback row, the pricing panel says so — the numbers are estimates until a pricing alias lands. Session rows open the full session view; project rows jump to the project page.

### Projects

Projects lists every project in the selected period with cost, average cost per session, sessions, calls, last active date and tool mix. Filter by name, path or tool. Totals and spend shares reflect all matching projects. A session that spans projects counts once in the summary and once in each applicable row. For live data the chart above the list shows their combined spend. Each row shows its own trend on the same dates, scaled to its own peak. Hover over the tool mix for the full breakdown. Select a project to open its page. Back returns to your filtered list and scroll position.

Project and model pages open with a back chip showing the page you came from; clicking it (or pressing `Esc`) returns there with your scroll position restored, unwinding chained drill-ins (project → model → project) one step at a time. Navigating via the sidebar or nav keys ends the trail.

In **Activity** on a project page, switch between categories, core tools, shell commands and MCP servers. The project page scopes everything to that one project across all tools, honouring the period and sort selectors: a KPI band (cost, calls, sessions, cache hit, AI code output, and estimated active hours with the observed work pattern), the chronological activity pulse, the full session list, a per-tool split donut (switchable between cost, calls, sessions, and avg/session), top models, By Activity task categories, core tools, shell commands, MCP servers, and a Sources panel listing the raw per-tool paths discovery found. The session list renders incrementally as you scroll, and each row opens the full session view — call details there include the full stored prompt, model, token buckets, pricing rates, tools, reasoning/web-search counts, shell commands, interaction mode, and exact/estimated timestamp and token quality when those fields were available locally. Modern Grok Build Agent sessions appear as one call per user request rather than separate overlapping bubble, AgentKv, and transcript rows.

The project picker in the header can still narrow the index to one normalized project identity. Project labels use the shortest unique path suffix, while the archive retains the raw project value for debugging and reports.

### Settings (Config)

Type a setting or tool name in **Find a setting** to find matching sections across tabs. Each tab shows the details for that task, including detected integrations and enabled alert types.

- **Money & plans** holds the currency picker, confirmed pricing and rate downloads and monthly plan prices. The globe beside the currency rotates while visible and stays still with reduced motion enabled. The ring shows the monthly total in USD and each tool’s share of the entered prices. Hover over a row or focus its input to highlight its share. Clear an input to remove its override.
- **Connections** covers Claude Code status-line setup, local limits, optional subscription sync and the MCP server.
- **Preferences** holds usage and coaching alerts, **Show all tools**, open at login, Dock or taskbar visibility and supported desktop updates. On macOS, a hidden Dock icon stays hidden when Spotlight, Finder or a launcher such as Stream Deck opens the running app. Under **Notification preview**, select **Coaching alerts** or **Usage alerts**, then choose **Send test notification**. The test uses example data and works even when automatic alerts are off. It leaves your preferences, thresholds and cooldowns unchanged. If a banner doesn’t appear, check Notification Center. Screen sharing and Focus can silence banners. You can retry after sharing ends. If there’s no notification in history, check the system notification permissions for Token Use.
- **Local Data** has the sample toggle, export folder, refresh and confirmed archive rebuild.
- **Diagnostics** runs the data-source checks on demand.

Turning on Sample Data changes only the visible source. Any live snapshot remains cached, background refreshes continue updating it, and turning Sample Data off returns to that live snapshot.

The **Data Sources** panel runs the same read-only diagnostics as `tokenuse doctor`, on demand. **Run diagnostics** reports, for every tool adapter, the locations it probes (found or missing), the environment overrides in effect, how many session and limit sources discovery found, and a bounded parse sample, ending in an OK / NOTHING FOUND / ERRORS / DISCOVERY FAILED verdict with the likely cause. Because the checks re-walk the filesystem and parse sample files, they run only when the button is pressed; the result and its timestamp stay in the window until the next run and are never part of the background snapshot poll.

When any model in the archive is billed at the fallback pricing rate, the pricing row's warning (the affected `tool · model` pairs and the fix hint) is shown in the warning tone so guessed costs stand out from real ones.

The Local Data panel also shows the launch hint for the bundled MCP server (`tokenuse mcp` — stdio, project names pseudonymised); see the TUI usage guide for the full command reference.

The **MCP Server** panel hosts the HTTP variant of the same server. Flipping **Serve over HTTP** starts a loopback-only listener at `http://127.0.0.1:<port>/mcp` (default port 20151, editable in the panel) that runs for as long as the app does and stops when the toggle is turned off or the app quits; the saved setting restarts it on the next launch. Every request needs the bearer token shown masked in the panel — **Reveal** fetches it on demand, **Copy token** copies it, and **Copy command** copies a ready-to-paste `claude mcp add --transport http …` registration including the token. If the port is already taken, the toggle fails with the bind error and nothing is persisted. The endpoint serves the same four read-only tools as stdio with project names always pseudonymised, and accepts no connections from other machines or browser pages. See the [MCP server](../development/mcp-server.md) reference for the tool schemas and security model.

## Keyboard

Desktop navigation is resolved in the Svelte shell; data actions call typed Rust commands directly. Shortcuts are ignored while typing in an input, select, or text area, except for `Esc`.

| Key | Action |
| --- | --- |
| `Tab` / `Shift-Tab` | Cycle the sidebar pages in order. |
| `⌘ K` / `Ctrl K` | Open Jump to. |
| `?` | Open the shortcuts reference. |
| `o` | Open Overview. |
| `d` | Open Analytics. |
| `h` | Open Coach. |
| `/` | Open Scrollback transcript search. |
| `u` | Open Tools. |
| `c` | Open Settings. |
| `0`–`5` | Select Today, 24 Hours, 7 Days, 30 Days, This Month, or All Time where the period is available. |
| `t` | Cycle tools where the tool filter is available. |
| `g` | Cycle spend, latest-date, and token-use sorting where sorting is available. |
| `p` | Open the project picker where the project filter is available. |
| `s` | Open the session picker. |
| `e` | Open report generation. |
| `r` | Refresh the archive. |
| `Shift-D` | Toggle live and sample data. |
| `Esc` | Close the active detail/modal, or return from the session view to the page it was opened from. |

Clickable model, project, session, and call rows also support `Enter` and `Space`.

## Time Ranges And Charts

Today covers the local calendar day from midnight until now. 24 Hours is a rolling window from the current time, so it usually includes part of yesterday. The detailed activity charts in Analytics use hourly buckets for Today, 24 Hours and 7 Days. This Month is hourly through day 14 and daily from day 15 onward; 30 Days uses daily buckets. All time starts with daily buckets and offers Weekly by default once the history spans more than 12 weeks. Weekly totals use local Monday to Sunday intervals, including quiet weeks and partial weeks at the edges. Choose Daily to inspect the original dates. This also applies to activity plots on project and model pages and in Coach.

Spend bars use the warm chart series and call cadence uses the cool series. Ranked bars and heat cells show relative magnitude within the visible panel. Use the adjacent numeric values for exact cost, call, token, reset, and plan values.

## Tray And Background Alerts

Closing the main window keeps Token Use running. On macOS and Windows, left-click the tray or menu-bar icon for **Quick view**. Right-click it for the native menu with today’s spend, calls, input, output and cache hit. Both count from local midnight. On macOS, Control-click also opens the menu. On Linux, choose **Quick view** from the tray menu.

Select **Cost** or **Calls** and use the pointer or arrow keys to inspect an hour. **Refresh** requests an archive refresh. Switch between **Plan limits** for up to four current limits and their reset times, and **Tool activity** for recent call counts, trends and spend. Choose **Open Token Use** to restore the full app. The status bar and **Jump to → Quick view** open the same popover. On macOS it attaches to the Token Use icon in the menu bar. Click outside or press **Esc** to dismiss it. Choose **Quit Token Use** from the tray menu to stop the app.

The backend continues draining completed archive refreshes while the window is hidden. Automatic refreshes can send native notifications when new live usage crosses a configured cost, token, or call threshold. Manual refreshes reset the alert baseline without notifying. Visible filters and sample mode do not change the all-live-data alert baseline.

**Coaching alerts** are off by default. Enable them in **Coach → Last 3 hours** or **Settings → Preferences**. An automatic refresh can send one new suggestion per hour while the app runs, even with the main window hidden. It compares both live snapshots over the same three hours, across all tools and projects. Manual refreshes and sample data never generate suggestions. The notification contains a numeric summary and advice, without prompts, paths or session identifiers. **Usage alerts** have a separate switch and cooldown.

Background alert and desktop defaults live in `config.json`.

```json
{
  "currency": "USD",
  "background_alerts": {
    "enabled": true,
    "min_cost_usd": 1.0,
    "min_tokens": 100000,
    "min_calls": 25,
    "cooldown_minutes": 30
  },
  "desktop": {
    "coach_alerts": false,
    "open_at_login": false,
    "show_dock_or_taskbar_icon": true
  }
}
```

Windows notifications are most reliable from an installed build. On Windows and Linux, Config can check GitHub Releases for updates. Windows uses the NSIS installer and Linux in-app updates target AppImage installs; deb/rpm users update through their package workflow. macOS updates continue through Homebrew Cask or a new DMG.

## Refresh, Reports, And Local Data

Use the header refresh button or `r` to sync the archive in the background. The previous snapshot remains visible if a refresh fails. Clear Data asks for confirmation, deletes `archive.db`, and immediately reimports existing local history. Configuration, rates, pricing books, limit sidecars, and reports are retained; archive-only history is lost if its original source files no longer exist. Once `archive.db` exists, the Clear Data row's value leads with its current size (for example `Archive 12.3 MiB incl. transcript index`) — the archive also holds the Scrollback transcript index, and Clear Data is the way to purge captured transcript text.

### Export a report

Open **Export report** in the toolbar or press `e`. The preview shows a 16:9 overview for your chosen period and project across **all tools**. Choose **Social banner** to preview each banner size. Change the period, project or redaction setting to update the preview. The folder button changes the destination for this session. The preview does not write any files.

To try it before installing, [open the sample reports](https://tokenuse.app/#reports). Switch on redaction and compare the project labels. The website uses bundled examples throughout.

- **HTML and PDF** open with the Overview landscape, then show the token mix, activity pulse, work hours, parallel sessions, recorded AI lines and rankings. On live data with spend, Trace shows the project and model breakdowns for each tool. If available, the last account limits observed in the period appear with their capture times. These limits apply across projects and may have reset since capture. HTML follows the reader’s colour scheme and works offline. Hover over the landscape, a pulse bucket or a ribbon for detail. In the pulse, spend rises above the time axis and calls extend below it. Each side has its own scale.
- **SVG and PNG** share the preview layout, with the landscape above your top projects and models.
- **Social banner** saves your totals as a PNG to post: 1200 × 630 for link previews, 1080 × 1080 for square posts or 1080 × 1920 for stories. It shows spend, tokens, calls, sessions and active days. The square and story sizes add your top model and AI tool. Project names never appear in the image or its filename. If you choose one project, the banner says **One project**.
- **Excel** opens on the overview. Use Summary for editable charts and the detail sheets for filtering. **JSON and CSV** include the underlying figures, including the pulse, work hours, core tool invocations, call quality and limit history. Work hours use local time, with Monday as day 1.

**Before sharing**, check the project labels in visual reports. Detailed exports can include prompts, shell commands, paths and session IDs. Enable **Redaction** to mask project and session identifiers and remove prompt and command text, including the command rankings. Tool, server and model names remain visible. Sample data has no raw calls, time-of-day evidence or limit history.

CSV exports add a leading tab inside quoted fields when text could be interpreted as a spreadsheet formula. This tab can appear in programmatic imports. Choose JSON to preserve the original text, or XLSX for explicit spreadsheet cell types.

### Local files

The desktop app and TUI share the platform config directory under `tokenuse`.

| File / directory | Purpose |
| --- | --- |
| `config.json` | Currency, background alerts, and desktop preferences. |
| `archive.db` | Durable normalized calls, limits, and source fingerprints. |
| `exchange-rates.json` / `rates.json` | Current and legacy local currency snapshots. |
| `pricing-upstream.json` / `pricing-overrides.json` | Optional local pricing books. |
| `pricing-snapshot.json` | Legacy local pricing snapshot. |
| `limits/` | Claude Code, Copilot, and optional subscription-quota sidecars. |
| `reports/` | Fallback report directory. |

Changing currency, refreshing or clearing the archive, downloading books, or syncing limit sidecars affects the same persistent state the TUI reads. The Sample Data toggle is intentionally runtime-only for the current desktop process.

The Claude Code status-line setup creates an OS-specific wrapper under `<config>/tokenuse/statusline/`, backs up `~/.claude/settings.json`, and wraps any existing status-line command so its visible output is unchanged. **Generate wrapper only** leaves user configuration untouched; **Uninstall** restores the prior command and removes the wrapper while retaining the last sidecar JSON.
