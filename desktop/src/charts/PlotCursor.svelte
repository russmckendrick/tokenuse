<script lang="ts">
  import { onDestroy } from 'svelte';
  import { bucketAt } from '../lib/chartMath';
  let {
    length,
    selected,
    label,
    describe,
    preview,
    select
  }: {
    length: number;
    selected: number;
    label: string;
    describe: (i: number) => string;
    preview: (i: number | null) => void;
    select: (i: number) => void;
  } = $props();
  let frame = 0;
  let pending: number | null = null;
  function index(e: MouseEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    return bucketAt((e.clientX - rect.left) / Math.max(1, rect.width), length);
  }
  function move(e: PointerEvent) {
    pending = index(e);
    if (!frame)
      frame = requestAnimationFrame(() => {
        frame = 0;
        preview(pending);
      });
  }
  function clear() {
    cancelAnimationFrame(frame);
    frame = 0;
    preview(null);
  }
  function choose(i: number) {
    clear();
    if (i !== selected) select(i);
  }
  onDestroy(() => cancelAnimationFrame(frame));
</script>

<input type="range" min="0" max={Math.max(0,length-1)} step="1" value={selected}
  aria-label={label} aria-valuetext={describe(selected)} title=""
  onpointermove={move} onpointerleave={clear} onpointercancel={clear}
  oninput={e=>choose(e.currentTarget.valueAsNumber)}
  onclick={e=>{if(e.detail)choose(index(e))}} onkeydown={clear}/>
<style>
  input {
    position: absolute;
    inset: 0;
    opacity: 0;
    z-index: 2;
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    cursor: crosshair;
  }
  input {
    appearance: none;
    background: none;
    border: 0;
  }
  input:focus-visible {
    opacity: 1;
    outline: 1px solid var(--color-primary);
    outline-offset: 3px;
  }
  input::-webkit-slider-thumb {
    appearance: none;
    background: none;
    border: none;
    width: 1px;
    height: 1px;
  }
  input::-moz-range-thumb {
    background: none;
    border: none;
    width: 1px;
    height: 1px;
  }
</style>
