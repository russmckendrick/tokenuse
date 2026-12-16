<script lang="ts">
  import type { Snippet } from 'svelte';
  import Contours from '../charts/Contours.svelte';
  import { ridgeY } from '../charts/landscape';
  import { Mountain, ChartColumn, ChevronLeft, ChevronRight } from '@lucide/svelte';
  import PlotCursor from '../charts/PlotCursor.svelte';
  import { calendarDays, chartDate, ticks } from '../lib/chartMath';
  import { count } from '../format';
  import type { ActivityMetric, CopyDeck } from '../types';

  let {
    series,
    copy,
    title,
    controls
  }: {
    series: { activity_timeline: ActivityMetric[]; activity_weeks?: ActivityMetric[] };
    copy: CopyDeck;
    title?: string;
    controls?: Snippet;
  } = $props();
  let width = $state(600);
  let bars = $state(false);
  let daily = $state(false);
  let pinned = $state('');
  let hover = $state<number | null>(null);
  const d = $derived(copy.desktop);
  const t = $derived(copy.timeline);
  const weekly = $derived(!!series.activity_weeks?.length && !daily);
  const points = $derived.by(() => {
    if (!series.activity_weeks?.length) return series.activity_timeline;
    if (weekly) return series.activity_weeks;
    const days = calendarDays(series.activity_weeks[0].label, series.activity_timeline.length);
    return series.activity_timeline.map((row, i) => ({ ...row, label: days[i] }));
  });
  const last = $derived(points.length - 1);
  const spend = $derived(points.map((p) => (p.calls ? Math.max(0, p.cost_usd ?? p.value) : 0)));
  const peak = $derived(
    points.reduce((best, p, i) => (p.calls && (!points[best].calls || spend[i] > spend[best]) ? i : best), 0)
  );
  const busiest = $derived(points.reduce((best, p, i) => (p.calls > points[best].calls ? i : best), 0));
  const total = $derived(points.reduce((sum, p) => sum + p.calls, 0));
  const index = $derived(points.findIndex((p) => p.label === pinned));
  const selected = $derived(index >= 0 ? index : peak);
  const focus = $derived(hover !== null && points[hover] ? hover : selected);
  const current = $derived(points[focus]);
  const slot = $derived(width / Math.max(1, points.length));
  const x = (i: number) => slot * (i + 0.5);
  const calls = $derived(points.map((p) => p.calls));
  const labels = $derived(ticks(points.length, width, points[0]?.label.includes(' ') ? 110 : 80));
  function select(i: number) {
    if (!points[i]) return;
    pinned = points[i].label;
    hover = null;
  }
  function describe(i: number) {
    const p = points[i];
    return p ? [chartDate(p.label), p.cost, count(p.calls) + ' ' + t.calls].join(' · ') : '';
  }
</script>

