<script lang="ts">
  import { ArrowRight } from '@lucide/svelte';
  import type { ComparisonGroup } from '../lib/flowData';
  import type { CopyDeck, GraphMetricId } from '../types';
  import { contributions, ribbons, waterfall } from '../lib/comparisonChart';
  import { seriesColor } from './colors';

  let { rows, metric, before, after, simulation, copy, name, value, signed, active, preview, open }: {
    rows: ComparisonGroup[]; metric: GraphMetricId; before: number; after: number;
    simulation: boolean; copy: CopyDeck;
    name: (i: number) => string; value: (n: number) => string; signed: (n: number) => string;
    active: number | null; preview: (i: number | null) => void; open: (i: number) => void;
  } = $props();

  const uid = $props.id();
  const d = $derived(copy.desktop);
  let width = $state(720);
  const limit = $derived(simulation ? 6 : Math.max(3, Math.min(10, Math.floor(width / 100) - 2)));
  const parts = $derived(contributions(rows, metric, limit, simulation));
  const fall = $derived(waterfall(before, after, parts));
  const flows = $derived(ribbons(before, after, parts));
  const label = (i: number) => i === -2 ? d.previous : i === -3 ? d.compare_current : i < 0 ? d.chart_others : name(i);
  const tone = (n: number) => n < 0 ? 'var(--color-tertiary)' : n > 0 ? 'var(--color-primary)' : 'var(--color-muted)';
  const chosen = $derived(active ?? parts[0]?.index);
  const current = $derived.by(() => {
    if (chosen === -1) return parts.at(-1);
    if (chosen == null || chosen < 0 || !rows[chosen]) return undefined;
    const row = rows[chosen];
    return { before: row.before[metric], after: row.after[metric], delta: row.delta };
  });
  const height = (n: number) => 100 * n / (fall.peak || 1) + '%';
  const color = (i: number) => i < 0 ? 'var(--color-muted-2)' : seriesColor(i);
</script>

