<script lang="ts">
  import { CodeXml, Route, Terminal, CircleHelp } from '@lucide/svelte';
  import EntityMark from '../components/EntityMark.svelte';
  import { scorecard, workloads, type Point } from '../lib/quality';
  import { seriesColor } from './colors';
  import type { BenchmarkScore, Entity, QualitySuite } from '../types';

  let { d, rows, points, suite, target, run, preview, change }: {
    d: Record<string,string>; rows: BenchmarkScore[]; points: Point[]; suite: QualitySuite;
    target?: Entity; run?: Point; preview: boolean; change: (id:QualitySuite)=>void;
  } = $props();

  const groups = [
    { key:'develop', icon:CodeXml, ids:workloads.develop },
    { key:'agent', icon:Route, ids:workloads.agent },
    { key:'shell', icon:Terminal, ids:workloads.shell }
  ];
  const cards = $derived(scorecard(rows,points,target?.id ?? null,run));
  const covered = $derived(cards.filter(c=>c.run).length);
  const active = $derived(cards.find(c=>c.suite===suite));
  const format = (n:number) => n.toLocaleString(undefined,{maximumFractionDigits:1});
  const uid = $props.id();
  function preset(ids: QualitySuite[]) {
    const matches = ids.map(id=>cards.find(c=>c.suite===id)!);
    change((matches.find(c=>c.priced) ?? matches.find(c=>c.count) ?? matches[0]).suite);
  }
</script>

