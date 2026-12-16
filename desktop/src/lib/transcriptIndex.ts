import type { TranscriptBucket } from '../types';

type Row = TranscriptBucket & { hours: number[]; latest: number | null };

// The archive sends newest first. A session can cross both hours and
// projects, so filter the buckets before collapsing them into session rows.
export function browseTranscripts(index: TranscriptBucket[], tool: string, project: string) {
  const rows = new Map<string, Row>();
  const months = new Map<number, number>();
  const days = new Map<number, number>();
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
      months.set(month, (months.get(month) ?? 0) + bucket.entries);
      days.set(date.getDate(), (days.get(date.getDate()) ?? 0) + bucket.entries);
    }
  }
  const labels: string[] = [],
    values: number[] = [];
  if (months.size) {
    const daily = months.size === 1;
    const counts = daily ? days : months;
    const pad = (n: number) => String(n).padStart(2, '0');
    const monthLabel = (m: number) => Math.floor(m / 12) + '-' + pad((m % 12) + 1);
    const start = monthLabel(Math.min(...months.keys()));
    for (let i = Math.min(...counts.keys()); i <= Math.max(...counts.keys()); i++) {
      labels.push(daily ? start + '-' + pad(i) : monthLabel(i));
      values.push(counts.get(i) ?? 0);
    }
  }
  return { rows: [...rows.values()], entries, labels, values, tools: tools.size, projects: projects.size };
}
