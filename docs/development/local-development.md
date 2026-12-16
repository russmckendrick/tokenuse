# Local Development

## TUI

Run the terminal UI from the repository root:

```bash
cargo run
```

Run standard Rust checks:

```bash
cargo fmt --check
cargo check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

Launch the TUI with bundled sample data even when local sessions exist:

```bash
cargo run -- --sample
```

List normalized project/tool rows without opening the TUI:

```bash
cargo run -- --list-projects
```

## Desktop App

Install desktop frontend dependencies once:

```bash
cd desktop
pnpm install
```

Launch the Tauri development app:

```bash
pnpm run tauri:dev
```

Run desktop checks and builds:

```bash
CI=true pnpm run check
CI=true pnpm run build
node --test tests/*.mjs
cd src-tauri
cargo check
cargo test --lib
```

The frontend tests import TypeScript directly. Use Node.js with native TypeScript stripping enabled. For a local Apple Silicon preview, run `CI=true pnpm tauri build --target aarch64-apple-darwin --bundles app --ci` from `desktop/`.

For UI changes, check the [desktop design guidance](../../DESIGN.md#desktop-track) and [desktop guide](../guides/desktop-usage.md). Try light and dark mode, compact and wide windows, a filter with no results, and a trip through detail and Back. Transcript search reads the local archive even in sample mode. Use synthetic data for fixtures and shared screenshots.

## Generated Pricing And Currency Data

Refresh the embedded pricing books:

```bash
cargo run -- --refresh-prices
```

Refresh the checked-in Frankfurter-derived currency snapshot:

```bash
cargo run -- --generate-currency-json
```

Do not hand-edit `costs/exchange-rates.json`, `costs/pricing-upstream.json`, or `src/pricing/snapshot.json`; use the refresh commands so generated data stays consistent. Curated pricing overrides and source extraction rules live in `costs/pricing-overrides.json` and `costs/pricing-sources.json`.

The pricing books are also refreshed by `.github/workflows/refresh-pricing.yml` weekly and on manual dispatch. The currency snapshot uses `.github/workflows/refresh-currency.yml` weekly and on manual dispatch.

## No-Download Builds

Default TUI and desktop builds include confirmed Config-page downloads for `exchange-rates.json`, `pricing-upstream.json`, and `pricing-overrides.json`, plus confirmed Copilot quota sync. Build with `--no-default-features` when you need a no-download binary; those builds keep ingestion local-only and report Config-page downloads and Copilot quota sync as unavailable.
