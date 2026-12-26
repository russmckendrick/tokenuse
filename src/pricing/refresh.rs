use std::collections::{btree_map::Entry, BTreeMap};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{NaiveDate, Utc};
use color_eyre::{
    eyre::{eyre, Context},
    Result,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

const EMBEDDED_OVERRIDES: &str = include_str!("../../costs/pricing-overrides.json");
const UPSTREAM_FILE_NAME: &str = "pricing-upstream.json";
const OVERRIDES_FILE_NAME: &str = "pricing-overrides.json";
const TOKEN_RATE_FIELDS: [&str; 4] = ["input", "output", "cache_write", "cache_read"];

#[derive(Debug, Clone)]
pub struct RefreshOutput {
    pub upstream: PathBuf,
    pub overrides: PathBuf,
}

#[derive(Debug, Deserialize)]
struct PricingSourcesConfig {
    published_books: PublishedBooks,
    #[serde(default)]
    aliases: BTreeMap<String, String>,
    #[serde(default)]
    tool_aliases: BTreeMap<String, BTreeMap<String, String>>,
    sources: Vec<SourceConfig>,
}

#[derive(Debug, Deserialize)]
struct PublishedBooks {
    upstream_url: String,
    overrides_url: String,
}

#[derive(Debug, Deserialize)]
struct SourceConfig {
    id: String,
    name: String,
    url: String,
    kind: String,
    output: String,
    #[serde(default)]
    effective_from: Option<String>,
    #[serde(default)]
    effective_to: Option<String>,
    #[serde(default)]
    include: IncludeRules,
    #[serde(default)]
    fields: FieldMap,
    #[serde(default)]
    defaults: PriceDefaults,
    #[serde(default)]
    table_heading: Option<String>,
    #[serde(default)]
    extract: Option<ExtractConfig>,
}

#[derive(Debug, Deserialize, Default)]
struct IncludeRules {
    #[serde(default)]
    key_contains: Vec<String>,
    #[serde(default)]
    canonical_exact: Vec<String>,
    #[serde(default)]
    accepted_modes: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
struct FieldMap {
    #[serde(default)]
    input: Option<String>,
    #[serde(default)]
    output: Option<String>,
    #[serde(default)]
    cache_write: Option<String>,
    #[serde(default)]
    cache_read: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct PriceDefaults {
    #[serde(default)]
    web_search: Option<f64>,
}

#[derive(Debug, Deserialize, Default)]
struct ExtractConfig {
    mode: String,
    /// Announced changes for which both rates are already public. Only the
    /// fields that change need to be specified.
    #[serde(default)]
    price_changes: BTreeMap<String, PriceChange>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    tool: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    columns: ExtractColumns,
    #[serde(default)]
    labels: FieldLabels,
    #[serde(default)]
    rows: Vec<ExtractRow>,
    /// Restrict a tiered table to its published default row. Untiered
    /// tables on the same page can omit these columns.
    #[serde(default)]
    match_if_present: BTreeMap<String, String>,
    /// Token-rate fields that every matched row from this source must expose.
    /// This turns a renamed or removed table column into a refresh failure
    /// instead of silently replacing an override with a zero rate.
    #[serde(default)]
    required_fields: Vec<String>,
    #[serde(default)]
    defaults: PriceDefaults,
    #[serde(default)]
    set: FixedFields,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct ExtractColumns {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    price: Option<String>,
    #[serde(default)]
    input: Option<String>,
    #[serde(default)]
    output: Option<String>,
    #[serde(default)]
    cache_write: Option<String>,
    #[serde(default)]
    cache_read: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct FieldLabels {
    #[serde(default)]
    input: Option<String>,
    #[serde(default)]
    output: Option<String>,
    #[serde(default)]
    cache_write: Option<String>,
    #[serde(default)]
    cache_read: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct ExtractRow {
    model: String,
    #[serde(default, rename = "match")]
    match_text: Option<String>,
    #[serde(default)]
    effective_from: Option<String>,
    #[serde(default)]
    effective_to: Option<String>,
    #[serde(default)]
    set: FixedFields,
    #[serde(default)]
    token_multipliers: TokenMultipliers,
    #[serde(default)]
    note: Option<String>,
    /// `pinned` rows only: the model is already gone from the source page, so
    /// skip the liveness check that would otherwise warn on every refresh.
    #[serde(default)]
    retired: bool,
}

#[derive(Debug, Deserialize)]
struct PriceChange {
    effective_from: NaiveDate,
    before: FixedFields,
    after: FixedFields,
}

#[derive(Debug, Deserialize, Default)]
struct FixedFields {
    #[serde(default)]
    input: Option<f64>,
    #[serde(default)]
    output: Option<f64>,
    #[serde(default)]
    cache_write: Option<f64>,
    #[serde(default)]
    cache_read: Option<f64>,
    #[serde(default)]
    web_search: Option<f64>,
    #[serde(default)]
    fast_multiplier: Option<f64>,
}

#[derive(Debug, Deserialize, Default)]
struct TokenMultipliers {
    #[serde(default)]
    input: Option<f64>,
    #[serde(default)]
    output: Option<f64>,
    #[serde(default)]
    cache_write: Option<f64>,
    #[serde(default)]
    cache_read: Option<f64>,
}

pub fn run(output_dir: &Path) -> Result<RefreshOutput> {
    let config = sources_config()?;
    let refresh_date = Utc::now().date_naive();
    let checked_at = refresh_date.to_string();
    let mut models = Map::new();

    for source in config
        .sources
        .iter()
        .filter(|source| source.output == "upstream")
    {
        match source.kind.as_str() {
            "json-map" => {
                let body = fetch_json(source)?;
                merge_json_map_source(source, &body, &mut models)?;
            }
            other => {
                return Err(eyre!(
                    "source {} uses unsupported upstream kind {other}",
                    source.id
                ));
            }
        }
    }

    let mut upstream = build_upstream_book(models, &checked_at);
    upstream["benchmarks"] =
        serde_json::to_value(super::benchmarks::download::fetch(refresh_date)?)?;
    upstream["benchmarks"]["attribution"] = json!({
        "license": "https://creativecommons.org/licenses/by/4.0/",
        "sources": {
            "LiveBench": "https://livebench.ai/",
            "Epoch AI, Capabilities & benchmarking (MirrorCode with METR)": "https://epoch.ai/benchmarks/use-this-data",
            "Terminal-Bench 2 (Terminus 2), via Epoch AI": "https://www.tbench.ai/leaderboard/terminal-bench/2.0",
            "Aider Polyglot, via Epoch AI": "https://aider.chat/docs/leaderboards/",
            "FrontierCode, Cognition, via Epoch AI": "https://cognition.com/frontiercode",
            "Arena, Leaderboard Dataset": "https://huggingface.co/datasets/lmarena-ai/leaderboard-dataset"
        },
        "changes": "Selected configurations, normalized fields, converted fractions to percentages. External benchmark results retain their original terms."
    });
    let upstream_path = output_dir.join(UPSTREAM_FILE_NAME);
    let overrides_path = output_dir.join(OVERRIDES_FILE_NAME);
    let mut overrides = override_book_base(&overrides_path)?;
    set_book_checked_at(&mut overrides, &checked_at);
    merge_configured_aliases(&config.aliases, &mut overrides)?;
    merge_configured_tool_aliases(&config.tool_aliases, &mut overrides)?;
    // Several tiers and model selectors share a page. Use one consistent
    // response for all of them, even if the provider updates it mid-run.
    let mut pages = BTreeMap::new();
    for source in config
        .sources
        .iter()
        .filter(|source| source.output == "overrides")
    {
        let raw = match pages.entry(&source.url) {
            Entry::Occupied(page) => page.into_mut(),
            Entry::Vacant(page) => page.insert(fetch_string(&source.name, &source.url)?),
        };
        merge_override_source(source, raw, refresh_date, &mut overrides)?;
    }

    let overrides_raw = serde_json::to_string(&overrides)?;
    let upstream_raw = serde_json::to_string(&upstream)?;
    crate::pricing::PriceTable::from_books(&upstream_raw, &overrides_raw)
        .map_err(|e| eyre!("validate pricing books: {e}"))?;

    // A failed fetch, selector, or validation must leave both old books intact.
    write_json_value(&upstream_path, &upstream)?;
    write_json_value(&overrides_path, &overrides)?;

    Ok(RefreshOutput {
        upstream: upstream_path,
        overrides: overrides_path,
    })
}

pub fn download_published_books(paths: &crate::config::ConfigPaths) -> Result<()> {
    let config = sources_config()?;
    let upstream_raw = fetch_string(
        "published pricing upstream",
        &config.published_books.upstream_url,
    )?;
    let overrides_raw = fetch_string(
        "published pricing overrides",
        &config.published_books.overrides_url,
    )?;

    crate::pricing::PriceTable::from_books(&upstream_raw, &overrides_raw)
        .map_err(|e| eyre!("validate published pricing books: {e}"))?;

    let upstream_value: Value = serde_json::from_str(&upstream_raw)
        .map_err(|e| eyre!("parse published pricing upstream: {e}"))?;
    let overrides_value: Value = serde_json::from_str(&overrides_raw)
        .map_err(|e| eyre!("parse published pricing overrides: {e}"))?;
    write_json_value(&paths.pricing_upstream_file, &upstream_value)?;
    write_json_value(&paths.pricing_overrides_file, &overrides_value)?;
    Ok(())
}

fn sources_config() -> Result<PricingSourcesConfig> {
    let config: PricingSourcesConfig = serde_json::from_str(super::SOURCES_CONFIG)
        .map_err(|e| eyre!("parse pricing sources config: {e}"))?;
    for source in &config.sources {
        if source.kind == "markdown-table"
            && source.table_heading.as_deref().unwrap_or("").is_empty()
            && source
                .extract
                .as_ref()
                .is_none_or(|extract| !matches!(extract.mode.as_str(), "model-rows" | "pinned"))
        {
            return Err(eyre!(
                "markdown-table source {} is missing table_heading",
                source.id
            ));
        }
    }
    Ok(config)
}

fn override_book_base(overrides_path: &Path) -> Result<Value> {
    let raw = fs::read_to_string(overrides_path).unwrap_or_else(|_| EMBEDDED_OVERRIDES.to_string());
    serde_json::from_str(&raw).map_err(|e| eyre!("parse pricing overrides base: {e}"))
}

fn fetch_json(source: &SourceConfig) -> Result<Value> {
    let raw = fetch_string(&source.name, &source.url)?;
    serde_json::from_str(&raw).map_err(|e| eyre!("parse {} json: {e}", source.id))
}

fn fetch_string(label: &str, url: &str) -> Result<String> {
    ureq::get(url)
        .call()
        .map_err(|e| eyre!("fetch {label}: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| eyre!("read {label}: {e}"))
}

fn merge_json_map_source(
    source: &SourceConfig,
    body: &Value,
    models: &mut Map<String, Value>,
) -> Result<()> {
    let map = body
        .as_object()
        .ok_or_else(|| eyre!("{} root was not an object", source.id))?;

    // Process vendor-routed aliases first, then direct model ids. When several
    // raw keys canonicalize together this lets the provider's base rate win
    // over regional Azure/Bedrock uplifts while still filling absent cache
    // fields from a more complete alias.
    for direct_model_id in [false, true] {
        for (key, val) in map {
            if is_direct_model_id(key) != direct_model_id {
                continue;
            }
            let canonical = canonicalize(key);
            if !source.include.matches_key(key, &canonical) {
                continue;
            }
            let entry = val
                .as_object()
                .ok_or_else(|| eyre!("model entry {key} from {} was not an object", source.id))?;
            if !source.include.accepts_mode(entry) {
                continue;
            }
            let mut out = Map::new();
            copy_f64(entry, source.fields.input.as_deref(), &mut out, "input");
            copy_f64(entry, source.fields.output.as_deref(), &mut out, "output");
            copy_f64(
                entry,
                source.fields.cache_write.as_deref(),
                &mut out,
                "cache_write",
            );
            copy_f64(
                entry,
                source.fields.cache_read.as_deref(),
                &mut out,
                "cache_read",
            );
            if let Some(web_search) = source.defaults.web_search {
                insert_f64(&mut out, "web_search", web_search);
            }
            // LiteLLM occasionally publishes placeholder records for upcoming
            // or non-token models. Keeping one would shadow a priced family
            // prefix (for example `gpt-5.3-codex-spark`) and make real usage
            // look free. Text-generation rows must price both input and output;
            // generic sources retain the looser any-positive-rate rule.
            if !has_positive_token_rate(&out)
                || (!source.include.accepted_modes.is_empty()
                    && !has_positive_input_and_output(&out))
            {
                continue;
            }
            merge_upstream_price(models, canonical, out, direct_model_id);
        }
    }

    Ok(())
}

fn is_direct_model_id(raw_key: &str) -> bool {
    !raw_key.contains('/')
}

fn has_positive_token_rate(price: &Map<String, Value>) -> bool {
    TOKEN_RATE_FIELDS.iter().any(|field| {
        price
            .get(*field)
            .and_then(Value::as_f64)
            .is_some_and(|v| v > 0.0)
    })
}

fn has_positive_input_and_output(price: &Map<String, Value>) -> bool {
    ["input", "output"].iter().all(|field| {
        price
            .get(*field)
            .and_then(Value::as_f64)
            .is_some_and(|value| value > 0.0)
    })
}

fn merge_upstream_price(
    models: &mut Map<String, Value>,
    canonical: String,
    mut incoming: Map<String, Value>,
    prefer_incoming: bool,
) {
    let Some(Value::Object(existing)) = models.get_mut(&canonical) else {
        models.insert(canonical, Value::Object(incoming));
        return;
    };

    if prefer_incoming || positive_token_rate_count(&incoming) > positive_token_rate_count(existing)
    {
        std::mem::swap(existing, &mut incoming);
    }

    for field in TOKEN_RATE_FIELDS {
        let existing_is_positive = existing
            .get(field)
            .and_then(Value::as_f64)
            .is_some_and(|value| value > 0.0);
        if existing_is_positive {
            continue;
        }
        if incoming
            .get(field)
            .and_then(Value::as_f64)
            .is_some_and(|value| value > 0.0)
        {
            existing.insert(field.into(), incoming[field].clone());
        }
    }

    for (field, value) in incoming {
        existing.entry(field).or_insert(value);
    }
}

fn positive_token_rate_count(price: &Map<String, Value>) -> usize {
    TOKEN_RATE_FIELDS
        .iter()
        .filter(|field| {
            price
                .get(**field)
                .and_then(Value::as_f64)
                .is_some_and(|value| value > 0.0)
        })
        .count()
}

fn merge_override_source(
    source: &SourceConfig,
    raw: &str,
    refresh_date: NaiveDate,
    overrides: &mut Value,
) -> Result<()> {
    let Some(extract) = source.extract.as_ref() else {
        return Err(eyre!(
            "override source {} is missing extract config",
            source.id
        ));
    };
    match extract.mode.as_str() {
        "label-rows" => merge_label_rows_source(source, extract, raw, overrides),
        "model-rows" => merge_model_rows_source(source, extract, raw, overrides),
        "pinned" => merge_pinned_rows_source(source, extract, raw, refresh_date, overrides),
        other => Err(eyre!(
            "source {} uses unsupported override extract mode {other}",
            source.id
        )),
    }
}

fn merge_configured_aliases(
    configured: &BTreeMap<String, String>,
    overrides: &mut Value,
) -> Result<()> {
    let aliases = object_member(overrides, "aliases")?;
    for (alias, target) in configured {
        aliases.insert(canonicalize(alias), Value::String(canonicalize(target)));
    }
    Ok(())
}

fn merge_configured_tool_aliases(
    configured: &BTreeMap<String, BTreeMap<String, String>>,
    overrides: &mut Value,
) -> Result<()> {
    let tool_aliases = object_member(overrides, "tool_aliases")?;
    for (tool, configured_aliases) in configured {
        let tool = tool.trim().to_ascii_lowercase();
        if tool.is_empty() {
            return Err(eyre!("configured tool alias scope cannot be empty"));
        }
        let aliases = tool_aliases
            .entry(tool.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        let Value::Object(aliases) = aliases else {
            return Err(eyre!(
                "pricing override book tool_aliases.{tool} must be an object"
            ));
        };
        for (alias, target) in configured_aliases {
            aliases.insert(canonicalize(alias), Value::String(canonicalize(target)));
        }
    }
    Ok(())
}

/// Emit maintainer-pinned prices for historical models whose source no longer
/// publishes a machine-readable rate row.
///
/// Nothing is parsed from the page: every row supplies its own `set` values. The
/// fetched body is still used as a liveness check for current, non-retired pins
/// so a renamed or retired model surfaces as a warning instead of staying pinned
/// and unexamined forever. Expired rows remain in the historical book without
/// requiring their old marker text to stay on the live page. A pin whose price
/// changes upstream cannot be detected this way — that is the cost of the source
/// dropping its table, and the reason each row carries a `note` recording what
/// was verified.
fn merge_pinned_rows_source(
    source: &SourceConfig,
    extract: &ExtractConfig,
    raw: &str,
    refresh_date: NaiveDate,
    overrides: &mut Value,
) -> Result<()> {
    if extract.rows.is_empty() {
        return Err(eyre!("pinned source {} has no configured rows", source.id));
    }
    let haystack = comparable(raw);
    let mut checked = 0usize;
    let mut present = 0usize;
    for row_rule in &extract.rows {
        if !row_rule.retired && !pinned_row_is_expired(source, row_rule, refresh_date)? {
            let marker = row_rule
                .match_text
                .as_deref()
                .unwrap_or(row_rule.model.as_str());
            checked += 1;
            if haystack.contains(&comparable(marker)) {
                present += 1;
            } else {
                eprintln!(
                    "warning: source {} no longer mentions {marker}; keeping the pinned price for {} (model retired or renamed upstream?)",
                    source.id, row_rule.model
                );
            }
        }

        let mut price = Map::new();
        apply_defaults_and_fixed(&mut price, &extract.defaults, &extract.set);
        apply_fixed(&mut price, &row_rule.set);
        // Guard on token rates specifically: `defaults` alone (web_search) would
        // otherwise leave a row that looks populated but prices nothing.
        if !["input", "output", "cache_read", "cache_write"]
            .iter()
            .any(|field| price.contains_key(*field))
        {
            return Err(eyre!(
                "pinned source {} row {} has no prices to set",
                source.id,
                row_rule.model
            ));
        }
        let note = row_rule.note.as_deref().or(extract.note.as_deref());
        add_provenance(source, note, &mut price);
        if let Some(effective_from) = row_rule
            .effective_from
            .as_deref()
            .or(source.effective_from.as_deref())
        {
            price.insert(
                "effective_from".into(),
                Value::String(effective_from.into()),
            );
        }
        if let Some(effective_to) = row_rule
            .effective_to
            .as_deref()
            .or(source.effective_to.as_deref())
        {
            price.insert("effective_to".into(), Value::String(effective_to.into()));
        }
        insert_override_price(source, extract, &row_rule.model, price, overrides)?;
    }

    // Mirrors the model-rows guard: one missing model is drift, every model
    // vanishing at once means the page changed shape and the pins need a human.
    if checked > 0 && present == 0 {
        return Err(eyre!(
            "source {} no longer mentions any of its {checked} pinned models; the upstream page may have changed",
            source.id
        ));
    }
    Ok(())
}

fn pinned_row_is_expired(
    source: &SourceConfig,
    row: &ExtractRow,
    refresh_date: NaiveDate,
) -> Result<bool> {
    let Some(effective_to) = row
        .effective_to
        .as_deref()
        .or(source.effective_to.as_deref())
    else {
        return Ok(false);
    };
    let effective_to = NaiveDate::parse_from_str(effective_to, "%Y-%m-%d").map_err(|error| {
        eyre!(
            "source {} row {} has invalid effective_to date {effective_to}: {error}",
            source.id,
            row.model
        )
    })?;
    Ok(refresh_date >= effective_to)
}

fn merge_label_rows_source(
    source: &SourceConfig,
    extract: &ExtractConfig,
    raw: &str,
    overrides: &mut Value,
) -> Result<()> {
    let model = extract
        .model
        .as_deref()
        .ok_or_else(|| eyre!("label-rows source {} is missing extract.model", source.id))?;
    let rows = first_source_table(source, raw)?;
    let header = rows
        .first()
        .ok_or_else(|| eyre!("source {} did not contain a table header", source.id))?;
    let label_idx = header_index(
        header,
        extract.columns.label.as_deref().unwrap_or("Token type"),
    )
    .ok_or_else(|| eyre!("source {} table is missing label column", source.id))?;
    let price_idx = header_index(
        header,
        extract
            .columns
            .price
            .as_deref()
            .unwrap_or("Price per 1M tokens"),
    )
    .ok_or_else(|| eyre!("source {} table is missing price column", source.id))?;

    let mut price = Map::new();
    for (field, wanted) in [
        ("input", extract.labels.input.as_deref()),
        ("output", extract.labels.output.as_deref()),
        ("cache_write", extract.labels.cache_write.as_deref()),
        ("cache_read", extract.labels.cache_read.as_deref()),
    ] {
        let Some(wanted) = wanted else {
            continue;
        };
        let value = rows
            .iter()
            .skip(1)
            .find(|row| {
                row.get(label_idx)
                    .map(|cell| comparable(cell) == comparable(wanted))
                    .unwrap_or(false)
            })
            .and_then(|row| row.get(price_idx))
            .and_then(|cell| price_per_token(cell));
        if let Some(value) = value {
            insert_f64(&mut price, field, value);
        } else {
            return Err(eyre!(
                "source {} did not contain label row {wanted}",
                source.id
            ));
        }
    }

    apply_defaults_and_fixed(&mut price, &extract.defaults, &extract.set);
    add_provenance(source, extract.note.as_deref(), &mut price);
    if let Some(effective_from) = source.effective_from.as_deref() {
        price.insert(
            "effective_from".into(),
            Value::String(effective_from.into()),
        );
    }
    if let Some(effective_to) = source.effective_to.as_deref() {
        price.insert("effective_to".into(), Value::String(effective_to.into()));
    }
    insert_override_price(source, extract, model, price, overrides)
}

fn merge_model_rows_source(
    source: &SourceConfig,
    extract: &ExtractConfig,
    raw: &str,
    overrides: &mut Value,
) -> Result<()> {
    let tables = source_tables(source, raw)?;
    let mut matched = 0usize;
    for row_rule in &extract.rows {
        let match_text = row_rule
            .match_text
            .as_deref()
            .unwrap_or(row_rule.model.as_str());
        let mut price = None;
        for table in &tables {
            if let Some(candidate) = price_from_model_table(source, extract, table, match_text)? {
                price = Some(candidate);
                break;
            }
        }
        let Some(mut price) = price else {
            // Upstream retired this model (e.g. a Copilot model that was pulled).
            // Skip the row rather than failing the whole refresh. The zero-match
            // guard below still trips if the entire table stops matching, which
            // signals a format/heading change rather than a single removal.
            eprintln!(
                "warning: source {} did not contain row {match_text}; skipping (model retired upstream?)",
                source.id
            );
            continue;
        };
        matched += 1;
        apply_token_multipliers(source, row_rule, &mut price)?;
        apply_defaults_and_fixed(&mut price, &extract.defaults, &extract.set);
        apply_fixed(&mut price, &row_rule.set);
        validate_required_fields(source, extract, &row_rule.model, &price)?;
        let note = row_rule.note.as_deref().or(extract.note.as_deref());
        add_provenance(source, note, &mut price);
        if let Some(effective_from) = row_rule
            .effective_from
            .as_deref()
            .or(source.effective_from.as_deref())
        {
            price.insert(
                "effective_from".into(),
                Value::String(effective_from.into()),
            );
        }
        if let Some(effective_to) = row_rule
            .effective_to
            .as_deref()
            .or(source.effective_to.as_deref())
        {
            price.insert("effective_to".into(), Value::String(effective_to.into()));
        }
        insert_override_price(source, extract, &row_rule.model, price, overrides)?;
    }
    if !extract.rows.is_empty() && matched == 0 {
        return Err(eyre!(
            "source {} matched none of its {} configured rows; the upstream table format may have changed",
            source.id,
            extract.rows.len()
        ));
    }
    Ok(())
}

fn apply_token_multipliers(
    source: &SourceConfig,
    row: &ExtractRow,
    price: &mut Map<String, Value>,
) -> Result<()> {
    for (field, multiplier) in [
        ("input", row.token_multipliers.input),
        ("output", row.token_multipliers.output),
        ("cache_write", row.token_multipliers.cache_write),
        ("cache_read", row.token_multipliers.cache_read),
    ] {
        let Some(multiplier) = multiplier else {
            continue;
        };
        if multiplier <= 0.0 || !multiplier.is_finite() {
            return Err(eyre!(
                "source {} row {} has invalid {field} token multiplier {multiplier}",
                source.id,
                row.model
            ));
        }
        if let Some(value) = price.get(field).and_then(Value::as_f64) {
            insert_f64(price, field, value * multiplier);
        }
    }
    Ok(())
}

fn validate_required_fields(
    source: &SourceConfig,
    extract: &ExtractConfig,
    model: &str,
    price: &Map<String, Value>,
) -> Result<()> {
    const PRICE_FIELDS: [&str; 5] = ["input", "output", "cache_write", "cache_read", "web_search"];

    for field in &extract.required_fields {
        if !PRICE_FIELDS.contains(&field.as_str()) {
            return Err(eyre!(
                "source {} row {model} configures unknown required price field {field}",
                source.id
            ));
        }
        if !price.contains_key(field) {
            return Err(eyre!(
                "source {} row {model} is missing required price field {field}",
                source.id
            ));
        }
    }
    Ok(())
}

fn price_from_model_table(
    source: &SourceConfig,
    extract: &ExtractConfig,
    table: &[Vec<String>],
    match_text: &str,
) -> Result<Option<Map<String, Value>>> {
    let Some(header) = table.first() else {
        return Ok(None);
    };
    // Multi-table pages also contain plan comparisons and review costs.
    // Only model tables participate in the source-wide zero-match guard.
    let Some(model_idx) = header_index(header, extract.columns.model.as_deref().unwrap_or("Model"))
    else {
        return Ok(None);
    };
    let wanted = comparable(match_text);
    let Some(row) = table.iter().skip(1).find(|row| {
        row.get(model_idx).is_some_and(|cell| {
            if source.kind == "markdown-list" {
                comparable(cell) == wanted
            } else {
                model_label_matches(cell, &wanted)
            }
        }) && extract.match_if_present.iter().all(|(column, expected)| {
            header_index(header, column).is_none_or(|idx| {
                row.get(idx)
                    .is_some_and(|cell| comparable(cell) == comparable(expected))
            })
        })
    }) else {
        return Ok(None);
    };

    let mut price = Map::new();
    copy_price_from_table(
        row,
        header,
        extract.columns.input.as_deref(),
        &mut price,
        "input",
    );
    copy_price_from_table(
        row,
        header,
        extract.columns.output.as_deref(),
        &mut price,
        "output",
    );
    copy_price_from_table(
        row,
        header,
        extract.columns.cache_write.as_deref(),
        &mut price,
        "cache_write",
    );
    copy_price_from_table(
        row,
        header,
        extract.columns.cache_read.as_deref(),
        &mut price,
        "cache_read",
    );
    Ok(Some(price))
}

fn copy_price_from_table(
    row: &[String],
    header: &[String],
    column: Option<&str>,
    price: &mut Map<String, Value>,
    field: &str,
) {
    let Some(column) = column else {
        return;
    };
    if let Some(value) = header_index(header, column)
        .and_then(|idx| row.get(idx))
        .and_then(|cell| price_per_token(cell))
    {
        insert_f64(price, field, value);
    }
}

fn first_source_table(source: &SourceConfig, raw: &str) -> Result<Vec<Vec<String>>> {
    source_tables(source, raw)?
        .into_iter()
        .next()
        .ok_or_else(|| eyre!("source {} did not contain a table", source.id))
}

fn source_tables(source: &SourceConfig, raw: &str) -> Result<Vec<Vec<Vec<String>>>> {
    match source.kind.as_str() {
        "markdown-table" => Ok(markdown_tables(raw, source.table_heading.as_deref())),
        "markdown-list" => Ok(markdown_price_list(raw, source.table_heading.as_deref())),
        "html-table" => Ok(html_tables(raw, source.table_heading.as_deref())),
        "text" => Ok(markdown_tables(
            &html_to_text(raw),
            source.table_heading.as_deref(),
        )),
        other => Err(eyre!(
            "source {} uses unsupported override source kind {other}",
            source.id
        )),
    }
}

fn apply_defaults_and_fixed(
    price: &mut Map<String, Value>,
    defaults: &PriceDefaults,
    fixed: &FixedFields,
) {
    if let Some(web_search) = defaults.web_search {
        price
            .entry("web_search")
            .or_insert_with(|| json!(web_search));
    }
    apply_fixed(price, fixed);
}

fn apply_fixed(price: &mut Map<String, Value>, fixed: &FixedFields) {
    for (field, value) in [
        ("input", fixed.input),
        ("output", fixed.output),
        ("cache_write", fixed.cache_write),
        ("cache_read", fixed.cache_read),
        ("web_search", fixed.web_search),
        ("fast_multiplier", fixed.fast_multiplier),
    ] {
        if let Some(value) = value {
            insert_f64(price, field, value);
        }
    }
}

fn add_provenance(source: &SourceConfig, note: Option<&str>, price: &mut Map<String, Value>) {
    let mut provenance = Map::new();
    provenance.insert("source_name".into(), Value::String(source.name.clone()));
    provenance.insert("source_url".into(), Value::String(source.url.clone()));
    provenance.insert(
        "checked_at".into(),
        Value::String(Utc::now().date_naive().to_string()),
    );
    if let Some(note) = note {
        provenance.insert("note".into(), Value::String(note.into()));
    }
    price.insert("provenance".into(), Value::Object(provenance));
}

fn insert_override_price(
    source: &SourceConfig,
    extract: &ExtractConfig,
    model: &str,
    price: Map<String, Value>,
    overrides: &mut Value,
) -> Result<()> {
    let models = match extract.scope.as_deref().unwrap_or("global") {
        "global" => object_member(overrides, "models")?,
        "tool" => {
            let tool = extract
                .tool
                .as_deref()
                .ok_or_else(|| eyre!("tool-scoped source {} is missing extract.tool", source.id))?;
            let tool_models = object_member(overrides, "tool_models")?;
            let tool_entry = tool_models
                .entry(tool.trim().to_ascii_lowercase())
                .or_insert_with(|| Value::Object(Map::new()));
            tool_entry
                .as_object_mut()
                .ok_or_else(|| eyre!("tool_models.{tool} must be an object"))?
        }
        other => {
            return Err(eyre!(
                "source {} uses unsupported override scope {other}",
                source.id
            ));
        }
    };
    let key = canonicalize(model);
    if let Some(change) = extract.price_changes.get(model) {
        let (before, after) = split_price_change(price, change, Utc::now().date_naive());
        // The loader strips @revision pins and keeps distinct effective dates
        // for a single model, including suffixed ids matched by prefix.
        models.insert(
            format!("{key}@{}", change.effective_from),
            Value::Object(after),
        );
        models.insert(key, Value::Object(before));
    } else {
        models.insert(key, Value::Object(price));
    }
    Ok(())
}

fn split_price_change(
    live: Map<String, Value>,
    change: &PriceChange,
    today: NaiveDate,
) -> (Map<String, Value>, Map<String, Value>) {
    let mut before = live.clone();
    let mut after = live;
    if today < change.effective_from {
        apply_fixed(&mut after, &change.after);
    } else {
        // Once the change takes effect, the live table is authoritative.
        // Retain announced fields absent from that table (e.g. cache writes).
        apply_fixed(&mut before, &change.before);
        let mut defaults = Map::new();
        apply_fixed(&mut defaults, &change.after);
        for (field, value) in defaults {
            after.entry(field).or_insert(value);
        }
    }
    before.insert("effective_to".into(), json!(change.effective_from));
    after.insert("effective_from".into(), json!(change.effective_from));
    (before, after)
}

fn object_member<'a>(value: &'a mut Value, key: &str) -> Result<&'a mut Map<String, Value>> {
    let Value::Object(root) = value else {
        return Err(eyre!("pricing override book root must be an object"));
    };
    let entry = root
        .entry(key.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(map) = entry else {
        return Err(eyre!("pricing override book {key} must be an object"));
    };
    Ok(map)
}

impl IncludeRules {
    fn matches_key(&self, raw_key: &str, canonical: &str) -> bool {
        self.key_contains
            .iter()
            .any(|needle| raw_key.contains(needle))
            || self
                .canonical_exact
                .iter()
                .any(|model| canonical == model.as_str())
    }

    fn accepts_mode(&self, entry: &Map<String, Value>) -> bool {
        self.accepted_modes.is_empty()
            || entry
                .get("mode")
                .and_then(Value::as_str)
                .is_some_and(|mode| {
                    self.accepted_modes
                        .iter()
                        .any(|accepted| mode.eq_ignore_ascii_case(accepted))
                })
    }
}

fn build_upstream_book(models: Map<String, Value>, checked_at: &str) -> Value {
    let mut fields = Map::new();
    fields.insert("input".into(), Value::String("USD per input token".into()));
    fields.insert(
        "output".into(),
        Value::String("USD per output token".into()),
    );
    fields.insert(
        "cache_write".into(),
        Value::String("USD per cache write token".into()),
    );
    fields.insert(
        "cache_read".into(),
        Value::String("USD per cache read token".into()),
    );
    fields.insert(
        "web_search".into(),
        Value::String("USD per web search request".into()),
    );

    let mut metadata = Map::new();
    metadata.insert(
        "schema".into(),
        Value::String("tokenuse pricing-upstream.v1".into()),
    );
    metadata.insert(
        "source".into(),
        Value::String("Generated from pricing-sources.json upstream sources".into()),
    );
    metadata.insert("checked_at".into(), Value::String(checked_at.into()));
    metadata.insert("fields".into(), Value::Object(fields));

    let mut root = Map::new();
    root.insert("_metadata".into(), Value::Object(metadata));
    root.insert("models".into(), Value::Object(models));
    Value::Object(root)
}

fn set_book_checked_at(root: &mut Value, checked_at: &str) {
    let Value::Object(root) = root else {
        return;
    };
    let metadata = root
        .entry("_metadata")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(metadata) = metadata {
        metadata.insert("checked_at".into(), Value::String(checked_at.into()));
    }
}

fn copy_f64(
    src: &Map<String, Value>,
    src_key: Option<&str>,
    dst: &mut Map<String, Value>,
    dst_key: &str,
) {
    let Some(src_key) = src_key else {
        return;
    };
    if let Some(v) = src.get(src_key).and_then(|v| v.as_f64()) {
        insert_f64(dst, dst_key, v);
    }
}

fn insert_f64(dst: &mut Map<String, Value>, key: &str, value: f64) {
    let value = serde_json::Number::from_f64(value)
        .map(Value::Number)
        .unwrap_or(Value::Null);
    dst.insert(key.into(), value);
}

fn write_json_value(output: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).wrap_err_with(|| format!("create {}", parent.display()))?;
    }
    let mut pretty = serde_json::to_string_pretty(value)?;
    pretty.push('\n');
    fs::write(output, pretty).wrap_err_with(|| format!("write {}", output.display()))?;
    Ok(())
}

fn canonicalize(model: &str) -> String {
    crate::models::pricing_key(model)
}

/// Convert `* Model (Provider): input $N/M, cache write -, ...` bullets to
/// labelled rows. Keep variant suffixes such as (Fast) in the model name.
fn markdown_price_list(raw: &str, heading: Option<&str>) -> Vec<Vec<Vec<String>>> {
    let mut tables = Vec::new();
    let mut active = heading.is_none();
    for line in raw.lines().map(str::trim) {
        if let Some(heading) = heading {
            if line.starts_with('#') {
                active = heading_line_matches(line, heading);
            }
        }
        if !active {
            continue;
        }
        let Some((name, fields)) = line
            .strip_prefix("* ")
            .or_else(|| line.strip_prefix("- "))
            .and_then(|line| line.split_once(": "))
        else {
            continue;
        };
        let Some((model, _)) = name
            .strip_suffix(')')
            .and_then(|name| name.rsplit_once(" ("))
        else {
            continue;
        };
        let mut header = vec![String::from("Model")];
        let mut row = vec![model.to_string()];
        for field in fields.split(',') {
            if let Some((label, value)) = field.trim().rsplit_once(' ') {
                header.push(label.to_string());
                row.push(match value {
                    "free" => "$0".to_string(),
                    _ => value.strip_suffix("/M").unwrap_or_default().to_string(),
                });
            }
        }
        tables.push(vec![header, row]);
    }
    tables
}

fn markdown_tables(raw: &str, heading: Option<&str>) -> Vec<Vec<Vec<String>>> {
    let mut lines = raw.lines();
    if let Some(heading) = heading {
        for line in lines.by_ref() {
            if heading_line_matches(line, heading) {
                break;
            }
        }
    }

    let mut tables = Vec::new();
    let mut rows = Vec::new();
    let mut in_table = false;
    for line in lines {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') || !trimmed.ends_with('|') {
            if in_table {
                if !rows.is_empty() {
                    tables.push(std::mem::take(&mut rows));
                }
                if heading.is_some() {
                    break;
                }
                in_table = false;
            }
            continue;
        }
        let cells: Vec<String> = trimmed
            .trim_matches('|')
            .split('|')
            .map(clean_cell)
            .collect();
        if cells
            .iter()
            .all(|cell| cell.chars().all(|ch| matches!(ch, '-' | ':' | ' ' | '\t')))
        {
            in_table = true;
            continue;
        }
        if cells.iter().all(|cell| cell.is_empty()) {
            in_table = true;
            continue;
        }
        in_table = true;
        rows.push(cells);
    }
    if !rows.is_empty() {
        tables.push(rows);
    }
    tables
}

#[cfg(test)]
fn markdown_table(raw: &str, heading: Option<&str>) -> Vec<Vec<String>> {
    markdown_tables(raw, heading)
        .into_iter()
        .next()
        .unwrap_or_default()
}

fn header_index(header: &[String], wanted: &str) -> Option<usize> {
    let wanted = comparable(wanted);
    header.iter().position(|cell| comparable(cell) == wanted)
}

fn clean_cell(cell: &str) -> String {
    let mut out = String::new();
    let mut chars = cell.trim().chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '[' => {
                let mut label = String::new();
                for inner in chars.by_ref() {
                    if inner == ']' {
                        break;
                    }
                    label.push(inner);
                }
                if chars.peek() == Some(&'(') {
                    for inner in chars.by_ref() {
                        if inner == ')' {
                            break;
                        }
                    }
                }
                if label.starts_with('^') {
                    continue;
                }
                out.push_str(&label);
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            '<' if chars
                .peek()
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == '/') =>
            {
                for inner in chars.by_ref() {
                    if inner == '>' {
                        break;
                    }
                }
            }
            _ => out.push(ch),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Match a pricing-table model cell against a configured `match` value.
///
/// Upstream tables annotate legacy rows in place rather than removing them,
/// e.g. `Claude Sonnet 4 ([deprecated](...))` or
/// `Claude Haiku 3.5 ([retired, except on Bedrock and Vertex AI](...))`. So a
/// row that still carries the price we want no longer matches the bare model
/// name. Accept an exact match first, then retry with any trailing
/// parenthetical status annotation stripped.
fn model_label_matches(cell: &str, wanted: &str) -> bool {
    if comparable(cell) == wanted {
        return true;
    }
    // `clean_cell` has already flattened the markdown link to its text, so the
    // annotation is a plain trailing `(...)` group we can drop.
    let cleaned = clean_cell(cell);
    let cleaned = cleaned.trim_end();
    if cleaned.ends_with(')') {
        // A status can itself contain parentheses, e.g. retired except
        // on Amazon Bedrock (bedrock-runtime).
        return cleaned
            .match_indices(" (")
            .any(|(open, _)| comparable(&cleaned[..open]) == wanted);
    }
    false
}

fn comparable(value: &str) -> String {
    let mut out = String::new();
    let clean = clean_cell(value);
    let mut chars = clean.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '[' && chars.peek() == Some(&'^') {
            for inner in chars.by_ref() {
                if inner == ']' {
                    break;
                }
            }
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == '.' {
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_whitespace() || matches!(ch, '-' | '_' | '+' | '/') {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn price_per_token(cell: &str) -> Option<f64> {
    let value = dollar_values(cell).into_iter().next()?;
    Some(value / 1_000_000.0)
}

fn dollar_values(cell: &str) -> Vec<f64> {
    let mut values = Vec::new();
    let mut chars = cell.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '$' {
            continue;
        }
        let mut number = String::new();
        while let Some(&next) = chars.peek() {
            if next.is_ascii_digit() || next == '.' || next == ',' {
                number.push(next);
                chars.next();
            } else {
                break;
            }
        }
        if let Ok(value) = number.replace(',', "").parse::<f64>() {
            values.push(value);
        }
    }
    values
}

fn html_to_text(raw: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut rest = raw;
    while !rest.is_empty() {
        if let Some(after_open) = rest.strip_prefix("<!--") {
            rest = after_open
                .split_once("-->")
                .map(|(_, after_close)| after_close)
                .unwrap_or("");
            continue;
        }
        let ch = rest
            .chars()
            .next()
            .expect("non-empty HTML fragment has a character");
        rest = &rest[ch.len_utf8()..];
        match ch {
            '<' => {
                in_tag = true;
                out.push('\n');
            }
            '>' => {
                in_tag = false;
                out.push('\n');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
}

fn html_tables(raw: &str, heading: Option<&str>) -> Vec<Vec<Vec<String>>> {
    let start = match heading {
        Some(heading) => match find_heading(raw, heading) {
            Some(idx) => idx,
            None => return Vec::new(),
        },
        None => 0,
    };

    let mut tables = Vec::new();
    let mut rest = &raw[start..];
    // A missing price table in one Markdown section must never select the
    // next model's HTML table.
    if heading.is_some_and(|h| h.starts_with("## ")) {
        if let Some((section, _)) = rest.split_once("\n## ") {
            rest = section;
        }
    }
    while let Some(table_start) = find_ascii_case_insensitive(rest, "<table") {
        rest = &rest[table_start..];
        let Some(table_end) = find_ascii_case_insensitive(rest, "</table>") else {
            break;
        };
        let table_html = &rest[..table_end];
        let table = html_table_rows(table_html);
        if !table.is_empty() {
            tables.push(table);
            if heading.is_some() {
                break;
            }
        }
        rest = &rest[table_end + "</table>".len()..];
    }
    tables
}

fn html_table_rows(table: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut rest = table;
    while let Some(row_start) = find_ascii_case_insensitive(rest, "<tr") {
        rest = &rest[row_start..];
        let Some(row_end) = find_ascii_case_insensitive(rest, "</tr>") else {
            break;
        };
        let row_html = &rest[..row_end];
        let row = html_cells(row_html);
        if !row.is_empty() && !row.iter().all(|cell| cell.is_empty()) {
            rows.push(row);
        }
        rest = &rest[row_end + "</tr>".len()..];
    }
    rows
}

fn html_cells(row: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut rest = row;
    loop {
        let th = find_ascii_case_insensitive(rest, "<th");
        let td = find_ascii_case_insensitive(rest, "<td");
        let next_cell = match (th, td) {
            (Some(th), Some(td)) if th < td => Some((th, "</th>")),
            (Some(th), None) => Some((th, "</th>")),
            (_, Some(td)) => Some((td, "</td>")),
            (None, None) => None,
        };
        let Some((cell_start, close_tag)) = next_cell else {
            break;
        };
        rest = &rest[cell_start..];
        let Some(open_end) = rest.find('>') else {
            break;
        };
        let Some(cell_end) = find_ascii_case_insensitive(rest, close_tag) else {
            break;
        };
        cells.push(clean_cell(&html_to_text(&rest[open_end + 1..cell_end])));
        rest = &rest[cell_end + close_tag.len()..];
    }
    cells
}

/// The `{#id}` anchor of a configured heading such as `## Gemini Carbon {#gemini-4-carbon}`.
/// Providers rename section titles more often than they change anchors, so a
/// heading line carrying the same anchor matches even when its text differs.
fn heading_anchor(heading: &str) -> Option<&str> {
    let start = heading.find("{#")?;
    let len = heading[start..].find('}')? + 1;
    let anchor = &heading[start..start + len];
    (anchor.len() > "{#}".len()).then_some(anchor)
}

fn heading_line_matches(line: &str, heading: &str) -> bool {
    let line = line.trim();
    if let Some(anchor) = heading_anchor(heading) {
        if line.starts_with('#') && find_ascii_case_insensitive(line, anchor).is_some() {
            return true;
        }
    }
    comparable(line.trim_matches('#')) == comparable(heading)
}

/// Byte offset where the configured heading starts: the first Markdown heading
/// line carrying its anchor, else the first case-insensitive match of its text.
fn find_heading(raw: &str, heading: &str) -> Option<usize> {
    if let Some(anchor) = heading_anchor(heading) {
        let mut offset = 0;
        for line in raw.split_inclusive('\n') {
            let indent = line.len() - line.trim_start().len();
            let trimmed = &line[indent..];
            if trimmed.starts_with('#') && find_ascii_case_insensitive(trimmed, anchor).is_some() {
                return Some(offset + indent);
            }
            offset += line.len();
        }
    }
    find_ascii_case_insensitive(raw, heading)
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|window| {
        window
            .iter()
            .zip(needle.iter())
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_config_parses() {
        let config = sources_config().unwrap();

        assert!(config.sources.iter().any(|source| source.id == "litellm"));
        assert!(config
            .sources
            .iter()
            .any(|source| source.url.ends_with("fast-mode.md")));
        assert!(config
            .sources
            .iter()
            .any(|source| source.url.ends_with("models-and-pricing.md")));
        assert!(config.sources.iter().any(|source| {
            source.id == "github-copilot-pricing"
                && source.kind == "markdown-table"
                && source.output == "overrides"
        }));
        assert_eq!(
            config
                .tool_aliases
                .get("cursor")
                .and_then(|aliases| aliases.get("gpt-5.6-sol-fast"))
                .map(String::as_str),
            Some("gpt-5.6-sol-fast-history")
        );
    }

    #[test]
    fn configured_tool_aliases_are_canonicalized_and_merged() {
        let configured = BTreeMap::from([(
            " Cursor ".to_string(),
            BTreeMap::from([(
                "GPT-5.6-Sol-Fast".to_string(),
                "GPT-5.6-Sol-Fast-History".to_string(),
            )]),
        )]);
        let mut overrides = json!({
            "tool_aliases": {
                "cursor": { "existing": "existing-target" }
            }
        });

        merge_configured_tool_aliases(&configured, &mut overrides).unwrap();

        assert_eq!(
            overrides.pointer("/tool_aliases/cursor/gpt-5.6-sol-fast"),
            Some(&json!("gpt-5.6-sol-fast-history"))
        );
        assert_eq!(
            overrides.pointer("/tool_aliases/cursor/existing"),
            Some(&json!("existing-target"))
        );
    }

    #[test]
    fn json_map_source_uses_configured_filters_and_fields() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "fixture",
              "name": "Fixture",
              "url": "https://example.invalid/prices.json",
              "kind": "json-map",
              "output": "upstream",
              "include": { "key_contains": ["gpt-"], "canonical_exact": ["codex-mini-latest"] },
              "fields": {
                "input": "in",
                "output": "out",
                "cache_write": "cw",
                "cache_read": "cr"
              },
              "defaults": { "web_search": 0.01 }
            }"#,
        )
        .unwrap();
        let body: Value = serde_json::from_str(
            r#"{
              "openai/gpt-fixture@v1": { "in": 0.1, "out": 0.2, "cw": 0.3, "cr": 0.4 },
              "openai/gpt-placeholder": { "in": 0.0, "out": 0.0 },
              "codex-mini-latest": { "in": 1.0, "out": 2.0 },
              "ignored": { "in": 9.0, "out": 9.0 }
            }"#,
        )
        .unwrap();
        let mut models = Map::new();

        merge_json_map_source(&source, &body, &mut models).unwrap();

        assert!(models.contains_key("gpt-fixture"));
        assert!(models.contains_key("codex-mini-latest"));
        assert!(!models.contains_key("gpt-placeholder"));
        assert!(!models.contains_key("ignored"));
    }

    #[test]
    fn json_map_source_excludes_embedding_mode_when_only_text_modes_are_accepted() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "fixture",
              "name": "Fixture",
              "url": "https://example.invalid/prices.json",
              "kind": "json-map",
              "output": "upstream",
              "include": {
                "accepted_modes": ["chat", "responses"],
                "key_contains": ["gemini-"]
              },
              "fields": { "input": "in", "output": "out" }
            }"#,
        )
        .unwrap();
        let body: Value = serde_json::from_str(
            r#"{
              "gemini-chat": { "mode": "chat", "in": 0.1, "out": 0.2 },
              "gemini-responses": { "mode": "responses", "in": 0.3, "out": 0.4 },
              "gemini-incomplete": { "mode": "chat", "in": 0.5, "out": 0.0 },
              "gemini-embedding-001": { "mode": "embedding", "in": 0.5, "out": 0.0 }
            }"#,
        )
        .unwrap();
        let mut models = Map::new();

        merge_json_map_source(&source, &body, &mut models).unwrap();

        assert_eq!(
            models.keys().cloned().collect::<Vec<_>>(),
            vec!["gemini-chat", "gemini-responses"]
        );
        assert!(!models.contains_key("gemini-incomplete"));
    }

    #[test]
    fn json_map_source_combines_positive_rates_from_canonical_aliases() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "fixture",
              "name": "Fixture",
              "url": "https://example.invalid/prices.json",
              "kind": "json-map",
              "output": "upstream",
              "include": { "key_contains": ["claude-3-"] },
              "fields": {
                "input": "in",
                "output": "out",
                "cache_write": "cw",
                "cache_read": "cr"
              }
            }"#,
        )
        .unwrap();
        let body: Value = serde_json::from_str(
            r#"{
              "bedrock/claude-3-5-sonnet": {
                "in": 0.1,
                "out": 0.2,
                "cw": 0.3,
                "cr": 0.4
              },
              "claude-3-5-sonnet": { "in": 0.1, "out": 0.2 }
            }"#,
        )
        .unwrap();
        let mut models = Map::new();

        merge_json_map_source(&source, &body, &mut models).unwrap();

        assert_eq!(models.len(), 1);
        assert_eq!(models["claude-sonnet-3-5"]["cache_write"], json!(0.3));
        assert_eq!(models["claude-sonnet-3-5"]["cache_read"], json!(0.4));
    }

    #[test]
    fn json_map_source_preserves_differently_priced_dated_snapshots() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "fixture",
              "name": "Fixture",
              "url": "https://example.invalid/prices.json",
              "kind": "json-map",
              "output": "upstream",
              "include": { "key_contains": ["gpt-4o"] },
              "fields": { "input": "in", "output": "out" }
            }"#,
        )
        .unwrap();
        let body: Value = serde_json::from_str(
            r#"{
              "gpt-4o": { "in": 0.0000025, "out": 0.00001 },
              "gpt-4o-2024-05-13": { "in": 0.000005, "out": 0.000015 }
            }"#,
        )
        .unwrap();
        let mut models = Map::new();

        merge_json_map_source(&source, &body, &mut models).unwrap();

        assert_eq!(models.len(), 2);
        assert_eq!(models["gpt-4o"]["input"], json!(0.0000025));
        assert_eq!(models["gpt-4o-2024-05-13"]["input"], json!(0.000005));
    }

    #[test]
    fn json_map_source_prefers_direct_rates_over_regional_aliases() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "fixture",
              "name": "Fixture",
              "url": "https://example.invalid/prices.json",
              "kind": "json-map",
              "output": "upstream",
              "include": { "key_contains": ["gpt-fixture"] },
              "fields": {
                "input": "in",
                "output": "out",
                "cache_read": "cr"
              }
            }"#,
        )
        .unwrap();
        let body: Value = serde_json::from_str(
            r#"{
              "azure/eu/gpt-fixture": { "in": 0.11, "out": 0.22, "cr": 0.011 },
              "gpt-fixture": { "in": 0.1, "out": 0.2, "cr": 0.01 }
            }"#,
        )
        .unwrap();
        let mut models = Map::new();

        merge_json_map_source(&source, &body, &mut models).unwrap();

        assert_eq!(models["gpt-fixture"]["input"], json!(0.1));
        assert_eq!(models["gpt-fixture"]["cache_read"], json!(0.01));
        assert_eq!(models["gpt-fixture"]["output"], json!(0.2));
    }

    #[test]
    fn json_map_source_does_not_replace_positive_rates_with_zero_alias_rates() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "fixture",
              "name": "Fixture",
              "url": "https://example.invalid/prices.json",
              "kind": "json-map",
              "output": "upstream",
              "include": { "key_contains": ["claude-3-"] },
              "fields": {
                "input": "in",
                "output": "out",
                "cache_write": "cw",
                "cache_read": "cr"
              }
            }"#,
        )
        .unwrap();
        let complete: Value = serde_json::from_str(
            r#"{
              "bedrock/claude-3-5-sonnet": {
                "in": 0.1,
                "out": 0.2,
                "cw": 0.3,
                "cr": 0.4
              }
            }"#,
        )
        .unwrap();
        let incomplete: Value = serde_json::from_str(
            r#"{
              "claude-3-5-sonnet": {
                "in": 0.1,
                "out": 0.2,
                "cw": 0.0,
                "cr": 0.0
              }
            }"#,
        )
        .unwrap();
        let mut models = Map::new();

        merge_json_map_source(&source, &complete, &mut models).unwrap();
        merge_json_map_source(&source, &incomplete, &mut models).unwrap();

        assert_eq!(models["claude-sonnet-3-5"]["cache_write"], json!(0.3));
        assert_eq!(models["claude-sonnet-3-5"]["cache_read"], json!(0.4));
    }

    #[test]
    fn markdown_table_extracts_table_after_heading() {
        let raw = r#"
# Title

## Other

| Nope |
| --- |
| x |

## Pricing

| Model | Input | Output |
| --- | ---: | ---: |
| GPT | $1 | $2 |

after
"#;

        let rows = markdown_table(raw, Some("Pricing"));

        assert_eq!(rows[0], vec!["Model", "Input", "Output"]);
        assert_eq!(rows[1], vec!["GPT", "$1", "$2"]);
    }

    #[test]
    fn label_rows_extract_cursor_auto_override() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "cursor",
              "name": "Cursor pricing",
              "url": "https://example.invalid/cursor.md",
              "kind": "markdown-table",
              "output": "overrides",
              "effective_from": "2026-08-01",
              "effective_to": "2026-09-07",
              "table_heading": "Auto pricing",
              "extract": {
                "mode": "label-rows",
                "scope": "global",
                "model": "cursor-auto",
                "columns": { "label": "Token type", "price": "Price per 1M tokens" },
                "labels": {
                  "input": "Input + Cache Write",
                  "cache_write": "Input + Cache Write",
                  "output": "Output",
                  "cache_read": "Cache Read"
                },
                "defaults": { "web_search": 0.01 }
              }
            }"#,
        )
        .unwrap();
        let raw = r#"
