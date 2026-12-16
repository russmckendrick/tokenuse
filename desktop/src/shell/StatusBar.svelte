<script lang="ts">
  import type { CopyDeck, ShortcutHint } from '../types';

  import { Keyboard, PanelsTopLeft } from '@lucide/svelte';
  export let quick: () => void;
  export let shortcuts: () => void;
  export let copy: CopyDeck;
  export let source: 'live' | 'sample';
  export let currency: string;
  export let hints: ShortcutHint[];
  export let sortLabel: string;
</script>

<footer class="status-bar">
  <div class="status-left">
    <span class="source-pill" class:sample={source === 'sample'}>
      <i aria-hidden="true"></i>
      {source}
    </span>
    <span class="mono">{currency}</span>
  </div>
  <div class="status-right">
    {#each hints as hint}
      <span><b>{hint.keys}</b> {hint.action === 'cycle_sort' ? `${copy.filters.sort} ${sortLabel}` : hint.label}</span>
    {/each}
  </div>
  <div class="status-left">
    <button onclick={quick}><PanelsTopLeft size={13}/>{copy.desktop.quick}</button>
    <button onclick={shortcuts}><Keyboard size={14}/>{copy.desktop.shortcuts}</button>
  </div>
</footer>
<style>
  button {background:none;border:none;min-height:22px;padding:0;color:var(--color-muted)}
  .status-left {flex-shrink:0}
  .status-right {margin-right:auto;padding-left:14px;flex-wrap:wrap;height:20px}
</style>
