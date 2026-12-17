<script lang="ts">
  import { arc, hierarchy, pie, treemap, type PieArcDatum } from 'd3';
  import { count } from '../format';
  import { percent } from '../lib/flowData';
  import { leaves, type RankItem } from '../lib/rankData';
  import type { CopyDeck } from '../types';

  let { items, total, rings, copy, focus, color, preview, choose }: {
    items: RankItem[]; total: number; rings: boolean; copy: CopyDeck; focus: number;
    color: (i: number) => string;
    preview: (i: number | null) => void;
    choose: (i: number) => void;
  } = $props();

  const d = $derived(copy.desktop);
  const uid = $props.id();
  let width = $state(0), height = $state(0);
  const parts = $derived(leaves(items));
  const other = $derived({ label: d.chart_rest, calls: parts.find(p=>p.index===-1)?.calls ?? 0 });
  const selected = $derived(items[focus] ?? other);
  const cells = $derived.by(() => {
    if (rings || !parts.length || !width || !height) return [];
    type Node = { index: number; calls: number; children?: Node[] };
    const root = hierarchy<Node>({ index: -1, calls: 0, children: parts }).sum(node => node.calls);
    return treemap<typeof root.data>().size([width,height]).paddingInner(4).round(true)(root).leaves();
  });
  const spend = $derived(items.reduce((n,r)=>n+(r.spend??0),0));
  const tracks = $derived.by(() => {
    if (!rings) return [];
    return [true,false].map(outer => ({
      parts: pie<RankItem>().sort(null).value(r=>outer?r.calls:r.spend??0)(items).filter(p=>p.value>0),
      arc: arc<PieArcDatum<RankItem>>().innerRadius(outer?142:103).outerRadius(outer?174:135).cornerRadius(2).padAngle(.012)
    }));
  });
</script>

