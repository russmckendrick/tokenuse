<script lang="ts" module>
  const history = { search: '', scope: '', top: 0 };
</script>

<script lang="ts">
  import { ChevronRight, Folder, Info } from '@lucide/svelte';
  import MiniTrend from '../charts/MiniTrend.svelte';
  import IndexTrend from '../components/IndexTrend.svelte';
  import { toolColor } from '../charts/colors';
  import { money, percent } from '../lib/flowData';
  import { projectMatches } from '../lib/projectIndex';
  import { chartDate } from '../lib/chartMath';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import { api } from '../api';
  import QueryStatus from '../components/QueryStatus.svelte';
  let search = history.search;
  $: history.search = search;
  let loadError = '';
  import { count, rankLabel, rankPercent } from '../format';
  import IndexHeader from '../components/IndexHeader.svelte';
  import WindowedList from '../components/WindowedList.svelte';
  import type { DesktopSnapshot, ProjectIndex } from '../types';

  export let snapshot: DesktopSnapshot;
  export let openProjectPage: (identity: string | null, label: string) => void;

  let index: ProjectIndex;
  let loaded = false;
  let indexKey = '';

  $: {
    const key = [
      snapshot.source,
      snapshot.period,
      snapshot.tool,
      snapshot.project.identity ?? '',
      snapshot.sort,
      snapshot.data_generation,
      snapshot.currency
    ].join('|');
    if (key !== indexKey) {
      indexKey = key;
      void loadIndex();
    }
  }

  async function loadIndex() {
    const key = indexKey;
    loadError = '';
    loaded = false;
    try {
      const next = await api.getProjectIndex();
      if (key !== indexKey) return;
      for (const row of next.rows) {
        row.tools.sort((a, b) => b.spend - a.spend || a.label.localeCompare(b.label));
      }
      index = next;
      loaded = true;
    } catch (error) {
      if (key === indexKey) loadError = String(error);
    }
  }

  $: needle = search.trim().toLowerCase();
  $: matches = index && projectMatches(index, needle);
  $: format = (value: number) => money(index, value);
  $: scope = JSON.stringify([
    snapshot.source,
    snapshot.period,
    snapshot.sort,
    snapshot.tool,
    snapshot.project.identity,
    needle
  ]);
  $: if (scope !== history.scope) {
    history.scope = scope;
    history.top = 0;
  }
  $: copy = snapshot.copy;
  $: d = copy.desktop;
  $: dated = index?.buckets.length > 0;
</script>

