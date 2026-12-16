<script lang="ts">
  import { ArrowRight, ChevronRight, TriangleAlert } from '@lucide/svelte';
  import type { CoachData, CopyDeck } from '../types';
  import { count } from '../format';
  import { gradeTone, flowTone, severityTone } from '../lib/coachTone';
  import { browseRows } from '../lib/chartMath';
  import RadialGauge from '../components/RadialGauge.svelte';
  import GaugeBar from '../components/GaugeBar.svelte';
  import ScoreBar from '../components/ScoreBar.svelte';
  import Sparkline from '../components/Sparkline.svelte';
  import StatTile from '../components/StatTile.svelte';
  import Badge from '../components/Badge.svelte';

  let {
    coach,
    copy,
    openFinding,
    showFindings
  }: { coach: CoachData; copy: CopyDeck; openFinding: (id: string) => void; showFindings: () => void } =
    $props();
  let showPace = $state(false);
  let selected = $state('');
  const c = $derived(copy.coach),
    d = $derived(copy.desktop);
  const groups = $derived(coach.practice_groups);
  const group = $derived(groups.find((g) => g.id === selected) ?? groups[0]);
  const total = $derived(groups.reduce((n, g) => n + g.total_rules, 0));
  const clean = $derived(total - groups.reduce((n, g) => n + g.triggered, 0));
  const high = $derived(coach.findings.filter((f) => f.severity === 'high').length);
  const days = $derived([...coach.flow.days].reverse());
  function flowDetail(i: number) {
    const day = days[i];
    return c.flow.day_detail
      .replace('{score}', String(day.score))
      .replace('{sessions}', count(day.sessions))
      .replace('{active}', count(day.active_min))
      .replace('{block}', count(day.longest_block_min));
  }
</script>

<div class="analysis-stats">
  <div class="grade">
    <RadialGauge size={96} score={coach.overall.score} label={c.report.grade_labels[coach.overall.grade_id]??coach.overall.grade_id}
      sublabel={coach.overall.score+'/100'} ariaLabel={c.report.overall}/>
    <span>{c.report.overall}</span>
  </div>
  <div><span>{c.hero.rules_clean}</span><strong>{clean}/{total}</strong></div>
  <div><span>{c.hero.findings}</span><strong>{coach.findings.length}</strong><small>{c.hero.high_severity.replace('{count}',String(high))}</small></div>
  <div><span>{c.hero.streak}</span><strong>{coach.pace.current_streak} <small>{c.pace.days_suffix}</small></strong></div>
  <div><span>{c.hero.total_loc}</span><strong>{coach.output.total_loc}</strong></div>
</div>

<div class="analysis-head">
  <div class="analysis-switch">
    <button aria-pressed={!showPace} onclick={()=>showPace=false}>{d.practices}</button>
    <button aria-pressed={showPace} onclick={()=>showPace=true}>{d.focus_time}</button>
  </div>
