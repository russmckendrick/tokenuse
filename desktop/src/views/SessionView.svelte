<script lang="ts">
  import { ArrowLeft, ArrowUpRight, Search, X } from '@lucide/svelte';
  import { tick, untrack } from 'svelte';
  import { count } from '../format';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import WindowedList from '../components/WindowedList.svelte';
  import CallInspector from './CallInspector.svelte';
  import type { DesktopSnapshot, SessionDetailView } from '../types';

  let {
    snapshot,
    session,
    embedded = false,
    backLabel,
    closeSession
  }: {
    snapshot: DesktopSnapshot;
    session: SessionDetailView | null;
    embedded?: boolean;
    backLabel: string;
    closeSession: () => void;
  } = $props();

  let query = $state('');
  let selected = $state(untrack(() => (embedded ? 0 : -1)));
  let list = $state<WindowedList>();
  const copy = $derived(snapshot.copy);
  const d = $derived(copy.desktop),
    m = $derived(copy.metrics),
    t = $derived(copy.tables);
  const needle = $derived(query.trim().toLowerCase());
  const calls = $derived(session?.calls ?? []);
  // Lazily build the search text once per session on the first search.
  const searchable = $derived(
    calls.map((c) =>
      [c.timestamp, c.model, c.tools, c.prompt_full || c.prompt, c.cost, ...c.bash_commands]
        .join('\n')
        .toLowerCase()
    )
  );
  const filtered = $derived(!needle ? calls : calls.filter((_, i) => searchable[i].includes(needle)));
  const call = $derived(filtered[selected]);
  const toolId = $derived(session?.key.split(':')[0] ?? '');
  const rowHeight = 42;

  function filter(value: string) {
    query = value;
    selected = -1;
    list?.reset();
  }

  function move(delta: number) {
    const next = selected + delta;
    if (next < 0 || next >= filtered.length) return;
    selected = next;
    void list?.reveal(next, true);
  }

  function closeInspector() {
    const previous = selected;
    selected = -1;
    void tick().then(() => list?.reveal(previous, true));
  }

  export function dismiss() {
    if (call) closeInspector();
    else if (query) filter('');
    else return false;
    return true;
  }
</script>