{#if !loaded}
  <QueryStatus {copy} error={loadError} retry={loadIndex}/>
{:else}
  <section class="projects" class:dated>
    <IndexHeader title={copy.nav.projects} length={matches.rows.length} placeholder={d.filter_projects} bind:query={search}/>
    {#if matches.rows.length}
      {#if dated}
        <IndexTrend {index} {copy}
          series={matches.rows.map(r=>({label:r.name,history:r.history}))}
          totals={matches} quantity={count(matches.sessions)} secondary={matches.sessions===1?copy.nav.session:copy.metrics.sessions}/>
      {/if}
      <div class="row labels">
        <span>{copy.tables.project}</span>
        {#if dated}<span class="trend-label" title={d.project_guide}>{d.spend_trend} <Info size={12}/></span>{/if}
        <span title={d.project_guide}>{copy.tables.cost}</span>
        <span>{copy.tables.avg_per_session}</span>
        <span>{copy.tables.sessions}</span>
        <span>{copy.tables.calls}</span>
        <span class="mix-label">{d.tool_mix}</span>
      </div>
      {#key scope}
        <WindowedList length={matches.rows.length} height={51} label={copy.nav.projects}
          initial={history.top} remember={top=>history.top=top}>
          {#snippet row(i:number,arrow:(e:KeyboardEvent)=>void)}
            {@const item=matches.rows[i]}
            {@const rank=rankLabel(copy.timeline.relative_rank,item.value)}
            {@const share=percent(item.spend,matches.spend)}
            {@const breakdown=item.tools.map(tool=>tool.label+' '+format(tool.spend)).join(' · ')||item.tool_mix}
            <button class="row" title={rank}
              onclick={()=>openProjectPage(item.identity,item.name)} onkeydown={arrow}>
              <span class="project" title={item.identity}>
                <Folder size={16}/>
                <span class="rank" style:--rank-fill={rankPercent(item.value)+'%'}></span>
                <span class="identity">
                  <strong>{item.name}</strong>
                  <span class="last" title={copy.tables.last_active+' · '+item.last_active}>
                    <span class="sr-only">{copy.tables.last_active}</span>
                    {chartDate(item.last_active)}
                  </span>
                </span>
              </span>
              {#if dated}
                {@const peak=Math.max(...item.history)}
                <span class="trend" title={peak?d.peak_spend+' · '+chartDate(index.buckets[item.history.indexOf(peak)])+' · '+format(peak):d.plotted_help}
                  style:color={toolColor(item.tools[0]?.key)}>
                  {#if peak}<MiniTrend values={item.history}/>{:else}—{/if}
                </span>
              {/if}
              <span class="cost mono" title={item.cost+' · '+d.spend_share+' '+share}>
                <strong>{item.cost}</strong>
                <small><span class="sr-only">{d.spend_share}</span>{share}</small>
              </span>
              <span class="mono">{item.avg_per_session}</span>
              <span class="mono">{count(item.sessions)}</span>
              <span class="mono">{count(item.calls)}</span>
              <span class="mix" title={breakdown}>
                <span class="sr-only">{breakdown}</span>
                {#if item.tools.length}
                  <span class="tool-names" aria-hidden="true">
                    {#each item.tools.slice(0,2) as tool}
                      <span><ProviderIcon kind="tool" id={tool.key}/>{tool.label}</span>
                    {/each}
                    {#if item.tools.length>2}<small class="mono">+{item.tools.length-2}</small>{/if}
                  </span>
                  <span class="split" aria-hidden="true">
                    {#each item.tools as tool}
                      {#if tool.spend>0}
                        <i style:flex-grow={100*tool.spend/(item.spend||1)} style:background={toolColor(tool.key)}></i>
                      {/if}
                    {/each}
                  </span>
                {:else}{item.tool_mix}{/if}
              </span>
              <span class="arrow"><ChevronRight size={15}/></span>
              <span class="sr-only">{rank}</span>
            </button>
          {/snippet}
        </WindowedList>
      {/key}
    {:else}
      <p>{needle ? copy.graph.search_no_results : copy.empty.no_project_rows}</p>
    {/if}
  </section>
{/if}

<style>
  .projects {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: 48px 36px minmax(0, 1fr);
    container-type: inline-size;
  }
  .projects.dated {
    grid-template-rows: 48px auto 36px minmax(0, 1fr);
  }
  .row {
    display: grid;
    --trend: 0px;
    grid-template-columns:
      minmax(150px, 2fr) var(--trend) minmax(92px, 1fr) minmax(78px, 0.86fr) minmax(54px, 0.64fr)
      minmax(58px, 0.75fr) minmax(170px, 1.72fr) 14px;
    gap: clamp(10px, 1.6cqw, 26px);
    text-align: right;
    align-items: center;
    width: 100%;
    border: none;
    border-bottom: 1px solid var(--color-border-row);
    border-radius: 0;
    background-color: transparent;
    padding: 0 6px 0 9px;
    height: 100%;
    font-size: 12px;
    font-weight: 450;
    position: relative;
  }
  .dated .row {
    --trend: minmax(72px, 1.15fr);
  }
  .projects:not(.dated) .row > span:first-child {
    grid-column: span 2;
  }
  .labels {
    font-size: 11px;
    color: var(--color-muted);
    font-weight: 500;
  }
  .labels span:first-child,
  .mix-label {
    text-align: left;
  }
  .trend-label {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 5px;
    cursor: help;
  }
  button:hover,
  button:focus-visible {
    background-color: var(--color-neutral-hover);
  }
  .project,
  .tool-names,
  .tool-names > span,
  .arrow {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .project {
    text-align: left;
    color: var(--color-muted-2);
    gap: 11px;
    min-width: 0;
    position: relative;
    height: 100%;
  }
  .project :global(svg) {
    flex-shrink: 0;
  }
  .identity,
  .cost,
  .mix {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .identity strong,
  .last,
  .cost strong {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  strong {
    font-size: 13px;
    letter-spacing: -0.01em;
    font-weight: 550;
    color: var(--color-on-surface);
  }
  .last,
  small {
    font-size: 11px;
    color: var(--color-muted);
  }
  .trend {
    height: 26px;
    min-width: 0;
    text-align: center;
  }
  .mix-label,
  .mix {
    margin-left: clamp(3px, 1.4cqw, 18px);
  }
  .mix {
    gap: 6px;
    text-align: left;
  }
  .tool-names {
    gap: 10px;
    font-size: 11px;
    white-space: nowrap;
  }
  .tool-names > span {
    gap: 4px;
  }
  .tool-names small {
    margin-left: auto;
  }
  .split {
    height: 4px;
    display: flex;
    gap: 2px;
    background: var(--color-bar-empty);
  }
  .split i {
    flex-basis: 0;
    min-width: 1px;
  }
  .arrow {
    color: var(--color-muted-2);
  }
  button:is(:hover, :focus-visible) :is(.arrow, .project, .identity strong) {
    color: var(--color-primary);
  }
  .rank {
    position: absolute;
    bottom: 0;
    left: 0;
    width: var(--rank-fill);
    height: 1px;
    background: var(--color-rank-edge);
  }
  @container (max-width:900px) {
    .row {
      gap: 8px;
      padding-inline: 4px;
      grid-template-columns: minmax(136px, 1.8fr) var(--trend) minmax(80px, 1fr) 75px 54px 59px 156px 12px;
    }
    .mix,
    .mix-label {
      margin-left: 3px;
    }
    .project,
    .tool-names {
      gap: 6px;
    }
  }
</style>
