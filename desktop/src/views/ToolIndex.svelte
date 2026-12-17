<script lang="ts" module>
  const history = { search: '', top: 0 };
  const compact = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });
</script>
<script lang="ts">
  import { ArrowUpDown, ChevronRight, Clock3, Search } from '@lucide/svelte';
  import FocusTrend from '../charts/FocusTrend.svelte';
  import MiniTrend from '../charts/MiniTrend.svelte';
  import { toolColor } from '../charts/colors';
  import GaugeBar from '../components/GaugeBar.svelte';
  import IndexHeader from '../components/IndexHeader.svelte';
  import { count } from '../format';
  import ProviderIcon from '../icons/ProviderIcon.svelte';
  import { bucketAt } from '../lib/chartMath';
  import { percent } from '../lib/flowData';
  import { toolIndex } from '../lib/toolIndex';
  import type { Route, RouteToolId } from '../lib/router.svelte';
  import type { DesktopSnapshot, PlanValueMetric } from '../types';

  let {
    snapshot,
    navigate,
    setSort
  }: { snapshot: DesktopSnapshot; navigate: (route: Route) => void; setSort: (event: Event) => void } =
    $props();
  let search = $state(history.search);
  let pinned = $state(''),
    preview = $state<number | null>(null);
  const copy = $derived(snapshot.copy),
    d = $derived(copy.desktop);
  const { rows, calls, hourly, tokens } = $derived(toolIndex(snapshot.usage.sections, search));
  const leader = $derived(rows[0]);
  const plans = $derived(rows.filter((row) => row.plan_value || row.limits.some((l) => !l.stale)));
  const labels = $derived(
    Array.from({ length: 24 }, (_, i) =>
      i === 23 ? d.latest_hour : d.hours_ago.replace('{start}', String(23 - i)).replace('{end}', String(24 - i))
    )
  );
  const peak = (values: number[]) => values.indexOf(Math.max(...values));
  const selected = $derived(preview ?? (pinned ? labels.indexOf(pinned) : peak(hourly)));
  const toolId = (name: string) =>
    snapshot.tools.find((option) => option.value !== 'all' && option.label === name)?.value as
      RouteToolId | undefined;
  const open = (tool: RouteToolId | undefined) => {
    if (tool) navigate({ page: 'tools', tool });
  };
  function planText(plan: PlanValueMetric) {
    return copy.usage.plan_value_line
      .replace('{month_cost}', plan.month_cost)
      .replace('{price}', plan.price)
      .replace('{multiple}', plan.multiple);
  }
  function inspect(e: PointerEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    preview = bucketAt((e.clientX - rect.left) / rect.width, 24);
  }
  function restore(node: HTMLDivElement) {
    node.scrollTop = history.top;
  }
  $effect(() => {
    if (search !== history.search) {
      preview = null;
      history.top = 0;
      history.search = search;
    }
  });
</script>

