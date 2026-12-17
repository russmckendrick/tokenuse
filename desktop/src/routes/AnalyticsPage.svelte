<script lang="ts" module>
  const tabs = ['timeline', 'distribution', 'rankings', 'activity', 'commands', 'changes', 'simulator'] as const;
  type Tab = (typeof tabs)[number];
  let active = $state<Tab>('timeline');
  const views = $state<Record<Tab, number>>({
    timeline: 0,
    distribution: 0,
    rankings: 0,
    activity: 0,
    commands: 0,
    changes: 0,
    simulator: 0
  });
</script>
<script lang="ts">
  import { ChartSpline, ChartPie, ChartBar, Activity, Terminal, ArrowUpRight, ArrowLeftRight, Calculator } from '@lucide/svelte';
  import { api } from '../api';
  import ComparisonPanel from '../components/ComparisonPanel.svelte';
  import QueryStatus from '../components/QueryStatus.svelte';
  import DashboardLoader from '../components/DashboardLoader.svelte';
  import ActivityPulse from '../components/ActivityPulse.svelte';
  import ActivityCategoryTable from '../components/tables/ActivityCategoryTable.svelte';
  import CountTable from '../components/tables/CountTable.svelte';
  import ModelTable from '../components/tables/ModelTable.svelte';
  import ProjectTable from '../components/tables/ProjectTable.svelte';
  import ProjectToolTable from '../components/tables/ProjectToolTable.svelte';
  import SessionTable from '../components/tables/SessionTable.svelte';
  import Donut from '../charts/Donut.svelte';
  import Heatmap from '../charts/Heatmap.svelte';
  import StackedBars from '../charts/StackedBars.svelte';
  import type { AnalyticsData, DesktopSnapshot, Summary } from '../types';
  let {
    snapshot,
    openSessionPicker,
    openSession,
    openProject,
    openModel
  }: {
    snapshot: DesktopSnapshot;
    openSessionPicker: () => void;
    openSession: (key: string) => void;
    openProject: (name: string) => void;
    openModel: (id: string, name: string) => void;
  } = $props();
  const icons = [ChartSpline, ChartPie, ChartBar, Activity, Terminal, ArrowLeftRight, Calculator];
  const copy = $derived(snapshot.copy),
    d = $derived(copy.desktop),
    p = $derived(copy.panels);
  const modes = $derived({
    timeline: [d.activity_history, d.tool_mix, d.hour_heatmap],
    distribution: [d.by_provider, d.by_tool],
    rankings: [p.by_project, p.model_efficiency, p.project_spend_by_tool],
    activity: [copy.categories.heading, p.top_sessions],
    commands: [p.core_tools, p.shell_commands, p.mcp_servers],
    changes: [],
    simulator: []
  });
  const view = $derived(views[active]);
  const chartTab = $derived(active === 'timeline' || active === 'distribution');
  const scope = $derived(
    JSON.stringify([
      snapshot.period,
      snapshot.tool,
      snapshot.project.identity,
      snapshot.data_generation,
      snapshot.currency
    ])
  );
  let response = $state.raw<{ key: string; promise: Promise<AnalyticsData> }>();
  function request(key: string) {
    response = { key, promise: api.getAnalytics(snapshot.period) };
  }
  $effect(() => {
    if (chartTab && response?.key !== scope) request(scope);
  });
</script>

{#snippet totals(s:Summary)}
  <div class="analysis-stats">
    {#each [[copy.metrics.cost,s.cost],[copy.metrics.calls,s.calls],[copy.metrics.sessions,s.sessions],[copy.metrics.cache_hit,s.cache_hit]] as [label,value]}
      <div><span>{label}</span><strong title={value}>{value}</strong></div>
    {/each}
  </div>
{/snippet}

{#snippet modeSwitch()}
    <div class="analysis-switch" role="group" aria-label={d[active]}>
      {#each modes[active] as mode,i}
        <button aria-pressed={i===view} onclick={()=>views[active]=i}>{mode}</button>
      {/each}
    </div>
{/snippet}
{#snippet modesBar()}
  <div class="analysis-head">
    {@render modeSwitch()}
    {#if active==='activity' && view===1}
      <button class="analysis-link" onclick={openSessionPicker}>{copy.actions.open_session_picker}<ArrowUpRight size={14}/></button>
    {/if}
  </div>
{/snippet}

<nav class="analysis-tabs" aria-label={copy.nav.analytics}>
  {#each tabs as tab,i}
    {@const Icon=icons[i]}
    <button aria-pressed={active===tab} onclick={()=>active=tab}><Icon size={15}/>{d[tab]}</button>
  {/each}
</nav>
{#if active === 'changes' || active === 'simulator'}
  {#key active}
    <ComparisonPanel {snapshot} {openSession} simulation={active === 'simulator'}/>
  {/key}
{:else if chartTab}
  {#if response?.key===scope}
    {#await response.promise}
      <QueryStatus {copy} error="" retry={()=>request(scope)}/>
    {:then data}
      {@render totals(data.summary)}
      {#if active!=='timeline' || view!==0}{@render modesBar()}{/if}
      {#if active==='timeline'}
        {#if view===0}
          <ActivityPulse series={data} {copy} controls={modeSwitch} title={p.activity_trend}/>
        {:else if view===1}
          <StackedBars rows={data.daily_by_tool} {copy} ariaLabel={snapshot.period==='today'?d.hourly_by_tool:d.daily_by_tool}/>
        {:else}
          <Heatmap matrix={data.hour_day} {copy}/>
        {/if}
      {:else}
        <Donut rows={view===0?data.provider_share:data.tool_share} colorBy={view===0?'provider':'tool'}
          centerLabel={d.spend_share} ariaLabel={modes.distribution[view]} emptyLabel={copy.empty.no_data} callsLabel={copy.metrics.calls}/>
      {/if}
    {:catch error}
      <QueryStatus {copy} error={String(error)} retry={()=>request(scope)}/>
    {/await}
  {/if}
{:else}
  <DashboardLoader {snapshot} let:dashboard>
    {@render totals(dashboard.summary)}
    {@render modesBar()}
    <div class="analytics-table">
      {#if active==='rankings'}
        {#if view===0}
          <ProjectTable rows={dashboard.projects} {copy} {openProject}/>
        {:else if view===1}
          <ModelTable rows={dashboard.models} {copy} {openModel}/>
        {:else}
          <ProjectToolTable rows={dashboard.project_tools} {copy} {openProject}/>
        {/if}
      {:else if active==='activity'}
        {#if view===0}
          <ActivityCategoryTable rows={dashboard.by_activity} {copy}/>
        {:else}
          <SessionTable rows={dashboard.sessions} {copy} {openSession}/>
        {/if}
      {:else}
        <CountTable rows={[dashboard.tools,dashboard.commands,dashboard.mcp_servers][view]} {copy}/>
      {/if}
    </div>
  </DashboardLoader>
{/if}
