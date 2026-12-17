# AGENTS.md

## Tooling

- **Code discovery via `/codebase-memory`.** This repo is indexed by the `codebase-memory-mcp` server. Prefer its tools (`search_graph`, `trace_path`, `get_code_snippet`, `get_architecture`, `query_graph`, `search_code`) for locating functions, callers, call chains, or architecture overviews — they return structured graph results in a fraction of the tokens that `grep`/`Read` would burn. Fall back to `Grep`/`Read` only for plain-text content (markdown, configs, fixtures) or when the graph is stale. If the index is missing or out of date, run `index_repository` first; `detect_changes` maps a working-tree diff to affected symbols.
- Before finishing code changes, run the same local pass as the CI check jobs: `cargo fmt --check`, `cargo check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test` from the repo root.
- For desktop changes, also mirror the CI desktop check job: from `desktop/`, run `CI=true pnpm run check` and `CI=true pnpm run build`; from `desktop/src-tauri/`, run `cargo check`.
- For dependency changes and every release, audit both Rust lockfiles from the repo root with `cargo audit --file Cargo.lock` and `cargo audit --file desktop/src-tauri/Cargo.lock`, then run `CI=true pnpm audit --audit-level low` from `desktop/`. Use cargo-audit 0.22.2 to match CI and fetch current advisory data; include development dependencies. Audit service/network failures are failed checks, not clean results. Review and report advisory warnings as well as vulnerabilities; do not add ignores or weaken the audit threshold just to publish.
- Run all desktop `pnpm` commands non-interactively with `CI=true` so pnpm never stops on a no-TTY module purge prompt.
- If a required dependency/check command fails because the sandbox blocks registry or network access, rerun the same command with network approval instead of retrying in the sandbox.
- Update embedded pricing: `cargo run -- --refresh-prices` - never hand-edit `costs/pricing-upstream.json` or `src/pricing/snapshot.json`.
- Update embedded currency rates: `cargo run -- --generate-currency-json` - never hand-edit `costs/exchange-rates.json`.
- Default builds include confirmed Config-page downloads for local exchange-rate/pricing files. Use `--no-default-features` for a no-download build; `ureq` remains gated behind the `refresh-prices` and `refresh-currency` features.

## Non-obvious rules

- Consult `DESIGN.md` before any UI/theme change - the color tokens, density rules, and "no rounded card styling" guidance are enforced.
- The TUI and desktop share `<config dir>/tokenuse/archive.db`. A populated archive opens immediately and queues a background sync. An empty archive can import the legacy ingest cache before the first synchronous sync. The worker checks sources every 15 minutes and on `r`. There is no file watcher. Read `src/runtime.rs` and `src/archive.rs` before changing startup or sync. Clear Data deletes archive-only history. Use temporary archives for tests.
- `DashboardData` fields are `&'static str`. Sample data uses string literals; ingested data is leaked via the `leak()` helper in `src/ingest/pipeline.rs`. Do not change these to `String` without auditing every renderer.
- All shipped user-facing wording belongs in `src/copy/copy.json` and is exposed through `src/copy/mod.rs` / Tauri snapshots. Rust and Svelte should reference copy keys, not inline display strings, except for protocol IDs, parser fixtures, CSS classes, file names, and data-derived values.
- The dashboard reads usage files directly - no Anthropic/OpenAI platform API keys, no proxy, no telemetry. Don't add network calls outside explicit Config-page downloads or maintainer refresh feature paths. The one inbound exception is the opt-in MCP HTTP endpoint (`tokenuse mcp --http`, desktop Config toggle): loopback-only, bearer-token-gated, serves local data to local clients, and makes no outbound calls - see `src/mcp/http.rs` and `docs/development/architecture.md` before touching it. The opt-in `quota-sync` feature stores a Claude.ai or ChatGPT session cookie locally (OS keychain) and calls those services' user-facing usage endpoints on explicit Config-page sync and, once a provider is opted in, from the 15-minute background refresher. Copilot's opt-in artifact is its sidecar file rather than a cookie - deleting `limits/copilot.json` stops its auto-refresh. See `docs/development/tools/claude-subscription.md`, `docs/development/tools/codex-subscription.md`, and `docs/development/tools/copilot.md` before adjusting that flow.

## Desktop UI

