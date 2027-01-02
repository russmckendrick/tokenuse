<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowUpRight, RefreshCw, X } from '@lucide/svelte';
  import { api } from './api';
  import QuickTrend from './charts/QuickTrend.svelte';
  import MiniTrend from './charts/MiniTrend.svelte';
  import ProviderIcon from './icons/ProviderIcon.svelte';
  import { toolColor } from './charts/colors';
  import { toolIndex } from './lib/toolIndex';
  import { reveal } from './motion';
  import type { LimitMetric, TraySnapshot } from './types';

  type UtilisationRow = { tool: string; limit: LimitMetric };

  let showTools: boolean | undefined;
  let snapshot: TraySnapshot | null = null;
  let error: string | null = null;
  let busy = false;
  let pollTimer: number | undefined;

  onMount(() => {
    void load();
    pollTimer = window.setInterval(() => void loadSilent(), 3000);
    window.addEventListener('keydown', handleKey);
    window.addEventListener('focus', loadSilent);

    return () => {
      if (pollTimer !== undefined) {
        window.clearInterval(pollTimer);
      }
      window.removeEventListener('keydown', handleKey);
      window.removeEventListener('focus', loadSilent);
    };
  });

  async function load(refresh = false) {
    busy = true;
    error = null;
    try {
      if (refresh) await api.refreshArchive();
      snapshot = await api.traySnapshot();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  let polling = false;
  async function loadSilent() {
    if (busy || polling || document.hidden || !document.hasFocus()) return;
    polling = true;
    try {
      const next = await api.traySnapshot();
      if (!busy) {
        snapshot = next;
        error = null;
      }
    } catch {
      // Keep the last good popover render during transient IPC errors.
    } finally {
      polling = false;
    }
  }

  function handleKey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      void api.hideTrayPopover();
    }
  }

  async function openFullApp() {
    await api.openMainWindow();
  }

  async function closePopover() {
    await api.hideTrayPopover();
  }

  function utilisationRows(snapshotValue: TraySnapshot): UtilisationRow[] {
    const rows: UtilisationRow[] = [];
    for (const section of snapshotValue.usage.sections) {
      for (const limit of section.limits) {
        if (!limit.stale) rows.push({ tool: section.tool, limit });
      }
    }
    return rows
      .sort((a, b) => b.limit.used - a.limit.used || a.tool.localeCompare(b.tool))
      .slice(0, 4);
  }

  $: limits = snapshot ? utilisationRows(snapshot) : [];
  $: tools = snapshot ? toolIndex(snapshot.usage.sections, '').rows.filter(row => row.usage.calls > 0) : [];
  $: activity = showTools ?? (!limits.length && tools.length > 0);

  function toolId(name: string, data: TraySnapshot) {
    return data.tools.find(option => option.label === name)?.value ?? '';
  }
</script>

