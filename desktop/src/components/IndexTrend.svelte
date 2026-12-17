<script lang="ts">
  import type { TrendSeries } from '../lib/trendLayers';
  import FocusTrend from '../charts/FocusTrend.svelte';
  import type { Ramp } from '../charts/landscape';
  import { count } from '../format';
  import { money } from '../lib/flowData';
  import type { CopyDeck, DatedIndex } from '../types';

  let {
    index,
    totals,
    series,
    copy,
    secondary,
    quantity,
    ramp = 'pulse'
  }: {
    index: DatedIndex<unknown>;
    series: TrendSeries[];
    totals: { spend: number; calls: number; history: number[] };
    copy: CopyDeck;
    secondary: string;
    quantity: string;
    ramp?: Ramp;
  } = $props();
  const format = (value: number) => money(index, value);
</script>

<FocusTrend {series} labels={index.buckets} values={totals.history} {format} {copy} {ramp}
  total={format(totals.spend)} label={copy.graph.weight_spend}>
  <span class="summary"><b class="mono">{count(totals.calls)}</b> {totals.calls===1?copy.desktop.single_call:copy.metrics.calls}
    <span>·</span> <b class="mono">{quantity}</b> {secondary}
  </span>
</FocusTrend>

<style>
  .summary {
    white-space: nowrap;
    font-size: 12px;
    font-weight: 450;
    color: var(--color-muted);
  }
  .summary b {
    font-weight: 540;
    color: var(--color-on-surface);
  }
  .summary span {
    margin: 0 4px;
  }
</style>
