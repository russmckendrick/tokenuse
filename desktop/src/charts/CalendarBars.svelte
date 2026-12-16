<script lang="ts">
  import OutputTrend from './OutputTrend.svelte';
  import type { TimelineGridDay } from '../types';

  export let days: TimelineGridDay[] = [];
  export let selected = '';
  export let ariaLabel = '';
  export let emptyLabel = '';
  export let barsLabel = '';
  export let averageLabel = '';
  export let detailLabel: (day: string, turns: number) => string = (day) => day;
  export let onSelect: (day: string) => void = () => {};

  type Slot = { day: string; turns: number; inPeriod: boolean };

  function parse(day: string): Date {
    const [y, m, d] = day.split('-').map(Number);
    return new Date(y, m - 1, d);
  }

  function fmt(date: Date): string {
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
  }

  // One slot per calendar day from the first shipped day through today, so
  // quiet stretches stay visible as gaps instead of compressing away.
  $: slots = (() => {
    if (!days.length) return [] as Slot[];
    const byDay = new Map(days.map((d) => [d.day, d]));
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    const lastData = parse(days[days.length - 1].day);
    const end = lastData > today ? lastData : today;
    const out: Slot[] = [];
    const cursor = parse(days[0].day);
    while (cursor <= end) {
      const day = fmt(cursor);
      const data = byDay.get(day);
      out.push({ day, turns: data?.turns ?? 0, inPeriod: data?.in_period ?? true });
      cursor.setDate(cursor.getDate() + 1);
    }
    return out;
  })();

  $: rows = slots.map((s) => ({ name: s.day, calls: s.turns, dim: !s.inPeriod }));
</script>

<OutputTrend {rows} {selected} {ariaLabel} {emptyLabel} {barsLabel} {averageLabel} {onSelect}
  averageWindow={7} tickLabel={row=>row.name.slice(5)} detailLabel={row=>detailLabel(row.name,row.calls)}/>
