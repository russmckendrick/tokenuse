<script lang="ts" module>
  import type { LaneMetric } from '../lib/insights';
  const remembered = { scope:'', day:null as string|null, minute:0, top:0, metric:'sessions' as LaneMetric };
</script>
<script lang="ts">
  import { area, curveBumpX } from 'd3';
  import { CalendarDays, ChevronLeft, ChevronRight } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { api } from '../api';
  import { nearest, parallelMinutes, sessionLanes } from '../lib/insights';
  import { money, sum } from '../lib/flowData';
  import { chartDate, ticks } from '../lib/chartMath';
  import { seriesColor } from '../charts/colors';
  import PlotCursor from '../charts/PlotCursor.svelte';
  import QueryStatus from '../components/QueryStatus.svelte';
  import WindowedList from '../components/WindowedList.svelte';
  import { reveal } from '../motion';
  import type { DayReplay, DesktopSnapshot } from '../types';

  let { snapshot, openSession }: {snapshot:DesktopSnapshot; openSession:(key:string)=>void} = $props();
  const copy = $derived(snapshot.copy);
  const d = $derived(copy.desktop);
  const scope = untrack(()=>JSON.stringify([snapshot.period,snapshot.source,snapshot.tool,snapshot.project.identity]));
  if (scope !== remembered.scope) Object.assign(remembered,{scope,day:null,minute:0,top:0,metric:'sessions'});
  const clock = new Intl.DateTimeFormat(undefined,{hour:'2-digit',minute:'2-digit',hourCycle:'h23'});
  const time = (t:number)=>clock.format(t*1000);
  let data = $state.raw<DayReplay>();
  let error = $state('');
  let pinned = $state(0);
  let hover = $state<number|null>(null);
  const index = $derived(hover??pinned);
  let width = $state(800);
  let list = $state<WindowedList>();
  const result = $derived(parallelMinutes(data!));
  const points = $derived(result.active);
  const times = $derived(points.map(m=>m.time));
  const current = $derived(points[index]);
  const peak = $derived(points[result.peak]);
  const span = $derived(times.at(-1)!-times[0]);
  const x = (t:number)=>span?10+(width-20)*(t-times[0])/span:width/2;
  const metrics = ['sessions','calls','spend'] as const;
  let metric = $state<LaneMetric>(remembered.metric);
  const measure = (point: typeof current) => metric==='sessions' ? point.sessions.size : point[metric];
  const high = $derived(Math.max(...points.map(measure)));
  const y = (n:number)=>206-190*n/(high||1);
  const lanes = $derived(sessionLanes(points,metric));
  let highlight = $state('');
  const ribbons = $derived.by(() => {
    const half = span ? Math.min(9, (width-20)*30/span) : 9;
    const shape = area<{x:number;lower:number;upper:number}>()
      .x(p=>p.x)
      .y0(p=>y(p.lower))
      .y1(p=>y(p.upper))
      .curve(curveBumpX);
    return Array.from(lanes, ([id,lane]) => {
      const path = lane.runs.map(run=>{
        const samples = run.map(p=>({...p,x:x(p.time)}));
        const first = samples[0], last = samples.at(-1)!;
        if (first.upper>first.lower) samples.unshift({...first,x:first.x-half});
        if (last.upper>last.lower) samples.push({...last,x:last.x+half});
        return shape(samples);
      }).join('');
      return {id, path, series:lane.series%8};
    });
  });
  const overlapIndex = $derived(result.overlaps.findIndex(i=>i>=index));
  const entries = $derived(Array.from(current.sessions,([id,rows])=>({
    id, rows, stats:sum(rows), lane:lanes.get(id)!,
    projects:[...new Set(rows.map(r=>data!.entities[r.ids[0]].label))].join(', '),
    models:[...new Set(rows.map(r=>data!.entities[r.ids[2]].label))].join(', ')
  })).sort((a,b)=>b.stats.spend-a.stats.spend));
  let request = 0;
  $effect(()=>()=>{request++});
  async function load(day:string|null, restore = false) {
    const token = ++request;
    error = '';
    highlight = '';
    hover = null;
    data = undefined;
    try {
      const next = await api.getDayReplay(day,true);
      if (token!==request) return;
      if (day && !next.days.includes(day)) {
        await load(null);
        return;
      }
      data = next;
      const prior = restore ? points.findIndex(m=>m.time===remembered.minute) : -1;
      pinned = prior<0 ? result.peak : prior;
      remembered.day = next.day;
      remembered.minute = current?.time??0;
      if (prior<0) remembered.top=0;
    } catch (e) { if (token===request) error=String(e); }
  }
  void load(remembered.day,true);

  function select(i:number) {
    if (pinned===i) return;
    highlight='';
    pinned=i;
    remembered.minute=points[i].time;
    list?.reset();
  }
