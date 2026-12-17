<script lang="ts">
  import { ChevronRight, Mountain } from '@lucide/svelte';
  import { area, curveStepAfter, line } from 'd3';
  import { ticks } from '../lib/chartMath';
  import { money, type replayFrames } from '../lib/flowData';
  import { count } from '../format';
  import type { DayReplay } from '../types';
  import { seriesColor } from './colors';

  let { day, replay, labels, index, seek, d }: {
    day: DayReplay;
    replay: ReturnType<typeof replayFrames>;
    labels: string[];
    index: number;
    seek: (next: number) => void;
    d: Record<string, string>;
  } = $props();
  const uid = $props.id();
  const { frames, projects } = $derived(replay);
  const last = $derived(frames.length - 1);
  const total = $derived(frames[last].spend);
  let width = $state(0);
  let preview = $state(-1);
  let highlight = $state(-1);
  const axis = $derived(ticks(frames.length, width, 78));
  const x = (i: number) => last ? 1000 * i / last : 500;
  const y = (n: number) => 112 - 104 * n / (total || 1);
  const position = $derived(x(index));
  const elapsed = $derived('url(#' + uid + '-elapsed)');
  const calls = $derived(frames.map(f => f.activity));
  const maxCalls = $derived(Math.max(...calls));
  const busiest = $derived(calls.indexOf(maxCalls));
  const stroke = $derived(Math.min(16, 770 / frames.length));

  // The paths stay fixed while the playhead advances. One clip reveals the
  // elapsed part of the spend bands, call bars and project strips together.
  function bars(values: number[], baseline: number, height: number) {
    const max = Math.max(1, ...values);
    return values.map((n, i) => n
      ? 'M' + x(i).toFixed(2) + ' ' + baseline + 'v' + (height * n / max).toFixed(2)
      : '').join('');
  }
  const callPath = $derived(bars(calls, 120, 48));
  const spendPath = $derived(line<number>().curve(curveStepAfter)
    .x((_, i) => x(i)).y(y)(frames.map(f => f.spend)));
  const lanes = $derived.by(() => {
    const lower = frames.map(f => f.spend);
    return projects.map((project, i) => {
      const band = area<number>().curve(curveStepAfter).x((_, j) => x(j))
        .y1((_, j) => y(lower[j])).y0((n, j) => y(lower[j] - n))(project.spend);
      project.spend.forEach((n, j) => lower[j] -= n);
      return {
        ...project, band, color: seriesColor(i), bars: bars(project.calls, 24, -23),
        label: project.id === null ? d.replay_other : day.entities[project.id].label
      };
    });
  });

  function peek(event: PointerEvent) {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    preview = Math.max(0, Math.min(last, Math.round((event.clientX - rect.left) * last / rect.width)));
  }
</script>

