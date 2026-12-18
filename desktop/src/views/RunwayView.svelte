<script lang="ts">
  import { untrack } from 'svelte';
  import { Target, Gauge, RotateCcw } from '@lucide/svelte';
  import { api } from '../api';
  import { money } from '../lib/flowData';
  import { chartDate, ticks } from '../lib/chartMath';
  import { forecast } from '../lib/insights';
  import QueryStatus from '../components/QueryStatus.svelte';
  import Contours from '../charts/Contours.svelte';
  import { ridgeY } from '../charts/landscape';
  import PlotCursor from '../charts/PlotCursor.svelte';
  import { reveal } from '../motion';
  import type { DesktopSnapshot } from '../types';

  let { snapshot }: { snapshot: DesktopSnapshot } = $props();
  const copy = $derived(snapshot.copy);
  const d = $derived(copy.desktop);
  const key = $derived('tokenuse.runway.' + snapshot.source + '.' + snapshot.currency);
  let target = $state<number | undefined>(untrack(()=>Number(localStorage.getItem(key))||undefined));
  let windowDays = $state(7);
  let change = $state(0);
  let day = $state<number>();
  let hover = $state<number|null>(null);
  let width = $state(800);
  let request = $state.raw(api.getRunway());
  function save(value?: number) {
    target = value && value > 0 && Number.isFinite(value) ? value : undefined;
    if (target) localStorage.setItem(key,String(target));
    else localStorage.removeItem(key);
  }
</script>

