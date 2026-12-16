<script lang="ts" module>
  const last = { scope: '', top: 0 };
</script>

<script lang="ts">
  import { count, rankLabel, rankPercent } from '../format';
  import type { CopyDeck, SessionOption } from '../types';
  import WindowedList from './WindowedList.svelte';

  let {
    rows,
    copy,
    column,
    scope,
    openSession
  }: {
    rows: SessionOption[];
    copy: CopyDeck;
    column: 'tool' | 'project';
    scope: string;
    openSession: (key: string) => void;
  } = $props();
  const height = 36;
  const key = $derived(column + ':' + scope);
  function remember(top: number) {
    last.scope = key;
    last.top = top;
  }
</script>

{#if rows.length}
  <section class="history" style:height={32+height*rows.length+'px'}>
    <div class="row labels">
      <span>{copy.tables.date}</span><span>{copy.tables[column]}</span>
      <span>{copy.tables.cost}</span><span>{copy.tables.calls}</span>
    </div>
    {#key key}
      <WindowedList length={rows.length} {height} label={copy.metrics.sessions}
        initial={key===last.scope ? last.top : 0} {remember}>
        {#snippet row(i:number,arrow:(e:KeyboardEvent)=>void)}
          {@const s=rows[i]}
          <button class="row rank-row" style:--rank-fill={rankPercent(s.value)+'%'}
            title={rankLabel(copy.timeline.relative_rank,s.value)}
            onclick={()=>openSession(s.key)} onkeydown={arrow}>
            <span class="mono">{s.date}</span>
            <span title={s[column]}>{s[column]}</span>
            <span class="mono money">{s.cost}</span>
            <span class="mono">{count(s.calls)}</span>
          </button>
        {/snippet}
      </WindowedList>
    {/key}
  </section>
{:else}
  <p class="empty-cell">{copy.empty.no_sessions}</p>
{/if}

<style>
  .history {
    display: grid;
    grid-template-rows: 32px minmax(0, 1fr);
    max-height: calc(var(--list-panel-max-height) - 42px - 2 * var(--space-md) - 2px);
  }
  .row {
    display: grid;
    grid-template-columns: 85px minmax(0, 1fr) 80px 58px;
    gap: 8px;
    align-items: center;
    text-align: left;
    width: 100%;
    height: 100%;
    background-color: transparent;
    border: none;
    border-radius: 0;
    border-bottom: 1px solid var(--color-border-row);
    padding: 0 8px;
    font-size: 12px;
  }
  .row span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row span:nth-last-child(-n + 2) {
    text-align: right;
  }
  .labels {
    font-size: 11px;
    color: var(--color-muted);
  }
  button:hover {
    background-color: var(--color-neutral-hover);
  }
</style>