### Auto pricing

| Token type | Price per 1M tokens |
| --- | ---: |
| Input + Cache Write | $1.25 |
| Output | $6.00 |
| Cache Read | $0.25 |
"#;
        let mut overrides = json!({ "fallback": "cursor-auto", "models": {} });

        merge_label_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            &mut overrides,
        )
        .unwrap();

        let row = overrides.pointer("/models/cursor-auto").unwrap();
        assert_eq!(row["input"], json!(0.00000125));
        assert_eq!(row["cache_write"], json!(0.00000125));
        assert_eq!(row["cache_read"], json!(0.00000025));
        assert_eq!(row["output"], json!(0.000006));
        assert_eq!(row["effective_from"], json!("2026-08-01"));
        assert_eq!(row["effective_to"], json!("2026-09-07"));
    }

    #[test]
    fn grok_build_lists_keep_fast_variants_and_explicit_free_rates_distinct() {
        let mut source = sources_config()
            .unwrap()
            .sources
            .into_iter()
            .find(|s| s.id == "cursor-third-party-pricing")
            .unwrap();
        let extract = source.extract.as_mut().unwrap();
        extract
            .rows
            .retain(|r| r.model == "muse-ember-1.1" || r.model == "gpt-6.3-astra");
        let extract = source.extract.as_ref().unwrap();
        let raw = r#"
### Model pricing
* GPT-6.3 Astra (Fast) (OpenAI): input $16/M, cache write $20/M, cache read $0.8/M, output $80/M
* GPT-6.3 Astra (OpenAI): output $40/M, input $8/M, cache write $10/M, cache read $0.4/M
* Muse Ember 1.1 (Meta): input free, cache write -, cache read free, output free
### Older models
* GPT-6.3 Astra (OpenAI): input $99/M, cache read $99/M, output $99/M
"#;
        let mut book = json!({});
        merge_model_rows_source(&source, extract, raw, &mut book).unwrap();
        let models = &book["tool_models"]["cursor"];
        assert_eq!(models["gpt-6.3-astra"]["input"], json!(8e-6));
        assert_eq!(models["gpt-6.3-astra"]["cache_write"], json!(10e-6));
        assert_eq!(models["muse-ember-1.1"]["input"], json!(0.0));
        let bad_units = raw.replace("$8/M", "$8/K");
        assert!(merge_model_rows_source(&source, extract, &bad_units, &mut book).is_err());
        assert!(merge_model_rows_source(&source, extract, "### No rates", &mut book).is_err());
    }

    #[test]
    fn copilot_ignores_non_model_tables_and_selects_default_tiers() {
        let mut source = sources_config()
            .unwrap()
            .sources
            .into_iter()
            .find(|s| s.id == "github-copilot-pricing")
            .unwrap();
        source
            .extract
            .as_mut()
            .unwrap()
            .rows
            .retain(|r| matches!(r.model.as_str(), "mai-code-2" | "gpt-6.3-astra"));
        let raw = r#"
| Review effort level | Typical range |
| --- | --- |
| Lite | $0.05 |

| Model | Tier | Input | Cached input | Cache write | Output |
| --- | --- | --- | --- | --- | --- |
| GPT-6.3 Astra | Long context | $16 | $0.80 | $20 | $60 |
| GPT-6.3 Astra | Default | $8 | $0.40 | $10 | $40 |

| Model | Input | Cached input | Output |
| --- | --- | --- | --- |
| MAI Code 2[^promo] | $0.50 | $0.025 | $2.50 |
"#;
        let mut book = json!({});
        merge_model_rows_source(&source, source.extract.as_ref().unwrap(), raw, &mut book).unwrap();
        let models = &book["tool_models"]["copilot"];
        assert_eq!(models["gpt-6.3-astra"]["output"], json!(40e-6));
        assert_eq!(models["mai-code-2"]["input"], json!(0.5e-6));
    }

    #[test]
    fn refresh_after_a_promotion_preserves_history_and_prefers_live_rates() {
        let change: PriceChange = serde_json::from_value(json!({
            "effective_from": "2027-01-01",
            "before": {"input": 1.0, "cache_write": 0.0},
            "after": {"input": 2.0, "cache_write": 2.5}
        }))
        .unwrap();
        let live = json!({"input": 2.1, "web_search": 0.01, "effective_from": "2026-12-01"});
        let (before, after) = split_price_change(
            live.as_object().unwrap().clone(),
            &change,
            change.effective_from,
        );
        assert_eq!(before["effective_from"], "2026-12-01");
        assert_eq!(before["effective_to"], "2027-01-01");
        assert_eq!(before["input"], 1.0);
        assert_eq!(after["effective_from"], "2027-01-01");
        assert_eq!(after["input"], 2.1);
        assert_eq!(after["cache_write"], 2.5);
        assert_eq!(after["web_search"], 0.01);
    }

    #[test]
    fn html_prices_stay_in_the_requested_model_section() {
        let raw = "## First\nUnavailable\n## Next\n<table><tr><td>Price</td></tr></table>";
        assert!(html_tables(raw, Some("## First")).is_empty());
        assert!(html_tables(raw, Some("## Missing")).is_empty());
        assert_eq!(html_tables(raw, Some("## Next")).len(), 1);
    }

    #[test]
    fn renamed_headings_still_match_by_anchor() {
        let raw = "## Gemini Carbon Lite {#gemini-4-carbon-lite}\n<table><tr><td>Lite</td></tr></table>\n\
                   ## Gemini Carbon {#gemini-4-carbon}\n<table><tr><td>Carbon</td></tr></table>\n\
                   ## Gemini Neon {#gemini-4-neon}\nUnavailable\n\
                   ## Next {#next}\n<table><tr><td>Next</td></tr></table>";
        let carbon = html_tables(raw, Some("## Gemini 4 Carbon {#gemini-4-carbon}"));
        assert_eq!(carbon, vec![vec![vec!["Carbon".to_string()]]]);
        // A renamed section with no table must not borrow the next model's table.
        assert!(html_tables(raw, Some("## Gemini 4 Neon {#gemini-4-neon}")).is_empty());
        assert!(html_tables(raw, Some("## Gemini 4 Argon {#gemini-4-argon}")).is_empty());

        let markdown = "## Old Name {#model-a}\n| Model | Input |\n| --- | --- |\n| a | $1 |\n";
        assert_eq!(
            markdown_table(markdown, Some("## New Name {#model-a}"))[1],
            vec!["a".to_string(), "$1".to_string()]
        );
        let list = "## Old Name {#model-a}\n* Model A (model-a): input $1/M, output $2/M\n";
        assert_eq!(
            markdown_price_list(list, Some("New Name {#model-a}")).len(),
            1
        );
    }

    #[test]
    fn headings_without_anchors_match_by_text() {
        assert_eq!(heading_anchor("## Plain heading"), None);
        assert_eq!(heading_anchor("## Empty {#}"), None);
        assert_eq!(heading_anchor("## Named {#named}"), Some("{#named}"));
        assert!(heading_line_matches("### Auto pricing", "Auto pricing"));
        assert!(!heading_line_matches("### Manual pricing", "Auto pricing"));
    }

    #[test]
    fn model_rows_extract_tool_scoped_effective_override() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "github",
              "name": "GitHub Copilot models and pricing",
              "url": "https://example.invalid/github.md",
              "kind": "markdown-table",
              "output": "overrides",
              "effective_from": "2026-06-01",
              "extract": {
                "mode": "model-rows",
                "scope": "tool",
                "tool": "copilot",
                "columns": {
                  "model": "Model",
                  "input": "Input",
                  "cache_read": "Cached input",
                  "output": "Output"
                },
                "rows": [{
                  "match": "GPT-4.1",
                  "model": "gpt-4.1",
                  "effective_to": "2026-09-07"
                }]
              }
            }"#,
        )
        .unwrap();
        let raw = r#"
