<script lang="ts" module>
  const positions = new Map<string, { scope: string; top: number; pinned: number }>();
</script>

<script lang="ts">
  import { ChevronRight, Terminal, Server, Wrench } from '@lucide/svelte';
  import type { CopyDeck, DashboardData, ToolPageData } from '../types';
  import { count, rankLabel } from '../format';
  import { percent } from '../lib/flowData';
  import { breakdown, leaves, type RankItem, type Ranking } from '../lib/rankData';
  import { seriesColor } from '../charts/colors';
  import RankChart from '../charts/RankChart.svelte';
  import WindowedList from './WindowedList.svelte';
  import { untrack } from 'svelte';

  let { page = 'analytics', mode, dashboard, copy, scope, openProject, openModel, openSession }: {
    page?: string; mode: Ranking; dashboard: DashboardData | ToolPageData['dashboard']; copy: CopyDeck; scope: string;
    openProject?: (name:string)=>void;
    openModel?: (id:string,name:string)=>void;
    openSession?: (id:string)=>void;
  } = $props();

  const d = $derived(copy.desktop);
  const { items, total, columns, commands } = $derived(breakdown(dashboard,mode,copy));
  const caption = $derived(commands ? d.chart_invocation_share : d.chart_share);
  const unit = $derived(commands ? d.chart_invocations : copy.metrics.calls);
  const rings = $derived(mode==='by_activity');
  const memoryKey = $derived(page+':'+mode);
  const remembered = untrack(() => {
    const previous = positions.get(memoryKey);
    return previous?.scope === scope ? previous : { pinned: 0, top: 0 };
  });
  let pinned = $state(remembered.pinned);
  let hover = $state<number|null>(null);
  let list = $state<WindowedList>();
  const rest = $derived(leaves(items).find(p=>p.index===-1));
  const focus = $derived(hover ?? (items[pinned] || (pinned===-1 && rest) ? pinned : 0));
  const selected: RankItem = $derived(items[focus] ?? { label: d.chart_rest, calls: rest?.calls ?? 0 });
  const Icon = $derived(mode==='commands'?Terminal:mode==='mcp_servers'?Server:Wrench);

  function color(i:number) {
    return i<0 || items[i]?.remainder ? 'var(--color-muted-2)' : seriesColor(i);
  }
  function choose(i:number) {
    pinned=i;
    positions.set(memoryKey,{ scope, top: positions.get(memoryKey)?.scope===scope ? positions.get(memoryKey)!.top : 0, pinned });
    const row=items[i];
    if (!row?.target) {
      if (i>=0) list?.reveal(i);
      return;
    }
    if (mode==='sessions') openSession?.(row.target);
    else if (mode==='models') openModel?.(row.target,row.label);
    else openProject?.(row.target);
  }
</script>

