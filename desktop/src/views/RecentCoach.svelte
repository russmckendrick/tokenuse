<script lang="ts">
  import { Activity, ArrowUpRight, Bell, BellOff, CheckCheck, Lightbulb, Repeat, Timer, OctagonPause, ScanEye, Database, Workflow } from '@lucide/svelte';
  import { severityTone } from '../lib/coachTone';
  import { reveal } from '../motion';
  import Badge from '../components/Badge.svelte';
  import Contours from '../charts/Contours.svelte';
  import { ridgeY } from '../charts/landscape';
  import PlotCursor from '../charts/PlotCursor.svelte';
  import type { CoachData, DesktopSnapshot } from '../types';

  let {recent, snapshot, openSession, setAlert}: {
    setAlert:(coach:boolean,enabled:boolean)=>void;
    recent:CoachData['recent']; snapshot: DesktopSnapshot; openSession:(key:string)=>void;
  } = $props();
  const copy = $derived(snapshot.copy);
  const d = $derived(copy.desktop);
  const total = (values:number[]) => values.reduce((sum,n)=>sum+n,0);
  const turns = $derived(total(recent.turns));
  const prior = $derived(total(recent.previous));
  const peak = $derived(Math.max(1,...recent.turns,...recent.previous));
  const clock = new Intl.DateTimeFormat(undefined,{hour:'2-digit',minute:'2-digit',hourCycle:'h23'});
  const time = (i:number)=>clock.format((recent.end-(12-i)*900)*1000);
  let pinned = $state(11);
  let hover = $state<number|null>(null);
  const selected = $derived(hover??pinned);
  const icons = { 'slow-responses': Timer, 'runaway-agent-loops': Workflow, 'retry-loops': Repeat,
    'high-cancellation': OctagonPause, 'speed-accept': ScanEye, 'cache-hit-starvation': Database, 'repeated-prompts': Repeat };
  const enabled = $derived(snapshot.desktop_settings.coach_alerts);
</script>

<section use:reveal>
  <header>
    <h2><Activity size={17}/>{d.recent}</h2>
    <button aria-pressed={enabled} title={d.coach_hint} onclick={()=>setAlert(true,!enabled)}>
      {#if enabled}<Bell size={14}/>{:else}<BellOff size={14}/>{/if}
      {d.coach_alerts} · {enabled ? d.enabled : d.disabled}
    </button>
  </header>
  {#if turns || prior}
  <div class="chart" style:--at={(selected+.5)*100/12+'%'}>
    <div class="totals">
      <span>{d.turns}</span>
      <strong class="mono">{turns.toLocaleString()}</strong>
      <span class="mono change">{turns>prior?'+':''}{(turns-prior).toLocaleString()}</span>
      <span>{d.previous_three}</span>
      <b class="mono">{prior.toLocaleString()}</b>
    </div>
    <div class="comparison">
      {#each [recent.turns,recent.previous] as values,i}
        <div class="axis">
          <span>{time(-12*i)}</span>
          <b class="mono">{time(selected-12*i)} – {time(selected+1-12*i)} · {values[selected]}</b>
          <span>{time(12-12*i)}</span>
        </div>
        <div class="ridge" class:prior={i===1}>
          {#if values.some(Boolean)}
            <Contours {values} maximum={peak} ramp={i?'flow':'pulse'}/>
          {/if}
          <i style:top={ridgeY(values[selected],peak)+'%'}></i>
        </div>
      {/each}
      <PlotCursor length={12} selected={pinned} label={d.turns} preview={i=>hover=i}
        describe={i=>time(i)+' – '+time(i+1)+' · '+recent.turns[i]+' / '+recent.previous[i]} select={i=>pinned=i}/>
    </div>
  </div>
  {/if}
  <p>{d.recent_hint}</p>
  {#each recent.signals as signal}
    {@const rule = copy.coach.rules[signal.id]}
    {@const Icon = icons[signal.id as keyof typeof icons] ?? Activity}
    <article class="signal" style:--tone={signal.severity==='high'?'var(--color-error)':'var(--color-warning)'}>
      <div class="symbol"><Icon size={21}/></div>
      <div>
        <h3><Badge tone={severityTone(signal.severity)} label={copy.coach.findings.severity[signal.severity]}/>{rule.name}</h3>
        <p>{signal.summary}</p>
      </div>
      <div>
        <small><Lightbulb size={14}/>{d.next_step}</small>
        <p>{rule.how_to_improve}</p>
      </div>
      {#if snapshot.source==='live' && signal.session}
        <button class="analysis-link" onclick={()=>openSession(signal.session!)}>
          {signal.at ? clock.format(signal.at*1000) : ''} {d.recent_session}<ArrowUpRight size={14}/>
        </button>
      {/if}
    </article>
  {:else}
    <article><h3><CheckCheck size={16}/>{total(recent.turns) ? d.recent_clear : d.recent_empty}</h3></article>
  {/each}
</section>

<style>
  section { container-type:inline-size }
  header,h2,h3,.axis { display:flex; align-items:center; gap:8px; margin:0 }
  header,.axis { justify-content:space-between }
  header button,p,small { color:var(--color-muted); font-size:12px }
  header button[aria-pressed="true"] { color:var(--color-tertiary) }
  h2 { font-size:16px }
  h2 :global(svg),.change { color:var(--color-primary) }
  h3 { font-size:14px; font-weight:550; flex-wrap:wrap }
  .chart { display:grid; grid-template-columns:minmax(140px,21%) 1fr; gap:20px; align-items:center; margin:15px 0 }
  .totals { display:grid; color:var(--color-muted); gap:5px; font-size:13px }
  .totals strong { color:var(--color-on-surface); font-size:clamp(42px,6cqw,70px); line-height:1; font-weight:530; letter-spacing:-.08em; overflow-wrap:anywhere }
  .change { margin-bottom:24px }
  .totals b { font-weight:500; color:var(--color-cyan); font-size:26px; letter-spacing:-.06em }
  .comparison { position:relative; display:flex; flex-direction:column }
  .ridge { position:relative; height:clamp(94px,15vh,190px); color:var(--color-primary) }
  .prior { transform:scaleY(-1); color:var(--color-cyan) }
  .ridge::before { position:absolute; content:''; left:var(--at); height:100%; border-left:1px dashed var(--color-muted-2) }
  .ridge i { position:absolute; left:var(--at); width:10px; height:10px; transform:translate(-50%,-50%); border-radius:50%; background:var(--color-surface); border:2px solid currentColor; box-shadow:0 0 0 5px color-mix(in srgb,currentColor 18%,transparent) }
  .axis { font-size:11px; color:var(--color-muted); padding:6px 0 }
  .axis b { font-weight:550; font-size:12px; color:var(--color-primary) }
  .axis:nth-child(3) { order:1 }
  .axis:nth-child(3) b { color:var(--color-cyan) }
  .symbol { color:var(--tone) }
  .signal small { display:flex; gap:4px; align-items:center }
  article { padding:18px 0; display:grid; grid-template-columns:auto minmax(0,1fr) minmax(0,1.25fr) auto; gap:16px; border-top:1px solid var(--color-border-soft); align-items:start }
  article:not(.signal) { display:block }
  p { line-height:1.6; margin:5px 0 15px }
  article p { margin-bottom:0 }
  article small { color:var(--color-tertiary); font-weight:600 }
  article div:nth-child(3) p { color:var(--color-on-surface); font-size:13px }
  @container(max-width:750px) {
    article { grid-template-columns:auto 1fr; gap:8px 14px; justify-items:start }
    article > :nth-child(n+3) { grid-column:2 }
  }
</style>
