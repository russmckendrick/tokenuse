use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike, Utc};
use color_eyre::Result;

use crate::app::{ModelFilter, Period, ProjectFilter, SortMode, Tool};
use crate::copy::copy;
use crate::currency::CurrencyFormatter;
use crate::data::{
    ActivityMetric, AnalyticsData, CountMetric, DailyMetric, DashboardData, LimitMetric,
    LimitsData, ModelCatalogEntry, ModelIndex, ModelMetric, ModelPageDetail, ModelPricingInfo,
    ModelToolBreakdown, PlanValueMetric, ProjectIndex, ProjectIndexRow, ProjectMetric,
    ProjectOption, ProjectSpend, ProjectToolMetric, ProjectToolSplit, RecentModelMetric,
    RecentUsageMetric, SessionDetail, SessionDetailView, SessionIndex, SessionIndexRow,
    SessionMetric, SessionOption, ShareMetric, StackSegment, StackedDayMetric, Summary,
    TokenComposition, ToolLimitSection,
};
use crate::pricing;
use crate::tools::{self, LimitSnapshot, LimitWindow, ParsedCall};

/// Tool ids and display labels for the Usage-page limit sections, in fixed
/// display order. Shared with the desktop plan-price settings so price
/// configuration lists exactly the tools that grow a Usage console.
pub static LIMIT_SECTION_TOOLS: std::sync::LazyLock<[(&str, &str); 6]> =
    std::sync::LazyLock::new(|| {
        [
            ("codex", Tool::Codex.label()),
            ("claude-code", Tool::ClaudeCode.label()),
            ("cursor", Tool::Cursor.label()),
            ("copilot", Tool::Copilot.label()),
            ("gemini", Tool::Gemini.label()),
            (
                crate::tools::muse_code::config::TOOL_ID,
                Tool::MuseCode.label(),
            ),
        ]
    });

#[cfg(test)]
use super::projects::path_to_project_string;
use super::projects::{
    format_tool_mix, project_identity, project_label, project_label_lookup, raw_project_display,
    tool_short_label,
};

#[derive(Clone)]
pub struct Ingested {
    pub calls: Vec<ParsedCall>,
    pub limits: Vec<LimitSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ProjectInventoryRow {
    /// Normalized project identity, the key the project drill-down routes on.
    pub identity: String,
    pub project: String,
    pub tool: &'static str,
    pub raw_project: String,
    pub calls: u64,
    pub sessions: u64,
    pub cost: String,
}

pub fn load() -> Result<Ingested> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut calls: Vec<ParsedCall> = Vec::new();
    let mut limits: Vec<LimitSnapshot> = Vec::new();

    for tool in tools::registry() {
        let sources = match tool.discover() {
            Ok(s) => s,
            Err(_) => continue,
        };
        for source in sources {
            if let Ok(mut more) = tool.parse(&source, &mut seen) {
                calls.append(&mut more);
            }
            if let Ok(mut more) = tool.parse_limits(&source) {
                limits.append(&mut more);
            }
        }
    }

    // The raw path bypasses the archive, which normally consumes the
    // transcript capture; drop it here so the resident dataset stays
    // text-free like an archive load.
    for call in &mut calls {
        call.transcript_user = None;
        call.transcript_assistant = None;
    }

    Ok(Ingested { calls, limits })
}

/// Raw numeric totals for one period — the scriptable-CLI counterpart of the
/// display-formatted dashboard summary.
#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct PeriodTotals {
    pub cost_usd: f64,
    pub calls: u64,
    pub sessions: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
}

impl Ingested {
    pub fn period_totals(&self, period: Period) -> PeriodTotals {
        let now = Local::now();
        let calls: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| in_period(c, period, now))
            .collect();
        totals_for(&calls)
    }

    /// Per-tool totals for one period, sorted by cost. Labels are the short
    /// display labels the dashboard uses.
    pub fn tool_totals(&self, period: Period) -> Vec<(&'static str, PeriodTotals)> {
        let now = Local::now();
        let mut by_tool: std::collections::BTreeMap<&'static str, Vec<&ParsedCall>> =
            std::collections::BTreeMap::new();
        for call in self.calls.iter().filter(|c| in_period(c, period, now)) {
            by_tool
                .entry(super::projects::tool_short_label(call.tool))
                .or_default()
                .push(call);
        }
        let mut rows: Vec<(&'static str, PeriodTotals)> = by_tool
            .into_iter()
            .map(|(label, calls)| (label, totals_for(&calls)))
            .collect();
        rows.sort_by(|a, b| {
            b.1.cost_usd
                .partial_cmp(&a.1.cost_usd)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(b.0))
        });
        rows
    }

    pub fn dashboard(
        &self,
        period: Period,
        tool: Tool,
        project_filter: &ProjectFilter,
        model_filter: &ModelFilter,
        sort: SortMode,
        currency: &CurrencyFormatter,
    ) -> DashboardData {
        let now = Local::now();
        let filtered: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| {
                matches_tool(c, tool)
                    && matches_project(c, project_filter)
                    && matches_model(c, model_filter)
                    && in_period(c, period, now)
            })
            .collect();
        build_dashboard(&filtered, period, now, sort, currency)
    }

    pub fn project_options(
        &self,
        period: Period,
        tool: Tool,
        sort: SortMode,
        currency: &CurrencyFormatter,
    ) -> Vec<ProjectOption> {
        let now = Local::now();
        let filtered: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| matches_tool(c, tool) && in_period(c, period, now))
            .collect();
        build_project_options(&filtered, sort, currency)
    }

    pub fn limits(
        &self,
        tool: Tool,
        sort: SortMode,
        currency: &CurrencyFormatter,
        plan_prices: &BTreeMap<String, f64>,
    ) -> LimitsData {
        self.limits_at(tool, sort, currency, plan_prices, chrono::Utc::now())
    }

    /// Unified model catalog for a period: every call folds into its
    /// canonical model row with a per-tool cost/call split.
    pub fn model_catalog(
        &self,
        period: Period,
        currency: &CurrencyFormatter,
    ) -> Vec<ModelCatalogEntry> {
        self.model_index(period, currency).rows
    }

    pub fn model_index(&self, period: Period, currency: &CurrencyFormatter) -> ModelIndex {
        let now = Local::now();
        let filtered: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| in_period(c, period, now))
            .collect();
        build_model_catalog(&filtered, currency, period, now)
    }

    /// Model-page extras for one canonical model: token composition and
    /// effective pricing. `None` when the model has no calls in the period.
    pub fn model_detail(
        &self,
        period: Period,
        canonical_id: &str,
        currency: &CurrencyFormatter,
    ) -> Option<ModelPageDetail> {
        let filter = ModelFilter::Selected {
            canonical_id: canonical_id.to_string(),
            label: String::new(),
        };
        let now = Local::now();
        let filtered: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| matches_model(c, &filter) && in_period(c, period, now))
            .collect();
        if filtered.is_empty() {
            return None;
        }
        Some(build_model_detail(&filtered, currency))
    }

    /// Time-explorer aggregates: per-day per-tool stacks, an hour-by-weekday
    /// activity heat grid, and cost shares by provider and tool.
    pub fn analytics(
        &self,
        period: Period,
        tool: Tool,
        project_filter: &ProjectFilter,
        currency: &CurrencyFormatter,
    ) -> AnalyticsData {
        let now = Local::now();
        let filtered: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| {
                matches_tool(c, tool)
                    && matches_project(c, project_filter)
                    && in_period(c, period, now)
            })
            .collect();
        build_analytics(&filtered, currency, period, now)
    }

    pub(crate) fn project_metrics(
        &self,
        period: Period,
        project: &ProjectFilter,
    ) -> (
        crate::data::OutputSummary,
        Option<crate::data::CoachProjectActivity>,
    ) {
        let now = Local::now();
        let mut calls: Vec<_> = self
            .calls
            .iter()
            .filter(|c| {
                crate::coach::is_coached(c)
                    && matches_project(c, project)
                    && in_period(c, period, now)
            })
            .collect();
        calls.sort_by_key(|c| c.timestamp);
        let ctx = crate::coach::CoachContext::new(&calls);
        let (output, projects) = crate::coach::project_metrics(&calls, &ctx, period, now);
        (output, projects.into_iter().next())
    }

    pub fn coach(
        &self,
        period: Period,
        tool: Tool,
        project_filter: &ProjectFilter,
        ignored_prompts: &std::collections::BTreeSet<String>,
    ) -> crate::data::CoachData {
        let now = Local::now();
        // The activity calendar needs calls beyond the period filter: its
        // window is a trailing context (~9 weeks for scoped periods, the
        // full year for All Time) with out-of-period days flagged, so the
        // grid is built from the unscoped set and windowed in coach_data.
        let mut calendar: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| matches_tool(c, tool) && matches_project(c, project_filter))
            .collect();
        calendar.sort_by_key(|c| c.timestamp);
        let filtered: Vec<&ParsedCall> = calendar
            .iter()
            .copied()
            .filter(|c| in_period(c, period, now))
            .collect();
        // Advisory setup findings scan the local config files of recently
        // active project roots (live data only; sample mode never gets here).
        let scan = crate::coach::setup::scan(&active_project_roots(&calendar));
        crate::coach::coach_data(
            &filtered,
            &calendar,
            period,
            now,
            Some(&scan),
            ignored_prompts,
        )
    }

    pub fn coach_timeline(
        &self,
        day: chrono::NaiveDate,
        tool: Tool,
        project_filter: &ProjectFilter,
        currency: &CurrencyFormatter,
    ) -> Option<crate::data::CoachTimelineDay> {
        let mut filtered: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| matches_tool(c, tool) && matches_project(c, project_filter))
            .collect();
        filtered.sort_by_key(|c| c.timestamp);
        crate::coach::coach_timeline(&filtered, day, currency)
    }

    pub fn limits_at(
        &self,
        tool: Tool,
        sort: SortMode,
        currency: &CurrencyFormatter,
        plan_prices: &BTreeMap<String, f64>,
        now: DateTime<Utc>,
    ) -> LimitsData {
        build_limits_data(
            &self.limits,
            &self.calls,
            tool,
            sort,
            currency,
            plan_prices,
            now,
        )
    }

    pub fn session_options(
        &self,
        period: Period,
        tool: Tool,
        project_filter: &ProjectFilter,
        model_filter: &ModelFilter,
        sort: SortMode,
        currency: &CurrencyFormatter,
    ) -> Vec<SessionOption> {
        let filtered = self.session_calls(period, tool, project_filter, model_filter, Local::now());
        build_session_rows(&filtered, sort, currency, |_: &mut (), _| {})
            .map(|(session, _, ())| session)
            .collect()
    }

    fn session_calls(
        &self,
        period: Period,
        tool: Tool,
        project_filter: &ProjectFilter,
        model_filter: &ModelFilter,
        now: DateTime<Local>,
    ) -> Vec<&ParsedCall> {
        self.calls
            .iter()
            .filter(|c| {
                matches_tool(c, tool)
                    && matches_project(c, project_filter)
                    && matches_model(c, model_filter)
                    && in_period(c, period, now)
            })
            .collect()
    }

    pub fn session_index(
        &self,
        period: Period,
        tool: Tool,
        project_filter: &ProjectFilter,
        model_filter: &ModelFilter,
        sort: SortMode,
        currency: &CurrencyFormatter,
    ) -> SessionIndex {
        use crate::graph::flow::{bucket, buckets};
        #[derive(Default)]
        struct Profile {
            history: Vec<f64>,
            times: Vec<i64>,
            models: HashMap<usize, u64>,
        }

        let now = Local::now();
        let calls = self.session_calls(period, tool, project_filter, model_filter, now);
        let (rate, prefix, decimals) = currency.display_units();
        let buckets = buckets(period, now, &calls);
        let mut names = Vec::new();
        let mut resolved = HashMap::new();
        let mut canonical = HashMap::new();
        let rows = build_session_rows(&calls, sort, currency, |p: &mut Profile, call| {
            let model = *resolved
                .entry((call.tool, call.model.as_str()))
                .or_insert_with(|| {
                    let identity = crate::models::resolve(call.tool, &call.model);
                    *canonical.entry(identity.canonical_id).or_insert_with(|| {
                        names.push(identity.display);
                        names.len() - 1
                    })
                });
            *p.models.entry(model).or_default() += 1;
            p.history.resize(buckets.len(), 0.0);
            if let Some(ts) = call.timestamp {
                p.times.push(ts.timestamp_millis());
                if let Some(i) = bucket(ts.with_timezone(&Local), period, now, buckets.len()) {
                    p.history[i] += call.cost_usd * rate;
                }
            }
        });
        let rows = rows
            .map(|(session, cost, profile)| {
                let first = profile.times.iter().copied().min();
                let last = profile.times.iter().copied().max();
                // These bins span one session, independently of the period-wide
                // spend axis. A single instant has no interpolatable time span.
                let mut activity = vec![];
                if let (Some(start), Some(end)) = (first, last) {
                    if start == end {
                        activity.push(profile.times.len() as u64);
                    } else {
                        const BINS: usize = 24;
                        activity.resize(BINS, 0);
                        for t in profile.times {
                            let i = (t - start) * BINS as i64 / (end - start);
                            activity[(i as usize).min(BINS - 1)] += 1;
                        }
                    }
                }
                let mut models: Vec<_> = profile
                    .models
                    .into_iter()
                    .map(|(i, n)| (names[i].clone(), n))
                    .collect();
                models.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                SessionIndexRow {
                    session,
                    spend: cost * rate,
                    history: profile.history,
                    first,
                    last,
                    activity,
                    models,
                }
            })
            .collect();
        SessionIndex {
            rows,
            buckets,
            prefix,
            decimals,
        }
    }

    pub fn session_detail(
        &self,
        key: &str,
        sort: SortMode,
        currency: &CurrencyFormatter,
    ) -> Option<SessionDetailView> {
        let (tool, session_id) = key.split_once(':')?;
        if session_id.is_empty() {
            return None;
        }
        let matching: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| c.tool == tool && c.session_id == session_id)
            .collect();
        if matching.is_empty() {
            return None;
        }
        Some(build_session_detail(key, &matching, sort, currency))
    }

    pub fn is_empty(&self) -> bool {
        self.calls.is_empty() && self.limits.is_empty()
    }

    pub fn project_inventory(&self) -> Vec<ProjectInventoryRow> {
        #[derive(Default)]
        struct Acc {
            calls: u64,
            cost: f64,
            sessions: HashSet<String>,
        }

        let labels = project_label_lookup(self.calls.iter().map(|call| &call.project));
        let mut by_project: BTreeMap<(String, &'static str, String), Acc> = BTreeMap::new();

        for call in &self.calls {
            let key = (
                project_identity(&call.project),
                call.tool,
                raw_project_display(&call.project),
            );
            let entry = by_project.entry(key).or_default();
            entry.calls += 1;
            entry.cost += call.cost_usd;
            if let Some(key) = session_key(call) {
                entry.sessions.insert(key);
            }
        }

        by_project
            .into_iter()
            .map(|((project, tool, raw_project), acc)| {
                let label = project_label(&labels, &project);
                let currency = CurrencyFormatter::usd();
                ProjectInventoryRow {
                    identity: project,
                    project: label,
                    tool: tool_short_label(tool),
                    raw_project,
                    calls: acc.calls,
                    sessions: acc.sessions.len() as u64,
                    cost: currency.format_money(acc.cost),
                }
            })
            .collect()
    }

    /// Per-tool split of one project's activity, with numeric magnitudes for
    /// chart proportions. Sorted by spend, descending.
    pub fn project_tool_split(
        &self,
        period: Period,
        project_filter: &ProjectFilter,
        currency: &CurrencyFormatter,
    ) -> Vec<ProjectToolSplit> {
        #[derive(Default)]
        struct Acc {
            cost: f64,
            calls: u64,
            sessions: HashSet<String>,
        }

        let now = Local::now();
        let mut by_tool: HashMap<&'static str, Acc> = HashMap::new();
        for c in self
            .calls
            .iter()
            .filter(|c| matches_project(c, project_filter) && in_period(c, period, now))
        {
            let entry = by_tool.entry(c.tool).or_default();
            entry.cost += c.cost_usd;
            entry.calls += 1;
            if let Some(key) = session_key(c) {
                entry.sessions.insert(key);
            }
        }

        let mut rows: Vec<(&'static str, Acc)> = by_tool.into_iter().collect();
        rows.sort_by(|a, b| b.1.cost.total_cmp(&a.1.cost).then_with(|| a.0.cmp(b.0)));

        rows.into_iter()
            .map(|(tool, acc)| {
                let sessions = acc.sessions.len() as u64;
                let avg_value = acc.cost / sessions.max(1) as f64;
                ProjectToolSplit {
                    key: tool,
                    label: tool_short_label(tool),
                    cost: currency.format_money(acc.cost),
                    avg_per_session: currency.format_money(avg_value),
                    calls: acc.calls,
                    sessions,
                    cost_value: acc.cost,
                    avg_value,
                }
            })
            .collect()
    }

    /// Full Projects index: every project in scope, uncapped, with the
    /// normalized identity retained for the per-project drill-down route.
    pub fn project_index(
        &self,
        period: Period,
        tool: Tool,
        project_filter: &ProjectFilter,
        sort: SortMode,
        currency: &CurrencyFormatter,
    ) -> ProjectIndex {
        use crate::graph::flow::{bucket, buckets};
        #[derive(Default)]
        struct Acc {
            cost: f64,
            calls: u64,
            sessions: HashSet<usize>,
            tools: HashMap<&'static str, f64>,
            last: Option<NaiveDate>,
            stats: SortStats,
            history: Vec<f64>,
        }

        let (rate, prefix, decimals) = currency.display_units();
        let now = Local::now();
        let filtered: Vec<&ParsedCall> = self
            .calls
            .iter()
            .filter(|c| {
                matches_tool(c, tool)
                    && matches_project(c, project_filter)
                    && in_period(c, period, now)
            })
            .collect();
        let buckets = buckets(period, now, &filtered);
        let mut by_project: HashMap<String, Acc> = HashMap::new();
        // The same session can span several project roots. Assign it an
        // index within this reply so local searches can count it once,
        // without sending any session keys to the project list.
        let mut session_indices = HashMap::new();
        for c in filtered {
            let entry = by_project
                .entry(project_identity(&c.project))
                .or_insert_with(|| Acc {
                    history: vec![0.0; buckets.len()],
                    ..Acc::default()
                });
            entry.cost += c.cost_usd;
            entry.calls += 1;
            entry.stats.add_call(c);
            if !c.session_id.is_empty() {
                let next = session_indices.len();
                let index = session_indices
                    .entry((c.tool, c.session_id.as_str()))
                    .or_insert(next);
                entry.sessions.insert(*index);
            }
            *entry.tools.entry(c.tool).or_default() += c.cost_usd;
            if let Some(ts) = c.timestamp {
                let local = ts.with_timezone(&Local);
                let d = local.date_naive();
                entry.last = Some(entry.last.map(|prev| prev.max(d)).unwrap_or(d));
                if let Some(index) = bucket(local, period, now, buckets.len()) {
                    entry.history[index] += c.cost_usd * rate;
                }
            }
        }

        let labels = project_label_lookup(by_project.keys());
        let mut rows: Vec<(String, Acc)> = by_project.into_iter().collect();
        rows.sort_by(|a, b| {
            let a_label = project_label(&labels, &a.0);
            let b_label = project_label(&labels, &b.0);
            compare_labeled_stats(&a.1.stats, &b.1.stats, &a_label, &b_label, sort)
        });
        let max = max_primary_value(rows.iter().map(|row| &row.1.stats), sort);
        let total = rows.len();

        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(idx, (identity, acc))| {
                let session_count = acc.sessions.len().max(1) as u64;
                let tools = acc
                    .tools
                    .iter()
                    .map(|(&key, &cost)| ProjectSpend {
                        key,
                        label: tool_short_label(key),
                        spend: cost * rate,
                    })
                    .collect();
                ProjectIndexRow {
                    spend: acc.cost * rate,
                    history: acc.history,
                    tools,
                    name: project_label(&labels, &identity),
                    identity,
                    cost: currency.format_money(acc.cost),
                    avg_per_session: currency.format_money(acc.cost / session_count as f64),
                    sessions: session_count,
                    session_indices: acc.sessions.into_iter().collect(),
                    calls: acc.calls,
                    last_active: acc
                        .last
                        .map(|d| d.format("%Y-%m-%d").to_string())
                        .unwrap_or_else(|| "-".into()),
                    tool_mix: format_tool_mix(&acc.tools, currency),
                    value: sort_bar_value(&acc.stats, sort, max, idx, total),
                }
            })
            .collect();
        ProjectIndex {
            rows,
            buckets,
            prefix,
            decimals,
        }
    }
}