- Use `DESIGN.md` and the existing Projects, Models, Sessions, Tools and Transcript search screens as references. Reuse `IndexHeader`, `FocusTrend` or `IndexTrend`, `MiniTrend` and `WindowedList` where they fit. Keep the heading, scope and column labels visible as long lists scroll. Preserve filters and position when returning from detail.
- Check light and dark themes at compact and wide widths. Use `desktop/src/styles/tokens.css` and `desktop/src/charts/colors.ts` for colours. Check pointer and keyboard selection, empty results, sparse activity and sample data. Run `node --test tests/*.mjs` from `desktop/` for the frontend data helpers.
- Compute totals and charts from the complete filtered data. Tools uses a rolling 24 hours. Only live hourly token counts can be summed. Transcript search uses the local archive across all periods, including in sample mode. Keep browsing metadata-only and fetch highlighted snippets only for explicit queries. Use synthetic text in tests and screenshots.
- For desktop changes, keep `src/copy/copy.json`, `src/copy/mod.rs`, Tauri command registrations and TypeScript types in sync with the surfaces that use them.

## Documentation

- Add user-visible changes that affect shipped behavior or documented workflows to `docs/releases/unreleased.md`.
- Do not bump `Cargo.toml`, edit `Cargo.lock` just for a version change, or create a numbered `docs/releases/<version>.md` unless Russ explicitly asks to prep a release.
- When Russ asks to prep a release, choose a short human-readable release name, move the relevant `unreleased.md` notes into `docs/releases/<version>.md` using that name in the title and intro, then bump `Cargo.toml` and let Cargo update `Cargo.lock` in the same change.
- Before tagging a release, run all root and desktop checks above, even for a small release, plus both Rust audits and the frontend audit. Keep the root Cargo package, desktop Cargo package, `desktop/package.json`, and `desktop/src-tauri/tauri.conf.json` versions aligned, and regenerate both Cargo lockfiles through Cargo. Confirm the final commit passes the root/desktop CI matrix and audit jobs before pushing its tag. Release builds depend on the audits, and the release workflow publishes the checked-in release title and notes. Verify the published assets, updater manifest, and distribution jobs after the tag finishes.
- Update the relevant guide in `docs/guides/desktop-usage.md` or `docs/guides/tui-usage.md` alongside workflow changes. Keep `DESIGN.md` current for layout, chart and interaction patterns. Document routing and ingestion changes in `docs/development/architecture.md`, adapter formats in `docs/development/tools/<name>.md` and check commands in `docs/development/local-development.md`.
- Update `docs/README.md` whenever a new top-level doc lands so the index stays current.

## Website

- Edit guides and development docs in this repository. The [tokenuse-app](https://github.com/russmckendrick/tokenuse-app) build copies `docs/` except `docs/releases/`. Release pages come from GitHub Releases. Keep Mermaid source in fenced blocks for themed SVG rendering and Markdown downloads.
- For website previews and media checks, follow [local development](docs/development/local-development.md#website) and the website's `AGENTS.md`. Point `TOKENUSE_SOURCE_DIR` at this checkout. Use the recorder's synthetic data for screenshots and transcript examples. The installed app can read the local archive even in sample mode.
- When publishing docs between releases, follow [website deployment](docs/development/deployments.md#website). App pushes to `main` do not trigger a site rebuild. Release dispatches select the tagged app revision.

## Tool Adapter Conventions

- User-facing docs and UI call Claude Code, Grok Build, Codex, Copilot and Gemini **tools**. Grok Build retains the `cursor` adapter ID and paths for compatibility. The Rust adapter trait is named `ToolAdapter` and lives under `src/tools/`.
- Each tool adapter lives in `src/tools/<name>/{mod,config,discovery,parser}.rs`. **All paths, env vars, globs, and SQL queries belong in that adapter's `config.rs`** - not in a shared top-level config.
- Adding a tool: write the four adapter files, register it in `tools::registry()` (`src/tools/mod.rs`), add a variant to `app::Tool`, update `ingest::matches_tool`, update display labels such as `tool_short_label`, and write `docs/development/tools/<name>.md`.
- Limits-only adapters (e.g. `claude_subscription`, `codex_subscription`) may omit `discovery.rs` and `parser.rs` and instead inline a minimal sidecar discovery in `mod.rs`; they emit only `LimitSnapshot` rows and tag them with the existing display tool ID (e.g. `"claude-code"`, `"codex"`) so the gauges appear in the same section as that tool's spend. No `app::Tool` variant, `matches_tool` arm, or session ingestion is needed for those.
- `config::TOOL_ID` must match the literal `ingest::matches_tool` compares against - they are stringly typed across the boundary.
- Read `docs/development/tools/<name>.md` for the source schema and parser caveats before changing an adapter. When extraction changes, check the adapter’s source fingerprint and bump it if existing files need reprocessing. Test both old and new formats, deduplication and preservation of existing usage.
