mod banner;
mod charts;
mod deck;
mod excel;
mod fonts;
mod insights;
mod summary;
mod theme;
mod trace;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Utc};
use color_eyre::{eyre::WrapErr, Result};
use fulgur::{Engine, Margin, PageSize};
use serde::Serialize;

use crate::app::{Period, ProjectFilter};
use crate::config::ConfigPaths;
use crate::copy::{copy, template};
use crate::currency::CurrencyFormatter;
use crate::data::DashboardData;
use crate::ingest::projects::{
    project_identity, project_label, project_label_lookup, raw_project_display, tool_short_label,
};
use crate::ingest::{session_key, Ingested};
use crate::pricing;
use crate::tools::{LimitSnapshot, ParsedCall};
use deck::{build_html_report, write_pdf_report};
use excel::write_xlsx_report;
use insights::*;
pub use insights::{Parallel, PulseBucket, WorkHour};
use summary::{write_summary_png, write_summary_svg};

// The bars-only artwork from desktop/tokenusebars.svg. Give each embedded
// mark its own paint server so a printed page never depends on a prior one.
fn brand_bars(id: usize) -> String {
    format!(
        r##"<defs><linearGradient id="brand{id}" x1="0" y1="0" x2="0" y2="560" gradientUnits="userSpaceOnUse"><stop stop-color="#ffc06a"/><stop offset=".45" stop-color="#ff9a4d"/><stop offset="1" stop-color="#f26a3d"/></linearGradient></defs><g fill="url(#brand{id})"><rect y="280" width="80" height="280" rx="16"/><rect x="120" y="160" width="80" height="400" rx="16"/><rect x="240" width="80" height="560" rx="16"/><rect x="360" y="120" width="80" height="440" rx="16"/></g>"##
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    Json,
    Csv,
    Svg,
    Png,
    Html,
    Pdf,
    Xlsx,
    Banner,
    BannerSquare,
    BannerStory,
}

impl ReportFormat {
    pub fn description(self) -> &'static str {
        let c = &copy().reports;
        match self {
            Self::Svg | Self::Png => &c.image_short,
            Self::Html | Self::Pdf => &c.deck_short,
            _ if self.banner() => &c.banner_short,
            _ => &c.detail_short,
        }
    }
    pub fn detailed(self) -> bool {
        matches!(self, Self::Csv | Self::Json | Self::Xlsx)
    }

    /// Social banners carry totals only, so they are safe to post.
    pub fn banner(self) -> bool {
        matches!(self, Self::Banner | Self::BannerSquare | Self::BannerStory)
    }

    pub const ALL: [Self; 10] = [
        Self::Html,
        Self::Pdf,
        Self::Svg,
        Self::Png,
        Self::Json,
        Self::Xlsx,
        Self::Csv,
        Self::Banner,
        Self::BannerSquare,
        Self::BannerStory,
    ];

    pub fn label(self) -> &'static str {
        let copy = copy();
        match self {
            Self::Json => copy.reports.json.as_str(),
            Self::Csv => copy.reports.csv.as_str(),
            Self::Svg => copy.reports.svg.as_str(),
            Self::Png => copy.reports.png.as_str(),
            Self::Html => copy.reports.html.as_str(),
            Self::Pdf => copy.reports.pdf.as_str(),
            Self::Xlsx => copy.reports.xlsx.as_str(),
            Self::Banner => copy.reports.banner.as_str(),
            Self::BannerSquare => copy.reports.banner_square.as_str(),
            Self::BannerStory => copy.reports.banner_story.as_str(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReportScope {
    AllProjects,
    Project { identity: String, label: String },
}

impl ReportScope {
    pub fn label(&self) -> &str {
        match self {
            Self::AllProjects => copy().reports.all_projects.as_str(),
            Self::Project { label, .. } => label,
        }
    }

    pub fn project_filter(&self) -> ProjectFilter {
        match self {
            Self::AllProjects => ProjectFilter::All,
            Self::Project { identity, label } => ProjectFilter::Selected {
                identity: identity.clone(),
                label: label.clone(),
            },
        }
    }

    fn identity(&self) -> Option<&str> {
        match self {
            Self::AllProjects => None,
            Self::Project { identity, .. } => Some(identity),
        }
    }

    fn redacted_label(&self, redacted: bool) -> String {
        match self {
            Self::AllProjects => self.label().to_string(),
            Self::Project { label, .. } if !redacted => label.clone(),
            Self::Project { .. } => format!("{} 1", copy().reports.project),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReportRequest {
    pub format: ReportFormat,
    pub period: Period,
    pub scope: ReportScope,
    pub redacted: bool,
}

#[derive(Debug, Clone)]
pub struct ReportBatchRequest {
    pub formats: Vec<ReportFormat>,
    pub period: Period,
    pub scope: ReportScope,
    pub redacted: bool,
}

impl ReportBatchRequest {
    fn dataset_request(&self) -> ReportRequest {
        ReportRequest {
            format: self
                .formats
                .iter()
                .copied()
                .find(|f| f.detailed())
                .unwrap_or(ReportFormat::Html),
            period: self.period,
            scope: self.scope.clone(),
            redacted: self.redacted,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReportResponse {
    pub path: PathBuf,
    pub format: ReportFormat,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportDataset {
    pub metadata: ReportMetadata,
    pub summary: ReportSummary,
    pub activity: Vec<ReportActivity>,
    pub pulse: Vec<PulseBucket>,
    /// Overview's buckets for the same period: hours, days or calendar months.
    /// Drawing input only, so the detailed exports keep a single time series.
    #[serde(skip)]
    pub landscape: Vec<PulseBucket>,
    pub work_hours: Vec<WorkHour>,
    pub core_tools: Vec<ReportCount>,
    pub projects: Vec<ReportProject>,
    pub project_tools: Vec<ReportProjectTool>,
    pub sessions: Vec<ReportSession>,
    pub calls: Vec<ReportCall>,
    pub models: Vec<ReportModel>,
    pub tools: Vec<ReportCount>,
    pub commands: Vec<ReportCount>,
    pub mcp_servers: Vec<ReportCount>,
    /// Spend by deterministic task category (`crate::categories`), distinct
    /// from `activity` which is the daily timeline.
    pub task_categories: Vec<ReportCount>,
    pub limits_latest: Vec<ReportLimitLatest>,
    pub limits_raw: Vec<ReportLimitRaw>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportMetadata {
    pub report_id: String,
    pub generated_at: String,
    pub source: String,
    pub currency: String,
    pub period: String,
    pub project: String,
    pub redacted: bool,
    pub sample_note: Option<String>,
    /// `tool · model` pairs in scope whose cost fell through to the fallback
    /// pricing row; their figures are guesses until an alias or override is
    /// added.
    pub fallback_priced_models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportSummary {
    pub cost: String,
    pub cost_usd: f64,
    pub calls: u64,
    pub sessions: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub cached_input_tokens: u64,
    pub reasoning_tokens: u64,
    pub web_search_requests: u64,
    pub total_tokens: u64,
    pub cache_hit_rate: String,
    pub avg_session_cost: Option<String>,
    pub ai_lines: Option<u64>,
    pub parallel: Option<Parallel>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportActivity {
    pub date: String,
    pub cost: String,
    pub cost_usd: f64,
    pub calls: u64,
    pub tokens: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub intensity: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportProject {
    pub project: String,
    pub project_identity: String,
    pub raw_projects: String,
    pub cost: String,
    pub cost_usd: f64,
    pub calls: u64,
    pub sessions: u64,
    pub tokens: u64,
    /// Value per landscape bucket, for the row trend. Not exported as data.
    #[serde(skip)]
    pub history: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportProjectTool {
    pub project: String,
    pub tool: String,
    pub cost: String,
    pub cost_usd: f64,
    pub calls: u64,
    pub sessions: u64,
    pub tokens: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportSession {
    pub session_key: String,
    pub session_id: String,
    pub project: String,
    pub tool: String,
    pub started_at: String,
    pub ended_at: String,
    pub duration_minutes: i64,
    pub cost: String,
    pub cost_usd: f64,
    pub calls: u64,
    pub tokens: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub reasoning_tokens: u64,
    pub web_search_requests: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportCall {
    pub timestamp: String,
    pub tool: String,
    pub model: String,
    pub project: String,
    pub raw_project: String,
    pub session_key: String,
    pub session_id: String,
    pub dedup_key: String,
    pub cost: String,
    pub cost_usd: f64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub cache_read_rate: String,
    pub cache_write_rate: String,
    pub cached_input_tokens: u64,
    pub reasoning_tokens: u64,
    pub web_search_requests: u64,
    pub tools: String,
    pub bash_commands: String,
    pub prompt_preview: String,
    pub prompt_full: String,
    pub interaction_mode: &'static str,
    pub token_quality: &'static str,
    pub timestamp_quality: &'static str,
    pub ai_lines: u64,
    pub elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportModel {
    pub provider: String,
    pub family: String,
    pub model: String,
    pub tool: String,
    pub cost: String,
    pub cost_usd: f64,
    pub calls: u64,
    pub tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_read_rate: String,
    /// Value per landscape bucket, for the row trend. Not exported as data.
    #[serde(skip)]
    pub history: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportCount {
    pub name: String,
    pub calls: u64,
    pub tokens: u64,
    pub cost: String,
    pub cost_usd: f64,
    /// Value per landscape bucket, for the row trend. Not exported as data.
    #[serde(skip)]
    pub history: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportLimitLatest {
    pub tool: String,
    pub limit_id: String,
    pub limit_name: String,
    pub plan_type: String,
    pub observed_at: String,
    pub primary_used_percent: Option<f64>,
    pub secondary_used_percent: Option<f64>,
    pub credits_balance: Option<f64>,
    pub rate_limit_reached_type: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportLimitRaw {
    pub tool: String,
    pub limit_id: String,
    pub limit_name: String,
    pub plan_type: String,
    pub observed_at: String,
    pub primary_json: String,
    pub secondary_json: String,
    pub credits_json: String,
    pub rate_limit_reached_type: String,
}

pub fn default_report_dir(paths: &ConfigPaths) -> PathBuf {
    default_report_dir_from(paths, dirs::download_dir(), dirs::home_dir())
}

fn default_report_dir_from(
    paths: &ConfigPaths,
    download_dir: Option<PathBuf>,
    home_dir: Option<PathBuf>,
) -> PathBuf {
    download_dir
        .or_else(|| home_dir.map(|home| home.join("Downloads")))
        .unwrap_or_else(|| paths.dir.join("reports"))
}

pub fn write_ingested_to_dir(
    reports_root: &Path,
    request: &ReportRequest,
    ingested: &Ingested,
    currency: &CurrencyFormatter,
    source_label: &str,
) -> Result<ReportResponse> {
    let stamp = Local::now().format("%Y%m%dT%H%M%S%3f").to_string();
    let dataset = build_ingested_dataset(request, ingested, currency, source_label, &stamp);
    write_dataset_to_dir(reports_root, request.format, &dataset, &stamp)
}

pub fn write_sample_to_dir(
    reports_root: &Path,
    request: &ReportRequest,
    dashboard: &DashboardData,
    currency: &CurrencyFormatter,
    source_label: &str,
) -> Result<ReportResponse> {
    let stamp = Local::now().format("%Y%m%dT%H%M%S%3f").to_string();
    let dataset = build_sample_dataset(request, dashboard, currency, source_label, &stamp);
    write_dataset_to_dir(reports_root, request.format, &dataset, &stamp)
}

pub fn write_ingested_batch_to_dir(
    reports_root: &Path,
    request: &ReportBatchRequest,
    ingested: &Ingested,
    currency: &CurrencyFormatter,
    source_label: &str,
) -> Result<Vec<ReportResponse>> {
    let stamp = Local::now().format("%Y%m%dT%H%M%S%3f").to_string();
    let dataset = build_ingested_dataset(
        &request.dataset_request(),
        ingested,
        currency,
        source_label,
        &stamp,
    );
    write_dataset_formats_to_dir(reports_root, &request.formats, &dataset, &stamp)
}

pub fn write_sample_batch_to_dir(
    reports_root: &Path,
    request: &ReportBatchRequest,
    dashboard: &DashboardData,
    currency: &CurrencyFormatter,
    source_label: &str,
) -> Result<Vec<ReportResponse>> {
    let stamp = Local::now().format("%Y%m%dT%H%M%S%3f").to_string();
    let dataset = build_sample_dataset(
        &request.dataset_request(),
        dashboard,
        currency,
        source_label,
        &stamp,
    );
    write_dataset_formats_to_dir(reports_root, &request.formats, &dataset, &stamp)
}

fn write_dataset_formats_to_dir(
    reports_root: &Path,
    formats: &[ReportFormat],
    dataset: &ReportDataset,
    stamp: &str,
) -> Result<Vec<ReportResponse>> {
    formats
        .iter()
        .map(|format| write_dataset_to_dir(reports_root, *format, dataset, stamp))
        .collect()
}

fn write_dataset_to_dir(
    reports_root: &Path,
    format: ReportFormat,
    dataset: &ReportDataset,
    stamp: &str,
) -> Result<ReportResponse> {
    fs::create_dir_all(reports_root)
        .wrap_err_with(|| format!("create {}", reports_root.display()))?;
    let slug = report_slug(dataset);
    let base = format!("tokenuse-report-{stamp}-{slug}");
    let path = match format {
        ReportFormat::Json => {
            let path = reports_root.join(format!("{base}.json"));
            let text = serde_json::to_string_pretty(dataset).wrap_err("serialize report json")?;
            fs::write(&path, text).wrap_err_with(|| format!("write {}", path.display()))?;
            path
        }
        ReportFormat::Csv => {
            let path = reports_root.join(format!("{base}-csv"));
            fs::create_dir_all(&path).wrap_err_with(|| format!("create {}", path.display()))?;
            write_csv_report_dir(&path, dataset)?;
            path
        }
        ReportFormat::Svg => {
            let path = reports_root.join(format!("{base}.svg"));
            write_summary_svg(&path, dataset)?;
            path
        }
        ReportFormat::Png => {
            let path = reports_root.join(format!("{base}.png"));
            write_summary_png(&path, dataset)?;
            path
        }
        ReportFormat::Html => {
            let path = reports_root.join(format!("{base}.html"));
            fs::write(&path, build_html_report(dataset))
                .wrap_err_with(|| format!("write {}", path.display()))?;
            path
        }
        ReportFormat::Pdf => {
            let path = reports_root.join(format!("{base}.pdf"));
            write_pdf_report(&path, dataset)?;
            path
        }
        ReportFormat::Xlsx => {
            let path = reports_root.join(format!("{base}.xlsx"));
            write_xlsx_report(&path, dataset)?;
            path
        }
        ReportFormat::Banner | ReportFormat::BannerSquare | ReportFormat::BannerStory => {
            // Filenames travel with an upload, so leave the project out.
            let (w, h) = banner::pixels(format);
            let period = period_slug(&dataset.metadata.period);
            let path = reports_root.join(format!("tokenuse-banner-{stamp}-{period}-{w}x{h}.png"));
            banner::write(&path, dataset, format)?;
            path
        }
    };
    Ok(ReportResponse { path, format })
}

pub(crate) fn preview_ingested(
    request: &ReportRequest,
    ingested: &Ingested,
    currency: &CurrencyFormatter,
) -> String {
    preview(
        request.format,
        &build_ingested_dataset(request, ingested, currency, "live", ""),
    )
}
pub(crate) fn preview_sample(
    request: &ReportRequest,
    dashboard: &DashboardData,
    currency: &CurrencyFormatter,
) -> String {
    preview(
        request.format,
        &build_sample_dataset(request, dashboard, currency, "sample", ""),
    )
}
fn preview(format: ReportFormat, dataset: &ReportDataset) -> String {
    if format.banner() {
        banner::svg(dataset, format)
    } else {
        summary::summary_svg(dataset)
    }
}
fn build_ingested_dataset(
    request: &ReportRequest,
    ingested: &Ingested,
    currency: &CurrencyFormatter,
    source_label: &str,
    stamp: &str,
) -> ReportDataset {
    let now = Local::now();
    let filtered: Vec<&ParsedCall> = ingested
        .calls
        .iter()
        .filter(|call| in_report_period(call.timestamp, request.period, now))
        .filter(|call| {
            request
                .scope
                .identity()
                .is_none_or(|identity| project_identity(&call.project) == identity)
        })
        .collect();

    let (landscape, slots) = landscape(&filtered, request.period, now, currency);
    let labels = project_label_lookup(filtered.iter().map(|call| call.project.as_str()));
    let mut redactor = Redactor::new(request.redacted);
    let mut metadata = report_metadata(request, currency, source_label, stamp, None);
    metadata.fallback_priced_models = fallback_priced_models(&filtered);
    let summary = summarize_calls(&filtered, currency);
    let activity = aggregate_report_activity(&filtered, currency);
    let mut projects =
        aggregate_report_projects(&filtered, &slots, &labels, currency, &mut redactor);
    let project_tools = aggregate_report_project_tools(&filtered, &labels, currency, &mut redactor);
    let sessions = aggregate_report_sessions(&filtered, &labels, currency, &mut redactor);
    let calls = if request.format.detailed() {
        report_calls(&filtered, &labels, currency, &mut redactor)
    } else {
        Vec::new()
    };
    let mut models = aggregate_report_models(&filtered, &slots, currency);
    let mut tools = aggregate_report_tools(&filtered, &slots, currency);
    let (mut core_tools, mut commands, mut mcp_servers) =
        capabilities(&filtered, &slots, currency, request.redacted);
    let mut task_categories = aggregate_report_task_categories(&filtered, &slots, currency);
    // Row trends stop at their last active bucket. Extend them so they share
    // the landscape's time axis. Rows without dated calls keep no trend.
    projects
        .iter_mut()
        .map(|row| &mut row.history)
        .chain(models.iter_mut().map(|row| &mut row.history))
        .chain(
            [
                &mut tools,
                &mut core_tools,
                &mut commands,
                &mut mcp_servers,
                &mut task_categories,
            ]
            .into_iter()
            .flat_map(|rows| rows.iter_mut().map(|row| &mut row.history)),
        )
        .filter(|history| !history.is_empty())
        .for_each(|history| history.resize(landscape.len(), 0.));
    let period_limits = filter_limits(&ingested.limits, request.period, now);
    let limits_latest = latest_limits(&period_limits);
    let limits_raw = if request.format.detailed() {
        raw_limits(&period_limits)
    } else {
        Vec::new()
    };

    ReportDataset {
        metadata,
        summary,
        landscape,
        pulse: pulse(&filtered, request.period, now, currency),
        work_hours: work_hours(&filtered),
        core_tools,
        activity,
        projects,
        project_tools,
        sessions,
        calls,
        models,
        tools,
        commands,
        mcp_servers,
        task_categories,
        limits_latest,
        limits_raw,
    }
}

fn build_sample_dataset(
    request: &ReportRequest,
    dashboard: &DashboardData,
    currency: &CurrencyFormatter,
    source_label: &str,
    stamp: &str,
) -> ReportDataset {
    let note = Some(copy().reports.sample_no_raw_archive.clone());
    let metadata = report_metadata(request, currency, source_label, stamp, note);
    let mut redactor = Redactor::new(request.redacted);
    let usd = |text: &str| parse_display_money_value(text) / currency.display_units().0;
    let projects = dashboard
        .projects
        .iter()
        .map(|row| ReportProject {
            project: redactor.project_path(row.name),
            project_identity: redactor.project_path(row.name),
            raw_projects: redactor.project_path(row.name),
            calls: row.calls,
            cost: row.cost.to_string(),
            cost_usd: usd(row.cost),
            sessions: row.sessions,
            tokens: 0,
            history: vec![],
        })
        .collect();
    let project_tools = dashboard
        .project_tools
        .iter()
        .map(|row| ReportProjectTool {
            project: redactor.project_path(row.project),
            tool: row.tool.to_string(),
            cost: row.cost.to_string(),
            cost_usd: usd(row.cost),
            calls: row.calls,
            sessions: row.sessions,
            tokens: 0,
        })
        .collect();
    let sessions = dashboard
        .sessions
        .iter()
        .enumerate()
        .map(|(idx, row)| ReportSession {
            session_key: format!("sample-session-{}", idx + 1),
            project: redactor.project_path(row.project),
            started_at: row.date.to_string(),
            ended_at: row.date.to_string(),
            cost: row.cost.to_string(),
            cost_usd: usd(row.cost),
            calls: row.calls,
            tokens: 0,
            ..Default::default()
        })
        .collect();
    let mut activity: Vec<_> = dashboard
        .daily
        .iter()
        .map(|row| ReportActivity {
            date: crate::data::parse_sample_day(row.day, Local::now().date_naive())
                .map(|d| d.to_string())
                .unwrap_or_else(|| row.day.into()),
            cost: row.cost.to_string(),
            cost_usd: usd(row.cost),
            calls: row.calls,
            tokens: 0,
            intensity: row.value,
            ..Default::default()
        })
        .collect();
    activity.sort_by(|a, b| a.date.cmp(&b.date));
    let models = dashboard
        .models
        .iter()
        .map(|row| ReportModel {
            model: row.name.to_string(),
            provider: row.provider_label.into(),
            family: row.family.into(),
            cost: row.cost.to_string(),
            cost_usd: usd(row.cost),
            calls: row.calls,
            tokens: 0,
            cache_read_rate: row.cache_rate.to_string(),
            ..Default::default()
        })
        .collect();
    let core_tools = dashboard
        .tools
        .iter()
        .map(|row| ReportCount {
            name: row.name.to_string(),
            calls: row.calls,
            tokens: 0,
            ..Default::default()
        })
        .collect();
    let commands = dashboard
        .commands
        .iter()
        .filter(|_| !request.redacted)
        .map(|row| ReportCount {
            name: row.name.to_string(),
            calls: row.calls,
            tokens: 0,
            ..Default::default()
        })
        .collect();
    let mcp_servers = dashboard
        .mcp_servers
        .iter()
        .map(|row| ReportCount {
            name: row.name.to_string(),
            calls: row.calls,
            tokens: 0,
            ..Default::default()
        })
        .collect();
    let task_categories = dashboard
        .by_activity
        .iter()
        .map(|row| ReportCount {
            name: row.label.to_string(),
            calls: row.calls,
            cost: row.cost.to_string(),
            cost_usd: usd(row.cost),
            ..Default::default()
        })
        .collect();

    let mut tool_totals = HashMap::<String, Totals>::new();
    for row in &dashboard.project_tools {
        let entry = tool_totals.entry(row.tool.into()).or_default();
        entry.calls += row.calls;
        entry.cost_usd += usd(row.cost);
    }
    let tools = report_count_rows(tool_totals, currency);
    let sessions_count = parse_display_u64(dashboard.summary.sessions);
    // Samples have dated totals only, so both charts share the same points.
    let pulse: Vec<_> = activity
        .iter()
        .map(|a| PulseBucket {
            start: a.date.clone(),
            cost: a.cost.clone(),
            cost_usd: a.cost_usd,
            calls: a.calls,
        })
        .collect();
    ReportDataset {
        core_tools,
        work_hours: vec![],
        landscape: pulse.clone(),
        pulse,
        metadata,
        summary: ReportSummary {
            cost: dashboard.summary.cost.to_string(),
            cost_usd: usd(dashboard.summary.cost),
            calls: parse_display_u64(dashboard.summary.calls),
            sessions: sessions_count,
            avg_session_cost: (sessions_count > 0).then(|| {
                currency.format_money(usd(dashboard.summary.cost) / sessions_count as f64)
            }),
            input_tokens: parse_compact(dashboard.summary.input),
            output_tokens: parse_compact(dashboard.summary.output),
            cache_read_tokens: parse_compact(dashboard.summary.cached),
            cache_write_tokens: parse_compact(dashboard.summary.written),
            total_tokens: parse_compact(dashboard.summary.input)
                .saturating_add(parse_compact(dashboard.summary.output))
                .saturating_add(parse_compact(dashboard.summary.cached))
                .saturating_add(parse_compact(dashboard.summary.written)),
            cache_hit_rate: dashboard.summary.cache_hit.to_string(),
            ..Default::default()
        },
        activity,
        projects,
        project_tools,
        sessions,
        calls: Vec::new(),
        models,
        tools,
        commands,
        mcp_servers,
        task_categories,
        limits_latest: Vec::new(),
        limits_raw: Vec::new(),
    }
}

fn report_metadata(
    request: &ReportRequest,
    currency: &CurrencyFormatter,
    source_label: &str,
    stamp: &str,
    sample_note: Option<String>,
) -> ReportMetadata {
    ReportMetadata {
        report_id: stamp.to_string(),
        generated_at: Local::now().format("%Y-%m-%d %H:%M:%S %Z").to_string(),
        source: source_label.to_string(),
        currency: currency.code().to_string(),
        period: request.period.label().to_string(),
        project: request.scope.redacted_label(request.redacted),
        redacted: request.redacted,
        sample_note,
        fallback_priced_models: Vec::new(),
    }
}

fn fallback_priced_models(calls: &[&ParsedCall]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for call in calls {
        if call.model.is_empty() || call.model.starts_with('<') {
            continue;
        }
        if !seen.insert((call.tool, call.model.as_str())) {
            continue;
        }
        if crate::pricing::uses_fallback(call.tool, &call.model, call.timestamp) {
            rows.push(format!("{} · {}", call.tool, call.model));
        }
    }
    rows.sort();
    rows
}

fn summarize_calls(calls: &[&ParsedCall], currency: &CurrencyFormatter) -> ReportSummary {
    let cost_usd = calls.iter().map(|call| call.cost_usd).sum::<f64>();
    let input_tokens = calls.iter().map(|call| call.input_tokens).sum();
    let output_tokens = calls.iter().map(|call| call.output_tokens).sum();
    let cache_read_tokens = calls.iter().map(|call| call.cache_read_input_tokens).sum();
    let cache_write_tokens = calls
        .iter()
        .map(|call| call.cache_creation_input_tokens)
        .sum();
    let cached_input_tokens = calls.iter().map(|call| call.cached_input_tokens).sum();
    let reasoning_tokens = calls.iter().map(|call| call.reasoning_tokens).sum();
    let web_search_requests = calls.iter().map(|call| call.web_search_requests).sum();
    let sessions = calls
        .iter()
        .filter_map(|call| session_key(call))
        .collect::<HashSet<_>>()
        .len() as u64;
    let cache_denom = input_tokens + cache_read_tokens + cache_write_tokens;
    let cache_hit_rate = if cache_denom == 0 {
        "-".into()
    } else {
        format!(
            "{:.1}%",
            (cache_read_tokens as f64 / cache_denom as f64) * 100.0
        )
    };

    ReportSummary {
        cost: currency.format_money(cost_usd),
        cost_usd,
        calls: calls.len() as u64,
        sessions,
        input_tokens,
        output_tokens,
        cache_read_tokens,
        cache_write_tokens,
        cached_input_tokens,
        reasoning_tokens,
        web_search_requests,
        avg_session_cost: (sessions > 0).then(|| currency.format_money(cost_usd / sessions as f64)),
        ai_lines: Some(calls.iter().map(|c| ai_lines(c)).sum()),
        parallel: parallel(calls, currency),
        total_tokens: input_tokens
            .saturating_add(output_tokens)
            .saturating_add(cache_read_tokens)
            .saturating_add(cache_write_tokens),
        cache_hit_rate,
    }
}

#[derive(Default)]
struct Totals {
    cost_usd: f64,
    calls: u64,
    sessions: HashSet<String>,
    tokens: u64,
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
    cached_input_tokens: u64,
    reasoning_tokens: u64,
    web_search_requests: u64,
    first: Option<DateTime<Utc>>,
    last: Option<DateTime<Utc>>,
    history: Vec<f64>,
}

impl Totals {
    /// Add to the row trend. Undated calls count towards totals only.
    fn mark(&mut self, slot: Option<usize>, amount: f64) {
        let Some(slot) = slot else { return };
        if self.history.len() <= slot {
            self.history.resize(slot + 1, 0.);
        }
        self.history[slot] += amount;
    }

    fn add_call(&mut self, call: &ParsedCall) {
        self.cost_usd += call.cost_usd;
        self.calls += 1;
        self.input_tokens = self.input_tokens.saturating_add(call.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(call.output_tokens);
        self.cache_read_tokens = self
            .cache_read_tokens
            .saturating_add(call.cache_read_input_tokens);
        self.cache_write_tokens = self
            .cache_write_tokens
            .saturating_add(call.cache_creation_input_tokens);
        self.cached_input_tokens = self
            .cached_input_tokens
            .saturating_add(call.cached_input_tokens);
        self.reasoning_tokens = self.reasoning_tokens.saturating_add(call.reasoning_tokens);
        self.web_search_requests = self
            .web_search_requests
            .saturating_add(call.web_search_requests);
        self.tokens = self.tokens.saturating_add(call_tokens(call));
        if let Some(key) = session_key(call) {
            self.sessions.insert(key);
        }
        if let Some(ts) = call.timestamp {
            self.first = Some(self.first.map(|first| first.min(ts)).unwrap_or(ts));
            self.last = Some(self.last.map(|last| last.max(ts)).unwrap_or(ts));
        }
    }
}

fn aggregate_report_activity(
    calls: &[&ParsedCall],
    currency: &CurrencyFormatter,
) -> Vec<ReportActivity> {
    let mut by_day: BTreeMap<NaiveDate, Totals> = BTreeMap::new();
    for call in calls {
        let Some(ts) = call.timestamp else {
            continue;
        };
        let date = ts.with_timezone(&Local).date_naive();
        by_day.entry(date).or_default().add_call(call);
    }
    let max_tokens = by_day
        .values()
        .map(|totals| totals.tokens)
        .max()
        .unwrap_or(0);
    by_day
        .into_iter()
        .map(|(date, totals)| ReportActivity {
            date: date.format("%Y-%m-%d").to_string(),
            cost: currency.format_money(totals.cost_usd),
            cost_usd: totals.cost_usd,
            calls: totals.calls,
            tokens: totals.tokens,
            input_tokens: totals.input_tokens,
            output_tokens: totals.output_tokens,
            cache_read_tokens: totals.cache_read_tokens,
            cache_write_tokens: totals.cache_write_tokens,
            intensity: scale_u64(totals.tokens, max_tokens),
        })
        .collect()
}

fn aggregate_report_projects(
    calls: &[&ParsedCall],
    slots: &[Option<usize>],
    labels: &HashMap<String, String>,
    currency: &CurrencyFormatter,
    redactor: &mut Redactor,
) -> Vec<ReportProject> {
    let mut by_project: HashMap<String, (Totals, HashSet<String>)> = HashMap::new();
    for (call, slot) in calls.iter().zip(slots) {
        let identity = project_identity(&call.project);
        let entry = by_project.entry(identity).or_default();
        entry.0.add_call(call);
        entry.0.mark(*slot, call.cost_usd);
        entry.1.insert(raw_project_display(&call.project));
    }
    let mut rows: Vec<_> = by_project.into_iter().collect();
    rows.sort_by(|a, b| {
        b.1 .0
            .cost_usd
            .partial_cmp(&a.1 .0.cost_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| project_label(labels, &a.0).cmp(&project_label(labels, &b.0)))
    });
    rows.into_iter()
        .map(|(identity, (totals, raw_projects))| ReportProject {
            project: redactor.project_label(project_label(labels, &identity)),
            project_identity: redactor.project_path(&identity),
            raw_projects: raw_projects
                .into_iter()
                .map(|raw| redactor.project_path(&raw))
                .collect::<Vec<_>>()
                .join("; "),
            cost: currency.format_money(totals.cost_usd),
            cost_usd: totals.cost_usd,
            calls: totals.calls,
            sessions: totals.sessions.len() as u64,
            tokens: totals.tokens,
            history: totals.history,
        })
        .collect()
}

fn aggregate_report_project_tools(
    calls: &[&ParsedCall],
    labels: &HashMap<String, String>,
    currency: &CurrencyFormatter,
    redactor: &mut Redactor,
) -> Vec<ReportProjectTool> {
    let mut by_pair: HashMap<(String, &'static str), Totals> = HashMap::new();
    for call in calls {
        by_pair
            .entry((project_identity(&call.project), call.tool))
            .or_default()
            .add_call(call);
    }
    let mut rows: Vec<_> = by_pair.into_iter().collect();
    rows.sort_by(|a, b| {
        b.1.cost_usd
            .partial_cmp(&a.1.cost_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    rows.into_iter()
        .map(|((identity, tool), totals)| ReportProjectTool {
            project: redactor.project_label(project_label(labels, &identity)),
            tool: tool_short_label(tool).to_string(),
            cost: currency.format_money(totals.cost_usd),
            cost_usd: totals.cost_usd,
            calls: totals.calls,
            sessions: totals.sessions.len() as u64,
            tokens: totals.tokens,
        })
        .collect()
}

fn aggregate_report_sessions(
    calls: &[&ParsedCall],
    labels: &HashMap<String, String>,
    currency: &CurrencyFormatter,
    redactor: &mut Redactor,
) -> Vec<ReportSession> {
    let mut by_session: HashMap<String, (Totals, &'static str, String, String)> = HashMap::new();
    for call in calls {
        let Some(key) = session_key(call) else {
            continue;
        };
        let entry = by_session.entry(key).or_insert_with(|| {
            (
                Totals::default(),
                call.tool,
                call.session_id.clone(),
                project_identity(&call.project),
            )
        });
        entry.0.add_call(call);
    }
    let mut rows: Vec<_> = by_session.into_iter().collect();
    rows.sort_by_key(|(_, (totals, _, _, _))| std::cmp::Reverse(totals.last));
    rows.into_iter()
        .map(|(key, (totals, tool, session_id, project))| {
            let duration_minutes = match (totals.first, totals.last) {
                (Some(first), Some(last)) => (last - first).num_minutes().max(0),
                _ => 0,
            };
            ReportSession {
                session_key: redactor.session_id(&key),
                session_id: redactor.session_id(&session_id),
                project: redactor.project_label(project_label(labels, &project)),
                tool: tool_short_label(tool).to_string(),
                started_at: format_ts(totals.first),
                ended_at: format_ts(totals.last),
                duration_minutes,
                cost: currency.format_money(totals.cost_usd),
                cost_usd: totals.cost_usd,
                calls: totals.calls,
                tokens: totals.tokens,
                input_tokens: totals.input_tokens,
                output_tokens: totals.output_tokens,
                cache_read_tokens: totals.cache_read_tokens,
                cache_write_tokens: totals.cache_write_tokens,
                reasoning_tokens: totals.reasoning_tokens,
                web_search_requests: totals.web_search_requests,
            }
        })
        .collect()
}

fn report_calls(
    calls: &[&ParsedCall],
    labels: &HashMap<String, String>,
    currency: &CurrencyFormatter,
    redactor: &mut Redactor,
) -> Vec<ReportCall> {
    let mut rows = calls.to_vec();
    rows.sort_by_key(|call| call.timestamp);
    rows.into_iter()
        .map(|call| {
            let project = project_identity(&call.project);
            let prompt = clean_text(&call.user_message);
            ReportCall {
                timestamp: format_ts(call.timestamp),
                tool: tool_short_label(call.tool).to_string(),
                model: call.model.clone(),
                project: redactor.project_label(project_label(labels, &project)),
                raw_project: redactor.project_path(&raw_project_display(&call.project)),
                session_key: session_key(call)
                    .map(|key| redactor.session_id(&key))
                    .unwrap_or_default(),
                session_id: redactor.session_id(&call.session_id),
                dedup_key: redactor.dedup_key(&call.dedup_key),
                cost: currency.format_money(call.cost_usd),
                cost_usd: call.cost_usd,
                input_tokens: call.input_tokens,
                output_tokens: call.output_tokens,
                cache_read_tokens: call.cache_read_input_tokens,
                cache_write_tokens: call.cache_creation_input_tokens,
                cache_read_rate: pricing::cache_read_rate_label_for(
                    call.tool,
                    &call.model,
                    call.timestamp,
                ),
                cache_write_rate: pricing::cache_write_rate_label_for(
                    call.tool,
                    &call.model,
                    call.timestamp,
                ),
                cached_input_tokens: call.cached_input_tokens,
                reasoning_tokens: call.reasoning_tokens,
                web_search_requests: call.web_search_requests,
                tools: call.tools.join(", "),
                bash_commands: redactor.bash_commands(&call.bash_commands),
                prompt_preview: redactor.prompt_preview(&prompt),
                prompt_full: redactor.prompt(&prompt),
                interaction_mode: call.interaction_mode.as_str(),
                token_quality: call.token_quality.as_str(),
                timestamp_quality: call.timestamp_quality.as_str(),
                ai_lines: ai_lines(call),
                elapsed_ms: call.elapsed_ms,
            }
        })
        .collect()
}

fn aggregate_report_models(
    calls: &[&ParsedCall],
    slots: &[Option<usize>],
    currency: &CurrencyFormatter,
) -> Vec<ReportModel> {
    #[derive(Default)]
    struct ModelTotals {
        display: String,
        pricing_model: String,
        provider: String,
        family: String,
        totals: Totals,
    }

    let mut by_model: HashMap<(String, &'static str), ModelTotals> = HashMap::new();
    for (call, slot) in calls.iter().zip(slots) {
        let identity = crate::models::resolve(call.tool, &call.model);
        let row = by_model
            .entry((identity.canonical_id, call.tool))
            .or_insert_with(|| ModelTotals {
                display: identity.display,
                family: identity.family,
                provider: identity.provider.label().into(),
                pricing_model: call.model.clone(),
                totals: Totals::default(),
            });
        row.totals.add_call(call);
        row.totals.mark(*slot, call.cost_usd);
    }
    let mut rows: Vec<_> = by_model.into_iter().collect();
    rows.sort_by(|a, b| {
        b.1.totals
            .cost_usd
            .partial_cmp(&a.1.totals.cost_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0 .0.cmp(&b.0 .0))
    });
    rows.into_iter()
        .map(|((_, tool), row)| {
            let cache_read_rate =
                pricing::cache_read_rate_label_for(tool, &row.pricing_model, None);
            ReportModel {
                model: row.display,
                provider: row.provider,
                family: row.family,
                tool: tool_short_label(tool).to_string(),
                cost: currency.format_money(row.totals.cost_usd),
                cost_usd: row.totals.cost_usd,
                calls: row.totals.calls,
                tokens: row.totals.tokens,
                cache_read_tokens: row.totals.cache_read_tokens,
                cache_read_rate,
                history: row.totals.history,
            }
        })
        .collect()
}

fn aggregate_report_tools(
    calls: &[&ParsedCall],
    slots: &[Option<usize>],
    currency: &CurrencyFormatter,
) -> Vec<ReportCount> {
    let mut counts: HashMap<String, Totals> = HashMap::new();
    for (call, slot) in calls.iter().zip(slots) {
        let row = counts
            .entry(tool_short_label(call.tool).to_string())
            .or_default();
        row.add_call(call);
        row.mark(*slot, call.cost_usd);
    }
    report_count_rows(counts, currency)
}

/// Spend by deterministic task category. Sorted by cost rather than calls:
/// the category story is where the money went, not how chatty a category was.
fn aggregate_report_task_categories(
    calls: &[&ParsedCall],
    slots: &[Option<usize>],
    currency: &CurrencyFormatter,
) -> Vec<ReportCount> {
    let mut classifier = crate::categories::Classifier::default();
    let mut counts: HashMap<crate::categories::TaskCategory, Totals> = HashMap::new();
    for (call, slot) in calls.iter().zip(slots) {
        let row = counts.entry(classifier.classify(call)).or_default();
        row.add_call(call);
        row.mark(*slot, call.cost_usd);
    }
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by(|a, b| {
        b.1.cost_usd
            .partial_cmp(&a.1.cost_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.1.calls.cmp(&a.1.calls))
            .then_with(|| a.0.cmp(&b.0))
    });
    rows.into_iter()
        .map(|(category, totals)| ReportCount {
            name: category.label().to_string(),
            calls: totals.calls,
            tokens: totals.tokens,
            cost: currency.format_money(totals.cost_usd),
            cost_usd: totals.cost_usd,
            history: totals.history,
        })
        .collect()
}

fn report_count_rows(
    counts: HashMap<String, Totals>,
    currency: &CurrencyFormatter,
) -> Vec<ReportCount> {
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by(|a, b| {
        b.1.calls
            .cmp(&a.1.calls)
            .then_with(|| b.1.tokens.cmp(&a.1.tokens))
            .then_with(|| a.0.cmp(&b.0))
    });
    rows.into_iter()
        .map(|(name, totals)| ReportCount {
            name,
            calls: totals.calls,
            tokens: totals.tokens,
            cost: currency.format_money(totals.cost_usd),
            cost_usd: totals.cost_usd,
            history: totals.history,
        })
        .collect()
}

fn filter_limits(
    limits: &[LimitSnapshot],
    period: Period,
    now: DateTime<Local>,
) -> Vec<&LimitSnapshot> {
    limits
        .iter()
        .filter(|limit| in_report_period(limit.observed_at, period, now))
        .collect()
}

fn latest_limits(limits: &[&LimitSnapshot]) -> Vec<ReportLimitLatest> {
    let mut latest: HashMap<(&'static str, String), &LimitSnapshot> = HashMap::new();
    for limit in limits {
        let key = (limit.tool, limit.limit_id.clone());
        match latest.get(&key) {
            Some(existing) if existing.observed_at > limit.observed_at => {}
            _ => {
                latest.insert(key, limit);
            }
        }
    }
    let mut rows: Vec<_> = latest.into_values().collect();
    rows.sort_by(|a, b| {
        tool_short_label(a.tool)
            .cmp(tool_short_label(b.tool))
            .then_with(|| a.limit_id.cmp(&b.limit_id))
    });
    rows.into_iter()
        .map(|limit| ReportLimitLatest {
            tool: tool_short_label(limit.tool).to_string(),
            limit_id: limit.limit_id.clone(),
            limit_name: limit.limit_name.clone().unwrap_or_default(),
            plan_type: limit.plan_type.clone().unwrap_or_default(),
            observed_at: format_ts(limit.observed_at),
            primary_used_percent: limit.primary.map(|window| window.used_percent),
            secondary_used_percent: limit.secondary.map(|window| window.used_percent),
            credits_balance: limit.credits.as_ref().and_then(|credits| credits.balance),
            rate_limit_reached_type: limit.rate_limit_reached_type.clone().unwrap_or_default(),
        })
        .collect()
}

fn raw_limits(limits: &[&LimitSnapshot]) -> Vec<ReportLimitRaw> {
    let mut rows: Vec<_> = limits.to_vec();
    rows.sort_by_key(|limit| limit.observed_at);
    rows.into_iter()
        .map(|limit| ReportLimitRaw {
            tool: tool_short_label(limit.tool).to_string(),
            limit_id: limit.limit_id.clone(),
            limit_name: limit.limit_name.clone().unwrap_or_default(),
            plan_type: limit.plan_type.clone().unwrap_or_default(),
            observed_at: format_ts(limit.observed_at),
            primary_json: json_string(&limit.primary),
            secondary_json: json_string(&limit.secondary),
            credits_json: json_string(&limit.credits),
            rate_limit_reached_type: limit.rate_limit_reached_type.clone().unwrap_or_default(),
        })
        .collect()
}

fn json_string<T: Serialize>(value: &Option<T>) -> String {
    value
        .as_ref()
        .and_then(|value| serde_json::to_string(value).ok())
        .unwrap_or_default()
}

fn write_csv_report_dir(dir: &Path, dataset: &ReportDataset) -> Result<()> {
    write_csv(
        dir,
        "summary.csv",
        &[
            "cost",
            "cost_usd",
            "calls",
            "sessions",
            "input_tokens",
            "output_tokens",
            "cache_read_tokens",
            "cache_write_tokens",
            "reasoning_tokens",
            "web_search_requests",
            "total_tokens",
            "cache_hit_rate",
            "cached_input_tokens",
            "avg_session_cost",
            "ai_lines",
            "active_minutes",
            "overlap_minutes",
            "peak_sessions",
            "overlap_cost",
            "overlap_cost_usd",
        ],
        &[vec![
            dataset.summary.cost.clone(),
            dataset.summary.cost_usd.to_string(),
            dataset.summary.calls.to_string(),
            dataset.summary.sessions.to_string(),
            dataset.summary.input_tokens.to_string(),
            dataset.summary.output_tokens.to_string(),
            dataset.summary.cache_read_tokens.to_string(),
            dataset.summary.cache_write_tokens.to_string(),
            dataset.summary.reasoning_tokens.to_string(),
            dataset.summary.web_search_requests.to_string(),
            dataset.summary.total_tokens.to_string(),
            dataset.summary.cache_hit_rate.clone(),
            dataset.summary.cached_input_tokens.to_string(),
            dataset.summary.avg_session_cost.clone().unwrap_or_default(),
            optional(dataset.summary.ai_lines),
            optional(dataset.summary.parallel.as_ref().map(|p| p.active_minutes)),
            optional(dataset.summary.parallel.as_ref().map(|p| p.overlap_minutes)),
            optional(dataset.summary.parallel.as_ref().map(|p| p.peak_sessions)),
            dataset
                .summary
                .parallel
                .as_ref()
                .map(|p| p.cost.clone())
                .unwrap_or_default(),
            optional(dataset.summary.parallel.as_ref().map(|p| p.cost_usd)),
        ]],
    )?;
    write_csv_rows(dir, "pulse.csv", pulse_csv(dataset))?;
    write_csv_rows(dir, "work_hours.csv", hours_csv(dataset))?;
    write_csv_rows(dir, "core_tools.csv", counts_csv(&dataset.core_tools))?;
    write_csv_rows(dir, "activity.csv", activity_csv(&dataset.activity))?;
    write_csv_rows(dir, "projects.csv", projects_csv(&dataset.projects))?;
    write_csv_rows(
        dir,
        "project_tools.csv",
        project_tools_csv(&dataset.project_tools),
    )?;
    write_csv_rows(dir, "sessions.csv", sessions_csv(&dataset.sessions))?;
    write_csv_rows(dir, "calls.csv", calls_csv(&dataset.calls))?;
    write_csv_rows(dir, "models.csv", models_csv(&dataset.models))?;
    write_csv_rows(dir, "tools.csv", counts_csv(&dataset.tools))?;
    write_csv_rows(dir, "commands.csv", counts_csv(&dataset.commands))?;
    write_csv_rows(dir, "mcp_servers.csv", counts_csv(&dataset.mcp_servers))?;
    write_csv_rows(
        dir,
        "task_categories.csv",
        counts_csv(&dataset.task_categories),
    )?;
    write_csv_rows(
        dir,
        "limits_latest.csv",
        limits_latest_csv(&dataset.limits_latest),
    )?;
    write_csv_rows(dir, "limits_raw.csv", limits_raw_csv(&dataset.limits_raw))?;
    write_csv_rows(dir, "metadata.csv", metadata_csv(&dataset.metadata))?;
    Ok(())
}

fn write_csv_rows(dir: &Path, name: &str, rows: CsvRows) -> Result<()> {
    write_csv(dir, name, &rows.headers, &rows.rows)
}

struct CsvRows {
    headers: Vec<&'static str>,
    rows: Vec<Vec<String>>,
}

fn activity_csv(rows: &[ReportActivity]) -> CsvRows {
    CsvRows {
        headers: vec![
            "date",
            "cost",
            "cost_usd",
            "calls",
            "tokens",
            "input_tokens",
            "output_tokens",
            "cache_read_tokens",
            "cache_write_tokens",
            "intensity",
        ],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.date.clone(),
                    row.cost.clone(),
                    row.cost_usd.to_string(),
                    row.calls.to_string(),
                    row.tokens.to_string(),
                    row.input_tokens.to_string(),
                    row.output_tokens.to_string(),
                    row.cache_read_tokens.to_string(),
                    row.cache_write_tokens.to_string(),
                    row.intensity.to_string(),
                ]
            })
            .collect(),
    }
}

fn projects_csv(rows: &[ReportProject]) -> CsvRows {
    CsvRows {
        headers: vec![
            "project",
            "project_identity",
            "raw_projects",
            "cost",
            "cost_usd",
            "calls",
            "sessions",
            "tokens",
        ],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.project.clone(),
                    row.project_identity.clone(),
                    row.raw_projects.clone(),
                    row.cost.clone(),
                    row.cost_usd.to_string(),
                    row.calls.to_string(),
                    row.sessions.to_string(),
                    row.tokens.to_string(),
                ]
            })
            .collect(),
    }
}

fn project_tools_csv(rows: &[ReportProjectTool]) -> CsvRows {
    CsvRows {
        headers: vec![
            "project", "tool", "cost", "cost_usd", "calls", "sessions", "tokens",
        ],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.project.clone(),
                    row.tool.clone(),
                    row.cost.clone(),
                    row.cost_usd.to_string(),
                    row.calls.to_string(),
                    row.sessions.to_string(),
                    row.tokens.to_string(),
                ]
            })
            .collect(),
    }
}

fn sessions_csv(rows: &[ReportSession]) -> CsvRows {
    CsvRows {
        headers: vec![
            "session_key",
            "session_id",
            "project",
            "tool",
            "started_at",
            "ended_at",
            "duration_minutes",
            "cost",
            "cost_usd",
            "calls",
            "tokens",
            "input_tokens",
            "output_tokens",
            "cache_read_tokens",
            "cache_write_tokens",
            "reasoning_tokens",
            "web_search_requests",
        ],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.session_key.clone(),
                    row.session_id.clone(),
                    row.project.clone(),
                    row.tool.clone(),
                    row.started_at.clone(),
                    row.ended_at.clone(),
                    row.duration_minutes.to_string(),
                    row.cost.clone(),
                    row.cost_usd.to_string(),
                    row.calls.to_string(),
                    row.tokens.to_string(),
                    row.input_tokens.to_string(),
                    row.output_tokens.to_string(),
                    row.cache_read_tokens.to_string(),
                    row.cache_write_tokens.to_string(),
                    row.reasoning_tokens.to_string(),
                    row.web_search_requests.to_string(),
                ]
            })
            .collect(),
    }
}

fn calls_csv(rows: &[ReportCall]) -> CsvRows {
    CsvRows {
        headers: vec![
            "timestamp",
            "tool",
            "model",
            "project",
            "raw_project",
            "session_key",
            "session_id",
            "dedup_key",
            "cost",
            "cost_usd",
            "input_tokens",
            "output_tokens",
            "cache_read_tokens",
            "cache_write_tokens",
            "cache_read_rate",
            "cache_write_rate",
            "cached_input_tokens",
            "reasoning_tokens",
            "web_search_requests",
            "tools",
            "bash_commands",
            "prompt_preview",
            "prompt_full",
            "interaction_mode",
            "token_quality",
            "timestamp_quality",
            "ai_lines",
            "elapsed_ms",
        ],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.timestamp.clone(),
                    row.tool.clone(),
                    row.model.clone(),
                    row.project.clone(),
                    row.raw_project.clone(),
                    row.session_key.clone(),
                    row.session_id.clone(),
                    row.dedup_key.clone(),
                    row.cost.clone(),
                    row.cost_usd.to_string(),
                    row.input_tokens.to_string(),
                    row.output_tokens.to_string(),
                    row.cache_read_tokens.to_string(),
                    row.cache_write_tokens.to_string(),
                    row.cache_read_rate.clone(),
                    row.cache_write_rate.clone(),
                    row.cached_input_tokens.to_string(),
                    row.reasoning_tokens.to_string(),
                    row.web_search_requests.to_string(),
                    row.tools.clone(),
                    row.bash_commands.clone(),
                    row.prompt_preview.clone(),
                    row.prompt_full.clone(),
                    row.interaction_mode.into(),
                    row.token_quality.into(),
                    row.timestamp_quality.into(),
                    row.ai_lines.to_string(),
                    optional(row.elapsed_ms),
                ]
            })
            .collect(),
    }
}

fn models_csv(rows: &[ReportModel]) -> CsvRows {
    CsvRows {
        headers: vec![
            "model",
            "tool",
            "cost",
            "cost_usd",
            "calls",
            "tokens",
            "cache_read_tokens",
            "cache_read_rate",
            "provider",
            "family",
        ],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.model.clone(),
                    row.tool.clone(),
                    row.cost.clone(),
                    row.cost_usd.to_string(),
                    row.calls.to_string(),
                    row.tokens.to_string(),
                    row.cache_read_tokens.to_string(),
                    row.cache_read_rate.clone(),
                    row.provider.clone(),
                    row.family.clone(),
                ]
            })
            .collect(),
    }
}

fn counts_csv(rows: &[ReportCount]) -> CsvRows {
    CsvRows {
        headers: vec!["name", "calls", "tokens", "cost", "cost_usd"],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.name.clone(),
                    row.calls.to_string(),
                    row.tokens.to_string(),
                    row.cost.clone(),
                    row.cost_usd.to_string(),
                ]
            })
            .collect(),
    }
}

fn limits_latest_csv(rows: &[ReportLimitLatest]) -> CsvRows {
    CsvRows {
        headers: vec![
            "tool",
            "limit_id",
            "limit_name",
            "plan_type",
            "observed_at",
            "primary_used_percent",
            "secondary_used_percent",
            "credits_balance",
            "rate_limit_reached_type",
        ],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.tool.clone(),
                    row.limit_id.clone(),
                    row.limit_name.clone(),
                    row.plan_type.clone(),
                    row.observed_at.clone(),
                    opt_f64(row.primary_used_percent),
                    opt_f64(row.secondary_used_percent),
                    opt_f64(row.credits_balance),
                    row.rate_limit_reached_type.clone(),
                ]
            })
            .collect(),
    }
}

fn limits_raw_csv(rows: &[ReportLimitRaw]) -> CsvRows {
    CsvRows {
        headers: vec![
            "tool",
            "limit_id",
            "limit_name",
            "plan_type",
            "observed_at",
            "primary_json",
            "secondary_json",
            "credits_json",
            "rate_limit_reached_type",
        ],
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.tool.clone(),
                    row.limit_id.clone(),
                    row.limit_name.clone(),
                    row.plan_type.clone(),
                    row.observed_at.clone(),
                    row.primary_json.clone(),
                    row.secondary_json.clone(),
                    row.credits_json.clone(),
                    row.rate_limit_reached_type.clone(),
                ]
            })
            .collect(),
    }
}

fn metadata_csv(metadata: &ReportMetadata) -> CsvRows {
    CsvRows {
        headers: vec!["name", "value"],
        rows: vec![
            vec!["report_id".into(), metadata.report_id.clone()],
            vec!["generated_at".into(), metadata.generated_at.clone()],
            vec!["source".into(), metadata.source.clone()],
            vec!["currency".into(), metadata.currency.clone()],
            vec!["period".into(), metadata.period.clone()],
            vec!["project".into(), metadata.project.clone()],
            vec!["redacted".into(), metadata.redacted.to_string()],
            vec![
                "sample_note".into(),
                metadata.sample_note.clone().unwrap_or_default(),
            ],
            vec![
                "fallback_priced_models".into(),
                metadata.fallback_priced_models.join(", "),
            ],
        ],
    }
}

fn write_csv(dir: &Path, name: &str, header: &[&str], rows: &[Vec<String>]) -> Result<()> {
    let path = dir.join(name);
    let mut out = String::with_capacity(rows.len() * 96);
    push_csv_row(&mut out, header.iter().copied());
    for row in rows {
        push_csv_row(&mut out, row.iter().map(String::as_str));
    }
    fs::write(&path, out).wrap_err_with(|| format!("write {}", path.display()))
}

fn push_csv_row<'a, I>(out: &mut String, cells: I)
where
    I: IntoIterator<Item = &'a str>,
{
    for (idx, cell) in cells.into_iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&crate::export::csv_escape(cell));
    }
    out.push('\n');
}

