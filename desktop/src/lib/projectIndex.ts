import type { ProjectIndex } from '../types';

// The overview projection includes sessions, models and capabilities. Keep the
// index independent so searching and scrolling need only the project data.
export function projectMatches(index: ProjectIndex, needle: string) {
  const rows = needle
    ? index.rows.filter((row) =>
        [
          row.name,
          row.identity,
          row.tool_mix,
          ...row.tools.flatMap((t) => [t.label, t.key, t.key.replaceAll('-', ' ')])
        ].some((value) => value.toLowerCase().includes(needle))
      )
    : index.rows;
  const history: number[] = index.buckets.map(() => 0);
  let spend = 0,
    calls = 0;
  const sessions = new Set<number>();
  for (const row of rows) {
    spend += row.spend;
    calls += row.calls;
    for (const id of row.session_indices) sessions.add(id);
    for (let i = 0; i < history.length; i++) history[i] += row.history[i];
  }
  return { rows, history, spend, calls, sessions: sessions.size };
}
