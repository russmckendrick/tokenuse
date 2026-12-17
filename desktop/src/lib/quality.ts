import type { BenchmarkScore, Comparison, Entity, QualitySuite } from '../types';

export type Point = BenchmarkScore & { entity: Entity; cost: number; key: string; original: boolean };

export const suites: QualitySuite[] = ['coding', 'long_agentic', 'mirrorcode', 'arena', 'terminal', 'aider', 'frontier'];
export const effortOrder = ['max', 'xhigh', 'high', 'medium', 'low', 'unknown'];
export const workloads = {
  develop: ['coding', 'aider', 'mirrorcode'],
  agent: ['long_agentic', 'frontier', 'arena'],
  shell: ['terminal']
} satisfies Record<string, QualitySuite[]>;

export function editionRows(data: Comparison, edition: string): BenchmarkScore[] {
  const q = data.quality;
  if (!q) return [];
  if (!edition) return q.scores;
  return [...q.scores.filter(s=>s.suite !== 'coding' && s.suite !== 'long_agentic'),
    ...(q.history ?? []).filter(s=>s.date === edition)];
}

// A model may have a score even if some of the user's calls are unpriced.
// Pick its configuration by effort, never by the best observed outcome.
export function scorecard(rows: BenchmarkScore[], points: Point[], target: string | null, selected?: Point) {
  return suites.map(suite=>{
    const all = rows.filter(s=>s.suite === suite);
    const runs = all.filter(s=>s.target === target);
    const run = selected?.suite === suite && selected.target === target ? selected :
      effortOrder.map(e=>runs.find(r=>(r.effort || 'unknown')===e)).find(Boolean);
    const priced = new Set(points.filter(p=>p.suite===suite).map(p=>p.target));
    return { suite, run, priced: run && priced.has(run.target), count: priced.size,
      maximum: suite === 'arena' ? Math.max(1, ...all.map(r=>r.score)) : 100 };
  });
}

export function qualityPoints(data: Comparison, suite: QualitySuite, source: number, focus: number) {
  return pricedScores(data, data.quality?.scores ?? [], source, focus).filter(row=>row.suite===suite);
}

// Use the same source and drill-down predicates as compareRows. Null means at
// least one call lacked a rate. A real zero is a comparable cost.
export function pricedScores(data: Comparison, rows: BenchmarkScore[], source: number, focus: number): Point[] {
  const q = data.quality;
  if (!q) return [];
  const groups = q.quotes.filter(({ ids }) =>
    (source < 0 || ids[2] === source) && (focus < 0 || ids.includes(focus)));
  if (!groups.length) return [];
  const origin = groups[0].source_target;
  const original = origin != null && groups.every(g => g.source_target === origin)
    ? q.targets[origin] : null;
  const costs = new Map<string, number>();
  q.targets.forEach((id, i) => {
    let cost = 0;
    for (const group of groups) {
      const amount = group.costs[i];
      if (amount == null || !Number.isFinite(amount) || amount < 0) return;
      cost += amount;
    }
    if (Number.isFinite(cost)) costs.set(id, cost);
  });
  const points: Point[] = [];
  for (const row of rows) {
    const cost = costs.get(row.target);
    const entity = data.targets.find(t => t.id === row.target);
    if (entity && cost != null) {
      points.push({ ...row, cost, entity, original: row.target === original, key: JSON.stringify([row.suite, row.target, row.effort]) });
    }
  }
  return points.sort((a,b) => a.cost - b.cost || b.score - a.score || a.key.localeCompare(b.key));
}

// Equal prices are sorted highest score first. Identical outcomes share one
// frontier coordinate while remaining individually selectable.
export function frontier(points: Point[]) {
  const steps: Point[] = [];
  for (const p of points) {
    if (!steps.length || p.score > steps[steps.length - 1].score) steps.push(p);
  }
  return steps;
}

type Position = { x: number; y: number; point: Point };

// Place priority labels first. Leave crowded points to the focus inspector.
export function annotations(dots: Position[], width: number, height: number) {
  const labels: { x: number; y: number; size: number; point: Point }[] = [];
  for (const { x, y, point } of dots) {
    const size = point.entity.label.length * 6.5 + 10;
    for (const [left, top] of [[x+11,y-9],[x-size-11,y-9],[x-size/2,y-30],[x-size/2,y+12]]) {
      if (left < 0 || top < 0 || left + size > width || top + 18 > height) continue;
      if (dots.some(d => d.x > left-9 && d.x < left+size+9 && Math.abs(d.y-top-9)<18)) continue;
      if (labels.some(l => l.x < left+size+6 && l.x+l.size+6 > left && Math.abs(top-l.y)<22)) continue;
      labels.push({ x:left, y:top, point, size });
      break;
    }
    if (labels.length >= Math.max(3, Math.floor(width / 120))) break;
  }
  return labels;
}