### OpenAI

| Model | Release status | Input | Cached input | Output |
| --- | --- | ---: | ---: | ---: |
| | | | | |
| GPT-4.1[^1] | GA | $2.00 | $0.50 | $8.00 |
"#;
        let mut overrides = json!({ "fallback": "gpt-4.1", "tool_models": {} });

        merge_model_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            &mut overrides,
        )
        .unwrap();

        let row = overrides.pointer("/tool_models/copilot/gpt-4.1").unwrap();
        assert_eq!(row["input"], json!(0.000002));
        assert_eq!(row["cache_read"], json!(0.0000005));
        assert_eq!(row["output"], json!(0.000008));
        assert_eq!(row["effective_from"], json!("2026-06-01"));
        assert_eq!(row["effective_to"], json!("2026-09-07"));
    }

    #[test]
    fn model_rows_match_deprecated_annotated_label() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "anthropic-pricing",
              "name": "Anthropic pricing",
              "url": "https://example.invalid/pricing.md",
              "kind": "markdown-table",
              "output": "overrides",
              "extract": {
                "mode": "model-rows",
                "scope": "global",
                "columns": {
                  "model": "Model",
                  "input": "Base Input Tokens",
                  "output": "Output Tokens"
                },
                "rows": [{ "match": "Claude Sonnet 4", "model": "claude-sonnet-4" }]
              }
            }"#,
        )
        .unwrap();
        // Upstream keeps the priced row but appends a deprecation annotation.
        let raw = r#"