{#if rings}
  <div class="rings">
    <div class="dial">
      <svg viewBox="-196 -196 392 392" role="img" aria-label={d.chart_share+' · '+d.spend_share}>
        <defs>
          <radialGradient id={uid} gradientUnits="userSpaceOnUse" cx="0" cy="0" r="174">
            {#each [103,109,115,121,127,133,142,148,154,160,166,172] as r}
              <stop offset={r/174} stop-color="var(--color-surface)" stop-opacity=".48"/>
              <stop offset={(r+2)/174} stop-color="var(--color-surface)" stop-opacity=".02"/>
            {/each}
          </radialGradient>
        </defs>
        <g fill="none" transform="rotate(-90)" stroke="var(--color-muted-2)">
          <circle r="185" stroke-width="5" stroke-dasharray=".09 .91" pathLength="100" opacity=".7"/>
          <circle r="187" stroke-width="10" stroke-dasharray=".14 9.86" pathLength="100"/>
        </g>
        {#each tracks as track,k}
          <circle r={k?119:158} stroke="var(--color-bar-empty)" stroke-width="32" fill="none"/>
          {#each track.parts as part}
            {@const i = part.index}
            <g class:chosen={i===focus}>
              <path d={track.arc(part)??''} fill={color(i)} role="button" tabindex="-1"
                aria-label={part.data.label} onpointerenter={()=>preview(i)} onpointerleave={()=>preview(null)}
                onclick={()=>choose(i)} onkeydown={e=>{if(e.key==='Enter')choose(i)}}>
                <title>{part.data.label} · {count(part.data.calls)} · {part.data.cost}</title>
              </path>
              <path d={track.arc(part)??''} fill={'url(#'+uid+')'} pointer-events="none"/>
            </g>
          {/each}
        {/each}
      </svg>
      <div class="centre" style:--ink={color(focus)}>
        <strong>{selected.label}</strong>
        <b class="mono">{percent(selected.calls,total)}</b>
        <small>{d.chart_share}</small>
        {#if spend}
          <b class="mono">{percent(items[focus]?.spend??0,spend)}</b>
          <small>{d.spend_share}</small>
        {/if}
      </div>
    </div>
    <div class="legend"><span><i></i>{d.chart_outer} · {d.chart_share}</span><span><i></i>{d.chart_inner} · {d.spend_share}</span></div>
  </div>
{:else}
  <div class="map" bind:clientWidth={width} bind:clientHeight={height}>
    {#each cells as cell}
      {@const i = cell.data.index}
      {@const item:RankItem = items[i]??other}
      {@const w=cell.x1-cell.x0}
      {@const h=cell.y1-cell.y0}
      {@const title=[item.label,item.detail,count(item.calls),percent(item.calls,total),item.cost].filter(Boolean).join(' · ')}
      {#if w>0 && h>0}
        <button class:chosen={i===focus} class:tail={i<0||item.remainder} style:--ink={color(i)}
          style:left={cell.x0+'px'} style:top={cell.y0+'px'} style:width={w+'px'} style:height={h+'px'}
          title={title} aria-label={title} aria-pressed={i===focus}
          onpointerenter={()=>preview(i)} onpointerleave={()=>preview(null)}
          onfocus={()=>preview(i)} onblur={()=>preview(null)} onclick={()=>choose(i)}>
          {#if w>42 && h>22}
            <span class="tile">
              <strong>{item.label}</strong>
              {#if w>100 && h>105 && item.detail}<small>{item.detail}</small>{/if}
              {#if w>60 && h>54}<b class="mono">{percent(item.calls,total)}</b>{/if}
              {#if w>88 && h>140 && item.cost}<small class="mono">{item.cost}</small>{/if}
            </span>
          {/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .map, .rings { height:100%; min-height:0; min-width:0; position:relative }
  .map button {
    min-height:0; min-width:0; position:absolute; padding:0; overflow:hidden; border:0; border-radius:0;
    background:linear-gradient(145deg,color-mix(in srgb,var(--ink) 39%,var(--color-surface)),color-mix(in srgb,var(--ink) 10%,var(--color-surface)));
    box-shadow:inset 0 2px var(--ink);
    container-type:size;
  }
  .map .tail::before { content:''; position:absolute; inset:0; background:repeating-linear-gradient(-50deg,transparent 0 5px,color-mix(in srgb,var(--ink) 9%,transparent) 5px 6px) }
  .map .chosen { background:linear-gradient(145deg,var(--ink),color-mix(in srgb,var(--ink) 84%,var(--color-surface))); color:var(--color-button-text) }
  .map .chosen .mono, .map .chosen small { color:inherit }
  .map button:focus-visible { outline-color:var(--color-on-surface); outline-offset:-4px }
  .tile { width:100%; display:grid; padding-inline:clamp(4px,6cqw,22px); text-align:left; gap:clamp(1px,2cqh,8px) }
  .tile > * { overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
  .tile strong { font-weight:580; font-size:clamp(11px,min(11cqh,9cqw),22px); letter-spacing:-.025em }
  .tile b { font-size:clamp(12px,min(15cqh,12cqw),34px); color:var(--ink); letter-spacing:-.04em; font-weight:560 }
  .tile small { font-size:12px; color:var(--color-on-surface) }
  .rings { display:grid; justify-items:center; grid-template-rows:minmax(0,1fr) auto; gap:12px; container-type:size }
  .dial { width:min(100cqw,100cqh - 34px); aspect-ratio:1; position:relative; align-self:center; container-type:inline-size }
  svg { width:100%; height:100%; display:block }
  g { transition:opacity var(--motion-base),transform var(--motion-base) }
  g:not(.chosen):has(path) { opacity:.72 }
  g.chosen { transform:scale(1.025) }
  path { cursor:pointer }
  .centre { position:absolute; inset:27%; display:grid; align-content:center; justify-items:center; text-align:center; pointer-events:none; line-height:1.25 }
  .centre strong { font-size:clamp(11px,4.5cqw,22px); font-weight:580; max-width:100%; overflow:hidden; white-space:nowrap; text-overflow:ellipsis }
  .centre b { color:var(--ink); font-size:clamp(14px,6.3cqw,32px); font-weight:550; margin-top:2cqw; letter-spacing:-.05em }
  .centre small, .legend { color:var(--color-muted); font-size:clamp(10px,3cqw,13px) }
  .legend, .legend span { display:flex; align-items:center; gap:6px }
  .legend { gap:16px; font-size:11px }
  i { width:12px; height:12px; border-radius:50%; border:2px solid var(--color-primary) }
  .legend span+span i { border-color:var(--color-border); background:var(--color-primary); box-shadow:inset 0 0 0 1px var(--color-surface) }
  @media (prefers-reduced-motion:no-preference) {
    .map, .rings { animation:arrive var(--motion-slow) var(--ease-decel) }
    @keyframes arrive { from { opacity:0; transform:translateY(5px) } }
  }
</style>
