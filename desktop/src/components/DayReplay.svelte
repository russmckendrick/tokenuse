<script lang="ts">
  import { Activity, ArrowLeft, CalendarDays, ChevronDown, ChevronLeft, ChevronRight, Coins, Layers, MessagesSquare, Pause, Play, SkipBack, SkipForward, Zap } from '@lucide/svelte';
  import { api } from '../api';
  import ReplayTimeline from '../charts/ReplayTimeline.svelte';
  import { seriesColor } from '../charts/colors';
  import { chartDate } from '../lib/chartMath';
  import { money, replayFrames, view } from '../lib/flow.svelte';
  import { count } from '../format';
  import type { DayReplay, DesktopSnapshot } from '../types';
  import EntityMark from './EntityMark.svelte';
  import QueryStatus from './QueryStatus.svelte';
  import WindowedList from './WindowedList.svelte';

  let { snapshot, close, openSession }: {
    snapshot: DesktopSnapshot;
    close: () => void;
    openSession: (key: string) => void;
  } = $props();

  const copy = $derived(snapshot.copy);
  const d = $derived(copy.desktop);
  const m = $derived(copy.metrics);
  const clock = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
  let data = $state.raw<DayReplay | null>(null);
  let error = $state('');
  let attempt = $state(0);
  let playing = $state(false);
  let speed = $state(1);
  let index = $state(0);
  let list = $state<WindowedList>();
  const key = $derived(JSON.stringify([snapshot.source, snapshot.period, snapshot.tool,
    snapshot.project.identity, snapshot.data_generation, snapshot.currency, view.replayDay, attempt]));
  const replay = $derived(replayFrames(data?.minutes ?? [], data?.rows ?? []));
  const frames = $derived(replay.frames);
  const current = $derived(frames[index]);
  const last = $derived(frames.length - 1);
  const labels = $derived(frames.map(f => clock.format(f.time * 1000)));
  const date = $derived(current && new Date(current.time * 1000));
  // The date selected on Overview can fall between two days with calls.
  const selectedDay = $derived(data?.day ?? '');
  const earlier = $derived(data?.days.find(day => day < selectedDay));
  const later = $derived.by(() => {
    let next: string | undefined;
    for (const day of data?.days ?? []) {
      if (day <= selectedDay) break;
      next = day;
    }
    return next;
  });
  const colors = $derived(new Map(replay.projects.map((lane, i) => [lane.id, seriesColor(i)])));
  const maxSpend = $derived(replay.ordered.reduce((max, row) => Math.max(max, row.spend), 0));

  $effect(() => {
    const requested = key;
    playing = false;
    data = null;
    error = '';
    let cancelled = false;
    void api.getDayReplay(view.replayDay).then((result) => {
      if (cancelled || requested !== key) return;
      data = result;
      index = view.replayTime === null ? 0 : Math.max(0, result.minutes.indexOf(view.replayTime));
      playing = view.replayTime === null && result.minutes.length > 1 &&
        !window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      view.replayTime = result.minutes[index] ?? null;
    }).catch((reason) => {
      if (!cancelled && requested === key) error = String(reason);
    });
    return () => { cancelled = true; };
  });

  function seek(next: number, play = false) {
    index = Math.max(0, Math.min(last, next));
    view.replayTime = frames[index]?.time ?? null;
    playing = play && index < last;
    list?.reset();
  }
  $effect(() => {
    if (!playing) return;
    const timer = setInterval(() => seek(index + 1, true), 600 / speed);
    return () => clearInterval(timer);
  });

  function chooseDay(day: string) {
    playing = false;
    view.replayTime = null;
    view.replayTop = 0;
    view.replayDay = day;
  }

  function inspect(session: string | null) {
    playing = false;
    if (session && snapshot.source !== 'sample') openSession(session);
  }
</script>

