import type { TranscriptBucket } from '../types';

type Row = TranscriptBucket & { hours: number[]; latest: number | null };

// The archive sends newest first. A session can cross both hours and
// projects, so filter the buckets before collapsing them into session rows.
export function browseTranscripts(index: TranscriptBucket[], tool: string, project: string) {
  const rows = new Map<string, Row>();
  const months = new Map<number, number>();
  const days = new Map<number, number>();
  const byTool = new Map<string, Map<number, number>>();
  const projects = new Set<string>();
  const tools = new Set<string>();
  let entries = 0;
  for (const bucket of index) {
    if ((tool && bucket.tool !== tool) || (project && bucket.project !== project)) continue;
    projects.add(bucket.project);
    tools.add(bucket.tool);
    const stamp = Date.parse(bucket.last_timestamp ?? '');
    const date = Number.isFinite(stamp) ? new Date(stamp) : null;
    let row = rows.get(bucket.key);
    if (!row) {
      row = { ...bucket, latest: date?.getTime() ?? null, hours: Array(24).fill(0), entries: 0 };
      rows.set(bucket.key, row);
    }
    row.entries += bucket.entries;
    row.prompt_only &&= bucket.prompt_only;
    entries += bucket.entries;
    if (date) {
      row.hours[date.getHours()] += bucket.entries;
      const month = date.getFullYear() * 12 + date.getMonth();
      let dates = byTool.get(bucket.tool);
      if (!dates) byTool.set(bucket.tool, (dates = new Map()));
      const day = month * 32 + date.getDate();
      dates.set(day, (dates.get(day) ?? 0) + bucket.entries);
      months.set(month, (months.get(month) ?? 0) + bucket.entries);
      days.set(date.getDate(), (days.get(date.getDate()) ?? 0) + bucket.entries);
    }
  }
  const labels: string[] = [],
    values: number[] = [];
  const series: { tool: string; history: number[] }[] = [];
  if (months.size) {
    const daily = months.size === 1;
    const counts = daily ? days : months;
    const pad = (n: number) => String(n).padStart(2, '0');
    const monthLabel = (m: number) => Math.floor(m / 12) + '-' + pad((m % 12) + 1);
    const start = monthLabel(Math.min(...months.keys()));
    const first = Math.min(...counts.keys());
    const last = Math.max(...counts.keys());
    for (let i = first; i <= last; i++) {
      labels.push(daily ? start + '-' + pad(i) : monthLabel(i));
      values.push(counts.get(i) ?? 0);
    }
    for (const [tool, dates] of byTool) {
      const history = labels.map(() => 0);
      for (const [day, n] of dates) history[(daily ? day % 32 : Math.floor(day / 32)) - first] += n;
      series.push({ tool, history });
    }
  }
  return {
    series,
    rows: [...rows.values()],
    entries,
    labels,
    values,
    tools: tools.size,
    projects: projects.size
  };
}
