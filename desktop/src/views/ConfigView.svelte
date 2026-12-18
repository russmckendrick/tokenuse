<script lang="ts">
  import { arc, pie } from 'd3';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import { toolColor } from '../charts/colors';
  import CurrencyGlobe from '../components/CurrencyGlobe.svelte';
  import NotificationPreview from '../components/NotificationPreview.svelte';
  import { Wrench, HeartPulse, ChartNoAxesColumn, Power, Dock, Bell, Coins, Cable, Monitor, Search, ArrowUpRight, SlidersHorizontal, Wallet, Server, Copy, Database, Download, Eye, EyeOff, FolderOpen, RefreshCw, Stethoscope, Trash2 } from '@lucide/svelte';
  import { api } from '../api';
  import Badge from '../components/Badge.svelte';
  import { reveal } from '../motion';
  import Panel from '../Panel.svelte';
  import type {
    ConfigRow,
    DesktopSnapshot,
    DesktopUpdateMetadata,
    DoctorReport,
    DoctorToolReport,
    DoctorVerdict
  } from '../types';

  type DesktopUpdateUiState = {
    checking: boolean;
    installing: boolean;
    checked: boolean;
    available: DesktopUpdateMetadata | null;
    message: string | null;
    downloaded: number;
    total: number | null;
  };

  export let snapshot: DesktopSnapshot;
  export let setShowAllTools: (enabled: boolean) => void;
  export let setAlert: (coach: boolean, enabled: boolean) => void;
  export let configAction: (row: ConfigRow) => void;
  export let chooseExportDir: () => void;
  export let refreshArchive: () => void;
  export let desktopUpdate: DesktopUpdateUiState;
  export let checkDesktopUpdate: () => void;
  export let installDesktopUpdate: () => void;
  export let toggleSampleData: () => void;
  export let setOpenAtLoginFromEvent: (event: Event) => void;
  export let setShowDockOrTaskbarIconFromEvent: (event: Event) => void;
  export let setPlanPriceFromEvent: (id: string, event: Event) => void;
  export let setMcpHttpEnabledFromEvent: (event: Event) => void;
  export let setMcpHttpPortFromEvent: (event: Event) => void;

  const GROUPS: Record<string, string[]> = {
    money: ['currency_override', 'rates_json', 'litellm_prices'],
    tools: [
      'claude_statusline',
      'claude_limits',
      'claude_subscription_limits',
      'codex_subscription_limits',
      'copilot_limits'
    ],
    data: ['clear_data']
  };

  // Local-vs-subscription pairs that should collapse to whichever side has
  // data. Hides the unconfigured counterpart when the other side is in use,
  // so the section reads as the user's actual integration, not every option.
  const COUNTERPARTS: Record<string, string> = {
    claude_limits: 'claude_subscription_limits',
    claude_subscription_limits: 'claude_limits'
  };

  function rowsFor(group: keyof typeof GROUPS, current: DesktopSnapshot): ConfigRow[] {
    const ids = GROUPS[group];
    return current.config_rows.filter((row) => ids.includes(row.id));
  }

  function configuredPrefixesFor(id: string): string[] {
    const v = snapshot.copy.config.values;
    switch (id) {
      case 'claude_limits':
        return [v.sidecar_found];
      case 'claude_subscription_limits':
      case 'codex_subscription_limits':
      case 'copilot_limits':
        return [v.quota_snapshot_found];
      case 'claude_statusline':
        return [v.statusline_installed_passthrough.split(' · ')[0]];
      default:
        return [];
    }
  }

  function isRowConfigured(row: ConfigRow | undefined): boolean {
    if (!row) return false;
    return configuredPrefixesFor(row.id).some((prefix) => row.value.startsWith(prefix));
  }

  function visibleToolRows(current: DesktopSnapshot): ConfigRow[] {
    const rows = rowsFor('tools', current);
    return rows.filter((row) => {
      const counterpartId = COUNTERPARTS[row.id];
      if (!counterpartId) return true;
      if (isRowConfigured(row)) return true;
      const counterpart = rows.find((r) => r.id === counterpartId);
      return !isRowConfigured(counterpart);
    });
  }

  // Doctor diagnostics re-walk every adapter's probe roots and parse a
  // bounded sample, so they run on demand only; the last result and its
  // timestamp live in component state, never in the snapshot poll.
  let doctor: DoctorReport | null = null;
  let doctorRunning = false;
  let doctorRanAt: string | null = null;
  let doctorError: string | null = null;

  async function runDoctor() {
    doctorRunning = true;
    doctorError = null;
    try {
      doctor = await api.getDoctor();
      doctorRanAt = new Date().toLocaleTimeString();
    } catch (error) {
      doctorError = String(error);
    } finally {
      doctorRunning = false;
    }
  }

  function template(text: string, values: Record<string, string>): string {
    return Object.entries(values).reduce(
      (out, [key, value]) => out.split(`{${key}}`).join(value),
      text
    );
  }

  function verdictLabel(verdict: DoctorVerdict): string {
    const d = snapshot.copy.doctor;
    switch (verdict) {
      case 'ok':
        return d.verdict_ok;
      case 'nothing_found':
        return d.verdict_nothing_found;
      case 'errors':
        return d.verdict_errors;
      case 'discovery_failed':
        return d.verdict_discovery_failed;
    }
  }

  function verdictTone(verdict: DoctorVerdict): 'good' | 'warn' | 'bad' | 'neutral' {
    switch (verdict) {
      case 'ok':
        return 'good';
      case 'nothing_found':
        return 'neutral';
      default:
        return 'bad';
    }
  }

  function sourcesLine(tool: DoctorToolReport): string {
    return template(snapshot.copy.doctor.sources_line, {
      sessions: String(tool.session_sources),
      limits: String(tool.limit_sources)
    });
  }

  function sampleLine(tool: DoctorToolReport): string {
    return template(snapshot.copy.doctor.sample_line, {
      sources: String(tool.sampled_sources),
      calls: String(tool.sampled_calls),
      snapshots: String(tool.sampled_limit_snapshots),
      errors: String(tool.parse_errors)
    });
  }

  function hasSample(tool: DoctorToolReport): boolean {
    return tool.sampled_sources > 0 || tool.sampled_limit_snapshots > 0 || tool.parse_errors > 0;
  }

  // The bearer token never rides in the snapshot poll: it is fetched on
  // demand, held only in component state, and forgotten on navigation.
  let mcpToken: string | null = null;
  let mcpCopied: 'token' | 'snippet' | null = null;
  let mcpError: string | null = null;

  async function toggleMcpToken() {
    if (mcpToken !== null) {
      mcpToken = null;
      return;
    }
    try {
      mcpToken = await api.revealMcpToken();
      mcpError = null;
    } catch (error) {
      mcpError = String(error);
    }
  }

  function mcpSnippet(token: string): string {
    return template(snapshot.copy.mcp.snippet, {
      endpoint: snapshot.mcp_http.endpoint,
      token
    });
  }

  async function copyMcp(kind: 'token' | 'snippet') {
    try {
      const token = mcpToken ?? (await api.revealMcpToken());
      await navigator.clipboard.writeText(kind === 'token' ? token : mcpSnippet(token));
      mcpError = null;
      mcpCopied = kind;
      setTimeout(() => {
        mcpCopied = null;
      }, 1500);
    } catch (error) {
      mcpError = String(error);
    }
  }

  // The shared pricing row appends the fallback-pricing warning to its value
  // (all-time scope). Tone the row from its own text — via the copy template
  // prefix — so the treatment can never disagree with what the row says.
  function rowWarns(row: ConfigRow): boolean {
    if (row.id !== 'litellm_prices') return false;
    const prefix = snapshot.copy.config.values.fallback_priced_models.split('{models}')[0].trim();
    return prefix.length > 0 && row.value.includes(prefix);
  }
  let tab = 'money';
  let query = '';
  $: d = snapshot.copy.desktop;
  $: panels = snapshot.copy.panels;
  $: prefs = snapshot.desktop_settings;
  $: total = prefs.plan_prices.reduce((sum, row) => sum + (row.price ?? 0), 0);
  $: tabs = [
    { id: 'money', label: d.money_plans, icon: Coins },
    { id: 'tools', label: d.connections, icon: Cable },
    { id: 'prefs', label: d.preferences, icon: SlidersHorizontal },
    { id: 'data', label: panels.local_data, icon: Database },
    { id: 'doctor', label: d.diagnostics, icon: Stethoscope }
  ];
  $: tools = visibleToolRows(snapshot);
  $: money = rowsFor('money', snapshot);
  $: term = query.trim().toLowerCase();
  $: matches = (group: string, ...labels: string[]) =>
    term ? labels.some(label => label.toLowerCase().includes(term)) : group === tab;
  $: shown = {
    money: matches('money', panels.money_and_data, d.money_plans, ...money.map(r=>r.name)),
    tools: matches('tools', panels.tool_integrations, d.connections, ...tools.map(r=>r.name)),
    plans: matches('money', panels.plan_value, d.plan_total, ...prefs.plan_prices.map(r=>r.label)),
    data: matches('data', panels.local_data, snapshot.copy.tables.exports, snapshot.copy.status.sample_data, ...rowsFor('data',snapshot).map(r=>r.name)),
    mcp: matches('tools', panels.mcp_server, snapshot.copy.mcp.port_label, snapshot.copy.mcp.token_label),
    doctor: matches('doctor', snapshot.copy.doctor.panel_title, d.diagnostics),
    alerts: matches('prefs', d.notifications, d.coach_alerts, d.usage_alerts, d.alert_preview, d.send_test),
    desktop: matches('prefs', panels.desktop, d.preferences, d.open_at_login, d.dock_taskbar_icon, d.show_all_tools, d.show_all_tools_hint),
    updates: snapshot.desktop_updates.supported && matches('prefs', snapshot.copy.updates.title)
  };
  $: connected = tools.filter(isRowConfigured).length;
  $: alerts = Number(prefs.coach_alerts)+Number(prefs.usage_alerts);
  $: currencyRow = money.find(row=>row.id==='currency_override');
  $: shares = pie<number>().sort(null)(prefs.plan_prices.map(row=>row.price ?? 0));
  const sector = arc().innerRadius(72).outerRadius(96).padAngle(.018).cornerRadius(2);
  const dollars = new Intl.NumberFormat('en-US', {style:'currency', currency:'USD'});
  const percent = new Intl.NumberFormat(undefined, {style:'percent', maximumFractionDigits:1});
  let focusedPlan = -1;
  let hoveredPlan = -1;
  $: activePlan = hoveredPlan < 0 ? focusedPlan : hoveredPlan;
  function choose(id: string) {
    query = '';
    tab = id;
    hoveredPlan = focusedPlan = -1;
    mcpToken = null;
  }
