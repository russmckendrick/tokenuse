<script lang="ts">
  import { chartMotion } from './chartMotion.svelte';
  import ParticleSky from './ParticleSky.svelte';
  import { ticks, bucketAt } from '../lib/chartMath';
  import { type ParticleField, landscape } from './landscape';
  import OverviewMotion from './OverviewMotion.svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { Pause, Play, Waves } from '@lucide/svelte';
  import { view } from '../lib/flow.svelte';
  import type { CopyDeck } from '../types';
  let sky = $state.raw<ParticleField>();
  let {
    values,
    labels,
    amounts,
    light,
    copy,
    replayDay
  }: {
    values: number[];
    labels: string[];
    amounts: string[];
    light: boolean;
    copy: CopyDeck;
    replayDay: () => void;
  } = $props();
  const reduced = new MediaQuery('(prefers-reduced-motion: reduce)');
  let ready = $state(false);
  let canvas: HTMLCanvasElement;
  let width = $state(0),
    height = $state(0);
  let points = $state.raw<{ x: number; y: number }[]>([]);
  let hover = $state(-1);
  let playing = $state(false);
  let active = $derived(
    values[hover] !== undefined
      ? hover
      : values[view.bucket] !== undefined
        ? view.bucket
        : values.indexOf(Math.max(...values))
  );
  let point = $derived(points[active]);
  const axis = $derived(ticks(values.length, width - 65, 84));
  let badgeWidth = $state(0);
  $effect(() => {
    const result = landscape(canvas, values, width, height, light, view.bars);
    points = result?.points ?? [];
    sky = result?.skyParticles;
  });
  $effect(() => {
    if (!playing) return;
    const timer = setInterval(() => {
      if (hover >= values.length - 1) playing = false;
      else hover++;
    }, 700);
    return () => clearInterval(timer);
  });

  function move(e: MouseEvent) {
    const x = e.clientX - canvas.getBoundingClientRect().left;
    hover = bucketAt((x - 26) / Math.max(1, width - 52), values.length);
    playing = false;
  }
  function choose() {
    playing = false;
    view.bucket = view.bucket === active ? -1 : active;
  }
  function keys(event: KeyboardEvent) {
    if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
      event.preventDefault();
      playing = false;
      hover = Math.max(0, Math.min(values.length - 1, active + (event.key === 'ArrowRight' ? 1 : -1)));
    } else if (event.key === 'Home' || event.key === 'End') {
      event.preventDefault();
      playing = false;
      hover = event.key === 'Home' ? 0 : values.length - 1;
    } else if (event.key === 'Escape') {
      view.bucket = hover = -1;
      playing = false;
    }
  }
</script>
<div class="landscape" bind:clientWidth={width} bind:clientHeight={height}>
  {#if !ready && sky?.particles.length}<ParticleSky field={sky} paused={playing}/>{/if}
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  {#if point}
    {#if !view.bars && !reduced.current}
      <OverviewMotion {width} {height} {light} {points} bind:ready paused={chartMotion.paused || playing}/>
    {/if}
    <button class="hit" onmousemove={move} onmouseleave={()=>{if(!playing) hover=-1;}}
      onblur={()=>{if(!playing) hover=-1;}} onkeydown={keys}
      aria-label={`${labels[active]} · ${amounts[active]} · ${copy.desktop.select_interval}`}
      onclick={choose}>
    </button>
    <span class="guide" style:left={point.x+'px'} style:top={point.y+'px'}></span>
    <div class="pin" style:left={point.x+'px'} style:top={point.y+'px'}>
      <span bind:clientWidth={badgeWidth} style:left={Math.max(badgeWidth/2+8-point.x, Math.min(width-point.x-badgeWidth/2-8,0))+'px'}>
        {labels[active]}<b class="mono">{amounts[active]}</b>
      </span>
    </div>
    {#each [...new Set([...axis,active])] as i}
      {@const p=points[i]}
      {#if p && (i===active || Math.abs(p.x-point.x)>72)}
        <span class="tick" class:active={active===i} style:left={Math.min(width-46,Math.max(46,p.x))+'px'}>
          {labels[i]}
        </span>
      {/if}
    {/each}
    <div class="replay">
      {#if (ready || sky?.particles.length) && !view.bars && !reduced.current}
        {@const action=chartMotion.paused?copy.desktop.landscape_resume:copy.desktop.landscape_pause}
        <button class="motion" title={action} aria-label={action} onclick={chartMotion.toggle}>
          <Waves size={13}/>{#if chartMotion.paused}<Play size={10}/>{:else}<Pause size={10}/>{/if}
        </button>
      {/if}
      <button onclick={() => {if(!playing) hover=0; playing=!playing}}>
        {#if playing}<Pause size={12}/>{copy.desktop.pause}{:else}<Play size={12}/>{copy.desktop.replay_period}{/if}
      </button>
      <button onclick={replayDay}><Play size={12}/>{copy.desktop.replay_day}</button>
    </div>
  {:else}
    <p>{copy.empty.no_data}</p>
  {/if}
</div>
<style>
  .landscape,
  canvas,
  .hit {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .hit {
    background: none;
    border: none;
    cursor: crosshair;
  }
  .guide {
    position: absolute;
    bottom: 37px;
    border-left: 1px dashed var(--color-muted);
    pointer-events: none;
    opacity: 0.7;
  }
  .pin,
  .tick,
  p {
    position: absolute;
    pointer-events: none;
  }
  .pin {
    width: 10px;
    height: 10px;
    border: 2px solid var(--color-neutral);
    background: var(--color-primary);
    border-radius: 50%;
    box-shadow:
      0 0 0 5px color-mix(in srgb, var(--color-primary) 25%, transparent),
      0 0 18px var(--color-primary);
    transform: translate(-50%, -50%);
  }
  .pin::after {
    content: '';
    width: 1px;
    height: 21px;
    position: absolute;
    bottom: 9px;
    left: 3px;
    background: var(--color-primary);
  }
  .pin span {
    position: absolute;
    display: flex;
    align-items: center;
    gap: 10px;
    bottom: 29px;
    transform: translateX(-50%);
    padding: 6px 10px;
    background: var(--color-neutral);
    border: 1px solid color-mix(in srgb, var(--color-primary) 44%, var(--color-border));
    white-space: nowrap;
    border-radius: 5px;
    font-size: 11px;
    color: var(--color-muted);
  }
  b {
    color: var(--color-on-surface);
    font-size: 12px;
  }
  .tick {
    font-size: 11px;
    bottom: 14px;
    transform: translateX(-50%);
    color: var(--color-muted);
    white-space: nowrap;
  }
  .tick.active {
    color: var(--color-primary);
    font-weight: 600;
  }
  p {
    top: 60%;
    width: 100%;
    text-align: center;
    color: var(--color-muted);
  }
  .replay {
    position: absolute;
    bottom: 40px;
    right: 20px;
    display: flex;
    gap: 6px;
  }
  .replay .motion { display:flex; align-items:center; gap:4px }
  .replay .motion:hover { color:var(--color-primary) }
  .replay button {
    background: var(--color-surface);
    border: 1px solid var(--color-border-soft);
    color: var(--color-muted);
    font-size: 11px;
    min-height: 24px;
    padding: 4px 8px;
  }
</style>
