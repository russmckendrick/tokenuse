<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import { listWindow } from '../lib/listWindow';

  let {
    length,
    height,
    label,
    row,
    initial = 0,
    remember
  }: {
    length: number;
    height: number;
    label: string;
    row: Snippet<[number, (event: KeyboardEvent) => void]>;
    initial?: number;
    remember?: (top: number) => void;
  } = $props();

  let viewport: HTMLDivElement;
  let top = $state(0);
  let size = $state(0);
  const { start, end } = $derived(listWindow(length, height, top, size));

  // Keep list height and the scroll thumb stable even for long histories.
  function restore(node: HTMLDivElement) {
    node.scrollTop = initial;
    top = node.scrollTop;
  }

  export function reset() {
    viewport.scrollTop = top = 0;
    remember?.(0);
  }

  export async function reveal(index: number, focus = false) {
    if (index < 0 || index >= length) return;
    const y = index * height;
    if (y < viewport.scrollTop) viewport.scrollTop = y;
    else if (y + height > viewport.scrollTop + size) viewport.scrollTop = y + height - size;
    top = viewport.scrollTop;
    await tick();
    if (focus)
      viewport?.querySelector<HTMLElement>(`[data-row="${index}"] button`)?.focus({ preventScroll: true });
  }

  function arrow(e: KeyboardEvent, index: number) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    reveal(index + (e.key === 'ArrowDown' ? 1 : -1), true);
  }
</script>

<div class="viewport" bind:this={viewport} bind:clientHeight={size} use:restore role="list" aria-label={label}
  onscroll={(event)=>{
    // Focusing a row can queue a scroll just before navigation detaches the list.
    if (event.currentTarget !== viewport) return;
    top = event.currentTarget.scrollTop;
    remember?.(top);
  }}>
  <div role="presentation" style:height={length*height+'px'}>
    <div role="presentation" style:padding-top={start*height+'px'}>
      {#each Array.from({length:Math.max(0,end-start)},(_,i)=>i+start) as index (index)}
        <div role="listitem" data-row={index} aria-posinset={index+1} aria-setsize={length}
          style:height={height+'px'}>
          {@render row(index,(event)=>arrow(event,index))}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .viewport {
    overflow: auto;
    min-height: 0;
    min-width: 0;
    overscroll-behavior: contain;
    overflow-anchor: none;
  }
</style>