{#if items.length}
  <section class="explorer" class:commands class:extra={columns.length>0} class:empty={!total}>
    {#if total}
      <div class="graphic">
        <div class="readout" style:--ink={color(focus)}>
          <div>
            <small>{rings?copy.categories.heading:caption}</small>
            <strong title={selected.label}>{selected.label}</strong>
          </div>
          <div class="value">
            <small>{count(selected.calls)} {d.of} {count(total)} {unit}</small>
            <b class="mono">{rings ? selected.cost : percent(selected.calls,total)}</b>
          </div>
        </div>
        <RankChart {items} {total} {rings} {focus} {color} {copy} preview={i=>hover=i} {choose}/>
      </div>
    {/if}
    <div class="ranking">
      <div class="line labels">
        <span>{d.chart_ranked}</span>
        {#each columns as column}<span>{column}</span>{/each}
        {#if !commands}<span>{copy.metrics.cost}</span>{/if}
        <span>{unit}</span>
        <span>{caption}</span>
      </div>
      <WindowedList bind:this={list} length={items.length} height={52} label={d.chart_ranked}
        initial={remembered.top}
        remember={top=>positions.set(memoryKey,{scope,top,pinned})}>
        {#snippet row(i,arrow)}
          {@const item=items[i]}
          <button class="line" class:active={focus===i} style:--ink={color(i)}
            title={[item.label,item.detail,item.value!=null?rankLabel(copy.timeline.relative_rank,item.value):''].filter(Boolean).join(' · ')}
            onpointerenter={()=>hover=i} onpointerleave={()=>hover=null} onfocus={()=>hover=i} onblur={()=>hover=null}
            onkeydown={arrow} onclick={()=>choose(i)}>
            <span class="identity">
              {#if commands && !item.remainder}<Icon size={16}/>{:else}<i></i>{/if}
              <span><strong>{item.label}</strong>{#if item.detail}<small>{item.detail}</small>{/if}</span>
            </span>
            {#each columns as column,j}<span title={column}>{item.extra?.[j]??'—'}</span>{/each}
            {#if !commands}<span title={item.cost}>{item.cost??'—'}</span>{/if}
            <span>{count(item.calls)}</span>
            <span class="share">
              {percent(item.calls,total)}
              <span class="meter"><i style:width={100*item.calls/(total||1)+'%'}></i></span>
            </span>
            {#if item.target}<ChevronRight size={15}/>{/if}
          </button>
        {/snippet}
      </WindowedList>
    </div>
  </section>
{:else}
  <p class="analysis-placeholder">{copy.empty.no_rows}</p>
{/if}

<style>
  .explorer { display:grid; grid-template-columns:minmax(0,1fr) minmax(400px,48%); gap:clamp(24px,3vw,60px); --extra: ; --cost:minmax(70px,.85fr); --height:clamp(360px,calc(100vh - 402px),610px) }
  .explorer.extra { grid-template-columns:minmax(0,1fr) minmax(510px,54%); --extra:minmax(48px,.56fr) minmax(68px,.75fr) }
  .explorer.empty { grid-template-columns:1fr }
  .graphic { min-width:0; height:var(--height); display:grid; grid-template-rows:auto minmax(0,1fr); gap:18px }
  .readout { display:flex; align-items:center; justify-content:space-between; gap:12px; border-top:1px solid var(--color-border-soft); padding-top:16px }
  .readout div { display:grid; gap:4px; min-width:0 }
  small { font:450 11px var(--font-ui); line-height:1.4; color:var(--color-muted) }
  .readout strong, .readout b { font-size:clamp(18px,1.6vw,30px); line-height:1.12; font-weight:560; letter-spacing:-.045em }
  .readout b { color:var(--ink) }
  .readout .value { text-align:right; flex:none }
  .ranking { min-width:0; display:grid; align-self:start; grid-template-rows:34px minmax(0,1fr); max-height:var(--height) }
  .line { width:100%; display:grid; align-items:center; text-align:right; grid-template-columns:minmax(0,1.8fr) var(--extra) var(--cost) minmax(44px,.6fr) minmax(65px,.85fr) 12px; gap:clamp(6px,.8vw,16px); padding:0 8px; border:0; border-bottom:1px solid var(--color-border-row); border-radius:0; font:12px var(--font-mono); background:none }
  .commands .line { grid-template-columns:minmax(0,1.4fr) minmax(78px,.75fr) minmax(94px,1fr) 12px }
  .line > :first-child { text-align:left }
  .labels { background:var(--color-neutral); color:var(--color-muted); font:500 11px var(--font-ui) }
  .line span, strong, small { white-space:nowrap; overflow:hidden; text-overflow:ellipsis }
  button { height:52px }
  button.active { background:color-mix(in srgb,var(--ink) 9%,transparent); box-shadow:inset 2px 0 var(--ink) }
  button:focus-visible { outline-color:var(--ink) }
  .identity { display:flex; align-items:center; gap:10px; padding-left:4px; color:var(--ink) }
  .identity > :global(svg) { flex:none }
  .identity i { width:9px; height:9px; flex:none; background:var(--ink) }
  .identity span { display:grid; gap:2px }
  .identity strong { color:var(--color-on-surface); font:530 13px var(--font-ui) }
  .commands strong { font-family:var(--font-mono) }
  .share { display:grid; gap:5px; color:var(--ink) }
  .meter { height:4px; background:var(--color-bar-empty) }
  .meter i { display:block; height:100%; background:var(--ink) }
  button > :global(svg) { color:var(--color-muted) }
  @media (max-width:1220px) {
    .explorer.extra { grid-template-columns:1fr; gap:16px }
    .extra .graphic { height:280px }
  }
  @media (max-width:1080px) {
    .explorer { gap:16px; grid-template-columns:minmax(0,1fr) minmax(380px,47%) }
    .commands.explorer { grid-template-columns:minmax(0,1fr) minmax(355px,45%) }
  }
</style>
