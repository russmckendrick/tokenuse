import type { ModelIndex, ModelCatalogEntry, PeriodId, SessionIndexRow, SessionOption } from '../types';

export function indexTotals(rows: { spend: number; calls: number; history: number[] }[], buckets: string[]) {
  const history = buckets.map(() => 0);
  let calls = 0,
    spend = 0;
  for (const row of rows) {
    calls += row.calls;
    spend += row.spend;
    row.history.forEach((value, i) => (history[i] += value));
  }
  return { history, calls, spend };
}

type Comparison = {
  model: ModelCatalogEntry;
  ranges: Partial<Record<PeriodId, ModelCatalogEntry>>;
};

export function compareModels(catalogs: Map<PeriodId, ModelIndex>, period: PeriodId) {
  // Inactive models retain their other columns but contribute nothing to the
  // selected period. Preserve the server's spend order in both sections.
  const rows = new Map<string, Comparison>();
  const add = (model: ModelCatalogEntry) => {
    if (!rows.has(model.canonical_id)) rows.set(model.canonical_id, { model, ranges: {} });
  };
  catalogs.get(period)?.rows.forEach(add);
  catalogs.get('all-time')?.rows.forEach(add);
  for (const [id, index] of catalogs) {
    for (const entry of index.rows) {
      add(entry);
      rows.get(entry.canonical_id)!.ranges[id] = entry;
    }
  }
  return [...rows.values()];
}

export function modelMatches(rows: Comparison[], period: PeriodId, buckets: string[], needle: string) {
  const groups = new Map<string, { provider: string; label: string; entries: Comparison[]; spend: number }>();
  const active: ModelCatalogEntry[] = [];
  let length = 0;
  for (const row of rows) {
    const m = row.model;
    if (
      needle &&
      ![m.name, m.family, m.canonical_id, m.provider_label, m.provider].some((value) =>
        value.toLowerCase().includes(needle)
      )
    )
      continue;
    let group = groups.get(m.provider);
    if (!group) {
      group = { provider: m.provider, label: m.provider_label, entries: [], spend: 0 };
      groups.set(m.provider, group);
    }
    length++;
    group.entries.push(row);
    const current = row.ranges[period];
    if (current) {
      group.spend += current.spend;
      active.push(current);
    }
  }
  return { groups: [...groups.values()], length, active: active.length, ...indexTotals(active, buckets) };
}

export function sessionMatches<
  T extends SessionOption & { models?: SessionIndexRow['models']; displayDate?: string }
>(rows: T[], needle: string) {
  return needle
    ? rows.filter((row) =>
        [
          row.project,
          row.tool,
          row.date,
          row.displayDate ?? '',
          row.key,
          ...(row.models?.map(([label]) => label) ?? [])
        ].some((value) => value.toLowerCase().includes(needle))
      )
    : rows;
}