<div class="quick" use:reveal={{ y: 4 }} aria-busy={busy}>
  {#if snapshot}
    {@const data = snapshot}
    {@const copy = data.copy}
    {@const d = copy.desktop}
    {@const m = copy.metrics}
    {@const summary = data.dashboard.summary}
    <header>
      <div class="brand">
        <svg width="16" height="21" viewBox="0 0 36 38" aria-hidden="true" fill="var(--color-primary)">
          {#each [16,24,34,27] as height,i}
            <rect x={i*9+1} y={36-height} width="6" {height} rx="1"/>
          {/each}
        </svg>
        <strong>{copy.brand.name}</strong>
        <span>{copy.periods.today}{data.sample ? ' · '+copy.status.sample_data : ''}</span>
      </div>
      <button aria-label={copy.actions.refresh} title={copy.actions.refresh} disabled={busy} onclick={()=>load(true)}>
        <RefreshCw size={15} class={busy ? 'spin' : ''}/>
      </button>
      <button aria-label={copy.actions.close} title={copy.actions.close} onclick={closePopover}><X size={17}/></button>
    </header>
    {#if error}<small role="alert">{error}</small>{/if}
    <div class="totals">
      <div class="spend">
        <span>{d.estimated} · {data.currency}</span>
        <strong class="mono">{summary.cost}</strong>
      </div>
      <div class="metrics" aria-label={copy.tray.summary_aria}>
        <div><span>{m.calls}</span><b>{summary.calls}</b><small>{summary.sessions} {m.sessions}</small></div>
        <div><span>{m.input}</span><b>{summary.input}</b><small>{summary.output} {m.output}</small></div>
        <div><span>{m.cache_hit}</span><b>{summary.cache_hit}</b><small>{summary.cached} {m.cached}</small></div>
      </div>
    </div>
    <QuickTrend hours={data.dashboard.activity_timeline} {copy}/>
    <div class="analysis-switch" role="group" aria-label={d.quick}>
      <button aria-pressed={!activity} onclick={()=>showTools=false}>{d.limits}</button>
      <button aria-pressed={activity} onclick={()=>showTools=true}>{d.quick_tools}</button>
    </div>
    <div class="details">
      {#if !activity}
        <section aria-label={d.limits}>
          <div class="rows">
            {#each limits as {tool,limit}}
              {@const used = Math.min(100,Math.max(0,limit.used))}
              {@const tone = used>=88?'var(--color-error)':used>=60?'var(--color-warning)':'var(--color-tertiary)'}
              <div class="limit" style:--tone={tone}>
                <div class="dial" role="meter" aria-label={tool+' '+limit.scope} aria-valuemin="0" aria-valuemax="100" aria-valuenow={used}
                  title={Math.round(used)+'% '+copy.usage.used_suffix}>
                  <svg width="38" height="38" viewBox="0 0 40 40" fill="none" aria-hidden="true">
                    <circle cx="20" cy="20" r="17.5" stroke="var(--color-bar-empty)" stroke-width="3"/>
                    <circle cx="20" cy="20" r="17.5" stroke="var(--tone)" stroke-width="3" pathLength="100" stroke-dasharray={used+' 100'} transform="rotate(-90 20 20)"/>
                  </svg>
                  <ProviderIcon kind="tool" id={toolId(tool,data)} size={16}/>
                </div>
                <div class="identity">
                  <strong>{tool}</strong>
                  <small>{[limit.scope === tool ? '' : limit.scope, limit.window].filter(Boolean).join(' · ')}</small>
                </div>
                <div class="remaining"><b>{limit.left}</b><small>{copy.modals.reset} {limit.reset}</small></div>
              </div>
            {:else}
              <p>{d.empty_limits}</p>
            {/each}
          </div>
        </section>
      {:else}
        <section aria-label={d.quick_tools}>
          <div class="rows">
            {#each tools as row,i}
              {@const id = toolId(row.tool,data)}
              <div class="tool">
                <ProviderIcon kind="tool" {id} size={18}/>
                <div class="identity">
                  <strong>{row.tool}</strong>
                  <small>{row.usage.calls.toLocaleString()} {m.calls}</small>
                </div>
                <div class="mini" style:color={toolColor(id,i)}>
                  <MiniTrend values={row.usage.hourly_tokens ?? row.usage.buckets}/>
                </div>
                <b>{row.usage.cost}</b>
              </div>
            {:else}
              <p>{d.quick_idle}</p>
            {/each}
          </div>
        </section>
      {/if}
    </div>
    <footer>
      <button onclick={openFullApp}>{d.quick_open}<ArrowUpRight size={15}/></button>
    </footer>
  {:else}
    <div class="loading">
      {#if error}
        <span role="alert">{error}</span>
        <button onclick={()=>load()}><RefreshCw size={16}/></button>
        <button onclick={closePopover}><X size={16}/></button>
      {:else}
        <RefreshCw size={20} class="spin"/>
      {/if}
    </div>
  {/if}
</div>

<style>
  .quick {
    --plot-height:118px;
    display:flex; flex-direction:column; gap:12px; padding:13px 19px;
    background:var(--color-surface); width:100%; height:100vh;
    overflow:auto; font-size:13px;
  }
  .quick > * { flex:none }
  header,.brand,.metrics,footer,.loading { display:flex; align-items:center; gap:8px }
  .brand { margin-right:auto; flex-wrap:wrap; gap:7px; min-width:0 }
  .brand strong { font-size:15px; letter-spacing:-.025em }
  .brand span { margin-left:4px }
  span,small,p { color:var(--color-muted); font-size:12px }
  header button { background:none; color:var(--color-muted); border:0; padding:5px; min-height:28px }
  header button:hover { color:var(--color-primary); background:var(--color-neutral-hover) }
  .totals { display:contents }
  .spend { display:flex; align-items:baseline; gap:6px 12px; flex-wrap:wrap }
  .spend strong { order:-1; font-size:38px; letter-spacing:-.075em; line-height:1.1; font-weight:530; overflow-wrap:anywhere }
  .metrics { order:1; gap:12px; align-items:flex-start; padding-block:2px }
  .metrics div { display:grid; gap:3px; flex:1; min-width:0; overflow-wrap:anywhere }
  b { font:520 14px var(--font-mono); letter-spacing:-.025em }
  .metrics b { font-size:18px; line-height:1.15; letter-spacing:-.05em }
  .metrics small { font-size:11px }
  .analysis-switch { order:2; width:100% }
  .analysis-switch button { flex:1 }
  .details { order:3; display:grid; grid-template-columns:1fr; flex:1 0 104px; min-height:0 }
  .details section { min-width:0; min-height:0; display:flex; flex-direction:column }
  .rows { overflow:auto; overscroll-behavior:contain }
  .limit,.tool { display:grid; gap:11px; align-items:center; padding:9px 0; min-height:56px }
  .limit { grid-template-columns:38px 1fr auto }
  .tool { grid-template-columns:18px 1fr minmax(42px,28%) minmax(60px,auto) }
  .dial { display:grid; place-items:center; position:relative; width:38px; height:38px }
  .dial svg { position:absolute; inset:0 }
  .identity,.remaining { display:grid; gap:2px; overflow-wrap:anywhere; min-width:0 }
  .remaining,.tool b { text-align:right }
  .remaining b { color:var(--tone) }
  .rows small { font-size:11px }
  .mini { height:28px }
  footer { order:4; justify-content:flex-end }
  footer button { width:100%; min-height:34px; font-weight:560; padding:5px 10px; color:var(--color-primary); font-size:12px }

  .loading { justify-content:center; min-height:110px }
  [role=alert] { color:var(--color-error); overflow-wrap:anywhere }
  @media(prefers-reduced-motion:no-preference) {
    .quick :global(.spin) { animation:quick-spin 1s linear infinite }
    @keyframes quick-spin { to { transform:rotate(360deg) } }
  }
</style>
