<script lang="ts">
  import { area, line, curveMonotoneX } from 'd3';
  import { count } from '../format';
  import PlotCursor from './PlotCursor.svelte';
  import type { CopyDeck } from '../types';
  let { matrix, copy }: { matrix: number[][]; copy: CopyDeck } = $props();
  const uid = $props.id();
  const t = $derived(copy.coach.timeline);
  const series = $derived(
    [matrix.slice(0, 5), matrix.slice(5, 7)].map((days) =>
      Array.from({ length: 24 }, (_, h) => days.reduce((n, r) => n + (r[h] ?? 0), 0))
    )
  );
  const max = $derived(Math.max(1, ...series.flat()));
  const labels = $derived([t.weekdays, t.weekends]);
  const colors = ['var(--chart-series-3)', 'var(--chart-calls)'];
  let pinned = $state(12),
    hover = $state<number | null>(null);
  const hour = $derived(hover ?? pinned);
  const x = (i: number) => ((i + 0.5) / 24) * 100;
  const y = (v: number) => 100 - (v / max) * 92;
  const shapes = $derived(
    series.map((s) => ({
      curve: line<number>()
        .x((_, i) => x(i))
        .y(y)
        .curve(curveMonotoneX)(s),
      fill: area<number>()
        .x((_, i) => x(i))
        .y0(100)
        .y1(y)
        .curve(curveMonotoneX)(s)
    }))
  );
  function describe(i: number) {
    return i + ':00 · ' + series.map((s, k) => labels[k] + ' ' + count(s[i])).join(' · ');
  }
</script>
<section>
  <div class="analysis-head"><h3>{t.hourly_profile}</h3>
    <div class="legend"><b class="mono">{hour}:00</b>{#each labels as label,k}
      <i class="analysis-mark" style:--mark={colors[k]}></i>{label} <b class="mono">{count(series[k][hour])}</b>
    {/each}</div>
  </div>
  <div class="analysis-plot">
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      {#each [8,54,100] as tick}<line class="guide" x2="100" y1={tick} y2={tick} stroke-dasharray="3 4"/>{/each}
      {#each shapes as shape,k}
        <defs>
          <linearGradient id={uid+'-gradient'+k} x1="0" y1="0" x2="0" y2="1">
            <stop stop-color={colors[k]} stop-opacity=".46"/>
            <stop offset="1" stop-color={k?'var(--chart-series-3)':'var(--chart-series-5)'} stop-opacity=".03"/>
          </linearGradient>
          <path id={uid+'-line'+k} d={shape.curve} fill="none" vector-effect="non-scaling-stroke"/>
        </defs>
        <path d={shape.fill} fill={`url(#${uid}-gradient${k})`}/>
        {#each Array(16) as _,i}
          <use href={'#'+uid+'-line'+k} transform={`translate(0 ${5*(i+1)}) scale(1 ${1-(i+1)*.05})`} stroke={colors[k]} opacity={.34-.018*i} stroke-width=".8"/>
        {/each}
        <path class="curve" d={shape.curve} stroke={colors[k]}/>
      {/each}
    </svg>
    <span class="crosshair" style:left={x(hour)+'%'}></span>
    {#each series as s,k}<i class="marker" style:--mark={colors[k]} style:left={x(hour)+'%'} style:top={y(s[hour])+'%'}></i>{/each}
    <PlotCursor length={24} selected={pinned} select={i=>pinned=i} preview={i=>hover=i} label={t.hourly_profile} {describe}/>
  </div>
  <div class="hours">{#each series[0] as _,i}<span>{i%2?'':i+':00'}</span>{/each}</div>
</section>
<style>
  section {
    margin-top: 26px;
  }
  .legend {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--color-muted);
  }
  .legend b {
    color: var(--color-on-surface);
    font-weight: 500;
    margin-right: 8px;
  }
  .analysis-plot {
    height: clamp(156px, 20vh, 240px);
  }
  .hours {
    display: grid;
    grid-template-columns: repeat(24, 1fr);
    font-size: 10px;
    color: var(--color-muted);
    margin-top: 8px;
    text-align: center;
  }
</style>
