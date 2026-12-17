import type {
  CopyDeck,
  ComparisonRow,
  Entity,
  Flow,
  FlowRow,
  GraphMetricId as Metric,
  GraphNodeKind as Kind,
  Totals
} from '../types';

export const metrics: Metric[] = ['spend', 'calls', 'tokens'];
export const kinds: Kind[] = ['project', 'tool', 'model', 'core_tool', 'mcp_server'];

export function names(copy: CopyDeck): Record<Kind, string> {
  return {
    project: copy.nav.projects,
    model: copy.nav.models,
    tool: copy.nav.tools,
    core_tool: copy.graph.core_tools,
    mcp_server: copy.graph.mcp_servers
  };
}

const moneyFormats = new Map<number, Intl.NumberFormat>();
export function money(f: Pick<Flow, 'prefix' | 'decimals'>, n: number) {
  const unit = 10 ** -f.decimals;
  const small = n > 0 && n < unit;
  const digits = n ? f.decimals : 0;
  let format = moneyFormats.get(digits);
  if (!format) {
    format = new Intl.NumberFormat('en-US', { minimumFractionDigits: digits, maximumFractionDigits: digits });
    moneyFormats.set(digits, format);
  }
  return (small ? '<' : '') + f.prefix + format.format(small ? unit : n);
}
const compact = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });
export function fmt(f: Flow, n: number, metric: Metric, short = false) {
  if (metric === 'spend') return money(f, n);
  return short && n > 9999 ? compact.format(n) : Math.round(n).toLocaleString();
}
export function percent(n: number, total: number) {
  const p = total ? (100 * n) / total : 0;
  if (p > 0 && p < 0.1) return '<0.1%';
  // Don't make small, nonzero branches look like they contribute nothing.
  if (p > 99.9 && p < 100 - 1e-9) return '>99.9%';
  return Number(p.toFixed(1)) + '%';
}

export type Stats = Totals & { last: number };
export const zero = (): Stats => ({ calls: 0, spend: 0, tokens: 0, last: 0 });
export function add(target: Stats, row: Stats, count = 1, share = 1) {
  target.calls += row.calls * count;
  target.spend += row.spend * share;
  target.tokens += row.tokens * share;
  target.last = Math.max(target.last, row.last);
  return target;
}
export function sum(rows: Stats[]) {
  return rows.reduce((totals, r) => add(totals, r), zero());
}
export function timeline(f: Flow, rows: FlowRow[]) {
  const totals = f.buckets.map(zero);
  for (const row of rows) if (row.bucket !== null) add(totals[row.bucket], row);
  return totals;
}

export type Band = { index: number; entity: Entity; stats: Stats; rows: FlowRow[] };

// Use the same units above and below the fraction in Trace. A capability
// paired with a second capability describes all co-occurring invocation pairs.
export function invocationBase(f: Flow, ids: number[], calls: number) {
  const axes = ids.map((i) => f.entities[i].kind).filter((k) => k === 'core_tool' || k === 'mcp_server');
  if (!axes.length) return calls;
  let total = 0;
  for (const row of f.rows) {
    let n = row.calls;
    for (const kind of axes) {
      let occurrences = 0;
      for (let i = 3; i < row.ids.length; i++) if (f.entities[row.ids[i]].kind === kind) occurrences++;
      n *= occurrences;
    }
    total += n;
  }
  return total;
}

// A capability call is an invocation. Split cost and tokens over invocations
// exactly once, even when the same name occurs more than once on a call.
export function select(f: Flow, ids: number[], rows = f.rows): FlowRow[] {
  if (!ids.length) return rows;
  ids = Array.from(ids);
  const caps = ids.filter((i) => kinds.indexOf(f.entities[i].kind) > 2);
  const matching = rows.filter((r) => ids.every((i) => r.ids.includes(i)));
  if (!caps.length) return matching;
  return matching.map((r) => {
    // With both capability axes selected the cell is a co-occurrence.
    // Conditional shares compose the same way in either axis order.
    let calls = r.calls,
      spend = r.spend,
      tokens = r.tokens;
    for (const id of caps) {
      const occurrences = r.ids.filter((i) => id === i).length;
      const share = occurrences / (r.ids.length - 3);
      calls *= occurrences;
      spend *= share;
      tokens *= share;
    }
    return { ...r, calls, spend, tokens };
  });
}

