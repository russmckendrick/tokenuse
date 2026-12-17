<script lang="ts">
  import { scaleLinear, scaleLog } from 'd3';
  import { ArrowRight, ChartScatter, Check, TrendingDown, TrendingUp } from '@lucide/svelte';
  import EntityMark from '../components/EntityMark.svelte';
  import ModelScorecard from './ModelScorecard.svelte';
  import { annotations, editionRows, effortOrder, frontier, pricedScores, type Point } from '../lib/quality';
  import { money } from '../lib/flowData';
  import { count } from '../format';
  import type { Comparison, CopyDeck, QualitySuite } from '../types';

  let { data, copy, source, focus, recorded, choose }: {
    data: Comparison; copy: CopyDeck; source: number; focus: number; recorded: number;
    choose: (id: string) => void;
  } = $props();

  const d = $derived(copy.desktop);
  const uid = $props.id();
  let edition = $state('');
  const dates = $derived([...new Set((data.quality?.history ?? []).map(s=>s.date))].sort().reverse());
  const latest = $derived(data.quality?.scores.find(s=>s.suite==='coding')?.date);
  const historical = $derived(dates.includes(edition) ? edition : '');
  const rows = $derived(editionRows(data,historical));
  const allPoints = $derived(pricedScores(data,rows,source,focus));
  const target = $derived(data.targets.find(t=>t.id===data.target));
  function change(id:QualitySuite) {
    suite=id;
    effort='any';
    minimum=null;
    preview=pinned='';
  }
  let suite = $state<QualitySuite>('coding');
  let effort = $state('any');
  let minimum = $state<number | null>(null);
  let preview = $state('');
  let pinned = $state('');
  let width = $state(700);
  let height = $state(264);
  const arena = $derived(suite === 'arena');
  const points = $derived(allPoints.filter(p=>p.suite===suite));
  const efforts = $derived(effortOrder.filter(e =>
    points.some(p => (p.effort || 'unknown') === e)));
  const filter = $derived(efforts.includes(effort) ? effort : 'any');
  const visible = $derived(points.filter(p => filter === 'any' || (p.effort || 'unknown') === filter));
  const unique = $derived(new Set(visible.map(p=>p.target)).size);
  const matched = $derived(visible.filter(p => p.target === data.target));
  const steps = $derived(frontier(visible));
  const minScore = $derived(Math.min(...visible.map(p=>p.score)));
  const maxScore = $derived(Math.max(...visible.map(p=>p.score)));
  const floor = $derived(Math.max(0,Math.floor(minScore)));
  const ceiling = $derived(Math.max(floor, arena ? Math.floor(maxScore) : Math.floor(maxScore*10)/10));
  const threshold = $derived(Math.min(ceiling,Math.max(floor,minimum ?? floor)));
  const best = $derived(visible.find(p=>p.score >= threshold));
  // Never assign a target the best observed run just because it scored higher.
  const current = $derived(matched.find(p=>p.key===pinned) ??
    efforts.map(e=>matched.find(p=>(p.effort || 'unknown')===e)).find(Boolean));
  const active = $derived(visible.find(p=>p.key===preview) ?? current ?? best ?? visible[0]);
  const inspecting = $derived(visible.find(p=>p.key===preview));
  const comparing = $derived(current != null && active !== current);
  const original = $derived(current && !comparing && current.effort
    ? visible.find(p=>p.original && p.target!==current?.target && p.effort===current?.effort)
    : undefined);
  const reference = $derived(comparing ? current : original ?? steps.filter(p=>p.cost <= active.cost).at(-1));
  const bounds = $derived(active?.interval ?? (active?.stderr != null ?
    [Math.max(0,active.score-active.stderr),Math.min(100,active.score+active.stderr)] : null));
  const cost = (n:number) => money(data,n);
  const score = (n:number) => n.toLocaleString(undefined,{maximumFractionDigits:1});
  const setting = (p:Point) => d['quality_'+(p.effort || 'unknown')];
  const tone = (p:Point) => p.key===current?.key ? 'var(--color-primary)' :
    steps.includes(p) ? 'var(--color-tertiary)' : 'var(--color-secondary)';

  function pick(p: Point) {
    pinned = p.key;
    if (p.target !== data.target) choose(p.target);
  }

  const plot = $derived.by(() => {
    if (!visible.length) return null;
    const low = visible[0].cost, high = visible[visible.length-1].cost;
    const log = low > 0 && high/low > 8;
    const x = (log ? scaleLog() : scaleLinear())
      .domain([log ? low : 0, high || 1]).range([15, width-15]);
    const pad = Math.max((maxScore-minScore)*.14,arena?10:2);
    const intervals = visible.flatMap(p=>p.interval ?? (p.stderr != null ? [p.score-p.stderr,p.score+p.stderr] : []));
    const y = scaleLinear().domain([Math.max(0,Math.min(minScore-pad,...intervals)),Math.min(arena?Infinity:100,Math.max(maxScore+pad,...intervals))])
      .nice(5).range([height-12,12]);
    const xy = (point:Point) => ({ point, x:x(point.cost), y:y(point.score) });
    const dots = visible.map(xy);
    const priority = [active,...steps.slice().reverse(),...visible];
    const labels = annotations(Array.from(new Set(priority)).map(xy),width,height);
    const path = steps.map((p,i)=> (i?'H':'M')+x(p.cost)+(i?'V':' ')+y(p.score)).join(' ');
    const ticks = Math.min(8,Math.max(2,Math.floor(width / 95)));
    const amounts = Array.from({length:ticks+1},(_,i) => x.invert(15+(width-30)*i/ticks));
    const xs = amounts.filter((v,i)=>!i || cost(v)!==cost(amounts[i-1]));
    return { dots, labels, path, xs, x, y, log, focus:xy(active) };
  });
