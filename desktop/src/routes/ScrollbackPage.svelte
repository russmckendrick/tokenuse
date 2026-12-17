<script lang="ts" module>
  const stamp = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });
</script>
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { ChevronDown, ChevronRight, Folder, Info, Search } from '@lucide/svelte';
  import { api } from '../api';
  import { toolColor } from '../charts/colors';
  import FocusTrend from '../charts/FocusTrend.svelte';
  import IndexHeader from '../components/IndexHeader.svelte';
  import QueryStatus from '../components/QueryStatus.svelte';
  import WindowedList from '../components/WindowedList.svelte';
  import { count } from '../format';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import { archive, scrollback } from '../lib/scrollback.svelte';
  import { browseTranscripts } from '../lib/transcriptIndex';
  import type { DesktopSnapshot, ScrollbackResults, TranscriptBucket } from '../types';

  let { snapshot, openSession }: { snapshot: DesktopSnapshot; openSession: (key: string) => void } = $props();
  let header: IndexHeader;
  const copy = $derived(snapshot.copy),
    d = $derived(copy.desktop),
    text = $derived(copy.scrollback);
  const sample = $derived(snapshot.source === 'sample');
  const generation = $derived(JSON.stringify([snapshot.source, snapshot.data_generation]));
  const query = $derived(scrollback.query.trim());
  const scope = $derived(JSON.stringify([scrollback.tool, scrollback.project, query]));
  const resultKey = $derived(JSON.stringify([scope, generation, snapshot.currency]));
  let buckets = $state.raw<TranscriptBucket[] | null>(null);
  let results = $state.raw<ScrollbackResults | null>(null);
  let indexError = $state(''),
    searchError = $state('');
  let attempt = $state(0),
    submit = $state(0);
  const short = $derived(query.length === 1 && scrollback.submitted !== query);
  const tools = $derived(snapshot.tools.filter((t) => t.value !== 'all'));
  const projects = $derived(
    [...new Map(buckets?.map((b) => [b.project, b.label])).entries()].sort((a, b) => a[1].localeCompare(b[1]))
  );
  const browse = $derived(browseTranscripts(buckets ?? [], scrollback.tool, scrollback.project));
  const largest = $derived(Math.max(1, ...(results?.sessions.map((s) => s.match_count) ?? [])));
  const toolName = (id: string) => tools.find((t) => t.value === id)?.label ?? id;
  const errorText = (err: unknown) =>
    text.error.replace('{error}', () => (err instanceof Error ? err.message : String(err)));

  export function focus() {
    header.focus();
  }
  export function dismiss() {
    if (!scrollback.query) return false;
    scrollback.query = '';
    focus();
    return true;
  }
  onMount(() => {
    if (!scrollback.query) focus();
  });

  $effect(() => {
    const requested = generation;
    attempt;
    if (archive.generation === requested && archive.buckets) {
      buckets = archive.buckets;
      return;
    }
    archive.results = null;
    archive.buckets = null;
    buckets = null;
    indexError = '';
    let active = true;
    void api
      .getTranscriptIndex()
      .then((data) => {
        if (!active) return;
        archive.generation = requested;
        archive.buckets = buckets = data;
        if (scrollback.project && !data.some((b) => b.project === scrollback.project)) scrollback.project = '';
      })
      .catch((err) => {
        if (active) indexError = errorText(err);
      });
    return () => {
      active = false;
    };
  });

  // Enter bypasses the typing debounce, as do changes to either filter.
  let previousQuery = '',
    previousSubmit = 0;
  $effect(() => {
    const requested = resultKey;
    const term = query;
    const immediate = previousSubmit !== submit;
    const typing = previousQuery !== term;
    previousSubmit = submit;
    previousQuery = term;
    if (untrack(() => scrollback.scope) !== scope) {
      scrollback.scope = scope;
      scrollback.top = 0;
    }
    if (scrollback.submitted !== term) scrollback.submitted = '';
    results = null;
    searchError = '';
    if (!term || short) {
      archive.results = null;
      return;
    }
    if (!immediate && archive.resultKey === requested && archive.results) {
      results = archive.results;
      return;
    }
    const args = { query: term, tool: scrollback.tool || null, project: scrollback.project || null };
    let active = true;
    const timer = setTimeout(
      () => {
        void api
          .searchTranscripts(args)
          .then((data) => {
            if (!active) return;
            archive.resultKey = requested;
            archive.results = results = data;
          })
          .catch((err) => {
            if (active) searchError = errorText(err);
          });
      },
      typing && !immediate ? 300 : 0
    );
    return () => {
      active = false;
      clearTimeout(timer);
    };
  });
  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      scrollback.submitted = query;
      submit++;
    }
  }
  function restore(node: HTMLDivElement) {
    node.scrollTop = scrollback.top;
  }
