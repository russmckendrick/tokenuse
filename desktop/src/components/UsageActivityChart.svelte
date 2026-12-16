<script lang="ts">
  import Contours from '../charts/Contours.svelte';
  import { ridgeY } from '../charts/landscape';
  import { bucketAt } from '../lib/chartMath';
  import { count } from '../format';
  import type { CopyDeck, ToolLimitSection } from '../types';
  let {
    usage,
    tone,
    ariaLabel,
    copy
  }: {
    usage: ToolLimitSection['usage'];
    tone: string;
    ariaLabel: string;
    copy: CopyDeck;
  } = $props();
  const tones: Record<string, string> = {
    orange: 'primary',
    magenta: 'magenta',
    blue: 'secondary',
    green: 'tertiary',
    cyan: 'cyan',
    yellow: 'warning'
  };
  const accent = $derived(`var(--color-${tones[tone] ?? tones.cyan})`);
  const buckets = $derived(usage.hourly_tokens ?? usage.buckets);
  const unit = $derived(usage.hourly_tokens ? copy.metrics.tokens : copy.desktop.of_peak);
  const ramp = $derived(
    tone === 'magenta' ? 'orchid' : tone === 'orange' || tone === 'yellow' ? 'pulse' : 'flow'
  );
  const max = $derived(Math.max(0, ...buckets));
  let hover = $state(-1);
  const index = $derived(hover >= 0 && hover < buckets.length ? hover : buckets.indexOf(max));
  const x = (i: number) => ((i + 0.5) * 100) / buckets.length;
  const reading = $derived(count(buckets[index]) + (usage.hourly_tokens ? '' : '%'));
  function preview(e: PointerEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    hover = bucketAt((e.clientX - rect.left) / rect.width, buckets.length);
  }
  function label(i: number) {
    const ago = buckets.length - 1 - i;
    return ago === 0
      ? copy.desktop.latest_hour
      : copy.desktop.hours_ago.replace('{start}', String(ago)).replace('{end}', String(ago + 1));
  }
</script>

<span class="cadence" style:--accent={accent} role="img"
  aria-label={ariaLabel+(max?' · '+label(index)+' · '+reading+' '+unit:'')}>
  <span class="readout">
    <span>{copy.tray.hours_24}</span>
    {#if max}
      <span>{label(index)} <b class="mono">{reading}</b> {unit}</span>
    {/if}
  </span>
  {#if max}
    <span class="analysis-plot" role="presentation" onpointermove={preview} onpointerleave={()=>hover=-1} onpointercancel={()=>hover=-1}>
      <Contours values={buckets} {ramp}/>
      <i class="crosshair" style:left={x(index)+'%'}></i>
      <i class="marker" style:--mark={accent} style:left={x(index)+'%'} style:top={ridgeY(buckets[index],max)+'%'}></i>
    </span>
  {:else}
    <span class="idle">{usage.calls?count(0)+' '+unit:copy.usage.idle}</span>
  {/if}
</span>

<style>
  .cadence {
    display: flex;
    flex-direction: column;
    gap: 6px;
    height: 100%;
    min-height: 0;
    container-type: inline-size;
  }
  .readout {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    color: var(--color-muted);
    font-size: 11px;
    font-weight: 450;
    white-space: normal;
    line-height: 15px;
  }
  .readout span:last-child {
    text-align: right;
  }
  b {
    color: var(--color-on-surface);
    margin-left: 6px;
  }
  .analysis-plot {
    display: block;
    flex: 1;
    min-height: 48px;
  }
  .idle {
    color: var(--color-muted);
    padding-block: 12px;
  }
  @container (max-width:245px) {
    .readout {
      font-size: 10px;
      flex-wrap: wrap;
    }
  }
</style>