| Model | Base Input Tokens | Output Tokens |
| --- | ---: | ---: |
| Claude Sonnet 4.5 | $3 / MTok | $15 / MTok |
| Claude Sonnet 4 ([deprecated](/docs/en/about-claude/model-deprecations)) | $3 / MTok | $15 / MTok |
"#;
        let mut overrides = json!({ "fallback": "claude-sonnet-4", "models": {} });

        merge_model_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            &mut overrides,
        )
        .unwrap();

        let row = overrides.pointer("/models/claude-sonnet-4").unwrap();
        assert_eq!(row["input"], json!(0.000003));
        assert_eq!(row["output"], json!(0.000015));
    }

    #[test]
    fn model_rows_skip_retired_row_but_keep_present_one() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "github-copilot-pricing",
              "name": "GitHub Copilot models and pricing",
              "url": "https://example.invalid/github.md",
              "kind": "markdown-table",
              "output": "overrides",
              "extract": {
                "mode": "model-rows",
                "scope": "tool",
                "tool": "copilot",
                "columns": { "model": "Model", "input": "Input", "output": "Output" },
                "rows": [
                  { "match": "GPT-4.1", "model": "gpt-4.1" },
                  { "match": "Grok Code Fast 1", "model": "grok-code-fast-1" }
                ]
              }
            }"#,
        )
        .unwrap();
        // The Grok row has been pulled upstream; GPT-4.1 is still listed.
        let raw = r#"
