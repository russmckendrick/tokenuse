<script lang="ts">
  import { arc, pie, type PieArcDatum } from 'd3';
  import { browseRows } from '../lib/chartMath';
  import { count } from '../format';
  import type { ShareMetric } from '../types';
  import { providerColor, seriesColor, toolColor } from './colors';
  let {
    rows,
    centerLabel = '',
    colorBy = 'series',
    ariaLabel = '',
    emptyLabel = '',
    callsLabel = ''
  }: {
    rows: ShareMetric[];
    centerLabel?: string;
    colorBy?: 'provider' | 'tool' | 'series';
    ariaLabel?: string;
    emptyLabel?: string;
    callsLabel?: string;
  } = $props();
  let pinned = $state(''),
    preview = $state('');
  const focus = $derived(
    rows.find((r) => r.key === (preview || pinned)) ?? rows.find((r) => r.share > 0) ?? rows[0]
  );
  const parts = $derived(
    pie<ShareMetric>()
      .value((r) => Math.max(0, r.share))
      .sort(null)(rows)
      .filter((s) => s.value > 0)
  );
  const uid = $props.id();
  const shape = arc<PieArcDatum<ShareMetric>>()
    .innerRadius(75)
    .outerRadius(94)
    .cornerRadius(2.5)
    .padAngle(0.012);
  function color(r: ShareMetric, i: number) {
    return colorBy === 'provider'
      ? providerColor(r.key)
      : colorBy === 'tool'
        ? toolColor(r.key, i)
        : seriesColor(i);
  }
  function pct(r: ShareMetric) {
    return (r.share / 10).toLocaleString(undefined, { maximumFractionDigits: 1 }) + '%';
  }
</script>
<section class="ring" class:large={!!callsLabel} aria-label={ariaLabel}>
  {#if rows.length}
    <div class="circle">
      <svg viewBox="-108 -108 216 216" role="img" aria-label={ariaLabel}>
        <defs>
          <radialGradient id={uid} gradientUnits="userSpaceOnUse" cx="0" cy="0" r="94">
            {#each [75,79,83,87,91] as r}
              <stop offset={r/94} stop-color="var(--color-surface)" stop-opacity=".6"/>
              <stop offset={(r+1)/94} stop-color="var(--color-surface)" stop-opacity=".05"/>
            {/each}
            <stop offset="1" stop-color="var(--color-surface)" stop-opacity="0"/>
          </radialGradient>
        </defs>
        <g fill="none" stroke="var(--color-muted-2)" transform="rotate(-90)">
          <circle r="102" pathLength="100" stroke-width="3" stroke-dasharray=".10 .90" opacity=".55"/>
          <circle r="103" pathLength="100" stroke-width="6" stroke-dasharray=".16 9.84"/>
        </g>
        <circle r="84" fill="none" stroke="var(--color-bar-empty)" stroke-width="18"/>
        {#each parts as part,i}
          {@const active=part.data.key===focus.key}
          <g transform={active?'scale(1.04)':'scale(1)'}>
          <path d={shape(part)??''} fill={color(part.data,part.index)} opacity={active?1:.62}
            role="button" tabindex="-1" aria-label={part.data.label}
            onpointerenter={()=>preview=part.data.key} onpointerleave={()=>preview=''}
            onclick={()=>pinned=part.data.key} onkeydown={e=>{if(e.key==='Enter')pinned=part.data.key}}>
            <title>{part.data.label} · {pct(part.data)} · {part.data.cost}</title>
          </path>
          <path d={shape(part)??''} fill={`url(#${uid})`} pointer-events="none"/>
          </g>
        {/each}
      </svg>
      <div class="center">
        <small>{centerLabel}</small><strong class="mono">{pct(focus)}</strong>
        <span>{focus.label}</span>
      </div>
    </div>
    <div class="entries">
      {#each rows as row,i}
        <button class="analysis-row" aria-pressed={focus.key===row.key} style:--mark={color(row,i)}
          onclick={e=>{pinned=row.key;e.currentTarget.focus({preventScroll:true})}} onkeydown={browseRows}
          onpointerenter={()=>preview=row.key} onpointerleave={()=>preview=''} title={row.label}>
          <i class="analysis-mark"></i><span>{row.label}</span>
          {#if callsLabel}<small>{count(row.calls)} {callsLabel}</small>{/if}
          <b class="mono">{row.cost}</b><span class="mono">{pct(row)}</span>
        </button>
      {/each}
    </div>
  {:else}
    <div class="analysis-placeholder">{emptyLabel}</div>
  {/if}
</section>
<style>
  .ring {
    display: grid;
    grid-template-columns: 34% minmax(0, 1fr);
    gap: 14px;
    align-items: center;
    min-height: 188px;
  }
  .large {
    grid-template-columns: 34% minmax(0, 1fr);
    gap: 30px;
    min-height: 320px;
    padding-block: 18px;
  }
  .circle {
    position: relative;
    max-width: 200px;
    width: 100%;
    justify-self: center;
  }
  .large .circle {
    max-width: 352px;
  }
  svg {
    display: block;
    width: 100%;
  }
  path {
    cursor: pointer;
  }
  g,
  path {
    transition:
      opacity var(--motion-fast),
      transform var(--motion-fast);
  }
  .center {
    position: absolute;
    inset: 0;
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 5px;
    pointer-events: none;
  }
  small,
  .mono:last-child {
    font-size: 11px;
    color: var(--color-muted);
  }
  .center span {
    font-size: 12px;
    max-width: 68%;
  }
  strong {
    font-size: clamp(16px, 1.5vw, 24px);
    font-weight: 560;
    letter-spacing: -0.04em;
  }
  .large strong {
    font-size: clamp(24px, 3vw, 44px);
  }
  .large .center span {
    font-size: 14px;
  }
  button {
    display: grid;
    grid-template-columns: 8px minmax(0, 1fr) auto 48px;
    gap: 8px;
    min-height: 42px;
    padding: 10px 8px;
    font-size: 12px;
  }
  .large button {
    grid-template-columns: 8px minmax(0, 1fr) auto minmax(110px, 0.8fr) 60px;
    gap: 14px;
    font-size: 14px;
    min-height: 58px;
    padding-inline: 18px;
  }
  b {
    font-weight: 520;
  }
  .mono {
    text-align: right;
  }
  span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @media (max-width: 1150px) {
    .large button {
      gap: 8px;
      font-size: 12px;
      padding: 10px;
    }
    .large {
      gap: 16px;
    }
  }
</style>
