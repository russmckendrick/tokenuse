<script lang="ts" module>
  // Survives the round trip through the session view (the page remounts on
  // return), so tracing evidence lands back on the same finding.
  let rememberedView: 'report' | 'recent' | 'findings' | 'output' | 'activity' = 'report';
  let rememberedFindingId = '';
</script>

<script lang="ts">
  import RecentCoach from '../views/RecentCoach.svelte';
  import { Activity, CalendarDays, ChevronRight, Code2, EyeOff, FileText, Search } from '@lucide/svelte';
  import { api } from '../api';
  import QueryStatus from '../components/QueryStatus.svelte';
  let loadError = '';
  import Heatmap from '../charts/Heatmap.svelte';
  import { browseRows } from '../lib/chartMath';
  import { severityTone } from '../lib/coachTone';
  import CoachReport from '../views/CoachReport.svelte';
  import CoachProjects from '../views/CoachProjects.svelte';
  import SessionView from '../views/SessionView.svelte';
  import ActivityProfile from '../charts/ActivityProfile.svelte';
  import CalendarBars from '../charts/CalendarBars.svelte';
  import SessionTimeline from '../charts/SessionTimeline.svelte';
  import OutputTrend from '../charts/OutputTrend.svelte';
  import ActivityPulse from '../components/ActivityPulse.svelte';
  import DashboardLoader from '../components/DashboardLoader.svelte';
  import Badge from '../components/Badge.svelte';
  import StatTile from '../components/StatTile.svelte';
  import { count, rankLabel, rankPercent } from '../format';
  import type {
    AnalyticsData,
    CoachData,
    CoachTimelineDay,
    CountMetric,
    DesktopSnapshot,
    SessionDetailView
  } from '../types';

  export let snapshot: DesktopSnapshot;
  export let setAlert: (coach: boolean, enabled: boolean) => void;
  export let openSession: (key: string) => void;

  let coach: CoachData | null = null;
  let analytics: AnalyticsData | null = null;
  let coachKey = '';
  let coachPeriod = '';
  let snapToPeriod = false;
  let timeline: CoachTimelineDay | null = null;
  let selectedDay = '';
  let loadedDay = '';
  let selectedSessionKey = '';
  let loadedSessionKey = '';
  let sessionDetail: SessionDetailView | null = null;
  let coachView: 'report' | 'recent' | 'findings' | 'output' | 'activity' = rememberedView;
  let activityView: 'hours' | 'calendar' | 'projects' | 'trends' = 'hours';
  let findingFilter: 'all' | 'high' | 'medium' | 'low' = 'all';
  let selectedFindingId = rememberedFindingId;
  let ignoreBusy = false;
  let outputMode: 'language' | 'model' | 'project' = 'language';
  let selectedOutputKey = '';
  export let openProject: (name: string) => void;
  let calendarView: SessionView | undefined;
  export function dismiss() {
    return calendarView?.dismiss();
  }
  let timelineLoading = false;
  let sessionLoading = false;
  let timelineError = '';
  let sessionError = '';
  const levels = ['all', 'high', 'medium', 'low'] as const;

  $: coachCopy = snapshot.copy.coach;
  $: remember(coachView, selectedFindingId);
  $: copy = snapshot.copy;
  $: {
    const key = [
      snapshot.period,
      snapshot.tool,
      snapshot.project.identity ?? '',
      snapshot.data_generation,
      snapshot.currency
    ].join('|');
    if (key !== coachKey) {
      coachKey = key;
      coach = null;
      analytics = null;
      analyticsKey = '';
      timeline = null;
      loadedDay = '';
      selectedSessionKey = '';
      loadedSessionKey = '';
      sessionDetail = null;
      // A period switch re-anchors the selected day; other reloads (background
      // refresh, currency) keep an explicitly chosen context day.
      if (snapshot.period !== coachPeriod) {
        coachPeriod = snapshot.period;
        snapToPeriod = true;
      }
      void loadCoach();
    }
  }
  $: if (
    coachView === 'activity' &&
    activityView === 'calendar' &&
    coach &&
    selectedDay &&
    selectedDay !== loadedDay
  ) {
    loadedDay = selectedDay;
    void loadTimeline(selectedDay);
  }
  $: if (
    coachView === 'activity' &&
    activityView === 'calendar' &&
    timeline &&
    selectedSessionKey &&
    selectedSessionKey !== loadedSessionKey
  ) {
    loadedSessionKey = selectedSessionKey;
    void loadSessionDetail(selectedSessionKey);
  }

  let analyticsKey = '';
  let analyticsError = '';
  $: if (
    coachView === 'activity' &&
    (activityView === 'hours' || activityView === 'trends') &&
    coachKey !== analyticsKey
  ) {
    analyticsKey = coachKey;
    void loadAnalytics();
  }

  async function loadCoach() {
    loadError = '';
    const key = coachKey;
    try {
      const data = await api.getCoach(snapshot.period);
      if (key !== coachKey) return;
      coach = data;
      const gridDays = data.timeline_grid;
      const current = gridDays.find((d) => d.day === selectedDay);
      if (!current || (snapToPeriod && !current.in_period)) {
        // Prefer the newest in-period day; fall back to the newest context day.
        const inPeriod = gridDays.filter((d) => d.in_period);
        selectedDay = (inPeriod[inPeriod.length - 1] ?? gridDays[gridDays.length - 1])?.day ?? '';
        loadedDay = '';
        timeline = null;
      } else {
        loadedDay = '';
      }
      snapToPeriod = false;
    } catch (error) {
      if (key === coachKey) loadError = String(error);
    }
  }

  async function loadAnalytics() {
    analyticsError = '';
    const key = analyticsKey;
    try {
      const next = await api.getAnalytics(snapshot.period);
      if (key === analyticsKey) analytics = next;
    } catch (error) {
      if (key === analyticsKey) analyticsError = String(error);
    }
  }

  async function loadTimeline(day: string) {
    const scope = coachKey;
    const current = () => scope === coachKey && day === selectedDay;
    timeline = null;
    timelineLoading = true;
    timelineError = '';
    sessionDetail = null;
    selectedSessionKey = '';
    loadedSessionKey = '';
    sessionError = '';
    sessionLoading = false;
    try {
      const data = await api.getCoachTimeline(day);
      if (!current()) return;
      timeline = data;
      selectedSessionKey = data?.rows[0]?.session_key ?? '';
    } catch (error) {
      if (current()) timelineError = String(error);
    } finally {
      if (current()) timelineLoading = false;
    }
  }
  async function loadSessionDetail(key: string) {
    const scope = coachKey,
      day = selectedDay;
    const current = () => scope === coachKey && day === selectedDay && key === selectedSessionKey;
    sessionLoading = true;
    sessionError = '';
    try {
      const data = await api.getSessionDetail(key);
      if (current()) sessionDetail = data;
    } catch (error) {
      if (current()) sessionError = String(error);
    } finally {
      if (current()) sessionLoading = false;
    }
  }
  function selectSession(key: string) {
    if (key === selectedSessionKey) return;
    selectedSessionKey = key;
    sessionDetail = null;
  }

  function remember(view: typeof coachView, findingId: string) {
    rememberedView = view;
    rememberedFindingId = findingId;
  }

  async function ignorePrompt(promptKey: string) {
    if (!promptKey || ignoreBusy) return;
    ignoreBusy = true;
    const key = coachKey;
    try {
      const next = await api.setCoachPromptIgnored(promptKey, true, snapshot.period);
      if (key === coachKey) coach = next;
    } catch {
      // Keep the previous render on transient errors.
    } finally {
      ignoreBusy = false;
    }
  }

  async function restoreIgnored() {
    if (ignoreBusy) return;
    ignoreBusy = true;
    const key = coachKey;
    try {
      const next = await api.clearCoachIgnoredPrompts(snapshot.period);
      if (key === coachKey) coach = next;
    } catch {
      // Keep the previous render on transient errors.
    } finally {
      ignoreBusy = false;
    }
  }

  function openFinding(ruleId: string) {
    findingFilter = 'all';
    selectedFindingId = ruleId;
    coachView = 'findings';
  }

  function tpl(text: string, vars: Record<string, string | number>): string {
    return text.replace(/\{(\w+)\}/g, (raw, key: string) => (key in vars ? String(vars[key]) : raw));
  }

  function ruleCopy(ruleId: string) {
    return (
      coachCopy.rules[ruleId] ?? {
        name: ruleId,
        description: '',
        when_triggered: '',
        how_to_improve: ''
      }
    );
  }

  function findingLine(finding: {
    rule_id: string;
    occurrences: number;
    total: number;
    pct: string;
    stat: string;
  }): string {
    return tpl(ruleCopy(finding.rule_id).when_triggered, {
      count: count(finding.occurrences),
      total: count(finding.total),
      pct: finding.pct,
      stat: finding.stat
    });
  }

  function outputRows(data: CoachData, mode: typeof outputMode): CountMetric[] {
    if (mode === 'model') return data.output.by_model;
    if (mode === 'project') return data.output.by_project;
    return data.output.by_language;
  }

  function dayWeekday(day: string): string {
    const [y, m, d] = day.split('-').map(Number);
    if (!y || !m || !d) return '';
    return new Date(y, m - 1, d).toLocaleDateString(undefined, { weekday: 'long' });
  }

  $: halfHourly = snapshot.period === 'today' || snapshot.period === 'last-24-hours';

  function outputTickLabel(name: string): string {
    if (halfHourly) return name.slice(11);
    if (snapshot.period === 'week') return `${name.slice(5, 10)} ${name.slice(11, 13)}h`;
    if (snapshot.period === 'all-time') return name;
    return name.slice(5);
  }

  $: findingOccurrences = coach ? coach.findings.reduce((sum, finding) => sum + finding.occurrences, 0) : 0;
  $: affectedGroups = coach ? new Set(coach.findings.map((finding) => finding.group)).size : 0;
  $: filteredFindings = coach
    ? coach.findings.filter((finding) => findingFilter === 'all' || finding.severity === findingFilter)
    : [];
  $: if (
    filteredFindings.length &&
    !filteredFindings.some((finding) => finding.rule_id === selectedFindingId)
  ) {
    selectedFindingId = filteredFindings[0].rule_id;
  }
  $: selectedFinding = filteredFindings.find((finding) => finding.rule_id === selectedFindingId) ?? null;
  $: activeOutputRows = coach ? outputRows(coach, outputMode) : [];
  $: activeOutputTotal = activeOutputRows.reduce((sum, row) => sum + row.calls, 0);
  $: if (activeOutputRows.length && !activeOutputRows.some((row) => row.name === selectedOutputKey)) {
    selectedOutputKey = activeOutputRows[0].name;
  }
  $: selectedOutput = activeOutputRows.find((row) => row.name === selectedOutputKey) ?? null;
  $: selectedOutputShare =
    selectedOutput && activeOutputTotal
      ? `${Math.round((selectedOutput.calls / activeOutputTotal) * 1000) / 10}%`
      : '0%';
  $: outputDays = coach?.output.by_day ?? [];
  $: outputTrendHeading =
    halfHourly
      ? coachCopy.output.by_half_hour
      : snapshot.period === 'week'
        ? coachCopy.output.by_hour
        : snapshot.period === 'all-time'
          ? coachCopy.output.by_month
          : coachCopy.output.by_day;
  $: outputTrendHint =
    halfHourly
      ? coachCopy.output.half_hour_hint
      : snapshot.period === 'week'
        ? coachCopy.output.hourly_hint
        : snapshot.period === 'all-time'
          ? coachCopy.output.monthly_hint
          : coachCopy.output.daily_hint;
  $: outputBarsLabel =
    halfHourly
      ? coachCopy.output.half_hour_output
      : snapshot.period === 'week'
        ? coachCopy.output.hourly_output
        : snapshot.period === 'all-time'
          ? coachCopy.output.monthly_output
          : coachCopy.output.daily_output;
  $: outputAverageLabel =
    halfHourly
      ? coachCopy.output.half_hour_average
      : snapshot.period === 'week'
        ? coachCopy.output.hourly_average
        : snapshot.period === 'all-time'
          ? coachCopy.output.monthly_average
          : coachCopy.output.moving_average;
  $: outputDailyAverage = outputDays.length
    ? Math.round(outputDays.reduce((sum, row) => sum + row.calls, 0) / outputDays.length)
    : 0;
  $: outputPeak = outputDays.reduce<CountMetric | null>(
    (peak, row) => (!peak || row.calls > peak.calls ? row : peak),
    null
  );
  $: topLanguage = coach?.output.by_language[0] ?? null;
  $: topModel = coach?.output.by_model[0] ?? null;
  $: languageTotal = coach?.output.by_language.reduce((sum, row) => sum + row.calls, 0) ?? 0;
  $: modelTotal = coach?.output.by_model.reduce((sum, row) => sum + row.calls, 0) ?? 0;
  $: topLanguageShare =
    topLanguage && languageTotal ? `${Math.round((topLanguage.calls / languageTotal) * 1000) / 10}%` : '0%';
  $: topModelShare =
    topModel && modelTotal ? `${Math.round((topModel.calls / modelTotal) * 1000) / 10}%` : '0%';
