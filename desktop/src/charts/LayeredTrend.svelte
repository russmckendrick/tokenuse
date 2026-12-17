<script lang="ts">
  import { area, curveBumpX, line } from 'd3';
  import type { TrendSeries } from '../lib/trendLayers';
  import { seriesColor } from './colors';
  import { ridgeY } from './landscape';

  let { layers, peak, highlight }: { layers: TrendSeries[]; peak: number; highlight: number } = $props();
  const uid = $props.id();
  const bands = $derived.by(() => {
    const sums = layers[0].history.map(()=>0);
    const x = (_:number,i:number) => Math.min(100, Math.max(0,(i-.5)*100/sums.length));
    const extend = (values:number[]) => [values[0], ...values, values[values.length-1]];
    const y = (value:number) => ridgeY(value,peak);
    return layers.map((layer,i)=>{
      const lower = extend(sums);
      layer.history.forEach((n,k)=>sums[k]+=n);
      const top = extend(sums);
      // Identical x control points keep adjacent bands touching and prevent
      // negative widths even when a contribution disappears between peaks.
      const fill = area<number>().x(x).y0((_,k)=>y(lower[k])).y1(y).curve(curveBumpX)(top);
      const edge = line<number>().x(x).y(y).curve(curveBumpX)(top);
      return {fill, edge, ink:layer.ink??seriesColor(i)};
    });
  });
</script>

<svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
  {#each [9,38,67,96] as y}
    <line x1="0" x2="100" y1={y} y2={y} class="guide"/>
  {/each}
  {#each bands as band,i}
    <defs>
      <linearGradient id={uid+'-'+i} x1="0" y1="0" x2="0" y2="1">
        <stop stop-color={band.ink} stop-opacity=".98"/>
        <stop offset="1" stop-color={band.ink} stop-opacity=".36"/>
      </linearGradient>
    </defs>
    <g class:quiet={highlight>=0 && highlight!==i}>
      <path d={band.fill??''} fill={'url(#'+uid+'-'+i+')'}/>
      <path d={band.edge??''} stroke={band.ink} stroke-width="1.3" vector-effect="non-scaling-stroke" fill="none"/>
    </g>
  {/each}
</svg>

<style>
  svg { position:absolute; inset:0; pointer-events:none }
  .quiet { opacity:.24 }
  @media (prefers-reduced-motion:no-preference) {
    g { transition:opacity var(--motion-base) }
    svg { animation:draw var(--motion-slow) var(--ease-decel); transform-origin:bottom }
    @keyframes draw { from { transform:scaleY(.45); opacity:0 } }
  }
</style>