pub(crate) fn matches_tool(call: &ParsedCall, tool: Tool) -> bool {
    match tool {
        Tool::All => true,
        Tool::ClaudeCode => call.tool == "claude-code",
        Tool::Cursor => call.tool == "cursor",
        Tool::Codex => call.tool == "codex",
        Tool::Copilot => call.tool == "copilot",
        Tool::Gemini => call.tool == "gemini",
        Tool::MuseCode => call.tool == crate::tools::muse_code::config::TOOL_ID,
    }
}

pub(crate) fn matches_project(call: &ParsedCall, project_filter: &ProjectFilter) -> bool {
    match project_filter {
        ProjectFilter::All => true,
        ProjectFilter::Selected { identity, .. } => project_identity(&call.project) == *identity,
    }
}

fn matches_model(call: &ParsedCall, model_filter: &ModelFilter) -> bool {
    match model_filter {
        ModelFilter::All => true,
        ModelFilter::Selected { canonical_id, .. } => {
            crate::models::resolve(call.tool, &call.model).canonical_id == *canonical_id
        }
    }
}

pub(crate) fn in_period(call: &ParsedCall, period: Period, now: DateTime<Local>) -> bool {
    // All time includes undated calls and needs no local time conversion.
    if period == Period::AllTime {
        return true;
    }
    let Some(ts) = call.timestamp else {
        return false;
    };
    let local: DateTime<Local> = ts.with_timezone(&Local);
    let today = now.date_naive();
    let date = local.date_naive();

    match period {
        Period::Today => date == today && local <= now,
        Period::Last24Hours => local >= now - Duration::hours(24) && local <= now,
        Period::Week => date >= today - Duration::days(6),
        Period::ThirtyDays => date >= today - Duration::days(29),
        Period::Month => date.year() == today.year() && date.month() == today.month(),
        Period::AllTime => true,
    }
}

