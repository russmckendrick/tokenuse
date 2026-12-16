<script lang="ts">
  import { ArrowUpRight, ChevronRight } from '@lucide/svelte';
  import type { CoachData, DashboardData, CopyDeck } from '../types';
  import { browseRows } from '../lib/chartMath';
  import { count, rankPercent } from '../format';
  import StatTile from '../components/StatTile.svelte';
  let {
    dashboard,
    coach,
    copy,
    openProject
  }: { dashboard: DashboardData; coach: CoachData; copy: CopyDeck; openProject: (name: string) => void } =
    $props();
  const t = $derived(copy.coach.timeline);
  let selected = $state('');
  const projects = $derived(dashboard.projects);
  const project = $derived(projects.find((p) => p.name === selected) ?? projects[0]);
  const detail = $derived(coach.projects.find((p) => p.name === project?.name));
  const tools = $derived(dashboard.project_tools.filter((p) => p.project === project?.name));
  const output = $derived(coach.output.by_project.find((p) => p.name === project?.name)?.calls ?? 0);
  const pattern = $derived.by(() => {
    if (!detail?.days_id) return '';
    const days = t['pattern_' + detail.days_id] ?? detail.days_id;
    const time = t['pattern_' + detail.time_id] ?? detail.time_id;
    return detail.time_id ? t.pattern_combo.replace('{days}', days).replace('{time}', time) : days;
  });
</script>

{#if project}
  <div class="analysis-split">
    <div class="list">
    {#each projects as row (row.name)}
      <button class="analysis-row" aria-pressed={row===project} onclick={()=>selected=row.name} onkeydown={browseRows}>
        <span title={row.name}>{row.name}</span>
        <i><i style:width={rankPercent(row.value)+'%'}></i></i>
        <b class="mono">{row.cost}</b><ChevronRight size={14}/>
      </button>
    {/each}
    </div>
    {#key project.name}
      <section class="analysis-detail">
        <div class="analysis-head"><h3>{project.name}</h3>
          <button class="analysis-link" onclick={()=>openProject(project.name)}>{copy.desktop.inspect_project}<ArrowUpRight size={14}/></button>
        </div>
        <p class="dim">{tools.slice(0,4).map(row=>row.tool).join(' · ')} {pattern}</p>
        <div class="stats">
          <StatTile value={project.cost} label={copy.metrics.cost}/>
          <StatTile value={count(tools.reduce((n,r)=>n+r.calls,0))} label={copy.metrics.calls}/>
          <StatTile value={count(project.sessions)} label={copy.metrics.sessions}/>
          <StatTile value={project.avg_per_session} label={copy.tables.avg_per_session}/>
          <StatTile value={count(output)} label={t.ai_loc}/>
          <StatTile value={detail?.active_hours??'–'} label={t.est_hours}/>
        </div>
        {#if detail?.languages.length}
          <h4>{copy.coach.output.languages}</h4>
          {#each detail.languages as lang}
            <div class="language"><span>{lang.name}</span><span class="mono">{count(lang.calls)}</span></div>
          {/each}
        {/if}
        {#if detail?.hot_files.length}
          <h4>{t.hot_files}</h4>
          {#each detail.hot_files as file}<p class="mono">{file}</p>{/each}
        {/if}
      </section>
    {/key}
  </div>
{:else}<p class="dim">{t.no_projects}</p>{/if}

<style>
  .list,
  .analysis-detail {
    max-height: clamp(350px, 100vh - 335px, 860px);
    overflow: auto;
  }
  .analysis-row {
    display: grid;
    grid-template-columns: minmax(100px, 1.8fr) 1fr 92px 14px;
    gap: 14px;
  }
  .analysis-row span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .analysis-row b {
    text-align: right;
    font-size: 12px;
  }
  i {
    height: 4px;
    display: block;
    background: var(--color-bar-empty);
  }
  i i {
    background: var(--color-secondary);
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 18px 10px;
    padding: 16px 0;
    border-block: 1px solid var(--color-border-soft);
  }
  h4 {
    margin: 18px 0 10px;
  }
  h3,
  p {
    overflow-wrap: anywhere;
  }
  p,
  .language {
    font-size: 12px;
  }
  .language {
    display: flex;
    justify-content: space-between;
    padding: 6px 0;
    border-bottom: 1px solid var(--color-border-row);
  }
</style>
