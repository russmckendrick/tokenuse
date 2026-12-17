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

### Linux GTK 3 backport

The Tauri 2 desktop depends on GTK 3 and `glib` 0.18. Upstream [ended maintenance of 0.18](https://github.com/gtk-rs/gtk-rs-core/pull/1991#issuecomment-4786302302). The desktop manifest patches crates.io to use a local copy of the published 0.18.5 crate with the two-line [upstream iterator fix](https://github.com/gtk-rs/gtk-rs-core/pull/1343) for [RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html). The writable output pointer in `VariantStrIter::impl_get` must be passed by mutable reference.

Cargo Audit does not check this local path against the registry advisory. Review new advisories for `glib` separately. To verify every file against the original archive, run these commands from the repository root. The script checks the SHA-256 from the pre-patch lockfile before comparing the sources.

```bash
cargo info --registry crates-io glib@0.18.5
python3 desktop/scripts/verify-glib.py "${CARGO_HOME:-$HOME/.cargo}"/registry/cache/index.crates.io-*/glib-0.18.5.crate
cargo tree --locked --manifest-path desktop/src-tauri/Cargo.toml --target x86_64-unknown-linux-gnu -i glib
```

On a machine with the GLib development libraries installed, run the crate's iterator tests in a temporary copy to keep its generated lockfile and build artifacts outside the vendor directory.

```bash
scratch=$(mktemp -d)
cp -R desktop/src-tauri/vendor/glib "$scratch/glib"
cargo test --release --manifest-path "$scratch/glib/Cargo.toml" --lib variant_iter
```

Once the desktop dependency tree supports a fixed upstream release, remove the patch, local copy and verifier together. Regenerate the desktop lockfile with Cargo and rerun the audits and Linux checks.

## Website

The [tokenuse-app repository](https://github.com/russmckendrick/tokenuse-app#local-development) builds [tokenuse.app](https://tokenuse.app/) with Astro. Follow its setup instructions for Node.js, pnpm, Rust, Chromium and FFmpeg. With both repositories checked out side by side, preview changes from the app repository root.

```bash
cd ../tokenuse-app
export TOKENUSE_SOURCE_DIR=../tokenuse
pnpm run dev
```

Edit guides and development pages in the app's `docs/` directory. Restart the dev server to copy edits into the preview. Keep diagrams in Mermaid fences so Pele can render them in both themes and readers can download the original Markdown.

From the website directory with the same environment, run `pnpm run check` and `pnpm run build`. The build regenerates screenshots and recordings from the selected checkout using isolated sample data. To refresh cached media during development, run `pnpm run record`. See [website deployment](deployments.md#website) to publish the changes.

## Generated Pricing And Currency Data

Refresh the embedded pricing books and [model benchmarks](pricing.md#model-benchmarks) together. Test the downloaded snapshots and the simulator against sample calls.

```bash
cargo run -- --refresh-prices
cargo test pricing::
cargo test graph::flow::tests::simulation
node .github/scripts/benchmark-summary.mjs
node --test .github/scripts/generate-tauri-latest-json.test.mjs
```

Refresh the checked-in Frankfurter-derived currency snapshot:

```bash
cargo run -- --generate-currency-json
```

Do not hand-edit `costs/exchange-rates.json`, `costs/pricing-upstream.json`, or `src/pricing/snapshot.json`; use the refresh commands so generated data stays consistent. Curated pricing overrides and source extraction rules live in `costs/pricing-overrides.json` and `costs/pricing-sources.json`.

The pricing books are also refreshed by `.github/workflows/refresh-pricing.yml` weekly and on manual dispatch. The currency snapshot uses `.github/workflows/refresh-currency.yml` weekly and on manual dispatch.

## No-Download Builds

Default TUI and desktop builds include confirmed Config-page downloads for `exchange-rates.json`, `pricing-upstream.json`, and `pricing-overrides.json`, plus confirmed Copilot quota sync. Build with `--no-default-features` when you need a no-download binary; those builds keep ingestion local-only and report Config-page downloads and Copilot quota sync as unavailable.
