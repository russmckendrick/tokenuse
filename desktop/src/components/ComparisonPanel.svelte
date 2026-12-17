<script lang="ts" module>
  import type { Comparison, DesktopSnapshot, Entity, GraphMetricId } from '../types';
  import type { ComparisonAxis } from '../lib/flowData';

  const axes: ComparisonAxis[] = ['project', 'model', 'tool', 'session'];
  function initialState() {
    return {
      scope: '', axis: 'project' as ComparisonAxis, metric: 'spend' as GraphMetricId,
      source: '', target: '', focus: null as Entity | null, top: 0, detailTop: 0
    };
  }
  const changes = $state(initialState());
  const simulator = $state(initialState());
</script>

<script lang="ts">
  import { ArrowLeft, ArrowRight, ChevronRight, ChevronDown } from '@lucide/svelte';
  import { api } from '../api';
  import { compareRows, money, metrics, percent } from '../lib/flowData';
  import { count } from '../format';
  import QueryStatus from './QueryStatus.svelte';
  import EntityMark from './EntityMark.svelte';
  import WindowedList from './WindowedList.svelte';

  let { snapshot, simulation, openSession }: {
    snapshot: DesktopSnapshot;
    simulation: boolean;
    openSession: (key: string) => void;
  } = $props();

  const view = $derived(simulation ? simulator : changes);
  const copy = $derived(snapshot.copy);
  const d = $derived(copy.desktop);
  const names = $derived({project: copy.nav.projects, model: copy.nav.models, tool: copy.nav.tools, session: d.sessions});
  const labels = $derived({spend: copy.metrics.cost, calls: copy.metrics.calls, tokens: copy.metrics.tokens});
  const scope = $derived(JSON.stringify([snapshot.source, snapshot.period, snapshot.tool, snapshot.project.identity]));
  const key = $derived(JSON.stringify([scope, snapshot.data_generation, snapshot.currency, view.target]));
  let data = $state.raw<Comparison | null>(null);
  let error = $state('');
  let attempt = $state(0);
  let list = $state<WindowedList>();
  const entities = $derived(data?.entities ?? []);
  const sources = $derived(entities.filter(e => e.kind === 'model').sort((a,b) => a.label.localeCompare(b.label)));
  const source = $derived(entities.findIndex(e => e.kind === 'model' && e.id === view.source));
  const focus = $derived(entities.findIndex(e => e.kind === view.focus?.kind && e.id === view.focus?.id));
  const axis = $derived(focus < 0 ? view.axis : 'session');
  const metric = $derived(view.metric);
  const result = $derived(compareRows(data?.rows ?? [], axis, metric, simulation, source, focus));
  const before = $derived(result.before[metric]);
  const after = $derived(result.after[metric]);
  const peak = $derived(Math.abs(result.ranked[0]?.delta ?? 0));
  const left = $derived(simulation ? d.sim_recorded : d.previous);
  const right = $derived(simulation ? d.sim_estimate : d.compare_current);
  const allTime = $derived(!simulation && snapshot.period === 'all-time');

  $effect(() => {
    const request = key;
    const retry = attempt;
    if (view.scope !== scope) {
      view.scope = scope;
      view.focus = null;
      view.source = '';
      view.top = 0;
    }
    data = null;
    error = '';
    if (allTime) return;
    let cancelled = false;
    void api.getComparison(simulation ? view.target : null).then((response) => {
      if (cancelled || request !== key || retry !== attempt) return;
      data = response;
    }).catch(reason => {
      if (!cancelled) error = String(reason);
    });
    return () => { cancelled = true; };
  });

  function reset() {
    view.focus = null;
    view.top = view.detailTop = 0;
    list?.reset();
  }

  function selectRow(i: number) {
    const row = result.ranked[i];
    if (row.index >= 0) {
      view.detailTop = 0;
      view.focus = entities[row.index];
    } else if (row.session && snapshot.source !== 'sample') openSession(row.session);
  }

  function value(n: number) {
    return data && metric === 'spend' ? money(data, Math.abs(n)) : count(Math.abs(n));
  }
  function signed(n: number) {
    return (n > 0 ? '+' : n < 0 ? '−' : '') + value(n);
  }
</script>

