# Unreleased

Changes that should be included in the next release go here. Keep this file current during normal development; move the relevant notes into `docs/releases/<version>.md` only when preparing a release.

## Added

- Pricing now covers GPT-6.1 through 6.3, Claude Fable and Mythos 5.2, Gemini 4, Grok 4.7, MAI Code 2, Kimi K3.1 Pro, GLM 5.4, DeepSeek and Muse. Grok Build and Copilot use their own published prices where available. Estimates follow announced changes to Gemini rates, GPT-6.2 Ultrafast and Copilot MAI Code 2 by call date.
- Desktop V2 adds light and dark themes, grouped sidebar navigation, Back and Forward, Jump to, a searchable Sessions page and Quick view.
- Call Detail opens beside the selected row. Compare prompts, commands, tokens and costs with the arrow keys or the previous and next buttons. Filter calls by time, model, tool, price or text.
- Projects and Models have searchable indexes. Models highlights the active period across providers.
- Overview adds an interactive landscape and bars with interval replay, linked sessions and project, model and tool trends.
- Trace and Matrix explore the same filtered usage by project, tool, model, Core tool and MCP server. Select a branch or intersection to inspect the matching sessions.

## Changed

- Cursor now appears as Grok Build. Existing history, plan prices, filters and local data paths keep working under the same `cursor` ID.

- Transcript search opens on searchable sessions with a trend of indexed entries and local activity by hour. Filter by tool or project, search for highlighted excerpts or clear the query to return to browsing.

- Models brings all five periods into one comparison. Select a period heading to update the spend chart, provider shares, model trends and cache hits. Search narrows the totals to the matching models.
- Sessions adds a spend chart for matching sessions, with a model breakdown, call activity and spend share on each live row. Search by model or the displayed date and time, then return from a session to the same place in the list.

- Projects shows spend and activity for the full set of search results, with spend trends, shares and tool breakdowns for each project. Search includes every tool used by a project.
- Matrix adds a trend for each populated intersection with dated activity. Hover or focus a cell to preview it, then select it to keep its trend and inspect matching sessions. A common colour scale makes comparisons consistent across pages.

- Light mode uses white and cool grey surfaces, navy text and indigo controls. Activity charts pair spend above the timeline with calls below. Switch between Landscape and Bars without losing the selected interval.
- Tools links a rolling 24-hour token chart to each tool’s hourly activity. Filter by tool or top model, compare call shares, check plan limits and open models from the busiest matching tool. Sample charts show percentages of peak activity.
- Coach trends, distribution rings, heatmaps, output and calendar charts use the new theme colours.

- Analytics keeps the totals visible while you switch comparisons. Coach pairs practice scores with a dated trend and a link to the top finding. Flow and pace has its own switch on Report, and Calendar uses the same searchable call inspector as Sessions.
- All time activity plots open weekly after 12 weeks of history. Choose Daily for individual dates. The spend and calls readout stays beside the plot, and arrow keys step through intervals.
- Overview, project and model breakdowns, tool activity, Coach charts and flow views have clearer scales, selection feedback and trend markers. Matrix shows both shares for a cell, and the optional 3D graph offers a ranked list of visible entities.
- Opening Analytics charts skips the ranked tables query. Coach calculates weekly comparisons for the last 12 active weeks while the overall grade still covers the entire selected period.

- Analytics separates Timeline, Distribution, Rankings, Activity and Commands. Config is now Settings and Scrollback is Transcript search. Jump to also opens the original 3D graph.
- The desktop checks for changes before refreshing its snapshot, loads detailed tables and 3D assets on demand, and reuses project and model lookups. Projects, Sessions and the session lists on project and model pages render the rows around the visible area as you scroll. Activity charts keep days without calls on the timeline and leave their spend bars blank.
- All time loads faster. Tool pages fetch the totals and rankings they display, project pages skip unrelated Coach assessments, and Analytics reuses repeated prompt classifications within each query.

## Fixed

- Updated the bundled SQLite library, JSON parser, URL and cookie handling, and the desktop development server to address security advisories.
- Transcript search opens faster on large archives and returns results faster in large projects. While a query runs, the header hides the browsing count until the matching session count is ready.
- The weekly pricing refresh reads the new Grok Build lists and Copilot tables. The exchange-rate refresh filters crypto assets and metals before checking currency codes.
- On first open, the archive corrects identifiable fallback and inherited prices for recent Codex, Gemini and Claude calls. It preserves ambiguous costs and accounts for historical promotions.
- Transcript search now picks up prompts and replies from newer Codex logs. The next archive sync backfills messages from rollout files still on disk.

- The desktop window opens while the archive loads. Switching to sample data and back no longer requires an extra copy of the live archive at launch.
- Trace draws straight connections and keeps matching selections through background refreshes. Trace and Matrix compare tool invocations using consistent units.
- Detail pages show loading feedback and let you retry failed queries. Late responses no longer replace newer filter results.

## Removed

No removals recorded yet.
