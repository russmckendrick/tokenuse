<script lang="ts" module>
  const history = { search: '', scope: '', top: 0 };
  const time = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit' });
  const stamp = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'medium' });
</script>

<script lang="ts">
  import { ChevronRight, Folder, Info } from '@lucide/svelte';
  import { api } from '../api';
  import { toolColor } from '../charts/colors';
  import MiniTrend from '../charts/MiniTrend.svelte';
  import IndexHeader from '../components/IndexHeader.svelte';
  import IndexTrend from '../components/IndexTrend.svelte';
  import QueryStatus from '../components/QueryStatus.svelte';
  import WindowedList from '../components/WindowedList.svelte';
  import { count, rankLabel, rankPercent } from '../format';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import { chartDate } from '../lib/chartMath';
  import { money, percent } from '../lib/flowData';
  import { indexTotals, sessionMatches } from '../lib/indexRows';
  import type { DesktopSnapshot, SessionIndex } from '../types';

  let { snapshot, openSession }: { snapshot: DesktopSnapshot; openSession: (key: string) => void } = $props();
  let search = $state(history.search);
  let index = $state.raw<SessionIndex | null>();
  let loadError = $state('');
  let attempt = $state(0);
  const copy = $derived(snapshot.copy);
  const d = $derived(copy.desktop);
  const needle = $derived(search.trim().toLowerCase());
  const filters = $derived(
    JSON.stringify([snapshot.source, snapshot.period, snapshot.tool, snapshot.project.identity, snapshot.sort])
  );
  const key = $derived(JSON.stringify([filters, snapshot.currency, snapshot.data_generation, attempt]));
  const scope = $derived(JSON.stringify([filters, needle]));
  $effect(() => {
    const requested = key;
    index = undefined;
    loadError = '';
    void api
      .getSessionIndex()
      .then((next) => {
        if (requested === key) index = next;
      })
      .catch((error) => {
        if (requested === key) loadError = String(error);
      });
  });
  $effect(() => {
    history.search = search;
    if (history.scope !== scope) {
      history.scope = scope;
      history.top = 0;
    }
  });
  const entries = $derived(
    index?.rows.map((s) => ({
      ...s,
      displayDate: chartDate(s.date) + (s.last != null ? ' · ' + time.format(s.last) : '')
    })) ?? []
  );
  const liveRows = $derived(sessionMatches(entries, needle));
  const rows = $derived(index ? liveRows : sessionMatches(snapshot.sessions, needle));
  const totals = $derived(indexTotals(liveRows, index?.buckets ?? []));
</script>

