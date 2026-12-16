<script lang="ts">
  import { ArrowLeftRight, ChevronLeft, ChevronRight, Info } from '@lucide/svelte';
  import FocusTrend from './FocusTrend.svelte';
  import MiniTrend from './MiniTrend.svelte';
  import {
    matrixGrid,
    matrixLevel,
    timeline,
    view,
    bands,
    fmt,
    percent,
    names,
    sum,
    select,
    type Stats
  } from '../lib/flow.svelte';
  import EntityMark from '../components/EntityMark.svelte';
  import type { CopyDeck, Flow, FlowRow } from '../types';

  let { f, copy, matching, detail }: { f: Flow; copy: CopyDeck; matching: FlowRow[]; detail: Stats } = $props();
  const metric = $derived(view.metric);
  const extraKey = $derived(
    view.chosen.filter((i) => ![view.row, view.column].includes(f.entities[i].kind)).join(',')
  );
  const extra = $derived(extraKey ? extraKey.split(',').map(Number) : ([] as number[]));
  const rows = $derived(bands(f, view.row, metric, extra));
  const columns = $derived(bands(f, view.column, metric, extra));
  const d = $derived(copy.desktop);
  const rowCount = 35,
    columnCount = 12;
  let rowStart = $state(0),
    columnStart = $state(0);
  $effect(() => {
    if (rows && columns) {
      rowStart = 0;
      columnStart = 0;
    }
  });
  const visibleRows = $derived(rows.slice(rowStart, rowStart + rowCount));
  const visibleColumns = $derived(columns.slice(columnStart, columnStart + columnCount));
  const selected = $derived(view.chosen.filter((i) => !extra.includes(i)));
  const cells = $derived(matrixGrid(f, rows, view.column, metric));
  const total = $derived(sum(select(f, extra))[metric]);
  // A model call can invoke multiple tools. Its share across capability
  // cells must use invocations rather than the underlying model-call count.
  function base(b: { index: number; stats: Stats }) {
    return metric === 'calls' ? (cells.cellTotals.get(b.index) ?? 0) : b.stats[metric];
  }
  function toggle(...ids: number[]) {
    view.chosen =
      selected.length === ids.length && ids.every((i) => selected.includes(i)) ? extra : [...extra, ...ids];
  }
  // Reuse the row and column totals for a live cross-reference, including
  // the invocation denominator for capabilities with multiple tools per call.
  let hover = $state.raw<{ r: number; c: number } | null>(null);
  const row = $derived(visibleRows.find((b) => b.index === hover?.r));
  const col = $derived(visibleColumns.find((b) => b.index === hover?.c));
  const preview = $derived(row && col ? cells.grid.get(row.index)?.get(col.index) : undefined);
  const scoped = $derived(timeline(f, matching).map((r) => r[metric]));
  const values = $derived(preview ? f.buckets.map((_, i) => preview?.history.get(i) ?? 0) : scoped);
  const amount = $derived(preview?.value ?? detail[metric]);
  const context = $derived(preview && row && col ? [...extra, row.index, col.index] : view.chosen);
  const pinned = $derived(
    selected.length === 2 ? [...rows, ...columns].filter((b) => selected.includes(b.index)) : []
  );
  const reference = $derived(preview && row && col ? [row, col] : pinned);
  const format = (value: number) => fmt(f, value, metric);
  const stops = ['low', 'mid', 'high', 'top', 'peak'];
  function ink(level: number) {
    const position = level * (stops.length - 1);
    const i = Math.min(Math.floor(position), stops.length - 2);
    return `color-mix(in srgb,var(--matrix-${stops[i]}),var(--matrix-${stops[i + 1]}) ${100 * (position - i)}%)`;
  }
</script>

