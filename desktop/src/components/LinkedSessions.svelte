<script lang="ts">
  import { ChevronRight } from '@lucide/svelte';
  import type { DesktopSnapshot } from '../types';
  import type { Stats } from '../lib/flow.svelte';
  import { count } from '../format';
  export let snapshot: DesktopSnapshot;
  export let entries: [string, Stats][];
  export let openSession: (key: string) => void;
  let shown = 100;
  $: lookup = new Map(snapshot.sessions.map((s) => [s.key, s]));
</script>
{#each entries.slice(0,shown) as [key, stats]}
  {@const row = lookup.get(key)}
  <button title={key} onclick={()=>openSession(key)}>
    <span>{row?.project ?? key}<small>{row?.tool} · {row?.date}</small></span>
    <span class="mono">{count(stats.calls)} {snapshot.copy.metrics.calls}</span>
    <ChevronRight size={13}/>
  </button>
{:else}
  <p>{snapshot.copy.desktop.no_sessions}</p>
{/each}
{#if entries.length > shown}
  <button onclick={() => shown += 100}>{snapshot.copy.desktop.next} · {count(shown)} / {count(entries.length)}</button>
  <button onclick={() => shown = entries.length}>{snapshot.copy.desktop.show_all}</button>
{/if}
<style>
  button {
    display: flex;
    width: 100%;
    justify-content: space-between;
    padding: 10px 0;
    text-align: left;
    background: none;
    border: 0;
    border-bottom: 1px solid var(--color-border-soft);
  }
  button:hover {
    color: var(--color-primary);
  }
  span:first-child {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    display: block;
    margin-top: 2px;
  }
  .mono,
  p {
    color: var(--color-muted);
    font-size: 12px;
  }
</style>
