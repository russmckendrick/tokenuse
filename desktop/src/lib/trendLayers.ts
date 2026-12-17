export type TrendSeries = { label: string; history: number[]; ink?: string };

// Group matching projects before ranking. Only dated values belong on the
// plot. Preserve each quiet interval, including those in the combined tail.
export function trendLayers(series: TrendSeries[], other: string, limit: number) {
  const groups = new Map<string, TrendSeries & { total: number }>();
  for (const row of series) {
    const total = row.history.reduce((n, v) => n + v, 0);
    if (!total) continue;
    const existing = groups.get(row.label);
    if (existing) {
      existing.total += total;
      row.history.forEach((v, i) => (existing.history[i] += v));
    } else groups.set(row.label, { ...row, history: row.history.slice(), total });
  }
  const ranked = [...groups.values()].sort((a, b) => b.total - a.total);
  if (ranked.length <= limit) return ranked;
  const rest = ranked.splice(limit - 1);
  const history = rest[0].history.map((_, i) => rest.reduce((n, r) => n + r.history[i], 0));
  ranked.push({
    label: other,
    history,
    total: history.reduce((n, v) => n + v, 0),
    ink: 'var(--color-muted-2)'
  });
  return ranked;
}
