<script lang="ts">
  import { curveMonotoneX, line } from 'd3';

  // Many small charts share a grid. Use one path per series, with no
  // per-cell observers or canvas redraws when pointer focus changes.
  let { values }: { values: number[] } = $props();
  const path = $derived.by(() => {
    const peak = Math.max(0, ...values);
    if (!peak) return '';
    const curve = line<number>()
      .x((_, i) => Math.max(0, Math.min(100, ((i - 0.5) * 100) / values.length)))
      .y((value) => 20 - (18 * value) / peak)
      .curve(curveMonotoneX);
    return curve([values[0], ...values, values[values.length - 1]]);
  });
</script>

{#if path}
  <svg viewBox="0 0 100 20" preserveAspectRatio="none" aria-hidden="true">
    <path d={path+' V20 H0 Z'} fill="currentColor" opacity=".15"/>
    {#each [1,.77,.54,.31,.08] as fraction}
      <path d={path} transform={`translate(0 ${20*(1-fraction)}) scale(1 ${fraction})`}
        fill="none" stroke="currentColor" opacity={fraction} vector-effect="non-scaling-stroke"
        stroke-width={fraction===1?1.35:.8}/>
    {/each}
  </svg>
{/if}

<style>
  svg {
    display: block;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
</style>