{#if session}
<section class="ledger">
  <div class="headline">
    <button class="back" title={backLabel} aria-label={embedded?backLabel:d.back+' · '+backLabel} onclick={closeSession}>{#if embedded}<ArrowUpRight size={17}/>{:else}<ArrowLeft size={17}/>{/if}</button>
    <div class="identity">
      <h2 title={session.project}>{session.project}</h2>
      <div><ProviderIcon kind="tool" id={toolId} size={14}/>{session.tool}<span>·</span>{session.date_range}</div>
    </div>
    <dl>
      {#each [[m.cost,session.total_cost],[m.input,session.total_input],[m.output,session.total_output],[m.cache_read,session.total_cache_read]] as [label,value]}
        <div><dt>{label}</dt><dd class="mono" title={value}>{value}</dd></div>
      {/each}
    </dl>
  </div>
  {#if session.note}<div class="status-line">{session.note}</div>{/if}
  <div class="workspace" class:inspecting={!!call}>
    <section class="calls">
      <header>
        <h3>{copy.panels.calls}</h3>
        <span class="mono">{#if needle}{count(filtered.length)} / {/if}{count(session.total_calls)}</span>
        <label>
          <Search size={14}/>
          <input placeholder={d.filter_calls} aria-label={d.filter_calls} value={query} oninput={e=>filter(e.currentTarget.value)}/>
          {#if query}<button aria-label={d.clear} onclick={()=>filter('')}><X size={13}/></button>{/if}
        </label>
      </header>
      <div class="row labels">
        <span>{t.time}</span><span>{t.model}</span><span class="number">{t.cost}</span>
        {#if !call}
          <span class="number">{t.in}</span><span class="number">{t.out}</span><span class="number">{t.cache}</span><span>{t.tools}</span>
        {/if}
        <span>{t.prompt}</span>
      </div>
      {#if filtered.length}
        <WindowedList bind:this={list} length={filtered.length} height={rowHeight} label={copy.panels.calls}>
          {#snippet row(i:number, arrow:(e:KeyboardEvent)=>void)}
            {@const item=filtered[i]}
            <button class="row entry" aria-pressed={selected===i} onclick={(event)=>{
                selected=i;
                // WebKit doesn't focus buttons on mouse activation.
                event.currentTarget.focus({preventScroll:true});
              }}
              onkeydown={e=>{
                if (call && (e.key==='ArrowDown' || e.key==='ArrowUp')) {
                  selected=Math.max(0, Math.min(filtered.length-1,i+(e.key==='ArrowDown'?1:-1)));
                }
                arrow(e);
              }}>
              <span class="mono time">{item.timestamp}</span>
              <span title={item.model}>{item.model}</span>
              <span class="mono number cost" title={item.cost_exact}>{item.cost}</span>
              {#if !call}
                <span class="mono number">{count(item.input_tokens)}</span>
                <span class="mono number">{count(item.output_tokens)}</span>
                <span class="mono number">{count(item.cache_read + item.cache_write)}</span>
                <span title={item.tools}>{item.tools}</span>
              {/if}
              <span class="prompt">{item.prompt || '—'}</span>
            </button>
          {/snippet}
        </WindowedList>
      {:else}
        <p>{copy.graph.search_no_results}</p>
      {/if}
    </section>
    {#if call}
      <CallInspector {call} {copy} index={selected} total={filtered.length} {move} close={closeInspector}/>
    {/if}
  </div>
</section>
{:else}
  <p>{copy.session.no_session_selected}</p>
{/if}

<style>
  .ledger {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .headline,
  header,
  .identity div,
  dl,
  label {
    display: flex;
    align-items: center;
  }
  .headline {
    padding: 4px 0 20px;
    gap: 14px;
  }
  .back {
    width: 32px;
    padding: 6px;
  }
  .identity {
    flex: 1;
    min-width: 0;
  }
  h2,
  h3,
  dl,
  dd {
    margin: 0;
    font-weight: 560;
  }
  h2 {
    font-size: 21px;
    letter-spacing: -0.04em;
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow: hidden;
  }
  h3 {
    font-size: 14px;
  }
  .identity div {
    margin-top: 6px;
    font-size: 12px;
    gap: 6px;
    flex-wrap: wrap;
    color: var(--color-muted);
  }
  dl {
    max-width: 65%;
    flex: 0 1 600px;
  }
  dl div {
    padding-inline: clamp(10px, 1.6vw, 28px);
    border-left: 1px solid var(--color-border-soft);
    min-width: 0;
    flex: 1;
  }
  dl div:first-child {
    flex: 1.4;
  }
  dt,
  .labels {
    color: var(--color-muted);
    font-size: 11px;
  }
  dd {
    margin-top: 6px;
    font-size: clamp(15px, 1.45vw, 21px);
    letter-spacing: -0.04em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  dl div:first-child dd {
    color: var(--color-primary);
  }
  .workspace {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    flex: 1;
    min-height: 0;
    border-top: 1px solid var(--color-border);
  }
  .inspecting {
    grid-template-columns: minmax(0, 1fr) minmax(358px, 44%);
  }
  .calls {
    min-height: 0;
    min-width: 0;
    display: grid;
    grid-template-rows: 44px 32px minmax(0, 1fr);
  }
  header {
    gap: 8px;
    padding-right: 12px;
  }
  header span,
  .time,
  .prompt,
  p {
    color: var(--color-muted);
  }
  header span {
    font-size: 12px;
  }
  label {
    margin-left: auto;
    gap: 7px;
    min-width: 0;
    color: var(--color-muted);
    width: min(55%, 282px);
  }
  input {
    padding: 5px 0;
    background: none;
    border: none;
    border-bottom: 1px solid transparent;
    font-size: 12px;
  }
  input:focus {
    border-color: var(--color-primary);
  }
  label button {
    padding: 3px;
    background: none;
    border: 0;
    min-height: 24px;
  }
  .row {
    display: grid;
    grid-template-columns: 96px minmax(90px, 1fr) 72px 0.74fr 0.74fr 0.95fr 1fr 2fr;
    gap: 12px;
    padding: 0 10px;
    align-items: center;
    text-align: left;
  }
  .inspecting .row {
    grid-template-columns: 92px minmax(80px, 1fr) 70px minmax(60px, 1.55fr);
  }
  .labels {
    background: var(--color-neutral);
    border-block: 1px solid var(--color-border-soft);
  }
  .entry {
    border: 0;
    border-bottom: 1px solid var(--color-border-row);
    background: none;
    width: 100%;
    height: 100%;
    border-radius: 0;
    font-size: 12px;
  }
  .entry:hover {
    background: var(--color-neutral-hover);
  }
  .entry[aria-pressed='true'] {
    background: color-mix(in srgb, var(--color-primary) 9%, var(--color-surface));
    box-shadow: inset 2px 0 var(--color-primary);
  }
  .number {
    text-align: right;
  }
  .cost {
    color: var(--color-primary);
  }
  .row span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .entry .mono {
    font-size: 11.5px;
  }
</style>
