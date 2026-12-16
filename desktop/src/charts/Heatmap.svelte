<script lang="ts">
  import Contours from './Contours.svelte';
  import { ridgeY } from './landscape';
  import { count } from '../format';
  import type { CopyDeck } from '../types';
  let { matrix, copy, coach = false }: { matrix: number[][]; copy: CopyDeck; coach?: boolean } = $props();
  const labels = $derived(copy.export.calendar_weekdays as string[]);
  const t = $derived(copy.coach.timeline),
    d = $derived(copy.desktop);
  const values = $derived(matrix.flat());
  const max = $derived(Math.max(...values, 0));
  const peak = $derived(values.indexOf(max));
  let pinned = $state(-1);
  let hover = $state(-1);
  const selected = $derived(values[pinned] !== undefined ? pinned : peak);
  const current = $derived(hover >= 0 ? hover : selected);
  const day = $derived(Math.floor(current / 24));
  const hour = $derived(current % 24);
  const title = $derived(coach ? t.patterns_title : d.hour_heatmap);
  const ramp = $derived(
    coach
      ? [
          'var(--color-bar-empty)',
          ...[20, 35, 50, 65, 80, 100].map(
            (n) => `color-mix(in srgb,var(--color-primary) ${n}%,var(--color-neutral))`
          )
        ]
      : [
          'var(--color-bar-empty)',
          'color-mix(in srgb,var(--color-secondary) 26%,var(--color-neutral))',
          'color-mix(in srgb,var(--color-secondary) 60%,var(--color-neutral))',
          'var(--color-secondary)',
          'var(--trace-pink)',
          'var(--trace-coral)',
          'var(--trace-warm)'
        ]
  );
  function label(i: number) {
    return d.activity_slot
      .replace('{day}', labels[Math.floor(i / 24)] ?? '')
      .replace('{hour}', String(i % 24).padStart(2, '0') + ':00');
  }
  function move(e: KeyboardEvent, i: number) {
    const offset = ({ ArrowUp: -24, ArrowDown: 24, ArrowLeft: -1, ArrowRight: 1 } as Record<string, number>)[
      e.key
    ];
    if (!offset) return;
    e.preventDefault();
    const next = i + offset;
    if (values[next] === undefined) return;
    hover = -1;
    pinned = next;
    (e.currentTarget as HTMLElement).parentElement
      ?.querySelector<HTMLButtonElement>(`[data-cell="${next}"]`)
      ?.focus();
  }
</script>
<div class="analysis-head"><h2>{title}</h2>
  <div class="scale">{t.less}{#each ramp as color}<i style:background={color}></i>{/each}{t.more}</div>
</div>
{#if max}
  <div class="heat analysis-split">
    <div class="grid" role="group" aria-label={title}>
      <span></span>
      {#each matrix[0] as _,i}<span class:lit={hour===i}>{i}</span>{/each}
      {#each matrix as row,y}
        <span class:lit={day===y}>{labels[y]}</span>
        {#each row as v,x}
          {@const i=y*24+x}
          <button style:background={ramp[Math.ceil(Math.sqrt(v/max)*6)]}
            class:focused={i===current} aria-pressed={selected===i} tabindex={i===selected?0:-1}
            aria-label={label(i)+' · '+count(v)+' '+d.hour_tokens} data-cell={i}
            onpointerenter={()=>hover=i} onpointerleave={()=>hover=-1}
            onclick={()=>pinned=i} onkeydown={e=>move(e,i)}></button>
        {/each}
      {/each}
    </div>
    <aside class="analysis-detail">
      <h3>{label(current)}</h3>
      <span class="analysis-label">{d.hour_tokens}</span>
      <strong class="mono">{count(values[current])}</strong>
      <div class="analysis-plot strip" aria-hidden="true">
        <Contours values={matrix[day]} maximum={max}/>
        <span class="crosshair" style:left={(hour+.5)/24*100+'%'}></span>
        <span class="marker" style:--mark="var(--chart-spend)" style:left={(hour+.5)/24*100+'%'} style:top={ridgeY(values[current],max)+'%'}></span>
      </div>
      <button class="analysis-link" onclick={()=>pinned=peak}>{d.activity_peak} · {label(peak)}</button>
    </aside>
  </div>
{:else}
  <p class="analysis-placeholder">{copy.empty.no_data}</p>
{/if}
<style>
  .heat {
    grid-template-columns: minmax(0, 1fr) clamp(236px, 26%, 320px);
  }
  .grid {
    display: grid;
    grid-template-columns: 34px repeat(24, minmax(0, 1fr));
    gap: 3px;
    align-content: center;
    padding: 18px 22px 26px 0;
  }
  .grid span,
  .scale {
    font-size: 10px;
    color: var(--color-muted);
  }
  .grid span {
    text-align: center;
    align-self: center;
    line-height: 20px;
  }
  .grid span:nth-child(25n + 1) {
    text-align: left;
  }
  .grid span.lit {
    color: var(--color-primary);
    font-weight: 650;
  }
  .grid button {
    padding: 0;
    min-height: 0;
    width: 100%;
    height: clamp(19px, 2.1vw, 38px);
    border: none;
    border-radius: 1px;
  }
  .grid button.focused {
    outline: 1.5px solid var(--color-on-surface);
    outline-offset: 1px;
  }
  .scale {
    display: flex;
    gap: 3px;
    align-items: center;
  }
  .scale i {
    width: 12px;
    height: 12px;
  }
  .analysis-label {
    margin: 20px 0 5px;
  }
  strong {
    font-weight: 540;
    font-size: clamp(17px, 1.5vw, 22px);
    letter-spacing: -0.05em;
  }
  .strip {
    height: clamp(78px, 11vh, 150px);
    margin: 18px 0 12px;
  }
  .analysis-link {
    font-size: 11px;
  }
</style>
