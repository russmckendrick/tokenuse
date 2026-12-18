<script lang="ts">
  import { curveMonotoneX, line } from 'd3';
  import { ticks } from '../lib/chartMath';
  import { ridgeY } from './landscape';
  import PlotCursor from './PlotCursor.svelte';
  import type { ActivityMetric, CopyDeck } from '../types';

  let { hours, copy }: { hours: ActivityMetric[]; copy: CopyDeck } = $props();
  const id = $props.id();
  const d = $derived(copy.desktop);
  let calls = $state(false);
  let width = $state(380);
  let pin = $state('');
  let hover = $state<number | null>(null);
  const pinned = $derived(hours.findIndex(hour => hour.label === pin));
  const selected = $derived(pinned < 0 ? hours.length - 1 : pinned);
  const index = $derived(hover !== null && hours[hover] ? hover : selected);
  const values = $derived(hours.map(h => calls ? h.calls : h.cost_usd ?? h.value));
  const hasActivity = $derived(hours.some(h => h.calls || h.cost_usd || h.value));
  const peak = $derived(Math.max(0, ...values));
  const x = (i: number) => 100 * (i + .5) / hours.length;
  const ridge = $derived.by(() => {
    if (!peak) return '';
    const curve = line<number>()
      .x((_, i) => Math.max(0, Math.min(100, x(i - 1))))
      .y(value => ridgeY(value, peak))
      .curve(curveMonotoneX);
    return curve([values[0], ...values, values[values.length-1]]) ?? '';
  });

  function describe(i: number) {
    const h = hours[i];
    return (h.calls === 1 ? d.quick_hour_one : d.quick_hour)
      .replace('{time}', h.label).replace('{calls}', h.calls.toLocaleString()).replace('{cost}', () => h.cost);
  }
</script>

<section class:calls bind:clientWidth={width}>
  <div class="readout">
    <div class="analysis-switch" role="group" aria-label={d.hourly_activity}>
      <button aria-pressed={!calls} onclick={() => calls = false}>{copy.metrics.cost}</button>
      <button aria-pressed={calls} onclick={() => calls = true}>{copy.metrics.calls}</button>
    </div>
    {#if hasActivity}<span class="mono">{describe(index)}</span>{/if}
  </div>
  {#if hasActivity}
    <div class="plot" style:--x={x(index)+'%'}>
      <svg viewBox="0 0 100 100" width="100%" height="100%" preserveAspectRatio="none" aria-hidden="true">
        <defs>
          <linearGradient id={id+'-fill'} x1="0" y1="0" x2="0" y2="1">
            <stop stop-color="var(--hot)" stop-opacity=".95"/>
            <stop offset=".35" stop-color="var(--mid)" stop-opacity=".72"/>
            <stop offset=".76" stop-color="var(--base)" stop-opacity=".42"/>
            <stop offset="1" stop-color="var(--base)" stop-opacity="0"/>
          </linearGradient>
          <path id={id+'-ridge'} d={ridge} vector-effect="non-scaling-stroke"/>
        </defs>
        {#each ticks(hours.length, width, 68) as i}
          <path d={'M'+x(i)+' 5 V96'} stroke="var(--chart-grid)" stroke-dasharray="2 4" vector-effect="non-scaling-stroke"/>
        {/each}
        {#if ridge}
          <path d={ridge+' V96 H0 Z'} fill={'url(#'+id+'-fill)'}/>
          {#each Array.from({length:24}, (_, i) => (i+1)/25) as f}
            <use href={'#'+id+'-ridge'} transform={'translate(0 '+96*(1-f)+') scale(1 '+f+')'}
              fill="none" stroke="var(--color-surface)" opacity={.22+.24*f} stroke-width=".85"/>
          {/each}
          <use href={'#'+id+'-ridge'} fill="none" stroke="var(--hot)" stroke-width="1.5"/>
        {/if}
      </svg>
      {#if peak}<i style:top={ridgeY(values[index],peak)+'%'}></i>{/if}
      <PlotCursor length={hours.length} {selected} {describe} label={calls ? d.hourly_calls : d.hourly_activity}
        preview={i=>hover=i} select={i=>pin=hours[i].label}/>
    </div>
    <div class="axis mono">
      {#each ticks(hours.length,width,68) as i}
        <span style:left={x(i)+'%'}>{hours[i].label}</span>
      {/each}
    </div>
  {:else}
    <p>{d.quick_idle}</p>
  {/if}
</section>

<style>
  section { --hot:var(--color-primary); --mid:var(--color-magenta); --base:var(--color-secondary); min-width:0 }
  .calls { --hot:var(--color-cyan); --mid:var(--color-secondary); --base:var(--color-magenta) }
  .readout { display:flex; flex-wrap:wrap; justify-content:space-between; align-items:center; gap:6px }
  .readout span { font-size:12px; color:var(--hot) }
  .analysis-switch button { padding:4px 9px }
  .analysis-switch button[aria-pressed=true] { color:var(--hot) }
  .plot { position:relative; height:var(--plot-height); margin-top:6px }
  .plot::after { content:''; position:absolute; left:var(--x); top:0; bottom:4%; border-left:1px dashed var(--color-muted-2); pointer-events:none }
  .plot i { position:absolute; z-index:1; left:var(--x); transform:translate(-50%,-50%); border:2px solid var(--hot); background:var(--color-surface); width:10px; height:10px; border-radius:50%; box-shadow:0 0 0 5px color-mix(in srgb,var(--hot) 22%,transparent) }
  .axis { height:16px; position:relative; color:var(--color-muted); font-size:10px }
  .axis span { position:absolute; transform:translateX(-50%); white-space:nowrap }
  .axis span:first-child { left:0 !important; transform:none }
  .axis span:last-child { left:auto !important; right:0; transform:none }
  p { color:var(--color-muted); font-size:12px }
</style>