fn in_report_period(ts: Option<DateTime<Utc>>, period: Period, now: DateTime<Local>) -> bool {
    let Some(ts) = ts else {
        return matches!(period, Period::AllTime);
    };
    let local = ts.with_timezone(&Local);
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

fn period_slug(label: &str) -> String {
    slugify(label)
}

fn report_slug(dataset: &ReportDataset) -> String {
    format!(
        "{}-{}",
        period_slug(&dataset.metadata.period),
        slugify(&dataset.metadata.project)
    )
}

fn report_title(dataset: &ReportDataset) -> String {
    template(
        &copy().reports.report_title,
        &[
            ("period", dataset.metadata.period.clone()),
            ("project", dataset.metadata.project.clone()),
        ],
    )
}

fn call_tokens(call: &ParsedCall) -> u64 {
    call.input_tokens
        .saturating_add(call.output_tokens)
        .saturating_add(call.cache_read_input_tokens)
        .saturating_add(call.cache_creation_input_tokens)
}

fn format_ts(ts: Option<DateTime<Utc>>) -> String {
    ts.map(|ts| {
        ts.with_timezone(&Local)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
    })
    .unwrap_or_default()
}

fn scale_u64(value: u64, max: u64) -> u64 {
    if value == 0 || max == 0 {
        0
    } else {
        ((value as f64 / max as f64) * 100.0)
            .round()
            .clamp(1.0, 100.0) as u64
    }
}

fn opt_f64(value: Option<f64>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

fn format_int(value: u64) -> String {
    let raw = value.to_string();
    let mut out = String::with_capacity(raw.len() + raw.len() / 3);
    for (idx, ch) in raw.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn format_compact_u64(value: u64) -> String {
    if value >= 1_000_000_000 {
        format!("{:.2}B", value as f64 / 1_000_000_000.0)
    } else if value >= 1_000_000 {
        format!("{:.1}M", value as f64 / 1_000_000.0)
    } else if value >= 1_000 {
        format!("{:.1}K", value as f64 / 1_000.0)
    } else {
        format_int(value)
    }
}

fn format_short_report_date(value: &str) -> String {
    value
        .get(..10)
        .and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
        .map(|date| date.format("%b %d").to_string())
        .unwrap_or_default()
}

fn parse_display_u64(value: &str) -> u64 {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

fn parse_display_money_value(value: &str) -> f64 {
    value
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
        .collect::<String>()
        .parse()
        .unwrap_or(0.0)
}

fn parse_compact(value: &str) -> u64 {
    let value = value.trim();
    let multiplier = if value.ends_with('B') {
        1_000_000_000.0
    } else if value.ends_with('M') {
        1_000_000.0
    } else if value.ends_with('K') || value.ends_with('k') {
        1_000.0
    } else {
        1.0
    };
    let numeric = value
        .trim_end_matches(['B', 'M', 'K', 'k'])
        .replace(',', "")
        .parse::<f64>()
        .unwrap_or(0.0);
    (numeric * multiplier).round() as u64
}

fn truncate_middle(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let keep = max.saturating_sub(3) / 2;
    let start: String = value.chars().take(keep).collect();
    let end: String = value
        .chars()
        .rev()
        .take(keep)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("{start}...{end}")
}

fn clean_text(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn snippet(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}

fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() && !c.is_whitespace() => {}
            _ => out.push(c),
        }
    }
    out
}

fn slugify(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut dash = false;
    for c in value.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "all-projects".into()
    } else {
        out
    }
}

struct Redactor {
    enabled: bool,
    projects: HashMap<String, String>,
    sessions: HashMap<String, String>,
    dedup: HashMap<String, String>,
}

impl Redactor {
    fn new(enabled: bool) -> Self {
        Self {
            enabled,
            projects: HashMap::new(),
            sessions: HashMap::new(),
            dedup: HashMap::new(),
        }
    }

    fn project_label(&mut self, value: String) -> String {
        self.project_path(&value)
    }

    fn project_path(&mut self, value: &str) -> String {
        if !self.enabled || value.is_empty() {
            return value.to_string();
        }
        let next = self.projects.len() + 1;
        self.projects
            .entry(value.to_string())
            .or_insert_with(|| format!("{} {next}", copy().reports.project))
            .clone()
    }

    fn session_id(&mut self, value: &str) -> String {
        if !self.enabled || value.is_empty() {
            return value.to_string();
        }
        let next = self.sessions.len() + 1;
        self.sessions
            .entry(value.to_string())
            .or_insert_with(|| format!("session-{next}"))
            .clone()
    }

    fn dedup_key(&mut self, value: &str) -> String {
        if !self.enabled || value.is_empty() {
            return value.to_string();
        }
        let next = self.dedup.len() + 1;
        self.dedup
            .entry(value.to_string())
            .or_insert_with(|| format!("call-{next}"))
            .clone()
    }

    fn prompt(&self, value: &str) -> String {
        if self.enabled {
            "[redacted]".into()
        } else {
            value.to_string()
        }
    }

    fn prompt_preview(&self, value: &str) -> String {
        if self.enabled {
            "[redacted]".into()
        } else {
            snippet(value, 140)
        }
    }

    fn bash_commands(&self, value: &[String]) -> String {
        if self.enabled && !value.is_empty() {
            "[redacted]".into()
        } else {
            value.join("\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    fn call(project: &str, session: &str, key: &str, days_ago: i64) -> ParsedCall {
        ParsedCall {
            tool: crate::tools::codex::config::TOOL_ID,
            model: "gpt-5".into(),
            input_tokens: 100,
            output_tokens: 50,
            cache_creation_input_tokens: 10,
            cache_read_input_tokens: 20,
            cached_input_tokens: 20,
            reasoning_tokens: 5,
            web_search_requests: 1,
            cost_usd: 0.25,
            tools: vec!["Bash".into(), "mcp__server__tool".into()],
            bash_commands: vec!["cargo test".into()],
            timestamp: Some(Utc::now() - Duration::days(days_ago)),
            speed: crate::tools::Speed::Standard,
            dedup_key: key.into(),
            user_message: "full prompt text".into(),
            session_id: session.into(),
            project: project.into(),
            ..Default::default()
        }
    }

    fn request(format: ReportFormat, redacted: bool) -> ReportRequest {
        ReportRequest {
            format,
            period: Period::ThirtyDays,
            scope: ReportScope::AllProjects,
            redacted,
        }
    }

    fn xlsx_text(path: &Path) -> String {
        let bytes = fs::read(path).unwrap();
        let cursor = Cursor::new(bytes);
        let mut archive = zip::ZipArchive::new(cursor).unwrap();
        let mut out = String::new();
        for idx in 0..archive.len() {
            let mut file = archive.by_index(idx).unwrap();
            if file.name().unwrap().ends_with(".xml") {
                let mut text = String::new();
                file.read_to_string(&mut text).unwrap();
                out.push_str(&text);
            }
        }
        out
    }

    #[test]
    fn report_dataset_filters_by_period_and_project() {
        let ingested = Ingested {
            calls: vec![
                call("/tmp/a", "s1", "k1", 1),
                call("/tmp/b", "s2", "k2", 1),
                call("/tmp/a", "old", "k3", 45),
            ],
            limits: Vec::new(),
        };
        let project = project_identity("/tmp/a");
        let req = ReportRequest {
            format: ReportFormat::Json,
            period: Period::ThirtyDays,
            scope: ReportScope::Project {
                identity: project,
                label: "a".into(),
            },
            redacted: false,
        };
        let dataset =
            build_ingested_dataset(&req, &ingested, &CurrencyFormatter::usd(), "live", "id");
        assert_eq!(dataset.summary.calls, 1);
        assert_eq!(dataset.projects.len(), 1);
        assert_eq!(dataset.calls[0].session_id, "s1");
    }

    #[test]
    fn report_dataset_breaks_spend_down_by_task_category() {
        let ingested = Ingested {
            calls: vec![call("/tmp/a", "s1", "k1", 1), call("/tmp/a", "s1", "k2", 1)],
            limits: Vec::new(),
        };
        let dataset = build_ingested_dataset(
            &request(ReportFormat::Json, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );
        // The fixture call runs `cargo test` without edits, so both calls
        // classify as Testing and aggregate into one category row.
        assert_eq!(dataset.task_categories.len(), 1);
        let row = &dataset.task_categories[0];
        assert_eq!(row.name, crate::categories::TaskCategory::Testing.label());
        assert_eq!(row.calls, 2);
        assert!(row.cost_usd > 0.0);
        assert!(row.tokens > 0);
    }

    #[test]
    fn redacted_report_hides_sensitive_fields() {
        let ingested = Ingested {
            calls: vec![call(
                "/Users/me/secret",
                "session-secret",
                "dedup-secret",
                0,
            )],
            limits: Vec::new(),
        };
        let dataset = build_ingested_dataset(
            &request(ReportFormat::Json, true),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );
        let raw = serde_json::to_string(&dataset).unwrap();
        assert!(!raw.contains("/Users/me/secret"));
        assert!(!raw.contains("session-secret"));
        assert!(!raw.contains("dedup-secret"));
        assert!(!raw.contains("full prompt text"));
        assert!(raw.contains("[redacted]"));
    }

    #[test]
    fn redaction_applies_to_report_outputs() {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-report-redaction-{}",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let ingested = Ingested {
            calls: vec![call(
                "/Users/me/secret",
                "session-secret",
                "dedup-secret",
                0,
            )],
            limits: Vec::new(),
        };
        let redacted = build_ingested_dataset(
            &request(ReportFormat::Json, true),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );
        let unredacted = build_ingested_dataset(
            &request(ReportFormat::Json, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );

        let json = serde_json::to_string(&unredacted).unwrap();
        assert!(json.contains("/Users/me/secret"));
        assert!(json.contains("session-secret"));
        assert!(json.contains("dedup-secret"));
        assert!(json.contains("full prompt text"));

        let redacted_json = serde_json::to_string(&redacted).unwrap();
        assert!(!redacted_json.contains("/Users/me/secret"));
        assert!(!redacted_json.contains("session-secret"));
        assert!(!redacted_json.contains("dedup-secret"));
        assert!(!redacted_json.contains("full prompt text"));

        let csv_dir = dir.join("csv");
        fs::create_dir_all(&csv_dir).unwrap();
        write_csv_report_dir(&csv_dir, &redacted).unwrap();
        let csv = fs::read_to_string(csv_dir.join("calls.csv")).unwrap();
        assert!(!csv.contains("/Users/me/secret"));
        assert!(!csv.contains("session-secret"));
        assert!(!csv.contains("dedup-secret"));
        assert!(!csv.contains("full prompt text"));

        let html = build_html_report(&redacted);
        assert!(!html.contains("/Users/me/secret"));
        assert!(!html.contains("session-secret"));
        assert!(!html.contains("dedup-secret"));
        assert!(!html.contains("full prompt text"));

        let xlsx = dir.join("redacted.xlsx");
        write_xlsx_report(&xlsx, &redacted).unwrap();
        let workbook = xlsx_text(&xlsx);
        assert!(workbook.contains("Summary"));
        assert!(workbook.contains("Activity"));
        assert!(workbook.contains("Project Tools"));
        assert!(workbook.contains("Limits Raw"));
        assert!(!workbook.contains("/Users/me/secret"));
        assert!(!workbook.contains("session-secret"));
        assert!(!workbook.contains("dedup-secret"));
        assert!(!workbook.contains("full prompt text"));

        let pdf_source_html = build_html_report(&redacted);
        assert!(!pdf_source_html.contains("<script"));
        assert!(!pdf_source_html.contains("/Users/me/secret"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn csv_report_keeps_untrusted_prompts_in_text_cells() {
        let mut row = String::new();
        push_csv_row(
            &mut row,
            [
                "=1+1", " \t@name", "＋1", "-2+3", "+3.25", "-12", "a;=2", "a,\"b\"",
            ],
        );
        assert_eq!(
            row,
            "\"\t=1+1\",\"\t \t@name\",\"\t＋1\",\"\t-2+3\",+3.25,-12,\"a;=2\",\"a,\"\"b\"\"\"\n"
        );
    }

    #[test]
    fn csv_report_contains_all_area_files() {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-report-csv-{}",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let ingested = Ingested {
            calls: vec![call("/tmp/a", "s1", "k1", 0)],
            limits: Vec::new(),
        };
        let response = write_ingested_to_dir(
            &dir,
            &request(ReportFormat::Csv, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();
        for name in [
            "summary.csv",
            "pulse.csv",
            "work_hours.csv",
            "core_tools.csv",
            "activity.csv",
            "projects.csv",
            "project_tools.csv",
            "sessions.csv",
            "calls.csv",
            "models.csv",
            "tools.csv",
            "commands.csv",
            "mcp_servers.csv",
            "task_categories.csv",
            "limits_latest.csv",
            "limits_raw.csv",
            "metadata.csv",
        ] {
            assert!(response.path.join(name).exists(), "missing {name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn batch_report_writes_multiple_formats_with_one_report_id() {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-report-batch-{}",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let ingested = Ingested {
            calls: vec![call("/tmp/a", "s1", "k1", 0)],
            limits: Vec::new(),
        };
        let request = ReportBatchRequest {
            formats: vec![ReportFormat::Json, ReportFormat::Html],
            period: Period::ThirtyDays,
            scope: ReportScope::AllProjects,
            redacted: false,
        };

        let responses = write_ingested_batch_to_dir(
            &dir,
            &request,
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();

        assert_eq!(responses.len(), 2);
        assert_eq!(responses[0].format, ReportFormat::Json);
        assert_eq!(responses[1].format, ReportFormat::Html);
        let json = fs::read_to_string(&responses[0].path).unwrap();
        let html = fs::read_to_string(&responses[1].path).unwrap();
        assert!(json.contains("\"period\": \"30 Days\""));
        assert!(html.contains("30 Days"));
        assert_eq!(
            responses[0]
                .path
                .file_stem()
                .and_then(|value| value.to_str()),
            responses[1]
                .path
                .file_stem()
                .and_then(|value| value.to_str())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn html_report_is_executive_deck_and_no_script() {
        let mut tiny = call("/tmp/tiny", "s2", "k2", 1);
        tiny.cost_usd = 0.0001;
        let ingested = Ingested {
            calls: vec![call("/tmp/a", "s1", "k1", 0), tiny],
            limits: Vec::new(),
        };
        let dataset = build_ingested_dataset(
            &request(ReportFormat::Html, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );
        let html = build_html_report(&dataset);
        assert!(html.contains("data-report-page=\"overview\""));
        assert!(html.contains("data-report-page=\"activity\""));
        assert!(html.contains("data-report-page=\"breakdown\""));
        assert!(html.contains("@page { size: A4 landscape"));
        assert!(html.contains("prefers-color-scheme:dark"));
        assert!(html.contains("linearGradient"));
        assert!(html.contains("@font-face"));
        assert!(html.contains(r#"<g class="day""#) && html.contains(r#"<g class="night""#));
        assert!(!html.contains("https://"));
        // `<0.1%` must not open a tag.
        assert_eq!(summary::share(1., 10_000.), "<0.1%");
        assert_eq!(summary::share(0., 10_000.), "0.0%");
        assert!(html.contains("&lt;0.1%") && !html.contains("<0"));
        for label in [
            "Estimated spend",
            "</b> calls",
            "</b> sessions",
            "</b> total tokens",
            "</b> cache hit",
            "Web search",
        ] {
            assert!(html.contains(label), "{label}");
        }
        for title in [
            "Activity pulse",
            "Calls by weekday and hour",
            "Top projects",
            "Task categories",
            "Peak parallel sessions",
            "Recorded AI lines",
        ] {
            assert!(html.contains(title));
        }
        assert!(!html.contains("Prompt Appendix"));
        assert!(!html.contains("Raw Calls"));
        assert!(!html.contains("Limits Raw"));
        assert!(!html.contains("full prompt text"));
        assert!(!html.contains("<script"));
    }

    #[test]
    fn visual_report_uses_registry_model_names() {
        let mut claude = call("/tmp/a", "s1", "k1", 0);
        claude.tool = crate::tools::claude_code::config::TOOL_ID;
        claude.model = "anthropic/claude-fable-5-20260701@pinned".into();
        let mut copilot = call("/tmp/a", "s2", "k2", 0);
        copilot.tool = crate::tools::copilot::config::TOOL_ID;
        copilot.model = "openai-auto".into();
        let ingested = Ingested {
            calls: vec![claude, copilot],
            limits: Vec::new(),
        };
        let dataset = build_ingested_dataset(
            &request(ReportFormat::Html, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );

        let html = build_html_report(&dataset);

        assert!(html.contains("Claude Fable 5"));
        assert!(html.contains("Copilot OpenAI (auto)"));
        assert!(!html.contains("claude-fable-5"));
        assert!(!html.contains("openai-auto"));
    }

    #[test]
    fn svg_report_is_executive_summary_not_dashboard_snapshot() {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-report-svg-{}",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let ingested = Ingested {
            calls: vec![call("/tmp/a", "s1", "k1", 0)],
            limits: Vec::new(),
        };
        let response = write_ingested_to_dir(
            &dir,
            &request(ReportFormat::Svg, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();
        let body = fs::read_to_string(response.path).unwrap();
        for title in [
            "Estimated spend",
            "Top projects",
            "Top models",
            "nightl0",
            "@font-face",
        ] {
            assert!(body.contains(title), "{title}");
        }
        assert!(!body.contains("Project Spend by Tool"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn visual_report_formats_write_files() {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-report-visual-{}",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let ingested = Ingested {
            calls: vec![call("/tmp/a", "s1", "k1", 0), call("/tmp/b", "s2", "k2", 1)],
            limits: Vec::new(),
        };
        let html = write_ingested_to_dir(
            &dir,
            &request(ReportFormat::Html, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();
        let pdf = write_ingested_to_dir(
            &dir,
            &request(ReportFormat::Pdf, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();
        let svg = write_ingested_to_dir(
            &dir,
            &request(ReportFormat::Svg, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();
        let png = write_ingested_to_dir(
            &dir,
            &request(ReportFormat::Png, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();

        assert!(fs::read_to_string(html.path)
            .unwrap()
            .contains("data-report-page=\"overview\""));
        let pdf = lopdf::Document::load(pdf.path).unwrap();
        assert_eq!(pdf.get_pages().len(), 4, "one PDF page per report section");
        assert!(fs::read_to_string(svg.path)
            .unwrap()
            .contains("Top projects"));
        assert!(fs::read(png.path)
            .unwrap()
            .starts_with(b"\x89PNG\r\n\x1a\n"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn report_insights_are_deterministic() {
        let ingested = Ingested {
            calls: vec![
                call("/tmp/a", "s1", "k1", 0),
                call("/tmp/a", "s1", "k2", 0),
                call("/tmp/b", "s2", "k3", 1),
            ],
            limits: Vec::new(),
        };
        let dataset = build_ingested_dataset(
            &request(ReportFormat::Html, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );
        assert_eq!(dataset.summary.avg_session_cost.as_deref(), Some("$0.38"));
        assert_eq!(dataset.summary.total_tokens, 540);
        assert_eq!(dataset.summary.reasoning_tokens, 15);
        assert_eq!(dataset.pulse.iter().map(|p| p.calls).sum::<u64>(), 3);
        assert_eq!(dataset.work_hours.iter().map(|p| p.calls).sum::<u64>(), 3);
        assert_eq!(projects(&dataset)[0].amount, 0.5);
        assert!(build_html_report(&dataset).contains("1.5"));
    }

    #[test]
    fn rolling_pulse_keeps_partial_hours_and_idle_time() {
        let now = Local::now();
        let mut first = call("/tmp/one", "s", "a", 0);
        first.timestamp = Some((now - Duration::hours(24)).to_utc());
        let mut last = call("/tmp/one", "s", "b", 0);
        last.timestamp = Some(now.to_utc());
        let rows = pulse(
            &[&first, &last],
            Period::Last24Hours,
            now,
            &CurrencyFormatter::usd(),
        );
        assert_eq!(rows.len(), 25);
        assert_eq!(rows[0].calls, 1);
        assert_eq!(rows[24].calls, 1);
        assert!(rows[1..24].iter().all(|r| r.calls == 0 && r.cost_usd == 0.));
    }

    #[test]
    fn capability_shares_parallel_minutes_and_quality_reconcile() {
        let mut a = call("/tmp/one", "s", "a", 0);
        a.input_tokens += 1;
        a.tools = vec![
            "Edit".into(),
            "Read".into(),
            "mcp__docs__get".into(),
            "mcp__docs__list".into(),
        ];
        a.bash_commands = vec!["git status".into(), "rg test".into()];
        a.token_quality = crate::tools::TokenQuality::Estimated;
        a.code_blocks.push(crate::tools::CodeBlock {
            language: "rust".into(),
            loc: 7,
        });
        let mut b = a.clone();
        b.tool = "copilot";
        let data = build_ingested_dataset(
            &request(ReportFormat::Json, false),
            &Ingested {
                calls: vec![a, b],
                limits: vec![],
            },
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );
        assert_eq!(data.summary.ai_lines, Some(14));
        assert_eq!(data.calls[0].token_quality, "estimated");
        for rows in [&data.commands, &data.core_tools, &data.mcp_servers] {
            assert_eq!(rows.iter().map(|r| r.tokens).sum::<u64>(), 362);
            assert_eq!(rows.iter().map(|r| r.cost_usd).sum::<f64>(), 0.5);
            assert_eq!(rows.iter().map(|r| r.calls).sum::<u64>(), 4);
        }
        let p = data.summary.parallel.unwrap();
        assert_eq!(
            (
                p.active_minutes,
                p.overlap_minutes,
                p.peak_sessions,
                p.cost_usd
            ),
            (1, 1, 2, 0.5)
        );
    }

    #[test]
    fn visual_previews_escape_labels_and_exclude_command_paths() {
        let mut a = call("/tmp/atlas<&>", "s", "a", 0);
        a.bash_commands = vec!["/private/command --private".into()];
        let data = Ingested {
            calls: vec![a],
            limits: vec![],
        };
        let currency = CurrencyFormatter::usd();
        for redacted in [true, false] {
            let req = request(ReportFormat::Svg, redacted);
            let svg = preview_ingested(&req, &data, &currency);
            assert!(!svg.contains("full prompt text"));
            assert!(!svg.contains("/private/command"));
            assert_eq!(svg.contains("atlas&lt;&amp;&gt;"), !redacted);
            let d = build_ingested_dataset(&req, &data, &currency, "live", "id");
            assert!(d.calls.is_empty());
            if redacted {
                assert!(!build_html_report(&d).contains("/private/command"));
            }
        }
    }

    #[test]
    fn social_banners_never_name_a_project() {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-report-banner-{}",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let mut secret = call("/work/secretclient", "secretsession", "a", 0);
        secret.bash_commands = vec!["secretcommand --run".into()];
        secret.tools = vec!["mcp__secretserver__tool".into()];
        let data = Ingested {
            calls: vec![secret, call("/work/hiddenlab", "s2", "b", 3)],
            limits: vec![],
        };
        let currency = CurrencyFormatter::usd();
        let one = ReportScope::Project {
            identity: "/work/secretclient".into(),
            label: "secretclient".into(),
        };
        for (scope, total) in [(ReportScope::AllProjects, "$0"), (one, "One project")] {
            for (format, size) in [
                (ReportFormat::Banner, (1200, 630)),
                (ReportFormat::BannerSquare, (1080, 1080)),
                (ReportFormat::BannerStory, (1080, 1920)),
            ] {
                // Redaction is off, so nothing else is hiding the names.
                let mut req = request(format, false);
                req.scope = scope.clone();
                let svg = preview_ingested(&req, &data, &currency);
                let file = write_ingested_to_dir(&dir, &req, &data, &currency, "live").unwrap();
                let name = file.path.file_name().unwrap().to_string_lossy().to_string();
                for private in ["secret", "hiddenlab", "/work", "full prompt"] {
                    assert!(!svg.contains(private), "{private} in {format:?}");
                    assert!(!name.contains(private), "{private} in {name}");
                }
                assert!(svg.contains("Estimated spend") && svg.contains(total));
                let png = fs::read(&file.path).unwrap();
                let edge = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
                assert_eq!((edge(16), edge(20)), size);
                assert!(name.ends_with(&format!("{}x{}.png", size.0, size.1)));
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn row_trends_share_the_landscape_axis_and_reconcile_with_totals() {
        let data = Ingested {
            calls: vec![call("/tmp/old", "s", "a", 9), call("/tmp/new", "t", "b", 0)],
            limits: vec![],
        };
        let d = build_ingested_dataset(
            &request(ReportFormat::Json, false),
            &data,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );
        for row in &d.projects {
            assert_eq!(row.history.len(), d.landscape.len());
            assert!((row.history.iter().sum::<f64>() - row.cost_usd).abs() < 1e-9);
        }
        for row in d
            .tools
            .iter()
            .chain(&d.core_tools)
            .chain(&d.task_categories)
        {
            assert_eq!(row.history.len(), d.landscape.len());
        }
        let drawn: f64 = d.landscape.iter().map(|bucket| bucket.cost_usd).sum();
        assert!((drawn - d.summary.cost_usd).abs() < 1e-9);
        // Chart data is for drawing. The JSON schema does not change.
        let json = serde_json::to_string(&d).unwrap();
        assert!(!json.contains("\"history\"") && !json.contains("\"landscape\""));
    }

    #[test]
    fn command_rankings_skip_script_lines_and_reconcile() {
        let mut scripted = call("/tmp/a", "s", "a", 0);
        scripted.bash_commands = crate::tools::jsonl::split_bash_commands(
            "node - <<'EOF'\nconst a = 1;\nif (a) { run(a); }\nEOF\nfor f in x; do /opt/bin/wc $f; done",
        );
        // Nothing here names a program, so the call has no command to rank.
        let mut unnamed = call("/tmp/b", "t", "b", 0);
        unnamed.bash_commands = vec!["}".into(), "done".into()];
        let data = Ingested {
            calls: vec![scripted, unnamed],
            limits: vec![],
        };
        let d = build_ingested_dataset(
            &request(ReportFormat::Json, false),
            &data,
            &CurrencyFormatter::usd(),
            "live",
            "id",
        );
        let mut names: Vec<_> = d.commands.iter().map(|row| row.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["node", "wc"]);
        let spend: f64 = d.commands.iter().map(|row| row.cost_usd).sum();
        assert!((spend - 0.25).abs() < 1e-9);
        // The stored text is untouched for call details and exports.
        assert!(d
            .calls
            .iter()
            .any(|row| row.bash_commands.contains("const a = 1")));
    }

    #[test]
    fn long_cells_do_not_fail_the_workbook() {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-report-cells-{}",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let mut long = call("/tmp/a", "s", "a", 0);
        long.bash_commands = vec!["é".repeat(40_000)];
        let data = Ingested {
            calls: vec![long],
            limits: vec![],
        };
        write_ingested_to_dir(
            &dir,
            &request(ReportFormat::Xlsx, false),
            &data,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn empty_and_zero_spend_do_not_create_ridges_or_trace() {
        let mut zero = call("/tmp/zero", "s", "a", 0);
        zero.cost_usd = 0.;
        for calls in [vec![], vec![zero]] {
            let d = build_ingested_dataset(
                &request(ReportFormat::Html, false),
                &Ingested {
                    calls,
                    limits: vec![],
                },
                &CurrencyFormatter::usd(),
                "live",
                "id",
            );
            let html = build_html_report(&d);
            assert!(!html.contains("data-report-page=\"trace\""));
            assert!(!html.contains("NaN"));
            // The activity pulse draws calls, and never a spend ridge.
            assert!(!html.contains(r#"id="r0""#));
            assert_eq!(html.contains(r#"id="r1""#), d.summary.calls > 0);
            // The landscape falls back to calls, and stays out when empty.
            let svg = summary::summary_svg(&d);
            assert!(!svg.contains("NaN"));
            assert_eq!(svg.contains("nightl0"), d.summary.calls > 0);
            assert_eq!(svg.contains("No activity"), d.summary.calls == 0);
            let banner = banner::svg(&d, ReportFormat::BannerSquare);
            assert!(!banner.contains("NaN") && !banner.contains("Top model"));
            assert_eq!(banner.contains("nightl0"), d.summary.calls > 0);
        }
    }

    #[test]
    fn sample_redaction_hides_project_labels_and_keeps_billion_token_totals() {
        let currency = CurrencyFormatter::usd();
        let dashboard = crate::data::dashboard_data(
            Period::AllTime,
            crate::app::Tool::All,
            &ProjectFilter::All,
            &crate::app::ModelFilter::All,
            crate::app::SortMode::Spend,
            &currency,
        );
        let mut req = request(ReportFormat::Json, true);
        req.period = Period::AllTime;
        let d = build_sample_dataset(&req, &dashboard, &currency, "sample", "id");
        assert_eq!(parse_compact("1.1B"), 1_100_000_000);
        let json = serde_json::to_string(&d).unwrap();
        for row in dashboard.projects {
            assert!(!json.contains(row.name));
        }
        assert!(d.pulse.windows(2).all(|w| w[0].start <= w[1].start));
        assert!(d.summary.parallel.is_none());
    }

    #[test]
    fn xlsx_report_writes_workbook() {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-report-xlsx-{}",
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let ingested = Ingested {
            calls: vec![call("/tmp/a", "s1", "k1", 0)],
            limits: Vec::new(),
        };
        let response = write_ingested_to_dir(
            &dir,
            &request(ReportFormat::Xlsx, false),
            &ingested,
            &CurrencyFormatter::usd(),
            "live",
        )
        .unwrap();
        let xml = xlsx_text(&response.path);
        assert!(xml.contains("<autoFilter"));
        assert!(xml.contains("<c:areaChart>"));
        assert!(xml.contains("name=\"Overview\""));
        assert!(xml.contains("name=\"Work Hours\""));
        assert!(xml.contains("<v>0.25</v>"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
