use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CopyDeck {
    pub brand: BrandCopy,
    pub nav: NavCopy,
    pub coach: CoachCopy,
    pub graph: GraphCopy,
    pub periods: PeriodCopy,
    pub sorts: SortCopy,
    pub tools: ToolCopy,
    pub metrics: MetricCopy,
    pub filters: FilterCopy,
    pub panels: PanelCopy,
    pub tables: TableCopy,
    pub timeline: TimelineCopy,
    pub usage: UsageCopy,
    pub config: ConfigCopy,
    pub session: SessionCopy,
    pub scrollback: ScrollbackCopy,
    pub modals: ModalCopy,
    pub actions: ActionCopy,
    pub desktop: DesktopCopy,
    pub updates: UpdateCopy,
    pub tray: TrayCopy,
    pub empty: EmptyCopy,
    pub export: ExportCopy,
    pub reports: ReportCopy,
    pub report_cli: ReportCliCopy,
    pub cli: CliCopy,
    pub overview: OverviewCopy,
    pub mcp: McpCopy,
    pub categories: BTreeMap<String, String>,
    pub doctor: DoctorCopy,
    pub keymap: KeymapCopy,
    pub status: StatusCopy,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BrandCopy {
    pub name: String,
    pub mark: String,
    pub command: String,
    pub website_label: String,
    pub about_title: String,
    pub comments: String,
    pub usage_alert_title: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NavCopy {
    pub coach: String,
    pub overview: String,
    pub deep_dive: String,
    pub usage: String,
    pub analytics: String,
    pub graph: String,
    pub tools: String,
    pub models: String,
    pub projects: String,
    pub config: String,
    pub configuration: String,
    pub session: String,
    pub scrollback: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GraphCopy {
    pub lens_aria: String,
    pub lens_projects: String,
    pub lens_stack: String,
    pub metric_aria: String,
    pub weight_calls: String,
    pub weight_spend: String,
    pub weight_tokens: String,
    pub core_tools: String,
    pub mcp_servers: String,
    pub search_label: String,
    pub search_placeholder: String,
    pub search_no_results: String,
    pub fit_view: String,
    pub reset_layout: String,
    pub canvas_aria: String,
    pub mode_3d: String,
    pub interaction_hint: String,
    pub keyboard_hint: String,
    pub legend_aria: String,
    pub kind_project: String,
    pub kind_tool: String,
    pub kind_model: String,
    pub kind_core_tool: String,
    pub kind_mcp_server: String,
    pub showing: String,
    pub truncated_hint: String,
    pub empty: String,
    pub loading: String,
    pub load_error: String,
    pub selection_empty_title: String,
    pub selection_empty_detail: String,
    pub selection_empty_hint: String,
    pub visible_entities: String,
    pub visible_links: String,
    pub weighted_by: String,
    pub relationships: String,
    pub last_active: String,
    pub open_details: String,
    pub relation_project_tool: String,
    pub relation_project_model: String,
    pub relation_tool_model: String,
    pub relation_project_core_tool: String,
    pub relation_tool_core_tool: String,
    pub relation_project_mcp_server: String,
    pub relation_tool_mcp_server: String,
    pub node_aria: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ScrollbackCopy {
    pub title: String,
    pub input_label: String,
    pub input_placeholder: String,
    pub empty_state: String,
    pub no_results: String,
    pub result_count: String,
    pub more_matches: String,
    pub prompt_only_badge: String,
    pub role_user: String,
    pub role_assistant: String,
    pub sample_mode_note: String,
    pub error: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachCopy {
    pub report: CoachReportCopy,
    pub hero: CoachHeroCopy,
    pub tips: CoachTipsCopy,
    pub tabs: CoachTabsCopy,
    pub groups: CoachGroupsCopy,
    pub score: CoachScoreCopy,
    pub findings: CoachFindingsCopy,
    pub setup: CoachSetupCopy,
    pub flow: CoachFlowCopy,
    pub pace: CoachPaceCopy,
    pub timeline: CoachTimelineCopy,
    pub output: CoachOutputCopy,
    pub rules: std::collections::BTreeMap<String, CoachRuleCopy>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachReportCopy {
    pub overall: String,
    /// Grade id ("a_plus".."f") -> display letter ("A+".."F").
    pub grade_labels: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachHeroCopy {
    pub rules_clean: String,
    pub findings: String,
    pub high_severity: String,
    pub streak: String,
    pub total_loc: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachTipsCopy {
    pub title: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachTabsCopy {
    pub label: String,
    pub report: String,
    pub findings: String,
    pub output: String,
    pub activity: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachGroupsCopy {
    pub prompt_quality: String,
    pub session_hygiene: String,
    pub code_review: String,
    pub tool_mastery: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachScoreCopy {
    pub wow: String,
    pub mom: String,
    pub rules_triggered: String,
    pub top_issue: String,
    pub clean: String,
    pub trend: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachFindingsCopy {
    pub title: String,
    pub priority: String,
    pub all: String,
    pub high: String,
    pub medium: String,
    pub affected_practices: String,
    pub total_occurrences: String,
    pub empty: String,
    pub occurrences: String,
    pub improve: String,
    pub examples: String,
    pub more_examples: String,
    pub filter_label: String,
    pub selected: String,
    pub occurrences_label: String,
    pub sample_size: String,
    pub trigger_rate: String,
    pub evidence_count: String,
    pub why_it_matters: String,
    pub no_examples: String,
    pub open_session: String,
    pub no_session: String,
    pub ignore_prompt: String,
    pub ignore_prompt_hint: String,
    pub ignored_count: String,
    pub restore_ignored: String,
    pub evidence_title: String,
    pub evidence_open_hint: String,
    pub ignore_key: String,
    pub restore_key: String,
    pub severity: CoachSeverityCopy,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachSeverityCopy {
    pub high: String,
    pub medium: String,
    pub low: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachFlowCopy {
    pub title: String,
    pub labels: CoachFlowLabelsCopy,
    pub avg_followup: String,
    pub avg_block: String,
    pub deep_days: String,
    pub fragmented_days: String,
    pub trend: String,
    pub chart_aria: String,
    pub day_detail: String,
    pub empty: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachFlowLabelsCopy {
    pub deep: String,
    pub moderate: String,
    pub shallow: String,
    pub fragmented: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachPaceCopy {
    pub title: String,
    pub streak: String,
    pub longest_streak: String,
    pub late_night: String,
    pub weekend: String,
    pub risk: String,
    pub days_suffix: String,
    pub risks: CoachSeverityCopy,
    pub alerts: CoachPaceAlertsCopy,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachPaceAlertsCopy {
    pub long_streak: String,
    pub late_night_rising: String,
    pub weekend_rising: String,
    pub late_night_heavy: String,
    pub weekend_heavy: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachTimelineCopy {
    pub title: String,
    pub views_label: String,
    pub work_hours: String,
    pub calendar_view: String,
    pub projects_view: String,
    pub patterns_title: String,
    pub hourly_profile: String,
    pub period_trend: String,
    pub weekdays: String,
    pub weekends: String,
    pub loading_patterns: String,
    pub projects_title: String,
    pub ai_loc: String,
    pub no_projects: String,
    pub est_hours: String,
    pub hot_files: String,
    pub pattern_mostly_weekdays: String,
    pub pattern_mostly_weekends: String,
    pub pattern_mixed_days: String,
    pub pattern_mornings: String,
    pub pattern_afternoons: String,
    pub pattern_evenings: String,
    pub pattern_late_nights: String,
    pub pattern_combo: String,
    pub day: String,
    pub calendar: String,
    pub less: String,
    pub more: String,
    pub overlap: String,
    pub sessions: String,
    pub turns: String,
    pub turns_header: String,
    pub bars_label: String,
    pub average_label: String,
    pub calendar_hint: String,
    pub session_activity: String,
    pub session_hint: String,
    pub selected_call: String,
    pub no_tools: String,
    pub loading: String,
    pub empty: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachOutputCopy {
    pub title: String,
    pub total: String,
    pub active_days: String,
    pub daily_average: String,
    pub peak_day: String,
    pub top_language: String,
    pub top_model: String,
    pub share: String,
    pub languages: String,
    pub models: String,
    pub projects: String,
    pub breakdown: String,
    pub selected: String,
    pub daily_hint: String,
    pub daily_output: String,
    pub moving_average: String,
    pub day_detail: String,
    pub by_half_hour: String,
    pub half_hour_hint: String,
    pub half_hour_output: String,
    pub half_hour_average: String,
    pub by_hour: String,
    pub hourly_hint: String,
    pub hourly_output: String,
    pub hourly_average: String,
    pub by_month: String,
    pub monthly_hint: String,
    pub monthly_output: String,
    pub monthly_average: String,
    pub by_language: String,
    pub by_day: String,
    pub by_project: String,
    pub by_model: String,
    pub coverage_note: String,
    pub empty: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachRuleCopy {
    pub name: String,
    pub description: String,
    pub when_triggered: String,
    pub how_to_improve: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PeriodCopy {
    pub today: String,
    pub week: String,
    pub thirty_days: String,
    pub month: String,
    pub all_time: String,
    pub today_short: String,
    pub week_short: String,
    pub thirty_days_short: String,
    pub month_short: String,
    pub all_time_short: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SortCopy {
    pub spend: String,
    pub date: String,
    pub tokens: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ToolCopy {
    pub all: String,
    pub claude_code: String,
    pub cursor: String,
    pub codex: String,
    pub copilot: String,
    pub gemini: String,
    pub muse_code: String,
    pub sample: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MetricCopy {
    pub cost: String,
    pub calls: String,
    pub sessions: String,
    pub cache_hit: String,
    pub cache: String,
    pub cache_read: String,
    pub cache_write: String,
    pub cache_read_price: String,
    pub cache_write_price: String,
    pub input_price: String,
    pub output_price: String,
    pub per_mtok: String,
    pub avg_cost_per_call: String,
    pub input: String,
    pub output: String,
    pub r#in: String,
    pub out: String,
    pub cached: String,
    pub written: String,
    pub tokens: String,
    pub active_set: String,
    pub mixed: String,
    pub gbp: String,
    pub usd_default: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FilterCopy {
    pub tool: String,
    pub project: String,
    pub sort: String,
    pub period: String,
    pub all: String,
    pub sorted_by_24h: String,
    pub filter: String,
    pub filter_help: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PanelCopy {
    pub activity_pulse: String,
    pub activity_trend: String,
    pub activity_timeline: String,
    pub by_project: String,
    pub by_model: String,
    pub top_sessions: String,
    pub project_spend_by_tool: String,
    pub model_efficiency: String,
    pub core_tools: String,
    pub shell_commands: String,
    pub mcp_servers: String,
    pub daily_activity: String,
    pub selected_session: String,
    pub calls: String,
    pub desktop: String,
    pub local_data: String,
    pub local_files: String,
    pub money_and_data: String,
    pub tool_integrations: String,
    pub plan_value: String,
    pub mcp_server: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TableCopy {
    pub blank: String,
    pub name: String,
    pub date: String,
    pub day: String,
    pub project: String,
    pub tool: String,
    pub tools: String,
    pub model: String,
    pub cost: String,
    pub calls: String,
    pub sessions: String,
    pub sess: String,
    pub avg_per_session: String,
    pub last_active: String,
    pub cache: String,
    pub cache_rate: String,
    pub time: String,
    pub r#in: String,
    pub out: String,
    pub cache_r: String,
    pub cache_w: String,
    pub prompt: String,
    pub activity: String,
    pub tool_mix: String,
    pub cache_hit: String,
    pub setting: String,
    pub value: String,
    pub enter: String,
    pub status: String,
    pub code: String,
    pub per_usd: String,
    pub kind: String,
    pub scope_model: String,
    pub scope_model_spaced: String,
    pub bar: String,
    pub used: String,
    pub left_call: String,
    pub left_calls_spaced: String,
    pub reset_tok: String,
    pub reset_tokens_spaced: String,
    pub cost_plan: String,
    pub cost_plan_spaced: String,
    pub raw_project: String,
    pub agent: String,
    pub currency: String,
    pub exports: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TimelineCopy {
    pub spend: String,
    pub calls: String,
    pub range: String,
    pub to: String,
    pub high: String,
    pub latest: String,
    pub recent: String,
    pub pulse: String,
    pub no_data: String,
    pub activity_aria: String,
    pub activity_export_aria: String,
    pub relative_rank: String,
    pub no_activity: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UsageCopy {
    pub console_title: String,
    pub pulse: String,
    pub models: String,
    pub seen: String,
    pub limit: String,
    pub model: String,
    pub idle: String,
    pub used_suffix: String,
    pub credits_short: String,
    pub additional_enabled: String,
    pub additional_disabled: String,
    pub stale: String,
    pub stale_as_of: String,
    pub org_managed_credits: String,
    pub plan_value: String,
    pub plan_value_line: String,
    pub open_tool: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConfigCopy {
    pub rows: ConfigRowsCopy,
    pub values: ConfigValuesCopy,
    pub paths: ConfigPathsCopy,
    pub links: ConfigLinksCopy,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConfigRowsCopy {
    pub currency_override: ConfigRowCopy,
    pub rates_json: ConfigRowCopy,
    pub litellm_prices: ConfigRowCopy,
    pub claude_statusline: ConfigRowCopy,
    pub claude_limits: ConfigRowCopy,
    pub copilot_limits: ConfigRowCopy,
    pub claude_subscription_limits: ConfigRowCopy,
    pub codex_subscription_limits: ConfigRowCopy,
    pub clear_data: ConfigRowCopy,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConfigRowCopy {
    pub name: String,
    pub action: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConfigValuesCopy {
    pub local_snapshot: String,
    pub legacy_snapshot: String,
    pub embedded_snapshot: String,
    pub sidecar_found: String,
    pub sidecar_missing: String,
    pub statusline_not_installed: String,
    pub statusline_installed_wrapping: String,
    pub statusline_installed_passthrough: String,
    pub statusline_external: String,
    pub quota_snapshot_found: String,
    pub quota_snapshot_missing: String,
    pub delete_archive_then_rebuild: String,
    pub archive_size: String,
    pub build_archive_from_history: String,
    pub fallback_priced_models: String,
    pub mcp_hint: String,
    pub mcp_hint_http: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConfigPathsCopy {
    pub config_dir: String,
    pub config_file: String,
    pub archive_db: String,
    pub rates_data: String,
    pub pricing_data: String,
    pub claude_limits: String,
    pub copilot_limits: String,
    pub mcp_server: String,
    pub rates_source: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConfigLinksCopy {
    pub published_rates: String,
    pub pricing_upstream: String,
    pub pricing_overrides: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SessionCopy {
    pub no_session_loaded: String,
    pub no_session_selected: String,
    pub calls_title: String,
    pub call_detail: String,
    pub call_detail_title: String,
    pub bash: String,
    pub reasoning: String,
    pub web_search: String,
    pub web: String,
    pub interaction_mode: String,
    pub token_quality: String,
    pub timestamp_quality: String,
    pub mode_agent: String,
    pub mode_chat: String,
    pub mode_plan: String,
    pub mode_headless: String,
    pub mode_unknown: String,
    pub quality_exact: String,
    pub quality_estimated: String,
    pub quality_mixed: String,
    pub quality_session: String,
    pub quality_file: String,
    pub quality_unknown: String,
    pub close: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ModalCopy {
    pub help_title: String,
    pub project: String,
    pub model: String,
    pub currency: String,
    pub session: String,
    pub export: String,
    pub export_folder: String,
    pub selection_title: String,
    pub filtered_selection_title: String,
    pub of: String,
    pub current: String,
    pub format: String,
    pub folder: String,
    pub file: String,
    pub source: String,
    pub url: String,
    pub write: String,
    pub after: String,
    pub delete: String,
    pub rebuild: String,
    pub keep: String,
    pub note: String,
    pub archive_db: String,
    pub from_local_history: String,
    pub config_rates_pricing_exports: String,
    pub missing_source_files: String,
    pub clearing_data: String,
    pub clear_data_question: String,
    pub rebuilding_archive: String,
    pub local_history: String,
    pub reset: String,
    pub reimporting: String,
    pub download_rates_title: String,
    pub download_prices_title: String,
    pub sync_copilot_limits_title: String,
    pub sync_claude_subscription_limits_title: String,
    pub sync_codex_subscription_limits_title: String,
    pub install_claude_statusline_title: String,
    pub install_claude_statusline_message: String,
    pub install_claude_statusline_manual_title: String,
    pub install_claude_statusline_manual_message: String,
    pub uninstall_claude_statusline_title: String,
    pub uninstall_claude_statusline_message: String,
    pub rates_file: String,
    pub pricing_file: String,
    pub copilot_limits_file: String,
    pub claude_subscription_limits_file: String,
    pub codex_subscription_limits_file: String,
    pub rates_source: String,
    pub prices_source: String,
    pub copilot_limits_source: String,
    pub claude_subscription_limits_source: String,
    pub codex_subscription_limits_source: String,
    pub rates_effect: String,
    pub prices_effect: String,
    pub copilot_limits_effect: String,
    pub claude_subscription_limits_effect: String,
    pub codex_subscription_limits_effect: String,
    pub download_latest_rates_message: String,
    pub download_latest_prices_message: String,
    pub sync_copilot_limits_message: String,
    pub clear_data_message: String,
    pub hidden_folders: String,
    pub use_this_folder: String,
    pub r#use: String,
    pub up: String,
    pub dir: String,
    pub active: String,
    pub could_not_read_folder: String,
    pub subscription_cookie: SubscriptionCookieCopy,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SubscriptionCookieCopy {
    pub title_claude: String,
    pub title_codex: String,
    pub claude_help: String,
    pub codex_help: String,
    pub claude_field_label: String,
    pub claude_field_placeholder: String,
    pub shard_zero_label: String,
    pub shard_zero_placeholder: String,
    pub shard_one_label: String,
    pub shard_one_placeholder: String,
    pub extras_label: String,
    pub extras_help: String,
    pub extras_placeholder: String,
    pub stored_yes: String,
    pub stored_no: String,
    pub save_and_sync: String,
    pub sync_stored: String,
    pub clear_stored: String,
    pub empty_value_error: String,
    pub save_failed: String,
    pub clear_failed: String,
    pub cleared_status: String,
    pub field_hint: String,
    pub action_hint: String,
    pub keychain_note: String,
    pub busy: String,
    pub chars_suffix: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ActionCopy {
    pub download: String,
    pub download_lower: String,
    pub sync: String,
    pub sync_lower: String,
    pub install: String,
    pub install_manual: String,
    pub uninstall: String,
    pub cancel: String,
    pub cancel_lower: String,
    pub clear_data: String,
    pub clear_data_lower: String,
    pub refresh: String,
    pub folder: String,
    pub export: String,
    pub export_lower: String,
    pub open: String,
    pub open_lower: String,
    pub open_session_picker: String,
    pub close: String,
    pub close_lower: String,
    pub select_open: String,
    pub parent: String,
    pub select: String,
    pub browse_folder: String,
    pub refresh_archive: String,
    pub export_current_view: String,
    pub close_dialog: String,
    pub close_call_detail: String,
    pub show_app: String,
    pub quit_app: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DesktopCopy {
    pub runway: String,
    pub target: String,
    pub projected: String,
    pub recorded: String,
    pub daily_room: String,
    pub forecast: String,
    pub projection_hint: String,
    pub runway_empty: String,
    pub pace: String,
    pub pace_7: String,
    pub pace_28: String,
    pub crossing: String,
    pub on_track: String,
    pub over_target: String,
    pub under_target: String,
    pub scenario: String,
    pub target_hint: String,
    pub suggested_target: String,
    pub parallel: String,
    pub parallel_hint: String,
    pub parallel_peak: String,
    pub overlap_minutes: String,
    pub overlap_spend: String,
    pub overlap_empty: String,
    pub parallel_single: String,
    pub active_minute: String,
    pub next_peak: String,
    pub previous_peak: String,
    pub recent: String,
    pub previous_three: String,
    pub turns: String,
    pub recent_hint: String,
    pub recent_clear: String,
    pub recent_empty: String,
    pub next_step: String,
    pub coach_alerts: String,
    pub coach_hint: String,
    pub usage_alerts: String,
    pub alert_preview: String,
    pub test_title: String,
    pub send_test: String,
    pub test_pending: String,
    pub test_queued: String,
    pub test_failed: String,
    pub test_hint: String,
    pub quick_open: String,
    pub quick_tools: String,
    pub quick_idle: String,
    pub quick_hour: String,
    pub quick_hour_one: String,
    pub usage_hint: String,
    pub alert_title: String,
    pub notifications: String,
    pub preferences: String,
    pub money_plans: String,
    pub connections: String,
    pub diagnostics: String,
    pub plan_total: String,
    pub integrations_ready: String,
    pub settings_search: String,
    pub settings_empty: String,
    pub usage_thresholds: String,
    pub menu_summary: String,
    pub menu_tokens: String,
    pub menu_loading: String,
    pub recent_session: String,
    pub hourly_calls: String,
    pub usage: String,
    pub breakdowns: String,
    pub flow: String,
    pub history: String,
    pub trace: String,
    pub matrix: String,
    pub scrollback: String,
    pub config: String,
    pub sessions: String,
    pub back: String,
    pub forward: String,
    pub jump: String,
    pub jump_key: String,
    pub jump_hint: String,
    pub export_report: String,
    pub light: String,
    pub dark: String,
    pub shortcuts: String,
    pub quick: String,
    pub filters: String,
    pub today: String,
    pub week: String,
    pub month: String,
    pub estimated: String,
    pub landscape: String,
    pub bars: String,
    pub prior: String,
    pub limits: String,
    pub all_tools: String,
    pub trace_flow: String,
    pub changes: String,
    pub simulator: String,
    pub compare_current: String,
    pub compare_change: String,
    pub compare_net: String,
    pub compare_group: String,
    pub compare_metric: String,
    pub compare_added: String,
    pub compare_removed: String,
    pub compare_all_time: String,
    pub compare_empty: String,
    pub compare_missing: String,
    pub compare_unassigned: String,
    pub quality_terminal: String,
    pub quality_aider: String,
    pub quality_best_line: String,
    pub quality_note_terminal: String,
    pub quality_note_aider: String,
    pub quality_note_frontier: String,
    pub quality_workload: String,
    pub quality_develop: String,
    pub quality_agent: String,
    pub quality_shell: String,
    pub quality_version: String,
    pub quality_previous: String,
    pub quality_report: String,
    pub quality_tests: String,
    pub quality_no_result: String,
    pub quality_unpriced: String,
    pub quality_data: String,
    pub quality_snapshot: String,
    pub quality_no_scores: String,
    pub quality_unit: String,
    pub quality_index_scale: String,
    pub quality_details: String,
    pub landscape_pause: String,
    pub landscape_resume: String,
    pub quality_models: String,
    pub quality_title: String,
    pub quality_suite: String,
    pub quality_coding: String,
    pub quality_long_agentic: String,
    pub quality_mirrorcode: String,
    pub quality_arena: String,
    pub quality_note_coding: String,
    pub quality_note_long_agentic: String,
    pub quality_note_mirrorcode: String,
    pub quality_note_arena: String,
    pub quality_cost_log: String,
    pub quality_index: String,
    pub quality_score: String,
    pub quality_floor: String,
    pub quality_lowest: String,
    pub quality_none: String,
    pub quality_pick: String,
    pub quality_target: String,
    pub quality_preview: String,
    pub quality_frontier: String,
    pub quality_missing: String,
    pub quality_empty: String,
    pub quality_coverage: String,
    pub quality_effort: String,
    pub quality_any: String,
    pub quality_unknown: String,
    pub quality_high: String,
    pub quality_xhigh: String,
    pub quality_max: String,
    pub quality_low: String,
    pub quality_medium: String,
    pub quality_interval: String,
    pub quality_error: String,
    pub quality_tip: String,
    pub quality_credit: String,
    pub quality_budget: String,
    pub quality_threshold: String,
    pub quality_below: String,
    pub quality_original: String,
    pub quality_compare: String,
    pub quality_saved: String,
    pub quality_extra: String,
    pub sim_source: String,
    pub sim_target: String,
    pub sim_all: String,
    pub sim_recorded: String,
    pub sim_estimate: String,
    pub sim_covered: String,
    pub sim_note: String,
    pub sim_unpriced: String,
    pub sim_empty: String,
    pub sim_no_models: String,
    pub chart_others: String,
    pub chart_unassigned: String,
    pub chart_outer: String,
    pub chart_inner: String,
    pub chart_share: String,
    pub chart_invocations: String,
    pub chart_invocation_share: String,
    pub chart_waterfall: String,
    pub chart_ribbons: String,
    pub chart_savings: String,
    pub chart_extra: String,
    pub chart_ranked: String,
    pub chart_rest: String,
    pub replay_period: String,
    pub replay_day: String,
    pub replay_date: String,
    pub replay_earlier: String,
    pub replay_later: String,
    pub replay_speed: String,
    pub replay_time: String,
    pub replay_minutes: String,
    pub replay_guide: String,
    pub replay_peak: String,
    pub replay_busiest: String,
    pub replay_projects: String,
    pub replay_other: String,
    pub replay_minute: String,
    pub replay_spend: String,
    pub replay_calls: String,
    pub replay_history: String,
    pub replay_play: String,
    pub replay_empty: String,
    pub replay: String,
    pub pause: String,
    pub clear: String,
    pub total: String,
    pub swap: String,
    pub columns: String,
    pub rows: String,
    pub left: String,
    pub right: String,
    pub focus: String,
    pub scope: String,
    pub of: String,
    pub view_sessions: String,
    pub previous: String,
    pub next: String,
    pub find: String,
    pub timeline: String,
    pub weekly: String,
    pub daily: String,
    pub intervals: String,
    pub plotted_calls: String,
    pub plotted_help: String,
    pub peak_spend: String,
    pub selected_period: String,
    pub trend_keys: String,
    pub practices: String,
    pub focus_time: String,
    pub tool_mix: String,
    pub active_intervals: String,
    pub hour_tokens: String,
    pub of_peak: String,
    pub activity_peak: String,
    pub activity_slot: String,
    pub no_matches: String,
    pub inspect_project: String,
    pub activity_history: String,
    pub hours_ago: String,
    pub latest_hour: String,
    pub heat_scale: String,
    pub spend_trend: String,
    pub project_guide: String,
    pub model_guide: String,
    pub single_call: String,
    pub active_model: String,
    pub active_models: String,
    pub session_guide: String,
    pub call_activity: String,
    pub model_mix: String,
    pub matrix_guide: String,
    pub distribution: String,
    pub rankings: String,
    pub activity: String,
    pub commands: String,
    pub empty_limits: String,
    pub retry: String,
    pub sample_graph: String,
    pub capabilities: String,
    pub no_sessions: String,
    pub open_3d: String,
    pub no_dates: String,
    pub select_interval: String,
    pub close: String,
    pub source: String,
    pub cycle: String,
    pub dismiss: String,
    pub tools_toggle: String,
    pub list: String,
    pub shortcut_tab: String,
    pub shortcut_escape: String,
    pub shortcut_demo: String,
    pub navigation: String,
    pub show_all: String,
    pub filtered: String,
    pub days30: String,
    pub all_time: String,
    pub sections_aria: String,
    pub period_aria: String,
    pub tool_aria: String,
    pub sort_aria: String,
    pub project_aria: String,
    pub show_all_tools: String,
    pub show_all_tools_hint: String,
    pub open_at_login: String,
    pub dock_taskbar_icon: String,
    pub enabled: String,
    pub disabled: String,
    pub shown: String,
    pub hidden: String,
    pub filter_projects: String,
    pub filter_models: String,
    pub filter_sessions: String,
    pub filter_tools: String,
    pub rolling_hours: String,
    pub hourly_tokens: String,
    pub hourly_activity: String,
    pub idle_tool: String,
    pub search_archive: String,
    pub archive_projects: String,
    pub archive_entries: String,
    pub archive_sessions: String,
    pub archive_empty: String,
    pub archive_scope_empty: String,
    pub archive_hint: String,
    pub archive_hours: String,
    pub archive_guide: String,
    pub archive_results: String,
    pub archive_matches: String,
    pub archive_recent: String,
    pub archive_searching: String,
    pub archive_no_match: String,
    pub archive_sample: String,
    pub filter_calls: String,
    pub previous_call: String,
    pub next_call: String,
    pub token_quality_label: String,
    pub time_quality_label: String,
    pub call_position: String,
    pub filter_currencies: String,
    pub model_usage: String,
    pub loading_label: String,
    pub nav_aria: String,
    pub collapse_sidebar: String,
    pub expand_sidebar: String,
    pub utilisation: String,
    pub by_provider: String,
    pub by_tool: String,
    pub per_tool_split: String,
    pub token_composition: String,
    pub pricing: String,
    pub pricing_fallback_note: String,
    pub hour_heatmap: String,
    pub daily_by_tool: String,
    pub hourly_by_tool: String,
    pub spend_share: String,
    pub top_projects: String,
    pub top_models: String,
    pub project_sources: String,
    pub sessions_for: String,
    pub call_detail_hint: String,
    pub plan_prices_hint: String,
    pub plan_price_placeholder: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateCopy {
    pub title: String,
    pub description: String,
    pub unsupported: String,
    pub current_version: String,
    pub check: String,
    pub checking: String,
    pub install: String,
    pub installing: String,
    pub available: String,
    pub up_to_date: String,
    pub download_started: String,
    pub download_progress: String,
    pub download_progress_unknown: String,
    pub download_finished: String,
    pub installed_restarting: String,
    pub failed: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TrayCopy {
    pub summary_aria: String,
    pub hours_24: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EmptyCopy {
    pub terminal_too_small: String,
    pub terminal_dashboard_suffix: String,
    pub terminal_resize: String,
    pub no_project_rows: String,
    pub no_project_tool_rows: String,
    pub no_sessions: String,
    pub no_models: String,
    pub no_rows: String,
    pub no_data: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ExportCopy {
    pub json: String,
    pub csv: String,
    pub svg: String,
    pub png: String,
    pub html: String,
    pub pdf: String,
    pub report_title: String,
    pub full_workbook_report: String,
    pub summary_metrics_aria: String,
    pub dashboard_workbook_aria: String,
    pub generated: String,
    pub export_id: String,
    pub source: String,
    pub currency: String,
    pub period: String,
    pub tool: String,
    pub project: String,
    pub sort: String,
    pub date_range: String,
    pub calendar_weekdays: Vec<String>,
    pub csv_files: CsvFilesCopy,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReportCopy {
    pub json: String,
    pub csv: String,
    pub svg: String,
    pub png: String,
    pub html: String,
    pub pdf: String,
    pub xlsx: String,
    pub banner: String,
    pub banner_square: String,
    pub banner_story: String,
    pub banner_title: String,
    pub banner_size: String,
    pub banner_short: String,
    pub banner_detail: String,
    pub hint_banner: String,
    pub one_project: String,
    pub sample_data: String,
    pub top_model: String,
    pub top_tool: String,
    pub report: String,
    pub modal_title: String,
    pub report_title: String,
    pub all_projects: String,
    pub format: String,
    pub folder: String,
    pub period: String,
    pub project: String,
    pub redaction: String,
    pub redaction_on: String,
    pub redaction_off: String,
    pub brand: String,
    pub overview: String,
    pub activity: String,
    pub breakdown: String,
    pub generated: String,
    pub cost: String,
    pub calls: String,
    pub sessions: String,
    pub tokens: String,
    pub cache: String,
    pub search: String,
    pub input: String,
    pub output: String,
    pub read: String,
    pub written: String,
    pub reasoning: String,
    pub mix: String,
    pub pulse: String,
    pub spend: String,
    pub peak: String,
    pub empty: String,
    pub no_data: String,
    pub top_projects: String,
    pub top_models: String,
    pub top_sessions: String,
    pub tasks: String,
    pub tools: String,
    pub core: String,
    pub commands: String,
    pub servers: String,
    pub invocations: String,
    pub active: String,
    pub busiest: String,
    pub per_day: String,
    pub average: String,
    pub project_share: String,
    pub model_share: String,
    pub hours: String,
    pub parallel: String,
    pub overlap: String,
    pub lines: String,
    pub measured: String,
    pub overlap_cost: String,
    pub coverage: String,
    pub limited: String,
    pub usage: String,
    pub account: String,
    pub observed: String,
    pub primary: String,
    pub secondary: String,
    pub credits: String,
    pub metric: String,
    pub value: String,
    pub usd: String,
    pub raw: String,
    pub hint_visual: String,
    pub hint_data: String,
    pub hint_redacted: String,
    pub deck_detail: String,
    pub image_detail: String,
    pub data_detail: String,
    pub scope: String,
    pub export_title: String,
    pub visual: String,
    pub data: String,
    pub redacted: String,
    pub local: String,
    pub note: String,
    pub pulse_legend: String,
    pub download: String,
    pub summary: String,
    pub sheet_project_tools: String,
    pub sheet_projects: String,
    pub sheet_models: String,
    pub sheet_tools: String,
    pub sheet_servers: String,
    pub sheet_tasks: String,
    pub sheet_latest: String,
    pub sheet_raw: String,
    pub sheet_meta: String,
    pub sheet_pulse: String,
    pub sheet_core: String,
    pub sheet_hours: String,
    pub trace: String,
    pub trace_note: String,
    pub other: String,
    pub detail_short: String,
    pub image_short: String,
    pub deck_short: String,
    pub private_short: String,
    pub visual_short: String,
    pub data_short: String,
    pub low: String,
    pub high: String,
    pub sample_no_raw_archive: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReportCliCopy {
    pub title: String,
    pub loading: String,
    pub select_period: String,
    pub select_project: String,
    pub select_reports: String,
    pub select_folder: String,
    pub select_redaction: String,
    pub confirm: String,
    pub generated: String,
    pub cancelled: String,
    pub all: String,
    pub yes: String,
    pub no: String,
    pub on: String,
    pub off: String,
    pub summary: String,
    pub prompt: String,
    pub invalid_number: String,
    pub invalid_multi: String,
    pub invalid_yes_no: String,
    pub invalid_folder: String,
    pub wrote: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CsvFilesCopy {
    pub summary_file: String,
    pub daily_file: String,
    pub projects_file: String,
    pub project_tools_file: String,
    pub sessions_file: String,
    pub models_file: String,
    pub tools_file: String,
    pub commands_file: String,
    pub mcp_servers_file: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CliCopy {
    pub usage: String,
    pub commands: String,
    pub flags: String,
    pub report_command: String,
    pub help_flag: String,
    pub version_flag: String,
    pub sample_flag: String,
    pub list_projects_flag: String,
    pub refresh_prices_flag: String,
    pub generate_currency_flag: String,
    pub launch_dashboard: String,
    pub archive_failed_raw_ingest: String,
    pub no_local_sessions_found: String,
    pub project_inventory_summary: String,
    pub wrote_path: String,
    pub refresh_prices_requires_feature: String,
    pub generate_currency_requires_feature: String,
    pub doctor_command: String,
    pub status_command: String,
    pub overview_command: String,
    pub mcp_command: String,
    pub real_names_flag: String,
    pub http_flag: String,
    pub port_flag: String,
    pub mcp_http_listening: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CoachSetupCopy {
    pub heading: String,
    pub subtitle: String,
    pub savings: String,
    pub empty: String,
    pub unused_mcp_title: String,
    pub unused_mcp_detail: String,
    pub claude_md_title: String,
    pub claude_md_detail: String,
    pub rereads_title: String,
    pub rereads_detail: String,
    pub junk_title: String,
    pub junk_detail: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OverviewCopy {
    pub status_line: String,
    pub totals_heading: String,
    pub by_tool_heading: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct McpCopy {
    pub instructions: String,
    pub tool_status: String,
    pub tool_overview: String,
    pub tool_projects: String,
    pub tool_scrollback: String,
    pub scrollback_arg_query: String,
    pub scrollback_arg_project: String,
    pub scrollback_arg_tool: String,
    pub scrollback_missing_query: String,
    pub unknown_tool: String,
    pub http_hint: String,
    pub http_toggle: String,
    pub endpoint_label: String,
    pub port_label: String,
    pub status_label: String,
    pub token_label: String,
    pub running: String,
    pub stopped: String,
    pub reveal_token: String,
    pub hide_token: String,
    pub copy_token: String,
    pub copy_snippet: String,
    pub copied: String,
    pub token_masked: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DoctorCopy {
    /// Desktop Data Sources panel title; the CLI renders without headings.
    pub panel_title: String,
    pub subtitle: String,
    pub run: String,
    pub running: String,
    pub last_run: String,
    pub env_not_set: String,
    pub root_found: String,
    pub root_missing: String,
    pub sources_line: String,
    pub sample_line: String,
    pub verdict_ok: String,
    pub verdict_nothing_found: String,
    pub verdict_errors: String,
    pub verdict_discovery_failed: String,
    pub detail_override_missing: String,
    pub detail_no_roots: String,
    pub detail_roots_empty: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KeymapCopy {
    pub actions: BTreeMap<String, String>,
    pub help: Vec<CopyHintGroup>,
    pub footers: BTreeMap<String, Vec<CopyKeyHint>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CopyHintGroup {
    pub title: String,
    pub items: Vec<CopyKeyHint>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CopyKeyHint {
    pub keys: String,
    pub label: String,
    pub action: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StatusCopy {
    pub reloading: String,
    pub sample_data: String,
    pub live_data: String,
    pub no_local_sessions_sample_data: String,
    pub refresher_stopped_prior_data_kept: String,
    pub reloaded_calls: String,
    pub auto_refreshed_calls: String,
    pub reload_no_sessions_prior_data_kept: String,
    pub auto_refresh_no_sessions_prior_data_kept: String,
    pub reload_failed_prior_data_kept: String,
    pub auto_refresh_failed_prior_data_kept: String,
    pub no_sessions_to_drill_into: String,
    pub session_not_found: String,
    pub coach_prompt_ignored: String,
    pub coach_prompts_restored: String,
    pub coach_no_session: String,
    pub coach_not_ignorable: String,
    pub exported: String,
    pub export_failed: String,
    pub export_folder: String,
    pub report_generated: String,
    pub report_failed: String,
    pub report_folder: String,
    pub project_not_found: String,
    pub currency_set: String,
    pub config_save_failed: String,
    pub clearing_data_reimporting: String,
    pub data_cleared_no_sessions_sample_data: String,
    pub data_cleared_counts: String,
    pub clear_data_failed: String,
    pub rates_refreshed: String,
    pub rates_refresh_failed: String,
    pub rates_download_unavailable: String,
    pub litellm_prices_refreshed: String,
    pub litellm_refresh_failed: String,
    pub litellm_download_unavailable: String,
    pub claude_limits_sidecar_missing: String,
    pub claude_limits_synced: String,
    pub claude_statusline_installed: String,
    pub claude_statusline_installed_wrapping: String,
    pub claude_statusline_installed_manual: String,
    pub claude_statusline_already_installed: String,
    pub claude_statusline_uninstalled: String,
    pub claude_statusline_settings_backed_up: String,
    pub claude_statusline_failed: String,
    pub copilot_limits_synced: String,
    pub copilot_limits_sync_failed: String,
    pub copilot_limits_sync_unavailable: String,
    pub claude_subscription_synced: String,
    pub claude_subscription_sync_failed: String,
    pub claude_subscription_sync_unavailable: String,
    pub claude_subscription_cookie_missing: String,
    pub codex_subscription_synced: String,
    pub codex_subscription_sync_failed: String,
    pub codex_subscription_sync_unavailable: String,
    pub codex_subscription_cookie_missing: String,
    pub config_failed_defaults: String,
    pub currency_rates_failed_embedded: String,
    pub legacy_cache_imported_records: String,
    pub archive_synced_counts: String,
    pub tail_resumed_suffix: String,
    pub archive_failed_raw_ingest: String,
    pub archive_failed_raw_ingest_no_sessions_sample_data: String,
    pub archive_failed_raw_ingest_ingest_failed_sample_data: String,
    pub open_at_login_state: String,
    pub dock_taskbar_icon_state: String,
    pub open_at_login_failed: String,
    pub dock_visibility_failed: String,
    pub taskbar_visibility_failed: String,
    pub export_folder_path_empty: String,
    pub background_usage_changed: String,
    pub background_usage_body: String,
    pub mcp_http_started: String,
    pub mcp_http_stopped: String,
    pub mcp_http_start_failed: String,
    pub mcp_http_port_set: String,
    pub mcp_http_port_invalid: String,
}

pub fn copy() -> &'static CopyDeck {
    static COPY: OnceLock<CopyDeck> = OnceLock::new();
    COPY.get_or_init(|| {
        CopyDeck::from_json(include_str!("copy.json"))
            .unwrap_or_else(|err| panic!("invalid embedded copy deck: {err}"))
    })
}

pub fn template(template: &str, values: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (key, value) in values {
        out = out.replace(&format!("{{{key}}}"), value);
    }
    out
}

impl CopyDeck {
    pub fn from_json(input: &str) -> Result<Self, String> {
        let deck: Self =
            serde_json::from_str(input).map_err(|err| format!("parse copy json: {err}"))?;
        deck.validate()?;
        Ok(deck)
    }

    pub fn footer(&self, name: &str) -> &[CopyKeyHint] {
        self.keymap
            .footers
            .get(name)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn action_label(&self, action: &str) -> Option<&str> {
        self.keymap.actions.get(action).map(String::as_str)
    }

    fn validate(&self) -> Result<(), String> {
        let value =
            serde_json::to_value(self).map_err(|err| format!("serialize copy json: {err}"))?;
        validate_non_empty_strings("$", &value)?;
        ensure_unique_table_labels(self)?;
        ensure_unique_footer_labels(self)?;
        ensure_template(&self.status.reloaded_calls, &["calls"])?;
        ensure_template(&self.coach.hero.high_severity, &["count"])?;
        ensure_template(
            &self.coach.flow.day_detail,
            &["score", "sessions", "active", "block"],
        )?;
        for grade in ["a_plus", "a", "b_plus", "b", "c", "d", "f"] {
            if !self.coach.report.grade_labels.contains_key(grade) {
                return Err(format!("coach.report.grade_labels missing {grade:?}"));
            }
        }
        ensure_template(&self.status.exported, &["format", "path"])?;
        ensure_template(&self.status.report_generated, &["format", "path"])?;
        ensure_template(&self.status.report_failed, &["error"])?;
        ensure_template(&self.status.report_folder, &["path"])?;
        ensure_template(&self.status.clear_data_failed, &["error"])?;
        ensure_template(&self.status.claude_limits_sidecar_missing, &["path"])?;
        ensure_template(&self.status.claude_limits_synced, &["limits"])?;
        ensure_template(&self.status.claude_statusline_installed, &["path"])?;
        ensure_template(
            &self.status.claude_statusline_installed_wrapping,
            &["inner"],
        )?;
        ensure_template(&self.status.claude_statusline_installed_manual, &["path"])?;
        ensure_template(&self.status.claude_statusline_settings_backed_up, &["path"])?;
        ensure_template(&self.status.claude_statusline_failed, &["error"])?;
        ensure_template(
            &self.config.values.statusline_installed_wrapping,
            &["inner"],
        )?;
        ensure_template(&self.config.values.statusline_external, &["command"])?;
        ensure_template(&self.status.copilot_limits_synced, &["snapshots", "limits"])?;
        ensure_template(&self.usage.stale_as_of, &["date"])?;
        ensure_template(&self.status.copilot_limits_sync_failed, &["error"])?;
        ensure_template(
            &self.status.claude_subscription_synced,
            &["snapshots", "limits"],
        )?;
        ensure_template(&self.status.claude_subscription_sync_failed, &["error"])?;
        ensure_template(
            &self.status.codex_subscription_synced,
            &["snapshots", "limits"],
        )?;
        ensure_template(&self.status.codex_subscription_sync_failed, &["error"])?;
        ensure_template(&self.modals.subscription_cookie.save_failed, &["error"])?;
        ensure_template(&self.modals.subscription_cookie.clear_failed, &["error"])?;
        ensure_template(&self.status.background_usage_body, &["summary"])?;
        ensure_template(&self.status.mcp_http_started, &["port"])?;
        ensure_template(&self.status.mcp_http_start_failed, &["error"])?;
        ensure_template(&self.status.mcp_http_port_set, &["port"])?;
        ensure_template(&self.config.values.mcp_hint_http, &["port"])?;
        ensure_template(&self.cli.mcp_http_listening, &["endpoint"])?;
        ensure_template(&self.mcp.snippet, &["endpoint", "token"])?;
        ensure_template(&self.report_cli.prompt, &["label", "default"])?;
        ensure_template(&self.report_cli.invalid_number, &["max"])?;
        ensure_template(&self.report_cli.wrote, &["format", "path"])?;
        ensure_template(&self.updates.current_version, &["version"])?;
        ensure_template(&self.updates.available, &["version"])?;
        ensure_template(&self.updates.download_progress, &["downloaded", "total"])?;
        ensure_template(&self.updates.download_progress_unknown, &["downloaded"])?;
        ensure_template(&self.updates.failed, &["error"])?;
        ensure_template(&self.modals.selection_title, &["name", "index", "total"])?;
        ensure_template(
            &self.modals.filtered_selection_title,
            &["name", "index", "count", "total"],
        )?;
        ensure_template(&self.reports.report_title, &["period", "project"])?;
        ensure_template(&self.timeline.activity_aria, &["first", "last"])?;
        ensure_template(&self.timeline.relative_rank, &["value"])?;
        ensure_template(&self.usage.console_title, &["tool"])?;
        ensure_template(&self.export.report_title, &["period", "tool"])?;
        ensure_template(&self.scrollback.result_count, &["shown", "total"])?;
        ensure_template(&self.scrollback.more_matches, &["count"])?;
        ensure_template(&self.scrollback.error, &["error"])?;
        ensure_template(&self.config.values.archive_size, &["size"])?;
        if self.export.calendar_weekdays.len() != 7 {
            return Err("export.calendar_weekdays must contain seven labels".into());
        }
        Ok(())
    }
}

fn validate_non_empty_strings(path: &str, value: &serde_json::Value) -> Result<(), String> {
    match value {
        serde_json::Value::String(s) if s.trim().is_empty() && path != "$.tables.blank" => {
            Err(format!("{path} cannot be empty"))
        }
        serde_json::Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                validate_non_empty_strings(&format!("{path}[{idx}]"), item)?;
            }
            Ok(())
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                validate_non_empty_strings(&format!("{path}.{key}"), item)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn ensure_unique_table_labels(deck: &CopyDeck) -> Result<(), String> {
    let table = serde_json::to_value(&deck.tables).map_err(|err| err.to_string())?;
    let serde_json::Value::Object(map) = table else {
        return Err("tables must serialize to an object".into());
    };
    let mut seen = HashSet::new();
    for (key, value) in map {
        let Some(label) = value.as_str() else {
            continue;
        };
        if label.is_empty() {
            continue;
        }
        if !seen.insert(label.to_string()) {
            return Err(format!("duplicate table label {label:?} at tables.{key}"));
        }
    }
    Ok(())
}

fn ensure_unique_footer_labels(deck: &CopyDeck) -> Result<(), String> {
    for (name, hints) in &deck.keymap.footers {
        let mut seen = HashSet::new();
        for hint in hints {
            let signature = format!("{} {}", hint.keys, hint.label);
            if !seen.insert(signature.clone()) {
                return Err(format!("duplicate footer hint {signature:?} in {name}"));
            }
        }
    }
    Ok(())
}

fn ensure_template(template: &str, placeholders: &[&str]) -> Result<(), String> {
    for placeholder in placeholders {
        let token = format!("{{{placeholder}}}");
        if !template.contains(&token) {
            return Err(format!("template {template:?} must contain {token}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_copy_deck_is_valid() {
        let deck = copy();

        assert_eq!(deck.brand.name, "Token Use");
        assert_eq!(deck.export.calendar_weekdays.len(), 7);
        assert!(deck
            .footer("dashboard")
            .iter()
            .any(|hint| hint.label == "quit"));
    }

    #[test]
    fn keymap_copy_references_supported_actions() {
        let deck = copy();
        let actions: HashSet<&str> = crate::keymap::keymap()
            .actions()
            .iter()
            .map(|action| action.id.as_str())
            .collect();

        for action in deck.keymap.actions.keys() {
            assert!(actions.contains(action.as_str()), "{action}");
        }
        for group in &deck.keymap.help {
            for item in &group.items {
                assert!(actions.contains(item.action.as_str()), "{}", item.action);
            }
        }
        for hints in deck.keymap.footers.values() {
            for item in hints {
                assert!(actions.contains(item.action.as_str()), "{}", item.action);
            }
        }
    }

    #[test]
    fn keymap_json_is_behavior_only() {
        let raw = include_str!("../keymap/keymap.json");

        for forbidden in ["\"label\"", "\"footers\"", "\"title\"", "\"items\""] {
            assert!(
                !raw.contains(forbidden),
                "keymap.json should keep labels in copy.json, found {forbidden}"
            );
        }
    }

    #[test]
    fn surface_files_do_not_reintroduce_known_copy_literals() {
        let export_source = include_str!("../export/workbook.rs")
            .split("\n#[cfg(test)]")
            .next()
            .expect("export source has a non-test section");
        let files = [
            ("src/ui/mod.rs", include_str!("../ui/mod.rs")),
            ("src/ui/sections.rs", include_str!("../ui/sections.rs")),
            ("src/ui/scrollback.rs", include_str!("../ui/scrollback.rs")),
            ("src/main.rs", include_str!("../main.rs")),
            ("src/export/workbook.rs", export_source),
            ("src/export/chart.rs", include_str!("../export/chart.rs")),
            ("src/export/csv.rs", include_str!("../export/csv.rs")),
            ("src/export/labels.rs", include_str!("../export/labels.rs")),
            ("src/export/report.rs", include_str!("../export/report.rs")),
            (
                "desktop/src/App.svelte",
                include_str!("../../desktop/src/App.svelte"),
            ),
            (
                "desktop/src/views/ConfigView.svelte",
                include_str!("../../desktop/src/views/ConfigView.svelte"),
            ),
            (
                "desktop/src/views/SessionView.svelte",
                include_str!("../../desktop/src/views/SessionView.svelte"),
            ),
            (
                "desktop/src/routes/OverviewPage.svelte",
                include_str!("../../desktop/src/routes/OverviewPage.svelte"),
            ),
            (
                "desktop/src/routes/AnalyticsPage.svelte",
                include_str!("../../desktop/src/routes/AnalyticsPage.svelte"),
            ),
            (
                "desktop/src/routes/ToolsPage.svelte",
                include_str!("../../desktop/src/routes/ToolsPage.svelte"),
            ),
            (
                "desktop/src/routes/ModelsPage.svelte",
                include_str!("../../desktop/src/routes/ModelsPage.svelte"),
            ),
            (
                "desktop/src/routes/ProjectsPage.svelte",
                include_str!("../../desktop/src/routes/ProjectsPage.svelte"),
            ),
            (
                "desktop/src/routes/ScrollbackPage.svelte",
                include_str!("../../desktop/src/routes/ScrollbackPage.svelte"),
            ),
            (
                "desktop/src/shell/Sidebar.svelte",
                include_str!("../../desktop/src/shell/Sidebar.svelte"),
            ),
            (
                "desktop/src/shell/PageHeader.svelte",
                include_str!("../../desktop/src/shell/PageHeader.svelte"),
            ),
            (
                "desktop/src/shell/StatusBar.svelte",
                include_str!("../../desktop/src/shell/StatusBar.svelte"),
            ),
            (
                "desktop/src/components/tables/CountTable.svelte",
                include_str!("../../desktop/src/components/tables/CountTable.svelte"),
            ),
            (
                "desktop/src/components/tables/ModelTable.svelte",
                include_str!("../../desktop/src/components/tables/ModelTable.svelte"),
            ),
            (
                "desktop/src/components/RankExplorer.svelte",
                include_str!("../../desktop/src/components/RankExplorer.svelte"),
            ),
            (
                "desktop/src/components/DetailBreakdown.svelte",
                include_str!("../../desktop/src/components/DetailBreakdown.svelte"),
            ),
            (
                "desktop/src/components/ComparisonPanel.svelte",
                include_str!("../../desktop/src/components/ComparisonPanel.svelte"),
            ),
            (
                "desktop/src/charts/QualityChart.svelte",
                include_str!("../../desktop/src/charts/QualityChart.svelte"),
            ),
            (
                "desktop/src/charts/ComparisonChart.svelte",
                include_str!("../../desktop/src/charts/ComparisonChart.svelte"),
            ),
            (
                "desktop/src/charts/RankChart.svelte",
                include_str!("../../desktop/src/charts/RankChart.svelte"),
            ),
            (
                "desktop/src/charts/FocusTrend.svelte",
                include_str!("../../desktop/src/charts/FocusTrend.svelte"),
            ),
            (
                "desktop/src/TrayPopover.svelte",
                include_str!("../../desktop/src/TrayPopover.svelte"),
            ),
            (
                "desktop/src/components/ActivityPulse.svelte",
                include_str!("../../desktop/src/components/ActivityPulse.svelte"),
            ),
            (
                "desktop/src/components/UsageConsole.svelte",
                include_str!("../../desktop/src/components/UsageConsole.svelte"),
            ),
        ];
        let forbidden = [
            "Token Use",
            "Activity Pulse",
            "Project Spend by Tool",
            "Open Session Picker",
            "Filter projects",
            "Clear data?",
            "Full workbook report",
            "Selected Session",
            "no activity in this view",
        ];

        for (file, source) in files {
            for literal in forbidden {
                assert!(
                    !source.contains(literal),
                    "{file} should reference src/copy/copy.json instead of {literal:?}"
                );
            }
        }
    }
}