{#if index===undefined}
  <QueryStatus {copy} error={loadError} retry={()=>attempt++}/>
{:else}
  <section class="sessions-index" class:dated={index?.buckets.length}>
    <IndexHeader title={copy.metrics.sessions} length={rows.length} placeholder={d.filter_sessions} bind:query={search}/>
    {#if rows.length}
      {#if index?.buckets.length}
        <IndexTrend {index} {copy}
          series={liveRows.map(r=>({label:r.project,history:r.history}))}
          {totals} quantity={money(index,totals.spend/rows.length)}
          secondary={copy.tables.avg_per_session} ramp="flow"/>
      {/if}
      <div class="row labels" class:sample={!index}>
        <span>{copy.tables.project}</span>
        <span>{copy.filters.tool}</span>
        {#if index}
          <span>{d.model_mix}</span>
          <span class="guide" title={d.session_guide}>{d.call_activity} <Info size={12}/></span>
        {/if}
        <span class="number">{copy.metrics.calls}</span>
        <span class="number" title={d.session_guide}>{copy.metrics.cost}</span>
      </div>
      {#key scope}
        <WindowedList length={rows.length} height={52} label={copy.metrics.sessions}
          initial={scope===history.scope?history.top:0} remember={top=>history.top=top}>
          {#snippet row(i:number,arrow:(e:KeyboardEvent)=>void)}
            {@const s=rows[i]}
            {@const detail=liveRows[i]}
            {@const tool=s.key.split(':')[0]}
            {@const last=detail?.last}
            {@const rank=rankLabel(copy.timeline.relative_rank,s.value)}
            <button class="row" class:sample={!index} title={s.key} onkeydown={arrow} onclick={()=>openSession(s.key)}>
              <span class="project">
                <Folder size={16}/>
                <span class="rank" style:width={rankPercent(s.value)+'%'}></span>
                <span class="identity">
                  <strong title={s.project}>{s.project}</strong>
                  <small title={copy.tables.last_active+' · '+s.date}>
                    <span class="sr-only">{copy.tables.last_active}</span>
                    {detail?.displayDate??chartDate(s.date)}
                  </small>
                </span>
              </span>
              <span class="tool"><ProviderIcon kind="tool" id={tool} size={16}/>{s.tool}</span>
              {#if detail}
                {@const models=detail.models}
                {@const split=models.map(([name,n])=>name+' · '+count(n)+' '+(n===1?d.single_call:copy.metrics.calls)).join('\n')}
                <span class="mix" title={split}>
                  <span class="sr-only">{split}</span>
                  <span class="model" aria-hidden="true">
                    <span>{models[0]?.[0]??'—'}</span>
                    {#if models.length>1}
                      <span class="second">{'· '+models[1][0]}</span>
                      <small class="more mono">+{models.length-1}</small>
                      {#if models.length>2}<small class="second mono">+{models.length-2}</small>{/if}
                    {/if}
                  </span>
                  {#if models.length>1}
                    <span class="segments" aria-hidden="true">
                      {#each models as [,calls], k}
                        <i style:flex-grow={calls} style:background={k===0?toolColor(tool):'var(--color-muted-2)'}></i>
                      {/each}
                    </span>
                  {/if}
                </span>
                {@const range=detail.first!=null&&last!=null?stamp.formatRange(detail.first,last):d.no_dates}
                <span class="activity" style:color={toolColor(tool)} title={range}>
                  <span class="sr-only">{range}</span>
                  {#if detail.activity.length>1}
                    <MiniTrend values={detail.activity}/>
                  {:else if detail.activity.length===1}
                    <span class="tick"></span>
                  {:else}
                    <small>—</small>
                  {/if}
                </span>
              {/if}
              <span class="number mono">{count(s.calls)}</span>
              <span class="number cost mono" title={s.cost}>
                <strong>{s.cost}</strong>
                {#if detail}<small><span class="sr-only">{d.spend_share}</span>{percent(detail.spend,totals.spend)}</small>{/if}
              </span>
              <ChevronRight size={15}/>
              <span class="sr-only">{rank}</span>
            </button>
          {/snippet}
        </WindowedList>
      {/key}
    {:else}
      <p>{needle?copy.graph.search_no_results:copy.empty.no_sessions}</p>
    {/if}
  </section>
{/if}

<style>
  .sessions-index {
    height: 100%;
    display: grid;
    grid-template-rows: 48px 36px minmax(0, 1fr);
    container-type: inline-size;
  }
  .sessions-index.dated {
    grid-template-rows: 48px auto 36px minmax(0, 1fr);
  }
  .row {
    display: grid;
    grid-template-columns:
      minmax(144px, 2fr) minmax(82px, 0.85fr) minmax(130px, 1.55fr) minmax(105px, 1.38fr)
      minmax(55px, 0.52fr) minmax(90px, 0.86fr) 15px;
    gap: clamp(10px, 2.4cqw, 40px);
    width: 100%;
    padding: 0 6px 0 9px;
    text-align: left;
    align-items: center;
    height: 100%;
    background: transparent;
    border: none;
    border-bottom: 1px solid var(--color-border-row);
    border-radius: 0;
    font-size: 12px;
    font-weight: 450;
    cursor: pointer;
  }
  .row.sample {
    grid-template-columns: minmax(0, 2fr) 1fr 0.65fr 1fr 15px;
  }
  .labels {
    font-size: 11px;
    color: var(--color-muted);
    font-weight: 500;
    cursor: default;
  }
  .project,
  .tool,
  .guide,
  .model {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    min-width: 0;
  }
  .project {
    gap: 11px;
    color: var(--color-muted-2);
    position: relative;
    height: 100%;
  }
  .guide {
    gap: 5px;
    justify-content: center;
    cursor: help;
  }
  .identity,
  .cost,
  .mix {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .mix {
    gap: 5px;
  }
  .model .second {
    display: none;
  }
  @container (min-width:1250px) {
    .model .second {
      display: block;
    }
    .model .more {
      display: none;
    }
  }
  .model small {
    margin-left: auto;
  }
  .segments {
    display: flex;
    gap: 2px;
    height: 3px;
  }
  .segments i {
    flex-basis: 0;
    min-width: 1px;
  }
  .activity {
    height: 26px;
    display: grid;
    place-items: center;
    min-width: 0;
    position: relative;
  }
  .tick {
    height: 6px;
    width: 2px;
    background: currentColor;
  }
  .tool,
  .model {
    color: var(--color-muted);
  }
  .model span,
  strong,
  small,
  .number {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  strong {
    color: var(--color-on-surface);
    font-size: 13px;
    letter-spacing: -0.01em;
    font-weight: 550;
  }
  small {
    font-size: 11px;
    color: var(--color-muted);
  }
  .number {
    text-align: right;
  }
  .project :global(svg) {
    flex-shrink: 0;
  }
  button.row > :global(svg) {
    color: var(--color-muted-2);
  }
  button:is(:hover, :focus-visible) {
    background: var(--color-neutral-hover);
  }
  button:is(:hover, :focus-visible) .identity strong,
  button:is(:hover, :focus-visible) > :global(svg) {
    color: var(--color-primary);
  }
  .rank {
    position: absolute;
    bottom: 0;
    left: 0;
    height: 1px;
    background: var(--color-rank-edge);
  }
  @container (max-width:900px) {
    .row {
      gap: 12px;
      padding-inline: 4px;
    }
    .project,
    .tool {
      gap: 6px;
    }
  }
</style>
