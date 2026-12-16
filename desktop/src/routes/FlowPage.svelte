<script lang="ts">
  import { ArrowRight, ChevronDown, Search, X } from '@lucide/svelte';
  import { tick, untrack } from 'svelte';
  import Trace from '../charts/Trace.svelte';
  import Matrix from '../charts/Matrix.svelte';
  import EntityMark from '../components/EntityMark.svelte';
  import LinkedSessions from '../components/LinkedSessions.svelte';
  import {
    view,
    flow,
    bands,
    fmt,
    invocationBase,
    kinds,
    metrics,
    names,
    select,
    sessions,
    sum
  } from '../lib/flow.svelte';
  import type { DesktopSnapshot, Entity, GraphNodeKind as Kind } from '../types';
  import type { Route, RouteToolId } from '../lib/router.svelte';

  let {
    snapshot,
    matrix,
    openSession,
    openProjectPage,
    openModelPage,
    navigate
  }: {
    snapshot: DesktopSnapshot;
    matrix: boolean;
    openSession: (key: string) => void;
    openProjectPage: (id: string, label: string) => void;
    openModelPage: (id: string, label: string) => void;
    navigate: (route: Route) => void;
  } = $props();
  let picker = $state(false);
  let query = $state('');
  let kind = $state<Kind>('project');
  let input = $state<HTMLInputElement>();
  let linked = $state<HTMLDivElement>();
  const copy = $derived(snapshot.copy),
    d = $derived(copy.desktop);
  const metric = $derived(view.metric);
  const f = $derived(flow.data);
  const totals = $derived(f && sum(f.rows));
  const total = $derived(
    f && totals && metric === 'calls' ? invocationBase(f, view.chosen, totals.calls) : (totals?.[metric] ?? 0)
  );
  const matching = $derived(f ? select(f, view.chosen) : []);
  const detail = $derived(sum(matching));
  const entries = $derived(sessions(matching));
  const options = $derived(
    picker && f
      ? bands(f, kind, metric).filter((b) => b.entity.label.toLowerCase().includes(query.toLowerCase().trim()))
      : []
  );
  const dimensions = $derived(matrix ? [view.row, view.column] : [view.left, view.right]);
  const titles = $derived(names(copy));
  $effect(() => {
    void flow.load(snapshot);
  });
  $effect(() => {
    if (!f) return;
    const data = f;
    const table = matrix;
    untrack(() => {
      if (!view.initialized && !table) {
        const top = bands(data, view.focus, view.metric)[0];
        if (top) view.chosen = [top.index];
      }
      view.initialized = true;
      if (!table && view.chosen.length && !view.chosen.some((i) => data.entities[i].kind === view.focus)) {
        focus(data.entities[view.chosen[0]].kind);
      }
    });
  });

  function focus(next: Kind) {
    const old = view.focus;
    if (view.left === next) view.left = old;
    if (view.right === next) view.right = old;
    view.focus = next;
  }
  function axis(side: number, next: Kind) {
    const old = dimensions[side];
    if (matrix) {
      if (side) view.column = next;
      else view.row = next;
    } else {
      if (side) view.right = next;
      else view.left = next;
    }
    view.chosen = view.chosen.filter((i) => f?.entities[i].kind !== old);
  }
  function choose(index: number) {
    const kind = f?.entities[index].kind;
    const remaining = view.chosen.filter((i) => f?.entities[i].kind !== kind);
    view.chosen = view.chosen.includes(index) ? remaining : [...remaining, index];
  }
  async function pick() {
    kind = view.focus;
    picker = true;
    query = '';
    await tick();
    input?.focus();
  }
  function setFocus(index: number) {
    focus(kind);
    view.chosen = index < 0 ? [] : [index];
    picker = false;
  }
  function open(entity: Entity) {
    if (snapshot.source === 'sample' && entity.kind !== 'tool') {
      navigate({ page: entity.kind === 'model' ? 'models' : 'projects' });
      return;
    }
    if (entity.kind === 'project') openProjectPage(entity.id, entity.label);
    if (entity.kind === 'model') openModelPage(entity.id, entity.label);
    if (entity.kind === 'tool') navigate({ page: 'tools', tool: entity.id as RouteToolId });
  }
  async function toggleSessions() {
    view.sessions = !view.sessions;
    await tick();
    linked?.scrollIntoView({ block: 'nearest' });
  }
</script>