export function bands(f: Flow, kind: Kind, metric: Metric, selected: number[] = []): Band[] {
  const groups = new Map<number, FlowRow[]>();
  const position = kinds.indexOf(kind);
  selected = Array.from(selected);
  const scope = selected.length ? f.rows.filter((r) => selected.every((i) => r.ids.includes(i))) : f.rows;
  for (const row of scope) {
    for (const i of position < 3 ? [row.ids[position]] : new Set(row.ids.slice(3))) {
      if (f.entities[i].kind !== kind) continue;
      let list = groups.get(i);
      if (!list) {
        list = [];
        groups.set(i, list);
      }
      list.push(row);
    }
  }
  return Array.from(groups, ([index, list]) => {
    const rows = position < 3 && !selected.length ? list : select(f, [...selected, index], list);
    return { index, entity: f.entities[index], stats: sum(rows), rows };
  }).sort(
    (a, b) =>
      b.stats[metric] - a.stats[metric] ||
      b.stats.calls - a.stats.calls ||
      a.entity.label.localeCompare(b.entity.label)
  );
}

export type MatrixCell = { value: number; history: Map<number, number> };

// Only store populated intersections and dated intervals. The scale and share
// denominators span every page. Expanded arrays are only needed on screen.
export function matrixGrid(f: Flow, rows: Band[], column: Kind, metric: Metric) {
  const grid = new Map<number, Map<number, MatrixCell>>();
  const cellTotals = new Map<number, number>();
  const position = kinds.indexOf(column);
  let max = 0;
  for (const row of rows) {
    const group = new Map<number, FlowRow[]>();
    for (const r of row.rows) {
      const ids = position < 3 ? [r.ids[position]] : new Set(r.ids.slice(3));
      for (const id of ids) {
        if (f.entities[id].kind !== column) continue;
        const list = group.get(id) ?? [];
        list.push(r);
        group.set(id, list);
      }
    }
    const values = new Map<number, MatrixCell>();
    for (const [id, list] of group) {
      // bands() already applied the row and fixed filters. Only capability
      // columns still need invocation weighting, just like the session list.
      const matching = position < 3 ? list : select(f, [id], list);
      const history = new Map<number, number>();
      let value = 0;
      for (const r of matching) {
        value += r[metric];
        if (r.bucket !== null && r[metric]) {
          history.set(r.bucket, (history.get(r.bucket) ?? 0) + r[metric]);
        }
      }
      values.set(id, { value, history });
      max = Math.max(max, value);
      for (const axis of [id, row.index]) {
        cellTotals.set(axis, (cellTotals.get(axis) ?? 0) + value);
      }
    }
    grid.set(row.index, values);
  }
  return { grid, cellTotals, max };
}

// A logarithmic colour scale gives low-volume intersections room even
// when a single project accounts for most of the spend.
export function matrixLevel(value: number, max: number) {
  return value > 0 && max > 0 ? Math.log1p(100 * Math.min(1, value / max)) / Math.log1p(100) : 0;
}

export function sessions(rows: FlowRow[]) {
  const entries = new Map<string, Stats>();
  for (const row of rows) {
    if (row.session) entries.set(row.session, add(entries.get(row.session) ?? zero(), row));
  }
  return [...entries].sort((a, b) => b[1].last - a[1].last);
}

