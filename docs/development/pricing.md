# Pricing And Cache Rates

Last checked December 26, 2026.

`tokenuse` calculates cost from local usage files. It does not call provider billing APIs during ingestion. Pricing is loaded from two books:

- `costs/pricing-upstream.json`: broad model coverage generated from LiteLLM and other machine-readable feeds.
- `costs/pricing-overrides.json`: official-source corrections, aliases, fallback rows, tool-scoped rows, provenance, and effective dates.

`costs/pricing-sources.json` owns the live source configuration: URLs, aliases, source kind, table headings, columns, row matches, scope, defaults, and published local-download URLs. Rust implements generic JSON-map, Markdown table and list, and HTML table/text extraction, plus maintainer-pinned historical or otherwise non-extractable rows; provider-specific selectors stay in JSON.

A `table_heading` that ends in a Markdown anchor, such as `## Gemini Carbon {#gemini-4-carbon}`, matches the first heading line carrying that anchor, so a renamed section title still resolves. Headings without an anchor, or pages whose anchors no longer match, fall back to the full heading text. HTML tables stay inside the matched `## ` section either way.

The desktop [model simulator](../guides/desktop-usage.md#analytics) selects named models with explicit nonzero input and output prices. It reuses per-tool rates by UTC billing date within a query and skips fallback estimates. Recorded spend stays intact.

## Source Policy

LiteLLM is broad coverage, not final authority. Official provider/tool docs override LiteLLM when they publish cache rates, special modes, tool pricing, aliases, or effective dates:

| Area | Configured source |
| --- | --- |
| Claude model pricing | [Claude pricing markdown](https://platform.claude.com/docs/en/about-claude/pricing.md) |
| Claude Code fast mode | [Claude fast mode markdown](https://code.claude.com/docs/en/fast-mode.md) |
| OpenAI and Codex | [OpenAI pricing](https://developers.openai.com/api/docs/pricing.md) for GPT-6 through GPT-6.3 and GPT-5.6 Sol, plus individual model pages for older Codex models, GPT-5.4 and GPT-5.6 Luna and Terra |
| Gemini | [Google AI Studio pricing](https://aistudio.google.com/docs/pricing.md), [routing and introductory rates](https://aistudio.google.com/docs/changelog.md) and the [historical Gemini 1.5 Flash announcement](https://developers.googleblog.com/en/gemini-15-flash-updates-google-ai-studio-gemini-api/) |
| Grok and GLM | [Grok text API](https://docs.grok.com/developers/models.md) and [Z.ai text pricing](https://docs.z.ai/guides/overview/pricing.md) |
| Grok Build | [Grok Build models and pricing](https://docs.grok.com/build/agents-window/models-and-pricing.md), including the older models section. The original Cursor pricing page redirects here. |
| GitHub Copilot pricing | [GitHub Copilot models and pricing markdown](https://docs.github.com/en/copilot/reference/copilot-billing/models-and-pricing.md) |

Generated books carry top-level `checked_at` metadata, and every override row carries `source_name`, `source_url`, `checked_at`, and optional `note`. Rows can carry `effective_from` and an exclusive `effective_to`; that particular row is active only inside its window. These dates select price versions rather than enforce model availability, so an applicable global or family-prefix row can still resolve outside a tool-scoped window. Calls without a timestamp use import time.

## GitHub Copilot

Copilot moved every plan to usage-based billing ("AI Credits", 1 credit = $0.01) on June 1, 2026, and bills token consumption at the listed per-model API rates. Copilot rows therefore live under the `copilot` tool scope with `effective_from: "2026-06-01"`.

That scope matters: `GPT-5.6 Terra`, `Claude Opus 5`, `Gemini 3.5 Flash`, and similar display names are mapped for Copilot only. They do not override Codex, Claude Code, Gemini, or Grok Build calls with similar model names.

The importer checks each provider table for a Model column and selects the Default tier wherever a Tier column exists. Untiered models such as MAI Code 2 and Kimi K3.1 Pro remain eligible. Footnotes on model names are ignored. The separate image and review-effort tables do not supply text generation rates. Model aliases include GPT-6.1 through 6.3, Claude Fable 5.2, Opus and Sonnet 5.6, Haiku and Sonnet 5.5, Gemini 4 Carbon, Hydrogen and Neon, Grok 4.7, Kimi K3.1 Pro, and MAI Code 2 and 2 Flash.

Copilot CLI usage events expose cache buckets. Legacy transcripts without those counts remain estimates. GitHub lists MAI Code 2 and 2 Flash at promotional prices through May 16, 2027. On May 17, both models’ input, cached input and output rates double.

## Cache Rates

The UI's `Cache` column remains observed cache-hit behavior from local usage data. `Cache Rate` is the pricing multiplier for cached input relative to normal input.

Current important rows:

- Claude Fable and Mythos 5.2 cost $8 input, $10 per five-minute cache write, $0.20 per cache read and $40 output per million tokens. Both support 2× Fast rates. The 5.1 and 5.2 cache-read rate is 2.5% of input. Opus and Sonnet 5.5 and 5.6 read at 5%, and most older Claude models at 10%. The formula adds a 1.6× premium to the one-hour share of five-minute cache writes. See [Architecture](architecture.md#pricing).
- Grok Build's legacy Enterprise Auto row reads at 20% of input and writes at the input rate, but it expires on September 7, 2026. Current Auto modes bill the list price of the model chosen for each request; local Grok Build artifacts often expose only `default`, so those unresolved post-transition calls deliberately surface through fallback visibility rather than retaining the obsolete flat estimate.
- Grok Build prices cover GLM 5.2 at $1.40/$0.26 cached/$4.40, Kimi K2.7 Code at $0.95/$0.19 cached/$4, and GPT-5 Fast at $2.50/$0.25 cached/$20 per MTok. GPT-5.4 Fast is 2x its standard row, GPT-5.5 Fast uses its published $12.50/$1.25 cached/$75 rates, and GPT-5.6 Luna/Sol/Terra Fast are 2x including cache writes. These are explicit `*-fast` rows rather than base-model multipliers, so the fixed $0.01 web-search charge is not multiplied. Grok Build bracket ids with a numeric `context` above 272K select the corresponding GPT-5.4 or GPT-5.6 Luna/Sol/Terra long-context row; 272K exactly remains on the default tier.
- GPT-6.1 Sol and GPT-6.2 Sol cost $2 input and $10 output per million tokens. GPT-6.1 Terra costs $1 and $5. GPT-6.2 and 6.3 Astra cost $8 and $40. These models charge 5% for cache reads and 125% for 30-minute writes. Original GPT-6 variants use 10% for reads. Explicit Fast and Ultrafast ids use their own rows. A log containing only the base id uses the standard short-context tier. GPT-6.2 Ultrafast costs 3× the standard price through February 28, 2027 and 6× from March 1. The importer uses UTC dates, so calls near the Pacific time cutoff may fall on the adjacent pricing day.
- Direct GPT-5.6 Sol and its unsuffixed alias use the [promotional rate](https://community.openai.com/t/20-price-reduction-for-gpt-5-6-sol-api-codex-credits-and-chatgpt-work/1391726) of $4 input and $20 output from August 21 through November 29, 2026. The [standard rate](https://developers.openai.com/api/docs/models/gpt-5.6-sol) is $5 and $30. Copilot still lists $4 and $20. Grok Build keeps its last published GPT-5 rates for historical imports.
- Grok 4.7 uses $2 input, $0.50 cached input and $6 output. Grok Build also lists separate Fast, 500K and 500K Fast prices. For GLM 5.3 Flash, the direct cache-read rate is $0.03 and Grok Build lists $0.029. LiteLLM supplies additional Kimi, GLM, Muse, MAI Code and DeepSeek variants. The DeepSeek Flash and V4 Pro estimates use peak rates because the books do not model off-peak billing.
- LiteLLM no longer publishes direct keys for `gpt-5-codex`, `gpt-5.1-codex`, `gpt-5.1-codex-max`, `gpt-5.1-codex-mini`, `gpt-5.2-codex`, or `codex-mini-latest`. Only regional Azure aliases with a 10% uplift remain, or nothing at all for `codex-mini-latest`, so those rows now come from OpenAI's model pages as overrides.
- Antigravity and Gemini CLI use the standard paid tier for Gemini 4 Carbon, Neon and Hydrogen. Cache reads cost 5% of input. Carbon and Argon used half their current standard rates through November 30, 2026. From December 1, Google routes 2.5 Pro to 3.8 Flash and 2.5 Flash to 3.5 Flash-Lite. Google also routes Argon to Carbon from December 15. The 3.6 and 3.8 Flash rates double on January 1, 2027. Gemini 4 cache writes cost 1.25× the input rate from January 12, 2027. Gemini CLI currently reports no cache writes.
- Archived Gemini 1.5 Flash calls from August 12, 2024 use $0.075 input, $0.01875 cached input and $0.30 output per million tokens. Prompts above 128K remain a 2× estimate gap.
- Anthropic made Sonnet 5 launch pricing permanent at $2 input, $2.50 five-minute cache writes, $0.20 cache reads, and $10 output per MTok; the previously announced September 1 increase never took effect. Sonnet 5.5 keeps those rates but halves cache reads to $0.10, so it has its own row rather than inheriting Sonnet 5 through prefix matching.
- Claude Opus 5.6 and Sonnet 5.6 launched on December 21, 2026 at the 5.5 rates. Opus 5.6 is $4 input, $5 five-minute cache writes, $0.20 cache reads and $20 output per MTok. Sonnet 5.6 is $2, $2.50, $0.10 and $10. Both have their own rows because the ids would otherwise inherit Opus 5 and Sonnet 5 through prefix matching. Copilot and Grok Build list the same rates.
- Claude Haiku 5.5 is $0.10 input, $0.125 cache write, $0.01 cache read, and $0.50 output per MTok for prompts up to 100,000 tokens. Prompts over 100,000 tokens (counting cache reads and writes) pay 5x; the parser cannot yet choose that tier per call, so first-match keeps the standard tier and long-prompt Haiku 5.5 calls are under-estimated.
- Claude Code fast mode is modelled as `fast_multiplier` on the base row: 2x for Fable 5.2, Mythos 5.2, Opus 5.6, Opus 5.5, Opus 5, and Opus 4.8, 6x for Opus 4.7 and the historical Opus 4.6 rows. Opus 4.7 fast mode was deprecated on June 25, 2026 and removed on July 24, 2026; its row keeps the 6x multiplier so archived fast-mode calls from before removal still price correctly. Opus 4.8 fast mode was removed on November 30, 2026 and keeps its 2x multiplier for the same reason. On the Anthropic API, Opus 5.6 runs at standard speed even with fast mode on; its multiplier covers Claude Models on Google Cloud (Anthropic managed), where Anthropic lists fast mode at $8 input and $40 output.

## Fallback Visibility

A `(tool, model)` pair that matches no tool-scoped or global row (including aliases and prefix rows) is billed at the book's fallback model. That silent fallback is now surfaced: `pricing::uses_fallback` reports it, the dashboard collects the distinct affected pairs into `DashboardData.fallback_priced_models` (all-time scope on the Config pages so the warning cannot hide behind a period filter), and report metadata carries the same list. Synthetic placeholder models (`<synthetic>`) are excluded — they carry no tokens.

## Model benchmarks

The optional `benchmarks` section of the upstream book contains normalized scores, source dates, attribution and SHA-256 hashes of the fetched files. Older local books use the embedded results. Models join by reviewed IDs in `costs/benchmark-sources.json`. Keep revisions and efforts separate. Only add a mapping after checking the exact model version, organization and configuration against the registry.

| Source | Input and interpretation |
| --- | --- |
| [LiveBench](https://livebench.ai/) | The release CSV supplies Coding and Long Agentic means on a 0–100 scale. The maintainer job reads the website’s same-origin entry bundle as text, accepts a single ordered list of calendar dates and checks the newest edition. |
| [Epoch AI, Capabilities & benchmarking](https://epoch.ai/benchmarks/use-this-data) | The ZIP supplies MirrorCode with METR. Convert mean and standard error to percentage points. The date is the run start. |
| [Terminal-Bench 2](https://www.tbench.ai/leaderboard/terminal-bench/2.0) | Use only canonical Terminus 2 rows in `terminalbench_external.csv` from Epoch. Exclude duplicate rounded rows. Report the run date and convert accuracy and standard error into percentage points. |
| [Aider Polyglot](https://aider.chat/docs/leaderboards/) | Report percent correct, evaluation date and edit format from `aider_polyglot_external.csv`. |
| [FrontierCode](https://cognition.com/frontiercode) | Read `frontiercode_external.csv`. Require the reviewed harness, reasoning effort and Mean@5 aggregation. Show the refresh date because the file omits evaluation dates. |
| [Arena Leaderboard Dataset](https://huggingface.co/datasets/lmarena-ai/leaderboard-dataset) | Page through `agent_capability` on the latest split. Keep the `code` category’s index, interval, session count and publication date. Reject partial pages, duplicate configurations and mixed dates. |

LiveBench, MirrorCode and Arena results use [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). External projects retain their own terms. The maintainer job bounds HTTPS responses and decompressed files, rejects redirects and parses the four named CSV members in memory. It never executes downloaded scripts. A malformed source or less than 75% of a suite’s reviewed mappings stops a partial update.

LiveBench is isolated from the rest of the refresh. Discovery failures, changed category definitions, unreviewed scoring notes or invalid results produce a workflow warning and preserve the last validated LiveBench edition and source hashes. Prices and the other suites can still refresh. Review any scoring changes and effort exceptions before adding a SHA-256 digest to `livebench_reviewed_notes`. The check accepts the exact notes file or its compact JSON representation. No release date is configured. Up to six previous editions are kept separately in `livebench_history`. The new suites use `additional_scores` so v1.4.0 can still parse the same published pricing file. A local book without those suites uses the app’s embedded benchmark snapshot.

## Maintainer Refresh

Refresh the checked-in books with:

```bash
cargo run -- --refresh-prices
```

The command writes both:

- `costs/pricing-upstream.json`
- `costs/pricing-overrides.json`

Do not hand-edit `pricing-upstream.json`. Curated aliases, fallbacks, and rows that cannot yet be reliably extracted live in `pricing-overrides.json` and `pricing-sources.json`.

GitHub Actions also runs `.github/workflows/refresh-pricing.yml` weekly and on manual dispatch. The workflow follows the currency-rate pattern: generate the books, run pricing and simulator tests, and commit `pricing-upstream.json` plus `pricing-overrides.json` only when those generated files differ. It installs system build dependencies through the shared `.github/actions/linux-build-deps` composite action (`core` profile), so the `libfontconfig1-dev`/`libdbus-1-dev` package list stays in sync with the rest of CI.

The generator fetches each shared override URL once. It validates both completed books before writing either file. A failed download, missing price or invalid model key therefore leaves the previous pair in place.

### Upstream row changes

`model-rows` sources tolerate two kinds of upstream drift without failing the whole refresh:

- **Deprecation annotations.** When a source keeps a priced row but relabels it (e.g. `Claude Sonnet 4 ([deprecated](...))`), the matcher strips a trailing parenthetical status annotation and still matches the bare model name.
- **Retired rows.** When a configured model disappears from a source entirely (e.g. a Copilot model that was pulled), the refresh prints a `warning: ... skipping` line and keeps the model's last-known override row instead of erroring.

As a safety net, a source that matches **none** of its configured rows still fails loudly — that pattern signals a table heading/column change rather than a single model being retired.

The broad LiteLLM import accepts only chat/Responses models, requires positive input and output rates for those text-generation rows, and merges aliases that normalize to the same model without allowing a zero or incomplete alias to erase known rates. Direct provider model ids take precedence over cloud-region and proxy aliases, preventing a regional uplift from replacing a provider's standard rate. Pricing normalization preserves dated model snapshots even though display identity folds them together, so an older pin with a different rate cannot nondeterministically replace the base model. Official table scrapers also declare their required token columns, so an upstream column rename fails the refresh instead of silently writing a partial price.

### Pinned rows

For announced rate changes, `extract.price_changes` specifies the affected fields before and after the effective date. The generator writes two date windows under the original ID and an `@YYYY-MM-DD` revision. The loader groups both under the same ID. After the change, the refresh keeps the historical rates and uses the live table for current prices, filling missing fields from the announcement.

Pinned rows preserve historical schedules such as Enterprise Auto and the GPT-5.6 Sol promotion. The current Grok Build source publishes model bullets with labelled per-million rates. The importer keeps the Fast suffix, accepts explicit free rates, and validates required fields. Older Cursor GPT-5 detail URLs now redirect to the overview, so those discontinued selectors have been removed. Last-known GPT-5 Fast and long-context rows keep their original provenance in the override book.

Those rows use `"mode": "pinned"`. Nothing is parsed from the page — every row supplies its rates through `set`, and the note records what was verified and when. The page is still fetched, and each row's `match` string is used as a liveness check:

- **Model still named on the page.** Normal case; the pinned rates are written.
- **Model no longer named.** The refresh prints a `warning: ... keeping the pinned price` line and keeps the row, so archived calls still price.
- **No live model named at all.** The source fails loudly, mirroring the `model-rows` zero-match guard — the page has been reshuffled and the pins need re-checking by hand.
- **`"retired": true`.** The model is already gone from the source (e.g. Composer 1); the liveness check is skipped so the refresh does not warn on every run.
- **Expired `effective_to` window.** The historical price remains in the generated book, but it no longer participates in the live-page liveness gate. A provider removing obsolete pricing copy therefore cannot block unrelated current-source updates.

A pinned row cannot detect an upstream *price* change — only a rename or retirement. Re-check historical pins when the source publishes a retrospective correction.

## Local Downloads

The TUI and desktop Config pages can download published pricing books after confirmation. Local files are written as:

- `<config dir>/tokenuse/pricing-upstream.json`
- `<config dir>/tokenuse/pricing-overrides.json`

The app reloads pricing in-process after a successful download. New rates normally apply only to newly imported calls. [Archive migrations](architecture.md#archive-and-sync) repair specific historical errors only when the stored cost matches a known stale formula. Schema v12 adds Codex GPT-6.1 through 6.3, Gemini 4 Carbon, Hydrogen and Neon, Claude Code Fable and Mythos 5.2, and scoped Sonnet 5.5 cache corrections. It uses the call date and preserves the one-hour write split whenever that split can be uniquely recovered. Schema v13 does the same for Opus and Sonnet 5.6 calls charged at Opus 5 and Sonnet 5 rates. Unrelated or ambiguous costs stay unchanged.

Downloaded books override the embedded pair only while their latest `checked_at`/`generated_at` date is at least as new. A newer application build automatically uses its embedded books instead of an older download, and the Config status reports `EmbeddedBooks`; this prevents a stale local `pricing-overrides.json` from forcing a newly released model such as GPT-6 Astra through fallback pricing.

## Parser Caveats

- Claude Code exposes input, output, cache-write, and cache-read buckets directly.
- Codex/OpenAI reports cached input inside total input. The parser subtracts cached input before pricing and prices the cached portion as cache read.
- Antigravity records fresh input separately from cache reads. Legacy Gemini CLI includes cached tokens in input, so only the legacy parser subtracts them. Both use the `gemini` pricing scope and preserve the reported model ID.
- [Muse Code](tools/muse-code.md) subtracts the cache-read prefix from total input. Model identity groups Spark Contributor and Standard while pricing uses the original billing ID. The upstream book supplies separate rates.
- Grok Build local files do not provide a reliable cache breakdown. Exact models use tool-specific list prices, and structured GPT-5.4/5.6 ids with a numeric `context` can select Grok Build's long-context tier. Artifacts from other tools and rows without context evidence still cannot prove that a long-context surcharge applied; unresolved Auto calls on or after September 7 likewise cannot be priced precisely until Grok Build stores the routed model locally.
- Copilot legacy transcripts lack reliable cache counts. CLI usage events with explicit counts use the published cache rates.