<svelte:window onkeydown={(e)=>{if(e.key==='Escape' && picker){e.preventDefault();picker=false;}}}/>
{#snippet dimension(side:number)}
  <label>
    {#if matrix}<small>{side?d.columns:d.rows}</small>{/if}
    {titles[dimensions[side]]}<ChevronDown size={13}/>
    <select aria-label={matrix ? (side?d.columns:d.rows) : (side?d.right:d.left)}
      value={dimensions[side]} onchange={(e)=>axis(side,e.currentTarget.value as Kind)}>
      {#each kinds as k}
        <option value={k} disabled={dimensions[1-side]===k || (!matrix && view.focus===k)}>{titles[k]}</option>
      {/each}
    </select>
  </label>
{/snippet}

{#if f && totals && f.rows.length}
  <div class="head" class:matrix>
    {@render dimension(0)}
    <div class="segmented">
      {#each metrics as key}
        <button aria-pressed={metric===key} class:active={metric===key} onclick={()=>view.metric=key}>{copy.graph[`weight_${key}`]}</button>
      {/each}
    </div>
    {@render dimension(1)}
  </div>
  {#if matrix}
    <Matrix {f} {copy} {matching} {detail}/>
  {:else}
    <Trace {f} {copy} {total} amount={detail[metric]} {choose} {pick}/>
  {/if}
  <div class="detail">
    <div class="path">
      {#each view.chosen as i}
        {@const entity=f.entities[i]}
        <span class="tag">
          <button title={entity.label} onclick={()=>open(entity)} disabled={!['project','tool','model'].includes(entity.kind)}>
            <EntityMark {entity}/><span>{entity.label}</span>
          </button>
          <button title={d.clear} onclick={()=>choose(i)}><X size={12}/></button>
        </span>
      {:else}
        <strong>{d.scope}</strong>
      {/each}
      {#if view.chosen.length}
        <button class="clear" onclick={()=>view.chosen=[]}>{d.clear}</button>
      {/if}
      <button class="link" onclick={()=>navigate({page:matrix?'trace':'matrix'})}>{matrix?d.trace:d.matrix} <ArrowRight size={14}/></button>
    </div>
    <div class="facts">
      {#each metrics as key}
        <div><small>{copy.graph[`weight_${key}`]}</small><strong class="mono">{fmt(f,detail[key],key)}</strong></div>
      {/each}
      <div><small>{copy.graph.last_active}</small><strong>{detail.last?new Date(detail.last*1000).toLocaleDateString():'—'}</strong></div>
      {#if snapshot.source==='live'}
        <button class="view" onclick={toggleSessions} disabled={!entries.length} aria-expanded={view.sessions}>
          {d.view_sessions} ({entries.length})<ChevronDown size={14}/>
        </button>
      {:else}
        <button class="view" onclick={()=>navigate({page:'sessions'})}>{d.list} <ArrowRight size={14}/></button>
      {/if}
    </div>
  </div>
  {#if dimensions.some(k=>kinds.indexOf(k)>2) || view.chosen.some(i=>kinds.indexOf(f!.entities[i].kind)>2)}
    <p>{d.capabilities}</p>
  {/if}
  {#if snapshot.source==='sample'}
    <p>{d.sample_graph}</p>
  {:else if view.sessions}
    <div class="linked" bind:this={linked}><LinkedSessions {snapshot} {entries} {openSession}/></div>
  {/if}
  {#if picker}
    <div class="scrim" role="presentation">
      <button class="backdrop" aria-label={copy.actions.close} onclick={()=>picker=false}></button>
      <div class="modal" role="dialog" aria-modal="true" tabindex="-1" aria-label={d.focus}>
        <div class="modal-head">
          <strong class="modal-title"><Search size={15}/>{d.focus}</strong>
          <button title={copy.actions.close} onclick={()=>picker=false}><X size={15}/></button>
        </div>
        <div class="segmented">
          {#each kinds as k}
            <button class:active={kind===k} onclick={()=>{kind=k;query='';input?.focus();}}>{titles[k]}</button>
          {/each}
        </div>
        <input bind:this={input} bind:value={query} placeholder={d.find} onkeydown={(e)=>{if(e.key==='Enter' && options.length) setFocus(options[0].index);}}/>
        <div class="picker-list">
          <button onclick={()=>setFocus(-1)}>{d.scope}</button>
          {#each options as b}
            <button onclick={()=>setFocus(b.index)}><EntityMark entity={b.entity}/>{b.entity.label}
              <small class="mono">{fmt(f,b.stats[metric],metric)}</small>
            </button>
          {:else}
            <p>{copy.graph.search_no_results}</p>
          {/each}
        </div>
      </div>
    </div>
  {/if}
{:else if flow.failed}
  <p>{copy.graph.load_error}</p><button onclick={()=>flow.load(snapshot,true)}>{d.retry}</button>
{:else}
  <p>{f?copy.graph.empty:copy.graph.loading}</p>
{/if}

<style>
  .head {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 8px;
    border-top: 1px solid var(--color-border-soft);
    padding: 16px 0 2px;
  }
  .head.matrix {
    margin-top:-16px;
    padding:0 0 12px;
    border-top:0;
  }
  label {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    position: relative;
    justify-self: start;
    font-weight: 560;
    font-size: 14px;
  }
  label:last-child {
    justify-self: end;
  }
  label:focus-within {
    outline: 1px solid var(--color-primary);
  }
  select {
    position: absolute;
    inset: 0;
    opacity: 0;
    min-height: 0;
    padding: 0;
  }
  .detail {
    padding: 17px 0 19px;
    border-block: 1px solid var(--color-border-soft);
  }
  .path,
  .facts,
  .tag {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .tag {
    border: 1px solid var(--color-border);
    border-radius: 4px;
    background: var(--color-neutral);
    gap: 0;
  }
  .path button {
    border: none;
    background: none;
    font-size: 12px;
    padding: 5px 7px;
  }
  .path button span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 180px;
  }
  .clear,
  small,
  p {
    color: var(--color-muted-2);
    font-size: 12px;
  }
  .link,
  .path button:hover {
    color: var(--color-primary);
  }
  .facts {
    margin-top: 17px;
    gap: clamp(20px, 4vw, 80px);
  }
  .facts div {
    display: grid;
    gap: 4px;
  }
  .facts strong {
    font-weight: 540;
    font-size: 15px;
  }
  .link,
  .view,
  .picker-list small {
    margin-left: auto;
  }
  .view {
    color: var(--color-button-text);
    background: var(--color-primary);
    padding: 9px 14px;
    border: none;
    font-weight: 580;
  }
  .picker-list button {
    justify-content: flex-start;
  }
  .linked {
    max-height: 360px;
    overflow: auto;
  }
</style>
