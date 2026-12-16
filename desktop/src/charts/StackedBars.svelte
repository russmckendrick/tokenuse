<script lang="ts">
  import { path } from 'd3';
  import { ChevronLeft, ChevronRight } from '@lucide/svelte';
  import type { CopyDeck, StackedDayMetric } from '../types';
  import { chartDate, ticks } from '../lib/chartMath';
  import { toolColor } from './colors';
  import PlotCursor from './PlotCursor.svelte';
  let { rows, copy, ariaLabel }: { rows: StackedDayMetric[]; copy: CopyDeck; ariaLabel: string } = $props();
  const uid = $props.id();
  let width = $state(560),
    pinned = $state(-1),
    hover = $state<number | null>(null);
  const totals = $derived(rows.map((r) => r.segments.reduce((sum, s) => sum + s.amount, 0)));
  const peak = $derived(totals.reduce((best, v, i) => (v > totals[best] ? i : best), 0));
  const max = $derived(totals[peak] ?? 0);
  const selected = $derived(rows[pinned] ? pinned : peak);
  const focus = $derived(hover !== null && rows[hover] ? hover : selected);
  const current = $derived(rows[focus]);
  const slot = $derived(width / Math.max(1, rows.length));
  const tools = $derived(
    Array.from(new Map(rows.flatMap((r) => r.segments.map((s) => [s.tool, s.tool_label] as const))))
  );
  const share = (id: string) =>
    (current.segments.find((s) => s.tool === id)?.amount ?? 0) / (totals[focus] || 1);
  const geometry = $derived.by(() => {
    const paths = tools.map(() => path());
    const bar = Math.min(35, slot * 0.78);
    rows.forEach((row, i) => {
      let y = 260;
      tools.forEach(([id], j) => {
        const value = row.segments.find((s) => s.tool === id)?.amount ?? 0;
        if (!value) return;
        const h = (value / max) * 248;
        y -= h;
        paths[j].rect((i + 0.5) * slot - bar / 2, y, bar, h > 3 ? h - 0.8 : h);
      });
    });
    return paths.map((p) => p.toString());
  });
  function select(i: number) {
    pinned = i;
    hover = null;
  }
  function describe(i: number) {
    return rows[i] ? chartDate(rows[i].day) + ' · ' + rows[i].total_cost : '';
  }
</script>
<div class="analysis-head"><h2>{ariaLabel}</h2><small>{copy.desktop.active_intervals} · {rows.length}</small></div>
{#if current && max}
  <div class="analysis-split stacks">
    <div class="plot">
      <div class="analysis-plot" bind:clientWidth={width}>
        <svg viewBox={`0 0 ${width} 260`} preserveAspectRatio="none" aria-hidden="true">
          {#each [12,74,136,198,260] as y}
            <line class="guide" y1={y} y2={y} x2="100%" stroke-dasharray="3 4"/>
          {/each}
          {#each tools as [id],j}
            {@const accent = toolColor(id,j)}
            <defs>
              <linearGradient id={uid+j} x1="0" y1="0" x2="0" y2="1">
                <stop stop-color={accent}/>
                <stop offset=".7" stop-color={accent} stop-opacity=".8"/>
                <stop offset="1" stop-color={accent} stop-opacity=".46"/>
              </linearGradient>
            </defs>
            <path d={geometry[j]} fill={`url(#${uid}${j})`}/>
          {/each}
          <rect x={slot*focus} width={slot} height={260} fill="var(--color-on-surface)" opacity=".1"/>
        </svg>
        <div class="crosshair" style:left={slot*(focus+.5)+'px'}></div>
        <span class="marker" style:--mark="var(--chart-spend)" style:top={(1-totals[focus]/max*248/260)*100+'%'} style:left={slot*(focus+.5)+'px'}></span>
        <PlotCursor length={rows.length} {selected} {select} {describe} preview={i=>hover=i} label={ariaLabel}/>
      </div>
      <div class="analysis-axis">
        {#each ticks(rows.length,width) as i}
          <span style:left={i/(rows.length-1||1)*100+'%'}>{chartDate(rows[i].day,true)}</span>
        {/each}
      </div>
    </div>
    <aside class="analysis-detail">
      <div class="analysis-head">
        <h3>{chartDate(current.day)}</h3>
        <div>
          <button aria-label={copy.desktop.previous} disabled={!selected} onclick={()=>select(selected-1)}><ChevronLeft size={15}/></button>
          <button aria-label={copy.desktop.next} disabled={selected===rows.length-1} onclick={()=>select(selected+1)}><ChevronRight size={15}/></button>
        </div>
      </div>
      <strong class="mono">{current.total_cost}</strong>
      <div class="composition" aria-hidden="true">
        {#each tools as [id],i}
          <i style:width={share(id)*100+'%'} style:background={toolColor(id,i)}></i>
        {/each}
      </div>
      {#each tools as [id,name],i}
        <div class="line"><i class="analysis-mark" style:--mark={toolColor(id,i)}></i>{name}
          <small class="mono">{(share(id)*100).toFixed(1)}%</small>
          <span class="mono">{current.segments.find(s=>s.tool===id)?.cost??copy.tables.blank}</span>
        </div>
      {/each}
    </aside>
  </div>
{:else}
  <div class="analysis-placeholder">{copy.empty.no_data}</div>
{/if}
<style>
  .stacks {
    grid-template-columns: minmax(0, 1fr) clamp(248px, 26%, 340px);
  }
  .plot {
    padding: 20px 24px 20px 0;
  }
  .analysis-plot {
    height: clamp(260px, 34vh, 380px);
  }
  .line {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 0;
    border-bottom: 1px solid var(--color-border-row);
  }
  .composition {
    display: flex;
    height: 9px;
    gap: 2px;
  }
  .line small {
    color: var(--color-muted);
  }
  .line span {
    margin-left: auto;
  }
  button {
    padding: 5px;
    border: 0;
  }
  strong {
    display: block;
    font-size: 24px;
    margin-bottom: 18px;
    letter-spacing: -0.04em;
    font-weight: 550;
  }
</style>
