<script lang="ts">
  import { ChevronDown, ChevronLeft, ChevronRight, Layers } from '@lucide/svelte';
  import { bands, fmt, names, percent, view, type Band } from '../lib/flow.svelte';
  import EntityMark from '../components/EntityMark.svelte';
  import type { CopyDeck, Flow, GraphNodeKind as Kind } from '../types';
  let {
    f,
    copy,
    total,
    amount,
    choose,
    pick
  }: {
    f: Flow;
    copy: CopyDeck;
    total: number;
    amount: number;
    choose: (index: number) => void;
    pick: () => void;
  } = $props();
  const d = $derived(copy.desktop);
  const metric = $derived(view.metric);
  const selected = $derived(view.chosen.find((i) => f.entities[i].kind === view.focus));
  const centers = $derived(bands(f, view.focus, metric));
  const position = $derived(centers.findIndex((b) => b.index === selected));
  const center = $derived(selected !== undefined ? f.entities[selected] : null);
  const share = $derived(total ? Math.min(1, amount / total) : 0);
  $effect(() => {
    // A new dimension, selection or metric changes both lists and their order.
    void [view.focus, view.left, view.right, metric, view.chosen];
    offsets = [0, 0];
    hover = -1;
  });
  const sideKinds = $derived([view.left, view.right]);
  let offsets = $state([0, 0]);
  let hover = $state(-1);
  let width = $state(0);
  const radius = $derived(Math.max(103, Math.min(144, width * 0.133)));
  const sideWidth = $derived(Math.min(232, Math.max(158, width * 0.207)));
  const max = 5;
  const height = 412;
  const sides = $derived(
    sideKinds.map((kind, side) => {
      const active = view.chosen.filter((i) => f.entities[i].kind !== kind);
      const list = bands(f, kind, metric, active);
      const index = view.chosen.find((i) => f.entities[i].kind === kind);
      const selectedAt = list.findIndex((g) => g.index === index);
      const start =
        selectedAt >= 0
          ? Math.floor(selectedAt / max) * max
          : Math.min(offsets[side], Math.max(0, Math.floor((list.length - 1) / max) * max));
      const shown = list.slice(start, start + max);
      const scale = Math.max(1e-8, ...list.map((g) => g.stats[metric]));
      const sum = list.reduce((n, g) => n + g.stats[metric], 0);
      const yStep = Math.min(80, height / shown.length);
      let slot = 0;
      const weight = shown.reduce((n, g) => n + Math.sqrt(g.stats[metric] / scale), 0);
      const arms = shown.map((g, i) => {
        const n = g.stats[metric];
        const thickness = Math.sqrt(n / scale);
        const pack = thickness * Math.min(53, (radius * 1.32) / Math.max(1, weight));
        const y = height / 2 + (i - (shown.length - 1) / 2) * yStep;
        const end = height / 2 - Math.min(weight * 53, radius * 1.32) / 2 + slot + pack / 2;
        slot += pack;
        const x = sideWidth + 6,
          to = width / 2 - radius * 0.7,
          dx = to - x;
        // Converge the strands to the node by each label. Even a single
        // perfectly horizontal connection has a visible start and direction.
        const path = (shift: number) =>
          `M ${x} ${y + shift * 0.14} C ${x + dx * 0.43} ${y + shift * 0.17}, ${to - dx * 0.5} ${end + shift} ${to} ${end + shift}`;
        const strong = index === g.index;
        return { g, y, path, n, pack, strong, subtle: index !== undefined && !strong };
      });
      return { list, arms, start, sum, index };
    })
  );
  function cycle(step: number) {
    if (!centers.length) return;
    const from = position < 0 && step < 0 ? 0 : position;
    view.chosen = [centers[(from + step + centers.length) % centers.length].index];
    offsets = [0, 0];
  }
  const hovered = $derived(
    sides
      .flatMap((s, side) => s.arms.map((arm) => ({ arm, side, sum: s.sum })))
      .find((h) => h.arm.g.index === hover)
  );
  const links = $derived.by(() => {
    const ids = new Set<number>();
    if (hovered) for (const row of hovered.arm.g.rows) for (const id of row.ids) ids.add(id);
    return ids;
  });
  function related(g: Band, index: number) {
    return !hovered || g.index === index || (f.entities[index].kind !== g.entity.kind && links.has(g.index));
  }
