<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { CopyDeck } from '../types';
  import Contours from './Contours.svelte';
  import LayeredTrend from './LayeredTrend.svelte';
  import { seriesColor } from './colors';
  import { trendLayers, type TrendSeries } from '../lib/trendLayers';
  import PlotCursor from './PlotCursor.svelte';
  import { ridgeY, type Ramp } from './landscape';
  import { ticks, chartDate } from '../lib/chartMath';

  let {
    values,
    series = [],
    labels,
    format,
    copy,
    ramp = 'pulse',
    pinned = $bindable(''),
    preview = $bindable<number | null>(null),
    tickWidth = 62,
    label,
    total,
    children
  }: {
    values: number[];
    series?: TrendSeries[];
    labels: string[];
    format: (value: number) => string;
    copy: CopyDeck;
    ramp?: Ramp;
    pinned?: string;
    preview?: number | null;
    tickWidth?: number;
    label: string;
    total: string;
    children: Snippet;
  } = $props();
  let width = $state(0);
  let highlighted = $state('');
  let locked = $state('');
  const layers = $derived(trendLayers(series, copy.desktop.chart_others, Math.max(3, Math.min(6,Math.floor(width/165)))));
  const highlight = $derived(layers.findIndex(layer=>layer.label===(highlighted||locked)));
  const peak = $derived(Math.max(0, ...values));
  const pinnedIndex = $derived(labels.indexOf(pinned));
  const selected = $derived(pinnedIndex >= 0 ? pinnedIndex : values.indexOf(peak));
  const active = $derived(preview !== null && preview < values.length ? preview : selected);
  const x = (i: number) => ((i + 0.5) * 100) / values.length + '%';
  const dates = $derived(labels.map((day) => chartDate(day, true)));
  const d = $derived(copy.desktop);
</script>

<div class="focus-trend" style:--mark={ramp==='flow'?'var(--color-cyan)':ramp==='orchid'?'var(--color-magenta)':'var(--color-primary)'}>
  <div class="summary">
    <div class="context">{@render children()}</div>
    <div class="number"><strong class="mono" title={total}>{total}</strong> {label}</div>
    <div class="datum">
      {#if active>=0 && peak}
        <i class="analysis-mark"></i>{dates[active]} <b class="mono">{format(values[active])}</b>
      {:else if labels.length}
        {copy.timeline.no_activity}
      {/if}
    </div>
  </div>
  {#if peak}
    <div class="chart" title={d.trend_keys}>
      <div class="analysis-plot" bind:clientWidth={width}>
        {#if layers.length>1}
          <LayeredTrend {layers} {peak} {highlight}/>
        {:else}
          <Contours {values} {ramp}/>
        {/if}
        <span class="crosshair" style:left={x(active)}></span>
        <span class="marker" style:left={x(active)} style:top={ridgeY(values[active],peak)+'%'}></span>
        <PlotCursor length={values.length} {selected} label={d.timeline+' · '+label}
          describe={i=>[dates[i],format(values[i]),...layers.map(l=>l.label+' '+format(l.history[i]))].join(' · ')}
          select={i=>pinned=labels[i]} preview={i=>preview=i}/>
      </div>
      <div class="analysis-axis">
        {#each ticks(values.length,width,tickWidth) as i}
          <span class:current={i===active} style:left={`clamp(${tickWidth/2-10}px, ${x(i)}, 100% - ${tickWidth/2-10}px)`}>{dates[i]}</span>
        {/each}
      </div>
      {#if layers.length>1}
        <div class="legend">
          {#each layers as layer,i}
            {@const amount=format(layer.history[active])}
            <button style:--ink={layer.ink??seriesColor(i)} class:quiet={highlight>=0&&highlight!==i}
              aria-pressed={locked===layer.label} title={layer.label+' · '+dates[active]+' · '+amount}
              onpointerenter={()=>highlighted=layer.label} onpointerleave={()=>highlighted=''}
              onfocus={()=>highlighted=layer.label} onblur={()=>highlighted=''}
              onclick={()=>locked=locked===layer.label?'':layer.label}>
              <i></i><span>{layer.label}</span><b class="mono">{amount}</b>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {:else}
    <div class="empty">{d.plotted_help}</div>
  {/if}
</div>

<style>
  .focus-trend {
    display: grid;
    grid-template-columns: minmax(240px, 31%) minmax(0, 1fr);
    gap: 24px;
    align-items: center;
    padding: 13px 0;
    border-block: 1px solid var(--color-border-soft);
    color: var(--color-muted);
    font-size: 12px;
    --plot-height: clamp(78px, 12vh, 180px);
  }
  .summary,
  .chart,
  .context {
    min-width: 0;
  }
  .context,
  .number,
  .datum {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }
  .context {
    height: 20px;
    color: var(--color-on-surface);
    font-weight: 550;
    font-size: 13px;
  }
  .number {
    align-items: baseline;
    margin: 3px 0 4px;
  }
  .number strong {
    font-size: clamp(23px, 2.2vw, 34px);
    letter-spacing: -0.055em;
    color: var(--color-on-surface);
    font-weight: 560;
    line-height: 1.25;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .datum {
    font-size: 11px;
    min-height: 17px;
  }
  .datum b {
    font-size: 12px;
    font-weight: 550;
    color: var(--mark);
  }
  .analysis-plot {
    height: var(--plot-height);
  }
  .analysis-axis span:is(:first-child, :last-child) {
    transform: translateX(-50%);
  }
  .analysis-axis .current {
    color: var(--mark);
    font-weight: 600;
  }
  .legend { display:flex; align-items:center; gap:clamp(6px,1vw,20px); margin-top:7px }
  .legend button { min-height:24px; min-width:0; max-width:36%; justify-content:start; background:none; padding:2px 3px; border:0; font-size:11px; gap:6px }
  .legend span, .legend b { overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
  .legend span { min-width:28px }
  .legend b { color:var(--ink); font-weight:540; flex-shrink:0; max-width:55% }
  .legend i { height:8px; width:8px; flex:none; background:var(--ink) }
  .legend .quiet { opacity:.65 }
  .legend button[aria-pressed=true] { box-shadow:inset 0 -1px var(--ink) }
  .empty {
    min-height: calc(var(--plot-height) + 20px);
    display: grid;
    place-items: center;
  }
</style>