<div class="scorecard">
  <div class="heading">
    <div class="identity">
      {#if target}
        <EntityMark entity={target} size={18}/><strong title={target.label}>{target.label}</strong>
      {/if}
      {#if preview}<span class="preview">{d.quality_preview}</span>{/if}
      <span>{covered}/{cards.length} {d.quality_tests}</span>
      <span title={d.quality_details} aria-label={d.quality_details}><CircleHelp size={14}/></span>
    </div>
    <div class="presets" role="group" aria-label={d.quality_workload}>
      {#each groups as group}
        {@const Icon=group.icon}
        <button aria-pressed={group.ids.some(id=>id===suite)} onclick={()=>preset(group.ids)}>
          <Icon size={14}/>{d['quality_'+group.key]}
        </button>
      {/each}
    </div>
  </div>
  <div class="gauges" role="group" aria-label={d.quality_report}>
    {#each cards as card,i (card.suite)}
      {@const item=card.run}
      {@const level=item ? 100*item.score/card.maximum : 0}
      {@const label=d['quality_'+card.suite]}
      {@const effort=item ? d['quality_'+(item.effort || 'unknown')] : ''}
      {@const details=item ? [format(item.score),card.suite==='arena'?d.quality_index_scale:d.quality_unit,effort,item.harness,
        card.suite==='frontier'?d.quality_snapshot:'',item.date,card.priced?'':d.quality_unpriced].filter(Boolean).join(' · ') : d.quality_no_result}
      <button class="dial" class:missing={!item} aria-pressed={card.suite===suite}
        style:--tone={seriesColor(i)} aria-label={label} aria-describedby={uid+i}
        title={[label,details,card.count+' '+d.quality_coverage].join('\n')}
        onclick={()=>change(card.suite)}>
        <span class="label">{label}</span>
        <span class="meter" aria-hidden="true">
          <svg viewBox="0 0 112 88" fill="none">
            <defs>
              <linearGradient id={uid+'-tone-'+i} x1="0" x2="1" y1="1" y2="0">
                <stop stop-color="currentColor" stop-opacity=".45"/>
                <stop offset=".66" stop-color="currentColor"/>
                <stop offset="1" stop-color="currentColor" stop-opacity=".84"/>
              </linearGradient>
            </defs>
            <path d="M22 80 A45 45 0 1 1 90 80" pathLength="100" stroke="var(--color-border)" stroke-width="6"/>
            {#if item}
              <path class="arc" d="M22 80 A45 45 0 1 1 90 80" pathLength="100" stroke={'url(#'+uid+'-tone-'+i+')'}
                stroke-width="6" stroke-dasharray={level+' 100'} />
              <path d="M28 74 A37 37 0 1 1 84 74" pathLength="100" stroke="currentColor" opacity=".65" stroke-width="3" stroke-dasharray=".45 3.55"/>
            {/if}
          </svg>
          <b class="mono" class:index={card.suite==='arena'}>{item ? format(item.score) : '—'}</b>
          <small>{effort}</small>
        </span>
        <span class="coverage" aria-hidden="true">{card.count} {d.quality_models}</span>
        <span class="sr" id={uid+i}>{details} · {card.count} {d.quality_coverage}</span>
      </button>
    {/each}
  </div>
  {#if !covered || !active?.run || !active.priced}
    <div class="reason">{!covered?d.quality_no_scores:!active?.run?d.quality_no_result:d.quality_unpriced}</div>
  {/if}
</div>

<style>
  .heading,.identity,.presets,.presets button { display:flex; align-items:center; gap:8px }
  .heading { justify-content:space-between; flex-wrap:wrap; margin:12px 0 9px }
  .identity { min-width:0; color:var(--color-muted); font-size:11px }
  .identity strong { font-size:14px; font-weight:600; color:var(--color-on-surface); overflow:hidden; white-space:nowrap; text-overflow:ellipsis }
  .identity span { white-space:nowrap; display:flex }
  .preview { color:var(--color-primary) }
  .presets { gap:3px }
  button { border:none; background:none; cursor:pointer; color:var(--color-muted) }
  .presets button { gap:5px; font-size:12px; padding:5px 9px; border-bottom:2px solid transparent }
  button:hover { color:var(--color-on-surface) }
  .presets button[aria-pressed=true] { color:var(--color-primary); border-color:currentColor }
  .gauges { display:grid; grid-template-columns:repeat(7,minmax(0,1fr)); border-block:1px solid var(--color-border-soft) }
  .dial { position:relative; display:flex; align-items:center; flex-direction:column; padding:11px 2px 9px; gap:3px; border-radius:0;
    background:radial-gradient(ellipse at 50% 56%,color-mix(in srgb,var(--tone) 8%,transparent),transparent 76%) }
  .dial + .dial { border-left:1px solid var(--color-border-soft) }
  .dial[aria-pressed=true],.dial:hover { background:linear-gradient(to top,color-mix(in srgb,var(--tone) 15%,transparent),transparent 95%) }
  .dial[aria-pressed=true] { box-shadow:inset 0 -3px var(--tone) }
  .dial:focus-visible { outline:2px solid var(--tone); outline-offset:-2px }
  .label { color:var(--color-on-surface); font-size:12px; font-weight:530; text-align:center; line-height:1.2 }
  .dial[aria-pressed=true] .label { color:var(--tone) }
  .meter { position:relative; display:block; width:min(100%,112px); aspect-ratio:112 / 88; color:var(--tone) }
  svg { width:100%; height:100%; display:block }
  .arc { filter:drop-shadow(0 0 4px color-mix(in srgb,currentColor 35%,transparent)) }
  b,small { position:absolute; left:50%; transform:translate(-50%,-50%); white-space:nowrap }
  b { top:56%; font-size:clamp(15px,1.95cqi,21px); font-weight:600; letter-spacing:-.045em }
  b.index { font-size:clamp(12px,1.65cqi,16px) }
  small { top:81%; font-size:10px; color:var(--color-muted) }
  .missing b,.missing .label,.coverage,.reason { color:var(--color-muted) }
  .coverage { font-size:11px; line-height:1 }
  .reason { padding-top:10px }
  .sr { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%) }
  @container (max-width:860px) {
    .label { min-height:26px; font-size:11px; display:flex; align-items:center }
    .coverage { font-size:10px }
    small { font-size:9px }
  }
  @container (max-width:620px) {
    .gauges { grid-template-columns:repeat(4,minmax(0,1fr)) }
    .meter { max-width:85px }
    .dial { padding:6px 1px }
  }
</style>