fn build_limits_data(
    limits: &[LimitSnapshot],
    calls: &[ParsedCall],
    _tool: Tool,
    sort: SortMode,
    currency: &CurrencyFormatter,
    plan_prices: &BTreeMap<String, f64>,
    now: DateTime<Utc>,
) -> LimitsData {
    let mut latest: HashMap<(&'static str, String), &LimitSnapshot> = HashMap::new();

    for limit in limits {
        let key = (limit.tool, limit.limit_id.clone());
        match latest.get(&key) {
            Some(existing) if !limit_is_newer(limit, existing) => {}
            _ => {
                latest.insert(key, limit);
            }
        }
    }

    // Newest observed plan SKU per tool; feeds the plan-value default price
    // when the user has not configured one.
    let mut detected_plans: HashMap<&'static str, String> = HashMap::new();
    let mut detected_at: HashMap<&'static str, Option<DateTime<Utc>>> = HashMap::new();
    for limit in latest.values() {
        let Some(plan) = limit.plan_type.as_deref() else {
            continue;
        };
        let newer = match detected_at.get(limit.tool) {
            Some(prev) => limit.observed_at >= *prev,
            None => true,
        };
        if newer {
            detected_at.insert(limit.tool, limit.observed_at);
            detected_plans.insert(limit.tool, plan.to_string());
        }
    }

    let mut rows = Vec::new();
    for limit in latest.into_values() {
        for window in [limit.primary, limit.secondary].into_iter().flatten() {
            if limit_window_is_hidden(window, limit.observed_at, now) {
                continue;
            }
            rows.push((limit.tool, limit_metric(limit, window, now)));
        }
    }

    rows.sort_by(|a, b| {
        a.1.tool
            .cmp(b.1.tool)
            .then_with(|| a.1.scope.cmp(b.1.scope))
            .then_with(|| window_rank(a.1.window).cmp(&window_rank(b.1.window)))
            .then_with(|| a.1.window.cmp(b.1.window))
    });

    let mut limits_by_tool: HashMap<&'static str, Vec<LimitMetric>> = HashMap::new();
    for (tool, row) in rows {
        limits_by_tool.entry(tool).or_default().push(row);
    }

    let now = now.with_timezone(&Local);
    LimitsData {
        hours: crate::graph::flow::buckets(Period::Today, now, &[])
            .into_iter()
            .map(leak)
            .collect(),
        sections: build_tool_limit_sections(
            calls,
            limits_by_tool,
            sort,
            currency,
            plan_prices,
            &detected_plans,
            now,
        ),
    }
}

/// Known self-paid subscription SKUs and their monthly USD prices. Org-paid
/// tiers (business, enterprise, education) and unknown SKUs return `None` —
/// a value multiple against a price the user does not pay is noise. A
/// configured `plan_prices` entry always wins over this table.
fn default_plan_price_usd(tool_id: &str, plan_type: &str) -> Option<f64> {
    match (tool_id, plan_type) {
        ("codex", "plus") => Some(20.0),
        ("codex", "pro") => Some(200.0),
        ("copilot", "copilot_pro") => Some(10.0),
        ("copilot", "copilot_pro_plus") => Some(39.0),
        _ => None,
    }
}

fn plan_value_metric(
    tool_id: &str,
    month_cost_usd: f64,
    plan_prices: &BTreeMap<String, f64>,
    detected_plan: Option<&String>,
    currency: &CurrencyFormatter,
) -> Option<PlanValueMetric> {
    let configured = plan_prices
        .get(tool_id)
        .copied()
        .filter(|price| price.is_finite() && *price > 0.0);
    let derived = detected_plan.and_then(|plan| default_plan_price_usd(tool_id, plan));
    let price = configured.or(derived)?;
    Some(PlanValueMetric {
        price: leak(currency.format_money(price)),
        month_cost: leak(currency.format_money(month_cost_usd)),
        multiple: leak(format!("{:.1}×", month_cost_usd / price)),
    })
}

#[derive(Debug, Clone, Default)]
struct SortStats {
    cost: f64,
    tokens: f64,
    latest: Option<DateTime<Utc>>,
}

impl SortStats {
    fn add_call(&mut self, call: &ParsedCall) {
        self.cost += call.cost_usd;
        self.tokens += activity_tokens(call) as f64;
        self.latest = latest_timestamp(self.latest, call.timestamp);
    }

    fn add_share(&mut self, call: &ParsedCall, denominator: usize) {
        if denominator == 0 {
            return;
        }
        let denominator = denominator as f64;
        self.cost += call.cost_usd / denominator;
        self.tokens += activity_tokens(call) as f64 / denominator;
        self.latest = latest_timestamp(self.latest, call.timestamp);
    }
}

fn latest_timestamp(
    current: Option<DateTime<Utc>>,
    candidate: Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    match (current, candidate) {
        (Some(current), Some(candidate)) => Some(current.max(candidate)),
        (None, Some(candidate)) => Some(candidate),
        (Some(current), None) => Some(current),
        (None, None) => None,
    }
}

fn compare_sort_stats(a: &SortStats, b: &SortStats, sort: SortMode) -> Ordering {
    let primary = match sort {
        SortMode::Spend => cmp_f64_desc(a.cost, b.cost),
        SortMode::Date => cmp_date_desc(a.latest, b.latest),
        SortMode::Tokens => cmp_f64_desc(a.tokens, b.tokens),
    };
    if primary != Ordering::Equal {
        return primary;
    }

    match sort {
        SortMode::Spend => {
            cmp_f64_desc(a.tokens, b.tokens).then_with(|| cmp_date_desc(a.latest, b.latest))
        }
        SortMode::Date => {
            cmp_f64_desc(a.cost, b.cost).then_with(|| cmp_f64_desc(a.tokens, b.tokens))
        }
        SortMode::Tokens => {
            cmp_f64_desc(a.cost, b.cost).then_with(|| cmp_date_desc(a.latest, b.latest))
        }
    }
}

fn compare_labeled_stats(
    a: &SortStats,
    b: &SortStats,
    a_label: &str,
    b_label: &str,
    sort: SortMode,
) -> Ordering {
    compare_sort_stats(a, b, sort).then_with(|| a_label.cmp(b_label))
}

fn cmp_f64_desc(a: f64, b: f64) -> Ordering {
    b.partial_cmp(&a).unwrap_or(Ordering::Equal)
}

fn cmp_date_desc(a: Option<DateTime<Utc>>, b: Option<DateTime<Utc>>) -> Ordering {
    b.cmp(&a)
}

fn max_primary_value<'a, I>(rows: I, sort: SortMode) -> f64
where
    I: IntoIterator<Item = &'a SortStats>,
{
    match sort {
        SortMode::Spend => rows.into_iter().map(|stats| stats.cost).fold(0.0, f64::max),
        SortMode::Tokens => rows
            .into_iter()
            .map(|stats| stats.tokens)
            .fold(0.0, f64::max),
        SortMode::Date => 0.0,
    }
}

fn sort_bar_value(stats: &SortStats, sort: SortMode, max: f64, rank: usize, total: usize) -> u64 {
    match sort {
        SortMode::Spend => scale(stats.cost, max),
        SortMode::Tokens => scale(stats.tokens, max),
        SortMode::Date if stats.latest.is_none() || total == 0 => 0,
        SortMode::Date => {
            let value = ((total.saturating_sub(rank) as f64 / total as f64) * 100.0).round();
            value.clamp(1.0, 100.0) as u64
        }
    }
}

#[derive(Default)]
struct ModelAcc {
    display: String,
    provider: &'static str,
    calls: u64,
    tokens: u64,
    cost: f64,
    latest: Option<DateTime<Utc>>,
}

fn build_tool_limit_sections(
    calls: &[ParsedCall],
    mut limits_by_tool: HashMap<&'static str, Vec<LimitMetric>>,
    sort: SortMode,
    currency: &CurrencyFormatter,
    plan_prices: &BTreeMap<String, f64>,
    detected_plans: &HashMap<&'static str, String>,
    now: DateTime<Local>,
) -> Vec<ToolLimitSection> {
    #[derive(Default)]
    struct Acc {
        has_history: bool,
        hourly_activity: Vec<u64>,
        hourly_tokens: Vec<u64>,
        calls: u64,
        tokens: u64,
        cost: f64,
        last_seen: Option<DateTime<Local>>,
        latest: Option<DateTime<Utc>>,
        models: HashMap<String, ModelAcc>,
    }

    let day_start = crate::graph::flow::day_start(now.date_naive(), now);
    let hours = now.signed_duration_since(day_start).num_hours().max(0) as usize + 1;
    let mut by_tool: HashMap<&str, Acc> = LIMIT_SECTION_TOOLS
        .iter()
        .map(|(id, _)| {
            let acc = Acc {
                hourly_activity: vec![0; hours],
                hourly_tokens: vec![0; hours],
                ..Acc::default()
            };
            (*id, acc)
        })
        .collect();

    // Calendar-month API-equivalent spend per tool for the plan-value line;
    // the accumulator below only covers Today.
    let mut month_costs: HashMap<&str, f64> = HashMap::new();
    for call in calls {
        if in_period(call, Period::Month, now) {
            *month_costs.entry(call.tool).or_default() += call.cost_usd;
        }
    }

    for call in calls {
        let Some(acc) = by_tool.get_mut(call.tool) else {
            continue;
        };
        // Sidebar availability is independent of the chart's day.
        acc.has_history = true;
        if !in_period(call, Period::Today, now) {
            continue;
        }
        let Some(ts) = call.timestamp else {
            continue;
        };
        let local = ts.with_timezone(&Local);

        let tokens = activity_tokens(call);
        let bucket = local.signed_duration_since(day_start).num_hours().max(0) as usize;
        // The terminal sparkline also marks calls without token counts.
        acc.hourly_activity[bucket] = acc.hourly_activity[bucket].saturating_add(tokens.max(1));
        acc.hourly_tokens[bucket] = acc.hourly_tokens[bucket].saturating_add(tokens);
        acc.calls += 1;
        acc.tokens = acc.tokens.saturating_add(tokens);
        acc.cost += call.cost_usd;
        acc.last_seen = Some(acc.last_seen.map(|prev| prev.max(local)).unwrap_or(local));
        acc.latest = latest_timestamp(acc.latest, call.timestamp);

        let identity = crate::models::resolve(call.tool, &call.model);
        let model_acc = acc.models.entry(identity.canonical_id).or_default();
        if model_acc.display.is_empty() {
            model_acc.display = identity.display;
            model_acc.provider = identity.provider.id();
        }
        model_acc.calls += 1;
        model_acc.tokens = model_acc.tokens.saturating_add(tokens);
        model_acc.cost += call.cost_usd;
        model_acc.latest = latest_timestamp(model_acc.latest, call.timestamp);
    }

    let mut ordered: Vec<(usize, &str, &str, Acc)> = LIMIT_SECTION_TOOLS
        .iter()
        .copied()
        .enumerate()
        .map(|(idx, (id, label))| (idx, id, label, by_tool.remove(id).unwrap_or_default()))
        .collect();
    ordered.sort_by(|a, b| {
        let a_stats = SortStats {
            cost: a.3.cost,
            tokens: a.3.tokens as f64,
            latest: a.3.latest,
        };
        let b_stats = SortStats {
            cost: b.3.cost,
            tokens: b.3.tokens as f64,
            latest: b.3.latest,
        };
        compare_sort_stats(&a_stats, &b_stats, sort).then_with(|| a.0.cmp(&b.0))
    });

    ordered
        .into_iter()
        .map(|(_, id, label, acc)| ToolLimitSection {
            tool: label,
            has_data: acc.has_history || limits_by_tool.contains_key(id),
            limits: limits_by_tool.remove(id).unwrap_or_default(),
            usage: RecentUsageMetric {
                buckets: scale_buckets(acc.hourly_activity),
                hourly_tokens: Some(acc.hourly_tokens),
                calls: acc.calls,
                tokens: leak(format_compact(acc.tokens)),
                cost: leak(currency.format_money(acc.cost)),
                last_seen: leak(format_last_seen(acc.last_seen, now)),
            },
            models: recent_model_rows(acc.models, sort, currency),
            plan_value: plan_value_metric(
                id,
                month_costs.get(id).copied().unwrap_or(0.0),
                plan_prices,
                detected_plans.get(id),
                currency,
            ),
        })
        .collect()
}

fn recent_model_rows(
    models: HashMap<String, ModelAcc>,
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> Vec<RecentModelMetric> {
    let mut rows: Vec<(String, ModelAcc)> = models.into_iter().collect();
    rows.sort_by(|a, b| {
        let a_stats = SortStats {
            cost: a.1.cost,
            tokens: a.1.tokens as f64,
            latest: a.1.latest,
        };
        let b_stats = SortStats {
            cost: b.1.cost,
            tokens: b.1.tokens as f64,
            latest: b.1.latest,
        };
        compare_labeled_stats(&a_stats, &b_stats, &a.1.display, &b.1.display, sort)
    });
    let max = match sort {
        SortMode::Spend => rows.iter().map(|row| row.1.cost).fold(0.0, f64::max),
        SortMode::Tokens => rows
            .iter()
            .map(|row| row.1.tokens as f64)
            .fold(0.0, f64::max),
        SortMode::Date => 0.0,
    };
    let total = rows.len();

    rows.into_iter()
        .take(3)
        .enumerate()
        .map(|(idx, (canonical_id, acc))| RecentModelMetric {
            canonical_id: leak(canonical_id),
            name: leak(acc.display),
            provider: acc.provider,
            calls: acc.calls,
            tokens: leak(format_compact(acc.tokens)),
            cost: leak(currency.format_money(acc.cost)),
            value: sort_bar_value(
                &SortStats {
                    cost: acc.cost,
                    tokens: acc.tokens as f64,
                    latest: acc.latest,
                },
                sort,
                max,
                idx,
                total,
            ),
        })
        .collect()
}

fn activity_tokens(call: &ParsedCall) -> u64 {
    call.input_tokens
        .saturating_add(call.output_tokens)
        .saturating_add(call.cache_creation_input_tokens)
        .saturating_add(call.cache_read_input_tokens)
}

fn scale_buckets(buckets: Vec<u64>) -> Vec<u64> {
    let max = buckets.iter().copied().max().unwrap_or(0);
    if max == 0 {
        return buckets;
    }

    buckets
        .into_iter()
        .map(|value| {
            if value == 0 {
                0
            } else {
                ((value as f64 / max as f64) * 100.0)
                    .round()
                    .clamp(1.0, 100.0) as u64
            }
        })
        .collect()
}

fn format_last_seen(last_seen: Option<DateTime<Local>>, now: DateTime<Local>) -> String {
    let Some(last_seen) = last_seen else {
        return "-".into();
    };
    let minutes = now.signed_duration_since(last_seen).num_minutes().max(0);
    match minutes {
        0 => "now".into(),
        1..=59 => format!("{minutes}m"),
        60..=1439 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    }
}

fn limit_is_newer(candidate: &LimitSnapshot, existing: &LimitSnapshot) -> bool {
    match (candidate.observed_at, existing.observed_at) {
        (Some(candidate), Some(existing)) => candidate >= existing,
        (Some(_), None) => true,
        (None, Some(_)) => false,
        (None, None) => true,
    }
}

fn limit_metric(limit: &LimitSnapshot, window: LimitWindow, now: DateTime<Utc>) -> LimitMetric {
    let used = window.used_percent.round().clamp(0.0, 100.0) as u64;
    let left = (100.0 - window.used_percent).round().clamp(0.0, 100.0) as u64;
    let credits = limit.credits.as_ref();
    let remaining_credits = credits.and_then(|credits| credits.balance);
    let total_credits = credits.and_then(|credits| credits.total);
    let used_credits = total_credits
        .zip(remaining_credits)
        .map(|(total, remaining)| (total - remaining).max(0.0));
    let stale = limit_window_is_stale(window, limit.observed_at, now);
    let as_of = if stale {
        leak(format_as_of(limit.observed_at))
    } else {
        "-"
    };
    LimitMetric {
        tool: tool_short_label(limit.tool),
        scope: leak(
            limit
                .limit_name
                .clone()
                .unwrap_or_else(|| tool_short_label(limit.tool).to_string()),
        ),
        window: leak(format_window(window.window_minutes)),
        used,
        left: leak(format!("{left}% left")),
        reset: leak(format_reset(window.resets_at)),
        plan: leak(
            limit
                .plan_type
                .as_deref()
                .map(format_plan_type)
                .unwrap_or_else(|| "-".into()),
        ),
        used_credits,
        remaining_credits,
        total_credits,
        additional_usage: credits.and_then(|credits| credits.additional_usage),
        stale,
        as_of,
    }
}

/// A limit window is stale once its reset has passed (the provider's window
/// renewed, so the snapshot no longer describes the current one) or, for
/// windows without a reset, once the observation is more than a week old.
fn limit_window_is_stale(
    window: LimitWindow,
    observed_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> bool {
    if let Some(reset) = window.resets_at {
        return reset < now;
    }
    observed_at.is_some_and(|at| now - at > chrono::Duration::days(7))
}

/// Stale rows stay visible (dimmed) for a week, then drop out of the live
/// gauges entirely. Reports and exports keep the full snapshot history.
fn limit_window_is_hidden(
    window: LimitWindow,
    observed_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> bool {
    if let Some(reset) = window.resets_at {
        return reset + chrono::Duration::days(7) < now;
    }
    observed_at.is_some_and(|at| now - at > chrono::Duration::days(14))
}

fn format_as_of(observed_at: Option<DateTime<Utc>>) -> String {
    let Some(ts) = observed_at else {
        return "-".into();
    };
    crate::copy::template(
        &crate::copy::copy().usage.stale_as_of,
        &[("date", ts.with_timezone(&Local).format("%d %b").to_string())],
    )
}

fn window_rank(label: &str) -> u8 {
    match label {
        "5h" => 0,
        "weekly" => 1,
        _ => 2,
    }
}

fn format_window(minutes: u64) -> String {
    match minutes {
        300 => "5h".into(),
        10080 => "weekly".into(),
        43200 => "monthly".into(),
        m if m >= 1440 && m % 1440 == 0 => format!("{}d", m / 1440),
        m if m >= 60 && m % 60 == 0 => format!("{}h", m / 60),
        m => format!("{m}m"),
    }
}

fn format_reset(ts: Option<chrono::DateTime<chrono::Utc>>) -> String {
    let Some(ts) = ts else {
        return "-".into();
    };
    let local = ts.with_timezone(&Local);
    if local.date_naive() == Local::now().date_naive() {
        local.format("%H:%M").to_string()
    } else {
        local.format("%d %b %H:%M").to_string()
    }
}

fn format_plan_type(plan: &str) -> String {
    match plan {
        "prolite" => "Pro Lite".into(),
        "plus" => "Plus".into(),
        "pro" => "Pro".into(),
        other => other
            .split(['_', '-'])
            .filter(|part| !part.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => {
                        first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// Only the aggregates shown on a direct tool page. In particular a tool
/// selection never needs to classify the archive's prompts or shell activity.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ToolDashboard {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_calls: Option<u64>,
    pub summary: Summary,
    pub projects: Vec<ProjectMetric>,
    pub models: Vec<ModelMetric>,
    pub sessions: Vec<SessionMetric>,
}

impl From<DashboardData> for ToolDashboard {
    fn from(data: DashboardData) -> Self {
        Self {
            total_calls: data.rank_totals.map(|totals| totals.calls),
            summary: data.summary,
            projects: data.projects,
            models: data.models,
            sessions: data.sessions,
        }
    }
}

impl Ingested {
    pub(crate) fn tool_dashboard(
        &self,
        period: Period,
        tool: Tool,
        sort: SortMode,
        currency: &CurrencyFormatter,
    ) -> ToolDashboard {
        let now = Local::now();
        let calls: Vec<_> = self
            .calls
            .iter()
            .filter(|c| matches_tool(c, tool) && in_period(c, period, now))
            .collect();
        if calls.is_empty() {
            return empty_dashboard(currency).into();
        }
        let labels = project_label_lookup(calls.iter().map(|call| &call.project));
        ToolDashboard {
            total_calls: Some(calls.len() as u64),
            summary: summarize(&calls, currency),
            projects: aggregate_projects(&calls, &labels, sort, currency),
            models: aggregate_models(&calls, sort, currency),
            sessions: aggregate_sessions(&calls, &labels, sort, currency),
        }
    }
}

fn summarize(calls: &[&ParsedCall], currency: &CurrencyFormatter) -> Summary {
    let total_cost: f64 = calls.iter().map(|c| c.cost_usd).sum();
    let total_input: u64 = calls.iter().map(|c| c.input_tokens).sum();
    let total_output: u64 = calls.iter().map(|c| c.output_tokens).sum();
    let total_cache_read: u64 = calls.iter().map(|c| c.cache_read_input_tokens).sum();
    let total_cache_write: u64 = calls.iter().map(|c| c.cache_creation_input_tokens).sum();

    let cache_denom = total_input + total_cache_read + total_cache_write;
    let cache_hit_pct = if cache_denom > 0 {
        (total_cache_read as f64 / cache_denom as f64) * 100.0
    } else {
        0.0
    };

    let sessions_set: HashSet<String> = calls.iter().filter_map(|c| session_key(c)).collect();

    Summary {
        cost: leak(currency.format_money(total_cost)),
        calls: leak(format_int(calls.len() as u64)),
        sessions: leak(format_int(sessions_set.len() as u64)),
        cache_hit: leak(format!("{:.1}%", cache_hit_pct)),
        input: leak(format_compact(total_input)),
        output: leak(format_compact(total_output)),
        cached: leak(format_compact(total_cache_read)),
        written: leak(format_compact(total_cache_write)),
    }
}

fn build_dashboard(
    calls: &[&ParsedCall],
    period: Period,
    now: DateTime<Local>,
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> DashboardData {
    if calls.is_empty() {
        return empty_dashboard(currency);
    }

    let summary = summarize(calls, currency);
    let project_labels = project_label_lookup(calls.iter().map(|call| &call.project));

    let daily = aggregate_daily(calls, sort, currency);
    let (activity_timeline, activity_weeks) =
        aggregate_activity_timeline(calls, period, now, currency);
    let projects = aggregate_projects(calls, &project_labels, sort, currency);
    let project_tools = aggregate_project_tools(calls, &project_labels, sort, currency);
    let sessions = aggregate_sessions(calls, &project_labels, sort, currency);
    let models = aggregate_models(calls, sort, currency);
    let (tools, tools_total) = aggregate_tools(calls, sort);
    let (commands, commands_total) = aggregate_commands(calls, sort);
    let (mcp_servers, mcp_servers_total) = aggregate_mcp(calls, sort);
    let by_activity = aggregate_activity_categories(calls, sort, currency);
    let fallback_priced_models = fallback_priced_models(calls);

    DashboardData {
        rank_totals: Some(crate::data::RankTotals {
            calls: calls.len() as u64,
            tools: tools_total,
            commands: commands_total,
            mcp_servers: mcp_servers_total,
        }),
        summary,
        daily,
        activity_timeline,
        activity_weeks,
        projects,
        project_tools,
        sessions,
        models,
        tools,
        commands,
        mcp_servers,
        by_activity,
        fallback_priced_models,
    }
}

/// Every call lands in exactly one deterministic task category; rows carry
/// summed cost and call counts, ordered by the active sort mode.
fn aggregate_activity_categories(
    calls: &[&ParsedCall],
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> Vec<ActivityMetric> {
    let mut classifier = crate::categories::Classifier::default();
    let mut buckets: HashMap<crate::categories::TaskCategory, (f64, u64, u64)> = HashMap::new();
    for call in calls {
        let entry = buckets.entry(classifier.classify(call)).or_default();
        entry.0 += call.cost_usd;
        entry.1 += 1;
        entry.2 += activity_tokens(call);
    }
    let mut rows: Vec<(crate::categories::TaskCategory, (f64, u64, u64))> =
        buckets.into_iter().collect();
    rows.sort_by(|a, b| match sort {
        SortMode::Tokens => b.1 .2.cmp(&a.1 .2).then_with(|| a.0.cmp(&b.0)),
        _ => {
            b.1 .0
                .partial_cmp(&a.1 .0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        }
    });
    // Relative 0-100 bar values against the largest row's primary metric.
    let primary = |row: &(f64, u64, u64)| match sort {
        SortMode::Tokens => row.2 as f64,
        _ => row.0,
    };
    let max_primary = rows
        .iter()
        .map(|(_, stats)| primary(stats))
        .fold(0.0_f64, f64::max);
    rows.into_iter()
        .map(|(category, stats)| ActivityMetric {
            cost_usd: Some(stats.0),
            label: category.label(),
            cost: leak(currency.format_money(stats.0)),
            calls: stats.1,
            value: if max_primary > 0.0 {
                ((primary(&stats) / max_primary) * 100.0).round() as u64
            } else {
                0
            },
        })
        .collect()
}

/// Distinct `tool · model` pairs whose cost fell through to the fallback
/// pricing row. Synthetic placeholder models (`<synthetic>`) carry no tokens
/// and are noise, not a pricing gap.
fn fallback_priced_models(calls: &[&ParsedCall]) -> Vec<&'static str> {
    let mut seen_pairs = HashSet::new();
    let mut rows = Vec::new();
    for call in calls {
        if call.model.is_empty() || call.model.starts_with('<') {
            continue;
        }
        if !seen_pairs.insert((call.tool, call.model.as_str())) {
            continue;
        }
        if crate::pricing::uses_fallback(call.tool, &call.model, call.timestamp) {
            rows.push(format!(
                "{} · {}",
                super::projects::tool_short_label(call.tool),
                call.model
            ));
        }
    }
    rows.sort();
    rows.dedup();
    rows.into_iter().map(leak).collect()
}

fn empty_dashboard(currency: &CurrencyFormatter) -> DashboardData {
    DashboardData {
        rank_totals: None,
        summary: Summary {
            cost: leak(currency.format_money(0.0)),
            calls: "0",
            sessions: "0",
            cache_hit: "-",
            input: "0",
            output: "0",
            cached: "0",
            written: "0",
        },
        daily: Vec::new(),
        activity_timeline: Vec::new(),
        activity_weeks: Vec::new(),
        projects: Vec::new(),
        project_tools: Vec::new(),
        sessions: Vec::new(),
        models: Vec::new(),
        tools: Vec::new(),
        commands: Vec::new(),
        mcp_servers: Vec::new(),
        by_activity: Vec::new(),
        fallback_priced_models: Vec::new(),
    }
}

fn build_project_options(
    calls: &[&ParsedCall],
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> Vec<ProjectOption> {
    #[derive(Default)]
    struct Acc {
        cost: f64,
        calls: u64,
        stats: SortStats,
    }

    let total_cost: f64 = calls.iter().map(|c| c.cost_usd).sum();
    let labels = project_label_lookup(calls.iter().map(|call| call.project.as_str()));
    let mut by_project: HashMap<String, Acc> = HashMap::new();

    for call in calls {
        let entry = by_project
            .entry(project_identity(&call.project))
            .or_default();
        entry.cost += call.cost_usd;
        entry.calls += 1;
        entry.stats.add_call(call);
    }

    let mut rows: Vec<(String, String, Acc)> = by_project
        .into_iter()
        .map(|(identity, acc)| {
            let label = project_label(&labels, &identity);
            (identity, label, acc)
        })
        .collect();

    rows.sort_by(|a, b| {
        compare_labeled_stats(&a.2.stats, &b.2.stats, &a.1, &b.1, sort)
            .then_with(|| b.2.calls.cmp(&a.2.calls))
    });

    let mut options = vec![ProjectOption::all(
        currency.format_money(total_cost),
        calls.len() as u64,
    )];
    options.extend(rows.into_iter().map(|(identity, label, acc)| {
        ProjectOption::selected(identity, label, currency.format_money(acc.cost), acc.calls)
    }));
    options
}

fn aggregate_daily(
    calls: &[&ParsedCall],
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> Vec<DailyMetric> {
    #[derive(Default)]
    struct Acc {
        cost: f64,
        calls: u64,
        stats: SortStats,
    }

    let mut by_day: BTreeMap<NaiveDate, Acc> = BTreeMap::new();
    for c in calls {
        let Some(ts) = c.timestamp else { continue };
        let date = ts.with_timezone(&Local).date_naive();
        let entry = by_day.entry(date).or_default();
        entry.cost += c.cost_usd;
        entry.calls += 1;
        entry.stats.add_call(c);
    }
    let mut rows: Vec<(NaiveDate, Acc)> = by_day.into_iter().collect();
    rows.sort_by(|a, b| {
        compare_sort_stats(&a.1.stats, &b.1.stats, sort).then_with(|| b.0.cmp(&a.0))
    });
    let max = max_primary_value(rows.iter().map(|row| &row.1.stats), sort);
    let total = rows.len();
    rows.into_iter()
        .enumerate()
        .map(|(idx, (date, acc))| DailyMetric {
            day: leak(date.format("%m-%d").to_string()),
            cost: leak(currency.format_money(acc.cost)),
            calls: acc.calls,
            value: sort_bar_value(&acc.stats, sort, max, idx, total),
        })
        .collect()
}

fn aggregate_activity_timeline(
    calls: &[&ParsedCall],
    period: Period,
    now: DateTime<Local>,
    currency: &CurrencyFormatter,
) -> (Vec<ActivityMetric>, Vec<ActivityMetric>) {
    if calls.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let hours = match period {
        Period::Today => {
            let hours = hours_since_day_start(now.date_naive(), now);
            aggregate_hourly_timeline(calls, hours, true, now, currency)
        }
        Period::Last24Hours => aggregate_hourly_timeline(calls, 24, true, now, currency),
        Period::Week => aggregate_hourly_timeline(calls, 24 * 7, false, now, currency),
        Period::Month if period.uses_hourly_activity_timeline(now) => {
            let first = period.day_bounds(now.date_naive()).0;
            let hours = hours_since_day_start(first.unwrap_or(now.date_naive()), now);
            aggregate_hourly_timeline(calls, hours, false, now, currency)
        }
        Period::ThirtyDays | Period::Month | Period::AllTime => {
            return aggregate_daily_timeline(calls, period, now, currency);
        }
    };
    (hours, Vec::new())
}

/// Hourly buckets from the start of a local date through the current hour,
/// counting elapsed hours so a clock change adds or drops one.
fn hours_since_day_start(date: NaiveDate, now: DateTime<Local>) -> i64 {
    let start = crate::graph::flow::day_start(date, now);
    (now.timestamp() / 3600 - start.timestamp() / 3600 + 1).max(1)
}

fn aggregate_hourly_timeline(
    calls: &[&ParsedCall],
    hours: i64,
    hour_only_label: bool,
    now: DateTime<Local>,
    currency: &CurrencyFormatter,
) -> Vec<ActivityMetric> {
    #[derive(Default)]
    struct Acc {
        cost: f64,
        calls: u64,
    }

    let now_hour = now.timestamp() / 3600;
    let start_hour = now_hour.saturating_sub(hours.saturating_sub(1));
    let mut by_hour: BTreeMap<i64, Acc> = BTreeMap::new();

    for c in calls {
        let Some(ts) = c.timestamp else { continue };
        let hour = ts.with_timezone(&Local).timestamp() / 3600;
        if hour < start_hour || hour > now_hour {
            continue;
        }
        let entry = by_hour.entry(hour).or_default();
        entry.cost += c.cost_usd;
        entry.calls += 1;
    }

    let max_cost = by_hour.values().map(|acc| acc.cost).fold(0.0, f64::max);
    (start_hour..=now_hour)
        .map(|hour| {
            let acc = by_hour.remove(&hour).unwrap_or_default();
            ActivityMetric {
                cost_usd: Some(acc.cost),
                label: leak(format_hour_bucket(hour, hour_only_label)),
                cost: leak(currency.format_money(acc.cost)),
                calls: acc.calls,
                value: scale(acc.cost, max_cost),
            }
        })
        .collect()
}

fn aggregate_daily_timeline(
    calls: &[&ParsedCall],
    period: Period,
    now: DateTime<Local>,
    currency: &CurrencyFormatter,
) -> (Vec<ActivityMetric>, Vec<ActivityMetric>) {
    #[derive(Default)]
    struct Acc {
        cost: f64,
        calls: u64,
    }

    let mut by_day: BTreeMap<NaiveDate, Acc> = BTreeMap::new();
    for c in calls {
        let Some(ts) = c.timestamp else { continue };
        let date = ts.with_timezone(&Local).date_naive();
        let entry = by_day.entry(date).or_default();
        entry.cost += c.cost_usd;
        entry.calls += 1;
    }

    let today = now.date_naive();
    // Fill the full date range so empty days render as zero-value baseline
    // ticks instead of being omitted — otherwise the frontend lays the
    // remaining entries at uniform x-positions and the chart appears
    // compressed when activity is sparse on the edges of the range.
    let start = match period {
        Period::ThirtyDays => today
            .checked_sub_signed(Duration::days(29))
            .unwrap_or(today),
        Period::Month => Local
            .with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
            .single()
            .map(|d| d.date_naive())
            .unwrap_or(today),
        Period::AllTime => by_day.keys().next().copied().unwrap_or(today),
        _ => by_day.keys().next().copied().unwrap_or(today),
    };
    let start = start.min(today);

    let max_cost = by_day.values().map(|acc| acc.cost).fold(0.0, f64::max);

    // Sum unrounded amounts before formatting. Split at local Mondays and
    // retain quiet weeks as well as the two potentially partial edge weeks.
    let show_weeks = period == Period::AllTime && (today - start).num_days() >= 84;
    let mut weeks = Vec::new();
    let mut week_start = start;
    let mut week = Acc::default();
    let mut result = Vec::new();
    let mut day = start;
    while day <= today {
        let acc = by_day.remove(&day).unwrap_or_default();
        if show_weeks {
            week.cost += acc.cost;
            week.calls += acc.calls;
            if day.weekday() == chrono::Weekday::Sun || day == today {
                weeks.push((week_start, day, std::mem::take(&mut week)));
                week_start = day.succ_opt().unwrap_or(today);
            }
        }
        result.push(ActivityMetric {
            cost_usd: Some(acc.cost),
            label: leak(day.format("%m-%d").to_string()),
            cost: leak(currency.format_money(acc.cost)),
            calls: acc.calls,
            value: scale(acc.cost, max_cost),
        });
        let Some(next) = day.succ_opt() else { break };
        day = next;
    }
    let max_week = weeks.iter().map(|(_, _, w)| w.cost).fold(0.0, f64::max);
    let weekly = weeks
        .into_iter()
        .map(|(first, last, w)| ActivityMetric {
            cost_usd: Some(w.cost),
            label: leak(format!("{first}/{last}")),
            cost: leak(currency.format_money(w.cost)),
            calls: w.calls,
            value: scale(w.cost, max_week),
        })
        .collect();
    (result, weekly)
}

fn format_hour_bucket(hour: i64, hour_only: bool) -> String {
    let Some(utc) = Utc.timestamp_opt(hour.saturating_mul(3600), 0).single() else {
        return "-".into();
    };
    let local = utc.with_timezone(&Local);
    if hour_only {
        local.format("%Hh").to_string()
    } else {
        local.format("%m-%d %Hh").to_string()
    }
}

fn aggregate_projects(
    calls: &[&ParsedCall],
    project_labels: &HashMap<String, String>,
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> Vec<ProjectMetric> {
    #[derive(Default)]
    struct Acc {
        calls: u64,
        cost: f64,
        sessions: HashSet<String>,
        tools: HashMap<&'static str, f64>,
        stats: SortStats,
    }
    let mut by_project: HashMap<String, Acc> = HashMap::new();
    for c in calls {
        let entry = by_project.entry(project_identity(&c.project)).or_default();
        entry.calls += 1;
        entry.cost += c.cost_usd;
        entry.stats.add_call(c);
        if let Some(key) = session_key(c) {
            entry.sessions.insert(key);
        }
        *entry.tools.entry(c.tool).or_default() += c.cost_usd;
    }

    let mut rows: Vec<(String, Acc)> = by_project.into_iter().collect();
    rows.sort_by(|a, b| {
        let a_label = project_label(project_labels, &a.0);
        let b_label = project_label(project_labels, &b.0);
        compare_labeled_stats(&a.1.stats, &b.1.stats, &a_label, &b_label, sort)
    });
    let max = max_primary_value(rows.iter().map(|row| &row.1.stats), sort);
    let total = rows.len();

    rows.into_iter()
        .take(10)
        .enumerate()
        .map(|(idx, (project, acc))| {
            let session_count = acc.sessions.len().max(1) as u64;
            let avg = acc.cost / session_count as f64;
            ProjectMetric {
                calls: acc.calls,
                name: leak(project_label(project_labels, &project)),
                cost: leak(currency.format_money(acc.cost)),
                avg_per_session: leak(currency.format_money(avg)),
                sessions: session_count,
                tool_mix: leak(format_tool_mix(&acc.tools, currency)),
                value: sort_bar_value(&acc.stats, sort, max, idx, total),
            }
        })
        .collect()
}

fn aggregate_project_tools(
    calls: &[&ParsedCall],
    project_labels: &HashMap<String, String>,
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> Vec<ProjectToolMetric> {
    #[derive(Default)]
    struct Acc {
        cost: f64,
        calls: u64,
        sessions: HashSet<String>,
        stats: SortStats,
    }

    let mut by_pair: HashMap<(String, &'static str), Acc> = HashMap::new();

    for c in calls {
        let project = project_identity(&c.project);
        let entry = by_pair.entry((project, c.tool)).or_default();
        entry.cost += c.cost_usd;
        entry.calls += 1;
        entry.stats.add_call(c);
        if let Some(key) = session_key(c) {
            entry.sessions.insert(key);
        }
    }

    let mut rows: Vec<(String, &'static str, Acc)> = by_pair
        .into_iter()
        .map(|((project, tool), acc)| (project, tool, acc))
        .collect();

    rows.sort_by(|a, b| {
        let a_label = format!(
            "{} {}",
            project_label(project_labels, &a.0),
            tool_short_label(a.1)
        );
        let b_label = format!(
            "{} {}",
            project_label(project_labels, &b.0),
            tool_short_label(b.1)
        );
        compare_labeled_stats(&a.2.stats, &b.2.stats, &a_label, &b_label, sort)
    });
    let max = max_primary_value(rows.iter().map(|row| &row.2.stats), sort);
    let total = rows.len();

    rows.into_iter()
        .take(12)
        .enumerate()
        .map(|(idx, (project, tool, acc))| {
            let session_count = acc.sessions.len().max(1) as u64;
            let avg = acc.cost / session_count as f64;
            ProjectToolMetric {
                project: leak(project_label(project_labels, &project)),
                tool: tool_short_label(tool),
                cost: leak(currency.format_money(acc.cost)),
                calls: acc.calls,
                sessions: session_count,
                avg_per_session: leak(currency.format_money(avg)),
                value: sort_bar_value(&acc.stats, sort, max, idx, total),
            }
        })
        .collect()
}

fn aggregate_sessions(
    calls: &[&ParsedCall],
    project_labels: &HashMap<String, String>,
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> Vec<SessionMetric> {
    #[derive(Default)]
    struct Acc {
        cost: f64,
        calls: u64,
        date: Option<NaiveDate>,
        project: String,
        stats: SortStats,
    }
    let mut by_session: HashMap<String, Acc> = HashMap::new();
    for c in calls {
        let Some(key) = session_key(c) else {
            continue;
        };
        let entry = by_session.entry(key).or_default();
        entry.cost += c.cost_usd;
        entry.calls += 1;
        entry.stats.add_call(c);
        if entry.project.is_empty() {
            entry.project = project_identity(&c.project);
        }
        if let Some(ts) = c.timestamp {
            let d = ts.with_timezone(&Local).date_naive();
            entry.date = Some(entry.date.map(|prev| prev.max(d)).unwrap_or(d));
        }
    }

    let mut rows: Vec<(String, Acc)> = by_session.into_iter().collect();
    rows.sort_by(|a, b| {
        let a_label = project_label(project_labels, &a.1.project);
        let b_label = project_label(project_labels, &b.1.project);
        compare_labeled_stats(&a.1.stats, &b.1.stats, &a_label, &b_label, sort)
    });
    let max = max_primary_value(rows.iter().map(|row| &row.1.stats), sort);
    let total = rows.len();

    rows.into_iter()
        .take(10)
        .enumerate()
        .map(|(idx, (key, acc))| SessionMetric {
            key: leak(key),
            date: leak(
                acc.date
                    .map(|d| d.format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|| "-".into()),
            ),
            project: leak(project_label(project_labels, &acc.project)),
            cost: leak(currency.format_money(acc.cost)),
            calls: acc.calls,
            value: sort_bar_value(&acc.stats, sort, max, idx, total),
        })
        .collect()
}

/// Keep the session list and picker in exactly the same order. Pickers use
/// a zero-sized accumulator so they skip the per-call chart work entirely.
fn build_session_rows<'a, 'c, T: Default + 'c>(
    calls: &[&'a ParsedCall],
    sort: SortMode,
    currency: &'c CurrencyFormatter,
    mut record: impl FnMut(&mut T, &'a ParsedCall),
) -> impl Iterator<Item = (SessionOption, f64, T)> + 'c {
    #[derive(Default)]
    struct Acc<T> {
        extra: T,
        cost: f64,
        calls: u64,
        date: Option<NaiveDate>,
        project: String,
        tool: &'static str,
        stats: SortStats,
    }
    let labels = project_label_lookup(calls.iter().map(|call| call.project.as_str()));
    let mut by_session: HashMap<String, Acc<T>> = HashMap::new();
    for c in calls {
        let Some(key) = session_key(c) else {
            continue;
        };
        let entry = by_session.entry(key).or_default();
        record(&mut entry.extra, c);
        entry.cost += c.cost_usd;
        entry.calls += 1;
        entry.stats.add_call(c);
        if entry.project.is_empty() {
            entry.project = project_identity(&c.project);
        }
        if entry.tool.is_empty() {
            entry.tool = c.tool;
        }
        if let Some(ts) = c.timestamp {
            let d = ts.with_timezone(&Local).date_naive();
            entry.date = Some(entry.date.map(|prev| prev.max(d)).unwrap_or(d));
        }
    }

    let mut rows: Vec<_> = by_session.into_iter().collect();
    rows.sort_by(|a, b| {
        let a_label = project_label(&labels, &a.1.project);
        let b_label = project_label(&labels, &b.1.project);
        compare_labeled_stats(&a.1.stats, &b.1.stats, &a_label, &b_label, sort)
            .then_with(|| b.1.calls.cmp(&a.1.calls))
            .then_with(|| a.0.cmp(&b.0))
    });
    let max = max_primary_value(rows.iter().map(|row| &row.1.stats), sort);
    let total = rows.len();

    rows.into_iter().enumerate().map(move |(idx, (key, acc))| {
        (
            SessionOption {
                key,
                date: acc
                    .date
                    .map(|d| d.format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|| "-".into()),
                project: project_label(&labels, &acc.project),
                tool: tool_short_label(acc.tool),
                cost: currency.format_money(acc.cost),
                calls: acc.calls,
                value: sort_bar_value(&acc.stats, sort, max, idx, total),
            },
            acc.cost,
            acc.extra,
        )
    })
}

fn build_session_detail(
    key: &str,
    calls: &[&ParsedCall],
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> SessionDetailView {
    let mut sorted: Vec<&ParsedCall> = calls.to_vec();
    sorted.sort_by(|a, b| compare_calls(a, b, sort));

    let total_cost: f64 = sorted.iter().map(|c| c.cost_usd).sum();
    let total_calls = sorted.len() as u64;
    let total_input: u64 = sorted
        .iter()
        .map(|c| c.input_tokens.saturating_add(c.cached_input_tokens))
        .sum();
    let total_output: u64 = sorted.iter().map(|c| c.output_tokens).sum();
    let total_cache_read: u64 = sorted.iter().map(|c| c.cache_read_input_tokens).sum();

    let first_date = sorted.iter().filter_map(|c| c.timestamp).min();
    let last_date = sorted.iter().filter_map(|c| c.timestamp).max();
    let date_range = match (first_date, last_date) {
        (Some(a), Some(b)) if a.date_naive() == b.date_naive() => {
            a.with_timezone(&Local).format("%Y-%m-%d").to_string()
        }
        (Some(a), Some(b)) => format!(
            "{} → {}",
            a.with_timezone(&Local).format("%Y-%m-%d"),
            b.with_timezone(&Local).format("%Y-%m-%d")
        ),
        _ => "-".into(),
    };

    let project = sorted
        .first()
        .map(|c| project_identity(&c.project))
        .unwrap_or_default();
    let labels = project_label_lookup(std::iter::once(project.as_str()));
    let project_label = project_label(&labels, &project);
    let session_id = sorted
        .first()
        .map(|c| c.session_id.clone())
        .unwrap_or_default();
    let tool_label = sorted
        .first()
        .map(|c| tool_short_label(c.tool))
        .unwrap_or("Other");

    let detail_calls = sorted
        .iter()
        .map(|c| {
            let model = crate::models::resolve(c.tool, &c.model).display;
            let timestamp = c
                .timestamp
                .map(|ts| ts.with_timezone(&Local).format("%m-%d %H:%M").to_string())
                .unwrap_or_else(|| "-".into());
            let mut tools = c
                .tools
                .iter()
                .filter(|t| !t.starts_with("mcp__"))
                .cloned()
                .collect::<Vec<_>>();
            for t in &c.tools {
                if let Some(rest) = t.strip_prefix("mcp__") {
                    let server = rest.split("__").next().unwrap_or(rest);
                    tools.push(format!("mcp:{server}"));
                }
            }
            let tools_text = if tools.is_empty() {
                "-".into()
            } else {
                tools.join(", ")
            };
            SessionDetail {
                timestamp,
                model,
                cost: currency.format_money(c.cost_usd),
                cost_exact: currency.format_money_exact(c.cost_usd),
                cache_read_rate: pricing::cache_read_rate_label_for(c.tool, &c.model, c.timestamp),
                cache_write_rate: pricing::cache_write_rate_label_for(
                    c.tool,
                    &c.model,
                    c.timestamp,
                ),
                input_tokens: c.input_tokens.saturating_add(c.cached_input_tokens),
                output_tokens: c.output_tokens,
                cache_read: c.cache_read_input_tokens,
                cache_write: c.cache_creation_input_tokens,
                reasoning_tokens: c.reasoning_tokens,
                web_search_requests: c.web_search_requests,
                tools: tools_text,
                interaction_mode: interaction_mode_label(c.interaction_mode),
                token_quality: token_quality_label(c.token_quality),
                timestamp_quality: timestamp_quality_label(c.timestamp_quality),
                bash_commands: c.bash_commands.clone(),
                prompt: snippet(&c.user_message, 120),
                prompt_full: clean_text(&c.user_message),
            }
        })
        .collect();

    SessionDetailView {
        key: key.into(),
        session_id,
        project: project_label,
        tool: tool_label,
        date_range,
        total_cost: currency.format_money(total_cost),
        total_calls,
        total_input: format_compact(total_input),
        total_output: format_compact(total_output),
        total_cache_read: format_compact(total_cache_read),
        calls: detail_calls,
        note: None,
    }
}

fn interaction_mode_label(mode: crate::tools::InteractionMode) -> String {
    let session = &crate::copy::copy().session;
    match mode {
        crate::tools::InteractionMode::Agent => session.mode_agent.clone(),
        crate::tools::InteractionMode::Chat => session.mode_chat.clone(),
        crate::tools::InteractionMode::Plan => session.mode_plan.clone(),
        crate::tools::InteractionMode::Headless => session.mode_headless.clone(),
        crate::tools::InteractionMode::Unknown => session.mode_unknown.clone(),
    }
}

fn token_quality_label(quality: crate::tools::TokenQuality) -> String {
    let session = &crate::copy::copy().session;
    match quality {
        crate::tools::TokenQuality::Exact => session.quality_exact.clone(),
        crate::tools::TokenQuality::Estimated => session.quality_estimated.clone(),
        crate::tools::TokenQuality::Mixed => session.quality_mixed.clone(),
        crate::tools::TokenQuality::Unknown => session.quality_unknown.clone(),
    }
}

fn timestamp_quality_label(quality: crate::tools::TimestampQuality) -> String {
    let session = &crate::copy::copy().session;
    match quality {
        crate::tools::TimestampQuality::Exact => session.quality_exact.clone(),
        crate::tools::TimestampQuality::Session => session.quality_session.clone(),
        crate::tools::TimestampQuality::File => session.quality_file.clone(),
        crate::tools::TimestampQuality::Unknown => session.quality_unknown.clone(),
    }
}

fn compare_calls(a: &ParsedCall, b: &ParsedCall, sort: SortMode) -> Ordering {
    let a_stats = SortStats {
        cost: a.cost_usd,
        tokens: activity_tokens(a) as f64,
        latest: a.timestamp,
    };
    let b_stats = SortStats {
        cost: b.cost_usd,
        tokens: activity_tokens(b) as f64,
        latest: b.timestamp,
    };
    compare_labeled_stats(&a_stats, &b_stats, &a.model, &b.model, sort)
}

fn snippet(text: &str, max: usize) -> String {
    let cleaned = clean_text(text);
    if cleaned.chars().count() <= max {
        cleaned
    } else {
        let mut out: String = cleaned.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn clean_text(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' || c == '\t' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut compacted = String::with_capacity(cleaned.len());
    let mut last_space = false;
    for c in cleaned.chars() {
        if c == ' ' {
            if !last_space {
                compacted.push(' ');
            }
            last_space = true;
        } else {
            compacted.push(c);
            last_space = false;
        }
    }
    compacted.trim().to_string()
}

fn aggregate_models(
    calls: &[&ParsedCall],
    sort: SortMode,
    currency: &CurrencyFormatter,
) -> Vec<ModelMetric> {
    #[derive(Default)]
    struct Acc {
        display: String,
        provider: &'static str,
        provider_label: &'static str,
        family: String,
        cost: f64,
        calls: u64,
        cache_read: u64,
        input: u64,
        cache_rates: HashSet<String>,
        stats: SortStats,
    }

    // Fold by the registry's canonical id so the same model aggregates into
    // one row regardless of which tool produced the call or how the raw id
    // was spelled (dated ids, vendor paths, per-tool aliases).
    let mut by_model: HashMap<String, Acc> = HashMap::new();
    // Price books are effective by UTC day, independent of the local timeline.
    let mut priced = HashSet::new();
    let mut resolved = HashMap::new();
    for c in calls {
        let identity = resolved
            .entry((c.tool, c.model.as_str()))
            .or_insert_with(|| crate::models::resolve(c.tool, &c.model));
        let entry = by_model.entry(identity.canonical_id.clone()).or_default();
        if entry.display.is_empty() {
            entry.display.clone_from(&identity.display);
            entry.provider = identity.provider.id();
            entry.provider_label = identity.provider.label();
            entry.family.clone_from(&identity.family);
        }
        entry.cost += c.cost_usd;
        entry.calls += 1;
        entry.cache_read += c.cache_read_input_tokens;
        entry.input += c.input_tokens + c.cache_read_input_tokens + c.cache_creation_input_tokens;
        if priced.insert((
            c.tool,
            c.model.as_str(),
            c.timestamp.map(|ts| ts.date_naive()),
        )) {
            entry.cache_rates.insert(pricing::cache_read_rate_label_for(
                c.tool,
                &c.model,
                c.timestamp,
            ));
        }
        entry.stats.add_call(c);
    }

    let mut rows: Vec<(String, Acc)> = by_model.into_iter().collect();
    rows.sort_by(|a, b| {
        compare_labeled_stats(&a.1.stats, &b.1.stats, &a.1.display, &b.1.display, sort)
    });
    let max = max_primary_value(rows.iter().map(|row| &row.1.stats), sort);
    let total = rows.len();

    rows.into_iter()
        .enumerate()
        .map(|(idx, (canonical, acc))| ModelMetric {
            canonical_id: leak(canonical),
            name: leak(acc.display.clone()),
            provider: acc.provider,
            provider_label: acc.provider_label,
            family: leak(acc.family.clone()),
            cost: leak(currency.format_money(acc.cost)),
            cache: leak(if acc.input == 0 {
                "-".into()
            } else {
                format!("{:.1}%", (acc.cache_read as f64 / acc.input as f64) * 100.0)
            }),
            cache_rate: leak(uniform_rate_label(acc.cache_rates)),
            calls: acc.calls,
            value: sort_bar_value(&acc.stats, sort, max, idx, total),
        })
        .collect()
}

fn build_model_catalog(
    calls: &[&ParsedCall],
    currency: &CurrencyFormatter,
    period: Period,
    now: DateTime<Local>,
) -> ModelIndex {
    use crate::graph::flow::{bucket, buckets};

    #[derive(Default)]
    struct ToolSplit {
        cost: f64,
        calls: u64,
    }
    #[derive(Default)]
    struct Acc {
        display: String,
        provider: &'static str,
        provider_label: &'static str,
        family: String,
        history: Vec<f64>,
        cost: f64,
        calls: u64,
        tokens: u64,
        cache_read: u64,
        input: u64,
        per_tool: HashMap<&'static str, ToolSplit>,
    }

    let (rate, prefix, decimals) = currency.display_units();
    let buckets = buckets(period, now, calls);
    let mut by_model: HashMap<String, Acc> = HashMap::new();
    let mut resolved = HashMap::new();
    for c in calls {
        let identity = resolved
            .entry((c.tool, c.model.as_str()))
            .or_insert_with(|| crate::models::resolve(c.tool, &c.model));
        let entry = by_model.entry(identity.canonical_id.clone()).or_default();
        if entry.display.is_empty() {
            entry.history.resize(buckets.len(), 0.0);
            entry.display.clone_from(&identity.display);
            entry.provider = identity.provider.id();
            entry.provider_label = identity.provider.label();
            entry.family.clone_from(&identity.family);
        }
        if let Some(i) = c
            .timestamp
            .and_then(|ts| bucket(ts.with_timezone(&Local), period, now, buckets.len()))
        {
            entry.history[i] += c.cost_usd * rate;
        }
        entry.cost += c.cost_usd;
        entry.calls += 1;
        entry.tokens = entry.tokens.saturating_add(activity_tokens(c));
        entry.cache_read += c.cache_read_input_tokens;
        entry.input += c.input_tokens + c.cache_read_input_tokens + c.cache_creation_input_tokens;
        let split = entry.per_tool.entry(c.tool).or_default();
        split.cost += c.cost_usd;
        split.calls += 1;
    }

    let mut rows: Vec<(String, Acc)> = by_model.into_iter().collect();
    rows.sort_by(|a, b| {
        b.1.cost
            .partial_cmp(&a.1.cost)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.1.display.cmp(&b.1.display))
    });
    let max_cost = rows.iter().map(|row| row.1.cost).fold(0.0, f64::max);

    let rows = rows
        .into_iter()
        .map(|(canonical, acc)| {
            let mut splits: Vec<(&'static str, ToolSplit)> = acc.per_tool.into_iter().collect();
            splits.sort_by(|a, b| {
                b.1.cost
                    .partial_cmp(&a.1.cost)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| a.0.cmp(b.0))
            });
            let split_max = splits.iter().map(|s| s.1.cost).fold(0.0, f64::max);
            let per_tool = splits
                .into_iter()
                .map(|(tool, split)| ModelToolBreakdown {
                    tool,
                    tool_label: tool_short_label(tool),
                    cost: leak(currency.format_money(split.cost)),
                    calls: split.calls,
                    value: bar_scale(split.cost, split_max),
                })
                .collect();
            ModelCatalogEntry {
                canonical_id: leak(canonical),
                spend: acc.cost * rate,
                history: acc.history,
                name: leak(acc.display),
                provider: acc.provider,
                provider_label: acc.provider_label,
                family: leak(acc.family),
                cost: leak(currency.format_money(acc.cost)),
                calls: acc.calls,
                tokens: leak(format_compact(acc.tokens)),
                cache_hit: leak(if acc.input == 0 {
                    "-".into()
                } else {
                    format!("{:.1}%", (acc.cache_read as f64 / acc.input as f64) * 100.0)
                }),
                value: bar_scale(acc.cost, max_cost),
                per_tool,
            }
        })
        .collect();
    ModelIndex {
        rows,
        buckets,
        prefix,
        decimals,
    }
}

fn build_model_detail(calls: &[&ParsedCall], currency: &CurrencyFormatter) -> ModelPageDetail {
    let input: u64 = calls.iter().map(|c| c.input_tokens).sum();
    let output: u64 = calls.iter().map(|c| c.output_tokens).sum();
    let cache_read: u64 = calls.iter().map(|c| c.cache_read_input_tokens).sum();
    let cache_write: u64 = calls.iter().map(|c| c.cache_creation_input_tokens).sum();
    let total_cost: f64 = calls.iter().map(|c| c.cost_usd).sum();

    // Rates come from the raw (tool, model) pairs — never the canonical id —
    // so tool-scoped aliases and overrides apply and synthetic canonical ids
    // don't falsely hit the fallback row. The latest timestamp per pair picks
    // the effective book row.
    let mut pairs: HashMap<(&'static str, &str), Option<DateTime<Utc>>> = HashMap::new();
    for c in calls {
        let entry = pairs.entry((c.tool, c.model.as_str())).or_default();
        *entry = (*entry).max(c.timestamp);
    }
    let per_mtok = |rate: f64| -> String {
        if rate <= 0.0 {
            "-".into()
        } else {
            currency.format_money(rate * 1_000_000.0)
        }
    };
    let mut input_rates = HashSet::new();
    let mut output_rates = HashSet::new();
    let mut cache_read_prices = HashSet::new();
    let mut cache_write_prices = HashSet::new();
    let mut cache_read_rates = HashSet::new();
    let mut cache_write_rates = HashSet::new();
    let mut fallback = false;
    for ((tool, model), timestamp) in &pairs {
        let price = pricing::price_for(tool, model, *timestamp);
        input_rates.insert(per_mtok(price.input));
        output_rates.insert(per_mtok(price.output));
        cache_read_prices.insert(per_mtok(price.cache_read));
        cache_write_prices.insert(per_mtok(price.cache_write));
        cache_read_rates.insert(pricing::cache_read_rate_label_for(tool, model, *timestamp));
        cache_write_rates.insert(pricing::cache_write_rate_label_for(tool, model, *timestamp));
        fallback |= pricing::uses_fallback(tool, model, *timestamp);
    }

    ModelPageDetail {
        composition: TokenComposition {
            input,
            output,
            cache_read,
            cache_write,
            input_label: leak(format_compact(input)),
            output_label: leak(format_compact(output)),
            cache_read_label: leak(format_compact(cache_read)),
            cache_write_label: leak(format_compact(cache_write)),
        },
        pricing: ModelPricingInfo {
            input_per_mtok: leak(uniform_rate_label(input_rates)),
            output_per_mtok: leak(uniform_rate_label(output_rates)),
            cache_read_per_mtok: leak(uniform_rate_label(cache_read_prices)),
            cache_write_per_mtok: leak(uniform_rate_label(cache_write_prices)),
            cache_read_rate: leak(uniform_rate_label(cache_read_rates)),
            cache_write_rate: leak(uniform_rate_label(cache_write_rates)),
            avg_cost_per_call: leak(currency.format_money(total_cost / calls.len() as f64)),
            fallback,
        },
    }
}

fn build_analytics(
    calls: &[&ParsedCall],
    currency: &CurrencyFormatter,
    period: Period,
    now: DateTime<Local>,
) -> AnalyticsData {
    let hourly = matches!(period, Period::Today | Period::Last24Hours);
    #[derive(Default)]
    struct DayAcc {
        total: f64,
        by_tool: HashMap<&'static str, f64>,
    }
    #[derive(Default)]
    struct ShareAcc {
        label: &'static str,
        cost: f64,
        calls: u64,
    }

    // Today and 24 Hours fit inside one or two calendar days, so daily buckets
    // collapse into misleading bars. Both stack by local hour instead,
    // matching the Activity Trend's granularity. Keys are hours since the
    // epoch day zero so the rolling window stays chronological across the
    // midnight boundary.
    let mut by_bucket: BTreeMap<i64, (String, DayAcc)> = BTreeMap::new();
    let mut hour_day = [[0u64; 24]; 7];
    let mut by_provider: HashMap<&'static str, ShareAcc> = HashMap::new();
    let mut by_tool: HashMap<&'static str, ShareAcc> = HashMap::new();

    for c in calls {
        if let Some(ts) = c.timestamp {
            let local = ts.with_timezone(&Local);
            let day_ordinal = i64::from(local.date_naive().num_days_from_ce());
            let key = if hourly {
                day_ordinal * 24 + i64::from(local.hour())
            } else {
                day_ordinal * 24
            };
            // Formatting a date for every call was especially expensive on All time.
            let (_, day) = by_bucket.entry(key).or_insert_with(|| {
                let format = if hourly { "%Hh" } else { "%Y-%m-%d" };
                (local.format(format).to_string(), DayAcc::default())
            });
            day.total += c.cost_usd;
            *day.by_tool.entry(c.tool).or_default() += c.cost_usd;

            let weekday = local.weekday().num_days_from_monday() as usize;
            let hour = local.hour() as usize;
            hour_day[weekday][hour] =
                hour_day[weekday][hour].saturating_add(activity_tokens(c).max(1));
        }

        let identity = crate::models::resolve(c.tool, &c.model);
        let provider = by_provider.entry(identity.provider.id()).or_default();
        provider.label = identity.provider.label();
        provider.cost += c.cost_usd;
        provider.calls += 1;

        let tool = by_tool.entry(c.tool).or_default();
        tool.label = tool_short_label(c.tool);
        tool.cost += c.cost_usd;
        tool.calls += 1;
    }

    let daily_by_tool = by_bucket
        .into_values()
        .map(|(label, acc)| {
            let mut segments: Vec<(&'static str, f64)> = acc.by_tool.into_iter().collect();
            segments.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
            StackedDayMetric {
                day: leak(label),
                total_cost: leak(currency.format_money(acc.total)),
                segments: segments
                    .into_iter()
                    .map(|(tool, cost)| StackSegment {
                        tool,
                        tool_label: tool_short_label(tool),
                        cost: leak(currency.format_money(cost)),
                        amount: (cost * 10_000.0).round().max(0.0) as u64,
                    })
                    .collect(),
            }
        })
        .collect();

    let to_rows = |folded: HashMap<&'static str, ShareAcc>| -> Vec<ShareMetric> {
        let total: f64 = folded.values().map(|acc| acc.cost).sum();
        let mut rows: Vec<(&'static str, ShareAcc)> = folded.into_iter().collect();
        rows.sort_by(|a, b| b.1.cost.partial_cmp(&a.1.cost).unwrap_or(Ordering::Equal));
        rows.into_iter()
            .map(|(key, acc)| ShareMetric {
                key,
                label: acc.label,
                cost: leak(currency.format_money(acc.cost)),
                calls: acc.calls,
                share: if total <= 0.0 {
                    0
                } else {
                    ((acc.cost / total) * 1000.0).round().clamp(0.0, 1000.0) as u64
                },
            })
            .collect()
    };

    let (activity_timeline, activity_weeks) =
        aggregate_activity_timeline(calls, period, now, currency);
    AnalyticsData {
        summary: summarize(calls, currency),
        activity_timeline,
        activity_weeks,
        daily_by_tool,
        hour_day,
        provider_share: to_rows(by_provider),
        tool_share: to_rows(by_tool),
    }
}

fn bar_scale(value: f64, max: f64) -> u64 {
    if max <= 0.0 {
        0
    } else {
        ((value / max) * 100.0).round().clamp(0.0, 100.0) as u64
    }
}

fn uniform_rate_label(rates: HashSet<String>) -> String {
    if rates.is_empty() {
        "-".into()
    } else if rates.len() == 1 {
        rates.into_iter().next().unwrap_or_else(|| "-".into())
    } else {
        copy().metrics.mixed.clone()
    }
}

#[derive(Default)]
struct CountAcc {
    calls: u64,
    stats: SortStats,
}

fn aggregate_tools(calls: &[&ParsedCall], sort: SortMode) -> (Vec<CountMetric>, u64) {
    let mut counts: HashMap<String, CountAcc> = HashMap::new();
    for c in calls {
        let names: Vec<&String> = c.tools.iter().filter(|t| !t.starts_with("mcp__")).collect();
        for t in &names {
            let entry = counts.entry((*t).clone()).or_default();
            entry.calls += 1;
            entry.stats.add_share(c, names.len());
        }
    }
    top_counts(counts, sort, 10)
}

fn aggregate_commands(calls: &[&ParsedCall], sort: SortMode) -> (Vec<CountMetric>, u64) {
    let mut counts: HashMap<String, CountAcc> = HashMap::new();
    for (c, names) in calls.iter().zip(tools::shell::command_names_by_call(calls)) {
        let shares = names.len();
        for name in names {
            let entry = counts.entry(name).or_default();
            entry.calls += 1;
            entry.stats.add_share(c, shares);
        }
    }
    top_counts(counts, sort, 10)
}

fn aggregate_mcp(calls: &[&ParsedCall], sort: SortMode) -> (Vec<CountMetric>, u64) {
    let mut counts: HashMap<String, CountAcc> = HashMap::new();
    for c in calls {
        let servers: Vec<String> = c
            .tools
            .iter()
            .filter_map(|t| {
                t.strip_prefix("mcp__")
                    .map(|rest| rest.split("__").next().unwrap_or(rest).to_string())
            })
            .collect();
        for server in &servers {
            let entry = counts.entry(server.clone()).or_default();
            entry.calls += 1;
            entry.stats.add_share(c, servers.len());
        }
    }
    top_counts(counts, sort, 10)
}

fn top_counts(
    counts: HashMap<String, CountAcc>,
    sort: SortMode,
    limit: usize,
) -> (Vec<CountMetric>, u64) {
    let invocations = counts.values().map(|acc| acc.calls).sum();
    let mut rows: Vec<(String, CountAcc)> = counts.into_iter().collect();
    rows.sort_by(|a, b| compare_labeled_stats(&a.1.stats, &b.1.stats, &a.0, &b.0, sort));
    let max = max_primary_value(rows.iter().map(|row| &row.1.stats), sort);
    let total = rows.len();
    let ranked = rows
        .into_iter()
        .take(limit)
        .enumerate()
        .map(|(idx, (name, acc))| CountMetric {
            name: leak(name),
            calls: acc.calls,
            value: sort_bar_value(&acc.stats, sort, max, idx, total),
        })
        .collect();
    (ranked, invocations)
}

/// Distinct absolute project roots seen in the calls, newest first, bounded
/// so the setup scan stays a handful of small file reads.
fn active_project_roots(calls: &[&ParsedCall]) -> Vec<std::path::PathBuf> {
    const MAX_ROOTS: usize = 25;
    let mut newest: HashMap<&str, Option<chrono::DateTime<chrono::Utc>>> = HashMap::new();
    for call in calls {
        if !call.project.starts_with('/') && !call.project.contains(":\\") {
            continue;
        }
        let entry = newest.entry(call.project.as_str()).or_default();
        if call.timestamp > *entry {
            *entry = call.timestamp;
        }
    }
    let mut roots: Vec<(&str, Option<chrono::DateTime<chrono::Utc>>)> =
        newest.into_iter().collect();
    roots.sort_by_key(|root| std::cmp::Reverse(root.1));
    roots
        .into_iter()
        .take(MAX_ROOTS)
        .map(|(project, _)| std::path::PathBuf::from(project))
        .filter(|path| path.is_dir())
        .collect()
}

fn totals_for(calls: &[&ParsedCall]) -> PeriodTotals {
    let mut totals = PeriodTotals::default();
    let mut sessions = std::collections::HashSet::new();
    for call in calls {
        totals.cost_usd += call.cost_usd;
        totals.calls += 1;
        totals.input_tokens += call.input_tokens;
        totals.output_tokens += call.output_tokens;
        totals.cache_read_tokens += call.cache_read_input_tokens;
        totals.cache_write_tokens += call.cache_creation_input_tokens;
        if let Some(key) = session_key(call) {
            sessions.insert(key);
        }
    }
    totals.sessions = sessions.len() as u64;
    totals
}

pub(crate) fn session_key(call: &ParsedCall) -> Option<String> {
    if call.session_id.is_empty() {
        None
    } else {
        Some(format!("{}:{}", call.tool, call.session_id))
    }
}

fn scale(value: f64, max: f64) -> u64 {
    if max <= 0.0 {
        return 0;
    }
    let v = (value / max * 100.0).round() as i64;
    v.clamp(1, 100) as u64
}

fn format_int(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*b as char);
    }
    out
}

fn format_compact(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "tokenuse-ingest-{}-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                seq,
                name
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn mk_call(tool: &'static str, ts: &str, cost: f64) -> ParsedCall {
        ParsedCall {
            tool,
            timestamp: DateTime::parse_from_rfc3339(ts)
                .ok()
                .map(|d| d.with_timezone(&chrono::Utc)),
            cost_usd: cost,
            session_id: "s1".into(),
            project: "/Users/me/Code/widgets".into(),
            model: "claude-opus-4-7".into(),
            ..ParsedCall::default()
        }
    }

    #[test]
    fn tool_page_matches_full_dashboard_for_active_and_empty_tools() {
        let now = Utc::now().to_rfc3339();
        let mut other = mk_call("codex", &now, 2.0);
        other.model = "gpt-5".into();
        let data = Ingested {
            calls: vec![mk_call("claude-code", &now, 4.0), other],
            limits: Vec::new(),
        };
        let currency = CurrencyFormatter::usd();
        for tool in [Tool::Codex, Tool::ClaudeCode, Tool::Cursor] {
            for sort in [SortMode::Spend, SortMode::Date, SortMode::Tokens] {
                let full = data.dashboard(
                    Period::AllTime,
                    tool,
                    &ProjectFilter::All,
                    &ModelFilter::All,
                    sort,
                    &currency,
                );
                let focused = data.tool_dashboard(Period::AllTime, tool, sort, &currency);
                assert_eq!(
                    serde_json::to_value(focused).unwrap(),
                    serde_json::to_value(ToolDashboard::from(full)).unwrap(),
                );
            }
        }
    }

    #[test]
    fn project_page_matches_coach_including_headless_exclusion() {
        let mut call = mk_call("claude-code", "2026-06-20T16:45:00Z", 0.99);
        call.user_message = "Update the index".into();
        call.timestamp_quality = crate::tools::TimestampQuality::Exact;
        let project = ProjectFilter::Selected {
            identity: project_identity(&call.project),
            label: "widgets".into(),
        };
        let mut headless = call.clone();
        headless.interaction_mode = crate::tools::InteractionMode::Headless;
        headless.session_id = "headless".into();
        let mut other = call.clone();
        other.project = "/Users/me/Code/other".into();
        let data = Ingested {
            calls: vec![other, headless, call],
            limits: Vec::new(),
        };
        let report = data.coach(Period::AllTime, Tool::All, &project, &Default::default());
        assert_eq!(report.projects.len(), 1);
        assert_eq!(
            serde_json::to_value(data.project_metrics(Period::AllTime, &project)).unwrap(),
            serde_json::to_value((report.output, report.projects.first())).unwrap(),
        );
    }

    #[test]
    fn model_filter_scopes_dashboard_and_folds_dated_ids() {
        let now = chrono::Utc::now().to_rfc3339();
        let mut opus_dated = mk_call("claude-code", &now, 2.0);
        opus_dated.model = "claude-opus-4-7-20250115".into();
        opus_dated.session_id = "s-opus".into();
        let opus = mk_call("claude-code", &now, 1.0);
        let mut gpt = mk_call("codex", &now, 4.0);
        gpt.model = "gpt-5".into();
        gpt.session_id = "s-gpt".into();

        let ingested = Ingested {
            calls: vec![opus_dated, opus, gpt],
            limits: Vec::new(),
        };
        let canonical = crate::models::resolve("claude-code", "claude-opus-4-7").canonical_id;
        let filter = ModelFilter::Selected {
            canonical_id: canonical,
            label: "Opus".into(),
        };
        let usd = CurrencyFormatter::usd();
        let scoped = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &filter,
            SortMode::Spend,
            &usd,
        );

        // Both raw opus ids fold into the canonical row; the gpt call is out.
        assert_eq!(scoped.summary.cost, "$3.00");
        assert_eq!(scoped.summary.calls, "2");
        assert_eq!(scoped.models.len(), 1);

        let sessions = ingested.session_options(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &filter,
            SortMode::Spend,
            &usd,
        );
        assert_eq!(sessions.len(), 2);
        assert!(sessions
            .iter()
            .all(|option| option.key.contains("s-opus") || option.key.contains("s1")));
    }

    #[test]
    fn model_detail_sums_token_buckets_and_flags_fallback() {
        let now = chrono::Utc::now().to_rfc3339();
        let mut first = mk_call("claude-code", &now, 2.0);
        first.input_tokens = 100;
        first.output_tokens = 50;
        first.cache_read_input_tokens = 500;
        first.cache_creation_input_tokens = 40;
        let mut second = mk_call("claude-code", &now, 1.0);
        second.input_tokens = 30;
        second.output_tokens = 20;
        second.cache_read_input_tokens = 100;
        second.cache_creation_input_tokens = 10;
        let mut other = mk_call("codex", &now, 4.0);
        other.model = "gpt-5".into();
        other.input_tokens = 9_999;

        let ingested = Ingested {
            calls: vec![first, second, other],
            limits: Vec::new(),
        };
        let canonical = crate::models::resolve("claude-code", "claude-opus-4-7").canonical_id;
        let usd = CurrencyFormatter::usd();
        let detail = ingested
            .model_detail(Period::AllTime, &canonical, &usd)
            .expect("model has calls in period");

        assert_eq!(detail.composition.input, 130);
        assert_eq!(detail.composition.output, 70);
        assert_eq!(detail.composition.cache_read, 600);
        assert_eq!(detail.composition.cache_write, 50);
        assert_eq!(detail.pricing.avg_cost_per_call, "$1.50");
        assert!(!detail.pricing.fallback);
        assert_ne!(detail.pricing.input_per_mtok, "-");

        // A proxy-renamed model no book knows falls back — the panel says so.
        let mut proxy = mk_call("claude-code", &now, 1.0);
        proxy.model = "my-proxy-model-9000".into();
        let proxy_canonical =
            crate::models::resolve("claude-code", "my-proxy-model-9000").canonical_id;
        let proxied = Ingested {
            calls: vec![proxy],
            limits: Vec::new(),
        };
        let proxy_detail = proxied
            .model_detail(Period::AllTime, &proxy_canonical, &usd)
            .expect("proxy model has calls");
        assert!(proxy_detail.pricing.fallback);

        // No calls for the model in the period: no detail payload.
        assert!(ingested
            .model_detail(Period::AllTime, "never-used-model", &usd)
            .is_none());
    }

    #[test]
    fn fallback_priced_models_flag_unknown_models_and_skip_synthetic() {
        let now = chrono::Utc::now().to_rfc3339();
        let known = mk_call("claude-code", &now, 1.0);
        let mut unknown = mk_call("claude-code", &now, 1.0);
        unknown.model = "my-proxy-model-9000".into();
        let mut synthetic = mk_call("claude-code", &now, 0.0);
        synthetic.model = "<synthetic>".into();

        let calls = [&known, &unknown, &synthetic];
        let rows = super::fallback_priced_models(&calls);

        assert_eq!(rows, vec!["Claude · my-proxy-model-9000"]);
    }

    #[test]
    fn period_totals_sum_numeric_buckets_and_tool_qualified_sessions() {
        let now = chrono::Utc::now();
        let mut recent = mk_call("claude-code", &now.to_rfc3339(), 1.5);
        recent.input_tokens = 100;
        recent.output_tokens = 50;
        recent.cache_read_input_tokens = 1000;
        recent.cache_creation_input_tokens = 20;
        let mut codex_recent = mk_call("codex", &now.to_rfc3339(), 0.5);
        codex_recent.input_tokens = 10;
        // Same raw session id as the claude call: sessions stay tool-qualified.
        codex_recent.session_id = "s1".into();
        let old = mk_call("claude-code", "2020-01-01T00:00:00Z", 99.0);

        let ingested = Ingested {
            calls: vec![recent, codex_recent, old],
            limits: Vec::new(),
        };

        let totals = ingested.period_totals(Period::Last24Hours);
        assert_eq!(totals.calls, 2, "old call is outside the rolling window");
        assert!((totals.cost_usd - 2.0).abs() < 1e-9);
        assert_eq!(totals.sessions, 2, "sessions are tool-qualified");
        assert_eq!(totals.input_tokens, 110);
        assert_eq!(totals.output_tokens, 50);
        assert_eq!(totals.cache_read_tokens, 1000);
        assert_eq!(totals.cache_write_tokens, 20);

        let by_tool = ingested.tool_totals(Period::Last24Hours);
        assert_eq!(by_tool.len(), 2);
        assert_eq!(by_tool[0].0, "Claude", "sorted by cost descending");
        assert!((by_tool[0].1.cost_usd - 1.5).abs() < 1e-9);
        assert_eq!(by_tool[1].0, "Codex");
    }

    fn mk_project_call(
        tool: &'static str,
        session_id: &str,
        project: &str,
        cost: f64,
    ) -> ParsedCall {
        ParsedCall {
            tool,
            timestamp: DateTime::parse_from_rfc3339("2026-04-29T08:00:00Z")
                .ok()
                .map(|d| d.with_timezone(&chrono::Utc)),
            cost_usd: cost,
            session_id: session_id.into(),
            project: project.into(),
            model: "test-model".into(),
            ..ParsedCall::default()
        }
    }

    fn mk_limit(
        id: &str,
        name: Option<&str>,
        observed_at: &str,
        primary_used: f64,
        secondary_used: f64,
    ) -> LimitSnapshot {
        mk_limit_for_tool("codex", id, name, observed_at, primary_used, secondary_used)
    }

    fn mk_limit_for_tool(
        tool: &'static str,
        id: &str,
        name: Option<&str>,
        observed_at: &str,
        primary_used: f64,
        secondary_used: f64,
    ) -> LimitSnapshot {
        LimitSnapshot {
            tool,
            limit_id: id.into(),
            limit_name: name.map(Into::into),
            plan_type: Some("prolite".into()),
            observed_at: DateTime::parse_from_rfc3339(observed_at)
                .ok()
                .map(|d| d.with_timezone(&chrono::Utc)),
            primary: Some(LimitWindow {
                used_percent: primary_used,
                window_minutes: 300,
                resets_at: DateTime::parse_from_rfc3339("2026-04-29T15:47:00Z")
                    .ok()
                    .map(|d| d.with_timezone(&chrono::Utc)),
            }),
            secondary: Some(LimitWindow {
                used_percent: secondary_used,
                window_minutes: 10080,
                resets_at: DateTime::parse_from_rfc3339("2026-05-05T06:00:00Z")
                    .ok()
                    .map(|d| d.with_timezone(&chrono::Utc)),
            }),
            credits: None,
            rate_limit_reached_type: None,
        }
    }

    /// Contemporaneous with the mk_limit fixtures (resets 2026-04-29 and
    /// 2026-05-05), so fixture rows render fresh rather than stale/hidden.
    fn fixed_now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-04-29T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn mk_recent_call(tool: &'static str, cost: f64, input_tokens: u64) -> ParsedCall {
        ParsedCall {
            tool,
            timestamp: Some(chrono::Utc::now()),
            cost_usd: cost,
            input_tokens,
            session_id: "recent".into(),
            project: "/Users/me/Code/widgets".into(),
            model: "test-model".into(),
            ..ParsedCall::default()
        }
    }

    fn mk_timed_call(
        tool: &'static str,
        session_id: &str,
        timestamp: DateTime<Local>,
        cost: f64,
    ) -> ParsedCall {
        ParsedCall {
            tool,
            timestamp: Some(timestamp.with_timezone(&chrono::Utc)),
            cost_usd: cost,
            session_id: session_id.into(),
            project: "/Users/me/Code/widgets".into(),
            model: "test-model".into(),
            ..ParsedCall::default()
        }
    }

    fn mk_sort_call(
        tool: &'static str,
        session_id: &str,
        project: &str,
        model: &str,
        ts: &str,
        cost: f64,
        input_tokens: u64,
    ) -> ParsedCall {
        ParsedCall {
            tool,
            timestamp: DateTime::parse_from_rfc3339(ts)
                .ok()
                .map(|d| d.with_timezone(&chrono::Utc)),
            cost_usd: cost,
            input_tokens,
            session_id: session_id.into(),
            project: project.into(),
            model: model.into(),
            ..ParsedCall::default()
        }
    }

    #[test]
    fn rolling_24_hours_filters_correctly() {
        use chrono::TimeZone;
        let now = Local.with_ymd_and_hms(2026, 4, 29, 12, 0, 0).unwrap();
        let now_utc = now.with_timezone(&chrono::Utc);
        let same_day = ParsedCall {
            timestamp: Some(now_utc - Duration::hours(4)),
            ..mk_call("claude-code", "2026-04-29T08:00:00Z", 1.0)
        };
        let previous_day_within_24h = ParsedCall {
            timestamp: Some(now_utc - Duration::hours(23)),
            ..mk_call("claude-code", "2026-04-28T13:00:00Z", 1.0)
        };
        let previous_day_outside_24h = ParsedCall {
            timestamp: Some(now_utc - Duration::hours(25)),
            ..mk_call("claude-code", "2026-04-28T08:00:00Z", 1.0)
        };
        let future = ParsedCall {
            timestamp: Some(now_utc + Duration::minutes(1)),
            ..mk_call("claude-code", "2026-04-29T12:01:00Z", 1.0)
        };
        assert!(in_period(&same_day, Period::Last24Hours, now));
        assert!(in_period(
            &previous_day_within_24h,
            Period::Last24Hours,
            now
        ));
        assert!(!in_period(
            &previous_day_outside_24h,
            Period::Last24Hours,
            now
        ));
        assert!(!in_period(&future, Period::Last24Hours, now));
        assert!(in_period(&previous_day_outside_24h, Period::Week, now));
    }

    #[test]
    fn today_starts_at_local_midnight_and_plots_only_elapsed_hours() {
        let now = Local.with_ymd_and_hms(2026, 4, 29, 9, 40, 0).unwrap();
        let at = |day, hour, minute| {
            let time = Local
                .with_ymd_and_hms(2026, 4, day, hour, minute, 0)
                .unwrap();
            mk_timed_call("codex", "one", time, 2.0)
        };
        let midnight = at(29, 0, 0);
        let latest = at(29, 9, 5);
        // Inside the rolling 24 hours, outside the calendar day.
        let yesterday = at(28, 23, 59);
        let future = at(29, 9, 41);
        assert!(in_period(&midnight, Period::Today, now));
        assert!(in_period(&latest, Period::Today, now));
        assert!(!in_period(&yesterday, Period::Today, now));
        assert!(in_period(&yesterday, Period::Last24Hours, now));
        assert!(!in_period(&future, Period::Today, now));
        assert!(!in_period(&ParsedCall::default(), Period::Today, now));

        let usd = CurrencyFormatter::usd();
        let calls = [&midnight, &latest];
        let (hours, weeks) = aggregate_activity_timeline(&calls, Period::Today, now, &usd);
        assert!(weeks.is_empty());
        assert_eq!(hours.len(), 10);
        assert_eq!((hours[0].label, hours[0].calls), ("00h", 1));
        assert_eq!((hours[9].label, hours[9].calls), ("09h", 1));
        assert!(hours[1..9].iter().all(|hour| hour.calls == 0));

        let stacks = build_analytics(&calls, &usd, Period::Today, now).daily_by_tool;
        assert_eq!(
            stacks.iter().map(|s| s.day).collect::<Vec<_>>(),
            ["00h", "09h"]
        );
    }

    #[test]
    fn project_labels_use_leaf_names_when_unique() {
        let raw = "/Users/me/Code/ai-commit-dev".to_string();
        let labels = project_label_lookup([&raw]);

        assert_eq!(
            labels.get("/Users/me/Code/ai-commit-dev").unwrap(),
            "ai-commit-dev"
        );
    }

    #[test]
    fn analytics_stack_buckets_by_hour_for_the_rolling_24h_period() {
        // Wall-clock-relative fixtures: the Today filter is a rolling window
        // ending now.
        let now = chrono::Utc::now();
        let calls: Vec<ParsedCall> = [1i64, 2]
            .into_iter()
            .map(|hours_ago| ParsedCall {
                tool: "claude-code",
                timestamp: Some(now - Duration::hours(hours_ago)),
                cost_usd: 1.0,
                ..ParsedCall::default()
            })
            .collect();
        let ingested = Ingested {
            calls,
            limits: Vec::new(),
        };

        let hourly = ingested.analytics(
            Period::Last24Hours,
            Tool::All,
            &ProjectFilter::All,
            &CurrencyFormatter::usd(),
        );
        assert_eq!(hourly.daily_by_tool.len(), 2, "one stack per active hour");
        assert!(hourly
            .daily_by_tool
            .iter()
            .all(|row| row.day.ends_with('h') && row.day.len() == 3));

        let daily = ingested.analytics(
            Period::Week,
            Tool::All,
            &ProjectFilter::All,
            &CurrencyFormatter::usd(),
        );
        assert!(
            daily.daily_by_tool.len() <= 2,
            "daily buckets collapse the same calls into at most two days"
        );
        assert!(daily
            .daily_by_tool
            .iter()
            .all(|row| row.day.contains('-') && !row.day.ends_with('h')));
    }

    #[test]
    fn plan_value_derives_price_from_detected_sku() {
        // Month costs compare against the wall clock, so the fixture call
        // must be stamped "now" rather than at the fixed test date.
        let now = chrono::Utc::now();
        let call = ParsedCall {
            tool: "codex",
            timestamp: Some(now),
            cost_usd: 96.0,
            ..ParsedCall::default()
        };
        let limit = LimitSnapshot {
            plan_type: Some("plus".into()),
            ..mk_limit("codex", None, &now.to_rfc3339(), 10.0, 5.0)
        };
        let ingested = Ingested {
            calls: vec![call],
            limits: vec![limit],
        };

        let data = ingested.limits(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
        );
        let codex = data
            .sections
            .iter()
            .find(|section| section.tool == "Codex")
            .unwrap();
        let plan_value = codex.plan_value.as_ref().expect("plus SKU has a price");
        assert_eq!(plan_value.price, "$20.00");
        assert_eq!(plan_value.month_cost, "$96.00");
        assert_eq!(plan_value.multiple, "4.8×");

        // No configured price and no priced SKU → no plan value.
        let claude = data
            .sections
            .iter()
            .find(|section| section.tool == "Claude Code")
            .unwrap();
        assert!(claude.plan_value.is_none());
    }

    #[test]
    fn plan_value_prefers_configured_price_over_detected_sku() {
        let now = chrono::Utc::now();
        let call = ParsedCall {
            tool: "codex",
            timestamp: Some(now),
            cost_usd: 96.0,
            ..ParsedCall::default()
        };
        let limit = LimitSnapshot {
            plan_type: Some("plus".into()),
            ..mk_limit("codex", None, &now.to_rfc3339(), 10.0, 5.0)
        };
        let ingested = Ingested {
            calls: vec![call],
            limits: vec![limit],
        };
        let mut plan_prices = BTreeMap::new();
        plan_prices.insert("codex".to_string(), 200.0);
        // A configured price also unlocks tools with no detected SKU at all.
        plan_prices.insert("claude-code".to_string(), 100.0);

        let data = ingested.limits(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &plan_prices,
        );
        let codex = data
            .sections
            .iter()
            .find(|section| section.tool == "Codex")
            .unwrap();
        let plan_value = codex.plan_value.as_ref().expect("configured price");
        assert_eq!(plan_value.price, "$200.00");
        assert_eq!(plan_value.multiple, "0.5×");

        let claude = data
            .sections
            .iter()
            .find(|section| section.tool == "Claude Code")
            .unwrap();
        let claude_value = claude.plan_value.as_ref().expect("configured price");
        assert_eq!(claude_value.price, "$100.00");
        assert_eq!(
            claude_value.month_cost,
            CurrencyFormatter::usd().format_money(0.0)
        );
        assert_eq!(claude_value.multiple, "0.0×");
    }

    #[test]
    fn limits_use_latest_snapshot_and_flatten_windows() {
        let ingested = Ingested {
            calls: Vec::new(),
            limits: vec![
                mk_limit("codex", None, "2026-04-29T08:00:00Z", 80.0, 40.0),
                mk_limit("codex", None, "2026-04-29T09:00:00Z", 17.0, 6.0),
            ],
        };

        let data = ingested.limits_at(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            fixed_now(),
        );

        let codex = data
            .sections
            .iter()
            .find(|section| section.tool == "Codex")
            .unwrap();
        assert_eq!(codex.limits.len(), 2);
        assert_eq!(codex.limits[0].tool, "Codex");
        assert_eq!(codex.limits[0].scope, "Codex");
        assert_eq!(codex.limits[0].window, "5h");
        assert_eq!(codex.limits[0].used, 17);
        assert_eq!(codex.limits[0].left, "83% left");
        assert_eq!(codex.limits[0].plan, "Pro Lite");
        assert!(!codex.limits[0].stale);
        assert_eq!(codex.limits[0].as_of, "-");
        assert_eq!(codex.limits[1].window, "weekly");
        assert_eq!(codex.limits[1].used, 6);
        assert_eq!(codex.limits[1].left, "94% left");
        assert_eq!(data.sections.len(), 6);
        assert_eq!(data.sections[0].tool, "Codex");
        assert_eq!(data.sections[1].tool, "Claude Code");
    }

    #[test]
    fn tool_availability_includes_old_history_and_limit_only_tools() {
        let data = Ingested {
            calls: vec![mk_call("claude-code", "2020-04-28T08:00:00Z", 0.0)],
            limits: vec![mk_limit("codex", None, "2026-04-29T08:00:00Z", 17.0, 6.0)],
        }
        .limits_at(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            fixed_now(),
        );
        assert_eq!(data.sections.iter().filter(|row| row.has_data).count(), 2);
        for row in data.sections {
            assert_eq!(row.usage.calls, 0);
            assert_eq!(row.has_data, matches!(row.tool, "Claude Code" | "Codex"));
        }
    }

    #[test]
    fn limits_keep_model_specific_rows_and_honor_tool_filter() {
        let ingested = Ingested {
            calls: Vec::new(),
            limits: vec![
                mk_limit("codex", None, "2026-04-29T08:00:00Z", 17.0, 6.0),
                mk_limit(
                    "codex_bengalfox",
                    Some("GPT-5.3-Codex-Spark"),
                    "2026-04-29T08:01:00Z",
                    0.0,
                    0.0,
                ),
            ],
        };

        let codex = ingested.limits_at(
            Tool::Codex,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            fixed_now(),
        );
        let claude = ingested.limits_at(
            Tool::ClaudeCode,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            fixed_now(),
        );

        let codex_section = codex
            .sections
            .iter()
            .find(|section| section.tool == "Codex")
            .unwrap();
        let claude_section = claude
            .sections
            .iter()
            .find(|section| section.tool == "Claude Code")
            .unwrap();
        assert_eq!(codex_section.limits.len(), 4);
        assert!(codex
            .sections
            .iter()
            .flat_map(|section| section.limits.iter())
            .any(|row| row.scope == "GPT-5.3-Codex-Spark"));
        assert!(claude_section.limits.is_empty());
        assert_eq!(claude.sections[0].tool, "Codex");
        assert_eq!(claude.sections.len(), 6);
    }

    #[test]
    fn non_codex_limit_rows_attach_to_their_usage_sections() {
        let ingested = Ingested {
            calls: Vec::new(),
            limits: vec![
                mk_limit_for_tool(
                    "claude-code",
                    "claude-code",
                    None,
                    "2026-04-29T08:00:00Z",
                    42.0,
                    12.0,
                ),
                mk_limit_for_tool(
                    "copilot",
                    "copilot",
                    Some("Premium Interactions"),
                    "2026-04-29T08:01:00Z",
                    68.0,
                    0.0,
                ),
            ],
        };

        let data = ingested.limits_at(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            fixed_now(),
        );
        let claude = data
            .sections
            .iter()
            .find(|section| section.tool == "Claude Code")
            .unwrap();
        let copilot = data
            .sections
            .iter()
            .find(|section| section.tool == "Copilot")
            .unwrap();

        assert_eq!(claude.limits.len(), 2);
        assert_eq!(claude.limits[0].scope, "Claude");
        assert_eq!(copilot.limits.len(), 2);
        assert_eq!(copilot.limits[0].scope, "Premium Interactions");
    }

    #[test]
    fn copilot_credit_details_reach_the_shared_usage_view() {
        let mut limit = mk_limit_for_tool(
            "copilot",
            "premium_interactions",
            Some("AI Credits"),
            "2026-07-11T08:01:00Z",
            8.6,
            0.0,
        );
        limit.secondary = None;
        limit.plan_type = Some("copilot_pro".into());
        let legacy = limit.clone();
        limit.credits = Some(crate::tools::LimitCredits {
            has_credits: true,
            unlimited: false,
            balance: Some(1_372.0),
            total: Some(1_500.0),
            additional_usage: Some(false),
        });
        let data = Ingested {
            calls: Vec::new(),
            limits: vec![legacy, limit],
        }
        .limits_at(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            fixed_now(),
        );

        let copilot = data
            .sections
            .iter()
            .find(|section| section.tool == "Copilot")
            .unwrap();
        let row = &copilot.limits[0];

        assert_eq!(row.scope, "AI Credits");
        assert_eq!(row.used, 9);
        assert_eq!(row.used_credits, Some(128.0));
        assert_eq!(row.remaining_credits, Some(1_372.0));
        assert_eq!(row.total_credits, Some(1_500.0));
        assert_eq!(row.plan, "Copilot Pro");
        assert_eq!(row.additional_usage, Some(false));
    }

    fn codex_limit_rows(data: &crate::data::LimitsData) -> &[crate::data::LimitMetric] {
        &data
            .sections
            .iter()
            .find(|section| section.tool == "Codex")
            .unwrap()
            .limits
    }

    #[test]
    fn limit_rows_go_stale_once_their_reset_passes() {
        let ingested = Ingested {
            calls: Vec::new(),
            limits: vec![mk_limit("codex", None, "2026-04-29T08:00:00Z", 17.0, 6.0)],
        };
        // Primary reset 2026-04-29T15:47 has passed; secondary (2026-05-05)
        // has not.
        let now = DateTime::parse_from_rfc3339("2026-04-30T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let data = ingested.limits_at(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            now,
        );

        let rows = codex_limit_rows(&data);
        assert_eq!(rows.len(), 2);
        assert!(rows[0].stale, "5h window reset already passed");
        assert!(rows[0].as_of.contains("Apr"), "as_of was {}", rows[0].as_of);
        assert!(!rows[1].stale, "weekly window reset is still ahead");
        assert_eq!(rows[1].as_of, "-");
    }

    #[test]
    fn limit_rows_hide_a_week_after_their_reset() {
        let ingested = Ingested {
            calls: Vec::new(),
            limits: vec![mk_limit("codex", None, "2026-04-29T08:00:00Z", 17.0, 6.0)],
        };
        // Primary reset + 7d = 2026-05-06 (hidden); secondary reset + 7d =
        // 2026-05-12 (still visible, stale).
        let now = DateTime::parse_from_rfc3339("2026-05-07T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let data = ingested.limits_at(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            now,
        );

        let rows = codex_limit_rows(&data);
        assert_eq!(rows.len(), 1, "expired 5h window should be hidden");
        assert_eq!(rows[0].window, "weekly");
        assert!(rows[0].stale);
    }

    #[test]
    fn no_reset_rows_dim_after_a_week_and_hide_after_two() {
        let mut limit = mk_limit("codex", None, "2026-04-29T08:00:00Z", 17.0, 0.0);
        limit.primary = limit.primary.map(|window| LimitWindow {
            resets_at: None,
            ..window
        });
        limit.secondary = None;
        let ingested = Ingested {
            calls: Vec::new(),
            limits: vec![limit],
        };
        let currency = CurrencyFormatter::usd();

        let fresh_now = DateTime::parse_from_rfc3339("2026-05-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let fresh = ingested.limits_at(
            Tool::All,
            SortMode::Spend,
            &currency,
            &BTreeMap::new(),
            fresh_now,
        );
        assert!(!codex_limit_rows(&fresh)[0].stale);

        let stale_now = DateTime::parse_from_rfc3339("2026-05-07T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let stale = ingested.limits_at(
            Tool::All,
            SortMode::Spend,
            &currency,
            &BTreeMap::new(),
            stale_now,
        );
        assert!(codex_limit_rows(&stale)[0].stale);

        let hidden_now = DateTime::parse_from_rfc3339("2026-05-14T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let hidden = ingested.limits_at(
            Tool::All,
            SortMode::Spend,
            &currency,
            &BTreeMap::new(),
            hidden_now,
        );
        assert!(codex_limit_rows(&hidden).is_empty());
    }

    #[test]
    fn rows_without_timestamps_never_go_stale() {
        let mut limit = mk_limit("codex", None, "not-a-timestamp", 17.0, 0.0);
        limit.primary = limit.primary.map(|window| LimitWindow {
            resets_at: None,
            ..window
        });
        limit.secondary = None;
        assert!(limit.observed_at.is_none());
        let ingested = Ingested {
            calls: Vec::new(),
            limits: vec![limit],
        };

        let far_future = DateTime::parse_from_rfc3339("2027-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let data = ingested.limits_at(
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
            far_future,
        );

        let rows = codex_limit_rows(&data);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].stale);
    }

    #[test]
    fn usage_sections_show_today_for_all_tools_sorted_by_usage() {
        let ingested = Ingested {
            calls: vec![
                mk_recent_call("codex", 1.0, 100),
                mk_recent_call("claude-code", 2.0, 200),
                mk_recent_call("cursor", 3.0, 300),
                mk_recent_call("copilot", 4.0, 400),
                mk_recent_call("gemini", 5.0, 500),
                mk_recent_call("muse-code", 6.0, 600),
            ],
            limits: Vec::new(),
        };

        let data = ingested.limits(
            Tool::ClaudeCode,
            SortMode::Tokens,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
        );
        let tools: Vec<&str> = data.sections.iter().map(|row| row.tool).collect();

        assert_eq!(
            tools,
            vec![
                "Muse Code",
                "Antigravity",
                "Copilot",
                "Grok Build",
                "Claude Code",
                "Codex"
            ]
        );
        assert!(data
            .sections
            .iter()
            .all(|section| section.limits.is_empty()));
        assert!(data.sections.iter().all(|section| section.usage.calls == 1));
        assert!(data
            .sections
            .iter()
            .all(|section| section.usage.buckets.last() == Some(&100)));
        let claude = data
            .sections
            .iter()
            .find(|section| section.tool == "Claude Code")
            .unwrap();
        assert_eq!(claude.usage.tokens, "200");
        let hourly = claude.usage.hourly_tokens.as_ref().unwrap();
        assert_eq!(hourly.last(), Some(&200));
        assert_eq!(hourly.len(), data.hours.len());
        assert_eq!(claude.usage.cost, "$2.00");
        assert_eq!(claude.models[0].name, "Test Model");
        assert_eq!(claude.models[0].canonical_id, "test-model");
        assert_eq!(claude.models[0].calls, 1);
    }

    #[test]
    fn usage_sections_start_at_local_midnight_with_one_bucket_per_elapsed_hour() {
        let at = |day, hour, minute| {
            Local
                .with_ymd_and_hms(2026, 4, day, hour, minute, 0)
                .unwrap()
        };
        let call = |time, cost| ParsedCall {
            input_tokens: 100,
            ..mk_timed_call("codex", "one", time, cost)
        };
        let ingested = Ingested {
            calls: vec![
                // Inside the rolling 24 hours, outside the calendar day.
                call(at(28, 23, 59), 8.0),
                call(at(29, 0, 0), 1.0),
                call(at(29, 9, 5), 2.0),
                call(at(29, 9, 30), 2.0),
                call(at(29, 9, 41), 16.0),
            ],
            limits: Vec::new(),
        };
        let section_at = |now: DateTime<Local>| {
            let data = ingested.limits_at(
                Tool::All,
                SortMode::Spend,
                &CurrencyFormatter::usd(),
                &BTreeMap::new(),
                now.with_timezone(&Utc),
            );
            let section = data.sections[0].clone();
            assert_eq!(section.tool, "Codex");
            (data.hours, section)
        };

        let (hours, section) = section_at(at(29, 9, 40));
        assert_eq!(hours.len(), 10);
        assert_eq!((hours[0], hours[9]), ("00:00", "09:00"));
        let hourly = section.usage.hourly_tokens.unwrap();
        assert_eq!(hourly, [100, 0, 0, 0, 0, 0, 0, 0, 0, 200]);
        assert_eq!(section.usage.buckets, [50, 0, 0, 0, 0, 0, 0, 0, 0, 100]);
        assert_eq!((section.usage.calls, section.usage.cost), (3, "$5.00"));

        // The first hour of the day holds one bucket, not yesterday's tail.
        let (hours, section) = section_at(at(29, 0, 20));
        assert_eq!(hours, ["00:00"]);
        assert_eq!(section.usage.hourly_tokens.unwrap(), [100]);
        assert_eq!(section.usage.calls, 1);
    }

    #[test]
    fn dashboard_sort_modes_order_usage_backed_rows() {
        let ingested = Ingested {
            calls: vec![
                mk_sort_call(
                    "codex",
                    "spend",
                    "/Users/me/Code/spend",
                    "spend-model",
                    "2026-04-01T08:00:00Z",
                    10.0,
                    100,
                ),
                mk_sort_call(
                    "codex",
                    "date",
                    "/Users/me/Code/date",
                    "date-model",
                    "2026-04-29T08:00:00Z",
                    5.0,
                    200,
                ),
                mk_sort_call(
                    "codex",
                    "tokens",
                    "/Users/me/Code/tokens",
                    "tokens-model",
                    "2026-04-15T08:00:00Z",
                    1.0,
                    1_000,
                ),
            ],
            limits: Vec::new(),
        };

        let spend = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        let date = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Date,
            &CurrencyFormatter::usd(),
        );
        let tokens = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Tokens,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(spend.projects[0].name, "spend");
        assert_eq!(date.projects[0].name, "date");
        assert_eq!(tokens.projects[0].name, "tokens");
        assert_eq!(spend.daily[0].day, "04-01");
        assert_eq!(date.daily[0].day, "04-29");
        assert_eq!(tokens.daily[0].day, "04-15");
        // Daily timeline now fills the full date range, so look up the
        // active days by label rather than asserting fixed indices —
        // empty days in between render as baseline ticks (value <= 1).
        let by_label = |label: &str| -> &ActivityMetric {
            tokens
                .activity_timeline
                .iter()
                .find(|row| row.label == label)
                .unwrap_or_else(|| panic!("missing activity row {label}"))
        };
        assert_eq!(by_label("04-01").value, 100);
        assert_eq!(by_label("04-15").value, 10);
        assert_eq!(by_label("04-29").value, 50);
        assert!(tokens.activity_timeline.len() >= 29);
        assert_eq!(tokens.activity_timeline.first().unwrap().label, "04-01");
        assert_eq!(spend.models[0].name, "Spend Model");
        assert_eq!(date.models[0].name, "Date Model");
        assert_eq!(tokens.models[0].name, "Tokens Model");
        assert_eq!(spend.sessions[0].project, "spend");
        assert_eq!(date.sessions[0].project, "date");
        assert_eq!(tokens.sessions[0].project, "tokens");
    }

    #[test]
    fn long_timelines_keep_empty_weeks_and_sum_raw_spend_across_months() {
        let now = Local.with_ymd_and_hms(2026, 4, 8, 12, 0, 0).unwrap();
        let calls = [
            mk_call("codex", "2025-12-31T12:00:00Z", 0.006),
            mk_call("codex", "2026-01-01T12:00:00Z", 0.006),
            mk_call("codex", "2026-04-08T12:00:00Z", 2.0),
        ];
        let refs = calls.iter().collect::<Vec<_>>();
        let usd = CurrencyFormatter::usd();
        let analytics = build_analytics(&refs, &usd, Period::AllTime, now);
        let weeks = &analytics.activity_weeks;
        assert_eq!(weeks.first().unwrap().cost, "$0.01");
        assert_eq!(weeks[0].calls, 2);
        assert_eq!(weeks[0].cost_usd, Some(0.012));
        assert_eq!(weeks[1].cost_usd, Some(0.0));
        assert_eq!(weeks[1].calls, 0);
        assert_eq!(weeks.last().unwrap().value, 100);
        assert_eq!(weeks.iter().map(|w| w.calls).sum::<u64>(), 3);
        let dashboard = build_dashboard(&refs, Period::AllTime, now, SortMode::Spend, &usd);
        assert_eq!(
            serde_json::to_value(&dashboard.activity_timeline).unwrap(),
            serde_json::to_value(&analytics.activity_timeline).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&dashboard.activity_weeks).unwrap(),
            serde_json::to_value(weeks).unwrap()
        );
        assert!(
            aggregate_activity_timeline(&refs[2..], Period::AllTime, now, &usd)
                .1
                .is_empty()
        );
    }

    #[test]
    fn undated_calls_count_toward_totals_but_not_chart_intervals() {
        let now = Local.with_ymd_and_hms(2026, 4, 8, 12, 0, 0).unwrap();
        let dated = mk_call("codex", "2026-04-07T12:00:00Z", 1.0);
        let mut undated = dated.clone();
        undated.timestamp = None;
        let data = build_analytics(
            &[&dated, &undated],
            &CurrencyFormatter::usd(),
            Period::AllTime,
            now,
        );
        assert_eq!(data.summary.calls, "2");
        assert_eq!(data.summary.cost, "$2.00");
        assert_eq!(
            data.activity_timeline.iter().map(|p| p.calls).sum::<u64>(),
            1
        );
        assert_eq!(data.daily_by_tool.len(), 1);
        assert_eq!(data.daily_by_tool[0].day.len(), 10);
        assert_eq!(data.tool_share[0].calls, 2);
    }

    #[test]
    fn short_period_activity_timeline_uses_hourly_buckets() {
        let ingested = Ingested {
            calls: vec![mk_recent_call("codex", 1.0, 100)],
            limits: Vec::new(),
        };

        let today = ingested.dashboard(
            Period::Last24Hours,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        let week = ingested.dashboard(
            Period::Week,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(today.activity_timeline.len(), 24);
        assert_eq!(week.activity_timeline.len(), 24 * 7);
        assert_eq!(today.activity_timeline.last().unwrap().calls, 1);
        assert_eq!(week.activity_timeline.last().unwrap().calls, 1);
    }

    #[test]
    fn early_month_activity_timeline_uses_hourly_buckets() {
        let now = Local
            .with_ymd_and_hms(2026, 5, 2, 15, 30, 0)
            .single()
            .unwrap();
        let calls = [
            mk_timed_call(
                "codex",
                "first",
                Local
                    .with_ymd_and_hms(2026, 5, 1, 8, 15, 0)
                    .single()
                    .unwrap(),
                2.0,
            ),
            mk_timed_call(
                "codex",
                "latest",
                Local
                    .with_ymd_and_hms(2026, 5, 2, 15, 5, 0)
                    .single()
                    .unwrap(),
                4.0,
            ),
        ];
        let refs = calls.iter().collect::<Vec<_>>();
        let data = build_dashboard(
            &refs,
            Period::Month,
            now,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(
            data.activity_timeline.len(),
            hours_since_day_start(now.date_naive().with_day(1).unwrap(), now) as usize
        );
        assert_eq!(data.activity_timeline.first().unwrap().label, "05-01 00h");
        assert_eq!(data.activity_timeline.last().unwrap().label, "05-02 15h");
        assert_eq!(data.activity_timeline.last().unwrap().calls, 1);
    }

    #[test]
    fn mid_month_activity_timeline_returns_to_daily_buckets() {
        let now = Local
            .with_ymd_and_hms(2026, 5, 15, 12, 30, 0)
            .single()
            .unwrap();
        let calls = [
            mk_timed_call(
                "codex",
                "first",
                Local
                    .with_ymd_and_hms(2026, 5, 1, 8, 15, 0)
                    .single()
                    .unwrap(),
                2.0,
            ),
            mk_timed_call(
                "codex",
                "mid",
                Local
                    .with_ymd_and_hms(2026, 5, 15, 12, 5, 0)
                    .single()
                    .unwrap(),
                4.0,
            ),
        ];
        let refs = calls.iter().collect::<Vec<_>>();
        let data = build_dashboard(
            &refs,
            Period::Month,
            now,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        let labels = data
            .activity_timeline
            .iter()
            .map(|row| row.label)
            .collect::<Vec<_>>();
        // Daily timeline fills the full month-to-date range so the
        // ActivityPulse chart spans the actual elapsed time; empty days
        // render as baseline ticks instead of being elided.
        assert_eq!(
            labels,
            vec![
                "05-01", "05-02", "05-03", "05-04", "05-05", "05-06", "05-07", "05-08", "05-09",
                "05-10", "05-11", "05-12", "05-13", "05-14", "05-15"
            ]
        );
        let first = data.activity_timeline.first().unwrap();
        let last = data.activity_timeline.last().unwrap();
        let middle = &data.activity_timeline[7]; // 05-08 — empty day
        assert_eq!(first.calls, 1);
        assert_eq!(last.calls, 1);
        assert_eq!(middle.calls, 0);
        // scale() clamps to [1, 100] when max_cost > 0 so empty days emit
        // value=1; the frontend still renders them as baseline ticks but
        // they're not classed as "empty" — that's fine for the visual.
        assert!(
            middle.value <= 1,
            "empty day should round to a baseline tick, got {}",
            middle.value
        );
    }

    #[test]
    fn count_tables_sort_by_attributed_spend_and_tokens() {
        let mut shared = mk_sort_call(
            "codex",
            "shared",
            "/Users/me/Code/widgets",
            "shared-model",
            "2026-04-29T08:00:00Z",
            9.0,
            900,
        );
        shared.tools = vec!["Alpha".into(), "Beta".into()];
        shared.bash_commands = vec!["alpha run".into(), "beta run".into()];

        let mut single = mk_sort_call(
            "codex",
            "single",
            "/Users/me/Code/widgets",
            "single-model",
            "2026-04-28T08:00:00Z",
            5.0,
            100,
        );
        single.tools = vec!["Gamma".into()];
        single.bash_commands = vec!["gamma run".into()];

        let ingested = Ingested {
            calls: vec![shared, single],
            limits: Vec::new(),
        };

        let spend = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        let tokens = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Tokens,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(spend.tools[0].name, "Gamma");
        assert_eq!(tokens.tools[0].name, "Alpha");
        assert_eq!(spend.commands[0].name, "gamma");
        assert_eq!(tokens.commands[0].name, "alpha");
        assert_eq!(tokens.tools[0].calls, 1);
    }

    #[test]
    fn dashboard_keeps_invocation_totals_before_ranking_limits() {
        let mut call = mk_recent_call("codex", 2.0, 200);
        call.tools = (0..15).map(|i| format!("Tool{i}")).collect();
        call.tools
            .extend((0..12).map(|i| format!("mcp__server{i}__action")));
        call.bash_commands = (0..20).map(|i| format!("cmd{i} arg")).collect();
        let dashboard = build_dashboard(
            &[&call, &call],
            Period::AllTime,
            Local::now(),
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        let totals = dashboard.rank_totals.unwrap();
        assert_eq!(dashboard.commands.len(), 10);
        assert_eq!(dashboard.projects[0].calls, 2);
        assert_eq!(
            (
                totals.calls,
                totals.commands,
                totals.tools,
                totals.mcp_servers
            ),
            (2, 40, 30, 24)
        );
    }

    #[test]
    fn usage_sections_can_sort_by_latest_activity() {
        let now = chrono::Utc::now();
        let mut codex = mk_recent_call("codex", 10.0, 100);
        codex.timestamp = Some(now - chrono::Duration::hours(3));
        let mut cursor = mk_recent_call("cursor", 1.0, 50);
        cursor.timestamp = Some(now - chrono::Duration::minutes(5));

        let ingested = Ingested {
            calls: vec![codex, cursor],
            limits: Vec::new(),
        };

        let data = ingested.limits(
            Tool::All,
            SortMode::Date,
            &CurrencyFormatter::usd(),
            &BTreeMap::new(),
        );

        assert_eq!(data.sections[0].tool, "Grok Build");
        assert_eq!(data.sections[1].tool, "Codex");
    }

    #[test]
    fn session_detail_uses_active_sort_mode() {
        let ingested = Ingested {
            calls: vec![
                mk_sort_call(
                    "other",
                    "s1",
                    "/Users/me/Code/widgets",
                    "spend-model",
                    "2026-04-01T08:00:00Z",
                    10.0,
                    100,
                ),
                mk_sort_call(
                    "other",
                    "s1",
                    "/Users/me/Code/widgets",
                    "date-model",
                    "2026-04-29T08:00:00Z",
                    2.0,
                    200,
                ),
                mk_sort_call(
                    "other",
                    "s1",
                    "/Users/me/Code/widgets",
                    "tokens-model",
                    "2026-04-15T08:00:00Z",
                    1.0,
                    1_000,
                ),
            ],
            limits: Vec::new(),
        };

        let spend = ingested
            .session_detail("other:s1", SortMode::Spend, &CurrencyFormatter::usd())
            .unwrap();
        let date = ingested
            .session_detail("other:s1", SortMode::Date, &CurrencyFormatter::usd())
            .unwrap();
        let tokens = ingested
            .session_detail("other:s1", SortMode::Tokens, &CurrencyFormatter::usd())
            .unwrap();

        assert_eq!(spend.calls[0].model, "Spend Model");
        assert_eq!(date.calls[0].model, "Date Model");
        assert_eq!(tokens.calls[0].model, "Tokens Model");
    }

    #[test]
    fn project_costs_roll_up_across_tools() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "s1", "/Users/me/Code/widgets", 2.0),
                mk_project_call("codex", "s1", "/Users/me/Code/widgets", 3.0),
                mk_project_call("cursor", "s2", "/Users/me/Code/widgets", 5.0),
            ],
            limits: Vec::new(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(data.projects.len(), 1);
        assert_eq!(data.projects[0].name, "widgets");
        assert_eq!(data.projects[0].cost, "$10.00");
        assert_eq!(data.projects[0].sessions, 3);
        assert!(data.projects[0].tool_mix.contains("Grok Build $5.00"));
        assert!(data.projects[0].tool_mix.contains("Codex $3.00"));
        assert!(data.projects[0].tool_mix.contains("Claude $2.00"));
        assert_eq!(data.project_tools.len(), 3);
    }

    #[test]
    fn project_costs_roll_up_claude_codex_real_cwd_with_hyphens() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "s1", "/Users/me/Code/ai-commit-dev", 2.0),
                mk_project_call("codex", "s2", "/Users/me/Code/ai-commit-dev", 3.0),
            ],
            limits: Vec::new(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(data.projects.len(), 1);
        assert_eq!(data.projects[0].name, "ai-commit-dev");
        assert_eq!(data.projects[0].cost, "$5.00");
        assert_eq!(data.project_tools.len(), 2);
    }

    #[test]
    fn session_detail_exposes_modal_call_fields() {
        let mut call = mk_project_call("codex", "s1", "/Users/me/Code/widgets", 1.0);
        call.model = "gpt-5.4".into();
        call.input_tokens = 100;
        call.output_tokens = 50;
        call.cache_read_input_tokens = 20;
        call.cache_creation_input_tokens = 5;
        call.reasoning_tokens = 7;
        call.web_search_requests = 2;
        call.tools = vec!["exec_command".into()];
        call.bash_commands = vec!["cargo test".into()];
        call.user_message = "run the checks\nand show me failures".into();
        let ingested = Ingested {
            calls: vec![call],
            limits: Vec::new(),
        };

        let detail = ingested
            .session_detail("codex:s1", SortMode::Spend, &CurrencyFormatter::usd())
            .unwrap();
        let call = &detail.calls[0];

        assert_eq!(call.reasoning_tokens, 7);
        assert_eq!(call.cache_read_rate, "10%");
        assert_eq!(call.cache_write_rate, "-");
        assert_eq!(call.web_search_requests, 2);
        assert_eq!(call.bash_commands, vec!["cargo test"]);
        assert_eq!(call.prompt_full, "run the checks and show me failures");
        assert_eq!(call.prompt, "run the checks and show me failures");
    }

    #[test]
    fn project_inventory_uses_compact_labels_and_trims_raw_projects() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "s1", "/Users/me/Code/widgets", 2.0),
                mk_project_call("codex", "s2", "/Users/me/Code/widgets", 3.0),
                mk_project_call("codex", "s3", "/Users/me/Code/widgets/", 5.0),
            ],
            limits: Vec::new(),
        };

        let rows = ingested.project_inventory();

        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.project == "widgets"));
        assert!(rows
            .iter()
            .any(|row| row.tool == "Claude" && row.raw_project == "/Users/me/Code/widgets"));
        assert!(rows
            .iter()
            .any(|row| row.tool == "Codex" && row.raw_project == "/Users/me/Code/widgets"));
    }

    #[test]
    fn project_options_are_unique_across_tools() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "s1", "/Users/me/Code/widgets", 2.0),
                mk_project_call("codex", "s2", "/Users/me/Code/widgets", 3.0),
                mk_project_call("codex", "s3", "/Users/me/Code/widgets/", 5.0),
            ],
            limits: Vec::new(),
        };

        let options = ingested.project_options(
            Period::AllTime,
            Tool::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(options.len(), 2);
        assert_eq!(options[0].identity, None);
        assert_eq!(options[0].label, "All");
        assert_eq!(options[1].label, "widgets");
        assert_eq!(options[1].calls, 3);
        assert_eq!(options[1].cost, "$10.00");
    }

    #[test]
    fn project_labels_disambiguate_leaf_collisions_with_shortest_suffixes() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "s1", "/Users/me/Code/tokens", 2.0),
                mk_project_call("codex", "s2", "/Users/me/Code/dvr/tokens", 3.0),
            ],
            limits: Vec::new(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        let names: HashSet<&str> = data.projects.iter().map(|project| project.name).collect();

        assert_eq!(data.projects.len(), 2);
        assert!(names.contains("Code/tokens"));
        assert!(names.contains("dvr/tokens"));
    }

    #[test]
    fn project_identity_uses_existing_git_root_for_nested_cwd() {
        let tmp = TempDir::new("git-root");
        let dvr = tmp.path().join("dvr");
        let nested_dvr = dvr.join("tokens");
        let tokens = tmp.path().join("tokens");
        std::fs::create_dir_all(dvr.join(".git")).unwrap();
        std::fs::create_dir_all(&nested_dvr).unwrap();
        std::fs::create_dir_all(tokens.join(".git")).unwrap();

        let nested_dvr = path_to_project_string(&nested_dvr);
        let dvr = path_to_project_string(&dvr);
        let tokens = path_to_project_string(&tokens);

        assert_eq!(project_identity(&nested_dvr), dvr);

        let ingested = Ingested {
            calls: vec![
                mk_project_call("codex", "s1", &nested_dvr, 2.0),
                mk_project_call("claude-code", "s2", &tokens, 3.0),
            ],
            limits: Vec::new(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        let names: HashSet<&str> = data.projects.iter().map(|project| project.name).collect();
        assert_eq!(data.projects.len(), 2);
        assert!(names.contains("dvr"));
        assert!(names.contains("tokens"));

        let rows = ingested.project_inventory();
        assert!(rows
            .iter()
            .any(|row| row.project == "dvr" && row.raw_project == nested_dvr));
    }

    #[test]
    fn tool_filter_keeps_project_costs_tool_local() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "s1", "/Users/me/Code/widgets", 2.0),
                mk_project_call("codex", "s1", "/Users/me/Code/widgets", 3.0),
                mk_project_call("gemini", "s2", "/Users/me/Code/widgets", 4.0),
            ],
            limits: Vec::new(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::Codex,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(data.projects.len(), 1);
        assert_eq!(data.projects[0].cost, "$3.00");
        assert_eq!(data.projects[0].tool_mix, "Codex $3.00");
        assert_eq!(data.project_tools.len(), 1);
        assert_eq!(data.project_tools[0].tool, "Codex");

        let gemini = ingested.dashboard(
            Period::AllTime,
            Tool::Gemini,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        assert_eq!(gemini.projects.len(), 1);
        assert_eq!(gemini.projects[0].cost, "$4.00");
        assert_eq!(gemini.projects[0].tool_mix, "Antigravity $4.00");
        assert_eq!(gemini.project_tools.len(), 1);
        assert_eq!(gemini.project_tools[0].tool, "Antigravity");
    }

    #[test]
    fn project_filter_applies_before_all_aggregations() {
        let mut widgets = mk_project_call("codex", "s1", "/Users/me/Code/widgets", 2.0);
        widgets.model = "gpt-5".into();
        widgets.tools = vec!["Bash".into(), "mcp__linear__search".into()];
        widgets.bash_commands = vec!["cargo test".into()];

        let mut blog = mk_project_call("claude-code", "s2", "/Users/me/Code/blog", 5.0);
        blog.model = "claude-opus-4-7".into();
        blog.tools = vec!["Read".into(), "mcp__github__search".into()];
        blog.bash_commands = vec!["rg widgets".into()];

        let ingested = Ingested {
            calls: vec![widgets, blog],
            limits: Vec::new(),
        };
        let filter = ProjectFilter::Selected {
            identity: "/Users/me/Code/widgets".into(),
            label: "widgets".into(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &filter,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(data.summary.calls, "1");
        assert_eq!(data.summary.cost, "$2.00");
        assert_eq!(data.projects.len(), 1);
        assert_eq!(data.projects[0].name, "widgets");
        assert_eq!(data.sessions.len(), 1);
        assert_eq!(data.sessions[0].project, "widgets");
        assert_eq!(data.models.len(), 1);
        assert_eq!(data.models[0].name, "GPT-5");
        assert_eq!(data.models[0].cache_rate, "10%");
        assert_eq!(data.tools.len(), 1);
        assert_eq!(data.tools[0].name, "Bash");
        assert_eq!(data.commands.len(), 1);
        assert_eq!(data.commands[0].name, "cargo");
        assert_eq!(data.mcp_servers.len(), 1);
        assert_eq!(data.mcp_servers[0].name, "linear");
    }

    #[test]
    fn session_counts_are_tool_qualified() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "shared", "/Users/me/Code/widgets", 1.0),
                mk_project_call("claude-code", "shared", "/Users/me/Code/widgets", 2.0),
                mk_project_call("codex", "shared", "/Users/me/Code/widgets", 3.0),
            ],
            limits: Vec::new(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(data.summary.sessions, "2");
        assert_eq!(data.projects[0].sessions, 2);
        assert_eq!(data.projects[0].avg_per_session, "$3.00");
    }

    #[test]
    fn project_tool_split_reports_numeric_magnitudes_per_tool() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "s1", "/Users/me/Code/widgets", 6.0),
                mk_project_call("claude-code", "s1", "/Users/me/Code/widgets", 3.0),
                mk_project_call("codex", "s2", "/Users/me/Code/widgets", 3.0),
                mk_project_call("codex", "s9", "/Users/me/Code/other", 99.0),
            ],
            limits: Vec::new(),
        };

        let filter = ProjectFilter::Selected {
            identity: crate::ingest::projects::project_identity("/Users/me/Code/widgets"),
            label: "widgets".into(),
        };
        let rows = ingested.project_tool_split(Period::AllTime, &filter, &CurrencyFormatter::usd());

        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].key, "claude-code");
        assert_eq!(rows[0].label, "Claude");
        assert_eq!(rows[0].cost, "$9.00");
        assert_eq!(rows[0].cost_value, 9.0);
        assert_eq!(rows[0].calls, 2);
        assert_eq!(rows[0].sessions, 1);
        assert_eq!(rows[0].avg_value, 9.0);
        assert_eq!(rows[1].key, "codex");
        assert_eq!(rows[1].cost_value, 3.0);
    }

    #[test]
    fn model_index_uses_display_units_and_keeps_undated_spend_out_of_the_plot() {
        let mut first = mk_project_call("codex", "s", "p", 0.002);
        first.timestamp = Some(Utc::now() - Duration::days(75));
        let mut recent = mk_project_call("codex", "t", "q", 1.0);
        recent.timestamp = Some(Utc::now());
        let mut undated = mk_project_call("codex", "t", "p", 2.0);
        undated.timestamp = None;
        let source = Ingested {
            calls: vec![recent, first, undated],
            limits: vec![],
        };
        let currency = crate::currency::CurrencyTable::embedded()
            .unwrap()
            .formatter("GBP");
        let (rate, prefix, decimals) = currency.display_units();
        let catalog = source.model_index(Period::AllTime, &currency);
        assert_eq!((catalog.prefix, catalog.decimals), (prefix, decimals));
        assert_eq!(catalog.rows.len(), 1);
        let row = &catalog.rows[0];
        assert!((row.spend - 3.002 * rate).abs() < 1e-9);
        assert_eq!(row.calls, 3);
        assert_eq!(row.history.len(), catalog.buckets.len());
        assert_eq!(row.history[0], 0.002 * rate);
        assert_eq!(row.history[1], 0.0);
        assert_eq!(row.history.last(), Some(&rate));
        let week = source.model_index(Period::Week, &currency);
        assert_eq!(week.rows[0].calls, 1);
        assert_eq!(week.rows[0].history, [0., 0., 0., 0., 0., 0., rate]);
    }

    #[test]
    fn session_index_profiles_use_filtered_time_bounds_and_tool_qualified_keys() {
        let now = Utc::now();
        let mut recent = mk_project_call("codex", "shared", "notes", 0.001);
        recent.timestamp = Some(now);
        let mut early = mk_project_call("codex", "shared", "notes", 3.0);
        early.timestamp = Some(now - Duration::hours(2));
        early.model = "other-model".into();
        let mut missing = mk_project_call("codex", "shared", "notes", 1.0);
        missing.timestamp = None;
        let other = mk_project_call("cursor", "shared", "notes", 5.0);
        let unlinked = mk_project_call("codex", "", "notes", 20.0);
        let source = Ingested {
            calls: vec![recent, early, missing, other, unlinked],
            limits: vec![],
        };
        let index = |period, tool| {
            source.session_index(
                period,
                tool,
                &ProjectFilter::All,
                &ModelFilter::All,
                SortMode::Spend,
                &CurrencyFormatter::usd(),
            )
        };
        let all = index(Period::AllTime, Tool::All);
        assert_eq!(all.rows.len(), 2);
        assert_eq!(all.rows[0].session.key, "cursor:shared");
        assert_eq!(all.rows[0].activity, [1]);
        let row = &all.rows[1];
        assert_eq!(row.session.key, "codex:shared");
        assert_eq!(row.session.calls, 3);
        assert_eq!(row.models.len(), 2);
        assert_eq!(row.models[0].1, 2);
        assert!((row.spend - 4.001).abs() < 1e-9);
        assert!((row.history.iter().sum::<f64>() - 3.001).abs() < 1e-9);
        assert_eq!(row.last, Some(now.timestamp_millis()));
        assert_eq!(row.last.unwrap() - row.first.unwrap(), 7_200_000);
        assert_eq!(row.activity.len(), 24);
        assert_eq!(row.activity[0], 1);
        assert_eq!(row.activity[23], 1);
        assert_eq!(row.activity.iter().sum::<u64>(), 2);
        let today = index(Period::Last24Hours, Tool::Codex);
        assert_eq!(today.rows.len(), 1);
        assert_eq!(today.rows[0].history.len(), 24);
        assert_eq!(today.rows[0].session.calls, 2);
    }

    #[test]
    fn undated_session_rows_match_the_picker_without_inventing_activity() {
        let mut calls = vec![
            mk_project_call("codex", "b", "notes", 1.0),
            mk_project_call("codex", "a", "notes", 1.0),
        ];
        for call in &mut calls {
            call.timestamp = None;
        }
        let source = Ingested {
            calls,
            limits: vec![],
        };
        let currency = CurrencyFormatter::usd();
        for sort in [SortMode::Spend, SortMode::Tokens, SortMode::Date] {
            let index = source.session_index(
                Period::AllTime,
                Tool::All,
                &ProjectFilter::All,
                &ModelFilter::All,
                sort,
                &currency,
            );
            let picker = source.session_options(
                Period::AllTime,
                Tool::All,
                &ProjectFilter::All,
                &ModelFilter::All,
                sort,
                &currency,
            );
            assert_eq!(index.rows.len(), 2);
            assert!(index.buckets.is_empty());
            for (row, option) in index.rows.iter().zip(picker) {
                assert_eq!(row.session.key, option.key);
                assert!(row.activity.is_empty() && row.history.is_empty());
                assert!(row.first.is_none() && row.last.is_none());
                assert_eq!(row.spend, 1.0);
            }
        }
    }

    #[test]
    fn project_index_is_uncapped_and_carries_identities() {
        let calls: Vec<ParsedCall> = (0..12)
            .map(|i| {
                mk_project_call(
                    "claude-code",
                    &format!("s{i}"),
                    &format!("/Users/me/Code/p{i:02}"),
                    1.0 + i as f64,
                )
            })
            .collect();
        let ingested = Ingested {
            calls,
            limits: Vec::new(),
        };

        let index = ingested.project_index(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        let rows = index.rows;
        assert_eq!(rows.len(), 12, "index lists every project, uncapped");
        assert_eq!(rows[0].name, "p11");
        assert_eq!(rows[0].cost, "$12.00");
        assert_eq!(rows[0].calls, 1);
        assert_eq!(rows[0].sessions, 1);
        assert_eq!(rows[0].last_active, "2026-04-29");
        assert!(rows.iter().all(|row| !row.identity.is_empty()));

        let inventory = ingested.project_inventory();
        assert!(rows
            .iter()
            .all(|row| inventory.iter().any(|src| src.identity == row.identity)));
    }

    #[test]
    fn project_index_keeps_all_tools_and_the_same_intervals_as_overview() {
        let mut calls: Vec<_> = ["codex", "cursor", "claude-code", "copilot", "gemini"]
            .into_iter()
            .map(|tool| mk_project_call(tool, "s", "test-project", 1.0))
            .collect();
        for call in &mut calls {
            call.timestamp = Some(Utc::now() - Duration::days(70));
        }
        calls[0].timestamp = None;
        calls[1].timestamp = Some(Utc::now());
        let ingested = Ingested {
            calls,
            limits: vec![],
        };
        let index = ingested.project_index(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        let row = &index.rows[0];
        assert_eq!(row.tools.len(), 5);
        assert_eq!(
            row.tools.iter().map(|tool| tool.spend).sum::<f64>(),
            row.spend
        );
        assert_eq!(row.spend, 5.0);
        assert_eq!(row.history.len(), index.buckets.len());
        assert_eq!(row.history[0], 3.0);
        assert_eq!(row.history[1], 0.0);
        assert_eq!(row.history.last(), Some(&1.0));
        assert_eq!(row.history.iter().sum::<f64>(), 4.0);
        let week = ingested.project_index(
            Period::Week,
            Tool::Cursor,
            &ProjectFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        assert_eq!(week.buckets.len(), 7);
        assert_eq!(week.rows[0].spend, 1.0);
        assert_eq!(week.rows[0].tools.len(), 1);
    }

    #[test]
    fn project_index_assigns_shared_sessions_the_same_index_only_within_a_tool() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("codex", "s", "first", 4.0),
                mk_project_call("codex", "s", "second", 3.0),
                mk_project_call("cursor", "s", "third", 2.0),
                mk_project_call("cursor", "", "fourth", 1.0),
            ],
            limits: Vec::new(),
        };
        let index = ingested.project_index(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );
        let rows = index.rows;
        assert_eq!(rows[0].session_indices.len(), 1);
        assert_eq!(rows[0].session_indices, rows[1].session_indices);
        assert_ne!(rows[0].session_indices, rows[2].session_indices);
        assert!(rows[3].session_indices.is_empty());
    }

    #[test]
    fn dashboard_session_rows_carry_resolvable_drilldown_keys() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "s1", "/Users/me/Code/widgets", 1.0),
                mk_project_call("claude-code", "s1", "/Users/me/Code/widgets", 2.0),
                mk_project_call("codex", "s2", "/Users/me/Code/gadgets", 3.0),
            ],
            limits: Vec::new(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(data.sessions.len(), 2);
        for session in &data.sessions {
            let view = ingested
                .session_detail(session.key, SortMode::Spend, &CurrencyFormatter::usd())
                .expect("session row key resolves to a detail view");
            assert_eq!(view.key, session.key);
        }
    }

    #[test]
    fn project_tool_rows_sort_by_row_spend() {
        let ingested = Ingested {
            calls: vec![
                mk_project_call("claude-code", "a1", "/Users/me/Code/a", 2.0),
                mk_project_call("codex", "a2", "/Users/me/Code/a", 9.0),
                mk_project_call("cursor", "b1", "/Users/me/Code/b", 10.0),
            ],
            limits: Vec::new(),
        };

        let data = ingested.dashboard(
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &ModelFilter::All,
            SortMode::Spend,
            &CurrencyFormatter::usd(),
        );

        assert_eq!(data.project_tools[0].project, "b");
        assert_eq!(data.project_tools[0].tool, "Grok Build");
        assert_eq!(data.project_tools[1].project, "a");
        assert_eq!(data.project_tools[1].tool, "Codex");
        assert_eq!(data.project_tools[2].project, "a");
        assert_eq!(data.project_tools[2].tool, "Claude");
    }
}