{#await request}
  <QueryStatus {copy} error="" retry={()=>request=api.getRunway()}/>
{:then data}
  {@const today = data.daily.length}
  {@const result = forecast(data,windowDays,1+change/100,target??0)}
  {@const { length, spent, left, pace, points, end, allowance, crossing } = result}
  {@const format = (amount:number|null) => amount===null ? '–' : money(data,amount)}
  {@const date = (i:number) => chartDate(data.today.slice(0,8)+String(i).padStart(2,'0'),true)}
  {@const max = Math.max(1, target??0,end??spent,spent+pace*left)*1.09}
  {@const x = (i:number) => i*width/length}
  {@const y = (n:number) => 2.5*ridgeY(n,max)}
  {@const pinned = Math.min(points.length-1,day??today)}
  {@const selected = Math.min(points.length-1,hover===null?pinned:hover+1)}
  {@const actual = points.slice(0,today+1)}
  {@const baseline = spent+pace*left}
  {@const danger = target && (end??spent)>target+1e-8}
  <section use:reveal style:--status={danger?'var(--color-error)':'var(--color-tertiary)'}>
    <header>
      <div class="hero">
        <span>{end===null?d.recorded:d.projected} · {date(end===null?today:length)}</span>
        <strong class="mono">{format(end??spent)}</strong>
      </div>
      {#if end!==null}
        <div class="comparison">
          <span>{d.recorded} · {date(today)} <b class="mono">{format(spent)}</b></span>
        {#if target}<span class="status">{#if Math.abs(end-target)<1e-8}{d.on_track}{:else}{danger?d.over_target:d.under_target} <b class="mono">{format(Math.abs(end-target))}</b>{/if}</span>{/if}
        </div>
      {/if}
      <div class="analysis-switch" role="group" aria-label={d.pace}>
        {#each [7,28] as n}
          <button aria-pressed={windowDays===n} onclick={()=>windowDays=n}>{d['pace_'+n]}</button>
        {/each}
      </div>
    </header>
    <div class="chart-meta">
      <span class="actual">{d.recorded}</span>
      {#if left && end!==null}
        <span class="forecast">{d.forecast}</span>
        {#if change}<span>{d.pace} · {format(pace)}</span>{/if}
      {/if}
      {#if target}<span class="status">{d.target} · {format(target)}</span>{/if}
      <b class="mono">{date(selected)} · {format(points[selected])}</b>
    </div>
    <div class="plot" bind:clientWidth={width}>
      <!-- Align bucket centres with calendar endpoints, clipping the half-day margins. -->
      <div class="history" style:width={100*today/length+'%'}>
        <div style:left={-50/today+'%'} style:width={100*(today+1)/today+'%'}>
          <Contours values={actual} maximum={max}/>
        </div>
      </div>
      <svg width="100%" height="270" aria-hidden="true">
        <defs>
          <linearGradient id="future" x1="0" y1="0" x2="0" y2="1">
            <stop stop-color="var(--color-cyan)" stop-opacity=".55"/>
            <stop offset=".55" stop-color="var(--color-secondary)" stop-opacity=".18"/>
            <stop offset="1" stop-color="var(--color-secondary)" stop-opacity="0"/>
          </linearGradient>
        </defs>
        {#each [0,.25,.5,.75,1] as n}
          <line x1="0" x2={width} y1={y(n*max)} y2={y(n*max)} stroke="var(--chart-grid)" stroke-opacity=".55"/>
          <text x="-8" y={y(n*max)+4} text-anchor="end">{format(max*n)}</text>
        {/each}
        {#if end!==null && left}
          <path d={'M'+x(today)+' '+y(spent)+' L'+width+' '+y(end)+' V240 H'+x(today)+'Z'} fill="url(#future)"/>
          {#each Array.from({length:24},(_,i)=>(i+1)/25) as scale}
            <line x1={x(today)} x2={width} y1={y(spent*scale)} y2={y(end*scale)}
              stroke="var(--color-cyan)" stroke-opacity={.36*scale*scale}/>
          {/each}
          {#if change}
            <path d={'M'+x(today)+' '+y(spent)+' L'+width+' '+y(end)+' V'+y(baseline)+'Z'}
              fill="var(--color-cyan)" opacity=".14"/>
            <line x1={x(today)} x2={width} y1={y(spent)} y2={y(baseline)} stroke="var(--color-muted)" stroke-dasharray="2 4"/>
          {/if}
          <line x1={x(today)} x2={width} y1={y(spent)} y2={y(end)} stroke="var(--color-cyan)" stroke-width="2.5" stroke-dasharray="6 4"/>
          <circle cx={width} cy={y(end)} r="4" fill="var(--color-cyan)"/>
        {/if}
        {#if target}
          <line x1="0" x2={width} y1={y(target)} y2={y(target)} stroke="var(--status)" opacity=".09" stroke-width="9"/>
          <line x1="0" x2={width} y1={y(target)} y2={y(target)} stroke="var(--status)" stroke-dasharray="3 4"/>
          {#if crossing>0}<circle cx={x(crossing)} cy={y(points[crossing])} r="5" fill="var(--color-error)"/>{/if}
        {/if}
        {#each ticks(length,width,68) as n}
          <text x={x(n+1)} y="259" text-anchor={n===length-1?'end':'middle'}>{date(n+1)}</text>
        {/each}
        <line x1={x(selected)} x2={x(selected)} y1="8" y2="240" stroke="var(--color-muted)" stroke-dasharray="2 4"/>
        <circle cx={x(selected)} cy={y(points[selected])} r="12" fill="var(--color-on-surface)" opacity=".14"/>
        <circle cx={x(selected)} cy={y(points[selected])} r="5" fill="var(--color-surface)" stroke="var(--color-on-surface)" stroke-width="2"/>
      </svg>
      <PlotCursor length={points.length-1} selected={pinned-1} label={d.runway}
        describe={i=>date(i+1)+' · '+format(points[i+1])} preview={i=>hover=i}
        position={ratio=>Math.round(ratio*length)-1} select={i=>day=i+1}/>
    </div>
    <div class="planning">
      <div class="controls">
      <label><Target size={15}/>{d.target}
        <span class="amount">{snapshot.currency}
          <input type="number" min="0" step="any" placeholder="–" value={target??''}
            oninput={event=>save(event.currentTarget.valueAsNumber)}/>
        </span>
      </label>
      {#if end && !target}
        <button class="analysis-link" onclick={()=>save(Math.ceil(end*10**data.decimals)/10**data.decimals)}>{d.suggested_target}</button>
      {/if}
      {#if target}
        {#if allowance!==null}<span>{d.daily_room} <b class="mono">{format(allowance)}</b></span>{/if}
        {#if crossing>0}<span class="status">{d.crossing} <b class="mono">{date(crossing)}</b></span>{/if}
      {/if}
      <p>{d.target_hint}</p>
      </div>
    {#if end===null}
      <p>{d.runway_empty}</p>
    {:else if left}
      <div class="scenario">
        <label for="pace"><Gauge size={16}/>{d.scenario}</label>
        <input id="pace" type="range" min="-100" max="100" step="5" bind:value={change}/>
        <b class="mono">{change>0?'+':''}{change}%</b>
        <button disabled={!change} aria-label={copy.modals.reset} onclick={()=>change=0}><RotateCcw size={14}/></button>
        <span>{d.pace} <b class="mono">{format(pace*(1+change/100))}</b></span>
        <p>{d.projection_hint}</p>
      </div>
    {:else}
      <p>{d.projection_hint}</p>
    {/if}
    </div>
  </section>
{:catch error}
  <QueryStatus {copy} error={String(error)} retry={()=>request=api.getRunway()}/>
{/await}

<style>
  section { container-type:inline-size }
  .status { color:var(--status) }
  .actual,label :global(svg) { color:var(--color-primary) }
  .forecast { color:var(--color-cyan) }
  header,label,.amount,.chart-meta,.scenario { display:flex; gap:10px; align-items:center; flex-wrap:wrap }
  header { gap:16px 32px; margin:24px 0; color:var(--color-muted); font-size:13px }
  .hero { min-width:0 }
  .hero strong { display:block; font-size:clamp(40px,6cqw,72px); letter-spacing:-.08em; font-weight:530; color:var(--color-on-surface); line-height:1.2; overflow-wrap:anywhere }
  .comparison,.controls { display:grid; gap:10px; font-size:13px; align-content:start }
  span b { margin-left:8px; font-weight:550 }
  .comparison span:first-child b { color:var(--color-primary) }
  .amount { margin-left:auto; color:var(--color-muted); padding:6px 10px; border:1px solid var(--color-border); border-radius:3px; font:12px var(--font-mono) }
  .amount:focus-within { border-color:var(--color-primary) }
  .amount input { background:none; padding:0; color:var(--color-on-surface); border:0; outline:none; width:105px; text-align:right }
  .analysis-switch,.chart-meta b { margin-left:auto }
  .chart-meta { gap:14px; font-size:12px; color:var(--color-muted) }
  .chart-meta b { color:var(--color-on-surface) }
  .plot { position:relative; margin:6px 14px 20px 96px }
  .history,.history div { position:absolute; top:0; height:250px; overflow:hidden }
  svg { position:relative; overflow:visible }
  text { fill:var(--color-muted); font-size:10px }
  .planning { display:grid; grid-template-columns:minmax(320px,36%) 1fr; gap:24px 6cqw; margin-top:26px }
  .controls button { justify-self:start; color:var(--color-primary) }
  .scenario { align-content:start; font-size:13px }
  .scenario label { width:100%; min-height:30px }
  .scenario input { flex:1; min-width:95px; padding:0; cursor:pointer; accent-color:var(--color-cyan) }
  .scenario input:focus-visible { outline:1px solid var(--color-cyan); outline-offset:4px }
  .scenario > b { min-width:5ch; text-align:right; color:var(--color-cyan) }
  p { width:100%; font-size:12px; line-height:1.6; color:var(--color-muted); margin:0 }
  @container(max-width:700px) { .planning { grid-template-columns:1fr } }
</style>