</script>

<section class="quality" aria-label={d.quality_title}>
  <div class="quality-tools">
    <h2><ChartScatter size={17}/>{d.quality_title}</h2>
    {#if dates.length}
      <label class="edition">{d.quality_version}
        <select aria-label={d.quality_version} value={historical} onchange={e=>{ edition=e.currentTarget.value; change(suite); }}>
          <option value="">{latest}</option>
          {#each dates as date}<option value={date}>{date}</option>{/each}
        </select>
      </label>
    {/if}
    {#if efforts.length>1}
      <select aria-label={d.quality_effort} value={filter} onchange={e=>{effort=e.currentTarget.value;minimum=null;preview='';}}>
        <option value="any">{d.quality_any}</option>
        {#each efforts as e}<option value={e}>{d['quality_'+e]}</option>{/each}
      </select>
    {/if}
  </div>
  <ModelScorecard {d} {rows} points={allPoints} {suite} target={inspecting?.entity ?? target}
    run={inspecting ?? current} preview={!!inspecting && inspecting.target!==data.target} {change}/>
  {#if historical}<p class="archive">{d.quality_previous}</p>{/if}
  {#if plot}
    {@const chart = plot}
    {@const diff = active.cost-recorded}
    <div class="field">
      <div class="graph">
        <div class="legend">
          <span>{arena ? d.quality_index : d.quality_score} ↑</span>
          <span class="frontier">{d.quality_best_line}</span>
          {#if current}<span class="target">{d.quality_target}</span>{/if}
        </div>
        <div class="canvas" bind:clientWidth={width} bind:clientHeight={height}>
          <svg {width} {height} aria-hidden="true">
            <defs>
              <linearGradient id={uid+'-fill'} x1="0" x2="0" y1="0" y2="1">
                <stop stop-color="var(--color-tertiary)" stop-opacity=".18"/>
                <stop offset="1" stop-color="var(--color-cyan)" stop-opacity=".01"/>
              </linearGradient>
            </defs>
            {#each chart.y.ticks(5) as tick}
              <line x1="0" x2={width} y1={chart.y(tick)} y2={chart.y(tick)} stroke="var(--chart-grid)"/>
              <text x="-10" y={chart.y(tick)+3} text-anchor="end">{score(tick)}</text>
            {/each}
            {#each chart.xs as tick,i}
              <text x={chart.x(tick)} y={height+14} text-anchor={i===0?'start':i===chart.xs.length-1?'end':'middle'}>{cost(tick)}</text>
            {/each}
            <path d={chart.path+' H'+width+' V'+height+' H'+chart.x(steps[0].cost)+' Z'} fill={'url(#'+uid+'-fill)'}/>
            <path d={chart.path+' H'+width} fill="none" stroke="var(--color-tertiary)" stroke-width="1.8" stroke-linejoin="round"/>
            {#if threshold>floor}
              <line x1={0} x2={width} y1={chart.y(threshold)} y2={chart.y(threshold)} stroke="var(--color-warning)" stroke-dasharray="5 4"/>
            {/if}
            <path d={'M0 '+chart.focus.y+' H'+chart.focus.x+' V'+height} fill="none" stroke={tone(active)} stroke-opacity=".7" stroke-dasharray="3 3"/>
            {#if bounds}
              {@const hi = chart.y(bounds[1])}
              {@const lo = chart.y(bounds[0])}
              <path d={'M'+chart.focus.x+' '+hi+' V'+lo+' m-5 0 h10 M'+(chart.focus.x-5)+' '+hi+' h10'}
                stroke={tone(active)} stroke-width="1.5" fill="none"/>
            {/if}
            {#each chart.labels as label}
              <text class="name" class:muted={label.point.score<threshold} x={label.x+3} y={label.y+13}
                style:fill={label.point===active?tone(active):'var(--color-on-surface)'}>{label.point.entity.label}</text>
            {/each}
          </svg>
          {#each chart.dots as dot (dot.point.key)}
            {@const p = dot.point}
            <button class="dot" class:selected={current===p} class:active={active===p} class:muted={p.score<threshold}
              style:left={dot.x+'px'} style:top={dot.y+'px'} style:--ink={tone(p)}
              aria-label={[p.entity.label,setting(p),score(p.score),cost(p.cost),d.quality_pick].join(' · ')}
              aria-pressed={current===p}
              onfocus={()=>preview=p.key} onblur={()=>preview=''}
              onpointerenter={()=>preview=p.key} onpointerleave={()=>preview=''} onclick={()=>pick(p)}>
            </button>
          {/each}
        </div>
        <div class="axis">{chart.log?d.quality_cost_log:d.sim_estimate} →</div>
      </div>
      <div class="readout" style:--ink={tone(active)} aria-live="polite">
        <div class="kicker">{active===current?d.quality_target:d.quality_preview}
          <span>{suite==='frontier'?d.quality_snapshot:''} {active.date}</span>
        </div>
        <div class="model" title={active.model}><EntityMark entity={active.entity} size={20}/>{active.entity.label}</div>
        <div class="effort">{d.quality_effort} · {setting(active)}{#if active.harness} · {active.harness}{/if}</div>
        <div class="numbers">
          <div>{arena?d.quality_index:d.quality_score}<b class="mono">{score(active.score)}</b></div>
          <div>{d.sim_estimate}<b class="mono" title={cost(active.cost)}>{cost(active.cost)}</b></div>
        </div>
        {#if active.interval}
          <small>{d.quality_interval} · {active.interval.map(score).join(' – ')}<br/>{count(active.sessions ?? 0)} {d.sessions}</small>
        {:else if active.stderr!=null}
          <small>{d.quality_error} · ±{score(active.stderr)}</small>
        {/if}
        {#if diff}
          <div class="delta" class:less={diff<0}>
            {#if diff<0}<TrendingDown size={15}/>{:else}<TrendingUp size={15}/>{/if}
            {cost(Math.abs(diff))} · {diff<0?d.quality_saved:d.quality_extra}
          </div>
        {/if}
        {#if reference}
          {@const gap = active.score - reference.score}
          <div class="pair">
            <div>{comparing?d.quality_compare:original?d.quality_original:d.quality_budget}
              {#if comparing || original}<b class="mono">{gap>0?'+':''}{score(gap)}</b>{/if}
            </div>
            <div class="ruler">
              <i style:width={100*active.score/(arena ? chart.y.domain()[1] : 100)+'%'}></i>
              <em style:left={100*reference.score/(arena ? chart.y.domain()[1] : 100)+'%'}></em>
            </div>
            <div><span>{reference.entity.label} · {setting(reference)}</span><b class="mono">{score(reference.score)}</b></div>
          </div>
        {/if}
        <div class="status">
          {#if !current}<span>{d.quality_missing}</span>
          {:else if active.score<threshold}<span>{d.quality_below}</span>
          {:else}<Check size={14}/>{d.quality_threshold}{/if}
        </div>
      </div>
    </div>
    <div class="threshold">
      <label>{d.quality_floor} <b class="mono">{score(threshold)}</b>
        <input type="range" disabled={floor===ceiling} min={floor} max={ceiling} step={arena?1:0.1} value={threshold}
          style:--fill={(ceiling>floor?100*(threshold-floor)/(ceiling-floor):0)+'%'}
          oninput={e=>minimum=e.currentTarget.valueAsNumber}/>
      </label>
      {#if best}
        <button class="analysis-link" onclick={()=>pick(best)} title={d.quality_pick}
          onfocus={()=>preview=best?.key??''} onblur={()=>preview=''}
          onpointerenter={()=>preview=best?.key??''} onpointerleave={()=>preview=''}>
          <span>{d.quality_lowest}</span><strong>{best.entity.label} · {setting(best)}</strong>
          <b class="mono">{cost(best.cost)}</b><ArrowRight size={14}/>
        </button>
      {:else}<span>{d.quality_none}</span>{/if}
    </div>
    <div class="foot"><span>{d['quality_note_'+suite]} {['aider','terminal','frontier'].includes(suite) ? d.quality_data : d.quality_credit}</span>
      <span>{unique} / {data.targets.length} {d.quality_coverage}</span>
    </div>
    <p>{d.quality_tip}</p>
  {:else}
    <p>{d.quality_empty}</p>
  {/if}
</section>
<style>
  .quality { border-top:1px solid var(--color-border-soft); padding:16px 0 0; container-type:inline-size; font-size:12px }
  .quality-tools,h2,.model,.legend,.legend span,.delta,.status,.threshold,.threshold label,.foot,.kicker {
    display:flex; align-items:center; gap:7px;
  }
  .edition { white-space:nowrap; display:flex; align-items:center; gap:8px; color:var(--color-muted) }
  .archive { color:var(--color-warning) }
  .quality-tools,.threshold,.foot { flex-wrap:wrap; gap:10px 16px }
  h2 { font-size:17px; letter-spacing:-.035em; font-weight:600; margin:0 auto 0 0 }
  h2 :global(svg) { color:var(--color-primary) }
  select { font-size:12px; max-width:145px; min-height:32px }
  .field { display:grid; grid-template-columns:minmax(0,1fr) clamp(236px,24%,355px); gap:22px; margin:20px 0 14px }
  .graph,.readout { min-width:0; color:var(--color-muted) }
  .graph { display:grid; grid-template-rows:auto minmax(clamp(220px,26vh,380px),1fr) auto; gap:7px }
  .legend { font-size:11px; gap:16px; flex-wrap:wrap }
  .legend span:first-child { margin-right:auto }
  .frontier::before { content:''; width:13px; height:6px; border:solid var(--color-tertiary); border-width:0 0 2px 2px; transform:rotate(180deg) }
  .target::before { content:''; width:7px; height:7px; border-radius:50%; border:2px solid var(--color-primary) }
  .canvas { position:relative; margin:0 12px 17px 43px }
  svg { position:absolute; inset:0; overflow:visible; pointer-events:none }
  text { font:10px var(--font-ui); fill:var(--color-muted); font-variant-numeric:tabular-nums }
  .name { font:550 11px var(--font-ui); stroke:var(--color-surface); stroke-width:3; paint-order:stroke }
  .axis { text-align:center; font-size:11px }
  .dot {
    display:grid; place-items:center; min-height:0; min-width:0; width:20px; height:20px;
    position:absolute; transform:translate(-50%,-50%); background:none; padding:0; border:0;
  }
  .dot::before,.dot::after { content:''; position:absolute; border-radius:50%; width:10px; height:10px; transition:opacity .12s }
  .dot::before { background:var(--ink); border:1.5px solid var(--color-surface) }
  .dot::after { width:19px; height:19px; background:var(--ink); opacity:.14 }
  .muted { opacity:.35 }
  .selected,.active,.dot:focus-visible { opacity:1; z-index:1 }
  .active,.dot:focus-visible { z-index:2 }
  .selected::before,.active::before { width:12px; height:12px; outline:2px solid var(--ink); outline-offset:1px }
  .active::after { width:30px; height:30px; opacity:.18 }
  .readout { display:flex; flex-direction:column; gap:9px; padding:8px 0 4px 22px; border-left:1px solid var(--color-border-soft) }
  .kicker { font-size:11px; color:var(--ink); font-weight:600; justify-content:space-between }
  .kicker span { font:11px var(--font-mono); color:var(--color-muted) }
  .model { color:var(--color-on-surface); font-size:clamp(16px,1.5vw,23px); font-weight:580; letter-spacing:-.035em; overflow-wrap:anywhere }
  .model :global(svg) { flex:none }
  .numbers { display:flex; flex-wrap:wrap; gap:12px 24px; margin-top:8px; font-size:11px }
  .numbers div { min-width:0 }
  .numbers b { display:block; font-size:clamp(19px,1.7vw,32px); color:var(--color-on-surface); margin-top:4px; letter-spacing:-.05em; font-weight:550; overflow-wrap:anywhere }
  .numbers div:first-child b { color:var(--ink) }
  small { font-size:11px; line-height:1.55 }
  .delta { color:var(--color-primary); font-weight:540; margin-top:3px; flex-wrap:wrap }
  .delta.less { color:var(--color-tertiary) }
  .pair { font-size:11px; margin-top:9px; display:grid; gap:6px }
  .pair div { display:flex; align-items:center; justify-content:space-between; gap:6px }
  .pair b { color:var(--color-on-surface); font-weight:550 }
  .ruler { height:6px; position:relative; background:var(--color-bar-empty) }
  .ruler i { height:100%; background:var(--ink) }
  .ruler em { position:absolute; width:2px; height:12px; background:var(--color-on-surface) }
  .status { font-size:11px; margin-top:auto; padding-top:12px; color:var(--color-tertiary) }
  .status span { color:var(--color-warning) }
  .threshold { background:var(--color-neutral); padding:9px 12px; justify-content:space-between; color:var(--color-muted) }
  .threshold label { flex:1 1 250px; max-width:470px }
  .threshold label b { color:var(--color-on-surface); min-width:4ch }
  .threshold input { flex:1; min-width:72px; height:18px; padding:0; border:0; box-shadow:none; accent-color:var(--color-primary); cursor:pointer }
  .threshold input::-webkit-slider-runnable-track { height:4px; background:linear-gradient(to right,var(--color-primary) var(--fill),var(--color-bar-empty) var(--fill)) }
  .threshold input::-webkit-slider-thumb { margin-top:-6px }
  .threshold button { min-width:0; flex-wrap:wrap; white-space:normal; gap:8px }
  .threshold strong { font-weight:550 }
  .threshold button b { color:var(--color-tertiary) }
  .threshold button span,.foot,p { color:var(--color-muted); font-size:11px; line-height:1.55 }
  .foot { margin-top:10px; justify-content:space-between; row-gap:4px }
  p { margin:3px 0 0 }
  @container (max-width:960px) {
    .quality-tools { gap:8px }
    .field { gap:10px; grid-template-columns:minmax(0,1fr) 200px }
    .readout { padding-left:12px }
    .numbers { gap:10px }
    .legend { gap:8px; font-size:10px }
    .threshold button span { flex-basis:100%; text-align:right }
    .threshold button { justify-content:flex-end; gap:3px 6px }
  }
  @container (max-width:720px) {
    .field { grid-template-columns:1fr }
    .readout { padding:10px 0; border-left:none; border-top:1px solid var(--color-border-soft); display:grid; grid-template-columns:1fr 1fr; column-gap:16px; row-gap:6px }
    .numbers,.status,.delta { padding:0; margin:0 }
    .kicker { grid-column:1/-1 }
    .numbers { grid-row:2/4; grid-column:2 }

    .threshold button { justify-content:flex-start }
    .threshold button span { text-align:left }
  }
</style>