<div class="timeline">
  <section class="chart" aria-label={d.replay_time}>
    <div class="key">
      <span>{d.replay_spend}</span>
      <button class="calls" onclick={()=>seek(busiest)} disabled={!last} aria-label={d.replay_busiest}
        title={[d.replay_busiest, labels[busiest], count(maxCalls)].join(' · ')}>
        {d.replay_calls} <b class="mono">{count(calls[index])}</b><ChevronRight size={12}/>
      </button>
      {#if replay.peak >= 0 && last > 0}
        <button class="peak" onclick={()=>seek(replay.peak)} title={d.replay_peak} aria-label={d.replay_peak}>
          <Mountain size={14}/>{d.peak_spend}
          <b class="mono">{labels[replay.peak]} · {money(day, replay.peakSpend)}</b>
          <ChevronRight size={13}/>
        </button>
      {/if}
    </div>
    <div class="plot" bind:clientWidth={width}>
      <svg viewBox="0 0 1000 176" preserveAspectRatio="none" aria-hidden="true">
        <defs>
          <clipPath id={uid+'-elapsed'}><rect x="-12" width={position + 12 + (last ? stroke/2 : 12)} height="176"/></clipPath>
          {#each lanes as lane, i}
            <linearGradient id={uid+'-wash'+i} x2="0" y2="1">
              <stop stop-color={lane.color}/>
              <stop offset="1" stop-color={lane.color} stop-opacity=".52"/>
            </linearGradient>
          {/each}
          <linearGradient id={uid+'-pulse'} gradientUnits="userSpaceOnUse" x2="0" y1="120" y2="168">
            <stop stop-color="var(--chart-calls)"/>
            <stop offset="1" stop-color="var(--color-tertiary)"/>
          </linearGradient>
        </defs>
        {#each axis as i}
          <path d={'M'+x(i)+' 8V168'} stroke="var(--chart-grid)" stroke-dasharray="2 4"/>
        {/each}
        {#each [8,60,112] as h}<path d={'M0 '+h+'H1000'} stroke="var(--chart-grid)"/>{/each}
        {#if last > 0 && total > 0}
          {#each lanes as lane, i}
            <g opacity={highlight < 0 || highlight === i ? 1 : .26} fill={'url(#'+uid+'-wash'+i+')'}>
              <path d={lane.band} opacity=".38"/>
              <path d={lane.band} clip-path={elapsed} opacity=".74"/>
            </g>
          {/each}
        {/if}
        <path d={spendPath} stroke="var(--chart-spend)" opacity=".62" fill="none" stroke-width="1.6" vector-effect="non-scaling-stroke"/>
        <path d={spendPath} clip-path={elapsed} stroke="var(--chart-spend)" fill="none" stroke-width="2.3" vector-effect="non-scaling-stroke"/>
        <g stroke-width={stroke} stroke={'url(#'+uid+'-pulse)'}>
          <path d={callPath} opacity=".38"/>
          <path d={callPath} clip-path={elapsed}/>
        </g>
        <path d={'M'+position+' 0V176'} stroke="var(--color-primary)" stroke-width="1.4" vector-effect="non-scaling-stroke"/>
        {#if preview >= 0 && preview !== index}
          <path d={'M'+x(preview)+' 0V176'} stroke="var(--color-muted)" stroke-dasharray="3 3"/>
        {/if}
      </svg>
      {#if total>0}
        <span class="scale mono" style:top="4.55%">{money(day,total)}</span>
        <span class="scale mono" style:top="34.1%">{money(day,total/2)}</span>
      {/if}
      <span class="scale mono" style:top="63.64%">{money(day,0)}</span>
      <span class="scale mono calls" style:top="95.45%">{count(maxCalls)}</span>
      <i class="marker" style:left={position/10+'%'} style:top={y(frames[index].spend)/1.76+'%'}></i>
      {#each axis as i}
        {#if Math.abs(x(i) - position) / 1000 * width > 54}
          <span class="tick mono" style:left={x(i)/10+'%'}>{labels[i]}</span>
        {/if}
      {/each}
      <span class="tick now mono" style:left={position/10+'%'}>{labels[index]}</span>
      <input type="range" min="0" max={last} step="1" value={index} aria-label={d.replay_time}
        aria-valuetext={labels[index]} disabled={!last} oninput={(e)=>seek(e.currentTarget.valueAsNumber)}
        onpointermove={peek} onpointerleave={()=>preview=-1} onblur={()=>preview=-1}/>
      {#if frames[preview] && preview !== index}
        {@const minute = frames[preview]}
        <div class="chart-tooltip" style:left={'clamp(0px, calc('+x(preview)/10+'% - 84px), 100% - 168px)'}>
          <strong class="mono">{labels[preview]}</strong>
          <div>{d.replay_minute}<b>{money(day, minute.minuteSpend)}</b></div>
          <div>{d.replay_calls}<b>{count(minute.activity)}</b></div>
        </div>
      {/if}
    </div>
  </section>
  {#if lanes.length}
    <section class="projects" aria-label={d.replay_projects}>
      <div class="key">{d.replay_projects}<small>{d.replay_spend}</small></div>
      <div class="lanes">
        {#each lanes as lane, i}
          {@const tip = [lane.label, d.replay_busiest, labels[lane.busiest], d.replay_calls, count(lane.calls[lane.busiest])].join(' · ')}
          <button class="lane" style:--tone={lane.color} title={tip} aria-label={tip}
            onpointerenter={()=>highlight=i} onpointerleave={()=>highlight=-1}
            onfocus={()=>highlight=i} onblur={()=>highlight=-1} onclick={()=>seek(lane.busiest)}>
            <span class="name" class:active={lane.calls[index] > 0}>{lane.label}</span><b class="mono">{money(day,lane.spend[index])}</b>
            <svg viewBox="0 0 1000 24" preserveAspectRatio="none" aria-hidden="true">
              <g stroke="currentColor" stroke-width={Math.min(24, 900/frames.length)}>
                <path d={lane.bars} opacity=".36"/>
                <path d={lane.bars} clip-path={elapsed}/>
              </g>
              <path d={'M'+position+' 0V24'} stroke="var(--color-on-surface)" vector-effect="non-scaling-stroke"/>
            </svg>
          </button>
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .timeline { display:flex; gap:clamp(16px,2vw,32px); padding-block:10px 14px; border-block:1px solid var(--color-border-soft); }
  .chart,.projects { display:flex; flex-direction:column; min-width:0; }
  .chart { flex:1; }
  .projects { width:25%; border-left:1px solid var(--color-border-soft); padding-left:clamp(12px,1.7vw,28px); }
  .key,.key span,.key button { display:flex; align-items:center; gap:6px; }
  .key { gap:16px; flex-wrap:wrap; min-height:28px; font-size:11px; color:var(--color-muted); }
  .key span::before,.key .calls::before { content:''; width:10px; height:3px; background:var(--chart-spend); }
  .key .calls::before { background:var(--chart-calls); }
  .key b { color:var(--chart-calls); }
  .key button { font-size:11px; padding:3px 4px; min-height:24px; background:none; border:none; color:inherit; }
  .key .peak { margin-left:auto; color:var(--color-primary); }
  .peak b { color:inherit; }
  .key button:enabled:hover { background:var(--color-neutral-hover); }
  .plot { position:relative; flex:1; min-height:118px; margin:10px 26px 27px 62px; }
  svg { width:100%; height:100%; overflow:visible; display:block; }
  .plot > svg { position:absolute; inset:0; }
  .marker { position:absolute; width:11px; height:11px; background:var(--color-primary); border:2px solid var(--color-surface); border-radius:50%; transform:translate(-50%,-50%); box-shadow:0 0 0 5px color-mix(in srgb,var(--color-primary) 23%,transparent); }
  .tick,.scale { position:absolute; font-size:10px; color:var(--color-muted); }
  .scale { right:calc(100% + 10px); transform:translateY(-50%); white-space:nowrap; }
  .calls { color:var(--chart-calls); }
  .tick { top:calc(100% + 6px); transform:translateX(-50%); }
  .now { background:var(--color-primary); color:var(--color-button-text); font-weight:650; padding:2px 5px; top:calc(100% + 4px); }
  input { position:absolute; inset:0; height:100%; width:100%; padding:0; margin:0; opacity:0; cursor:ew-resize; appearance:none; }
  input::-webkit-slider-thumb { appearance:none; width:1px; height:100%; }
  input:disabled { cursor:default; }
  .plot:has(input:focus-visible) { outline:1px solid var(--color-primary); outline-offset:5px; }
  .chart-tooltip { width:168px; right:auto; color:var(--color-muted); }
  .chart-tooltip div { display:flex; justify-content:space-between; }
  .chart-tooltip strong { color:var(--color-primary); }
  .projects .key { justify-content:space-between; color:var(--color-on-surface); font-size:12px; font-weight:550; }
  small { color:var(--color-muted); font-size:10px; font-weight:400; }
  .lanes { display:grid; grid-auto-rows:minmax(0,1fr); flex:1; min-height:0; gap:4px; }
  .lane { display:grid; grid-template-columns:minmax(0,1fr) auto; grid-template-rows:auto minmax(0,1fr); gap:2px 6px; color:var(--tone); font-size:12px; padding:3px 4px; width:100%; min-height:0; text-align:left; background:none; border:none; }
  .lane:is(:hover,:focus-visible) { background:color-mix(in srgb,var(--tone) 8%,transparent); }
  .name { text-overflow:ellipsis; white-space:nowrap; overflow:hidden; color:var(--color-on-surface); }
  .name::before { content:''; display:inline-block; width:7px; height:7px; margin-right:7px; background:var(--tone); }
  .name.active { color:var(--tone); font-weight:600; }
  b { font-weight:550; }
  .lane svg { grid-column:1/-1; background:color-mix(in srgb,var(--tone) 5%,transparent); }
  @media (max-height:800px), (max-width:1120px) {
    .timeline { padding-block:6px 10px; }
    .key { gap:4px 10px; }
    .plot { margin-top:6px; }
    .lane { font-size:11px; padding:1px 3px; }
  }
  @media (max-width:1160px) { .projects small { display:none; } }
</style>
