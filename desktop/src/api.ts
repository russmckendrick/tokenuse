import { type Channel, invoke } from '@tauri-apps/api/core';
import type {
  AnalyticsData,
  CoachData,
  Comparison,
  CoachTimelineDay,
  DesktopSnapshot,
  DashboardData,
  DayReplay,
  DesktopUpdateDownloadEvent,
  DesktopUpdateMetadata,
  DoctorReport,
  Flow,
  GraphData,
  GraphMetricId,
  ModelIndex,
  ModelPageData,
  PeriodId,
  ProjectIndex,
  ProjectOption,
  ProjectPageData,
  Runway,
  ReportFormatId,
  ReportResponse,
  ScrollbackResults,
  TranscriptBucket,
  SessionDetailView,
  SessionIndex,
  SortId,
  ToolPageData,
  TraySnapshot,
  ToolId
} from './types';

export const api = {
  poll: () => invoke<Pick<DesktopSnapshot,'status'|'status_tone'|'data_generation'|'mcp_http'>>('poll_state'),
  dashboard: () => invoke<DashboardData>('get_dashboard'),
  snapshot: () => invoke<DesktopSnapshot>('get_snapshot'),
  sendTestNotification: (coach: boolean) => invoke<void>('send_test_notification', { coach }),
  traySnapshot: () => invoke<TraySnapshot>('get_tray_snapshot'),
  openMainWindow: () => invoke<void>('open_main_window'),
  toggleQuickView: () => invoke<void>('toggle_quick_view'),
  hideTrayPopover: () => invoke<void>('hide_tray_popover'),
  setPeriod: (period: PeriodId) => invoke<DesktopSnapshot>('set_period', { period }),
  setTool: (tool: ToolId) => invoke<DesktopSnapshot>('set_tool', { tool }),
  setSort: (sort: SortId) => invoke<DesktopSnapshot>('set_sort', { sort }),
  setProject: (identity: string | null) => invoke<DesktopSnapshot>('set_project', { identity }),
  setCurrency: (code: string) => invoke<DesktopSnapshot>('set_currency', { code }),
  setPlanPrice: (tool: string, price: number | null) =>
    invoke<DesktopSnapshot>('set_plan_price', { tool, price }),
  getModelCatalog: (period: PeriodId) =>
    invoke<ModelIndex>('get_model_catalog', { period }),
  getToolPage: (tool: ToolId) => invoke<ToolPageData>('get_tool_page', { tool }),
  getProjectIndex: () => invoke<ProjectIndex>('get_project_index'),
  getSessionIndex: () => invoke<SessionIndex | null>('get_session_index'),
  getProjectPage: (identity: string) => invoke<ProjectPageData>('get_project_page', { identity }),
  getModelPage: (canonicalId: string) => invoke<ModelPageData>('get_model_page', { canonicalId }),
  getAnalytics: (period: PeriodId) => invoke<AnalyticsData>('get_analytics', { period }),
  getComparison: (target: string | null) => invoke<Comparison>('get_comparison', { target }),
  getDayReplay: (day: string | null, parallel = false) => invoke<DayReplay>('get_day_replay', { day, parallel }),
  getRunway: () => invoke<Runway>('get_runway'),
  setAlertEnabled: (coach: boolean, enabled: boolean) =>
    invoke<DesktopSnapshot>('set_alert_enabled', { coach, enabled }),
  getFlow: () => invoke<Flow>('get_flow'),
  getGraph: (metric: GraphMetricId) => invoke<GraphData>('get_graph', { metric }),
  getCoach: (period: PeriodId) => invoke<CoachData>('get_coach', { period }),
  setCoachPromptIgnored: (promptKey: string, ignored: boolean, period: PeriodId) =>
    invoke<CoachData>('set_coach_prompt_ignored', { promptKey, ignored, period }),
  clearCoachIgnoredPrompts: (period: PeriodId) =>
    invoke<CoachData>('clear_coach_ignored_prompts', { period }),
  getCoachTimeline: (day: string) =>
    invoke<CoachTimelineDay | null>('get_coach_timeline', { day }),
  getSessionDetail: (key: string) =>
    invoke<SessionDetailView | null>('get_session_detail', { key }),
  getTranscriptIndex: () => invoke<TranscriptBucket[]>('get_transcript_index'),
  searchTranscripts: (args: {
    query: string;
    project?: string | null;
    tool?: string | null;
    limit?: number;
  }) => invoke<ScrollbackResults>('search_transcripts', args),
  setShowAllTools: (enabled: boolean) =>
    invoke<DesktopSnapshot>('set_show_all_tools', { enabled }),
  setOpenAtLogin: (enabled: boolean) =>
    invoke<DesktopSnapshot>('set_open_at_login', { enabled }),
  setMcpHttpEnabled: (enabled: boolean) =>
    invoke<DesktopSnapshot>('set_mcp_http_enabled', { enabled }),
  setMcpHttpPort: (port: number) => invoke<DesktopSnapshot>('set_mcp_http_port', { port }),
  revealMcpToken: () => invoke<string>('reveal_mcp_token'),
  setShowDockOrTaskbarIcon: (enabled: boolean) =>
    invoke<DesktopSnapshot>('set_show_dock_or_taskbar_icon', { enabled }),
  refreshArchive: () => invoke<DesktopSnapshot>('refresh_archive'),
  clearData: () => invoke<DesktopSnapshot>('clear_data'),
  refreshCurrencyRates: () => invoke<DesktopSnapshot>('refresh_currency_rates'),
  refreshPricingSnapshot: () => invoke<DesktopSnapshot>('refresh_pricing_snapshot'),
  syncClaudeLimits: () => invoke<DesktopSnapshot>('sync_claude_limits'),
  installClaudeStatusline: () => invoke<DesktopSnapshot>('install_claude_statusline'),
  installClaudeStatuslineManual: () =>
    invoke<DesktopSnapshot>('install_claude_statusline_manual'),
  uninstallClaudeStatusline: () => invoke<DesktopSnapshot>('uninstall_claude_statusline'),
  syncCopilotLimits: () => invoke<DesktopSnapshot>('sync_copilot_limits'),
  syncClaudeSubscriptionLimits: () =>
    invoke<DesktopSnapshot>('sync_claude_subscription_limits'),
  syncCodexSubscriptionLimits: () =>
    invoke<DesktopSnapshot>('sync_codex_subscription_limits'),
  setClaudeSessionCookie: (value: string) =>
    invoke<DesktopSnapshot>('set_claude_session_cookie', { value }),
  clearClaudeSessionCookie: () =>
    invoke<DesktopSnapshot>('clear_claude_session_cookie'),
  setCodexSessionCookie: (value: string) =>
    invoke<DesktopSnapshot>('set_codex_session_cookie', { value }),
  clearCodexSessionCookie: () =>
    invoke<DesktopSnapshot>('clear_codex_session_cookie'),
  checkDesktopUpdate: () => invoke<DesktopUpdateMetadata | null>('check_desktop_update'),
  installDesktopUpdate: (onEvent: Channel<DesktopUpdateDownloadEvent>) =>
    invoke<void>('install_desktop_update', { onEvent }),
  getDoctor: () => invoke<DoctorReport>('get_doctor'),
  setReportDir: (path: string) => invoke<DesktopSnapshot>('set_report_dir', { path }),
  reportPreview: (
    format: ReportFormatId,
    period: PeriodId,
    projectIdentity: string | null,
    redacted: boolean
  ) => invoke<string>('report_preview', { format, period, projectIdentity, redacted }),
  reportProjects: (period: PeriodId) => invoke<ProjectOption[]>('report_projects', { period }),
  generateReport: (
    format: ReportFormatId,
    period: PeriodId,
    projectIdentity: string | null,
    redacted: boolean
  ) =>
    invoke<ReportResponse>('generate_report', {
      format,
      period,
      projectIdentity,
      redacted
    }),
  toggleDataSource: () => invoke<DesktopSnapshot>('toggle_data_source')
};