</script>

<section class="archive">
  <IndexHeader bind:this={header} title={d.scrollback} length={query && !short ? results?.total_sessions : browse.rows.length}
    placeholder={d.search_archive} bind:query={scrollback.query} {onkeydown}>
    {#snippet controls()}
      <label>
        <select bind:value={scrollback.tool} aria-label={copy.filters.tool}>
          <option value="">{d.all_tools}</option>
          {#each tools as tool (tool.value)}<option value={tool.value}>{tool.label}</option>{/each}
        </select>
        <ChevronDown size={14}/>
      </label>
      <label>
        <select bind:value={scrollback.project} aria-label={copy.tables.project} title={scrollback.project||d.archive_projects}>
          <option value="">{d.archive_projects}</option>
          {#each projects as [id,label] (id)}<option value={id}>{label}</option>{/each}
        </select>
        <ChevronDown size={14}/>
      </label>
    {/snippet}
  </IndexHeader>
  {#if sample}<p>{d.archive_sample}</p>{/if}
  {#if query&&!short}
    {#if searchError}
      <QueryStatus {copy} error={searchError} retry={()=>submit++}/>
    {:else if !results}
      <p role="status" aria-busy="true"><Search size={16}/>{d.archive_searching}</p>
    {:else if !results.sessions.length}
      <p role="status"><Search size={16}/>{d.archive_no_match}<button onclick={dismiss}>{d.clear}</button></p>
    {:else}
      <div class="head results">
        <strong>{d.archive_results}</strong>
        <small role="status">{text.result_count.replace('{shown}',count(results.sessions.length)).replace('{total}',count(results.total_sessions))}</small>
      </div>
      <div class="groups" use:restore onscroll={e=>scrollback.top=e.currentTarget.scrollTop}>
        {#each results.sessions as session (session.key)}
          {@const extra=session.match_count-session.matches.length}
          {@const latest=Date.parse(session.last_timestamp??'')}
          <button class="result" style:--ink={toolColor(session.tool)} disabled={sample} onclick={()=>openSession(session.key)}>
            <span class="group-title">
              <span class="tool"><ProviderIcon id={session.tool} kind="tool" size={16}/>{toolName(session.tool)}</span>
              <strong class="name" title={session.project}>{session.project.split(/[\\/]/).filter(Boolean).at(-1)||session.project}</strong>
              {#if session.prompt_only}<small>{text.prompt_only_badge}</small>{/if}
              <small>{Number.isFinite(latest)?stamp.format(latest):'—'}</small>
              <span class="mono">{session.cost}</span>
              <span class="hits">{d.archive_matches} <b class="mono">{count(session.match_count)}</b>
                <i style:width={session.match_count/largest*100+'%'}></i>
              </span>
              {#if !sample}<ChevronRight size={14}/>{/if}
            </span>
            {#each session.matches as match (match.dedup_key+match.role)}
              <span class="quote">
                <small>{match.role==='user'?text.role_user:text.role_assistant}</small>
                <span>{#each match.snippet as part}{#if part.hit}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}</span>
              </span>
            {/each}
            {#if extra>0}<small class="more">{text.more_matches.replace('{count}',count(extra))}</small>{/if}
          </button>
        {/each}
      </div>
    {/if}
  {:else if !buckets}
    <QueryStatus {copy} error={indexError} retry={()=>attempt++}/>
  {:else if !browse.rows.length}
    <p role="status"><Search size={16}/>{buckets.length?d.archive_scope_empty:d.archive_empty}
      {#if scrollback.tool||scrollback.project}<button onclick={()=>{scrollback.tool='';scrollback.project=''}}>{d.clear}</button>{/if}
    </p>
  {:else}
    {#if short}<p role="status">{d.archive_hint}</p>{/if}
    <FocusTrend labels={browse.labels} values={browse.values} format={count} {copy} ramp="orchid"
      series={browse.series.map(r=>({label:toolName(r.tool),history:r.history,ink:toolColor(r.tool)}))}
      total={count(browse.entries)} label={d.archive_entries}>
      <span class="context">
        <b class="mono">{count(browse.projects)}</b> {browse.projects===1?copy.tables.project:copy.nav.projects}
        · <b class="mono">{count(browse.tools)}</b> {browse.tools===1?copy.filters.tool:copy.nav.tools}
      </span>
    </FocusTrend>
    <div class="row head">
      <span>{copy.tables.project}</span><span>{copy.filters.tool}</span>
      <span class="hours-label" title={d.archive_guide}>{d.archive_hours} <Info size={12}/></span>
      <span class="numeric">{d.archive_entries}</span>
      <span class="numeric">{d.archive_recent}</span>
    </div>
    {#key scope}
      <WindowedList length={browse.rows.length} height={49} label={d.archive_sessions}
        initial={scope===scrollback.scope?scrollback.top:0} remember={top=>scrollback.top=top}>
        {#snippet row(i:number,arrow:(e:KeyboardEvent)=>void)}
          {@const session=browse.rows[i]}
          {@const peak=Math.max(...session.hours)}
          {@const hours=session.hours.flatMap((n,h)=>n?[String(h).padStart(2,'0')+':00 · '+count(n)]:[]).join('\n')}
          <button class="row" disabled={sample} onclick={()=>openSession(session.key)} onkeydown={arrow}
            style:--ink={toolColor(session.tool)}>
            <span class="project">
              <Folder size={16}/>
              <span class="name" title={session.project}><strong>{session.label}</strong>
              {#if session.prompt_only}<small>{text.prompt_only_badge}</small>{/if}</span>
            </span>
            <span class="tool"><ProviderIcon id={session.tool} kind="tool" size={16}/>{toolName(session.tool)}</span>
            <span class="hours" title={hours}>
              <span class="sr-only">{hours}</span>
              {#each session.hours as n}
                <i class:used={n>0} style:opacity={n?0.38+0.62*Math.sqrt(n/peak):1}></i>
              {/each}
            </span>
            <span class="numeric mono">{count(session.entries)}</span>
            <span class="date numeric">{session.latest!==null?stamp.format(session.latest):'—'}</span>
            {#if !sample}<ChevronRight size={14}/>{/if}
          </button>
        {/snippet}
      </WindowedList>
    {/key}
  {/if}
</section>

<style>
  .archive {
    height: 100%;
    display: flex;
    flex-direction: column;
    container-type: inline-size;
  }
  .archive > :global(header),
  .archive > :global(.focus-trend),
  .head {
    flex: none;
  }
  label {
    position: relative;
    min-width: 0;
  }
  label :global(svg) {
    position: absolute;
    right: 9px;
    top: 9px;
    color: var(--color-muted);
    pointer-events: none;
  }
  select {
    min-height: 32px;
    padding-block: 5px;
    background: var(--color-neutral);
    text-overflow: ellipsis;
    font-size: 12px;
  }
  .context,
  small,
  p,
  .date,
  .quote,
  .head {
    color: var(--color-muted);
  }
  .context {
    font-size: 12px;
    font-weight: 450;
  }
  .context b {
    color: var(--color-on-surface);
    margin-right: 3px;
  }
  p,
  .tool,
  .project,
  .hours-label,
  .group-title,
  .results {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  p {
    padding: 10px 0;
    margin: 0;
  }
  .tool,
  .project {
    min-width: 0;
    white-space: nowrap;
  }
  .project :global(svg) {
    flex: none;
    color: var(--color-muted);
  }
  .name,
  .name strong {
    display: block;
    min-width: 0;
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow: hidden;
  }
  strong,
  b {
    font-weight: 550;
  }
  button.row,
  .result {
    display: grid;
    align-items: center;
    justify-content: stretch;
    min-height: 0;
    border: 0;
    border-radius: 0;
    background: none;
    width: 100%;
    text-align: left;
    font-size: 12px;
    cursor: pointer;
  }
  button:is(.row, .result):disabled {
    opacity: 1;
    cursor: default;
  }
  .row,
  .head,
  .result {
    padding: 0 9px;
    border-bottom: 1px solid var(--color-border-row);
  }
  .row {
    display: grid;
    grid-template-columns:
      minmax(126px, 1.55fr) minmax(102px, 0.84fr) minmax(110px, 1.4fr) minmax(92px, 0.62fr)
      minmax(142px, 1fr) 15px;
    align-items: center;
  }
  .row,
  button.row {
    gap: clamp(10px, 2.1cqw, 38px);
  }
  button.row,
  .result {
    border-bottom: 1px solid var(--color-border-row);
  }
  button.row {
    height: 100%;
  }
  .name {
    font-size: 13px;
  }
  small,
  .head {
    font-size: 11px;
  }
  .head {
    font-weight: 500;
    line-height: 36px;
  }
  .numeric {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .row > :global(svg),
  .group-title > :global(svg) {
    color: var(--color-muted-2);
  }
  .hours {
    display: grid;
    grid-template-columns: repeat(24, 1fr);
    gap: 2px;
    height: 14px;
  }
  i {
    background: var(--color-bar-empty);
  }
  i.used,
  .hits i {
    background: var(--ink);
  }
  .groups {
    overflow: auto;
    min-height: 0;
  }
  .results {
    justify-content: space-between;
    border-top: 1px solid var(--color-border);
  }
  .results strong {
    font-size: 13px;
    color: var(--color-on-surface);
  }
  .result {
    padding: 13px 9px;
    gap: 5px;
    grid-template-columns: minmax(0, 1fr);
  }
  .group-title {
    gap: 16px;
    padding-bottom: 5px;
    white-space: nowrap;
  }
  .group-title strong {
    flex: 1;
  }
  .hits {
    position: relative;
    font-size: 11px;
    color: var(--color-muted);
    padding: 4px 0;
  }
  .hits b {
    font-size: 12px;
    color: var(--ink);
    margin-left: 4px;
  }
  .hits i {
    position: absolute;
    bottom: 0;
    right: 0;
    height: 2px;
  }
  .quote {
    display: grid;
    grid-template-columns: 82px minmax(0, 1fr);
    align-items: baseline;
    line-height: 1.5;
  }
  .quote > span {
    overflow-wrap: anywhere;
  }
  .more {
    margin-left: 90px;
  }
  mark {
    background: color-mix(in srgb, var(--color-primary) 12%, transparent);
    color: var(--color-primary);
    font-weight: 600;
  }
  button:is(.row, .result):enabled:is(:hover, :focus-visible) {
    background: var(--color-neutral-hover);
  }
  button:enabled:is(:hover, :focus-visible) .name {
    color: var(--color-primary);
  }
  @container (max-width:800px) {
    .group-title {
      gap: 9px;
    }
    .row,
    .head,
    .result {
      padding-inline: 3px;
    }
    .hours {
      gap: 1px;
    }
  }
</style>