</script>

  {#if !coach}
    <QueryStatus copy={snapshot.copy} error={loadError} retry={loadCoach}/>
  {:else}
    <div class="analysis-tabs" role="tablist" aria-label={coachCopy.tabs.label}>
      <button type="button" role="tab" aria-selected={coachView === 'report'} onclick={() => (coachView = 'report')}><FileText size={15} aria-hidden="true" /><span>{coachCopy.tabs.report}</span></button>
      <button type="button" role="tab" aria-selected={coachView === 'recent'} onclick={() => (coachView = 'recent')}><Activity size={15}/>{copy.desktop.recent}{#if coach.recent.signals.length}<span class="mono">{coach.recent.signals.length}</span>{/if}</button>
      <button type="button" role="tab" aria-selected={coachView === 'findings'} onclick={() => (coachView = 'findings')}><Search size={15} aria-hidden="true" /><span>{coachCopy.tabs.findings}</span></button>
      <button type="button" role="tab" aria-selected={coachView === 'output'} onclick={() => (coachView = 'output')}><Code2 size={15} aria-hidden="true" /><span>{coachCopy.tabs.output}</span></button>
      <button type="button" role="tab" aria-selected={coachView === 'activity'} onclick={() => (coachView = 'activity')}><CalendarDays size={15} aria-hidden="true" /><span>{coachCopy.tabs.activity}</span></button>
    </div>

    {#if coachView === 'report'}
    <CoachReport {coach} {copy} {openFinding} showFindings={()=>{findingFilter='all';coachView='findings'}}/>
  {:else if coachView==='recent'}
    <RecentCoach {setAlert} recent={coach.recent} {snapshot} {openSession}/>
  {:else if coachView==='findings'}
    <div class="analysis-head">
      <div class="analysis-switch" role="group" aria-label={coachCopy.findings.filter_label}>
        {#each levels as level}
          <button aria-pressed={findingFilter===level} onclick={()=>findingFilter=level}>
            {level==='all'?copy.filters.all:coachCopy.findings.severity[level]}
            <span class="mono">{level==='all'?coach.findings.length:coach.findings.filter(f=>f.severity===level).length}</span>
          </button>
        {/each}
      </div>
      <small>{coachCopy.findings.affected_practices} · {affectedGroups} &nbsp; {coachCopy.findings.total_occurrences} · {count(findingOccurrences)}</small>
    </div>
    {#if selectedFinding}
    <div class="analysis-split findings">
      <div class="finding-list">
        {#each filteredFindings as finding (finding.rule_id)}
          <button class="analysis-row" aria-pressed={finding.rule_id===selectedFindingId} onkeydown={browseRows} onclick={()=>selectedFindingId=finding.rule_id}>
            <span class="name">{ruleCopy(finding.rule_id).name}<small>{coachCopy.groups[finding.group]??finding.group}</small></span>
            <Badge label={coachCopy.findings.severity[finding.severity]??finding.severity} tone={severityTone(finding.severity)}/>
            <span class="mono">{tpl(coachCopy.findings.occurrences,{count:count(finding.occurrences)})}</span>
            <ChevronRight size={14}/>
          </button>
        {/each}
      </div>
      {#key selectedFinding.rule_id}
        <article class="analysis-detail">
        <header class="finding-detail-head">
          <div>
            <h3>{ruleCopy(selectedFinding.rule_id).name}</h3>
            <span class="dim">{coachCopy.groups[selectedFinding.group] ?? selectedFinding.group}</span>
          </div>
          <Badge label={coachCopy.findings.severity[selectedFinding.severity] ?? selectedFinding.severity} tone={severityTone(selectedFinding.severity)} />
        </header>
        <div class="finding-detail-kpis">
          <StatTile value={count(selectedFinding.occurrences)} label={coachCopy.findings.occurrences_label} />
          <StatTile value={count(selectedFinding.total)} label={coachCopy.findings.sample_size} />
          <StatTile value={selectedFinding.pct || '—'} label={coachCopy.findings.trigger_rate} />
          <StatTile value={String(selectedFinding.examples.length)} label={coachCopy.findings.evidence_count} />
        </div>
        <section class="finding-detail-section">
          <h4>{coachCopy.findings.why_it_matters}</h4>
          <p>{ruleCopy(selectedFinding.rule_id).description}</p>
          <p class="finding-signal">{findingLine(selectedFinding)}</p>
        </section>
        <section class="finding-detail-section finding-next-move">
          <h4>{coachCopy.findings.improve}</h4>
          <p>{ruleCopy(selectedFinding.rule_id).how_to_improve}</p>
        </section>
        <section class="finding-detail-section">
          <div class="evidence-head">
            <h4>{coachCopy.findings.examples}</h4>
          </div>
          {#if selectedFinding.examples.length}
            <ol class="evidence-list">
              {#each selectedFinding.examples as example, index (index)}
                <li>
                  <button
                    type="button"
                    class="evidence-row"
                    disabled={!example.session_key}
                    title={example.session_key ? coachCopy.findings.open_session : coachCopy.findings.no_session}
                    onclick={() => openSession(example.session_key)}
                  >
                    <span class="mono evidence-index">{String(index + 1).padStart(2, '0')}</span>
                    <span class="evidence-body">
                      <span class="evidence-text mono">"{example.text}"</span>
                      <span class="evidence-meta">
                        {#if example.when}<span class="mono">{example.when}</span>{/if}
                        {#if example.detail}<span>{example.detail}</span>{/if}
                      </span>
                    </span>
                    {#if example.session_key}<ChevronRight size={14} aria-hidden="true" />{/if}
                  </button>
                  {#if example.prompt_key}
                    <button
                      type="button"
                      class="evidence-ignore"
                      disabled={ignoreBusy}
                      title={coachCopy.findings.ignore_prompt_hint}
                      aria-label={`${coachCopy.findings.ignore_prompt}: ${example.text}`}
                      onclick={() => ignorePrompt(example.prompt_key)}
                    ><EyeOff size={14} aria-hidden="true" /><span>{coachCopy.findings.ignore_prompt}</span></button>
                  {/if}
                </li>
              {/each}
            </ol>
          {:else}
            <p class="dim">{coachCopy.findings.no_examples}</p>
          {/if}
        </section>

        </article>
      {/key}
    </div>
    {:else}
      <p class="analysis-placeholder">{coach.findings.length?copy.desktop.no_matches:coachCopy.findings.empty}</p>
    {/if}
    {#if coach.ignored_prompts}
      <div class="restore">
        {tpl(coachCopy.findings.ignored_count,{count:count(coach.ignored_prompts)})}
        <button class="analysis-link" disabled={ignoreBusy} onclick={restoreIgnored}>{coachCopy.findings.restore_ignored}</button>
      </div>
    {/if}
    <details class="setup">
      <summary>{coachCopy.setup.heading} · {coach.setup.length}</summary>
        <p class="setup-subtitle dim">{coachCopy.setup.subtitle}</p>
        {#if coach.setup.length === 0}
          <p class="coach-empty">{coachCopy.setup.empty}</p>
        {:else}
          <ul class="setup-findings">
            {#each coach.setup as finding (finding.id)}
              <li class="setup-finding">
                <div class="setup-finding-head">
                  <strong>{finding.title}</strong>
                  <span class="mono dim">{finding.savings_label}</span>
                </div>
                <p class="dim">{finding.detail}</p>
              </li>
            {/each}
          </ul>
        {/if}
    </details>
    {:else if coachView === 'output'}
        {#if coach.output.by_language.length === 0}
          <p class="coach-empty">{coachCopy.output.empty}</p>
        {:else}
          <div class="analysis-stats output">
            <div><span>{coachCopy.output.total}</span><strong class="mono">{coach.output.total_loc}</strong></div>
            <div><span>{coachCopy.output.active_days}</span><strong class="mono">{outputDays.length}</strong></div>
            <div><span>{coachCopy.output.daily_average}</span><strong class="mono">{count(outputDailyAverage)}</strong></div>
            <div><span>{coachCopy.output.peak_day}</span><strong class="mono">{outputPeak ? count(outputPeak.calls) : '0'}</strong>{#if outputPeak}<small>{outputPeak.name}</small>{/if}</div>
            <div><span>{coachCopy.output.top_language}</span><strong title={topLanguage?.name ?? ''}>{topLanguage?.name ?? '—'}</strong>{#if topLanguage}<small>{tpl(coachCopy.output.share, { share: topLanguageShare })}</small>{/if}</div>
            <div><span>{coachCopy.output.top_model}</span><strong title={topModel?.name ?? ''}>{topModel?.name ?? '—'}</strong>{#if topModel}<small>{tpl(coachCopy.output.share, { share: topModelShare })}</small>{/if}</div>
          </div>
          <div class="analysis-split output-explorer">
            <section class="output-trend">
              <div class="analysis-head">
                <div><h3>{outputTrendHeading}</h3><p>{outputTrendHint}</p></div>
                {#if coach.output.uncovered_tools}<span class="dim coverage-note">{tpl(coachCopy.output.coverage_note, { tools: coach.output.uncovered_tools })}</span>{/if}
              </div>
              <OutputTrend
                rows={[...coach.output.trend].reverse()}
                ariaLabel={outputTrendHeading}
                emptyLabel={coachCopy.output.empty}
                barsLabel={outputBarsLabel}
                averageLabel={outputAverageLabel}
                tickLabel={(row) => outputTickLabel(row.name)}
                detailLabel={(row, average) => tpl(coachCopy.output.day_detail, { day: row.name, lines: count(row.calls), average: count(Math.round(average)) })}
              />
            </section>
            <section class="analysis-detail">
              <div class="analysis-head">
                <h3>{coachCopy.output.breakdown}</h3>
                <div class="analysis-switch" role="tablist" aria-label={coachCopy.output.breakdown}>
                  <button type="button" role="tab" aria-selected={outputMode === 'language'} onclick={() => (outputMode = 'language')}>{coachCopy.output.languages}</button>
                  <button type="button" role="tab" aria-selected={outputMode === 'model'} onclick={() => (outputMode = 'model')}>{coachCopy.output.models}</button>
                  <button type="button" role="tab" aria-selected={outputMode === 'project'} onclick={() => (outputMode = 'project')}>{coachCopy.output.projects}</button>
                </div>
              </div>
              <div class="output-list">
                {#each activeOutputRows as row (row.name)}
                  <button type="button" class="analysis-row" onkeydown={browseRows} aria-pressed={row.name===selectedOutputKey} style:--rank-fill={`${rankPercent(row.value)}%`} title={rankLabel(snapshot.copy.timeline.relative_rank, row.value)} onclick={() => (selectedOutputKey = row.name)}><span class="output-name">{row.name}<span class="sr-only">{rankLabel(snapshot.copy.timeline.relative_rank, row.value)}</span></span><span class="mono output-count">{count(row.calls)}</span></button>
                {/each}
              </div>
              {#if selectedOutput}<div class="output-selected"><span class="dim">{coachCopy.output.selected}</span><strong>{selectedOutput.name}</strong><span class="mono">{count(selectedOutput.calls)} · {selectedOutputShare}</span></div>{/if}
            </section>
          </div>
        {/if}
    {:else}
      <div class="analysis-head">
        <div class="analysis-switch" role="tablist" aria-label={coachCopy.timeline.views_label}>
        <button type="button" role="tab" aria-selected={activityView === 'hours'} onclick={() => (activityView = 'hours')}>{coachCopy.timeline.work_hours}</button>
        <button type="button" role="tab" aria-selected={activityView === 'calendar'} onclick={() => (activityView = 'calendar')}>{coachCopy.timeline.calendar_view}</button>
        <button type="button" role="tab" aria-selected={activityView === 'projects'} onclick={() => (activityView = 'projects')}>{coachCopy.timeline.projects_view}</button>
          <button role="tab" aria-selected={activityView==='trends'} onclick={()=>activityView='trends'}>{coachCopy.timeline.period_trend}</button>
        </div>
      </div>
      {#if activityView==='hours'||activityView==='trends'}
        {#if !analytics}
          <QueryStatus {copy} error={analyticsError} retry={loadAnalytics}/>
        {:else if activityView==='hours'}
          <Heatmap {copy} matrix={analytics.hour_day} coach/>
          {#if analytics.hour_day.length}
            <ActivityProfile {copy} matrix={analytics.hour_day}/>
          {/if}
        {:else}
          <ActivityPulse series={analytics} {copy} title={coachCopy.timeline.period_trend}/>
        {/if}
      {:else if activityView==='projects'}
        <DashboardLoader {snapshot} let:dashboard>
          <CoachProjects {dashboard} {coach} {copy} {openProject}/>
        </DashboardLoader>
      {:else}
          {#if coach.timeline_grid.length === 0}
            <p class="coach-empty">{coachCopy.timeline.empty}</p>
          {:else}
            <div class="analysis-split calendar">
              <CalendarBars days={coach.timeline_grid} selected={selectedDay} ariaLabel={coachCopy.timeline.calendar} emptyLabel={coachCopy.timeline.empty} barsLabel={coachCopy.timeline.bars_label} averageLabel={coachCopy.timeline.average_label} detailLabel={(day, turns) => `${day} · ${tpl(coachCopy.timeline.turns, { count: count(turns) })}`} onSelect={(day) => (selectedDay = day)} />
              <div class="analysis-detail day-summary">
                <span class="analysis-label">{coachCopy.timeline.day}</span><strong class="mono day-value">{selectedDay}</strong><span class="day-weekday">{dayWeekday(selectedDay)}</span>
                {#if timeline}<div class="day-facts mono"><span>{tpl(coachCopy.timeline.sessions, { count: timeline.rows.length })}</span><span>{tpl(coachCopy.timeline.turns, { count: count(timeline.rows.reduce((sum, row) => sum + row.turns, 0)) })}</span>{#if timeline.total_cost}<span class="day-cost">{timeline.total_cost}</span>{/if}{#if timeline.max_concurrent > 1}<span class="overlap-badge">{tpl(coachCopy.timeline.overlap, { count: timeline.max_concurrent })}</span>{/if}</div>{/if}
                <p>{coachCopy.timeline.calendar_hint}</p>
              </div>
            </div>
            {#if timeline?.rows.length}
              <section class="session-lanes calendar-session-lanes">
                <div class="analysis-head"><div><h3>{coachCopy.timeline.session_activity}</h3><p>{coachCopy.timeline.session_hint}</p></div></div>
                <SessionTimeline rows={timeline.rows} windowStartMin={timeline.window_start_min} windowEndMin={timeline.window_end_min} headers={{ time: snapshot.copy.tables.time, project: snapshot.copy.tables.project, tool: snapshot.copy.tables.tool, turns: coachCopy.timeline.turns_header, cost: snapshot.copy.tables.cost }} ariaLabel={coachCopy.timeline.title} emptyLabel={coachCopy.timeline.empty} selectedKey={selectedSessionKey} onSelect={selectSession} />
              </section>
          {#if sessionDetail}
            {#key sessionDetail.key}
              <div class="embedded">
                <SessionView bind:this={calendarView} {snapshot} session={sessionDetail} embedded
                  backLabel={coachCopy.findings.open_session} closeSession={()=>openSession(selectedSessionKey)}/>
              </div>
            {/key}
          {:else if sessionError || sessionLoading}
            <QueryStatus {copy} error={sessionError} retry={()=>loadSessionDetail(selectedSessionKey)}/>
          {/if}
        {:else if timelineError || timelineLoading}
          <QueryStatus {copy} error={timelineError} retry={()=>loadTimeline(selectedDay)}/>
        {:else}
          <p class="analysis-placeholder">{coachCopy.timeline.empty}</p>
        {/if}
       {/if}
      {/if}
    {/if}
  {/if}
<style>
  .findings {
    grid-template-columns: minmax(305px, 0.8fr) minmax(430px, 1.35fr);
  }
  .finding-list,
  .findings .analysis-detail {
    max-height: clamp(350px, 100vh - 340px, 850px);
    overflow: auto;
    overscroll-behavior: contain;
  }
  .finding-list .analysis-row {
    display: grid;
    grid-template-columns: 1fr auto 60px 14px;
    gap: 10px;
    white-space: normal;
  }
  .name {
    font-size: 13px;
    font-weight: 550;
  }
  .name small {
    display: block;
    color: var(--color-muted);
    margin-top: 4px;
    font-size: 11px;
    font-weight: 400;
  }
  .finding-list .mono,
  .output-count {
    font-size: 12px;
    text-align: right;
  }
  .finding-detail-head,
  .setup-finding-head,
  .restore,
  .evidence-list li,
  .evidence-meta,
  .day-facts,
  .output-selected {
    display: flex;
    align-items: center;
    gap: 10px;
    justify-content: space-between;
  }
  .finding-detail-head .dim,
  .restore,
  .evidence-meta,
  .setup-subtitle,
  .day-summary p,
  .analysis-head p,
  .coverage-note {
    color: var(--color-muted);
    font-size: 12px;
    line-height: 1.5;
    margin: 5px 0;
  }
  .finding-detail-kpis {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
    border-block: 1px solid var(--color-border-soft);
    padding: 16px 0;
    margin: 18px 0;
  }
  .finding-detail-kpis :global(.stat-value) {
    font-size: 17px;
  }
  .finding-detail-section {
    margin-top: 18px;
  }
  h4 {
    margin: 0 0 6px;
    font-weight: 560;
    font-size: 13px;
  }
  .finding-detail-section p,
  .setup p {
    margin: 4px 0 0;
    line-height: 1.55;
    font-size: 13px;
  }
  .finding-detail-section .finding-signal {
    color: var(--color-muted);
  }
  .finding-next-move h4 {
    color: var(--color-primary);
  }
  .evidence-list,
  .setup-findings {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .evidence-list li,
  .setup-finding {
    border-top: 1px solid var(--color-border-soft);
    padding: 8px 0;
  }
  .evidence-list button {
    background: none;
    border: none;
    padding: 6px;
    text-align: left;
    font-size: 12px;
  }
  .evidence-list button:enabled:hover {
    background: var(--color-neutral-hover);
    color: var(--color-primary);
  }
  .evidence-row {
    min-width: 0;
    flex: 1;
    justify-content: flex-start;
    align-items: flex-start;
    gap: 12px;
    white-space: normal;
    line-height: 1.5;
  }
  .evidence-row:disabled {
    opacity: 1;
  }
  .evidence-body {
    min-width: 0;
    flex: 1;
    overflow-wrap: anywhere;
  }
  .evidence-text {
    white-space: pre-wrap;
  }
  .evidence-index,
  .evidence-ignore,
  .evidence-meta {
    color: var(--color-muted);
  }
  .evidence-meta {
    font-size: 11px;
    flex-wrap: wrap;
    justify-content: start;
    margin-bottom: 0;
  }
  .restore {
    justify-content: end;
    margin-top: 10px;
  }
  .setup {
    margin-top: 18px;
    border-block: 1px solid var(--color-border-soft);
  }
  .setup summary {
    cursor: pointer;
    font-size: 13px;
    padding: 14px 0;
    font-weight: 550;
  }
  .setup p {
    margin-bottom: 10px;
  }
  .setup-finding-head {
    font-size: 13px;
  }
  .output > div:nth-last-child(-n + 2) > strong {
    font: 560 15px var(--font-ui);
    line-height: 1.5;
  }
  .output-explorer {
    grid-template-columns: minmax(0, 1.4fr) minmax(344px, 1fr);
  }
  .output-trend {
    padding: 20px 22px 22px 0;
  }
  .output-list {
    max-height: clamp(200px, 36vh, 480px);
    overflow: auto;
  }
  .output-list button {
    display: flex;
    justify-content: space-between;
    gap: 18px;
    position: relative;
  }
  .output-list button::after {
    content: '';
    height: 2px;
    position: absolute;
    bottom: 0;
    left: 0;
    width: var(--rank-fill);
    background: var(--color-secondary);
  }
  .output-name,
  .output-selected strong {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .output-selected {
    padding-top: 18px;
    font-size: 12px;
  }
  .output-selected .mono {
    white-space: nowrap;
  }
  .calendar {
    grid-template-columns: minmax(0, 2fr) minmax(265px, 1fr);
    margin-bottom: 22px;
  }
  .calendar > :global(div:first-child) {
    margin-right: 18px;
  }
  .day-value {
    font-size: 19px;
    margin-right: 8px;
  }
  .day-weekday {
    color: var(--color-muted);
  }
  .day-facts {
    flex-wrap: wrap;
    justify-content: start;
    margin: 14px 0;
    font-size: 13px;
  }
  .day-cost {
    color: var(--color-primary);
  }
  .embedded {
    height: clamp(480px, 75vh, 850px);
    margin-top: 24px;
  }
</style>