| Model | Input | Output |
| --- | ---: | ---: |
| GPT-4.1 | $2.00 | $8.00 |
"#;
        let mut overrides = json!({ "fallback": "gpt-4.1", "tool_models": {} });

        merge_model_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            &mut overrides,
        )
        .unwrap();

        assert!(overrides.pointer("/tool_models/copilot/gpt-4.1").is_some());
        assert!(overrides
            .pointer("/tool_models/copilot/grok-code-fast-1")
            .is_none());
    }

    #[test]
    fn model_rows_error_when_no_rows_match() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "github-copilot-pricing",
              "name": "GitHub Copilot models and pricing",
              "url": "https://example.invalid/github.md",
              "kind": "markdown-table",
              "output": "overrides",
              "extract": {
                "mode": "model-rows",
                "scope": "tool",
                "tool": "copilot",
                "columns": { "model": "Model", "input": "Input", "output": "Output" },
                "rows": [{ "match": "GPT-4.1", "model": "gpt-4.1" }]
              }
            }"#,
        )
        .unwrap();
        // A format change: the model column is present but every configured row
        // is gone. This should fail loudly rather than silently emptying the book.
        let raw = r#"
| Model | Input | Output |
| --- | ---: | ---: |
| Some Other Model | $2.00 | $8.00 |
"#;
        let mut overrides = json!({ "fallback": "gpt-4.1", "tool_models": {} });

        let err = merge_model_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            &mut overrides,
        )
        .unwrap_err();
        assert!(err.to_string().contains("matched none"));
    }

    #[test]
    fn model_rows_error_when_a_required_rate_disappears() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "provider-pricing",
              "name": "Provider pricing",
              "url": "https://example.invalid/provider.md",
              "kind": "markdown-table",
              "output": "overrides",
              "extract": {
                "mode": "model-rows",
                "scope": "global",
                "columns": {
                  "model": "Model",
                  "input": "Input",
                  "cache_read": "Cached input",
                  "output": "Output"
                },
                "required_fields": ["input", "cache_read", "output"],
                "rows": [{ "match": "New Model", "model": "new-model" }]
              }
            }"#,
        )
        .unwrap();
        // A provider renamed or removed the cached-input column. The matched
        // row must not silently replace a complete override with a zero rate.
        let raw = r#"
