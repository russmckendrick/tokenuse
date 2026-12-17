<script lang="ts">
  import { ArrowRight, ChartColumn, ChevronDown, ChevronRight, Mountain, X } from '@lucide/svelte';
  import { line, scaleLinear, curveMonotoneX } from 'd3';
  import DayReplay from '../components/DayReplay.svelte';
  import Landscape from '../charts/Landscape.svelte';
  import { seriesColor } from '../charts/colors';
  import { flow, view, bands, metrics, names, fmt, percent, sessions, sum, timeline } from '../lib/flow.svelte';
  import EntityMark from '../components/EntityMark.svelte';
  import LinkedSessions from '../components/LinkedSessions.svelte';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import type { DesktopSnapshot, Entity, GraphNodeKind, LimitMetric } from '../types';
  import type { Route, RouteToolId } from '../lib/router.svelte';

  let {
    snapshot,
    light,
    openProjectPage,
    openModelPage,
    navigate,
    openSession
  }: {
    snapshot: DesktopSnapshot;
    light: boolean;
    openProjectPage: (id: string, label: string) => void;
    openModelPage: (id: string, label: string) => void;
    navigate: (r: Route) => void;
    openSession: (key: string) => void;
  } = $props();

  type UtilisationTool = {
    id: string;
    tool: string;
    limits: LimitMetric[];
    peak: number;
  };

  function canonicalToolId(value: string): string {
    const normalized = value.toLowerCase();
    if (normalized.includes('claude')) return 'claude-code';
    if (normalized.includes('codex')) return 'codex';
    if (normalized.includes('copilot')) return 'copilot';
    if (value === snapshot.copy.tools.cursor || normalized.includes('cursor')) return 'cursor';
    if (value === snapshot.copy.tools.gemini || normalized.includes('gemini')) return 'gemini';
    if (value === snapshot.copy.tools.muse_code || normalized === 'muse-code') return 'muse-code';
    return normalized;
  }

  function showOverviewLimit(limit: LimitMetric): boolean {
    if (limit.stale) return false;
    const tool = canonicalToolId(limit.tool);
    const scope = limit.scope.toLowerCase();
    if (tool === 'claude-code' && scope === 'extra usage') return false;
    if (tool === 'codex' && scope === 'gpt-5.3-codex-spark') return false;
    return true;
  }

  function utilisationTools(snapshotValue: DesktopSnapshot): UtilisationTool[] {
    const tools: UtilisationTool[] = [];
    for (const section of snapshotValue.usage.sections) {
      const limits = section.limits.filter(showOverviewLimit);
      if (!limits.length) continue;
      tools.push({
        id: canonicalToolId(limits[0]?.tool || section.tool),
        tool: section.tool,
        limits,
        peak: Math.max(...limits.map((limit) => limit.used))
      });
    }
    return tools;
  }

  const copy = $derived(snapshot.copy),
    d = $derived(copy.desktop),
    m = $derived(copy.metrics);
  const compact = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });
  const summary = $derived.by(() => {
    if (!f || !totals) return null;
    const input = f.input + f.cached + f.written;
    return {
      calls: totals.calls.toLocaleString(),
      cost: fmt(f, totals.spend, 'spend'),
      sessions: sessions(f.rows).length.toLocaleString(),
      cache_hit: percent(f.cached, input),
      input: compact.format(f.input),
      output: compact.format(f.output),
      cached: compact.format(f.cached)
    };
  });
  const limits = $derived(utilisationTools(snapshot).sort((a, b) => b.peak - a.peak));
  const breakdowns: GraphNodeKind[] = ['project', 'model', 'tool'];
  const metric = $derived(view.metric);
  const f = $derived(flow.data);
  const totals = $derived(f && sum(f.rows));
  const ranked = $derived.by(() => {
    if (!f) return [];
    const rows = bands(f, view.breakdown, metric);
    if (snapshot.sort === 'date') rows.sort((a, b) => b.stats.last - a.stats.last);
    if (snapshot.sort === 'tokens') rows.sort((a, b) => b.stats.tokens - a.stats.tokens);
    return rows;
  });
  const series = $derived(f ? timeline(f, f.rows) : []);
  const values = $derived(series.map((row) => row[metric]));
  const labels = $derived(f ? f.buckets.map(label) : []);
  const amounts = $derived(f ? values.map((n) => fmt(f!, n, metric)) : []);
  const selected = $derived(
    f && view.bucket >= 0 ? sessions(f.rows.filter((r) => r.bucket === view.bucket)) : []
  );
  const total = $derived(f && totals ? fmt(f, totals[metric], metric, true) : '—');
  const parts = $derived(total.split('.'));
  const change = $derived(
    f && totals && f.previous[metric] ? 100 * (totals[metric] / f.previous[metric] - 1) : null
  );
  const tools = $derived(snapshot.tools);
  const stats = $derived(
    summary
      ? [
          [summary.cost, d.estimated, 'spend'],
          [summary.calls, m.calls, 'calls'],
          [summary.sessions, m.sessions, 'sessions'],
          [summary.cache_hit, m.cache_hit, 'cache']
        ]
      : []
  );
  $effect(() => {
    void flow.load(snapshot);
  });

  function label(raw: string) {
    if (raw.includes(':')) return raw;
    const monthly = raw.length === 7;
    const date = new Date((monthly ? raw + '-01' : raw) + 'T12:00:00');
    return date.toLocaleDateString(
      undefined,
      monthly ? { month: 'short', year: '2-digit' } : { month: 'short', day: 'numeric' }
    );
  }
  function spark(series: number[]) {
    const x = scaleLinear()
      .domain([0, series.length - 1])
      .range([1, 109]);
    const y = scaleLinear()
      .domain([0, Math.max(0,...series)||1])
      .range([26, 2]);
    const path=line<number>()
      .x((_, i) => x(i))
      .y((n) => y(n))
      .curve(curveMonotoneX)(series);
    const peak=series.indexOf(Math.max(...series));
    return {path,x:x(peak),y:y(series[peak]),nonzero:series[peak]>0};
  }
  function openEntity(e: Entity) {
    if (snapshot.source === 'sample' && e.kind !== 'tool') {
      navigate({ page: e.kind === 'model' ? 'models' : 'projects' });
      return;
    }
    if (e.kind === 'project') openProjectPage(e.id, e.label);
    if (e.kind === 'model') openModelPage(e.id, e.label);
    if (e.kind === 'tool') navigate({ page: 'tools', tool: e.id as RouteToolId });
  }

  function replayDay() {
    const bucket = f?.buckets[view.bucket];
    view.replayDay = bucket?.length === 10 ? bucket : null;
    view.replayTime = null;
    view.replayTop = 0;
    view.replay = true;
  }

  export function dismiss() {
    if (!view.replay) return false;
    view.replay = false;
    return true;
  }
