import type { ToolLimitSection } from '../types';

export function toolIndex(sections: ToolLimitSection[], search: string) {
  const query = search.trim().toLowerCase();
  const rows = sections
    .filter(
      (s) =>
        s.tool.toLowerCase().includes(query) || s.models.some((m) => m.name.toLowerCase().includes(query))
    )
    .sort((a, b) => b.usage.calls - a.usage.calls || a.tool.localeCompare(b.tool));
  const calls = rows.reduce((n, row) => n + row.usage.calls, 0);
  // Normalized sample series have independent peaks. They cannot be added.
  const hourly = rows.every((row) => row.usage.hourly_tokens?.length === 24)
    ? Array.from({ length: 24 }, (_, i) =>
        rows.reduce((total, row) => total + row.usage.hourly_tokens![i], 0)
      )
    : [];
  const tokens = hourly.reduce((a, b) => a + b, 0);
  return { rows, calls, hourly, tokens };
}