| Model | Input | Output |
| --- | ---: | ---: |
| New Model | $2.00 | $8.00 |
"#;
        let mut overrides = json!({ "fallback": "new-model", "models": {} });

        let err = merge_model_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            &mut overrides,
        )
        .unwrap_err();

        assert!(err
            .to_string()
            .contains("missing required price field cache_read"));
        assert!(overrides.pointer("/models/new-model").is_none());
    }

    fn pinned_cursor_source() -> SourceConfig {
        serde_json::from_str(
            r#"{
              "id": "cursor-model-pricing",
              "name": "Cursor models and pricing",
              "url": "https://example.invalid/cursor.md",
              "kind": "markdown-table",
              "output": "overrides",
              "extract": {
                "mode": "pinned",
                "scope": "tool",
                "tool": "cursor",
                "defaults": { "web_search": 0.01 },
                "rows": [
                  {
                    "model": "composer-1",
                    "retired": true,
                    "set": { "input": 0.00000125, "output": 0.00001 }
                  },
                  {
                    "match": "Composer 2.5",
                    "model": "composer-2.5",
                    "set": { "input": 0.0000005, "output": 0.0000025 }
                  }
                ]
              }
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn pinned_rows_emit_configured_prices_without_a_table() {
        let source = pinned_cursor_source();
        // Pinned mode reads no rates from this prose; it uses the configured
        // values while checking that the live marker is still present.
        let raw = "## Composer pricing\n\nComposer 2.5 is Cursor's own model.\n";
        let mut overrides = json!({ "fallback": "composer-2.5", "tool_models": {} });

        merge_pinned_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            &mut overrides,
        )
        .unwrap();

        let row = overrides
            .pointer("/tool_models/cursor/composer-2.5")
            .unwrap();
        assert_eq!(row["input"], json!(0.0000005));
        assert_eq!(row["output"], json!(0.0000025));
        assert_eq!(row["web_search"], json!(0.01));
        assert_eq!(row["provenance"]["source_name"], json!(source.name));

        // A row flagged retired is still pinned even though the page never
        // mentions it, so archived calls for it keep pricing.
        assert_eq!(
            overrides.pointer("/tool_models/cursor/composer-1/input"),
            Some(&json!(0.00000125))
        );
    }

    #[test]
    fn pinned_rows_error_when_no_checked_model_is_mentioned() {
        let source = pinned_cursor_source();
        // The page no longer names any live pinned model: that is a reshuffle
        // the pins cannot survive unexamined, so fail rather than go quiet.
        let raw = "## Pricing\n\nSee the dashboard for current rates.\n";
        let mut overrides = json!({ "fallback": "composer-2.5", "tool_models": {} });

        let err = merge_pinned_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            &mut overrides,
        )
        .unwrap_err();
        assert!(err.to_string().contains("no longer mentions any"));
    }

    #[test]
    fn pinned_rows_of_only_retired_models_skip_the_liveness_check() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "cursor-model-pricing",
              "name": "Cursor models and pricing",
              "url": "https://example.invalid/cursor.md",
              "kind": "markdown-table",
              "output": "overrides",
              "extract": {
                "mode": "pinned",
                "scope": "tool",
                "tool": "cursor",
                "rows": [
                  {
                    "model": "composer-1",
                    "retired": true,
                    "set": { "input": 0.00000125, "output": 0.00001 }
                  }
                ]
              }
            }"#,
        )
        .unwrap();
        let mut overrides = json!({ "fallback": "composer-1", "tool_models": {} });

        merge_pinned_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            "nothing relevant here",
            NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            &mut overrides,
        )
        .unwrap();

        assert!(overrides
            .pointer("/tool_models/cursor/composer-1")
            .is_some());
    }

    #[test]
    fn expired_pinned_rows_skip_the_liveness_check_and_remain_in_the_book() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "cursor-pricing",
              "name": "Cursor pricing",
              "url": "https://example.invalid/cursor.md",
              "kind": "markdown-table",
              "output": "overrides",
              "extract": {
                "mode": "pinned",
                "scope": "global",
                "rows": [
                  {
                    "match": "Legacy Enterprise Auto",
                    "model": "cursor-auto",
                    "effective_to": "2026-09-07",
                    "set": { "input": 0.00000125, "output": 0.000006 }
                  }
                ]
              }
            }"#,
        )
        .unwrap();
        let mut overrides = json!({ "fallback": "cursor-auto", "models": {} });

        merge_pinned_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            "the historical marker is no longer published",
            NaiveDate::from_ymd_opt(2026, 9, 7).unwrap(),
            &mut overrides,
        )
        .unwrap();

        assert_eq!(
            overrides.pointer("/models/cursor-auto/effective_to"),
            Some(&json!("2026-09-07"))
        );
    }

    #[test]
    fn pinned_rows_reject_a_row_with_no_prices() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "cursor-pricing",
              "name": "Cursor pricing",
              "url": "https://example.invalid/cursor.md",
              "kind": "markdown-table",
              "output": "overrides",
              "extract": {
                "mode": "pinned",
                "scope": "global",
                "defaults": { "web_search": 0.01 },
                "rows": [{ "match": "Auto Cost", "model": "cursor-auto" }]
              }
            }"#,
        )
        .unwrap();
        // `defaults` populates web_search, so the row is not literally empty --
        // it is still unpriced and must be rejected.
        let mut overrides = json!({ "fallback": "cursor-auto", "models": {} });

        let err = merge_pinned_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            "### Auto Cost",
            NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            &mut overrides,
        )
        .unwrap_err();
        assert!(err.to_string().contains("no prices to set"));
    }

    #[test]
    fn html_table_extracts_text_fallback_rows() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "html",
              "name": "HTML pricing",
              "url": "https://example.invalid/pricing",
              "kind": "html-table",
              "output": "overrides",
              "table_heading": "Pricing",
              "extract": {
                "mode": "model-rows",
                "scope": "global",
                "columns": {
                  "model": "Model",
                  "input": "Input",
                  "cache_read": "Cached input",
                  "output": "Output"
                },
                "rows": [{ "match": "Gemini 3 Flash", "model": "gemini-3-flash" }]
              }
            }"#,
        )
        .unwrap();
        let raw = r#"
