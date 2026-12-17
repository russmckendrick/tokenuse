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
  import QualityChart from '../charts/QualityChart.svelte';
  import ComparisonChart from '../charts/ComparisonChart.svelte';
  import { seriesColor } from '../charts/colors';
  import { TrendingDown, TrendingUp, ArrowLeft, ArrowRight, ChevronRight, ChevronDown } from '@lucide/svelte';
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
  const context = $derived(JSON.stringify([scope, snapshot.data_generation, snapshot.currency]));
  const key = $derived(JSON.stringify([context, view.target]));
  let loadedContext = '';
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
  let active = $state<number | null>(null);
  const when = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });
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
    // Keep the chart mounted (and keyboard focus intact) when changing target.
    if (context !== loadedContext) data = null;
    active = null;
    error = '';
    if (allTime) return;
    let cancelled = false;
    void api.getComparison(simulation ? view.target : null).then((response) => {
      if (cancelled || request !== key || retry !== attempt) return;
      loadedContext = context;
      data = response;
    }).catch(reason => {
      if (!cancelled) { data = null; error = String(reason); }
    });
    return () => { cancelled = true; };
  });

  function name(i: number) {
    const row = result.ranked[i];
    if (row.index >= 0) return entities[row.index].label;
    if (!row.session) return d.compare_unassigned;
    const short = row.session.slice(row.session.indexOf(':') + 1).slice(0, 8);
    return entities[row.project].label + ' · ' + short;
  }

  function reset() {
    active = null;
    view.focus = null;
    view.top = view.detailTop = 0;
    list?.reset();
  }

  function chooseTarget(id: string) {
    view.target = id;
    active = null;
    view.top = view.detailTop = 0;
    list?.reset();
  }

  function selectRow(i: number) {
    active = null;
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
  <div class="analysis-head">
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
          <select value={data.target} onchange={e => chooseTarget(e.currentTarget.value)}>
            {#each data.targets as model}<option value={model.id}>{model.label}</option>{/each}
          </select>
          <ChevronDown size={14}/>
        </label>
      </div>

    {/if}
    {#if result.totalCalls || focus >= 0}
      {#if focus >= 0}
        <button class="analysis-link" onclick={() => {active=null; view.focus = null;}}>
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
            <button aria-pressed={metric===id} onclick={()=>{active=null; view.metric=id; list?.reset();}}>{labels[id]}</button>
          {/each}
        </div>
      {/if}
    {/if}
  </div>
  {#if simulation}<p class="note">{d.sim_note}</p>{/if}
  {#if !result.totalCalls}
    <p class="note">{simulation ? d.sim_empty : d.compare_empty}</p>
  {:else}
    {#if simulation && data.quality}
      <QualityChart {data} {copy} {source} {focus} recorded={data.rows.reduce((sum,row)=>
        (source<0 || row.ids[2]===source) && (focus<0 || row.ids.includes(focus)) ? sum+row.spend : sum,0)}
        choose={chooseTarget}/>
    {/if}
    <section class="comparison" class:decrease={result.delta<0}>
      <div class="headline" aria-live="polite">
        <div class="net">
          <span>{simulation ? d.compare_net : d.compare_net+' · '+labels[metric]}</span>
          <strong class="mono" title={signed(result.delta)}>{signed(result.delta)}</strong>
          {#if before > 0}
            <b class="badge mono">
              {#if result.delta<0}<TrendingDown size={16}/>{:else if result.delta>0}<TrendingUp size={16}/>{/if}
              {result.delta > 0 ? '+' : result.delta < 0 ? '−' : ''}{percent(Math.abs(result.delta),before)}
              {#if simulation && result.delta}<span>{result.delta<0?d.chart_savings:d.chart_extra}</span>{/if}
            </b>
          {/if}
        </div>
        <div class="periods">
          {#each [left,right] as label,i}
            {@const amount=value(i?after:before)}
            <div style:--ink={i?'var(--color-cyan)':'var(--color-secondary)'}>
              <span>{label}</span>
              <b class="mono" title={amount}>{amount}</b>
              {#if !simulation}<small>{i?data.current:data.previous}</small>{/if}
            </div>
          {/each}
        </div>
        {#if simulation}
          <div class="coverage">
            <span>{d.sim_covered}</span>
            <b class="mono">{count(result.after.calls)} / {count(result.totalCalls)}</b>
            <i><i style:width={100*result.after.calls/result.totalCalls+'%'}></i></i>
          </div>
        {/if}
      </div>
      {#key [metric,axis,focus,source].join(':')}
        {#if before || after || peak}
          <ComparisonChart rows={result.ranked} {metric} {simulation} {before} {after} {copy} {name}
            {signed} {value} {active} preview={i=>active=i} open={selectRow}/>
        {:else}
          <p class="analysis-placeholder">{copy.empty.no_data}</p>
        {/if}
      {/key}
    </section>
    {#if simulation && result.after.calls < result.totalCalls}
      <p class="note">{d.sim_unpriced}</p>
    {:else if !simulation && !result.before.calls}
      <p class="note">{d.compare_missing}</p>
    {/if}
    {#if result.ranked.length}
      <div class="line columns">
        <span>{names[axis]} · {count(result.ranked.length)}</span><span>{left}</span><span>{right}</span><span class="axis"><span>−</span>0<span>+</span></span><span>{d.compare_change}</span>
      </div>
      <div class="results">
        {#key focus}
          <WindowedList bind:this={list} length={result.ranked.length} height={50} label={names[axis]}
            initial={focus < 0 ? view.top : view.detailTop}
            remember={top => { if (focus < 0) view.top = top; else view.detailTop = top; }}>
            {#snippet row(i, arrow)}
              {@const item = result.ranked[i]}
              {@const session = item.index < 0}
              {@const title = name(i)}
              {@const last = Math.max(item.before.last,item.after.last)}
              {@const calls = item.after.calls || item.before.calls}
              {@const canOpen = !session || (item.session && snapshot.source !== 'sample')}
              <button class="line entry" class:decrease={item.delta < 0} aria-disabled={!canOpen}
                class:highlight={active===i} onfocus={()=>active=i} onblur={()=>active=null}
                onpointerenter={()=>active=i} onpointerleave={()=>active=null}
                onkeydown={arrow} onclick={() => selectRow(i)}>
                <span class="identity">
                  <span class="mark" style:color={simulation?seriesColor(i<5?i:7):'var(--accent)'}>
                    <EntityMark entity={entities[session ? item.tool : item.index]} size={16}/>
                  </span>
                  <span title={session ? item.session ?? title : title}>
                    {title}
                    {#if session}
                      <small>{last ? when.format(last*1000)+' · ' : ''}{entities[item.tool].label} · {count(calls)} {calls===1?d.single_call:copy.metrics.calls}</small>
                    {/if}
                  </span>
                  {#if !simulation && !item.before.calls}<small class="flag">{d.compare_added}</small>
                  {:else if !simulation && !item.after.calls}<small class="flag">{d.compare_removed}</small>{/if}
                </span>
                <span class="baseline" title={value(item.before[metric])}>{value(item.before[metric])}</span>
                <span title={value(item.after[metric])}>{value(item.after[metric])}</span>
                <span class="track" aria-hidden="true">
                  {#if item.delta}<i style:width={(peak ? Math.abs(item.delta) / peak * 50 : 0)+'%'}></i>{/if}
                </span>
                <span class:changed={item.delta!==0} title={signed(item.delta)}>{signed(item.delta)}
                  {#if item.before[metric]>0}<small>{item.delta>0?'+':item.delta<0?'−':''}{percent(Math.abs(item.delta),item.before[metric])}</small>{/if}
                </span>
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
  .models { gap:18px; flex:1 1 470px; color:var(--color-muted) }
  label { position:relative; flex:1; max-width:360px; font-size:12px }
  select { flex:1; min-width:0; font-weight:550; text-overflow:ellipsis; font-size:13px }
  label :global(svg) { position:absolute; right:10px; pointer-events:none }
  .note { color:var(--color-muted); font-size:12px; line-height:1.55; margin:0 0 16px }
  .analysis-link { max-width:100%; white-space:normal; overflow-wrap:anywhere }
  .comparison, .line { --accent:var(--color-primary) }
  .decrease { --accent:var(--color-tertiary) }
  .comparison {
    display:grid; grid-template-columns:minmax(230px,26%) minmax(0,1fr); gap:clamp(20px,3vw,60px);
    margin:18px 0 20px; padding:18px 0 22px; border-block:1px solid var(--color-border-soft);
  }
  .headline { display:grid; align-content:center; gap:20px; min-width:0; color:var(--color-muted); font-size:12px }
  .net { display:grid; gap:5px; min-width:0 }
  .net strong { font-size:clamp(26px,2.65vw,54px); line-height:1.15; font-weight:570; letter-spacing:-.065em; color:var(--accent); overflow:hidden; text-overflow:ellipsis }
  .badge, .flag { display:inline-flex; gap:6px; align-items:center; width:fit-content; padding:3px 7px; color:var(--accent); background:color-mix(in srgb,var(--accent) 11%,transparent); font-weight:550 }
  .badge span { font:520 11px var(--font-ui) }
  .periods { display:grid; gap:11px; grid-template-columns:repeat(2,minmax(0,1fr)) }
  .periods div { display:grid; gap:3px; min-width:0 }
  .periods span::before { content:''; display:inline-block; width:7px; height:7px; margin-right:6px; background:var(--ink) }
  .periods b { color:var(--color-on-surface); font-size:clamp(14px,1.18vw,21px); letter-spacing:-.04em; font-weight:520; overflow:hidden; text-overflow:ellipsis }
  .periods small { font-size:11px }
  .coverage { display:grid; grid-template-columns:auto 1fr; align-items:center; gap:6px }
  .coverage b { justify-self:end; font-weight:500; color:var(--color-on-surface) }
  .coverage i { display:block; height:4px; grid-column:1/-1; background:var(--color-bar-empty) }
  .coverage i i { background:var(--color-cyan) }
  .results { display:grid; grid-template-rows:minmax(0,1fr); max-height:max(174px,calc(100vh - 620px)) }
  .line {
    width:100%; display:grid; grid-template-columns:minmax(0,1.8fr) repeat(2,minmax(92px,.85fr)) minmax(70px,1.6fr) minmax(98px,.95fr) 14px;
    gap:clamp(8px,1.3vw,22px); align-items:center; padding:0 10px; text-align:right;
    font-variant-numeric:tabular-nums;
  }
  .line > span:first-child { text-align:left }
  .line > span, .identity span, .line small { overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
  .columns { background:var(--color-neutral); color:var(--color-muted); font-size:11px; height:32px }
  .axis { display:flex; justify-content:space-between; font:11px var(--font-mono) }
  .entry { border:0; border-radius:0; height:50px; background:none; border-bottom:1px solid var(--color-border-row); font:12px var(--font-mono) }
  .entry.highlight { background:color-mix(in srgb,var(--accent) 7%,transparent); box-shadow:inset 2px 0 var(--accent) }
  .identity { font:540 13px var(--font-ui) }
  .mark { display:flex; flex:none; justify-content:center; align-items:center; height:26px; width:26px; background:color-mix(in srgb,currentColor 9%,transparent) }
  .entry small { display:block; font-size:11px; font-weight:450 }
  .entry small:not(.flag), .entry > :global(svg), .baseline { color:var(--color-muted) }
  .identity > small { flex:none }
  .changed { color:var(--accent); font-size:13px; font-weight:600 }
  .track { position:relative; height:24px; background:repeating-linear-gradient(to right,var(--chart-grid) 0 1px,transparent 1px 25%) }
  .track::before { content:''; position:absolute; height:100%; left:50%; width:1px; background:var(--color-muted-2) }
  .track i { position:absolute; left:50%; top:7px; height:10px; background:linear-gradient(to right,color-mix(in srgb,var(--accent) 30%,transparent),var(--accent)); border-right:2px solid var(--accent) }
  .decrease .track i { left:auto; right:50%; transform:scaleX(-1) }
  @media (max-width:1580px) {
    .periods { grid-template-columns:1fr }
    .periods div { grid-template-columns:auto 1fr; align-items:center }
    .periods b { text-align:right }
    .periods small { grid-column:span 2 }
    .headline { gap:13px }
  }
  @media (max-height:820px) {
    .comparison { margin:10px 0; padding:10px 0 }
    .headline { gap:10px }
    .note, .analysis-head { margin-bottom:8px }
  }
</style>