{#if allTime}
  <p class="note">{d.compare_all_time}</p>
{:else if !data}
  <QueryStatus {copy} {error} retry={() => attempt++}/>
{:else if simulation && !data.targets.length}
  <p class="note">{d.sim_no_models}</p>
{:else}
  {#if simulation}
    <div class="models">
      <label>{d.sim_source}
        <select value={source < 0 ? '' : view.source} onchange={e => {view.source = e.currentTarget.value; reset();}}>
          <option value="">{d.sim_all}</option>
          {#each sources as model}<option value={model.id}>{model.label}</option>{/each}
        </select>
        <ChevronDown size={14}/>
      </label>
      <ArrowRight size={16}/>
      <label>{d.sim_target}
        <select value={data.target} onchange={e => {view.target = e.currentTarget.value; reset();}}>
          {#each data.targets as model}<option value={model.id}>{model.label}</option>{/each}
        </select>
        <ChevronDown size={14}/>
      </label>
    </div>
    <p class="note">{d.sim_note}</p>
  {/if}
  {#if !result.totalCalls}
    <p class="note">{simulation ? d.sim_empty : d.compare_empty}</p>
  {:else}
    <div class="analysis-stats" aria-live="polite">
      <div><span>{d.compare_net}</span>
        <strong class:decrease={result.delta < 0} title={signed(result.delta)}>{signed(result.delta)}</strong>
        {#if before > 0}<small>{result.delta > 0 ? '+' : result.delta < 0 ? '−' : ''}{percent(Math.abs(result.delta),before)}</small>{/if}
      </div>
      <div><span>{left}</span><strong title={value(before)}>{value(before)}</strong>
        {#if !simulation}<small title={data.previous}>{data.previous}</small>{/if}
      </div>
      <div><span>{right}</span><strong title={value(after)}>{value(after)}</strong>
        {#if !simulation}<small title={data.current}>{data.current}</small>{/if}
      </div>
      {#if simulation}
        <div><span>{d.sim_covered}</span><strong>{count(result.after.calls)} / {count(result.totalCalls)}</strong></div>
      {/if}
    </div>
    {#if simulation && result.after.calls < result.totalCalls}
      <p class="note">{d.sim_unpriced}</p>
    {:else if !simulation && !result.before.calls}
      <p class="note">{d.compare_missing}</p>
    {/if}
    <div class="analysis-head">
      {#if focus >= 0}
        <button class="analysis-link" onclick={() => view.focus = null}>
          <ArrowLeft size={15}/>{names[view.axis]}<ChevronRight size={13}/><EntityMark entity={entities[focus]}/>{entities[focus].label}
        </button>
      {:else}
        <div class="analysis-switch" role="group" aria-label={d.compare_group}>
          {#each axes as id}
            <button aria-pressed={axis===id} onclick={()=>{view.axis=id; reset();}}>{names[id]}</button>
          {/each}
        </div>
      {/if}
      {#if !simulation}
        <div class="analysis-switch" role="group" aria-label={d.compare_metric}>
          {#each metrics as id}
            <button aria-pressed={metric===id} onclick={()=>{view.metric=id; list?.reset();}}>{labels[id]}</button>
          {/each}
        </div>
      {/if}
    </div>
    {#if result.ranked.length}
      <div class="line columns">
        <span>{names[axis]}</span><span>{left}</span><span>{right}</span><span></span><span>{d.compare_change}</span>
      </div>
      <div class="results">
        {#key focus}
          <WindowedList bind:this={list} length={result.ranked.length} height={44} label={names[axis]}
            initial={focus < 0 ? view.top : view.detailTop}
            remember={top => { if (focus < 0) view.top = top; else view.detailTop = top; }}>
            {#snippet row(i, arrow)}
              {@const item = result.ranked[i]}
              {@const session = item.index < 0}
              {@const name = session ? item.session ?? d.compare_unassigned : entities[item.index].label}
              {@const canOpen = !session || (item.session && snapshot.source !== 'sample')}
              <button class="line entry" class:decrease={item.delta < 0} aria-disabled={!canOpen}
                onkeydown={arrow} onclick={() => selectRow(i)}>
                <span class="identity">
                  <EntityMark entity={entities[session ? item.tool : item.index]} size={15}/>
                  <span title={name}>
                    {session && item.session ? item.session.slice(item.session.indexOf(':') + 1) : name}
                    {#if session}<small>{entities[item.project].label}</small>{/if}
                  </span>
                  {#if !simulation && !item.before.calls}<small>{d.compare_added}</small>
                  {:else if !simulation && !item.after.calls}<small>{d.compare_removed}</small>{/if}
                </span>
                <span>{value(item.before[metric])}</span>
                <span>{value(item.after[metric])}</span>
                <span class="track" aria-hidden="true">
                  <i style:width={(peak ? Math.abs(item.delta) / peak * 50 : 0)+'%'}></i>
                </span>
                <span class:changed={item.delta!==0}>{signed(item.delta)}</span>
                {#if canOpen}<ChevronRight size={14}/>{/if}
              </button>
            {/snippet}
          </WindowedList>
        {/key}
      </div>
    {/if}
  {/if}
{/if}

<style>
  .models, label, .identity { display:flex; align-items:center; gap:10px; min-width:0 }
  .models { gap:18px; margin-bottom:10px; color:var(--color-muted) }
  label { position:relative; flex:1; max-width:360px; font-size:12px }
  select { flex:1; min-width:0; font-weight:550; text-overflow:ellipsis; font-size:13px }
  label :global(svg) { position:absolute; right:10px; pointer-events:none }
  .note { color:var(--color-muted); font-size:12px; line-height:1.55; margin:0 0 16px }
  .analysis-link { max-width:100%; overflow-wrap:anywhere }
  .analysis-stats strong.decrease { color:var(--color-tertiary) }
  .results { display:grid; grid-template-rows:minmax(0,1fr); max-height:max(164px,calc(100vh - 455px)) }
  .line {
    width:100%; display:grid; grid-template-columns:minmax(0,2fr) repeat(2,minmax(92px,1fr)) minmax(70px,1.2fr) minmax(98px,1fr) 14px;
    gap:clamp(8px,1.3vw,22px); align-items:center; padding:0 10px; text-align:right;
    font-variant-numeric:tabular-nums; --accent:var(--color-primary);
  }
  .line > span:first-child { text-align:left }
  .line > span, .identity span, small { overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
  .columns { background:var(--color-neutral); color:var(--color-muted); font-size:11px; height:30px }
  .entry { border:0; border-radius:0; height:44px; background:none; border-bottom:1px solid var(--color-border-row); font:12px var(--font-mono) }
  .entry:hover { background:var(--color-neutral-hover) }
  .identity { font:500 13px var(--font-ui) }
  .identity small { display:block; color:var(--color-muted); font-size:11px; font-weight:450 }
  .identity > small, .identity :global(svg) { flex:none }
  .entry > :global(svg) { color:var(--color-muted) }
  .changed { color:var(--accent) }
  .decrease { --accent:var(--color-tertiary) }
  .track { position:relative; height:18px }
  .track::before { content:''; position:absolute; height:100%; left:50%; width:1px; background:var(--color-border) }
  i { position:absolute; left:50%; top:6px; height:6px; background:var(--accent) }
  .decrease i { left:auto; right:50% }
</style>