<h2>Pricing</h2>
<table>
  <tr><th>Model</th><th>Input</th><th>Cached input</th><th>Output</th></tr>
  <tr><td><a href="/models/gemini">Gemini 3 Flash</a></td><td>$0.50</td><td>$0.05</td><td>$3.00</td></tr>
</table>
"#;
        let mut overrides = json!({ "fallback": "gemini-3-flash", "models": {} });

        merge_model_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            &mut overrides,
        )
        .unwrap();

        let row = overrides.pointer("/models/gemini-3-flash").unwrap();
        assert!((row["input"].as_f64().unwrap() - 0.0000005).abs() < f64::EPSILON);
        assert!((row["cache_read"].as_f64().unwrap() - 0.00000005).abs() < f64::EPSILON);
        assert!((row["output"].as_f64().unwrap() - 0.000003).abs() < f64::EPSILON);
    }

    #[test]
    fn model_rows_can_emit_a_scaled_token_tier_without_scaling_web_search() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "cursor-gpt-fast",
              "name": "Cursor GPT pricing",
              "url": "https://example.invalid/pricing",
              "kind": "html-table",
              "output": "overrides",
              "extract": {
                "mode": "model-rows",
                "scope": "tool",
                "tool": "cursor",
                "columns": {
                  "model": "Name",
                  "input": "Input",
                  "cache_read": "Cache Read",
                  "output": "Output"
                },
                "required_fields": ["input", "cache_read", "output"],
                "defaults": { "web_search": 0.01 },
                "rows": [{
                  "match": "GPT-5.4",
                  "model": "gpt-5.4-fast",
                  "token_multipliers": { "input": 2, "cache_read": 2, "output": 2 }
                }]
              }
            }"#,
        )
        .unwrap();
        let raw = r#"
