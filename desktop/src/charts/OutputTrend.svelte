<script lang="ts">
  import { curveMonotoneX, line, scaleLinear } from 'd3';
  import { count } from '../format';
  import { ticks } from '../lib/chartMath';
  import PlotCursor from './PlotCursor.svelte';

  type Point = { name: string; calls: number; dim?: boolean };
  // Shared by AI Output and Calendar. Rows arrive in ascending time order.
  let {
    rows,
    ariaLabel,
    emptyLabel,
    barsLabel,
    averageLabel,
    tickLabel,
    detailLabel,
    averageWindow = 3,
    selected = '',
    onSelect
  }: {
    rows: Point[];
    ariaLabel: string;
    emptyLabel: string;
    barsLabel: string;
    averageLabel: string;
    tickLabel: (row: Point) => string;
    detailLabel: (row: Point, avg: number) => string;
    averageWindow?: number;
    selected?: string;
    onSelect?: (day: string) => void;
  } = $props();
  const ink = $props.id();
  let width = $state(500),
    pinned = $state(''),
    hover = $state<number | null>(null);
  const index = $derived(rows.findIndex((row) => row.name === (selected || pinned)));
  const current = $derived(index < 0 ? rows.length - 1 : index);
  const active = $derived(hover !== null && rows[hover] ? hover : current);
  const rolling = $derived.by(() => {
    let sum = 0;
    return rows.map((row, i) => {
      sum += row.calls - (rows[i - averageWindow]?.calls ?? 0);
      return sum / Math.min(i + 1, averageWindow);
    });
  });
  const y = $derived(
    scaleLinear()
      .domain([0, Math.max(1, ...rows.map((row) => row.calls))])
      .nice(4)
      .range([100, 4])
  );
  const x = (i: number) => ((i + 0.5) / rows.length) * 100;
  const w = $derived(Math.min(38 / Math.max(1, width), 0.74 / rows.length) * 100);
  function bar(i: number) {
    const top = y(rows[i].calls);
    return rows[i].calls ? `M${x(i) - w / 2} 100V${top}h${w}V100Z` : '';
  }
  const bars = $derived(rows.map((row, i) => (row.dim ? '' : bar(i))).join(''));
  const dim = $derived(rows.map((row, i) => (row.dim ? bar(i) : '')).join(''));
  const curve = $derived(
    line<number>()
      .x((_, i) => x(i))
      .y((n) => y(n))
      .curve(curveMonotoneX)(rolling)
  );
  function select(i: number) {
    const next = rows[i]?.name;
    if (!next) return;
    pinned = next;
    onSelect?.(next);
  }
</script>

{#if rows.length}
  <div class="readout">
    <b class="mono">{rows[active].name}</b>
    <span><i class="analysis-mark"></i>{barsLabel} <b class="mono">{count(rows[active].calls)}</b></span>
    <span><i class="analysis-mark" style:--mark="var(--chart-calls)"></i>{averageLabel} <b class="mono">{count(Math.round(rolling[active]))}</b></span>
  </div>
  <div class="chart" class:calendar={!!onSelect}>
    <div class="analysis-plot" bind:clientWidth={width}>
      {#each y.ticks(4).filter(Number.isInteger) as tick}
        <span class="tick" style:top={y(tick)+'%'}>{count(tick)}</span>
      {/each}
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
        {#each y.ticks(4).filter(Number.isInteger) as tick}
          <line class="guide" x1="0" x2="100" y1={y(tick)} y2={y(tick)}/>
        {/each}
        <defs>
          <linearGradient id={ink} x1="0" y1="0" x2="0" y2="1">
            <stop stop-color="var(--trace-warm)"/>
            <stop offset=".26" stop-color="var(--chart-spend)"/>
            <stop offset=".73" stop-color="var(--trace-coral)"/>
            <stop offset="1" stop-color="var(--chart-series-3)" stop-opacity=".32"/>
          </linearGradient>
        </defs>
        <path d={bars} fill={`url(#${ink})`} opacity=".88"/>
        <path d={dim} fill="var(--chart-spend)" opacity=".22"/>
        <path d={bar(active)} fill="var(--chart-spend)" />
        <path class="curve" stroke="var(--color-surface)" style:stroke-width="4" opacity=".78" d={curve}/>
        <path class="curve" stroke="var(--chart-calls)" d={curve}/>
      </svg>
      <span class="crosshair" style:left={x(active)+'%'}></span>
      <span class="marker" style:--mark="var(--chart-calls)" style:left={x(active)+'%'} style:top={y(rolling[active])+'%'}></span>
      <PlotCursor length={rows.length} selected={current} label={ariaLabel} describe={i=>detailLabel(rows[i],rolling[i])}
        {select} preview={i=>hover=i}/>
    </div>
    <div class="analysis-axis">
      {#each ticks(rows.length,width,92) as i}
        <span style:left={x(i)+'%'}>{tickLabel(rows[i])}</span>
      {/each}
    </div>
  </div>
{:else}
  <p class="analysis-placeholder">{emptyLabel}</p>
{/if}
<style>
  .readout,
  .readout span {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .readout {
    flex-wrap: wrap;
    column-gap: 16px;
    font-size: 11px;
    color: var(--color-muted);
    margin: 16px 0 12px;
  }
  b {
    font-size: 12px;
    color: var(--color-on-surface);
  }
  .chart {
    margin-left: 60px;
  }
  .tick {
    position: absolute;
    right: calc(100% + 8px);
    transform: translateY(-50%);
    font: 10px var(--font-mono);
    color: var(--color-muted);
  }
  .analysis-plot {
    height: clamp(170px, 26vh, 300px);
  }
  .calendar .analysis-plot {
    height: 144px;
  }
</style>