<div class="plot" bind:clientWidth={width}>
  <div class="heading">
    <strong>{simulation ? d.chart_ribbons : d.chart_waterfall}</strong>
    {#if current && chosen != null}
      <span class="readout" title={label(chosen)}>
        <span>{label(chosen)}</span>
        <b class="mono" style:color={tone(current.delta)}>{signed(current.delta)}</b>
      </span>
    {/if}
  </div>
  {#if simulation}
    <div class="flow">
      <div class="key">
        {#each flows as band}
          {@const i = band.index}
          <button aria-disabled={i<0} class:highlight={chosen===i} style:--ink={color(i)}
            title={label(i)+' · '+value(band.before)+' → '+value(band.after)}
            onfocus={()=>preview(i)} onblur={()=>preview(null)}
            onpointerenter={()=>preview(i)} onpointerleave={()=>preview(null)}
            onclick={()=>{if(i>=0)open(i)}}>
            <i></i><span>{label(i)}</span>
            <b class="mono">{value(band.before)}</b>
          </button>
        {/each}
      </div>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label={d.chart_ribbons}>
        {#each flows as band,k}
          {@const i=band.index}
          {@const end=tone(band.delta)}
          <defs>
            <linearGradient id={uid+'-band-'+k}>
              <stop stop-color={color(i)} stop-opacity=".95"/>
              <stop offset=".58" stop-color={color(i)} stop-opacity=".42"/>
              <stop offset="1" stop-color={end} stop-opacity=".95"/>
            </linearGradient>
          </defs>
          <g class:dim={active!==null && chosen!==i && flows.some(f=>f.index===chosen)}>
            <path d={band.path} fill={'url(#'+uid+'-band-'+k+')'} role="button" tabindex="-1"
              aria-label={label(i)} aria-disabled={i<0}
              onpointerenter={()=>preview(i)} onpointerleave={()=>preview(null)}
              onclick={()=>{if(i>=0)open(i)}} onkeydown={e=>{if(i>=0 && e.key==='Enter')open(i)}}>
              <title>{label(i)} · {value(band.before)} → {value(band.after)}</title>
            </path>
            {#each Array.from({length:Math.floor(Math.max(band.y3-band.y1,band.y4-band.y2)/2)},(_,n)=>n+1) as n}
              {@const t=n/(Math.floor(Math.max(band.y3-band.y1,band.y4-band.y2)/2)+1)}
              {@const a=band.y1+(band.y3-band.y1)*t}
              {@const b=band.y2+(band.y4-band.y2)*t}
              <path d={'M0 '+a+' C44 '+a+' 56 '+b+' 100 '+b} fill="none" stroke="var(--color-surface)" opacity=".22"
                stroke-width=".85" vector-effect="non-scaling-stroke" pointer-events="none"/>
            {/each}
            <line x1="0" x2="0" y1={band.y1} y2={band.y3} stroke={color(i)}/>
            <line x1="100" x2="100" y1={band.y2} y2={band.y4} stroke={end}/>
          </g>
        {/each}
      </svg>
      <div class="estimate">
        <span>{d.sim_estimate}</span>
        <strong class="mono" title={value(after)}>{value(after)}</strong>
      </div>
    </div>
    <div class="flow-caption">
      {#if current && chosen != null}
        <span>{label(chosen)}</span>
        <b class="mono">{value(current.before)}</b>
        <ArrowRight size={14}/>
        <b class="mono">{value(current.after)}</b>
      {/if}
    </div>
  {:else}
    <div class="waterfall">
      {#each [0,25,50,75,100] as y}<div class="gridline" style:bottom={y+'%'}></div>{/each}
      {#each fall.steps as step}
        {@const i = step.index}
        {@const total = i < -1}
        {@const amount = total ? value(step.delta) : signed(step.delta)}
        {@const ink = i===-2 ? 'var(--color-secondary)' : i===-3 ? 'var(--color-cyan)' : tone(step.delta)}
        <button class="step" class:total class:highlight={i===chosen} style:--ink={ink}
          aria-disabled={i<0} title={label(i)+' · '+amount}
          onfocus={()=>preview(i)} onblur={()=>preview(null)}
          onpointerenter={()=>preview(i)} onpointerleave={()=>preview(null)}
          onclick={()=>{if(i>=0)open(i)}}>
          <span class="bar" style:bottom={height(Math.min(step.start,step.end))}
            style:height={height(Math.abs(step.end-step.start))}></span>
          <b class="mono" style:bottom={height(Math.max(step.start,step.end))}>{amount}</b>
          {#if i!==-3}<i style:bottom={height(step.end)}></i>{/if}
          <span class="name">{label(i)}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .plot { min-width:0; display:grid; grid-template-rows:24px 1fr auto; gap:12px; container-type:inline-size }
  .heading, .readout, .flow-caption { display:flex; align-items:center; gap:10px; min-width:0 }
  .heading { justify-content:space-between; gap:16px }
  .heading strong { flex:none; font-size:14px; font-weight:590; letter-spacing:-.02em }
  .readout, .flow-caption { font-size:12px; color:var(--color-muted) }
  b { font-weight:550 }
  .readout span, .flow-caption span, .key span, .key b, .estimate strong, .step b, .name {
    white-space:nowrap; overflow:hidden; text-overflow:ellipsis;
  }
  button { padding:0; border:0; background:none; border-radius:0; font-size:12px; min-width:0 }
  button:not([aria-disabled=true]), path:not([aria-disabled=true]) { cursor:pointer }
  .waterfall { display:flex; position:relative; margin:24px 0 22px; min-height:clamp(104px,16vh,250px) }
  .gridline { position:absolute; width:100%; height:1px; background:var(--chart-grid) }
  .step { flex:1; height:100%; position:relative; min-height:0 }
  .step:hover, .step:focus-visible { background:color-mix(in srgb,var(--ink) 6%,transparent) }
  .bar { position:absolute; left:15%; width:70%; min-height:2px; background:linear-gradient(170deg,var(--ink),color-mix(in srgb,var(--ink) 55%,transparent)); border-top:2px solid var(--ink) }
  .total .bar {
    background:repeating-linear-gradient(-55deg,transparent 0 4px,color-mix(in srgb,var(--ink) 14%,transparent) 4px 5px),
      linear-gradient(var(--ink),color-mix(in srgb,var(--ink) 12%,transparent));
  }
  .step b, .name { position:absolute; left:1%; width:98%; font-size:clamp(10px,1.32cqw,13px) }
  .step b { margin-bottom:6px; color:var(--ink) }
  .name { top:calc(100% + 8px); color:var(--color-muted) }
  .highlight .name, .total .name { color:var(--color-on-surface); font-weight:580 }
  .highlight .bar { background-color:var(--ink); box-shadow:0 0 18px color-mix(in srgb,var(--ink) 23%,transparent) }
  .step i { position:absolute; left:85%; width:30%; border-top:1px dashed var(--color-muted-2) }
  .flow { display:grid; grid-template-columns:minmax(146px,28%) 1fr minmax(98px,16%); gap:16px; align-items:center }
  .key { min-width:0; display:grid; gap:1px }
  .key button { gap:8px; padding:0 5px; height:clamp(26px,3vh,42px); min-height:0 }
  .key .highlight { background:color-mix(in srgb,var(--ink) 10%,transparent) }
  .key span { text-align:left; flex:1 }
  .key b { max-width:50%; font-size:11px; color:var(--ink) }
  .key i { background:var(--ink); width:3px; height:13px }
  .flow svg { width:100%; height:clamp(144px,19vh,272px); min-width:0; overflow:visible }
  .flow g { transition:opacity var(--motion-base) }
  .dim { opacity:.3 }
  line { vector-effect:non-scaling-stroke; stroke-width:5px; pointer-events:none }
  .estimate { display:grid; color:var(--color-muted); font-size:11px; gap:4px; min-width:0 }
  .estimate strong { font-size:clamp(14px,2cqw,24px); letter-spacing:-.04em; color:var(--color-on-surface); font-weight:560 }
  .flow-caption { justify-content:center; min-height:18px }
  .flow-caption b { color:var(--color-on-surface) }
  @container (max-width:650px) {
    .flow { grid-template-columns:minmax(110px,34%) 1fr; gap:10px }
    .estimate, .key b { display:none }
    .heading strong { font-size:12px }
    .readout { font-size:11px }
    .name { font-size:10px }
  }
  @media (prefers-reduced-motion:no-preference) {
    .bar { transform-origin:bottom; animation:rise var(--motion-slow) var(--ease-decel) }
    .flow svg { animation:enter var(--motion-slow) var(--ease-decel) }
    @keyframes rise { from { transform:scaleY(.04); opacity:.3 } }
    @keyframes enter { from { clip-path:inset(0 100% 0 0) } to { clip-path:inset(0 -6px) } }
  }
</style>
