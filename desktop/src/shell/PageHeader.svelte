<script lang="ts">
  import { ArrowUpDown, SlidersHorizontal, FolderGit2, Wrench } from '@lucide/svelte';
  import { view } from '../lib/flow.svelte';
  import type { CopyDeck, DesktopSnapshot, PeriodId, SortId, ToolId } from '../types';

  export let copy: CopyDeck;
  export let overview: boolean;
  export let routeKey: string;
  // Keys into copy.desktop. The full period names are too long for this row.
  const SHORT_LABELS: Record<PeriodId, string> = {
    today: 'today',
    'last-24-hours': 'hours24',
    week: 'week',
    'thirty-days': 'days30',
    month: 'month',
    'all-time': 'all_time'
  };

  let expanded = false;
  let root: HTMLElement;
  $: if (routeKey) expanded = false;
  $: d = snapshot.copy.desktop;
  $: filtered = (showTool && snapshot.tool !== 'all') || (showProject && snapshot.project.identity);
  function outside(event: Event) {
    if (!root?.contains(event.target as Node)) expanded = false;
  }
  export let snapshot: DesktopSnapshot;
  export let showPeriod = true;
  export let showTool = true;
  export let showSort = true;
  export let showProject = true;
  export let pendingPeriod: PeriodId | null;
  export let setPeriod: (period: PeriodId) => void;
  export let setTool: (event: Event) => void;
  export let setSort: (event: Event) => void;
  export let openProjectPicker: () => void;
</script>

<svelte:window onpointerdown={outside} onkeydown={(event) => {
  if (expanded && event.key === 'Escape') { event.preventDefault(); expanded = false; }
}}/>
{#if showPeriod || showTool || showProject || showSort}
{@const floating = overview && !view.replay}
<header class="page-header" class:overview={floating} bind:this={root}>
  <div class="page-header-row">
    <div class="page-heading-cluster">

      {#if showPeriod}
        <div class="segmented period-segmented" aria-label={copy.desktop.period_aria}>
          {#each snapshot.periods as period}
            <button
              type="button"
              class:active={snapshot.period === period.value}
              class:pending={pendingPeriod === period.value}
              aria-pressed={snapshot.period === period.value} title={period.label}
              onclick={() => setPeriod(period.value)}
            >
              {d[SHORT_LABELS[period.value]]}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="page-actions">
      {#if showTool || showProject || showSort}
        <button class="filters" aria-expanded={expanded} title={d.filters} class:filtered={!!filtered} onclick={() => expanded = !expanded}>
          <SlidersHorizontal size={14}/>{d.filters}
        </button>
        {#if filtered && !floating}
          <span class="scope">{[showTool && snapshot.tool !== 'all' && snapshot.tools.find(t => t.value === snapshot.tool)?.label, showProject && snapshot.project.identity && snapshot.project.label].filter(Boolean).join(' · ')}</span>
        {/if}
        {#if expanded}
        <div class="filter-controls">
          {#if showTool}
            <label class="filter-field" aria-label={copy.desktop.tool_aria}>
              <span class="filter-label" aria-hidden="true">
                <Wrench size={14} />
                <span class="filter-label-text">{copy.filters.tool}</span>
              </span>
              <select aria-label={copy.desktop.tool_aria} onchange={setTool}>
                {#each snapshot.tools as tool}
                  <option value={tool.value} selected={snapshot.tool === tool.value}>{tool.label}</option>
                {/each}
              </select>
            </label>
          {/if}

          {#if showProject}
            <button
              class="filter-field project-filter"
              type="button"
              aria-label={copy.desktop.project_aria}
              onclick={() => { expanded=false; openProjectPicker(); }}
            >
              <span class="filter-label" aria-hidden="true">
                <FolderGit2 size={14} />
                <span class="filter-label-text">{copy.filters.project}</span>
              </span>
              <strong>{snapshot.project.label}</strong>
            </button>
          {/if}

          {#if showSort}
            <label class="filter-field" aria-label={copy.desktop.sort_aria}>
              <span class="filter-label" aria-hidden="true">
                <ArrowUpDown size={14} />
                <span class="filter-label-text">{copy.filters.sort}</span>
              </span>
              <select aria-label={copy.desktop.sort_aria} onchange={setSort}>
                {#each snapshot.sorts as sort}
                  <option value={sort.value} selected={snapshot.sort === sort.value}>{sort.label}</option>
                {/each}
              </select>
            </label>
          {/if}
        </div>
        {/if}
      {/if}
    </div>
  </div>
  {#if filtered && floating}
    <span class="scope">{[snapshot.tool !== 'all' && snapshot.tools.find(t => t.value === snapshot.tool)?.label, snapshot.project.identity && snapshot.project.label].filter(Boolean).join(' · ')}</span>
  {/if}
</header>
{/if}

<style>
  .pending {
    color: var(--color-primary);
    box-shadow: inset 0 -2px var(--color-primary);
  }
  .page-header {
    padding: 14px 24px;
    border: none;
  }
  .page-header.overview {
    position: absolute;
    top: 10px;
    right: 2px;
    background: none;
    align-items: flex-end;
    gap: 6px;
  }
  .page-header-row {
    gap: 9px;
    justify-content: flex-start;
  }
  .page-heading-cluster {
    flex: none;
  }
  .page-actions {
    position: relative;
    margin: 0;
    flex: none;
  }
  .filters {
    color: var(--color-muted);
    font-size: 12px;
    min-height: 32px;
    border-color: var(--color-border-soft);
    border-radius: 5px;
  }
  .filtered,
  .scope {
    color: var(--color-primary);
  }
  .scope {
    white-space: nowrap;
    max-width: 290px;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 12px;
  }
  .filter-controls {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    background: var(--color-neutral);
    border: 1px solid var(--color-border);
    z-index: 2;
    box-shadow: var(--elevation-popover);
    display: grid;
    gap: 9px;
    padding: 13px;
    min-width: 260px;
  }
  .overview .filter-controls {
    right: 0;
    left: auto;
  }
  .filter-field {
    display: flex;
    justify-content: space-between;
    min-height: 37px;
  }
  .filter-field select {
    max-width: 165px;
    width: auto;
    text-align: right;
  }
  .filter-label-text {
    display: inline;
  }
  .filter-label :global(svg) {
    display: none;
  }
  .filter-field:focus-within {
    border-color: var(--color-primary);
  }
</style>
