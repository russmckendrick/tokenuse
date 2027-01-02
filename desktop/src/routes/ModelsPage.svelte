<script lang="ts" module>
  const history = { search: '', scope: '', top: 0 };
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { ChevronRight, Info } from '@lucide/svelte';
  import { api } from '../api';
  import MiniTrend from '../charts/MiniTrend.svelte';
  import { toolColor, providerColor } from '../charts/colors';
  import IndexHeader from '../components/IndexHeader.svelte';
  import IndexTrend from '../components/IndexTrend.svelte';
  import QueryStatus from '../components/QueryStatus.svelte';
  import { count, rankLabel, rankPercent } from '../format';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import { chartDate } from '../lib/chartMath';
  import { money, percent } from '../lib/flowData';
  import { compareModels, modelMatches } from '../lib/indexRows';
  import type { DesktopSnapshot, ModelIndex, PeriodId } from '../types';

  let {
    snapshot,
    openModelPage,
    setPeriod
  }: {
    snapshot: DesktopSnapshot;
    openModelPage: (id: string, label: string) => Promise<void>;
    setPeriod: (period: PeriodId) => Promise<void>;
  } = $props();

  let catalogs = $state.raw<Map<PeriodId, ModelIndex>>();
  let search = $state(history.search);
  let loadError = $state('');
  let attempt = $state(0);
  const key = $derived(JSON.stringify([snapshot.source, snapshot.data_generation, snapshot.currency, attempt]));
  const periods = $derived(snapshot.periods);
  const period = $derived(snapshot.period);
  const copy = $derived(snapshot.copy);
  const d = $derived(copy.desktop);
  // A period change only reorders the comparison. The catalog always covers
  // every tool and project, including models missing from the current period.
  $effect(() => {
    const requested = key;
    catalogs = undefined;
    loadError = '';
    void Promise.all(
      untrack(() => periods).map(async ({ value }) => [value, await api.getModelCatalog(value)] as const)
    )
      .then((result) => {
        if (requested === key) catalogs = new Map(result);
      })
      .catch((error) => {
        if (requested === key) loadError = String(error);
      });
  });

  const index = $derived(catalogs?.get(period));
  const needle = $derived(search.trim().toLowerCase());
  const rows = $derived(catalogs ? compareModels(catalogs, period) : []);
  const matches = $derived(modelMatches(rows, period, index?.buckets ?? [], needle));
  const scope = $derived(JSON.stringify([snapshot.source, period, needle]));
  $effect(() => {
    history.search = search;
  });
  function restore(node: HTMLDivElement) {
    if (history.scope !== scope) {
      history.scope = scope;
      history.top = 0;
    }
    node.scrollTop = history.top;
  }

  function navigate(e: KeyboardEvent) {
    if (
      e.altKey ||
      e.ctrlKey ||
      e.metaKey ||
      e.shiftKey ||
      !['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key)
    )
      return;
    const current = e.currentTarget as HTMLButtonElement;
    const buttons = Array.from(current.closest('.providers')!.querySelectorAll<HTMLButtonElement>('button'));
    const target =
      e.key === 'Home'
        ? 0
        : e.key === 'End'
          ? buttons.length - 1
          : buttons.indexOf(current) + (e.key === 'ArrowDown' ? 1 : -1);
    e.preventDefault();
    buttons[target]?.focus();
  }
</script>

{#if !index}
  <QueryStatus {copy} error={loadError} retry={()=>attempt++}/>
{:else}
  {@const dated=index.buckets.length>0}
  <section class="models" class:dated style:--periods={periods.length}>
    <IndexHeader title={copy.nav.models} length={matches.length} placeholder={d.filter_models} bind:query={search}/>
    {#if matches.length}
      {#if dated}
        <IndexTrend {index} {copy}
          series={matches.groups.flatMap(g=>g.entries.flatMap(r=>r.ranges[period]?[{label:r.model.name,history:r.ranges[period]!.history}]:[]))}
          totals={matches} quantity={count(matches.active)} secondary={matches.active===1?d.active_model:d.active_models} ramp="orchid"/>
      {/if}
      <div class="row labels">
        <span>{copy.tables.model}</span>
        {#if dated}<span class="guide" title={d.model_guide}>{d.spend_trend} <Info size={12}/></span>{/if}
        {#each periods as option}
          <button class="range" class:current={option.value===period} aria-pressed={option.value===period}
            title={d.model_guide} onclick={()=>setPeriod(option.value)}>{option.label}</button>
        {/each}
        <span class="cache">{copy.tables.cache}</span>
      </div>
      {#key scope}
        <div class="providers" use:restore onscroll={e=>history.top=e.currentTarget.scrollTop}>
          {#each matches.groups as group (group.provider)}
            {@const color=providerColor(group.provider)}
            <section aria-label={group.label}>
              <div class="provider">
                <ProviderIcon id={group.provider} size={20} variant="brand"/>
                <h3>{group.label}</h3>
                <span class="mono">{count(group.entries.length)}</span>
                <span class="rule"></span>
                <span class="mono total">{money(index,group.spend)}</span>
                <span class="meter" aria-hidden="true">
                  <i style:background={color} style:width={100*group.spend/(matches.spend||1)+'%'}></i>
                </span>
                <span class="mono share" title={d.spend_share}>{percent(group.spend,matches.spend)}</span>
              </div>
              {#each group.entries as {model,ranges} (model.canonical_id)}
                {@const selected=ranges[period]}
                {@const tools=selected?.per_tool??[]}
                {@const breakdown=tools.map(t=>t.tool_label+' · '+t.cost+' · '+count(t.calls)+' '+(t.calls===1?d.single_call:copy.metrics.calls)).join('\n')}
                {@const peak=selected?Math.max(0,...selected.history):0}
                <button class="row entry" onkeydown={navigate} onclick={()=>openModelPage(model.canonical_id,model.name)}
                  title={model.canonical_id+(breakdown?'\n'+breakdown:'')}>
                  <span class="identity">
                    <strong>{model.name}</strong>
                    <small>{[model.family,tools.map(t=>t.tool_label).join(' + ')].filter(Boolean).join(' · ')}</small>
                    {#if selected}
                      <span class="rank" style:width={rankPercent(selected.value)+'%'}></span>
                      <span class="sr-only">{rankLabel(copy.timeline.relative_rank, selected.value)}</span>
                    {/if}
                  </span>
                  {#if dated}
                    <span class="trend" style:color={toolColor(tools[0]?.tool)}
                      title={selected&&peak ? d.peak_spend+' · '+chartDate(index.buckets[selected.history.indexOf(peak)])+' · '+money(index,peak) : d.plotted_help}>
                      {#if selected&&peak}<MiniTrend values={selected.history}/>{:else}<span>—</span>{/if}
                    </span>
                  {/if}
                  {#each periods as option}
                    {@const range=ranges[option.value]}
                    <span class="range" class:current={period===option.value}>
                      <span class="sr-only">{option.label}</span>
                      {#if range}
                        <b class="mono" title={range.cost}>{range.cost}</b>
                        <small>{count(range.calls)} {range.calls===1?d.single_call:copy.metrics.calls}</small>
                      {:else}—{/if}
                    </span>
                  {/each}
                  <span class="cache mono"><span class="sr-only">{copy.metrics.cache_hit}</span>{selected?.cache_hit??'—'}</span>
                  <ChevronRight size={15}/>
                </button>
              {/each}
            </section>
          {/each}
        </div>
      {/key}
    {:else}
      <p>{needle ? copy.graph.search_no_results : copy.empty.no_models}</p>
    {/if}
  </section>
{/if}

<style>
  .models {
    height: 100%;
    display: grid;
    grid-template-rows: 48px 36px minmax(0, 1fr);
    container-type: inline-size;
  }
  .models.dated {
    grid-template-rows: 48px auto 36px minmax(0, 1fr);
  }
  .providers {
    overflow: auto;
    overscroll-behavior: contain;
    overflow-anchor: none;
  }
  .provider {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 44px;
    padding: 0 10px;
    color: var(--color-muted);
    background: var(--color-neutral);
    font-size: 11px;
    border-bottom: 1px solid var(--color-border-soft);
  }
  h3 {
    margin: 0;
    font-size: 13px;
    color: var(--color-on-surface);
    font-weight: 600;
  }
  .rule {
    flex: 1;
  }
  .meter {
    height: 4px;
    width: clamp(74px, 10cqw, 160px);
    background: var(--color-bar-empty);
  }
  .meter i {
    display: block;
    height: 100%;
  }
  .total {
    font-size: 12px;
    color: var(--color-on-surface);
    font-weight: 550;
  }
  .share {
    min-width: 5ch;
    text-align: right;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--spark,) repeat(var(--periods), minmax(80px, 9%)) 7.6% 15px;
    align-items: center;
    width: 100%;
    padding: 0 6px 0 10px;
    text-align: right;
    border: 0;
    border-bottom: 1px solid var(--color-border-row);
    border-radius: 0;
    font-size: 12px;
    color: var(--color-muted);
    gap: 0;
    background: transparent;
  }
  .dated .row {
    --spark: minmax(90px, 14%);
  }
  .labels {
    font-size: 11px;
    font-weight: 500;
  }
  .labels > span:first-child {
    text-align: left;
  }
  .guide {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    cursor: help;
  }
  .range {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    justify-content: center;
    padding: 0 clamp(5px, 0.9cqw, 16px);
    color: var(--color-muted-2);
    height: 100%;
    gap: 2px;
    min-width: 0;
  }
  .labels button {
    background: transparent;
    border: none;
    border-radius: 0;
    color: var(--color-muted);
    cursor: pointer;
  }
  .range.current,
  .labels button:hover {
    background: color-mix(in srgb, var(--color-primary) 6%, transparent);
  }
  .labels .current,
  .labels button:hover {
    color: var(--color-primary);
    box-shadow: inset 0 -2px var(--color-primary);
  }
  .entry {
    scroll-margin-top: 44px;
    height: 52px;
    cursor: pointer;
  }
  .entry:is(:hover, :focus-visible) {
    background: var(--color-neutral-hover);
  }
  .identity {
    display: flex;
    flex-direction: column;
    gap: 2px;
    align-items: flex-start;
    justify-content: center;
    text-align: left;
    min-width: 0;
    height: 100%;
    position: relative;
  }
  strong,
  b,
  small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  strong,
  b {
    color: var(--color-on-surface);
    font-weight: 500;
  }
  strong {
    font-weight: 550;
    font-size: 13px;
    letter-spacing: -0.01em;
  }
  .current b {
    font-weight: 600;
    color: var(--color-primary);
  }
  small {
    color: var(--color-muted);
    font-size: 11px;
  }
  .rank {
    position: absolute;
    bottom: 0;
    height: 1px;
    left: 0;
    background: var(--color-rank-edge);
  }
  .trend {
    height: 26px;
    text-align: center;
    padding: 0 clamp(6px, 1.25cqw, 22px);
  }
  .trend span {
    color: var(--color-muted-2);
  }
  .cache {
    padding-right: clamp(7px, 1.1cqw, 20px);
  }
  .entry > :global(svg) {
    color: var(--color-muted-2);
  }
  .entry:is(:hover, :focus-visible) strong,
  .entry:is(:hover, :focus-visible) > :global(svg) {
    color: var(--color-primary);
  }
  @container (max-width:900px) {
    .dated .row {
      --spark: 90px;
    }
    .row {
      padding-inline: 5px;
      font-size: 11px;
    }
    .guide :global(svg) {
      display: none;
    }
    small {
      font-size: 10px;
    }
  }
</style>