</script>

{#if view.replay}
  <DayReplay {snapshot} {openSession} close={dismiss}/>
{:else}
<section class="hero">
  {#if f}
    <Landscape {replayDay} {values} {labels} {amounts} {light} {copy}/>
  {:else if flow.failed}
    <button class="retry" onclick={()=>flow.load(snapshot,true)}>{d.retry}</button>
  {:else}
    <div class="progress" role="status" aria-label={d.loading_label}></div>
  {/if}
  <div class="summary">
    <label class="metric">
      {metric==='spend'?d.estimated:m[metric]}<ChevronDown size={14}/>
      <select aria-label={copy.graph.metric_aria} bind:value={view.metric}>
        {#each metrics as key}
          <option value={key}>{key==='spend'?d.estimated:m[key]}</option>
        {/each}
      </select>
    </label>
    <div class="value">
      <strong class="mono" class:long={total.length>10}>{parts[0]}{#if parts[1]}<span>.{parts[1]}</span>{/if}</strong>
      {#if change!==null}
        <small class:down={change<0}>{change>=0?'↑':'↓'} {Math.abs(change).toFixed(1)}% <span>{d.prior}</span></small>
      {/if}
    </div>
    <div class="stats">
      {#each stats.filter(stat=>stat[2]!==metric && (stat[2]!=='spend' || metric==='calls' || metric==='tokens')) as stat}
        <span><b class="mono">{stat[0]}</b> {stat[1].toLowerCase()}</span>
      {/each}
    </div>
    {#if summary}
    <div class="counts">
      {m.in} <b>{summary.input}</b> · {m.out} <b>{summary.output}</b> · {m.cached} <b>{summary.cached}</b>
      {#if f?.rows.some(r=>r.bucket===null)}<span title={d.no_dates}> ⓘ</span>{/if}
    </div>
    {/if}
  </div>
  <div class="segmented switch">
    <button title={d.landscape} aria-pressed={!view.bars} class:active={!view.bars} onclick={()=>view.bars=false}><Mountain size={15}/></button>
    <button title={d.bars} aria-pressed={view.bars} class:active={view.bars} onclick={()=>view.bars=true}><ChartColumn size={15}/></button>
  </div>
</section>

{#if snapshot.source==='sample' && view.bucket<0}
  <p>{d.sample_graph}</p>
{/if}
<div class="below">
  <section>
    <div class="rail">
      {#each breakdowns as key}
        <button class:active={view.breakdown===key} aria-pressed={view.breakdown===key} onclick={()=>view.breakdown=key}>{names(copy)[key]}</button>
      {/each}
      <button class="more" onclick={()=>navigate({page:'trace'})}>{d.trace_flow} <ArrowRight size={14}/></button>
    </div>
    <div class="rows">
      {#if f && totals}
        {#each ranked as band,i}
          {@const {entity,stats}=band}
          {@const plot=spark(timeline(f,band.rows).map(row=>row[metric]))}
          <button class="rank" title={entity.label+' · '+fmt(f,stats[metric],metric)} onclick={()=>openEntity(entity)}>
            <EntityMark {entity}/>
            <span>{entity.label}</span>
            <svg viewBox="0 0 110 28" aria-hidden="true">
              <line x1="1" x2="109" y1="26" y2="26" stroke="var(--chart-grid)"/>
              {#if plot.nonzero}
                <path d={plot.path+'L109,26H1Z'} fill={seriesColor(i)} opacity=".12"/>
                <path d={plot.path} stroke={seriesColor(i)} stroke-width="1.6" fill="none"/>
                <circle cx={plot.x} cy={plot.y} r="2.2" fill={seriesColor(i)}/>
              {/if}
            </svg>
            <small class="mono">{percent(stats[metric],totals[metric])}</small>
            <strong class="mono">{fmt(f,stats[metric],metric,true)}</strong>
            <ChevronRight size={13}/>
          </button>
        {:else}
          <p>{copy.empty.no_data}</p>
        {/each}
      {/if}
    </div>
  </section>
  <section>
    {#if f && view.bucket>=0}
      <div class="rail">
        <strong>{labels[view.bucket]} · {m.sessions}</strong>
        <button class="more" title={d.clear} onclick={()=>view.bucket=-1}><X size={16}/></button>
      </div>
      <div class="rows">
        {#if snapshot.source==='sample'}
          <p>{d.sample_graph}</p>
          <button onclick={()=>navigate({page:'sessions'})}>{d.list}</button>
        {:else}
          <LinkedSessions {snapshot} entries={selected} {openSession}/>
        {/if}
      </div>
    {:else}
      <div class="rail">
        <strong>{d.limits}</strong>
        <button class="more" onclick={()=>navigate({page:'tools'})}>{d.all_tools} <ChevronRight size={14}/></button>
      </div>
      <div class="rows">
        {#each limits as tool}
          {@const toolRoute=tools.find(t=>t.value===tool.id)?.value}
          <button class="limit" onclick={()=>navigate({page:'tools',tool:toolRoute as RouteToolId})}>
            <span class="tool"><ProviderIcon kind="tool" id={tool.id}/>{tool.tool}</span>
            {#each tool.limits as limit}
              <div class="meter">
                <span title={limit.scope+' · '+limit.window}>{limit.scope} {limit.window}</span>
                <div class="track" class:warn={limit.used>=60} class:high={limit.used>=88}>
                  <i style:width={Math.min(100,Math.max(0,limit.used))+'%'}></i>
                </div>
                <b class="mono">{Math.round(limit.used)}%</b>
              </div>
              <small>{limit.left} · {copy.tables.reset} {limit.reset}</small>
            {/each}
          </button>
        {:else}
          <p>{d.empty_limits}</p>
        {/each}
      </div>
    {/if}
  </section>
</div>
{/if}

<style>
  .hero {
    height: clamp(384px, 51vh, 580px);
    position: relative;
    isolation: isolate;
  }
  .summary {
    position: absolute;
    left: 30px;
    top: 26px;
    pointer-events: none;
  }
  .metric {
    font-size: 14px;
    font-weight: 530;
    display: inline-flex;
    gap: 7px;
    align-items: center;
    position: relative;
    color: var(--color-muted);
    pointer-events: auto;
  }
  select {
    position: absolute;
    inset: 0;
    opacity: 0;
    min-height: 0;
    cursor: pointer;
  }
  .metric:focus-within {
    outline: 1px solid var(--color-primary);
  }
  .value {
    display: flex;
    gap: 16px;
    align-items: center;
    margin: 7px 0 12px;
  }
  .value strong {
    font-size: clamp(48px, 4.6vw, 72px);
    font-weight: 530;
    line-height: 1.1;
    letter-spacing: -0.08em;
    font-variant-numeric: tabular-nums;
  }
  .value strong.long {
    font-size: 42px;
  }
  .value strong span {
    color: var(--color-muted-2);
  }
  .value small {
    display: grid;
    gap: 2px;
    color: var(--color-primary);
    font-weight: 540;
    font-size: 13px;
  }
  .value small.down {
    color: var(--color-tertiary);
  }
  .value small span {
    color: var(--color-muted-2);
    font-size: 10px;
    font-weight: 400;
  }
  .stats,
  .counts {
    color: var(--color-muted);
    font-size: 12px;
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .stats span + span::before {
    content: '·';
    margin-right: 7px;
    color: var(--color-muted-2);
  }
  .stats b {
    font-weight: 600;
    color: var(--color-on-surface);
  }
  .counts {
    margin-top: 6px;
    color: var(--color-muted-2);
    font-size: 11px;
  }
  .counts b {
    font: 11px var(--font-mono);
  }
  .switch {
    position: absolute;
    top: 25px;
    right: 408px;
  }
  .switch button {
    padding: 4px 8px;
  }
  .retry {
    position: absolute;
    top: 60%;
    left: 48%;
  }
  .below {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(340px, 1fr);
    border-top: 1px solid var(--color-border-soft);
    background: var(--color-neutral);
  }
  .below section {
    padding: 0 26px;
    min-width: 0;
  }
  .below section + section {
    border-left: 1px solid var(--color-border-soft);
  }
  .rail {
    display: flex;
    align-items: center;
    gap: 21px;
    min-height: 55px;
    border-bottom: 1px solid var(--color-border-soft);
  }
  .below button {
    border: none;
    background: none;
    padding: 0;
    border-radius: 0;
    min-height: 0;
  }
  .rail button {
    color: var(--color-muted);
    height: 54px;
    font-weight: 540;
  }
  .rail .active {
    color: var(--color-on-surface);
    box-shadow: inset 0 -2px var(--color-primary);
  }
  .rail .more {
    margin-left: auto;
    font-size: 12px;
    color: var(--color-primary);
    font-weight: 480;
  }
  .below button:hover {
    color: var(--color-primary);
  }
  .below button.rank:hover,
  .below button.limit:hover {
    background: var(--color-neutral-hover);
  }
  .rows {
    height: clamp(205px, calc(49vh - 146px), 480px);
    overflow: auto;
  }
  .rank {
    display: grid;
    width: 100%;
    height: clamp(50px, 6.9vh, 72px);
    grid-template-columns: 17px minmax(0, 1fr) minmax(45px, 21%) 60px minmax(72px, auto) 14px;
    text-align: left;
    gap: 10px;
    align-items: center;
  }
  button.rank,
  button.limit {
    border-bottom: 1px solid var(--color-border-soft);
  }
  .rank small,
  .rank strong {
    text-align: right;
    font-size: 12px;
    font-weight: 500;
  }
  .rank span,
  .meter span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rank svg {
    width: 100%;
    height: 29px;
  }
  .rank :global(svg.lucide) {
    color: var(--color-muted-2);
  }
  .limit {
    width: 100%;
    display: block;
    text-align: left;
  }
  button.limit {
    padding: 12px 0;
  }
  .tool,
  .meter {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .tool {
    font-weight: 550;
    font-size: 13px;
  }
  .meter {
    display: grid;
    grid-template-columns: minmax(85px, 1fr) 43% 35px;
    font-size: 11px;
    margin-top: 7px;
    color: var(--color-muted);
  }
  .meter b {
    text-align: right;
    font-weight: 500;
  }
  .track {
    background: var(--color-bar-empty);
    mask: repeating-linear-gradient(90deg, black 0 3px, transparent 3px 5px);
    height: 11px;
    color: var(--color-tertiary);
  }
  .track.warn {
    color: var(--color-warning);
  }
  .track.high {
    color: var(--color-error);
  }
  i {
    display: block;
    height: 100%;
    background: currentColor;
  }
  .limit small,
  p {
    font-size: 11px;
    color: var(--color-muted-2);
  }
  @media (max-width: 1180px) {
    .below section {
      padding: 0 17px;
    }
    .rank {
      gap: 6px;
    }
    .switch {
      right: 379px;
    }
    .rail {
      gap: 14px;
    }
  }
</style>
