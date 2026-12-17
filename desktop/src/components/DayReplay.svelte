<script lang="ts">
  import { ArrowLeft, ChevronDown, ChevronRight, Pause, Play, SkipBack, SkipForward } from '@lucide/svelte';
  import { api } from '../api';
  import { chartDate, ticks } from '../lib/chartMath';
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
  let width = $state(0);
  let list = $state<WindowedList>();
  const key = $derived(JSON.stringify([snapshot.source, snapshot.period, snapshot.tool,
    snapshot.project.identity, snapshot.data_generation, snapshot.currency, view.replayDay, attempt]));
  const replay = $derived(replayFrames(data?.minutes ?? [], data?.rows ?? []));
  const frames = $derived(replay.frames);
  const current = $derived(frames[index]);
  const last = $derived(frames.length - 1);
  const labels = $derived(frames.map(f => clock.format(f.time * 1000)));
  const axis = $derived(ticks(frames.length, width, 90));
  const peak = $derived(Math.max(1, ...frames.map(f => f.activity)));
  const x = (i: number) => last > 0 ? 1000 * i / last : 500;
  const y = (spend: number) => 108 - 98 * spend / (frames[last]?.spend || 1);
  const path = $derived(frames.map((f, i) => (i ? 'H' : 'M') + x(i) + (i ? 'V' : ',') + y(f.spend)).join(''));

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
      <label class="choice">
        {chartDate(data.day)}<ChevronDown size={14}/>
        <select aria-label={d.replay_date} value={data.day} onchange={(e) => chooseDay(e.currentTarget.value)}>
          {#if !data.days.includes(data.day)}<option value={data.day}>{chartDate(data.day)}</option>{/if}
          {#each data.days as day}<option value={day}>{chartDate(day)}</option>{/each}
        </select>
      </label>
    {/if}
    {#if current}
      <div class="controls">
        <button title={d.previous} aria-label={d.previous} disabled={!index} onclick={()=>seek(index-1)}><SkipBack size={14}/></button>
        <button class="play" disabled={!last} onclick={()=>seek(index === last ? 0 : index, !playing)}>
          {#if playing}<Pause size={14}/>{d.pause}{:else}<Play size={14}/>{index === last ? d.replay : d.replay_play}{/if}
        </button>
        <button title={d.next} aria-label={d.next} disabled={index === last} onclick={()=>seek(index+1)}><SkipForward size={14}/></button>
        <label class="choice">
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
    <div class="summary">
      <div><strong class="mono">{labels[index]}</strong><small>{d.replay_minutes} · {index+1} / {frames.length}</small></div>
      <div><small>{d.estimated}</small><b class="mono">{money(day, current.spend)}</b></div>
      <div><small>{m.calls}</small><b class="mono">{count(current.calls)}</b></div>
      <div><small>{m.tokens}</small><b class="mono">{count(current.tokens)}</b></div>
      <div><small>{m.sessions}</small><b class="mono">{count(current.sessions)}</b></div>
    </div>
    <div class="plot" bind:clientWidth={width}>
      <svg viewBox="0 0 1000 168" preserveAspectRatio="none" aria-hidden="true">
        {#each [10, 59, 108] as h}<path d={'M0,'+h+'H1000'} stroke="var(--chart-grid)"/>{/each}
        <path d={path} stroke="var(--color-muted-2)" opacity=".32" fill="none" stroke-width="2"/>
        <clipPath id="elapsed"><rect width={x(index)} height="168"/></clipPath>
        <g clip-path="url(#elapsed)">
          <path d={path+'V108H0Z'} fill="var(--chart-spend)" opacity=".09"/>
          <path d={path} fill="none" stroke="var(--chart-spend)" stroke-width="2" vector-effect="non-scaling-stroke"/>
        </g>
        {#each frames as f,i}
          <line x1={x(i)} x2={x(i)} y1="115" y2={115+48*f.activity/peak}
            stroke-width={Math.min(14, 780/frames.length)} stroke="var(--chart-calls)" opacity={i<=index ? .9 : .22}/>
        {/each}
        <line x1={x(index)} x2={x(index)} y2="168" stroke="var(--color-primary)" stroke-dasharray="3 3"/>
      </svg>
      <i style:left={x(index)/10+'%'} style:top={y(current.spend)+'px'}></i>
      {#each axis as i}
        <span class="tick mono" style:left={x(i)/10+'%'}>{labels[i]}</span>
      {/each}
      <input type="range" min="0" max={last} step="1" value={index} aria-label={d.replay_time}
        aria-valuetext={labels[index]} disabled={!last} oninput={(e)=>seek(e.currentTarget.valueAsNumber)}/>
    </div>
    <div class="legend">
      <span>{d.replay_spend}</span><span>{d.replay_calls} · {count(current.activity)}</span>
      {#if replay.peak >= 0 && last > 0}
        <button class="peak" onclick={()=>seek(replay.peak)}>
          {d.replay_peak} · {labels[replay.peak]} · {money(day, replay.peakSpend)} <ChevronRight size={12}/>
        </button>
      {/if}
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
            <span title={project.label}>{project.label}</span>
            <span><EntityMark entity={tool}/>{tool.label}</span>
            <span title={model.label}>{model.label}</span>
            <span class="mono">{count(entry.calls)}</span><span class="mono">{count(entry.tokens)}</span>
            <span class="mono">{money(day, entry.spend)}</span>
            {#if link}<ChevronRight size={13}/>{/if}
          </button>
        {/snippet}
      </WindowedList>
    </div>
    {#if snapshot.source === 'sample'}<p>{d.sample_graph}</p>{/if}
  {/if}
</section>

<style>
  .replay { padding: 0 28px; }
  header, .choice, .controls, .legend, .summary { display: flex; align-items: center; }
  header { min-height: 62px; gap: 14px; border-bottom: 1px solid var(--color-border-soft); }
  .back { padding-left: 0; border: none; background: none; color: var(--color-muted); }
  .controls { gap: 4px; margin-left: auto; }
  .play { min-width: 92px; color: var(--color-button-text); background: var(--color-primary); }
  .choice { position: relative; padding: 5px 8px; gap: 6px; color: var(--color-muted); cursor: pointer; }
  .choice:focus-within, .plot:has(input:focus-visible) { outline: 1px solid var(--color-primary); outline-offset: 4px; }
  select, input { position: absolute; inset: 0; min-height: 0; height: 100%; padding: 0; margin: 0; opacity: 0; cursor: pointer; }
  .summary { justify-content: space-between; gap: 16px; padding: 23px 0 16px; }
  .summary div { display: grid; gap: 3px; }
  small, p { color: var(--color-muted); font-size: 12px; }
  .summary strong { font-size: clamp(34px,4vw,52px); letter-spacing: -.06em; line-height: 1.1; color: var(--color-primary); }
  b { font-size: clamp(17px,1.6vw,24px); font-weight: 530; }
  .plot { position: relative; height: 192px; margin: 0 20px; }
  svg { width: 100%; height: 168px; display: block; overflow: visible; }
  i { position: absolute; width: 10px; height: 10px; background: var(--color-primary); border: 2px solid var(--color-neutral); border-radius: 50%; transform: translate(-50%,-50%); }
  .tick { position: absolute; top: 175px; transform: translateX(-50%); font-size: 10px; color: var(--color-muted); }
  .legend { gap: 20px; padding: 14px 0 20px; color: var(--color-muted); font-size: 11px; flex-wrap: wrap; }
  .peak { font-size: 11px; min-height: 22px; padding: 0 4px; border: 0; color: var(--color-primary); background: none; }
  .peak:hover { text-decoration: underline; }
  .legend small { margin-left: auto; font-size: 11px; }
  .legend span::before { content: ''; display: inline-block; width: 9px; height: 3px; margin: 0 6px 3px 0; background: var(--chart-spend); }
  .legend span + span::before { background: var(--chart-calls); }
  .history { display: grid; grid-template-rows: 32px minmax(0,1fr); height: max(225px, calc(100vh - 487px)); }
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
  @media (max-width: 1130px) {
    .replay { padding: 0 18px; }
    .columns { grid-template-columns: 48px minmax(65px,1fr) 110px minmax(90px,1.2fr) 46px 90px 76px 14px; gap: 7px; }
    .legend { gap: 6px 12px; }
    .legend small { margin-left: 0; }
  }
</style>