</script>
<div class="fan" bind:clientWidth={width} style:height={height+'px'} style:--r={radius+'px'}>
  <svg class="wings" width={width} {height} aria-hidden="true">
    <defs>
      {#each ['warm','cool'] as tone,side}
        <linearGradient id={'flow-'+side} gradientUnits="userSpaceOnUse" x1={sideWidth} x2={width/2-radius*.70} y1="0" y2="0">
          <stop offset="0" stop-color={'var(--trace-'+tone+')'}/>
          <stop offset="1" stop-color={side?'var(--trace-pink)':'var(--trace-coral)'}/>
        </linearGradient>
      {/each}
    </defs>
    {#each sides as {arms},side}
      <g transform={side?`translate(${width} 0) scale(-1 1)`:''} fill="none" stroke={`url(#flow-${side})`}>
        {#each arms as arm}
          {#if arm.n>0}
            {@const threads=Math.max(2,Math.floor(arm.pack*.74))}
            <g opacity={hovered ? (related(arm.g,hover)?1:.10) : (arm.subtle?.16:1)}>
              {#if hover===arm.g.index}
                <path d={arm.path(0)} stroke-width={Math.max(6,arm.pack*.78)} opacity=".16" stroke-linecap="round"/>
              {/if}
              <path d={arm.path(0)} stroke-width="9" opacity=".09" stroke-linecap="round"/>
              {#each Array(threads+1) as _,i}
                <path d={arm.path((i/threads-.5)*arm.pack)} opacity={i===0||i===threads?.9:.39+Math.cos(i*8)*.2}
                  stroke-width={i===0||i===threads?1.05:.72}/>
              {/each}
              <circle cx={sideWidth+6} cy={arm.y} r={arm.strong?7:5} fill="var(--color-surface)" stroke-width="1.8"/>
              <circle cx={sideWidth+6} cy={arm.y} r={arm.strong?3.5:2} fill={`url(#flow-${side})`} stroke="none"/>
              <path d={arm.path(0)} class="drift" stroke-width="1.6" stroke-dasharray="9 55" opacity=".94"/>
            </g>
          {:else}
            <g opacity={arm.subtle || !related(arm.g,hover) ? .16 : .64}>
              <path d={arm.path(0)} stroke-width="1" stroke-dasharray="3 5"/>
              <circle cx={sideWidth+6} cy={arm.y} r={arm.strong?7:4} fill="var(--color-surface)" stroke-width="1.5"/>
            </g>
          {/if}
        {/each}
      </g>
    {/each}
  </svg>
  {#each sides as {arms,list,start,sum,index:fixed},side}
    <div class="branch" class:right={side===1} style:width={sideWidth+'px'}>
      {#each arms as arm}
        {@const {index,entity}=arm.g}
        <button class="arm" class:subtle={arm.subtle || !related(arm.g,hover)}
          aria-pressed={arm.strong} title={entity.label+' · '+fmt(f,arm.n,metric)}
          style:top={arm.y+'px'} onclick={()=>choose(index)} onmouseenter={()=>hover=index} onmouseleave={()=>hover=-1}
          onfocus={()=>hover=index} onblur={()=>hover=-1}>
          <EntityMark {entity} size={20}/>
          <span>{entity.label}
            <small><b class="mono">{fmt(f,arm.n,metric,hover!==index)}</b> {percent(arm.n,sum)}</small>
          </span>
        </button>
      {:else}
        <p>{copy.empty.no_data}</p>
      {/each}
      {#if list.length>max && fixed===undefined}
        <div class="pager">
          <button disabled={start===0} title={d.previous+' · '+names(copy)[sideKinds[side]]} onclick={()=>offsets[side]=start-max}><ChevronLeft size={14}/></button>
          {start+1}–{Math.min(list.length,start+max)} / {list.length}
          <button disabled={start+max>=list.length} title={d.next+' · '+names(copy)[sideKinds[side]]} onclick={()=>offsets[side]=start+max}><ChevronRight size={14}/></button>
        </div>
      {/if}
    </div>
  {/each}
  <div class="dial">
    <svg class="ring" viewBox="0 0 300 300" aria-hidden="true">
      <defs>
        <linearGradient id="share" x1="0" y1="0" x2="1" y2="1">
          <stop stop-color="var(--trace-warm)"/><stop offset=".48" stop-color="var(--trace-coral)"/>
          <stop offset="1" stop-color="var(--trace-cool)"/>
        </linearGradient>
      </defs>
      <g fill="none" stroke="var(--color-on-surface)">
        {#each [147,158,171,185,199] as r}
          <circle cx="150" cy="150" {r} stroke-opacity=".064" stroke-width=".7"/>
        {/each}
        <circle cx="150" cy="150" r="140" stroke-width="7" pathLength="180" stroke-dasharray=".16 .84" stroke-opacity=".38"/>
        {#if hovered && hovered.sum>0 && hovered.arm.n>0}
          <circle cx="150" cy="150" r="119" stroke-width="3" stroke-linecap="round" stroke={hovered.side?'var(--trace-cool)':'var(--trace-warm)'} transform="rotate(-90 150 150)" pathLength="100" stroke-dasharray={hovered.arm.n/hovered.sum*100+' 100'}/>
        {/if}
        <circle cx="150" cy="150" r="129" stroke-width="2.5" stroke-opacity=".10"/>
        <circle cx="150" cy="150" r="129" stroke-width="4" stroke-linecap="round" stroke="url(#share)" transform="rotate(-90 150 150)" pathLength="100" stroke-dasharray={`${share*100} 100`}/>
      </g>
    </svg>
    <button class="focus" title={center?.label ?? d.focus} onclick={pick}>
      {#if center}<EntityMark entity={center}/>{:else}<Layers size={15}/>{/if}
      <span>{center?.label ?? (view.chosen.length ? d.filtered : d.scope)}</span><ChevronDown size={13}/>
    </button>
    <strong class="mono" title={fmt(f,amount,metric)} style:font-size={Math.min(radius*.25,radius*2.5/fmt(f,amount,metric,true).length)+'px'}>
      {fmt(f,amount,metric,true)}
    </strong>
    <small>{percent(amount,total)} {d.of} {fmt(f,total,metric,true)}</small>
  </div>
  <div class="cycle">
    <button title={d.previous+' · '+copy.graph[`kind_${view.focus}`]} onclick={()=>cycle(-1)} disabled={!centers.length}><ChevronLeft size={15}/></button>
    <button onclick={pick}>
      {#if position>=0}{copy.graph[`kind_${view.focus}`]} {position+1} / {centers.length}
      {:else}{names(copy)[view.focus]} ({centers.length}){/if}
    </button>
    <button title={d.next+' · '+copy.graph[`kind_${view.focus}`]} onclick={()=>cycle(1)} disabled={!centers.length}><ChevronRight size={15}/></button>
  </div>
</div>
<style>
  .fan {
    position: relative;
    isolation: isolate;
    margin: 9px 0 26px;
  }
  .wings {
    position: absolute;
    inset: 0;
    overflow: visible;
  }
  .branch {
    position: absolute;
    inset: 0 auto 0 0;
    display: grid;
    align-items: center;
  }
  .right {
    left: auto;
    right: 0;
  }
  button {
    border: 0;
    background: none;
    padding: 4px 5px;
    min-height: 24px;
  }
  .arm {
    position: absolute;
    width: 100%;
    transform: translateY(-50%);
    text-align: right;
    justify-content: flex-end;
    gap: 10px;
    font-weight: 550;
    padding: 10px 12px 10px 0;
  }
  .right .arm {
    flex-direction: row-reverse;
    text-align: left;
    padding: 10px 0 10px 12px;
  }
  .arm:focus-visible,
  .arm:hover,
  .arm[aria-pressed='true'] {
    color: var(--color-primary);
    background: var(--color-neutral-hover);
    opacity: 1;
  }
  .right .arm:focus-visible,
  .right .arm:hover,
  .right .arm[aria-pressed='true'] {
    color: var(--trace-cool);
  }
  .arm span,
  .focus span {
    min-width: 0;
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow: hidden;
  }
  small {
    display: block;
    color: var(--color-muted-2);
    font-size: 11px;
    font-weight: 440;
    margin-top: 5px;
  }
  b {
    color: var(--color-muted);
    margin-right: 6px;
    font-weight: 500;
  }
  .subtle {
    opacity: 0.44;
  }
  .dial {
    position: absolute;
    left: 50%;
    top: 50%;
    width: calc(2 * var(--r));
    aspect-ratio: 1;
    transform: translate(-50%, -50%);
    background: radial-gradient(circle at 50% 34%, var(--color-neutral-hover), var(--color-surface) 80%);
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-direction: column;
    gap: 6px;
  }
  .dial:before {
    content: '';
    pointer-events: none;
    position: absolute;
    inset: -55%;
    z-index: -1;
    background:
      radial-gradient(
        circle at 30% 50%,
        color-mix(in srgb, var(--trace-warm) 12%, transparent),
        transparent 48%
      ),
      radial-gradient(
        circle at 70% 50%,
        color-mix(in srgb, var(--trace-cool) 13%, transparent),
        transparent 50%
      );
    mask: radial-gradient(circle, transparent 33%, black 34%, transparent 69%);
  }
  .ring {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    overflow: visible;
  }
  .focus {
    font-size: 13px;
    max-width: 76%;
    font-weight: 550;
    z-index: 1;
  }
  strong {
    font-weight: 550;
    letter-spacing: -0.065em;
  }
  .cycle,
  .pager {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--color-muted);
    font-size: 11px;
    white-space: nowrap;
  }
  .cycle {
    top: calc(50% + var(--r) + 17px);
  }
  .pager {
    bottom: -19px;
  }
  .cycle button,
  .pager button {
    color: var(--color-muted);
    font-size: 12px;
  }
  button:hover:enabled {
    color: var(--color-primary);
  }
  .drift {
    animation: drift 5s linear infinite;
  }
  .wings g[transform^='translate'] .drift {
    animation-direction: reverse;
  }
  @keyframes drift {
    to {
      stroke-dashoffset: -128;
    }
  }
</style>