<section class="tools">
  <IndexHeader title={copy.nav.tools} length={rows.length} placeholder={d.filter_tools} bind:query={search}/>
  {#if rows.length===0}
    <p><Search size={16}/>{copy.graph.search_no_results}</p>
  {:else}
    {#if tokens}
      <FocusTrend values={hourly} {labels} {copy} format={count} total={compact.format(tokens)} label={copy.metrics.tokens}
        series={rows.map(r=>({label:r.tool,history:r.usage.hourly_tokens??[],ink:toolColor(toolId(r.tool)??'')}))}
        bind:pinned bind:preview tickWidth={98}>
        <span class="context">{d.rolling_hours} · <b class="mono">{count(calls)}</b> {calls===1?d.single_call:copy.metrics.calls}</span>
      </FocusTrend>
    {:else}
      <p><Clock3 size={16}/>{d.rolling_hours} · <b class="mono">{count(calls)}</b> {calls===1?d.single_call:copy.metrics.calls}</p>
    {/if}
    <div class="row labels">
      <span>{copy.filters.tool}</span>
      <span>{tokens?d.hourly_tokens:d.hourly_activity}</span>
      <span class="number">{copy.metrics.calls}</span>
      <span class="number">{copy.metrics.tokens}</span>
      <span class="number">{copy.metrics.cost}</span>
    </div>
    {#key search}
    <div class="ledger" use:restore onscroll={e=>history.top=e.currentTarget.scrollTop}>
      {#each rows as row (row.tool)}
        {@const usage=row.usage}
        {@const id=toolId(row.tool)}
        {@const series=usage.hourly_tokens??usage.buckets}
        {@const index=selected>=0?selected:peak(series)}
        {@const active=usage.calls>0||series.some(Boolean)}
        <button class="row" class:active disabled={!id} onclick={()=>open(id)} title={copy.usage.open_tool.replace('{tool}',row.tool)}
          style:--ink={toolColor(id??'')}>
          <span class="identity">
            {#if id}<ProviderIcon kind="tool" {id} size={16}/>{/if}
            <span><strong>{row.tool}</strong>
              {#if active}<small>{copy.usage.seen} <span class="mono">{usage.last_seen}</span></small>{/if}
            </span>
            {#if calls}<i style:width={usage.calls/leader.usage.calls*100+'%'}></i>{/if}
          </span>
          {#if series.some(Boolean)}
            <span class="spark" role="presentation" onpointermove={inspect} onpointercancel={()=>preview=null} onpointerleave={()=>preview=null}>
              <span class="mini">
                <MiniTrend values={series}/>
                <i style:left={(index+.5)/24*100+'%'}></i>
              </span>
              <small>{labels[index]} <b class="mono">{count(series[index])}{usage.hourly_tokens?'':'%'}</b>{usage.hourly_tokens?'':' '+d.of_peak}</small>
            </span>
          {:else}
            <small>{active?count(0)+' '+copy.metrics.tokens:d.idle_tool}</small>
          {/if}
          <span class="number mono">{count(usage.calls)}
            {#if active&&calls}<small>{percent(usage.calls,calls)}</small>{/if}
          </span>
          <span class="number mono">{usage.tokens}</span>
          <strong class="number mono">{usage.cost}</strong>
          <ChevronRight size={14}/>
        </button>
      {/each}
      <div class="details">
        {#if plans.length}
          <section>
            <h3>{d.limits}</h3>
            {#each plans as plan (plan.tool)}
              {@const id=toolId(plan.tool)}
              <button class="plan" disabled={!id} onclick={()=>open(id)}>
                <span class="caption">
                  {#if id}<ProviderIcon kind="tool" {id} size={16}/>{/if}
                  <strong>{plan.tool}</strong><ChevronRight size={14}/>
                </span>
                {#each plan.limits.filter(l=>!l.stale) as limit}
                  <span class="limit">
                    <span>{limit.scope} {limit.window}
                      <small>{limit.plan==='-'?'':limit.plan+' · '}{limit.reset}</small>
                    </span>
                    <GaugeBar used={limit.used} ariaLabel={plan.tool+' '+limit.scope+' '+limit.window} usedSuffix={copy.usage.used_suffix}/>
                    <span class="number mono">{limit.left}</span>
                  </span>
                {/each}
                {#if plan.plan_value}<small>{copy.usage.plan_value} · <span class="mono">{planText(plan.plan_value)}</span></small>{/if}
              </button>
            {/each}
          </section>
        {/if}
        {#if leader.models.length}
          {@const id=toolId(leader.tool)}
          <section>
            <div class="models-head">
              <h3>{leader.tool} · {d.top_models}</h3>
              <label>
                <ArrowUpDown size={13}/>
                <select aria-label={d.sort_aria} onchange={setSort}>
                  {#each snapshot.sorts as sort}
                    <option value={sort.value} selected={snapshot.sort===sort.value}>{sort.label}</option>
                  {/each}
                </select>
              </label>
            </div>
            <div class="model labels"><span>{copy.tables.model}</span><span class="number">{copy.metrics.calls}</span>
              <span class="number">{copy.metrics.tokens}</span><span class="number">{copy.metrics.cost}</span>
            </div>
            {#each leader.models as model}
              <button class="model" style:--ink={toolColor(id??'')}
                onclick={()=>navigate({page:'models',model:{id:model.canonical_id,label:model.name}})}>
                <span class="model-name" title={model.name}>{model.name}<i style:width={model.value+'%'}></i></span>
                <span class="number mono">{count(model.calls)}</span>
                <span class="number mono">{model.tokens}</span>
                <span class="number mono">{model.cost}</span>
              </button>
            {/each}
          </section>
        {/if}
      </div>
    </div>
    {/key}
  {/if}
</section>

<style>
  .tools {
    display: flex;
    flex-direction: column;
    height: 100%;
    container-type: inline-size;
  }
  .ledger {
    overflow: auto;
    min-height: 0;
    overscroll-behavior: contain;
  }
  .tools > :global(header),
  .tools > :global(.focus-trend),
  .labels {
    flex: none;
  }
  .context,
  small,
  p,
  .labels {
    color: var(--color-muted);
    font-weight: 450;
  }
  .context {
    font-size: 12px;
  }
  b,
  .context b {
    color: var(--color-on-surface);
    font-weight: 550;
  }
  button,
  .row,
  .model {
    border: 0;
    border-bottom: 1px solid var(--color-border-row);
    border-radius: 0;
    background: none;
    display: grid;
    text-align: left;
    align-items: center;
    font-size: 12px;
    padding: 0 9px;
    width: 100%;
    justify-content: stretch;
  }
  .row {
    grid-template-columns:
      minmax(126px, 1.3fr) minmax(168px, 2.25fr) minmax(58px, 0.55fr) minmax(64px, 0.68fr)
      minmax(79px, 0.7fr) 15px;
    gap: clamp(10px, 2.7cqw, 42px);
  }
  button {
    cursor: pointer;
  }
  button:hover,
  button:focus-visible {
    background: var(--color-neutral-hover);
  }
  button:is(:hover, :focus-visible) .model-name,
  button:is(:hover, :focus-visible) .identity strong,
  button:is(:hover, :focus-visible) .caption strong,
  button:is(:hover, :focus-visible) > :global(svg) {
    color: var(--color-primary);
  }
  .row > :global(svg),
  .caption > :global(svg) {
    color: var(--color-muted-2);
  }
  button.row {
    min-height: 45px;
    color: var(--color-muted);
  }
  button.active {
    height: 72px;
    color: var(--color-on-surface);
  }
  .identity,
  .caption,
  p {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .identity {
    height: 100%;
    position: relative;
  }
  .identity i,
  .model-name i {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 2px;
    background: var(--ink);
    opacity: 0.7;
  }
  .number {
    text-align: right;
    white-space: nowrap;
  }
  .active > strong.number {
    color: var(--color-primary);
  }
  strong {
    font-size: 13px;
    font-weight: 550;
  }
  small {
    font-size: 11px;
    display: block;
    margin-top: 3px;
  }
  .spark {
    display: block;
    color: var(--ink);
    min-width: 0;
  }
  .mini {
    position: relative;
    height: 32px;
    display: block;
  }
  .mini i {
    position: absolute;
    top: 0;
    bottom: 0;
    border-left: 1px dashed currentColor;
    opacity: 0.72;
  }
  .spark b {
    color: var(--ink);
    margin-left: 6px;
  }
  .details {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 360px), 1fr));
    gap: clamp(24px, 3cqw, 60px);
    padding-top: 20px;
  }
  .models-head,
  .details section > h3 {
    height: 40px;
    padding: 0 9px 8px;
    border-bottom: 1px solid var(--color-border-soft);
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  label {
    position: relative;
  }
  label :global(svg) {
    position: absolute;
    top: 8px;
    left: 7px;
    pointer-events: none;
    color: var(--color-muted);
  }
  select {
    font-size: 12px;
    min-height: 28px;
    padding: 4px 8px 4px 26px;
    cursor: pointer;
    background: var(--color-neutral);
  }
  h3 {
    font-size: 15px;
    letter-spacing: -0.02em;
    font-weight: 560;
    margin: 0;
  }
  .plan {
    padding: 12px 9px;
    gap: 9px;
  }
  .limit {
    display: grid;
    grid-template-columns: 1.2fr 1fr minmax(66px, auto);
    gap: 10px;
    align-items: center;
  }
  .model {
    grid-template-columns: minmax(110px, 2fr) minmax(50px, 0.72fr) minmax(56px, 0.85fr) minmax(62px, 0.9fr);
    gap: 10px;
    height: 45px;
  }
  .model-name {
    position: relative;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    line-height: 29px;
  }
  .labels {
    height: 36px;
    font-size: 11px;
    font-weight: 500;
  }
  @container (max-width:780px) {
    .row {
      gap: 12px;
    }
    .details {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