<section class="pulse" aria-label={title??copy.panels.activity_pulse}>
  <div class="analysis-head">
    {#if controls}{@render controls()}{:else}<h2>{title??copy.panels.activity_pulse}</h2>{/if}
    <div class="actions">
      <div class="analysis-switch" role="group" aria-label={title??copy.panels.activity_pulse}>
        <button aria-label={d.landscape} title={d.landscape} aria-pressed={!bars} onclick={()=>bars=false}><Mountain size={15}/></button>
        <button aria-label={d.bars} title={d.bars} aria-pressed={bars} onclick={()=>bars=true}><ChartColumn size={15}/></button>
      </div>
    {#if series.activity_weeks?.length}
      <div class="analysis-switch" role="group" aria-label={d.intervals}>
        <button aria-pressed={weekly} onclick={()=>{daily=false;hover=null}}>{d.weekly}</button>
        <button aria-pressed={!weekly} onclick={()=>{daily=true;hover=null}}>{d.daily}</button>
      </div>
    {/if}
    </div>
  </div>
  {#if current}
    <div class="split">
      <div class="figure">
        <div class="plot">
          <div class="key">
            <span><i class="analysis-mark"></i>{t.spend}</span>
            <b class="mono">0 – {points[peak].cost}</b>
          </div>
          <div class="analysis-plot" bind:clientWidth={width} style:--focus={x(focus)+'px'}>
            {#each labels as i}<div class="rule" style:left={x(i)+'px'}></div>{/each}
            <div class="track">
              <Contours values={spend} {bars}/>
            </div>
            <div class="track reflection">
              <Contours values={calls} ramp="flow" {bars}/>
            </div>
            <span class="crosshair" style:left="var(--focus)"></span>
            <i class="marker" style:--mark="var(--chart-spend)" style:left="var(--focus)" style:top={ridgeY(spend[focus],spend[peak])*.58+'%'}></i>
            <i class="marker" style:--mark="var(--chart-calls)" style:left="var(--focus)" style:top={100-ridgeY(calls[focus],calls[busiest])*.42+'%'}></i>
            <PlotCursor length={points.length} {selected} {describe} {select} preview={v=>hover=v} label={t.activity_aria.replace('{first}',chartDate(points[0].label)).replace('{last}',chartDate(points[last].label))+' · '+d.trend_keys}/>
          </div>
          <div class="key">
            <span><i class="analysis-mark" style:--mark="var(--chart-calls)"></i>{t.calls}</span>
            <b class="mono">0 – {count(points[busiest].calls)}</b>
          </div>
          <div class="analysis-axis">
            {#each labels as i}
              <span class:chosen={i===focus} style:left={i===0?'0':i===last?'100%':x(i)+'px'}>{chartDate(points[i].label,true)}</span>
            {/each}
          </div>
        </div>
      </div>
      <aside aria-label={d.selected_period}>
        <header>
          <strong>{chartDate(current.label)}</strong>
          <button aria-label={d.previous} disabled={selected===0} onclick={()=>select(selected-1)}><ChevronLeft size={15}/></button>
          <button aria-label={d.next} disabled={selected===last} onclick={()=>select(selected+1)}><ChevronRight size={15}/></button>
        </header>
        <div class="reading">
          <span class="analysis-label"><i class="analysis-mark"></i>{t.spend}</span><b class="mono">{current.cost}</b>
          <span class="analysis-label"><i class="analysis-mark" style:--mark="var(--chart-calls)"></i>{t.calls}</span>
          <b class="volume mono">{count(current.calls)}</b>
        </div>
        <div class="quick">
          <button onclick={()=>select(peak)} title={describe(peak)}><span>{d.peak_spend}</span><b class="mono">{points[peak].cost}</b></button>
          <button onclick={()=>select(last)} title={describe(last)}><span>{t.latest}</span><b class="mono">{points[last].cost}</b></button>
          <div title={d.plotted_help}><span>{d.plotted_calls}</span><b class="mono">{count(total)}</b></div>
        </div>
      </aside>
    </div>
  {:else}
    <div class="analysis-placeholder">{t.no_activity}</div>
  {/if}
</section>

<style>
  .pulse {
    min-width: 0;
    container-type: inline-size;
  }
  .split {
    display: grid;
    grid-template-columns: minmax(0, 1fr) clamp(238px, 23%, 306px);
    border-block: 1px solid var(--color-border-soft);
  }
  .actions,
  .key,
  .key span,
  .reading .analysis-label {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .figure {
    min-width: 0;
    padding: 14px 20px 18px 0;
  }
  .key {
    font-size: 11px;
    color: var(--color-muted);
  }
  .key b {
    font-weight: 500;
    color: var(--color-on-surface);
  }
  .analysis-plot {
    height: clamp(238px, 34vh, 432px);
    display: grid;
    grid-template-rows: 58% 42%;
  }
  .track {
    position: relative;
    min-height: 0;
  }
  .reflection {
    transform: scaleY(-1);
  }
  .rule {
    position: absolute;
    inset-block: 0;
    width: 1px;
    background: color-mix(in srgb, var(--chart-grid) 58%, transparent);
  }
  .analysis-axis {
    margin-top: 12px;
    border-top: 1px solid var(--color-border-row);
  }
  .analysis-axis .chosen {
    color: var(--color-primary);
    font-weight: 650;
  }
  aside {
    background: var(--color-neutral);
    border-left: 1px solid var(--color-border-soft);
    padding: 12px 18px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  header,
  .quick > *,
  .volume {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  header strong {
    margin-right: auto;
    font-size: 13px;
    font-weight: 550;
    letter-spacing: -0.02em;
  }
  aside button {
    padding: 4px;
    min-height: 25px;
    background: none;
    border: 0;
  }
  aside button:enabled:hover {
    background: var(--color-neutral-hover);
    color: var(--color-primary);
  }
  .reading {
    padding-block: 10px;
  }
  .reading > b {
    display: block;
    font-size: clamp(23px, 2.35vw, 34px);
    letter-spacing: -0.05em;
    font-weight: 560;
    color: var(--chart-spend);
  }
  .reading > b.volume {
    color: var(--chart-calls);
    font-size: clamp(19px, 1.85vw, 28px);
  }
  .reading b + span {
    margin-top: 16px;
  }
  .quick {
    border-top: 1px solid var(--color-border-soft);
    padding-top: 8px;
  }
  .quick > * {
    justify-content: space-between;
    font-size: 12px;
    min-height: 28px;
    width: 100%;
    padding: 0;
  }
  .quick span {
    color: var(--color-muted);
  }
  .quick b {
    font-weight: 500;
  }
  @container (max-width:740px) {
    .split {
      grid-template-columns: minmax(0, 1fr);
    }
    .figure {
      padding-right: 0;
    }
    aside {
      border: 0;
      border-top: 1px solid var(--color-border-soft);
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 0 18px;
    }
    header {
      grid-column: 1/-1;
    }
    .quick {
      border-top: 0;
    }
  }
</style>