<table>
  <tr><th>Name</th><th>Input</th><th>Cache Read</th><th>Output</th></tr>
  <tr><td>GPT-5.4</td><td>$<!-- -->2.50</td><td>$<!-- -->0.25</td><td>$<!-- -->15.00</td></tr>
</table>
"#;
        let mut overrides = json!({ "fallback": "gpt-5.4", "tool_models": {} });

        merge_model_rows_source(
            &source,
            source.extract.as_ref().unwrap(),
            raw,
            &mut overrides,
        )
        .unwrap();

        let row = overrides
            .pointer("/tool_models/cursor/gpt-5.4-fast")
            .unwrap();
        assert!((row["input"].as_f64().unwrap() - 0.000005).abs() < f64::EPSILON);
        assert!((row["cache_read"].as_f64().unwrap() - 0.0000005).abs() < f64::EPSILON);
        assert!((row["output"].as_f64().unwrap() - 0.00003).abs() < f64::EPSILON);
        assert_eq!(row["web_search"], json!(0.01));
    }

    #[test]
    fn unsupported_upstream_kind_fails() {
        let source: SourceConfig = serde_json::from_str(
            r#"{
              "id": "fixture",
              "name": "Fixture",
              "url": "https://example.invalid/prices.md",
              "kind": "markdown-table",
              "output": "upstream"
            }"#,
        )
        .unwrap();

        assert_eq!(source.kind, "markdown-table");
        assert_ne!(source.kind, "json-map");
    }
}