<FocusTrend {values} {format} labels={f.buckets} {copy} total={format(amount)}
  label={copy.graph[`weight_${metric}`]} ramp={metric==='calls'?'flow':metric==='tokens'?'orchid':'pulse'}>
  {#each context as index,i}
    {@const entity=f.entities[index]}
    {#if i}<span class="times">×</span>{/if}
    <span class="name" title={entity.label}><EntityMark {entity}/><span>{entity.label}</span></span>
  {:else}
    {d.scope}
  {/each}
</FocusTrend>

{#snippet pager(label:string,start:number,size:number,length:number,go:(index:number)=>void)}
  {#if length>size}
    <div class="pager">
      <button title={d.previous+' · '+label} disabled={!start} onclick={()=>go(start-size)}><ChevronLeft size={15}/></button>
      <span>{label} {start+1}–{Math.min(start+size,length)} / {length}</span>
      <button title={d.next+' · '+label} disabled={start+size>=length} onclick={()=>go(start+size)}><ChevronRight size={15}/></button>
    </div>
  {/if}
{/snippet}

<div class="readout">
  {@render pager(d.rows,rowStart,rowCount,rows.length,i=>rowStart=i)}
  {@render pager(d.columns,columnStart,columnCount,columns.length,i=>columnStart=i)}
  <div class="shares">
    {#each reference as band}
      <span title={band.entity.label}><b class="mono">{percent(amount,base(band))}</b> {d.of} {band.entity.label}</span>
    {/each}
  </div>
  {#if cells.max}
    <div class="scale" title={d.matrix_guide}>
      <Info size={13}/>{d.heat_scale} <b class="mono">{format(0)}</b>
      <div aria-hidden="true">{#each Array.from({length:13},(_,i)=>i/12) as level}
        <i style:background={ink(level)}></i>
      {/each}</div>
      <b class="mono">{format(cells.max)}</b>
    </div>
  {/if}
</div>
{#snippet magnitude(value:number,top:number)}
  <span class="magnitude">{format(value)}
    <i aria-hidden="true" style:width={(top?value/top*100:0)+'%'}></i>
  </span>
{/snippet}

{#key rowStart+':'+columnStart}
<div class="scroll">
  <table>
    <thead>
      <tr>
        <th>
          <button title={d.swap} onclick={()=>[view.row,view.column]=[view.column,view.row]}>
            {names(copy)[view.row]} <ArrowLeftRight size={14}/> {names(copy)[view.column]}
          </button>
        </th>
        {#each visibleColumns as col}
          <th class:reading={col.index===hover?.c}><button title={col.entity.label} aria-pressed={selected.includes(col.index)} onclick={()=>toggle(col.index)}>
            <EntityMark entity={col.entity}/><span>{col.entity.label}</span>
          </button></th>
        {/each}
        <th>{d.total}</th>
      </tr>
    </thead>
    <tbody>
      {#each visibleRows as row}
        <tr class:reading={row.index===hover?.r}>
          <th><button title={row.entity.label} aria-pressed={selected.includes(row.index)} onclick={()=>toggle(row.index)}>
            <EntityMark entity={row.entity}/><span>{row.entity.label}</span>
          </button></th>
          {#each visibleColumns as col}
            {@const data=cells.grid.get(row.index)?.get(col.index)}
            <td class:reading={col.index===hover?.c}>
              {#if data}
                {@const level=matrixLevel(data.value,cells.max)}
                {@const description=`${row.entity.label} × ${col.entity.label} · ${format(data.value)} · ${percent(data.value,base(row))} ${d.of} ${row.entity.label} · ${percent(data.value,base(col))} ${d.of} ${col.entity.label}`}
                <button class="cell mono" onpointerenter={()=>hover={r:row.index,c:col.index}} onpointerleave={()=>hover=null}
                  onfocus={()=>hover={r:row.index,c:col.index}} onblur={()=>hover=null}
                  style:--ink={ink(level)} style:--wash={9+level*19+'%'}
                  title={description} aria-label={description}
                  aria-pressed={selected.includes(row.index)&&selected.includes(col.index)}
                  onclick={()=>toggle(row.index,col.index)}>
                  {format(data.value)}
                  {#if data.history.size}
                    <span class="wave"><MiniTrend values={f.buckets.map((_,i)=>data.history.get(i)??0)}/></span>
                  {/if}
                </button>
              {:else}<span class="absent">—</span>{/if}
            </td>
          {/each}
          <td class="mono">{@render magnitude(row.stats[metric],rows[0].stats[metric])}</td>
        </tr>
      {:else}
        <tr><td>{copy.empty.no_data}</td></tr>
      {/each}
    </tbody>
    <tfoot>
      <tr><th>{d.total}</th>
        {#each visibleColumns as col}
          <td class="mono" class:reading={col.index===hover?.c}>{@render magnitude(col.stats[metric],columns[0].stats[metric])}</td>
        {/each}
        <td class="mono">{format(total)}</td>
      </tr>
    </tfoot>
  </table>
</div>
{/key}
<style>
  .readout,
  .scale,
  .scale div,
  .pager,
  .name,
  .shares {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .name,
  .shares {
    min-width: 0;
  }
  .name span,
  .shares span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .readout {
    height: 36px;
    font-size: 11px;
    min-width: 0;
    gap: 16px;
    color: var(--color-muted);
  }
  .readout b {
    color: var(--color-on-surface);
    font-weight: 540;
  }
  .times {
    color: var(--color-muted-2);
  }
  .shares {
    flex: 1;
    gap: 16px;
  }
  .scale,
  .pager {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .pager {
    gap: 3px;
  }
  .pager button {
    padding: 4px;
    min-width: 24px;
    width: auto;
    min-height: 24px;
    color: var(--color-muted);
  }
  .scale {
    margin-left: auto;
    cursor: help;
  }
  .scale div {
    gap: 1px;
  }
  .scale i {
    width: 8px;
    height: 8px;
  }
  .scroll {
    margin: 0 0 12px;
    max-height: clamp(265px, calc(100vh - 482px), 720px);
    overflow: auto;
  }
  table {
    width: 100%;
    table-layout: auto;
    border-collapse: separate;
    border-spacing: 3px;
    font-size: 12px;
  }
  table tr:hover {
    background: none;
  }
  th,
  td {
    border: 0;
    overflow: visible;
    text-transform: none;
    letter-spacing: normal;
    white-space: nowrap;
    text-align: center;
    background: var(--color-neutral);
    color: var(--color-muted-2);
    padding: 0;
    height: 44px;
    font-weight: 500;
  }
  thead th,
  tfoot td,
  tfoot th {
    position: sticky;
    z-index: 2;
    top: 0;
    background: var(--color-surface);
    font-size: 12px;
    height: 34px;
  }
  tfoot td,
  tfoot th {
    top: auto;
    bottom: 0;
    height: 38px;
    border-top: 1px solid var(--color-border-soft);
  }
  th:first-child {
    position: sticky;
    left: 0;
    text-align: left;
    min-width: 166px;
    z-index: 1;
    background: var(--color-surface);
  }
  thead th:first-child,
  tfoot th:first-child {
    z-index: 3;
  }
  th:last-child,
  td:last-child {
    padding: 0 8px;
    min-width: 94px;
    text-align: right;
    background: var(--color-surface);
  }
  td:last-child,
  tfoot td {
    color: var(--color-on-surface);
  }
  tfoot td:last-child {
    color: var(--color-primary);
    font-size: 13px;
    font-weight: 600;
  }
  td {
    min-width: 94px;
  }
  .absent {
    color: var(--color-disabled-2);
  }
  button {
    background: none;
    border: 0;
    width: 100%;
    height: 100%;
    min-width: max-content;
    padding: 6px 8px;
    font-weight: 500;
  }
  th:first-child button {
    justify-content: flex-start;
  }
  th button span {
    text-overflow: ellipsis;
    overflow: hidden;
    max-width: 155px;
  }
  .reading button:not(.cell),
  button:not(.cell):enabled:hover,
  button:not(.cell)[aria-pressed='true'] {
    color: var(--color-primary);
  }
  td.reading,
  tr.reading td {
    background: var(--color-neutral-hover);
  }
  .cell {
    position: relative;
    justify-content: center;
    align-items: flex-start;
    font-weight: 560;
    font-size: 12px;
    line-height: 17px;
    border-radius: 2px;
    isolation: isolate;
    overflow: hidden;
    background: linear-gradient(
      to bottom,
      color-mix(in srgb, var(--ink) var(--wash), transparent),
      color-mix(in srgb, var(--ink) calc(var(--wash) + 9%), transparent)
    );
  }
  .cell:not(:has(.wave)) {
    align-items: center;
  }
  .cell .wave {
    position: absolute;
    inset: auto 0 0;
    height: 19px;
    color: var(--ink);
    pointer-events: none;
  }
  .cell:focus-visible,
  .cell:hover,
  .cell[aria-pressed='true'] {
    outline: 1px solid var(--ink);
    outline-offset: -1px;
  }
  .cell[aria-pressed='true'] {
    outline: 2px solid var(--color-on-surface);
    outline-offset: -2px;
  }
  .magnitude {
    position: relative;
    display: block;
    line-height: 20px;
  }
  .magnitude i {
    position: absolute;
    left: 0;
    bottom: -5px;
    height: 2px;
    background: linear-gradient(90deg, var(--trace-cool), var(--color-primary));
  }
</style>
