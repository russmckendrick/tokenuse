# Token Use

**See where your AI coding budget goes.** Token Use reads the session files your coding tools already write. Explore them on the desktop, check spending in the terminal or export a report. Both apps share one local archive.

[Try the interactive demo](https://tokenuse.app/#dashboard) · [Download the latest release](https://github.com/russmckendrick/tokenuse/releases/latest) · [Installation guide](docs/guides/installation.md) · [Documentation](https://tokenuse.app/docs/)

[![The desktop simulator compares the cost of the same sample calls against Arena coding scores. At a minimum score of 1,300, Sonnet 5.5 is the cheapest qualifying model.](.github/model-simulator.png)](docs/guides/desktop-usage.md#compare-cost-and-quality)

*Model simulator with sample calls. Move the minimum score to find the lowest-cost model that clears it. Select a point to see how the switch would affect each project.*

## Install

| Platform | Desktop | Terminal |
| --- | --- | --- |
| macOS | `brew install --cask russmckendrick/tap/tokenuse-desktop` (Apple Silicon) | `brew install russmckendrick/tap/tokenuse` |
| Windows | `winget install --id RussMckendrick.TokenUse -e` | [Windows binary](https://github.com/russmckendrick/tokenuse/releases/latest) |
| Linux | [AppImage, deb or rpm](https://github.com/russmckendrick/tokenuse/releases/latest) | [Linux binaries](https://github.com/russmckendrick/tokenuse/releases/latest) |

Open **Token Use** or run `tokenuse` in a terminal at least 120 columns wide and 40 rows tall. If no sessions are available, the dashboard starts with labelled sample data. To try it deliberately, run `tokenuse --sample`.

## Start with a question

| Question | Where to look |
| --- | --- |
| Why did spending jump this week? | In **Analytics → What changed?**, compare periods by project, model, tool or session. Switch from cost to calls and tokens to see what drove the difference. |
| What happened yesterday afternoon? | Choose **Overview → Replay day**. Skip quiet minutes, jump to peak spend and open a session at that point. |
| Could I spend less on bug fixes? | In **Analytics → Model simulator**, choose LiveBench Coding. For longer tasks try Long Agentic, MirrorCode or Arena Coding. Compare reasoning settings and inspect the cost ribbons. |
| Which tool did the work? | Follow a project through **Trace**, or select a cell in **Matrix** to inspect the sessions behind it. |
| Where did I solve this before? | Search local prompts and replies in **Transcript search**, then open a matching session and step through its calls. |

The simulator holds token counts constant and uses local prices for each call date. The chart only includes alternatives that can price every selected call. Published scores describe benchmark runs. Your tasks may need different token counts or produce different results. [How the benchmarks work](docs/development/pricing.md#model-benchmarks)

## Supported tools

| Tool | Sources | Notes |
| --- | --- | --- |
| Claude Code | `~/.claude/projects/` and Claude Desktop local agent sessions | Exact token/cache usage, tool calls, Bash commands, MCP tools |
| [Grok Build](docs/development/tools/cursor.md) (formerly Cursor) | `state.vscdb` and `~/.cursor` | Exact tokens when present. `chars / 4` estimates for Agent KV and zero-token rows |
| Codex | `~/.codex/sessions/**/rollout-*.jsonl` | Per-turn `token_count` events, cached input, reasoning output, tool calls |
| [Antigravity](docs/development/tools/gemini.md) | Local Antigravity transcripts and legacy Gemini CLI chat files under `~/.gemini` | Per-call input, cache reads, output and tool calls |
| [Muse Code](docs/development/tools/muse-code.md) | Local session and subagent logs under `~/.local/share/muse/sessions` | Per-call input, cache reads and writes, output, reasoning and tool calls |
| GitHub Copilot | `~/.copilot/session-state/` and VS Code Copilot Chat transcripts | Legacy output tokens when present. Transcript usage is estimated |

[Tool adapters and source formats](docs/development/tools/README.md) · [How model IDs are matched](docs/development/models.md)

## Terminal shortcuts

Use `1`–`5` to change the period, `t` to cycle tools and `p` or `m` to narrow the view to a project or model. Press `r` to sync, `Shift-D` to switch between live and sample data, and `?` for the full key reference.

| Key | Action |
| --- | --- |
| `o` / `d` | Overview or Deep Dive |
| `u` / `k` | Rolling 24-hour usage and rate limits or the Coach report |
| `/` / `s` | Search transcripts or pick a session |
| `e` | Export HTML, PDF, SVG, PNG, JSON, Excel or CSV |
| `c` | Configure currency, plan prices, downloads and limits |
| `Esc` / `q` | Go back or quit |

## Command line

```bash
tokenuse status            # one line with 24-hour and month totals (--json)
tokenuse overview          # copy-pasteable summary of this month (--json)
tokenuse doctor            # diagnose per-tool data discovery and parsing (--json)
tokenuse report            # guided report generator, same formats as `e` in the TUI
tokenuse mcp               # read-only MCP stdio server for LLM clients
tokenuse --list-projects   # print the ingested project inventory
```

The [MCP server](docs/development/mcp-server.md) lets a client query usage and search transcripts. Project names are pseudonymised by default. Only connect clients you trust with the returned text. HTTP mode is opt-in, loopback-only and requires a bearer token.

## What stays on your machine

Usage tracking needs no platform API key or proxy. Token Use checks for changed files every 15 minutes and on manual refresh. It stores usage and searchable transcripts in `archive.db` in the platform configuration directory. **Clear Data** deletes the archive and reimports available source files. History that only existed in the archive is lost.

- **Prices and currency** — Costs are stored in USD when calls are imported. Display currency can change later. Confirmed downloads refresh exchange rates or the published prices and benchmark scores. The simulator runs locally.
- **Quota sync** — Optional Claude.ai and ChatGPT sync store session cookies in the OS keychain. Copilot uses existing local credentials and a limits sidecar. Opted-in providers can refresh in the background.
- **Other connections** — The desktop updater checks for new releases on supported platforms. The maintainer commands fetch pricing, benchmark and currency data. Token Use has no usage telemetry.

## Guides and development

[Desktop guide](docs/guides/desktop-usage.md) · [Terminal guide](docs/guides/tui-usage.md) · [All documentation](docs/README.md) · [Release notes](https://github.com/russmckendrick/tokenuse/releases)

To run the Rust dashboard from source, use `cargo run -- --sample`. For the desktop app, install the [platform prerequisites](docs/development/local-development.md), then run the following from the repository root.

```bash
cd desktop
CI=true pnpm install --frozen-lockfile
CI=true pnpm run tauri:dev
```

See [local development](docs/development/local-development.md) for checks and generated data, [architecture](docs/development/architecture.md) for the archive and UI, and [deployments](docs/development/deployments.md) for publishing.
