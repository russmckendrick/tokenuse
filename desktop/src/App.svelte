<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { fly } from 'svelte/transition';
  import { Channel, isTauri } from '@tauri-apps/api/core';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { confirm, open as openDialog } from '@tauri-apps/plugin-dialog';
  import { Download, FolderOpen, Search, X } from '@lucide/svelte';
  import { api } from './api';
  import { count } from './format';
  import { router, type Route } from './lib/router.svelte';
  import { resolveShortcut } from './lib/shortcuts';
  import { fadeIn, pageTransition, reveal } from './motion';
  import PageHeader from './shell/PageHeader.svelte';
  import Toolbar from './shell/Toolbar.svelte';
  import Jump from './shell/Jump.svelte';
  import FlowPage from './routes/FlowPage.svelte';
  import SessionsPage from './routes/SessionsPage.svelte';
  import Sidebar from './shell/Sidebar.svelte';
  import StatusBar from './shell/StatusBar.svelte';
  import TrayPopover from './TrayPopover.svelte';
  import QueryStatus from './components/QueryStatus.svelte';
  import CoachPage from './routes/CoachPage.svelte';
  import ModelsPage from './routes/ModelsPage.svelte';
  import ScrollbackPage from './routes/ScrollbackPage.svelte';
  import OverviewPage from './routes/OverviewPage.svelte';
  import ProjectsPage from './routes/ProjectsPage.svelte';
  import ToolsPage from './routes/ToolsPage.svelte';
  import AnalyticsPage from './routes/AnalyticsPage.svelte';
  import ConfigView from './views/ConfigView.svelte';
  import ProjectPage from './routes/ProjectPage.svelte';
  import ModelPage from './routes/ModelPage.svelte';
  import SessionView from './views/SessionView.svelte';
  import type {
    ConfigRow,
    DesktopSnapshot,
    DesktopUpdateDownloadEvent,
    DesktopUpdateMetadata,
    PeriodId,
    ProjectOption,
    ReportFormatId,
    SessionDetailView,
    SessionOption,
    ShortcutHint,
    SortId,
    ToolId
  } from './types';

  type ModalKind = 'jump' | 'shortcuts' | 'project' | 'session' | 'currency' | 'report' | 'subscription_cookie' | null;
  type SubscriptionProvider = 'claude' | 'codex';
  type DesktopUpdateUiState = {
    checking: boolean;
    installing: boolean;
    checked: boolean;
    available: DesktopUpdateMetadata | null;
    message: string | null;
    downloaded: number;
    total: number | null;
  };

  let graphAttempt = 0;
  const THEME = 'tokenuse.theme';
  let light = localStorage.getItem(THEME) === 'light';
  $: {
    const theme = light ? 'light' : 'dark';
    document.documentElement.dataset.theme = theme;
    if (isTauri()) void getCurrentWindow().setTheme(theme).catch(() => {});
  }

  function toggleTheme() {
    light = !light;
    localStorage.setItem(THEME, light ? 'light' : 'dark');
  }

  function syncTheme(event: StorageEvent) {
    if (event.key === THEME) light = event.newValue === 'light';
  }

  const SIDEBAR_COLLAPSED_KEY = 'tokenuse.sidebar.collapsed';

  function currentWindowLabel() {
    try {
      return getCurrentWindow().label;
    } catch {
      return 'main';
    }
  }

  const isTrayPopover = currentWindowLabel() === 'tray-popover';

  let snapshot: DesktopSnapshot | null = null;
  let busy = false;
  let error: string | null = null;
  let modal: ModalKind = null;
  let cookieProvider: SubscriptionProvider | null = null;
  let cookieValue = '';
  let codexShard0 = '';
  let codexShard1 = '';
  let codexExtraCookies = '';
  let cookieBusy = false;
  let cookieError: string | null = null;
  let overviewPage: ReturnType<typeof OverviewPage> | undefined;
  let coachPage: CoachPage | undefined;
  let scrollbackPage: ScrollbackPage | undefined;
  let sessionView: SessionView | undefined;
  let sessionDetail: SessionDetailView | null = null;
  let query = '';
  let reportFormat: ReportFormatId = 'html';
  let reportPeriod: PeriodId = 'week';
  let reportProjectIdentity = '';
  let reportProjects: ProjectOption[] = [];
  let reportRedacted = false;
  let clearingData = false;
  let pollTimer: number | undefined;
  let toastTimer: number | undefined;
  let sidebarCollapsed = false;
  let toastMessage: string | null = null;
  let toastTone = 'info';
  let observedError: string | null = null;
  let desktopUpdate: DesktopUpdateUiState = resetDesktopUpdate();

  function resetDesktopUpdate(): DesktopUpdateUiState {
    return {
      checking: false,
      installing: false,
      checked: false,
      available: null,
      message: null,
      downloaded: 0,
      total: null
    };
  }

  onMount(() => {
    window.addEventListener('storage', syncTheme);
    return () => window.removeEventListener('storage', syncTheme);
  });

  onMount(() => {
    if (isTrayPopover) return;

    sidebarCollapsed = localStorage.getItem(SIDEBAR_COLLAPSED_KEY) === '1';
    void load();
    pollTimer = window.setInterval(() => void loadSilent(), 3000);
    window.addEventListener('keydown', handleKey);

    return () => {
      if (pollTimer !== undefined) {
        window.clearInterval(pollTimer);
      }
      if (toastTimer !== undefined) {
        window.clearTimeout(toastTimer);
      }
      window.removeEventListener('keydown', handleKey);
    };
  });

  async function load() {
    await commit(() => api.snapshot());
  }

  let polling = false;
  let revision = 0;
  async function loadSilent() {
    if (polling || busy || !snapshot || document.hidden) return;
    polling = true;
    const current = snapshot;
    const token = revision;
    try {
      const update = await api.poll();
      if (current !== snapshot || token !== revision || busy) return;
      if (update.data_generation !== current.data_generation) {
        const next = await api.snapshot();
        if (current !== snapshot || token !== revision || busy) return;
        snapshot = next;
      } else if (update.status !== current.status || update.status_tone !== current.status_tone ||
          update.mcp_http.running !== current.mcp_http.running || update.mcp_http.last_error !== current.mcp_http.last_error) {
        snapshot = { ...current, ...update };
      } else return;
      if (snapshot.status && snapshot.status !== current.status) {
        showStatusToast(snapshot.status, snapshot.status_tone);
      }
    } catch {
      // A failed poll leaves the last known snapshot in place.
    } finally {
      polling = false;
    }
  }

  async function commit(action: () => Promise<DesktopSnapshot>) {
    const token = ++revision;
    busy = true;
    error = null;
    try {
      const next = await action();
      if (token !== revision) return;
      snapshot = next;
      if (next.status) showStatusToast(next.status, next.status_tone);
    } catch (err) {
      if (token === revision) error = err instanceof Error ? err.message : String(err);
    } finally {
      if (token === revision) busy = false;
    }
  }

  type Visit = {route: Route; scroll: number; height: number};
  let past: Visit[] = [];
  let future: Visit[] = [];

  function here(): Visit {
    return { route: { ...router.route }, scroll: pageScrollEl?.scrollTop ?? 0, height: pageScrollEl?.scrollHeight ?? 0 };
  }

  function navigate(next: Route) {
    cancelScrollRestore();
    if (JSON.stringify(next) !== JSON.stringify(router.route)) {
      past = [...past.slice(-79), here()];
      future = [];
    }
    router.go(next);
    pageScrollEl?.scrollTo({ top: 0 });
  }

  async function travel(forward = false) {
    const stack = forward ? future : past;
    const dest = stack.at(-1);
    if (!dest) return;
    const current = here();
    if (dest.route.sessionKey) {
      try {
        const detail = await api.getSessionDetail(dest.route.sessionKey);
        if (stack !== (forward ? future : past)) return;
        sessionDetail = detail;
      } catch (err) {
        error = String(err);
        return;
      }
    } else sessionDetail = null;
    if (forward) {
      past = [...past, current];
      future = future.slice(0, -1);
    } else {
      future = [...future, current];
      past = past.slice(0, -1);
    }
    router.go(dest.route);
    await tick();
    restorePageScroll(dest.scroll, dest.height);
  }

  $: origin = past.at(-1)?.route ?? null;

  function toggleSidebar() {
    sidebarCollapsed = !sidebarCollapsed;
    localStorage.setItem(SIDEBAR_COLLAPSED_KEY, sidebarCollapsed ? '1' : '0');
  }

  type PageControls = { period: boolean; tool: boolean; sort: boolean; project: boolean };

  // Which global filters a page exposes. One source of truth for the header
  // controls, the keyboard shortcuts that drive them, and the status-bar
  // hints, so a shortcut is only advertised (and only acts) where its control
  // is on screen.
  function pageControls(route: Route): PageControls {
    const page = route.page;
    const flow = page === 'graph' || page === 'trace' || page === 'matrix';
    if (page === 'sessions') return {period:true, tool:true, sort:true, project:true};
    return {
      period:
        page !== 'config' &&
        page !== 'session' &&
        page !== 'scrollback' &&
        (page !== 'tools' || route.tool !== undefined),
      tool: page === 'overview' || page === 'analytics' || flow || page === 'coach',
      sort:
        page !== 'config' &&
        page !== 'session' &&
        !flow &&
        page !== 'coach' &&
        page !== 'scrollback' &&
        (page !== 'models' || route.model !== undefined),
      project:
        page === 'overview' ||
        page === 'analytics' ||
        flow ||
        page === 'coach' ||
        (page === 'projects' && !route.project)
    };
  }

  function pageTitle(route: Route, currentSnapshot: DesktopSnapshot | null): string {
    if (!currentSnapshot) return '';
    const nav = currentSnapshot.copy.nav;
    switch (route.page) {
      case 'overview':
        return nav.overview;
      case 'analytics':
        return nav.analytics;
      case 'graph':
        return currentSnapshot.copy.desktop.open_3d;
      case 'trace':
      case 'matrix':
      case 'sessions':
        return currentSnapshot.copy.desktop[route.page];
      case 'coach':
        return nav.coach;
      case 'tools': {
        if (route.tool) {
          const tool = currentSnapshot.tools.find((t) => t.value === route.tool);
          if (tool) return tool.label;
        }
        return nav.tools;
      }
      case 'models':
        return route.model?.label ?? nav.models;
      case 'scrollback':
        return currentSnapshot.copy.desktop.scrollback;
      case 'projects':
        return route.project?.label ?? nav.projects;
      case 'config':
        return currentSnapshot.copy.desktop.config;
      case 'session':
        return nav.session;
    }
  }

  // `router.route` is rune state read from a legacy component: a `$:`
  // statement only re-runs when its local dependencies (here `snapshot`)
  // change, so a title derived there went stale on tool-to-tool navigation
  // (Claude Code -> Codex kept "Claude Code"). Template expressions track
  // rune reads, so the header calls pageTitle() directly.

  function openQuickView() {
    closeModal();
    void api.toggleQuickView().catch(err => showStatusToast(String(err), 'error'));
  }

  function openModal(kind: Exclude<ModalKind, null>) {
    modal = kind;
    query = '';
    if (kind === 'report') {
      reportFormat = snapshot?.report_formats[0]?.value ?? 'html';
      reportPeriod = snapshot?.period ?? 'week';
      reportProjects = [];
      reportProjectIdentity = snapshot?.project.identity ?? '';
      void selectReportPeriod(reportPeriod);
      reportRedacted = false;
    }
  }

  function openCookieModal(provider: SubscriptionProvider) {
    cookieProvider = provider;
    cookieValue = '';
    codexShard0 = '';
    codexShard1 = '';
    codexExtraCookies = '';
    cookieError = null;
    cookieBusy = false;
    openModal('subscription_cookie');
  }

  function composedCookieValue(): string {
    if (cookieProvider === 'codex') {
      const s0 = codexShard0.trim();
      const s1 = codexShard1.trim();
      if (!s0 || !s1) return '';
      const parts = [
        `__Secure-next-auth.session-token.0=${s0}`,
        `__Secure-next-auth.session-token.1=${s1}`
      ];
      const extra = codexExtraCookies.trim().replace(/^Cookie:\s*/i, '');
      if (extra) parts.push(extra);
      return parts.join('; ');
    }
    return cookieValue.trim();
  }

  function cookieFormReady(): boolean {
    if (cookieProvider === 'codex') {
      return codexShard0.trim().length > 0 && codexShard1.trim().length > 0;
    }
    return cookieValue.trim().length > 0;
  }

  function cookieIsSet(provider: SubscriptionProvider | null): boolean {
    if (!snapshot || !provider) return false;
    return provider === 'claude'
      ? snapshot.subscription_cookies.claude_set
      : snapshot.subscription_cookies.codex_set;
  }

  function cookieProviderLabel(provider: SubscriptionProvider | null): string {
    return provider === 'codex' ? 'ChatGPT (Codex)' : 'Claude.ai';
  }

  async function saveAndSyncCookie() {
    if (!cookieProvider) return;
    const composed = composedCookieValue();
    if (!composed) {
      cookieError =
        cookieProvider === 'codex'
          ? 'Paste both __Secure-next-auth.session-token.0 and .1 shards.'
          : 'Paste the cookie value first.';
      return;
    }
    cookieBusy = true;
    cookieError = null;
    try {
      snapshot =
        cookieProvider === 'claude'
          ? await api.setClaudeSessionCookie(composed)
          : await api.setCodexSessionCookie(composed);
      snapshot =
        cookieProvider === 'claude'
          ? await api.syncClaudeSubscriptionLimits()
          : await api.syncCodexSubscriptionLimits();
      cookieValue = '';
      codexShard0 = '';
      codexShard1 = '';
      codexExtraCookies = '';
      closeModal();
    } catch (err) {
      cookieError = err instanceof Error ? err.message : String(err);
    } finally {
      cookieBusy = false;
    }
  }

  async function syncWithStoredCookie() {
    if (!cookieProvider) return;
    cookieBusy = true;
    cookieError = null;
    try {
      snapshot =
        cookieProvider === 'claude'
          ? await api.syncClaudeSubscriptionLimits()
          : await api.syncCodexSubscriptionLimits();
      closeModal();
    } catch (err) {
      cookieError = err instanceof Error ? err.message : String(err);
    } finally {
      cookieBusy = false;
    }
  }

  async function clearStoredCookie() {
    if (!cookieProvider) return;
    cookieBusy = true;
    cookieError = null;
    try {
      snapshot =
        cookieProvider === 'claude'
          ? await api.clearClaudeSessionCookie()
          : await api.clearCodexSessionCookie();
    } catch (err) {
      cookieError = err instanceof Error ? err.message : String(err);
    } finally {
      cookieBusy = false;
    }
  }

  function closeModal() {
    modal = null;
    query = '';
  }

  let pageScrollEl: HTMLElement | null = null;
  let scrollRestoreObserver: ResizeObserver | null = null;

  function cancelScrollRestore() {
    scrollRestoreObserver?.disconnect();
    scrollRestoreObserver = null;
  }

  /** The return page loads parts of its content async. Applying the saved
   * offset against a partially-built layout would pin the wrong content (and
   * scroll anchoring then keeps it wrong), so wait until the page has grown
   * back to the height the offset was saved against. */
  function restorePageScroll(top: number, height: number) {
    cancelScrollRestore();
    const el = pageScrollEl;
    if (!el) return;
    const apply = () => {
      if (el.scrollHeight < height - 8) return false;
      el.scrollTop = top;
      return true;
    };
    if (apply()) return;
    const content = el.firstElementChild;
    if (!content) return;
    const observer = new ResizeObserver(() => {
      if (apply() && scrollRestoreObserver === observer) cancelScrollRestore();
    });
    observer.observe(content);
    scrollRestoreObserver = observer;
  }

  async function openSession(key: string) {
    const from = router.route;
    const token = ++revision;
    busy = true;
    error = null;
    try {
      const detail = await api.getSessionDetail(key);
      if (token !== revision || router.route !== from) return;
      sessionDetail = detail;
      navigate({ page: 'session', sessionKey: key });
      await tick();
      pageScrollEl?.scrollTo({ top: 0 });
    } catch (err) {
      if (token === revision && router.route === from) error = err instanceof Error ? err.message : String(err);
    } finally {
      if (token === revision) busy = false;
    }
  }

  function closeSession() { void travel(); }

  /** Open a project's page from a ranked-table row, which only carries the
   * display label; resolve the identity via the snapshot's project options. */
  async function openProject(name: string) {
    const option = snapshot?.projects.find((project) => project.identity !== null && project.label === name);
    await openProjectPage(option?.identity ?? null, name);
  }

  async function openProjectPage(identity: string | null, label: string) {
    if (identity) {
      await openDrill({ page: 'projects', project: { identity, label } });
    } else {
      navigate({ page: 'projects' });
      await tick();
      pageScrollEl?.scrollTo({ top: 0 });
    }
  }

  async function openModelPage(id: string, label: string) {
    await openDrill({ page: 'models', model: { id, label } });
  }

  function openDrill(target: Route) { navigate(target); }
  function popDrill() { void travel(); }

  // Called from the template (not a `$:` statement) so the `router.route`
  // read stays reactive; see the pageTitle() note above.
  function drillBackLabel(route: Route, target: Route | null, currentSnapshot: DesktopSnapshot | null): string {
    if (!currentSnapshot) return '';
    if (target) return pageTitle(target, currentSnapshot);
    return route.model ? currentSnapshot.copy.nav.models : currentSnapshot.copy.nav.projects;
  }

  /** Client-side navigation keys; everything else falls through to the shared keymap. */
  function clientNavTarget(event: KeyboardEvent): Route | null {
    if (event.ctrlKey || event.altKey || event.metaKey) return null;
    if (event.key === 'Tab') {
      return router.cycle(event.shiftKey ? -1 : 1);
    }
    switch (event.key) {
      case 'o':
        return { page: 'overview' };
      case 'd':
        return { page: 'analytics' };
      case 'h':
        return { page: 'coach' };
      case 'u':
        return { page: 'tools' };
      case 'c':
        return { page: 'config' };
      case '/':
        return { page: 'scrollback' };
      default:
        return null;
    }
  }

  function handleKey(event: KeyboardEvent) {
    if (event.defaultPrevented) return;
    if (!modal && snapshot && (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault();
      openModal('jump');
      return;
    }
    const target = event.target as HTMLElement | null;
    if (
      (target?.tagName === 'INPUT' || target?.tagName === 'SELECT' || target?.tagName === 'TEXTAREA') &&
      event.key !== 'Escape'
    ) {
      return;
    }
    if (!snapshot) return;

    const action = resolveShortcut(event);

    if (action?.kind === 'escape') {
      event.preventDefault();
      if (modal) closeModal();
      else if (router.route.page === 'session') {
        if (!sessionView?.dismiss()) closeSession();
      }
      else if (overviewPage?.dismiss() || scrollbackPage?.dismiss() || coachPage?.dismiss()) return;
      else if (router.route.model || router.route.project) void popDrill();
      return;
    }

    if (modal) return;
    if (event.key === '?') {
      event.preventDefault();
      openModal('shortcuts');
      return;
    }

    if (router.route.page !== 'session') {
      const targetRoute = clientNavTarget(event);
      if (targetRoute) {
        event.preventDefault();
        if (targetRoute.page === 'scrollback') {
          if (!scrollbackPage) navigate(targetRoute);
          void tick().then(() => scrollbackPage?.focus());
        } else navigate(targetRoute);
        return;
      }
    }

    if (!action) return;
    const controls = pageControls(router.route);

    switch (action.kind) {
      case 'period':
        if (!controls.period) return;
        event.preventDefault();
        setPeriod(action.period);
        return;
      case 'cycle-tool': {
        if (!controls.tool) return;
        event.preventDefault();
        const tools = snapshot.tools;
        const idx = tools.findIndex((tool) => tool.value === snapshot?.tool);
        const next = tools[(idx + 1 + tools.length) % tools.length];
        void commit(() => api.setTool(next.value));
        return;
      }
      case 'cycle-sort': {
        if (!controls.sort) return;
        event.preventDefault();
        const sorts = snapshot.sorts;
        const idx = sorts.findIndex((sort) => sort.value === snapshot?.sort);
        const next = sorts[(idx + 1 + sorts.length) % sorts.length];
        void commit(() => api.setSort(next.value));
        return;
      }
      case 'toggle-source':
        event.preventDefault();
        void commit(() => api.toggleDataSource());
        return;
      case 'open-project-picker':
        if (!controls.project) return;
        event.preventDefault();
        openModal('project');
        return;
      case 'open-session-picker':
        event.preventDefault();
        openModal('session');
        return;
      case 'open-report':
        event.preventDefault();
        openModal('report');
        return;
      case 'refresh':
        event.preventDefault();
        void commit(() => api.refreshArchive());
        return;
    }
  }

  function setToolFromEvent(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value as ToolId;
    void commit(() => api.setTool(value));
  }

  function setSortFromEvent(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value as SortId;
    void commit(() => api.setSort(value));
  }

  let pendingPeriod: PeriodId | null = null;
  async function setPeriod(period: PeriodId) {
    if (pendingPeriod) {
      pendingPeriod = period;
      return;
    }
    if (period === snapshot?.period) return;
    pendingPeriod = period;
    while (pendingPeriod) {
      const requested: PeriodId = pendingPeriod;
      await commit(() => api.setPeriod(requested));
      if (pendingPeriod === requested) pendingPeriod = null;
    }
  }

  function setAlert(coach: boolean, enabled: boolean) {
    void commit(() => api.setAlertEnabled(coach, enabled));
  }

  function setOpenAtLoginFromEvent(event: Event) {
    const enabled = (event.currentTarget as HTMLInputElement).checked;
    void commit(() => api.setOpenAtLogin(enabled));
  }

  function setShowDockOrTaskbarIconFromEvent(event: Event) {
    const enabled = (event.currentTarget as HTMLInputElement).checked;
    void commit(() => api.setShowDockOrTaskbarIcon(enabled));
  }

  function setMcpHttpEnabledFromEvent(event: Event) {
    const enabled = (event.currentTarget as HTMLInputElement).checked;
    void commit(() => api.setMcpHttpEnabled(enabled));
  }

  function setMcpHttpPortFromEvent(event: Event) {
    const parsed = Number((event.currentTarget as HTMLInputElement).value.trim());
    if (Number.isInteger(parsed) && parsed >= 1 && parsed <= 65535) {
      void commit(() => api.setMcpHttpPort(parsed));
    }
  }

  function setPlanPriceFromEvent(id: string, event: Event) {
    const raw = (event.currentTarget as HTMLInputElement).value.trim();
    const parsed = raw === '' ? Number.NaN : Number(raw);
    const price = Number.isFinite(parsed) && parsed > 0 ? parsed : null;
    void commit(() => api.setPlanPrice(id, price));
  }

  function filteredProjects(): ProjectOption[] {
    if (!snapshot) return [];
    const needle = query.trim().toLowerCase();
    return snapshot.projects.filter((project) => {
      return !needle || project.label.toLowerCase().includes(needle);
    });
  }

  function filteredSessions(): SessionOption[] {
    if (!snapshot) return [];
    const needle = query.trim().toLowerCase();
    return snapshot.sessions.filter((session) => {
      return (
        !needle ||
        session.project.toLowerCase().includes(needle) ||
        session.tool.toLowerCase().includes(needle) ||
        session.date.toLowerCase().includes(needle) ||
        session.key.toLowerCase().includes(needle)
      );
    });
  }

  function filteredCurrencies(): string[] {
    if (!snapshot) return [];
    const needle = query.trim().toLowerCase();
    return snapshot.currencies.filter((currency) => !needle || currency.toLowerCase().includes(needle));
  }

  async function chooseReportDir() {
    if (!snapshot) return;
    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath: snapshot.report_dir
    });
    if (typeof selected === 'string') {
      await commit(() => api.setReportDir(selected));
    }
  }

  async function runReport() {
    busy = true;
    error = null;
    try {
      const result = await api.generateReport(reportFormat, reportPeriod, reportProjectIdentity || null, reportRedacted);
      snapshot = result.snapshot;
      closeModal();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function selectReportPeriod(period: PeriodId) {
    reportPeriod = period;
    reportProjects = [];
    try {
      const projects = await api.reportProjects(period);
      if (reportPeriod !== period || modal !== 'report') return;
      reportProjects = projects;
      if (!reportProjects.some((project) => project.identity === reportProjectIdentity)) {
        reportProjectIdentity = '';
      }
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function activeSortLabel() {
    if (!snapshot) return '';
    return snapshot.sorts.find((sort) => sort.value === snapshot?.sort)?.label ?? '';
  }

  function usageTone(tool: string, index: number) {
    const normalized = tool.toLowerCase();
    if (normalized.includes('codex')) return 'orange';
    if (normalized.includes('claude')) return 'magenta';
    if (tool === snapshot?.copy.tools.cursor || normalized.includes('cursor')) return 'blue';
    if (normalized.includes('copilot')) return 'green';
    if (tool === snapshot?.copy.tools.gemini || normalized.includes('gemini')) return 'cyan';
    if (tool === snapshot?.copy.tools.muse_code || normalized === 'muse-code') return 'yellow';
    return ['cyan', 'yellow', 'magenta', 'green'][index % 4];
  }

  function configAction(row: ConfigRow) {
    void runConfigAction(row);
  }

  async function runConfigAction(row: ConfigRow) {
    if (!snapshot) return;
    switch (row.id) {
      case 'currency_override':
        openModal('currency');
        break;
      case 'rates_json':
        if (await confirmDownload(snapshot.copy.modals.download_rates_title, snapshot.copy.modals.download_latest_rates_message)) {
          await commit(() => api.refreshCurrencyRates());
        }
        break;
      case 'litellm_prices':
        if (await confirmDownload(snapshot.copy.modals.download_prices_title, snapshot.copy.modals.download_latest_prices_message)) {
          await commit(() => api.refreshPricingSnapshot());
        }
        break;
      case 'claude_statusline':
        await runClaudeStatuslineAction(row);
        break;
      case 'claude_limits':
        await commit(() => api.syncClaudeLimits());
        break;
      case 'copilot_limits':
        if (
          await confirmDownload(
            snapshot.copy.modals.sync_copilot_limits_title,
            snapshot.copy.modals.sync_copilot_limits_message,
            snapshot.copy.actions.sync
          )
        ) {
          await commit(() => api.syncCopilotLimits());
        }
        break;
      case 'claude_subscription_limits':
        openCookieModal('claude');
        break;
      case 'codex_subscription_limits':
        openCookieModal('codex');
        break;
      case 'clear_data':
        if (await confirmClearData()) {
          await runClearData();
        }
        break;
    }
  }

  async function runClaudeStatuslineAction(row: ConfigRow) {
    if (!snapshot) return;
    const installedPrefix = snapshot.copy.config.values.statusline_installed_passthrough.split(' · ')[0];
    const isInstalled = row.value.startsWith(installedPrefix);
    const c = snapshot.copy;
    if (isInstalled) {
      try {
        const ok = await confirm(c.modals.uninstall_claude_statusline_message, {
          title: c.modals.uninstall_claude_statusline_title,
          kind: 'warning',
          okLabel: c.actions.uninstall,
          cancelLabel: c.actions.cancel
        });
        if (ok) await commit(() => api.uninstallClaudeStatusline());
      } catch (err) {
        error = err instanceof Error ? err.message : String(err);
      }
      return;
    }
    try {
      const ok = await confirm(c.modals.install_claude_statusline_message, {
        title: c.modals.install_claude_statusline_title,
        kind: 'info',
        okLabel: c.actions.install,
        cancelLabel: c.actions.cancel
      });
      if (ok) {
        await commit(() => api.installClaudeStatusline());
        return;
      }
      const manual = await confirm(c.modals.install_claude_statusline_manual_message, {
        title: c.modals.install_claude_statusline_manual_title,
        kind: 'info',
        okLabel: c.actions.install_manual,
        cancelLabel: c.actions.cancel
      });
      if (manual) await commit(() => api.installClaudeStatuslineManual());
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function confirmDownload(title: string, message: string, okLabel = snapshot?.copy.actions.download ?? '') {
    try {
      return await confirm(message, {
        title,
        kind: 'warning',
        okLabel,
        cancelLabel: snapshot?.copy.actions.cancel ?? ''
      });
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      return false;
    }
  }

  async function confirmClearData() {
    if (!snapshot) return false;
    try {
      return await confirm(snapshot.copy.modals.clear_data_message, {
        title: snapshot.copy.modals.clear_data_question,
        kind: 'warning',
        okLabel: snapshot.copy.actions.clear_data,
        cancelLabel: snapshot.copy.actions.cancel
      });
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      return false;
    }
  }

  async function runClearData() {
    busy = true;
    clearingData = true;
    error = null;
    try {
      snapshot = await api.clearData();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      clearingData = false;
      busy = false;
    }
  }

  async function checkDesktopUpdate() {
    if (!snapshot) return;
    busy = true;
    error = null;
    desktopUpdate = {
      ...resetDesktopUpdate(),
      checking: true,
      message: snapshot.copy.updates.checking
    };

    try {
      const update = await api.checkDesktopUpdate();
      desktopUpdate = {
        ...desktopUpdate,
        checking: false,
        checked: true,
        available: update,
        message: update
          ? copyTemplate(snapshot.copy.updates.available, { version: update.version })
          : snapshot.copy.updates.up_to_date
      };
    } catch (err) {
      desktopUpdate = {
        ...desktopUpdate,
        checking: false,
        checked: true,
        available: null,
        message: updateFailureMessage(err)
      };
    } finally {
      busy = false;
    }
  }

  async function installDesktopUpdate() {
    if (!snapshot || !desktopUpdate.available) return;
    busy = true;
    error = null;
    desktopUpdate = {
      ...desktopUpdate,
      installing: true,
      downloaded: 0,
      total: null,
      message: snapshot.copy.updates.installing
    };

    const onEvent = new Channel<DesktopUpdateDownloadEvent>();
    onEvent.onmessage = (event) => handleDesktopUpdateDownloadEvent(event);

    try {
      await api.installDesktopUpdate(onEvent);
      desktopUpdate = {
        ...desktopUpdate,
        installing: false,
        message: snapshot.copy.updates.installed_restarting
      };
    } catch (err) {
      desktopUpdate = {
        ...desktopUpdate,
        installing: false,
        message: updateFailureMessage(err)
      };
    } finally {
      busy = false;
    }
  }

  function handleDesktopUpdateDownloadEvent(event: DesktopUpdateDownloadEvent) {
    if (!snapshot) return;
    switch (event.event) {
      case 'started':
        desktopUpdate = {
          ...desktopUpdate,
          total: event.data.contentLength,
          message: snapshot.copy.updates.download_started
        };
        break;
      case 'progress': {
        const downloaded = desktopUpdate.downloaded + event.data.chunkLength;
        desktopUpdate = {
          ...desktopUpdate,
          downloaded,
          message: desktopUpdate.total === null
            ? copyTemplate(snapshot.copy.updates.download_progress_unknown, {
                downloaded: formatBytes(downloaded)
              })
            : copyTemplate(snapshot.copy.updates.download_progress, {
                downloaded: formatBytes(downloaded),
                total: formatBytes(desktopUpdate.total)
              })
        };
        break;
      }
      case 'finished':
        desktopUpdate = {
          ...desktopUpdate,
          message: snapshot.copy.updates.download_finished
        };
        break;
    }
  }

  function updateFailureMessage(err: unknown) {
    const detail = err instanceof Error ? err.message : String(err);
    return snapshot
      ? copyTemplate(snapshot.copy.updates.failed, { error: detail })
      : detail;
  }

  function copyTemplate(template: string, values: Record<string, string>) {
    return Object.entries(values).reduce(
      (out, [key, value]) => out.split(`{${key}}`).join(value),
      template
    );
  }

  function formatBytes(value: number) {
    const units = ['B', 'KB', 'MB', 'GB'];
    let amount = value;
    let index = 0;
    while (amount >= 1024 && index < units.length - 1) {
      amount /= 1024;
      index += 1;
    }
    return `${amount >= 10 || index === 0 ? amount.toFixed(0) : amount.toFixed(1)} ${units[index]}`;
  }

  function showStatusToast(message: string, tone: string) {
    if (toastTimer !== undefined) window.clearTimeout(toastTimer);
    toastMessage = message;
    toastTone = tone;
    toastTimer = window.setTimeout(
      () => {
        toastMessage = null;
        toastTimer = undefined;
      },
      tone === 'error' ? 8000 : 4200
    );
  }

  $: {
    if (!error) {
      observedError = null;
    } else if (error !== observedError) {
      observedError = error;
      showStatusToast(error, 'error');
    }
  }

  // Status-bar hints advertise only the shortcuts the active page honours
  // (DESIGN.md "Status bar"): filter-bound hints follow pageControls().
  const HINT_CONTROLS: Record<string, keyof PageControls> = {
    period_today: 'period',
    period_week: 'period',
    period_thirty_days: 'period',
    period_month: 'period',
    period_all_time: 'period',
    cycle_tool: 'tool',
    cycle_sort: 'sort',
    open_project_picker: 'project'
  };

  function statusHints(route: Route): ShortcutHint[] {
    if (!snapshot) return [];
    const controls = pageControls(route);
    return (snapshot.copy.keymap.footers['desktop'] ?? []).filter((hint) => {
      const control = HINT_CONTROLS[hint.action];
      return !control || controls[control];
    });
  }
</script>

{#if isTrayPopover}
  <TrayPopover />
{:else if snapshot}
  <div class="app-shell" class:is-busy={busy} class:sidebar-collapsed={sidebarCollapsed}>
    <Toolbar copy={snapshot.copy} title={pageTitle(router.route, snapshot)} route={router.route}
      {light} {toggleTheme} collapsed={sidebarCollapsed} {toggleSidebar}
      canBack={past.length > 0} canForward={future.length > 0}
      back={() => travel()} forward={() => travel(true)} jump={() => openModal('jump')}
      refresh={() => commit(() => api.refreshArchive())} openReport={() => openModal('report')} />
    <Sidebar {snapshot} route={router.route} collapsed={sidebarCollapsed} {navigate} />

    <div class="content">
      <PageHeader
        copy={snapshot.copy}
        overview={router.route.page === 'overview'}
        routeKey={router.route.page}
        {snapshot}
        showPeriod={pageControls(router.route).period}
        showTool={pageControls(router.route).tool}
        showSort={pageControls(router.route).sort && (router.route.page !== 'tools' || !!router.route.tool)}
        showProject={pageControls(router.route).project}
        {pendingPeriod}
        {setPeriod}
        setTool={setToolFromEvent}
        setSort={setSortFromEvent}
        openProjectPicker={() => openModal('project')}
      />

      {#if busy}<div class="progress" role="status" aria-label={snapshot.copy.desktop.loading_label}></div>{/if}
      <main
        class="page-scroll"
        class:overview={router.route.page === 'overview'}
        class:list-route={(router.route.page === 'tools' && !router.route.tool) ||
          router.route.page === 'scrollback' || router.route.page === 'session' || router.route.page === 'sessions' ||
          (router.route.page === 'projects' && !router.route.project) ||
          (router.route.page === 'models' && !router.route.model)}
        class:graph-route={router.route.page === 'graph'}
        bind:this={pageScrollEl}
      >
        {#key `${router.route.page}:${router.route.tool ?? ''}:${router.route.project?.identity ?? ''}:${router.route.model?.id ?? ''}`}
          <div class="route-view" use:pageTransition>
            {#if router.route.page === 'overview'}
              <OverviewPage bind:this={overviewPage} {snapshot} {light} {openProjectPage} {openModelPage} {navigate} {openSession} />
            {:else if router.route.page === 'trace' || router.route.page === 'matrix'}
              <FlowPage {snapshot} matrix={router.route.page === 'matrix'} {openSession} {openProjectPage} {openModelPage} {navigate} />
            {:else if router.route.page === 'sessions'}
              <SessionsPage {snapshot} {openSession} />
            {:else if router.route.page === 'analytics'}
              <AnalyticsPage {snapshot} openSessionPicker={() => openModal('session')} {openSession} {openProject} openModel={openModelPage} />
            {:else if router.route.page === 'graph'}
              {#key graphAttempt}
              {#await import('./routes/GraphPage.svelte')}
                <div class="loading">{snapshot.copy.graph.loading}</div>
              {:then graph}
              <svelte:component this={graph.default}
                {light}
                {snapshot}
                {openProjectPage}
                {openModelPage}
                openToolPage={(tool) => navigate({ page: 'tools', tool })}
              />
              {:catch}
                <QueryStatus copy={snapshot.copy} error={snapshot.copy.graph.load_error} retry={() => graphAttempt++}/>
              {/await}
              {/key}
            {:else if router.route.page === 'coach'}
              <CoachPage {setAlert} bind:this={coachPage} {snapshot} {openSession} {openProject} />
            {:else if router.route.page === 'scrollback'}
              <ScrollbackPage bind:this={scrollbackPage} {snapshot} {openSession} />
            {:else if router.route.page === 'tools'}
              <ToolsPage {snapshot} setSort={setSortFromEvent} tool={router.route.tool} {usageTone} {navigate} {openSession} {openProject} openModel={openModelPage} />
            {:else if router.route.page === 'models'}
              {#if router.route.model}
                <ModelPage {snapshot} model={router.route.model} {openSession} {openProject} backLabel={drillBackLabel(router.route, origin, snapshot)} goBack={popDrill} />
              {:else}
                <ModelsPage {snapshot} {openModelPage} {setPeriod} />
              {/if}
            {:else if router.route.page === 'projects'}
              {#if router.route.project}
                <ProjectPage {snapshot} project={router.route.project} {openSession} openModel={openModelPage} backLabel={drillBackLabel(router.route, origin, snapshot)} goBack={popDrill} />
              {:else}
                <ProjectsPage {snapshot} {openProjectPage} />
              {/if}
            {:else if router.route.page === 'config'}
              <ConfigView
                {snapshot}
                {configAction}
                chooseExportDir={chooseReportDir}
                refreshArchive={() => commit(() => api.refreshArchive())}
                {desktopUpdate}
                checkDesktopUpdate={() => void checkDesktopUpdate()}
                installDesktopUpdate={() => void installDesktopUpdate()}
                toggleSampleData={() => void commit(() => api.toggleDataSource())}
                {setAlert}
                setShowAllTools={enabled => void commit(() => api.setShowAllTools(enabled))}
                {setOpenAtLoginFromEvent}
                {setShowDockOrTaskbarIconFromEvent}
                {setPlanPriceFromEvent}
                {setMcpHttpEnabledFromEvent}
                {setMcpHttpPortFromEvent}
              />
            {:else if router.route.page === 'session'}
              <SessionView
                {snapshot}
                session={sessionDetail}
                backLabel={pageTitle(origin ?? {page:'sessions'}, snapshot)}
                {closeSession}
                bind:this={sessionView}
              />
            {/if}
          </div>
        {/key}
      </main>

    </div>
      <StatusBar
        shortcuts={() => openModal('shortcuts')}
        quick={openQuickView}
        copy={snapshot.copy}
        source={snapshot.source}
        currency={snapshot.currency}
        hints={statusHints(router.route)}
        sortLabel={activeSortLabel()}
      />

    {#if toastMessage}
      <div
        class="status-toast"
        class:error={toastTone === 'error'}
        class:success={toastTone === 'success'}
        class:warning={toastTone === 'warning'}
        class:busy={toastTone === 'busy'}
        role="status"
        aria-live="polite"
        in:fly={{ y: 6, duration: 180 }}
        out:fly={{ y: 6, duration: 360 }}
      >
        <i class="status-dot" aria-hidden="true"></i>
        <span>{toastMessage}</span>
      </div>
    {/if}
  </div>

  {#if modal}
    <div class="scrim" role="presentation" use:fadeIn>
      <button class="backdrop" type="button" aria-label={snapshot.copy.actions.close_dialog} onclick={closeModal}></button>
      <section class="modal" role="dialog" aria-modal="true" tabindex="-1" use:reveal={{ y: 8 }}>
        <div class="modal-head">
          <div class="modal-title">
            {#if modal !== 'report'}<Search size={16} />{/if}
            {modal === 'shortcuts' || modal === 'jump' ? snapshot.copy.desktop[modal] : modal === 'report'
              ? snapshot.copy.reports.modal_title
              : modal === 'subscription_cookie'
                ? (cookieProvider === 'codex'
                    ? snapshot.copy.modals.sync_codex_subscription_limits_title
                    : snapshot.copy.modals.sync_claude_subscription_limits_title)
                : snapshot.copy.modals[modal] ?? modal}
          </div>
          <button class="icon-button" type="button" title={snapshot.copy.actions.close} onclick={closeModal}><X size={16} /></button>
        </div>

        {#if modal === 'jump'}
          <Jump {snapshot} {openQuickView} {navigate} {openModelPage} {openProjectPage} {openModal} {closeModal} {toggleTheme} {light}/>
        {:else if modal === 'shortcuts'}
          <div class="shortcuts">
            {#each [...(snapshot.copy.keymap.footers.desktop ?? []).map(h => [h.keys,h.label]),
              ['o',snapshot.copy.nav.overview],['d',snapshot.copy.nav.analytics],['h',snapshot.copy.nav.coach],
              ['u',snapshot.copy.nav.tools],['/',snapshot.copy.desktop.scrollback],['c',snapshot.copy.desktop.config],
              [snapshot.copy.desktop.jump_key,snapshot.copy.desktop.jump],['?',snapshot.copy.desktop.shortcuts],
              [snapshot.copy.desktop.shortcut_tab,snapshot.copy.desktop.cycle],[snapshot.copy.desktop.shortcut_escape,snapshot.copy.desktop.dismiss],
              [snapshot.copy.desktop.shortcut_demo,snapshot.copy.desktop.source]] as [keys, label]}
              <span><kbd>{keys}</kbd>{label}</span>
            {/each}
          </div>
        {:else if modal === 'project'}
          <input bind:value={query} placeholder={snapshot.copy.desktop.filter_projects} />
          <div class="picker-list">
            {#each filteredProjects() as project}
              <button
                type="button"
                class:selected={project.identity === snapshot.project.identity}
                onclick={() => commit(() => api.setProject(project.identity)).then(closeModal)}
              >
                <span>{project.label}</span>
                <small>{project.cost} · {count(project.calls)} {snapshot.copy.metrics.calls}</small>
              </button>
            {/each}
          </div>
        {:else if modal === 'session'}
          <input bind:value={query} placeholder={snapshot.copy.desktop.filter_sessions} />
          <div class="picker-list">
            {#each filteredSessions() as session}
              <button type="button" onclick={() => { closeModal(); void openSession(session.key); }}>
                <span>{session.project}</span>
                <small>{session.date} · {session.tool} · {session.cost} · {count(session.calls)} {snapshot.copy.metrics.calls}</small>
              </button>
            {/each}
          </div>
        {:else if modal === 'currency'}
          <input bind:value={query} placeholder={snapshot.copy.desktop.filter_currencies} />
          <div class="currency-grid">
            {#each filteredCurrencies() as currency}
              <button
                type="button"
                class:selected={currency === snapshot.currency}
                onclick={() => commit(() => api.setCurrency(currency)).then(closeModal)}
              >
                {currency}
              </button>
            {/each}
          </div>
        {:else if modal === 'subscription_cookie'}
          <div class="cookie-modal">
            {#if cookieProvider === 'codex'}
              <p class="cookie-help">
                ChatGPT shards the NextAuth session token across two cookies. Copy each value from Dev&nbsp;Tools → Storage → Cookies on <em>chatgpt.com</em> and paste them below — both shards are required.
                {#if cookieIsSet(cookieProvider)}
                  A cookie set is already stored — leave the fields blank and use <em>Sync now</em>, or paste new values to replace them.
                {:else}
                  No cookies stored yet.
                {/if}
              </p>
              <div class="cookie-shards">
                <label class="cookie-shard">
                  <span><code>__Secure-next-auth.session-token.0</code></span>
                  <input
                    type="password"
                    autocomplete="off"
                    spellcheck="false"
                    placeholder="Paste shard 0 value (~3–4 KB)"
                    bind:value={codexShard0}
                    disabled={cookieBusy}
                  />
                </label>
                <label class="cookie-shard">
                  <span><code>__Secure-next-auth.session-token.1</code></span>
                  <input
                    type="password"
                    autocomplete="off"
                    spellcheck="false"
                    placeholder="Paste shard 1 value (~200 B)"
                    bind:value={codexShard1}
                    disabled={cookieBusy}
                  />
                </label>
                <label class="cookie-shard">
                  <span>Additional cookies <em>(optional — paste the full <code>Cookie:</code> header if Cloudflare or session-token-shards alone aren't enough)</em></span>
                  <textarea
                    autocomplete="off"
                    spellcheck="false"
                    rows="2"
                    placeholder="cf_clearance=…; __Host-next-auth.csrf-token=…"
                    bind:value={codexExtraCookies}
                    disabled={cookieBusy}
                  ></textarea>
                </label>
              </div>
            {:else}
              <p class="cookie-help">
                Paste the <code>sessionKey</code> cookie value from your {cookieProviderLabel(cookieProvider)} browser session.
                {#if cookieIsSet(cookieProvider)}
                  A cookie is already stored — leave the field blank and use <em>Sync now</em>, or paste a new value to replace it.
                {:else}
                  No cookie stored yet.
                {/if}
              </p>
              <input
                type="password"
                autocomplete="off"
                spellcheck="false"
                placeholder="Paste cookie value"
                bind:value={cookieValue}
                disabled={cookieBusy}
              />
            {/if}
            {#if cookieError}
              <div class="cookie-error">{cookieError}</div>
            {/if}
            <div class="cookie-actions">
              <button
                class="primary-command"
                type="button"
                disabled={cookieBusy || !cookieFormReady()}
                onclick={saveAndSyncCookie}
              >
                Save &amp; sync
              </button>
              <button
                type="button"
                disabled={cookieBusy || !cookieIsSet(cookieProvider)}
                onclick={syncWithStoredCookie}
              >
                Sync with stored cookie
              </button>
              <button
                class="danger"
                type="button"
                disabled={cookieBusy || !cookieIsSet(cookieProvider)}
                onclick={clearStoredCookie}
              >
                Clear stored cookie
              </button>
            </div>
            <p class="cookie-help muted">
              Stored locally in the OS keychain only.
              <a
                href={cookieProvider === 'codex'
                  ? 'https://github.com/russmckendrick/tokenuse/blob/main/docs/development/tools/codex-subscription.md'
                  : 'https://github.com/russmckendrick/tokenuse/blob/main/docs/development/tools/claude-subscription.md'}
                target="_blank"
                rel="noreferrer"
              >How to find your cookie</a>.
            </p>
          </div>
        {:else if modal === 'report'}
          <div class="export-box">
            <div class="export-path">{snapshot.report_dir}</div>
            <button type="button" onclick={chooseReportDir}><FolderOpen size={15} /> {snapshot.copy.actions.folder}</button>
          </div>
          <div class="format-grid">
            {#each snapshot.periods as period}
              <button
                type="button"
                class:selected={period.value === reportPeriod}
                onclick={() => void selectReportPeriod(period.value)}
              >
                {period.label}
              </button>
            {/each}
          </div>
          <div class="export-box">
            <select bind:value={reportProjectIdentity} aria-label={snapshot.copy.reports.project}>
              {#each reportProjects as project}
                <option value={project.identity ?? ''}>{project.label}</option>
              {/each}
            </select>
            <label><input type="checkbox" bind:checked={reportRedacted} /> {snapshot.copy.reports.redaction}</label>
          </div>
          <div class="format-grid">
            {#each snapshot.report_formats as format}
              <button
                type="button"
                class:selected={format.value === reportFormat}
                onclick={() => (reportFormat = format.value)}
              >
                {format.label}
              </button>
            {/each}
          </div>
          <button class="primary-command" type="button" disabled={!reportProjects.length || busy} onclick={runReport}><Download size={16} /> {snapshot.copy.actions.export}</button>
        {/if}
      </section>
    </div>
  {/if}

{:else if error}
  <div class="loading startup-error" role="alert">{error}</div>
{:else}
  <div class="loading" role="status" aria-busy="true" use:reveal>
    <div class="startup-bars" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
    <div class="progress"></div>
  </div>
{/if}
