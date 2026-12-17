import type { CopyDeck, DashboardData, ToolPageData } from '../types';

export type Ranking =
  'projects' | 'models' | 'project_tools' | 'by_activity' | 'sessions' | 'commands' | 'mcp_servers' | 'tools';
export type RankItem = {
  label: string;
  detail?: string;
  calls: number;
  spend?: number;
  cost?: string;
  extra?: string[];
  target?: string;
  value?: number;
  remainder?: boolean;
};

export function breakdown(data: DashboardData | ToolPageData['dashboard'], mode: Ranking, copy: CopyDeck) {
  const d = copy.desktop,
    t = copy.tables;
  let items: RankItem[];
  let columns: string[] = [];
  const full = 'by_activity' in data ? data : undefined;
  let population = 'by_activity' in data ? data.rank_totals?.calls : data.total_calls;
  let commands = false;
  switch (mode) {
    case 'projects':
      items = data.projects.map((r) => ({
        ...r,
        label: r.name,
        detail: r.tool_mix,
        target: r.name,
        extra: [r.sessions.toLocaleString(), r.avg_per_session]
      }));
      columns = [t.sess, t.avg_per_session];
      break;
    case 'project_tools':
      items = (full?.project_tools ?? []).map((r) => ({
        ...r,
        label: r.project,
        detail: r.tool,
        target: r.project,
        extra: [r.sessions.toLocaleString(), r.avg_per_session]
      }));
      columns = [t.sess, t.avg_per_session];
      break;
    case 'models':
      items = data.models.map((r) => ({
        ...r,
        label: r.name,
        detail: r.provider_label,
        target: r.canonical_id,
        extra: [r.cache, r.cache_rate]
      }));
      columns = [t.cache, t.cache_rate];
      break;
    case 'sessions':
      items = data.sessions.map((r) => ({ ...r, label: r.project, detail: r.date, target: r.key }));
      break;
    case 'by_activity':
      items = (full?.by_activity ?? []).map((r) => ({ ...r, spend: r.cost_usd }));
      break;
    default:
      commands = true;
      population = full?.rank_totals?.[mode];
      items = (full?.[mode] ?? []).map((r) => ({ label: r.name, calls: r.calls, value: r.value }));
  }

  // The terminal-compatible lists are display-capped. Only the bundled sample
  // fixture has no additional population outside its supplied rows.
  const shown = items.reduce((n, r) => n + r.calls, 0);
  const total = population ?? shown;
  if (total > shown)
    items.push({
      label: mode === 'sessions' ? d.chart_unassigned : d.chart_others,
      calls: total - shown,
      remainder: true
    });
  return { items, columns, total, commands };
}

// Fold small leaves for the plot only. The full ranking remains selectable.
export function leaves(items: RankItem[], limit = 12) {
  const groups = items
    .map((r, index) => ({ index, calls: r.calls }))
    .filter((r) => r.calls > 0)
    .sort((a, b) => b.calls - a.calls);
  if (groups.length <= limit) return groups;
  const tail = groups.splice(limit - 1);
  groups.push({ index: -1, calls: tail.reduce((n, r) => n + r.calls, 0) });
  return groups;
}