<section class="replay">
  <header>
    <button class="back" onclick={close}><ArrowLeft size={15}/>{copy.nav.overview}</button>
    <strong>{d.replay_day}</strong>
    {#if data?.day}
      <div class="days">
        <button disabled={!earlier} title={d.replay_earlier} aria-label={d.replay_earlier}
          onclick={()=>earlier && chooseDay(earlier)}><ChevronLeft size={14}/></button>
        <label class="choice">
          <CalendarDays size={14}/>{chartDate(data.day)}<ChevronDown size={14}/>
          <select aria-label={d.replay_date} value={data.day} onchange={(e) => chooseDay(e.currentTarget.value)}>
            {#if !data.days.includes(data.day)}<option value={data.day}>{chartDate(data.day)}</option>{/if}
            {#each data.days as day}<option value={day}>{chartDate(day)}</option>{/each}
          </select>
        </label>
        <button disabled={!later} title={d.replay_later} aria-label={d.replay_later}
          onclick={()=>later && chooseDay(later)}><ChevronRight size={14}/></button>
      </div>
    {/if}
    {#if current}
      <div class="controls">
        <button title={d.previous} aria-label={d.previous} disabled={!index} onclick={()=>seek(index-1)}><SkipBack size={14}/></button>
        <button class="play" disabled={!last} onclick={()=>seek(index === last ? 0 : index, !playing)}>
          {#if playing}<Pause size={14}/>{d.pause}{:else}<Play size={14}/>{index === last ? d.replay : d.replay_play}{/if}
        </button>
        <button title={d.next} aria-label={d.next} disabled={index === last} onclick={()=>seek(index+1)}><SkipForward size={14}/></button>
        <label class="choice speed">
          {speed}×<ChevronDown size={13}/>
          <select bind:value={speed} aria-label={d.replay_speed}>
            {#each [0.5, 1, 2, 4, 8] as n}<option value={n}>{n}×</option>{/each}
          </select>
        </label>
      </div>
    {/if}
  </header>
  {#if !data}
    <QueryStatus {copy} {error} retry={()=>attempt++}/>
  {:else if !current}
    <p>{d.replay_empty}</p>
  {:else}
    {@const day = data}
    {@const previous = frames[index - 1]}
    {@const metrics = [
      { label:d.estimated, icon:Coins, key:'spend', delta:current.minuteSpend },
      { label:m.calls, icon:Zap, key:'calls', delta:current.activity },
      { label:m.tokens, icon:Layers, key:'tokens', delta:current.tokens - (previous?.tokens ?? 0) },
      { label:m.sessions, icon:MessagesSquare, key:'sessions', delta:current.sessions - (previous?.sessions ?? 0) }
    ] as const}
    <div class="summary">
      <div class="clock">
        <svg viewBox="0 0 68 68" fill="none" aria-hidden="true">
          <circle cx="34" cy="34" r="31" stroke="var(--color-bar-empty)" stroke-width="3"/>
          <circle cx="34" cy="34" r="31" pathLength="100" transform="rotate(-90 34 34)" stroke="currentColor"
            stroke-width="3" stroke-dasharray={100*(index+1)/frames.length+' 100'}/>
          <circle cx="34" cy="34" r="25" stroke="var(--color-muted-2)" stroke-width="3" pathLength="120" stroke-dasharray="1 9"/>
          <path d="M34 34V20" stroke="var(--color-on-surface)" stroke-width="3" transform={'rotate('+(date.getHours()*30+date.getMinutes()/2)+' 34 34)'}/>
          <path d="M34 38V12" stroke="currentColor" stroke-width="2" transform={'rotate('+date.getMinutes()*6+' 34 34)'}/>
          <circle cx="34" cy="34" r="3" fill="currentColor"/>
        </svg>
        <div>
          <strong class="mono">{labels[index]}</strong>
          <small>{d.replay_minutes} · {index+1} / {frames.length}</small>
        </div>
      </div>
      {#each metrics as metric, i}
        {@const value = current[metric.key]}
        {@const final = frames[last][metric.key]}
        {@const formatted = metric.key === 'spend' ? money(day, value) : count(value)}
        {@const delta = metric.key === 'spend' ? money(day, metric.delta) : count(metric.delta)}
        <div class="metric" style:--tone={seriesColor(i)}>
          <small><metric.icon size={14}/>{metric.label}</small>
          <b class="mono" class:long={formatted.length>11} title={formatted}>{formatted}</b>
          <div class="track"><i style:width={(final ? value/final*100 : 0)+'%'}></i></div>
          <span title={d.replay_minute+' +'+delta}>{d.replay_minute} <b class="mono">+{delta}</b></span>
        </div>
      {/each}
    </div>
    <ReplayTimeline {day} {replay} {labels} {index} {seek} {d}/>
    <div class="history-title">
      <Activity size={15}/> {d.replay_history}
      <small>{d.replay_guide}</small>
    </div>
    <div class="history">
      <div class="columns headings">
        <span>{copy.tables.time}</span><span>{copy.tables.project}</span><span>{copy.filters.tool}</span>
        <span>{copy.tables.model}</span><span>{m.calls}</span><span>{m.tokens}</span><span>{m.cost}</span>
      </div>
      <WindowedList bind:this={list} length={current.end} height={38} label={d.replay_history}
        initial={view.replayTop} remember={top=>view.replayTop=top}>
        {#snippet row(i: number, arrow: (e: KeyboardEvent) => void)}
          {@const entry = replay.ordered[current.end-1-i]}
          {@const project = day.entities[entry.ids[0]]}
          {@const tool = day.entities[entry.ids[1]]}
          {@const model = day.entities[entry.ids[2]]}
          {@const link = !!entry.session && snapshot.source !== 'sample'}
          <button class="columns" class:active={entry.bucket===index} disabled={!link}
            onclick={()=>inspect(entry.session)} onkeydown={arrow} onfocus={()=>playing=false}>
            <span class="mono">{labels[entry.bucket!]}</span>
            <span class="project" style:--tone={colors.get(entry.ids[0]) ?? colors.get(null)} title={project.label}>{project.label}</span>
            <span><EntityMark entity={tool}/>{tool.label}</span>
            <span title={model.label}>{model.label}</span>
            <span class="mono">{count(entry.calls)}</span><span class="mono">{count(entry.tokens)}</span>
            <span class="mono cost" style:--share={(maxSpend ? 100*entry.spend/maxSpend : 0)+'%'}>{money(day, entry.spend)}</span>
            {#if link}<ChevronRight size={13}/>{/if}
          </button>
        {/snippet}
      </WindowedList>
    </div>
    {#if snapshot.source === 'sample'}<p>{d.sample_graph}</p>{/if}
  {/if}
</section>

<style>
  .replay { height:100%; padding:0 26px; display:grid; grid-template-rows:auto auto clamp(222px,32vh,420px) auto minmax(134px,1fr) auto; grid-template-columns:minmax(0,1fr); }
  header,.choice,.controls,.clock,.metric small,.history-title { display:flex; align-items:center; }
  header { flex-wrap:wrap; gap:8px 16px; padding:4px 0 12px; border-bottom:1px solid var(--color-border-soft); }
  header strong { font-size:16px; font-weight:600; }
  .back { padding-left:0; border:none; background:none; color:var(--color-muted); }
  .back:hover { color:var(--color-primary); }
  .days { display:flex; gap:3px; }
  .days button { padding:5px; border-color:transparent; background:none; color:var(--color-muted); }
  .days button:enabled:hover { color:var(--color-primary); background:var(--color-neutral-hover); }
  .controls { margin-left:auto; gap:4px; }
  .play { min-width:90px; background:var(--color-primary); color:var(--color-button-text); border-color:transparent; font-weight:600; }
  .play:hover { filter:brightness(1.08); }
  .choice { position:relative; gap:8px; min-height:32px; padding:5px 9px; border:1px solid var(--color-border); border-radius:var(--radius-sm); color:var(--color-on-surface); font-size:12px; }
  .choice:hover,.choice:focus-within { border-color:var(--color-primary); }
  .speed { min-width:66px; justify-content:space-between; margin-left:5px; font-family:var(--font-mono); }
  select { position:absolute; inset:0; min-height:0; height:100%; padding:0; opacity:0; cursor:pointer; }
  .summary { display:grid; align-items:center; grid-template-columns:1.42fr 1.1fr .92fr 1.16fr .88fr; padding-block:clamp(12px,2.1vh,26px); }
  .clock { color:var(--color-primary); gap:clamp(8px,1vw,22px); }
  .clock svg { width:clamp(46px,5vw,78px); }
  .clock strong { font-size:clamp(29px,3.1vw,50px); letter-spacing:-.065em; line-height:1.1; font-weight:600; }
  small,p { font-size:12px; color:var(--color-muted); }
  .clock small { display:block; margin-top:4px; font-size:11px; }
  .metric { min-width:0; border-left:1px solid var(--color-border-soft); padding-inline:clamp(12px,1.7vw,36px); display:grid; grid-template-columns:minmax(0,1fr); gap:3px; }
  .metric:last-child { padding-right:0; }
  .metric small { gap:6px; }
  .metric :global(svg), .metric span b { color:var(--tone); }
  .metric b { font-weight:550; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .metric > b { font-size:clamp(17px,1.62vw,26px); line-height:1.22; letter-spacing:-.04em; }
  .metric > b.long { font-size:clamp(14px,1.4vw,22px); }
  .track { height:3px; margin:3px 0; background:color-mix(in srgb,var(--tone) 15%,transparent); }
  .track i { display:block; height:100%; background:var(--tone); }
  .metric span { display:flex; justify-content:space-between; gap:3px; font-size:11px; white-space:nowrap; color:var(--color-muted); }
  .history-title { font-weight:550; gap:7px; padding:11px 0; }
  .history-title :global(svg) { color:var(--chart-calls); }
  .history-title small { margin-left:auto; font-size:11px; font-weight:400; }
  .history { display:grid; grid-template-rows:30px minmax(0,1fr); min-height:0; }
  .columns {
    display: grid;
    grid-template-columns: 55px minmax(80px,1fr) 120px minmax(100px,1fr) 60px 98px 90px 14px;
    align-items: center; gap: 12px; text-align: left; padding: 0 10px;
    border: 0; border-radius: 0; border-bottom: 1px solid var(--color-border-soft);
    width: 100%; height: 100%; background: none; font-size: 12px;
  }
  .columns span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .columns span:nth-child(3) { display: flex; gap: 7px; align-items: center; }
  .columns span:nth-child(n+5) { text-align: right; }
  .columns:disabled { opacity: 1; }
  .active { background: var(--color-rank-fill); box-shadow: inset 2px 0 var(--color-primary); }
  .active span:first-child { color: var(--color-primary); }
  .columns:enabled:hover { background: var(--color-neutral-hover); }
  .headings { color: var(--color-muted); background: var(--color-neutral); font-size: 11px; }
  .project::before { content:''; display:inline-block; width:7px; height:7px; margin-right:7px; background:var(--tone); }
  .cost { position:relative; padding-block:4px; }
  .cost::after { content:''; position:absolute; bottom:0; right:0; width:var(--share); height:2px; background:var(--chart-spend); opacity:.7; }
  p { margin:6px 0; }
  @media (max-width:1150px) {
    .replay { padding:0 18px; }
    .columns { grid-template-columns:48px minmax(65px,1fr) 110px minmax(90px,1.2fr) 46px 90px 76px 14px; gap:7px; }
    .metric { padding-inline:11px; }
    .metric small,.history-title small { font-size:11px; }
    .metric span { font-size:10px; }
    .clock small { font-size:10px; }
  }
  @media (max-height:800px) {
    .summary { padding-block:10px; }
    .history-title { padding-block:8px; }
  }
</style>
