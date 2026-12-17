# Documentation

`tokenuse` docs are split into three sections:

## Guides

- [Installation](guides/installation.md): install the TUI and Apple Silicon macOS desktop app from Homebrew, or download TUI and desktop assets from GitHub Releases.
- [TUI usage](guides/tui-usage.md): dashboard navigation, filters, keyboard shortcuts, reloads, configuration, session drill-down, reports, and Usage.
- [Desktop app usage](guides/desktop-usage.md): install, open, navigate, refresh, configure, and generate reports from the Tauri desktop app.

## Development

- [Development overview](development/README.md): source layout and what to read before changing the project.
- [Architecture](development/architecture.md): archive, sync, aggregation, pricing, reports, and frontend state flow.
- [MCP server](development/mcp-server.md): the read-only MCP server — stdio and loopback HTTP transports, the four tools and their schemas, the HTTP security model, and desktop hosting.
- [Coach engine](development/coach.md): the desktop Coach page's rule catalog, scoring, flow/pace/timeline/output algorithms, and attribution.
- [Model normalisation](development/models.md): shared registry schema, resolution order, provider grouping, and contributor workflow.
- [Pricing and cache rates](development/pricing.md): evidence, provider cache-read rates, parser caveats, and pricing refresh behavior.
- [Local development](development/local-development.md) covers Rust, TUI, desktop, website previews, pricing, currency, and generated assets.
- [Source control](development/source-control.md): branch hygiene, generated files, version bumps, and release-prep notes.
- [Deployments](development/deployments.md) covers releases, website rebuilds, binary assets, desktop notarization, and Homebrew tap updates.
- [Tool parsers](development/tools/README.md): parser contracts for Claude Code, Codex, Grok Build, GitHub Copilot, Antigravity (including Gemini CLI history) and [Muse Code](development/tools/muse-code.md), plus opt-in subscription-quota adapters for Claude.ai and ChatGPT (Codex).

## Project

Release pages on the website are sourced from GitHub Releases. The checked-in [release notes](releases/) remain maintainer source material, but the website does not copy this folder into product docs.
