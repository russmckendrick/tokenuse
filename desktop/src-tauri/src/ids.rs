use tokenuse::{
    app::{Period, SortMode, StatusTone, Tool},
    graph::GraphMetric,
    reports::ReportFormat,
};

use crate::state::{unknown, CommandResult};

pub(crate) fn status_tone_id(tone: StatusTone) -> &'static str {
    match tone {
        StatusTone::Info => "info",
        StatusTone::Busy => "busy",
        StatusTone::Success => "success",
        StatusTone::Warning => "warning",
        StatusTone::Error => "error",
    }
}

pub(crate) fn parse_period(value: &str) -> CommandResult<Period> {
    match value {
        "today" => Ok(Period::Today),
        "last-24-hours" => Ok(Period::Last24Hours),
        "week" => Ok(Period::Week),
        "thirty-days" => Ok(Period::ThirtyDays),
        "month" => Ok(Period::Month),
        "all-time" => Ok(Period::AllTime),
        _ => Err(unknown("period", value)),
    }
}

pub(crate) fn period_id(period: Period) -> &'static str {
    match period {
        Period::Today => "today",
        Period::Last24Hours => "last-24-hours",
        Period::Week => "week",
        Period::ThirtyDays => "thirty-days",
        Period::Month => "month",
        Period::AllTime => "all-time",
    }
}

pub(crate) fn parse_tool(value: &str) -> CommandResult<Tool> {
    match value {
        "all" => Ok(Tool::All),
        "claude-code" => Ok(Tool::ClaudeCode),
        "cursor" => Ok(Tool::Cursor),
        "codex" => Ok(Tool::Codex),
        "copilot" => Ok(Tool::Copilot),
        "gemini" => Ok(Tool::Gemini),
        "muse-code" => Ok(Tool::MuseCode),
        _ => Err(unknown("tool", value)),
    }
}

pub(crate) fn tool_id(tool: Tool) -> &'static str {
    match tool {
        Tool::All => "all",
        Tool::ClaudeCode => "claude-code",
        Tool::Cursor => "cursor",
        Tool::Codex => "codex",
        Tool::Copilot => "copilot",
        Tool::Gemini => "gemini",
        Tool::MuseCode => "muse-code",
    }
}

pub(crate) fn parse_sort(value: &str) -> CommandResult<SortMode> {
    match value {
        "spend" => Ok(SortMode::Spend),
        "date" => Ok(SortMode::Date),
        "tokens" => Ok(SortMode::Tokens),
        _ => Err(unknown("sort", value)),
    }
}

pub(crate) fn sort_id(sort: SortMode) -> &'static str {
    match sort {
        SortMode::Spend => "spend",
        SortMode::Date => "date",
        SortMode::Tokens => "tokens",
    }
}

pub(crate) fn parse_graph_metric(value: &str) -> CommandResult<GraphMetric> {
    match value {
        "calls" => Ok(GraphMetric::Calls),
        "spend" => Ok(GraphMetric::Spend),
        "tokens" => Ok(GraphMetric::Tokens),
        _ => Err(unknown("graph metric", value)),
    }
}

pub(crate) fn parse_report_format(value: &str) -> CommandResult<ReportFormat> {
    match value {
        "json" => Ok(ReportFormat::Json),
        "csv" => Ok(ReportFormat::Csv),
        "svg" => Ok(ReportFormat::Svg),
        "png" => Ok(ReportFormat::Png),
        "html" => Ok(ReportFormat::Html),
        "pdf" => Ok(ReportFormat::Pdf),
        "xlsx" => Ok(ReportFormat::Xlsx),
        "banner" => Ok(ReportFormat::Banner),
        "banner-square" => Ok(ReportFormat::BannerSquare),
        "banner-story" => Ok(ReportFormat::BannerStory),
        _ => Err(unknown("report format", value)),
    }
}

pub(crate) fn report_format_id(format: ReportFormat) -> &'static str {
    match format {
        ReportFormat::Json => "json",
        ReportFormat::Csv => "csv",
        ReportFormat::Svg => "svg",
        ReportFormat::Png => "png",
        ReportFormat::Html => "html",
        ReportFormat::Pdf => "pdf",
        ReportFormat::Xlsx => "xlsx",
        ReportFormat::Banner => "banner",
        ReportFormat::BannerSquare => "banner-square",
        ReportFormat::BannerStory => "banner-story",
    }
}