</script>

<section class="settings" use:reveal={{ y: 5 }}>
  <nav class="analysis-tabs" aria-label={d.config}>
    {#each tabs as item}
      <button aria-pressed={!term && tab===item.id} onclick={()=>choose(item.id)}>
        <svelte:component this={item.icon} size={15}/>{item.label}
      </button>
    {/each}
    <label class="finder"><Search size={14}/><input type="search" aria-label={d.settings_search}
      placeholder={d.settings_search} bind:value={query} oninput={()=>mcpToken=null}/></label>
  </nav>
  {#if term && !Object.values(shown).some(Boolean)}
    <p class="plan-hint">{d.settings_empty}</p>
  {/if}
  <section class="sections">
    {#if shown.money && currencyRow}
      <div class="currency">
        <CurrencyGlobe/>
        <div>
          <small>{currencyRow.name}</small>
          <strong class="mono">{snapshot.currency}</strong>
          <span class="mono">{currencyRow.value.startsWith(snapshot.currency+' · ')
            ? currencyRow.value.slice(snapshot.currency.length+3) : currencyRow.value}</span>
        </div>
        <button class="row-action" onclick={()=>currencyRow && configAction(currencyRow)}>{currencyRow.action}</button>
      </div>
    {/if}
    {#each [money.filter(row=>row!==currencyRow),tools] as group,i}
      {#if (i?shown.tools:shown.money) && group.length}
        <Panel title={i ? panels.tool_integrations : panels.money_and_data}>
          <svelte:fragment slot="title-icon">{#if i}<Cable size={17}/><small class="state">{d.integrations_ready} · {connected} / {tools.length}</small>{:else}<Coins size={16}/>{/if}</svelte:fragment>
          {#each group as row}
            <div class="config-row" class:integration={!!i}>
              <div class="config-row-title">
                {#if i}<ProviderIcon kind="tool" id={row.id.startsWith('claude')?'claude-code':row.id.split('_')[0]}/>{/if}
                <strong>{row.name}</strong>
              </div>
              <div class="config-row-value">
                <div class:value-warn={rowWarns(row)} class:connected={i && isRowConfigured(row)}>{row.value}</div>
                {#if row.links.length}
                  <div class="row-links">
                    {#each row.links as link}
                      <a href={link.url} target="_blank" rel="noreferrer">{link.label} <ArrowUpRight size={11}/></a>
                    {/each}
                  </div>
                {/if}
              </div>
              <button class="row-action" type="button" onclick={()=>configAction(row)}>{row.action}</button>
            </div>
          {/each}
        </Panel>
      {/if}
    {/each}

    {#if shown.plans}
    <Panel title={snapshot.copy.panels.plan_value} tone="orange">
      <Wallet slot="title-icon" size={16}/>
      <div class="plans">
        <div class="breakdown">
          {#if total}
            <svg viewBox="-110 -110 220 220" aria-hidden="true">
              <defs>
                <radialGradient id="plan-grooves" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="96">
                  {#each [72,76,80,84,88,92] as r}
                    <stop offset={r/96} stop-color="var(--color-surface)" stop-opacity=".68"/>
                    <stop offset={(r+1)/96} stop-color="var(--color-surface)" stop-opacity=".05"/>
                  {/each}
                </radialGradient>
              </defs>
              <circle r="102" fill="none" stroke="var(--color-muted-2)" stroke-width="4" pathLength="100" stroke-dasharray=".12 .88"/>
              {#each shares as slice,i}
                {#if slice.value}
                  {@const path=sector({...slice,innerRadius:72,outerRadius:96})}
                  <path d={path} fill={toolColor(prefs.plan_prices[i].id,i)}
                    opacity={activePlan<0 || activePlan===i ? 1 : .32}/>
                  <path d={path} fill="url(#plan-grooves)"/>
                {/if}
              {/each}
            </svg>
          {/if}
          <div>
            <small>{d.plan_total}</small>
            <strong class="mono">{dollars.format(total)}</strong>
          </div>
        </div>
        <div>
        <p class="plan-hint">{snapshot.copy.desktop.plan_prices_hint}</p>
        <div class="plan-price-rows">
        {#each snapshot.desktop_settings.plan_prices as row,i (row.id)}
          <label class="plan-price-row priced" style:--tone={toolColor(row.id,i)}
            onpointerenter={()=>hoveredPlan=i} onpointerleave={()=>hoveredPlan=-1}>
            <span><ProviderIcon kind="tool" id={row.id}/>{row.label}</span>
            <small class="share mono">{row.price && total ? percent.format(row.price/total) : ''}</small>
            <input
              type="number"
              min="0"
              step="1"
              inputmode="decimal"
              placeholder={snapshot.copy.desktop.plan_price_placeholder}
              value={row.price ?? ''}
              onfocus={()=>focusedPlan=i} onblur={()=>focusedPlan=-1}
              onchange={(event) => setPlanPriceFromEvent(row.id, event)}
            />
          </label>
        {/each}
        </div>
        </div>
      </div>
    </Panel>

    {/if}
    {#if shown.data}
    <Panel title={snapshot.copy.panels.local_data} tone="green">
      <Database slot="title-icon" size={16}/>
      <div class="toggle-list">
        <label class="toggle-row">
          <span>
            <strong class="sample-data-label">{snapshot.copy.status.sample_data}</strong>
            <small>{snapshot.source === 'sample' ? snapshot.copy.desktop.enabled : snapshot.copy.desktop.disabled}</small>
          </span>
          <input
            type="checkbox"
            role="switch"
            checked={snapshot.source === 'sample'}
            onchange={toggleSampleData}
          />
          <i aria-hidden="true"></i>
        </label>
      </div>
      <div class="config-facts">
        <div><span>{snapshot.copy.tables.currency}</span><strong>{snapshot.currency}</strong></div>
        <div><span>{snapshot.copy.tables.exports}</span><strong>{snapshot.report_dir}</strong></div>
        <div><span>{snapshot.copy.config.paths.mcp_server}</span><strong>{snapshot.copy.config.values.mcp_hint}</strong></div>
      </div>
      <div class="button-row">
        <button type="button" onclick={refreshArchive}><Database size={15} /> {snapshot.copy.actions.refresh}</button>
        <button type="button" onclick={chooseExportDir}><FolderOpen size={15} /> {snapshot.copy.actions.folder}</button>
        {#each rowsFor('data',snapshot) as row}
          <button class="row-action danger" type="button" onclick={() => configAction(row)}>
            <Trash2 size={14} /> {row.action}
          </button>
        {/each}
      </div>
    </Panel>

    {/if}
    {#if shown.mcp}
    <Panel title={snapshot.copy.panels.mcp_server} tone="magenta">
      <Server slot="title-icon" size={16}/>
      <p class="plan-hint">{snapshot.copy.mcp.http_hint}</p>
      <div class="toggle-list">
        <label class="toggle-row">
          <span>
            <strong>{snapshot.copy.mcp.http_toggle}</strong>
            <small>{snapshot.mcp_http.running ? snapshot.copy.mcp.running : snapshot.copy.mcp.stopped}</small>
          </span>
          <input
            type="checkbox"
            role="switch"
            checked={snapshot.mcp_http.enabled}
            onchange={setMcpHttpEnabledFromEvent}
          />
          <i aria-hidden="true"></i>
        </label>
      </div>
      <div class="config-facts">
        <div><span>{snapshot.copy.mcp.endpoint_label}</span><strong>{snapshot.mcp_http.endpoint}</strong></div>
        <div>
          <span>{snapshot.copy.mcp.status_label}</span>
          <strong class:value-warn={snapshot.mcp_http.last_error !== null}>
            {snapshot.mcp_http.running ? snapshot.copy.mcp.running : snapshot.copy.mcp.stopped}
          </strong>
        </div>
        <div>
          <span>{snapshot.copy.mcp.token_label}</span>
          <strong>{mcpToken ?? snapshot.copy.mcp.token_masked}</strong>
        </div>
      </div>
      {#if snapshot.mcp_http.last_error}
        <div class="update-status">{snapshot.mcp_http.last_error}</div>
      {/if}
      {#if mcpError}
        <div class="update-status">{mcpError}</div>
      {/if}
      <div class="plan-price-rows">
        <label class="plan-price-row">
          <span>{snapshot.copy.mcp.port_label}</span>
          <input
            type="number"
            min="1"
            max="65535"
            step="1"
            inputmode="numeric"
            value={snapshot.mcp_http.port}
            onchange={setMcpHttpPortFromEvent}
          />
        </label>
      </div>
      <div class="button-row">
        <button type="button" onclick={() => void toggleMcpToken()}>
          {#if mcpToken !== null}<EyeOff size={15} />{:else}<Eye size={15} />{/if}
          {mcpToken !== null ? snapshot.copy.mcp.hide_token : snapshot.copy.mcp.reveal_token}
        </button>
        <button type="button" onclick={() => void copyMcp('token')}>
          <Copy size={15} /> {mcpCopied === 'token' ? snapshot.copy.mcp.copied : snapshot.copy.mcp.copy_token}
        </button>
        <button type="button" onclick={() => void copyMcp('snippet')}>
          <Copy size={15} /> {mcpCopied === 'snippet' ? snapshot.copy.mcp.copied : snapshot.copy.mcp.copy_snippet}
        </button>
      </div>
      <div class="update-status mono mcp-snippet">
        {mcpSnippet(mcpToken ?? snapshot.copy.mcp.token_masked)}
      </div>
    </Panel>

    {/if}
    {#if shown.doctor}
    <Panel title={snapshot.copy.doctor.panel_title} tone="blue">
      <Stethoscope slot="title-icon" size={16}/>
      <div class="update-panel">
        <div class="doctor-head">
          <div class="update-summary doctor-summary">
            <strong>{snapshot.copy.doctor.subtitle}</strong>
            {#if doctorRanAt}
              <small>{template(snapshot.copy.doctor.last_run, { time: doctorRanAt })}</small>
            {/if}
          </div>
          <button type="button" disabled={doctorRunning} onclick={runDoctor}>
            <Stethoscope size={15} />
            {doctorRunning ? snapshot.copy.doctor.running : snapshot.copy.doctor.run}
          </button>
        </div>
        {#if doctorError}
          <div class="update-status">{doctorError}</div>
        {/if}
      </div>
      {#if doctor}
        <div class="doctor-rows">
          {#each doctor.tools as tool (tool.id)}
            <div class="doctor-row">
              <div class="doctor-row-head">
                <strong>{tool.name}</strong>
                <span class="doctor-sources mono">{sourcesLine(tool)}</span>
                <Badge label={verdictLabel(tool.verdict)} tone={verdictTone(tool.verdict)} />
              </div>
              {#if tool.detail}
                <div class="doctor-detail">{tool.detail}</div>
              {/if}
              {#if hasSample(tool)}
                <div class="doctor-sample mono">{sampleLine(tool)}</div>
              {/if}
              <ul class="doctor-locations">
                {#each tool.roots as root (root.path)}
                  <li>
                    <span class="doctor-state" class:found={root.exists}>
                      {root.exists ? snapshot.copy.doctor.root_found : snapshot.copy.doctor.root_missing}
                    </span>
                    <span class="doctor-path mono">{root.path}</span>
                  </li>
                {/each}
                {#each tool.env as env (env.name)}
                  <li>
                    <span class="doctor-path mono">
                      {env.value !== null
                        ? `${env.name}=${env.value}`
                        : `${env.name} (${snapshot.copy.doctor.env_not_set})`}
                    </span>
                  </li>
                {/each}
              </ul>
            </div>
          {/each}
        </div>
      {/if}
    </Panel>

    {/if}
    {#if shown.alerts || shown.desktop}
    <div class="preferences" class:with-preview={shown.alerts}>
    <div>
    {#if shown.alerts}
      <Panel title={d.notifications}>
        <svelte:fragment slot="title-icon"><Bell size={17}/><small class="state">{d.enabled} · {alerts} / 2</small></svelte:fragment>
        {#each [true,false] as coach}
          <label class="toggle-row setting">
            {#if coach}<HeartPulse size={19}/>{:else}<ChartNoAxesColumn size={19}/>{/if}
            <span>
              <strong>{coach ? d.coach_alerts : d.usage_alerts}</strong>
              <small>{coach ? d.coach_hint : d.usage_hint}</small>
              {#if !coach}<small class="mono">{prefs.thresholds}</small>{/if}
            </span>
            <input type="checkbox" role="switch" checked={coach ? prefs.coach_alerts : prefs.usage_alerts}
              onchange={event=>setAlert(coach,event.currentTarget.checked)}/>
            <i aria-hidden="true"></i>
          </label>
        {/each}
      </Panel>
    {/if}
    {#if shown.desktop}
    <Panel title={snapshot.copy.panels.desktop} tone="orange">
      <Monitor slot="title-icon" size={16}/>
      <div class="toggle-list">
        <label class="toggle-row setting">
          <Wrench size={19}/>
          <span>
            <strong>{d.show_all_tools}</strong>
            <small>{d.show_all_tools_hint}</small>
          </span>
          <input type="checkbox" role="switch" checked={prefs.show_all_tools}
            onchange={event=>setShowAllTools(event.currentTarget.checked)}/>
          <i aria-hidden="true"></i>
        </label>
        <label class="toggle-row setting">
          <Power size={19}/>
          <span>
            <strong>{snapshot.copy.desktop.open_at_login}</strong>
            <small>{snapshot.desktop_settings.open_at_login ? snapshot.copy.desktop.enabled : snapshot.copy.desktop.disabled}</small>
          </span>
          <input
            type="checkbox"
            role="switch"
            checked={snapshot.desktop_settings.open_at_login}
            onchange={setOpenAtLoginFromEvent}
          />
          <i aria-hidden="true"></i>
        </label>
        <label class="toggle-row setting">
          <Dock size={19}/>
          <span>
            <strong>{snapshot.copy.desktop.dock_taskbar_icon}</strong>
            <small>{snapshot.desktop_settings.show_dock_or_taskbar_icon ? snapshot.copy.desktop.shown : snapshot.copy.desktop.hidden}</small>
          </span>
          <input
            type="checkbox"
            role="switch"
            checked={snapshot.desktop_settings.show_dock_or_taskbar_icon}
            onchange={setShowDockOrTaskbarIconFromEvent}
          />
          <i aria-hidden="true"></i>
        </label>
      </div>
    </Panel>

    {/if}
    </div>
    {#if shown.alerts}
      <NotificationPreview {snapshot}/>
    {/if}
    </div>
    {/if}
    {#if shown.updates}
      <Panel title={snapshot.copy.updates.title} tone="magenta">
        <div class="update-panel">
          <div class="update-summary">
            <strong>{snapshot.copy.updates.description}</strong>
            <small>{snapshot.copy.updates.current_version.replace('{version}', snapshot.version)}</small>
          </div>
          {#if desktopUpdate.message}
            <div class="update-status">{desktopUpdate.message}</div>
          {/if}
          <div class="button-row">
            <button type="button" disabled={desktopUpdate.checking || desktopUpdate.installing} onclick={checkDesktopUpdate}>
              <RefreshCw size={15} /> {desktopUpdate.checking ? snapshot.copy.updates.checking : snapshot.copy.updates.check}
            </button>
            {#if desktopUpdate.available}
              <button type="button" disabled={desktopUpdate.installing} onclick={installDesktopUpdate}>
                <Download size={15} /> {desktopUpdate.installing ? snapshot.copy.updates.installing : snapshot.copy.updates.install}
              </button>
            {/if}
          </div>
        </div>
      </Panel>
    {/if}
  </section>
</section>

<style>
  .preferences { max-width:1160px; width:100%; margin-inline:auto }
  .with-preview { display:grid; grid-template-columns:minmax(0,1fr) minmax(320px,40%); gap:clamp(24px,5cqw,72px) }
  .preferences > div { display:grid; gap:26px; grid-template-columns:minmax(0,1fr); align-content:start }
  .preferences .setting { grid-template-columns:22px minmax(0,1fr) 46px; padding-block:20px; gap:14px }
  .setting > :global(svg) { color:var(--color-muted) }
  .setting:has(input:checked) > :global(svg) { color:var(--color-primary) }
  .setting span { gap:5px }
  .setting strong { font-size:14px; font-weight:560 }
  .setting small.mono { color:var(--color-on-surface); font-size:11px }
  @container(max-width:740px) { .with-preview { grid-template-columns:1fr } }
  .settings { min-width:0; container-type:inline-size }
  .analysis-tabs { position:sticky; top:-20px; z-index:2; background:var(--color-surface); padding-block:5px 0; margin-bottom:18px }
  .finder { margin-left:auto; display:flex; align-items:center; gap:7px; color:var(--color-muted); border:1px solid var(--color-border); border-radius:3px; padding:5px 9px; margin-block:5px }
  .finder:focus-within { border-color:var(--color-primary) }
  .finder input { background:none; border:0; outline:none; color:inherit; width:150px; padding:0; font-size:12px }
  .currency,.plans { display:grid; grid-template-columns:clamp(178px,25cqw,300px) minmax(0,1fr); gap:clamp(18px,3cqw,44px); align-items:center }
  .currency { grid-template-columns:clamp(178px,25cqw,300px) minmax(0,max-content) auto; padding-right:12px }
  .currency button { justify-self:start }
  .currency small,.breakdown small { color:var(--color-muted); font-size:12px }
  .currency strong { display:block; font-size:clamp(40px,5cqw,64px); line-height:1.15; font-weight:530; letter-spacing:-.07em }
  .currency span { overflow-wrap:anywhere; font-size:13px; color:var(--color-primary); user-select:text }
  .breakdown { display:grid; place-items:center; text-align:center; min-width:0; container-type:inline-size }
  .breakdown svg,.breakdown div { grid-area:1/1 }
  .breakdown svg { width:100%; max-width:255px }
  .breakdown div { width:min(63%,162px); overflow-wrap:anywhere }
  .breakdown strong { display:block; font-size:clamp(16px,10cqw,28px); font-weight:550; letter-spacing:-.06em; margin-top:5px }
  .breakdown path { transition:opacity var(--motion-fast) var(--ease-standard) }
  .sections { display:grid; gap:24px; grid-template-columns:minmax(0,1fr) }
  .sections :global(.panel) { border:0; background:none }
  .sections :global(.panel h2) { border:0; padding:0 12px; font-size:16px; font-weight:570; letter-spacing:-.025em }
  .sections :global(h2 svg) { color:var(--color-primary) }
  .state { order:2; margin-left:auto; font-weight:450; color:var(--color-muted); font-size:12px }
  .plan-price-row input { text-align:right }
  .plan-price-row input:focus-visible { outline:2px solid var(--color-secondary); outline-offset:1px }
  .sections :global(.panel-body) { padding:0; overflow:visible; scrollbar-gutter:auto }
  .sections .toggle-row { cursor:pointer; padding-block:16px }
  .sections .toggle-row small { font-size:12px }
  .sections .toggle-row input { cursor:pointer }
  .sections .toggle-row input:checked+i { background:var(--color-primary) }
  .sections .toggle-row input:checked+i::after { background:var(--color-surface) }
  .sections .row-action:not(.danger) { color:var(--color-on-surface) }
  .sections .row-action:hover { color:var(--color-primary) }
  .integration { grid-template-columns:minmax(0,1fr) auto; gap:3px 14px; padding-block:13px }
  .integration .config-row-value { grid-column:1; padding-left:25px }
  .integration button { grid-column:2; grid-row:1/3 }
  .config-row-title, .plan-price-row span { display:flex; gap:9px; align-items:center }
  .config-row-value,.config-facts strong,.toggle-row small { white-space:normal; overflow-wrap:anywhere; user-select:text; line-height:1.55 }
  .config-row:hover,.plan-price-row:hover,.toggle-row:hover { background:var(--color-neutral-hover) }
  .connected::before { content:""; display:inline-block; background:var(--color-tertiary); width:6px; height:6px; margin-right:7px; border-radius:50%; vertical-align:2px }
  .row-links { display:flex; gap:12px; flex-wrap:wrap }
  .row-links a { display:inline-flex; align-items:center; gap:3px }
  .sections .plan-hint { padding:10px 12px; line-height:1.55 }
  .plan-price-row.priced { grid-template-columns:minmax(110px,1fr) auto 135px }
  .share { font-size:12px; color:var(--tone); margin-right:6px }
  @container (max-width:840px) {
    .analysis-tabs { column-gap:12px }
    .analysis-tabs button :global(svg) { display:none }
    .finder input { width:115px }
    .config-row { grid-template-columns:minmax(0,1fr) auto; gap:4px 10px }
    .config-row-value { grid-column:1 }
    .config-row button { grid-column:2; grid-row:1/3 }
  }
  @container (max-width:720px) {
    .plans { grid-template-columns:1fr }
    .breakdown svg { max-width:210px }
    .finder { margin-left:0; flex:1 }
    .finder input { width:100% }

  }

  .sample-data-label {
    text-transform: capitalize;
  }

  .doctor-head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-lg);
  }

  .doctor-summary {
    padding: 0;
  }

  .doctor-rows {
    display: grid;
    gap: 0;
    border-top: 1px solid var(--color-border-row);
  }

  .doctor-row {
    display: grid;
    gap: 4px;
    padding: 10px var(--space-lg);
    border-bottom: 1px solid var(--color-border-row);
  }

  .doctor-row:last-child {
    border-bottom: 0;
  }

  .doctor-row-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-lg);
  }

  .doctor-row-head strong {
    font-family: var(--font-ui);
    font-size: 13px;
    font-weight: 600;
    color: var(--color-on-surface);
  }

  .doctor-sources {
    margin-left: auto;
    font-size: 11px;
    color: var(--color-muted);
    overflow-wrap: anywhere;
  }

  .doctor-detail {
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--color-muted);
  }

  .doctor-sample {
    font-size: 11px;
    color: var(--color-muted);
  }

  .doctor-locations {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }

  .doctor-locations li {
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
  }

  .doctor-state {
    flex: none;
    font-family: var(--font-ui);
    font-size: 10px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--color-muted);
  }

  .doctor-state.found {
    color: var(--color-tertiary);
  }

  .doctor-path {
    font-size: 11px;
    color: var(--color-muted);
    overflow-wrap: anywhere;
    user-select: text;
  }

  .value-warn {
    color: var(--color-warning);
  }

  .mcp-snippet {
    overflow-wrap: anywhere;
    user-select: all;
  }

  .plan-hint {
    margin: 0;
    font-size: 12px;
    color: var(--color-muted);
  }

  .plan-price-rows {
    display: grid;
    gap: 0;
    border-top: 1px solid var(--color-border-row);
  }

  .plan-price-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 130px;
    align-items: center;
    gap: var(--space-lg);
    padding: 7px var(--space-lg);
    border-bottom: 1px solid var(--color-border-row);
  }

  .plan-price-row:last-child {
    border-bottom: 0;
  }

  .plan-price-row span {
    font-family: var(--font-ui);
    font-size: 13px;
    font-weight: 600;
    color: var(--color-on-surface);
  }

  .plan-price-row input {
    width: 100%;
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    background: transparent;
    color: var(--color-on-surface);
    border: 1px solid var(--color-border-row);
    padding: 4px 6px;
  }
</style>
