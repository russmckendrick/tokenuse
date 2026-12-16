<script lang="ts">
  import Contours from '../charts/Contours.svelte';
  import { ridgeY } from '../charts/landscape';
  import { gradeTone, type CoachTone } from '../lib/coachTone';
  import { ticks, chartDate } from '../lib/chartMath';
  import PlotCursor from '../charts/PlotCursor.svelte';

  let {
    values,
    dates,
    ariaLabel,
    detail,
    toneFor = gradeTone
  }: {
    values: number[];
    dates: string[];
    ariaLabel: string;
    detail?: (index: number) => string;
    toneFor?: (score: number) => CoachTone;
  } = $props();
  const colors = { good: 'var(--color-tertiary)', warn: 'var(--color-warning)', bad: 'var(--color-error)' };
  let pinned = $state(-1),
    hover = $state<number | null>(null),
    width = $state(320);
  const selected = $derived(values[pinned] === undefined ? values.length - 1 : pinned);
  const active = $derived(hover !== null && values[hover] !== undefined ? hover : selected);
  const grade = $derived(toneFor(values[values.length - 1]));
  const tone = $derived(colors[grade]);
  const x = (i: number) => ((i + 0.5) / values.length) * 100;
  const y = (v: number) => ridgeY(v, 100);
  const date = (i: number, short = false) =>
    dates[i] ? chartDate(dates[i], short) : String(i + 1) + ' / ' + values.length;
  const describe = (i: number) => date(i) + ' · ' + (detail?.(i) ?? values[i] + '/100');
</script>

{#if values.length}
  <div class="readout"><span>{ariaLabel}</span><strong class="mono">{date(active)} · {values[active]}/100</strong></div>
  <div class="analysis-plot" bind:clientWidth={width} style:--mark={tone}>
    <Contours {values} maximum={100} ramp={grade==='good'?'flow':grade==='bad'?'orchid':'pulse'}/>
    <span class="crosshair" style:left={x(active)+'%'}></span>
    <span class="marker" style:left={x(active)+'%'} style:top={y(values[active])+'%'}></span>
    <PlotCursor length={values.length} {selected} label={ariaLabel} {describe}
      select={i=>pinned=i} preview={i=>hover=i} />
  </div>
  {#if values.length>1 && dates.length}
    <div class="analysis-axis">{#each ticks(values.length,width) as i}
      <span style:left={x(i)+'%'}>{date(i,true)}</span>
    {/each}</div>
  {/if}
  {#if detail}<p>{detail(active)}</p>{/if}
{/if}

<style>
  .readout {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    color: var(--color-muted);
    font-size: 11px;
    margin: 12px 0 6px;
  }
  strong {
    color: var(--color-on-surface);
    font-size: 12px;
    font-weight: 550;
  }
  .analysis-plot {
    height: clamp(126px, 16vh, 196px);
  }
  p {
    font-size: 12px;
    color: var(--color-muted);
    margin: 10px 0 0;
  }
</style>