</script>

{#if !data}
  <QueryStatus {copy} {error} retry={()=>load(remembered.day,true)}/>
{:else if !data.day}
  <p>{d.overlap_empty}</p>
{:else}
  {@const day=data}
  <section use:reveal>
    <header>
      {#if points.length}
        <div class="peak">
          <span>{d.parallel_peak}</span>
          <strong class="mono">{peak.sessions.size}</strong>
          <b class="mono">{time(peak.time)}</b>
        </div>
        <div class="facts">
          <span>{d.overlap_minutes} <b>{result.overlaps.length} / {points.length}</b></span>
          <span>{d.overlap_spend} <b>{money(day,result.spend)}</b></span>
          <span>{copy.metrics.sessions} <b>{lanes.size}</b></span>
        </div>
      {/if}
      <div class="picker">
      <label><CalendarDays size={15}/>
        <select aria-label={d.replay_date} value={day.day} onchange={e=>load(e.currentTarget.value)}>
          {#each day.days as date}<option value={date}>{chartDate(date)}</option>{/each}
        </select>
      </label>
      {#if points.length}
        <div class="analysis-switch" role="group" aria-label={d.parallel}>
          {#each metrics as key}
            <button aria-pressed={key===metric} onclick={()=>{metric=key; remembered.metric=key}}>
              {key==='spend'?copy.metrics.cost:copy.metrics[key]}
            </button>
          {/each}
        </div>
      {/if}
      </div>
    </header>
    {#if !points.length}
      <p>{d.overlap_empty}</p>
    {:else}
      {@const top=y(measure(current))}
      {@const prev = result.overlaps[(overlapIndex<0 ? result.overlaps.length : overlapIndex)-1]}
      {@const next = result.overlaps.find(i=>i>index)}
      <div class="plot" class:money={metric==='spend'} bind:clientWidth={width}>
        <svg width="100%" height="238" aria-hidden="true">
          <defs>
            {#each Array.from({length:8},(_,i)=>i) as i}
              <linearGradient id={'lane-'+i} x1="0" y1="0" x2="0" y2="1">
                <stop stop-color={seriesColor(i)}/>
                <stop offset=".15" stop-color={seriesColor(i)} stop-opacity=".9"/>
                <stop offset="1" stop-color={seriesColor(i)} stop-opacity=".46"/>
              </linearGradient>
            {/each}
          </defs>
          {#each metric==='spend' && high ? [0,high*.25,high*.5,high*.75,high] : ticks(high+1,430,82) as n}
            <line x1="0" x2={width} y1={y(n)} y2={y(n)} stroke="var(--chart-grid)"/>
            <text x="-8" y={y(n)+4} text-anchor="end">{metric==='spend'?money(day,n):n}</text>
          {/each}
          {#each ticks(span/60+1,width,86) as offset}
            <text x={x(times[0]+offset*60)} y="229" text-anchor={span===0?'middle':offset===0?'start':offset*60===span?'end':'middle'}>{time(times[0]+offset*60)}</text>
          {/each}
          {#each ribbons as ribbon}
            <path d={ribbon.path} fill={'url(#lane-'+ribbon.series+')'}
              opacity={!highlight || ribbon.id===highlight ? 1 : .24}/>
          {/each}
          <line x1={x(current.time)} x2={x(current.time)} y1="4" y2="206" stroke="var(--color-on-surface)" stroke-dasharray="2 3"/>
          <circle cx={x(current.time)} cy={top} r="11" fill="var(--color-on-surface)" opacity=".2"/>
          <circle cx={x(current.time)} cy={top} r="5" stroke="var(--color-surface)" stroke-width="2" fill="var(--color-on-surface)"/>
        </svg>
        <PlotCursor length={points.length} selected={pinned} label={d.active_minute} preview={i=>hover=i}
          describe={i=>time(points[i].time)+' · '+copy.metrics.sessions+' '+points[i].sessions.size+' · '+copy.metrics.calls+' '+points[i].calls+' · '+money(day,points[i].spend)}
          position={ratio=>nearest(times,times[0]+span*(ratio*width-10)/Math.max(1,width-20))} {select}/>
      </div>
      <div class="controls">
        <b class="mono">{time(current.time)}</b>
        <span>{copy.metrics.sessions} {current.sessions.size} · {copy.metrics.calls} {current.calls} · {money(day,current.spend)}</span>
        <button title={d.previous_peak} aria-label={d.previous_peak} disabled={prev===undefined} onclick={()=>select(prev!)}><ChevronLeft size={15}/></button>
        <button onclick={()=>select(result.peak)}>{d.parallel_peak}</button>
        <button title={d.next_peak} aria-label={d.next_peak} disabled={next===undefined} onclick={()=>select(next!)}><ChevronRight size={15}/></button>
      </div>
      <div class="columns labels">
        <span>{copy.tables.project}</span><span>{copy.filters.tool}</span><span>{copy.tables.model}</span>
        <span>{d.replay_minutes}</span><span>{copy.metrics.calls}</span><span>{copy.metrics.cost}</span>
      </div>
      <div class="list" style:height={Math.min(entries.length,9)*42+'px'}>
        <WindowedList bind:this={list} length={entries.length} height={42} label={d.parallel}
          initial={remembered.top} remember={top=>remembered.top=top}>
          {#snippet row(i:number,arrow:(e:KeyboardEvent)=>void)}
            {@const entry=entries[i]}
            <button class="columns" style:--tone={seriesColor(entry.lane.series%8)}
              onpointerenter={()=>highlight=entry.id} onpointerleave={()=>highlight=''}
              onfocus={()=>highlight=entry.id} onblur={()=>highlight=''} disabled={snapshot.source==='sample'}
              onkeydown={arrow} onclick={()=>openSession(entry.id)}>
              <span title={entry.projects}>{entry.projects}</span><span>{day.entities[entry.rows[0].ids[1]].label}</span>
              <span title={entry.models}>{entry.models}</span>
              <svg width="100%" height="22" aria-hidden="true">
                <rect y="10" width="100%" height="2" fill="var(--color-bar-empty)"/>
                {#each entry.lane.times as t}
                  <rect x={x(t)/width*100+'%'} width="2" y={t===current.time?1:5} height={t===current.time?20:12} fill="var(--tone)"/>
                {/each}
              </svg>
              <span class="mono">{entry.stats.calls}</span><span class="mono">{money(day,entry.stats.spend)}</span>
              {#if snapshot.source==='live'}<ChevronRight size={14}/>{/if}
            </button>
          {/snippet}
        </WindowedList>
      </div>
      <p>{d.parallel_hint} {high===1?d.parallel_single:''}</p>
      {#if snapshot.source==='sample'}<p>{d.sample_graph}</p>{/if}
    {/if}
  </section>
{/if}

<style>
  section { container-type:inline-size }
  header,label,.controls { display:flex; align-items:center; gap:9px }
  header { gap:clamp(16px,5cqw,65px); margin:25px 0 16px; flex-wrap:wrap }
  .picker { display:grid; justify-items:end; gap:9px; margin-left:auto }
  .peak { display:grid; grid-template-columns:auto auto; align-items:center; column-gap:18px }
  .peak span { grid-column:span 2; font-size:13px; color:var(--color-muted) }
  .peak strong { font-size:clamp(48px,6cqw,72px); font-weight:530; letter-spacing:-.08em; line-height:1.1 }
  .peak b,.controls b { color:var(--color-primary); font-weight:500; font-size:22px; letter-spacing:-.045em }
  .facts { display:grid; gap:6px; color:var(--color-muted); font-size:12px }
  @container(max-width:820px) {
    header { gap:12px }
    .picker button { padding-inline:6px }
  }
  .facts b { float:right; padding-left:24px; color:var(--color-on-surface); font:500 13px var(--font-mono) }
  select { appearance:auto; padding:6px; background:var(--color-neutral); border:1px solid var(--color-border); border-radius:3px; color:inherit }
  .controls { flex-wrap:wrap; gap:6px; margin:20px 0 10px }
  .controls span { margin-right:auto; padding-left:10px; color:var(--color-muted); font-size:12px }
  .controls b { font-size:20px }
  .plot { position:relative; margin-inline:30px 10px }
  .plot.money { margin-left:86px }
  .plot path { transition:opacity var(--motion-fast) var(--ease-standard) }
  text { fill:var(--color-muted); font-size:10px }
  .plot svg { overflow:visible }
  p { color:var(--color-muted); font-size:12px }
  .list { display:grid; grid-template-rows:minmax(0,1fr) }
  .columns { display:grid; grid-template-columns:1.5fr 1fr 1.4fr 1.5fr 60px 95px 16px; align-items:center; width:100%; gap:12px; padding-inline:10px; text-align:left; border:0; border-bottom:1px solid var(--color-border-soft); background:none; height:42px; border-radius:0 }
  .columns span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; min-width:0 }
  .columns span:nth-last-of-type(-n+2) { text-align:right }
  .columns:disabled { opacity:1 }
  .columns:not(:disabled):hover { background:var(--color-neutral-hover) }
  button.columns span:first-child::before { display:inline-block; content:""; width:8px; height:8px; border-radius:50%; background:var(--tone); margin-right:8px }
  .labels { padding-right:18px; color:var(--color-muted); font-size:11px; height:32px; background:var(--color-neutral) }
  @container(max-width:760px) {
    .columns { grid-template-columns:1fr 1fr 1fr 1fr 38px 70px 14px; gap:6px; font-size:11px }
  }
</style>