// The replay is ordered by absolute time. Keep local times as labels only,
// so two occurrences of a clock minute on a DST change stay separate.
export function replayFrames(minutes: number[], rows: FlowRow[]) {
  const ordered = rows
    .filter((row) => row.bucket !== null && row.bucket >= 0 && row.bucket < minutes.length)
    .sort((a, b) => a.bucket! - b.bucket! || a.last - b.last);
  const running = zero();
  const seen = new Set<string>();
  let end = 0;
  let peak = -1;
  let peakSpend = 0;
  const frames = minutes.map((time, index) => {
    const before = running.calls;
    let spend = 0;
    while (end < ordered.length && ordered[end].bucket === index) {
      const row = ordered[end++];
      add(running, row);
      spend += row.spend;
      if (row.session) seen.add(row.session);
    }
    if (spend > peakSpend) {
      peak = index;
      peakSpend = spend;
    }
    return { ...running, time, end, sessions: seen.size, activity: running.calls - before, minuteSpend: spend };
  });
  return { frames, ordered, peak, peakSpend, projects: replayProjects(minutes.length, ordered) };
}

// Rank once for the whole day so a colour always refers to the same project.
// Only the five visible series need a value per minute, even on very busy days.
function replayProjects(length: number, rows: FlowRow[]) {
  const totals = new Map<number, Stats>();
  for (const row of rows) {
    const id = row.ids[0];
    totals.set(id, add(totals.get(id) ?? zero(), row));
  }
  const ranked = [...totals].sort(([, a], [, b]) => b.spend - a.spend || b.calls - a.calls);
  const lanes = ranked.slice(0, 5).map(([id], i) => ({
    id: i === 4 && ranked.length > 5 ? null : id,
    spend: Array<number>(length).fill(0),
    calls: Array<number>(length).fill(0),
    busiest: 0
  }));
  const byId = new Map(lanes.map(lane => [lane.id, lane]));
  for (const row of rows) {
    const lane = byId.get(row.ids[0]) ?? byId.get(null)!;
    lane.spend[row.bucket!] += row.spend;
    lane.calls[row.bucket!] += row.calls;
  }
  for (const lane of lanes) {
    for (let i = 1; i < length; i++) {
      lane.spend[i] += lane.spend[i - 1];
      if (lane.calls[i] > lane.calls[lane.busiest]) lane.busiest = i;
    }
  }
  return lanes;
}

export type ComparisonAxis = 'project' | 'model' | 'tool' | 'session';
export type ComparisonGroup = {
  index: number;
  session: string | null;
  before: Stats;
  after: Stats;
  delta: number;
  project: number;
  tool: number;
};

// Each projected row belongs to exactly one group on the selected axis.
// Missing quotes stay in coverage but out of both sides of a simulation.
export function compareRows(
  rows: ComparisonRow[],
  axis: ComparisonAxis,
  metric: Metric,
  simulation: boolean,
  source = -1,
  focus = -1
) {
  const groups = new Map<string | number | null, ComparisonGroup>();
  const before = zero(), after = zero();
  let totalCalls = 0;
  for (const row of rows) {
    const [project, tool, model] = row.ids;
    if (source !== -1 && source !== model) continue;
    if (focus !== -1 && !row.ids.includes(focus)) continue;
    totalCalls += row.calls;
    if (simulation && row.simulated === undefined) continue;
    const index = axis === 'project' ? project : axis === 'tool' ? tool : axis === 'model' ? model : -1;
    const key = axis === 'session' ? row.session : index;
    let group = groups.get(key);
    if (!group) {
      group = { index, session: row.session, before: zero(), after: zero(), delta: 0, project, tool };
      groups.set(key, group);
    }
    if (simulation || row.bucket === 0) {
      add(group.before, row);
      add(before, row);
    }
    if (simulation || row.bucket === 1) {
      const current = simulation ? { ...row, spend: row.simulated! } : row;
      add(group.after, current);
      add(after, current);
    }
    group.delta = difference(group.after[metric], group.before[metric]);
  }
  const ranked = [...groups.values()].sort((a, b) =>
    Math.abs(b.delta) - Math.abs(a.delta) || b.after[metric] - a.after[metric] ||
    b.before[metric] - a.before[metric]
  );
  return { before, after, totalCalls, ranked, delta: difference(after[metric], before[metric]) };
}

function difference(after: number, before: number) {
  const delta = after - before;
  return Math.abs(delta) < 1e-10 ? 0 : delta;
}