</div>
{#if showPace}
 <div class="analysis-split wellness">
   <section>
    <div class="analysis-head">
      <h3>{c.flow.title}</h3>
      {#if coach.flow.total_days}
        <div class="measure"><strong class="mono">{coach.flow.overall_score}/100</strong>
        <Badge label={c.flow.labels[coach.flow.label_id]??coach.flow.label_id} tone={flowTone(coach.flow.overall_score)}/></div>
      {/if}
    </div>
    {#if !coach.flow.total_days}<p class="dim">{c.flow.empty}</p>
    {:else}
     <div class="flow-kpis">
                <StatTile value={coach.flow.avg_followup} label={c.flow.avg_followup} />
                <StatTile value={coach.flow.avg_block} label={c.flow.avg_block} />
                <StatTile value={`${coach.flow.deep_days}/${coach.flow.total_days}`} label={c.flow.deep_days} />
                <StatTile value={`${coach.flow.fragmented_days}/${coach.flow.total_days}`} label={c.flow.fragmented_days} />
     </div>
     <Sparkline values={days.map(day=>day.score)} dates={days.map(day=>day.day)} ariaLabel={c.flow.trend} toneFor={flowTone} detail={flowDetail}/>
    {/if}
   </section>
   <section class="analysis-detail">
     <div class="analysis-head"><h3>{c.pace.title}</h3>
       <div class="measure">{c.pace.risk}<Badge label={c.pace.risks[coach.pace.risk_id]??coach.pace.risk_id} tone={severityTone(coach.pace.risk_id)}/></div>
     </div>
          <div class="stat-row stat-row-pace">
            <StatTile value={String(coach.pace.current_streak)} label={c.pace.streak} sub={c.pace.days_suffix} />
            <StatTile value={String(coach.pace.longest_streak)} label={c.pace.longest_streak} sub={c.pace.days_suffix} />
          </div>
          <div class="pace-gauges">
            <div class="pace-gauge">
              <div class="pace-gauge-head"><span class="stat-label">{c.pace.late_night}</span><span class="mono">{coach.pace.late_night_pct}%</span></div>
              <GaugeBar used={coach.pace.late_night_pct} ariaLabel={c.pace.late_night} usedSuffix={copy.usage.used_suffix} />
            </div>
            <div class="pace-gauge">
              <div class="pace-gauge-head"><span class="stat-label">{c.pace.weekend}</span><span class="mono">{coach.pace.weekend_pct}%</span></div>
              <GaugeBar used={coach.pace.weekend_pct} ariaLabel={c.pace.weekend} usedSuffix={copy.usage.used_suffix} />
            </div>
          </div>
     {#each coach.pace.alert_ids as alert}
       <p class="alert"><TriangleAlert size={14} />{c.pace.alerts[alert]??alert}</p>
     {/each}
   </section>
 </div>
{:else if group}
 <div class="analysis-split">
   <div class="practices">
   {#each groups as g (g.id)}
     <button class="analysis-row practice" aria-pressed={group.id===g.id} onkeydown={browseRows} onclick={()=>selected=g.id}>
       <span><b>{c.groups[g.id]??g.id}</b><small>{c.score.rules_triggered.replace('{count}',String(g.triggered)).replace('{total}',String(g.total_rules))}</small></span>
       <ScoreBar score={g.score} ariaLabel={c.groups[g.id]??g.id}/>
       <strong class="mono">{g.score}</strong>
       <Badge label={c.report.grade_labels[g.grade_id]??g.grade_id} tone={gradeTone(g.score)}/>
       <ChevronRight size={14} />
     </button>
   {/each}
   </div>
   <section class="analysis-detail">
     <div class="analysis-head">
       <h3>{c.groups[group.id]??group.id}</h3>
       <div class="measure">{c.score.wow} <b class="mono">{group.wow}</b> {c.score.mom} <b class="mono">{group.mom}</b></div>
     </div>
     <Sparkline values={group.trend} dates={coach.trend_weeks} ariaLabel={c.score.trend}/>
     <div class="issue">
      {#if group.top_rule_id}
        <span>{c.score.top_issue}</span>
        <button class="analysis-link" onclick={()=>openFinding(group.top_rule_id)}>{c.rules[group.top_rule_id]?.name??group.top_rule_id}<ArrowRight size={14}/></button>
      {:else}{c.score.clean}{/if}
     </div>
   </section>
 </div>
{/if}
<div class="analysis-head priority">
  <h2>{c.findings.priority}</h2>
  <button class="analysis-link" onclick={showFindings}>{c.findings.all} · {coach.findings.length} <ArrowRight size={14}/></button>
</div>
{#each coach.findings.slice(0,3) as tip (tip.rule_id)}
  {@const rule=c.rules[tip.rule_id]}
  <button class="analysis-row tip" onclick={()=>openFinding(tip.rule_id)} title={rule?.how_to_improve}>
    <Badge label={c.findings.severity[tip.severity]??tip.severity} tone={severityTone(tip.severity)}/>
    <span><b>{rule?.name??tip.rule_id}</b><small>{c.groups[tip.group]??tip.group}</small></span>
    <span class="advice">{rule?.how_to_improve}</span>
    <span class="mono">{c.findings.occurrences.replace('{count}',count(tip.occurrences))}</span>
    <ChevronRight size={14}/>
  </button>
{:else}
  <p class="dim">{c.findings.empty}</p>
{/each}

<style>
  .analysis-stats > div.grade {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1.5;
  }
  .grade :global(.radial-gauge) {
    flex: none;
  }
  .grade :global(.gauge-grade) {
    font-size: 21px;
  }
  .grade :global(.gauge-score) {
    font-size: 10px;
  }
  .grade > span {
    white-space: normal;
  }
  strong small {
    color: var(--color-muted);
    font: 12px var(--font-ui);
  }
  .practices {
    display: grid;
    grid-auto-rows: 1fr;
  }
  .practice,
  .tip {
    display: grid;
    gap: clamp(8px, 1.1vw, 18px);
    align-items: center;
    white-space: normal;
  }
  .practice {
    grid-template-columns: minmax(132px, 1.3fr) minmax(32px, 1fr) 36px 32px 14px;
    min-height: 64px;
  }
  .practice strong {
    font-size: 19px;
    letter-spacing: -0.04em;
    text-align: right;
  }
  .practice :global(.badge),
  .tip :global(.badge) {
    justify-self: start;
  }
  .analysis-row :global(svg) {
    color: var(--color-muted-2);
  }
  .practice[aria-pressed='true'] :global(svg) {
    color: var(--color-primary);
  }
  .analysis-row b {
    display: block;
    font-weight: 560;
    font-size: 13px;
  }
  .analysis-row small {
    display: block;
    color: var(--color-muted);
    margin-top: 4px;
    font-size: 11px;
  }
  .measure,
  .issue,
  .alert,
  .pace-gauge-head {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--color-muted);
    font-size: 12px;
  }
  .measure b,
  .measure strong {
    color: var(--color-on-surface);
  }
  .issue,
  .pace-gauge-head {
    justify-content: space-between;
  }
  .issue {
    border-top: 1px solid var(--color-border-soft);
    padding-top: 10px;
    margin-top: 14px;
    flex-wrap: wrap;
  }
  .issue button {
    color: var(--color-primary);
  }
  .priority {
    margin: 22px 0 5px;
    border-bottom: 1px solid var(--color-border-soft);
    padding-bottom: 8px;
  }
  .tip {
    grid-template-columns: 65px minmax(150px, 0.36fr) 1fr 70px 14px;
    padding-block: 11px;
  }
  .advice {
    color: var(--color-muted);
    font-size: 12px;
    line-height: 1.5;
    max-width: 80ch;
    font-weight: 400;
  }
  .tip .mono {
    text-align: right;
  }
  .wellness > section:first-child {
    padding: 20px 24px 20px 0;
  }
  .flow-kpis,
  .stat-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
    margin-bottom: 16px;
  }
  .pace-gauge-head {
    margin: 18px 0 8px;
  }
  .alert {
    color: var(--color-warning);
    margin: 16px 0 0;
    line-height: 1.45;
  }
  .alert :global(svg) {
    flex: none;
  }
  @media (max-width: 1150px) {
    .practice {
      grid-template-columns: 130px minmax(10px, 1fr) 32px 29px 14px;
    }
    .analysis-stats > div.grade {
      gap: 6px;
    }
  }
</style>
