import type { DayReplay, FlowRow, Runway } from '../types';

export function forecast(data: Runway, window: number, scale: number, target: number) {
  const date = new Date(data.today + 'T12:00:00');
  const length = new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate();
  const left = length - data.daily.length;
  const history = data.history.slice(-window);
  const pace = history.reduce((sum, value) => sum + value, 0) / (history.length || 1);
  const actual = [0];
  for (const value of data.daily) actual.push(actual.at(-1)! + value);
  const spent = actual.at(-1)!;
  const available = pace > 0 || !left;
  const points = [...actual];
  if (available) {
    for (let i = 1; i <= left; i++) points.push(spent + i * pace * scale);
  }
  const end = available ? points.at(-1)! : null;
  const crossing = target > 0 ? points.findIndex(value => value - target > 1e-8) : -1;
  const allowance = target > 0 && left ? Math.max(0, target - spent) / left : null;
  return { length, spent, left, pace, points, end, allowance, crossing };
}

export function parallelMinutes(day: DayReplay) {
  const minutes = day.minutes.map(time => ({
    time, calls: 0, spend: 0, sessions: new Map<string, FlowRow[]>()
  }));
  for (const row of day.rows) {
    if (!row.session || row.bucket === null) continue;
    const minute = minutes[row.bucket];
    const group = minute.sessions.get(row.session) ?? [];
    group.push(row);
    minute.sessions.set(row.session, group);
    minute.spend += row.spend;
    minute.calls += row.calls;
  }
  const active = minutes.filter(m => m.sessions.size);
  let peak = 0;
  const overlaps: number[] = [];
  let spend = 0;
  active.forEach((m, i) => {
    const best = active[peak];
    if (m.sessions.size > best.sessions.size ||
       (m.sessions.size === best.sessions.size && m.calls > best.calls)) peak = i;
    if (m.sessions.size > 1) {
      overlaps.push(i);
      spend += m.spend;
    }
  });
  return {active, peak, overlaps, spend};
}

export type LaneMetric = 'sessions' | 'calls' | 'spend';
type Sample = { time: number; lower: number; upper: number };
type Lane = { series: number; times: number[]; runs: Sample[][] };

// A fixed session order keeps adjacent bands touching. At transitions,
// include a zero-width point for arriving and departing sessions at the
// correct level of the neighbouring stack. Never join across an idle gap.
export function sessionLanes(points: ReturnType<typeof parallelMinutes>['active'], metric: LaneMetric) {
  const lanes = new Map<string, Lane>();
  for (const point of points) {
    for (const id of point.sessions.keys()) {
      if (!lanes.has(id)) lanes.set(id, { series: lanes.size, times: [], runs: [] });
      lanes.get(id)!.times.push(point.time);
    }
  }
  points.forEach(({time, sessions}, i) => {
    const prev = points[i-1], next = points[i+1];
    const ids = new Set(sessions.keys());
    if (prev?.time === time-60) for (const id of prev.sessions.keys()) ids.add(id);
    if (next?.time === time+60) for (const id of next.sessions.keys()) ids.add(id);
    const sorted = [...ids].sort((a,b) => lanes.get(a)!.series - lanes.get(b)!.series);
    let lower = 0;
    for (const id of sorted) {
      const { runs } = lanes.get(id)!;
      const rows = sessions.get(id);
      const amount = !rows ? 0 : metric === 'sessions' ? 1 : rows.reduce((sum,r) => sum+r[metric],0);
      const sample = { time, lower, upper: lower+amount };
      if (rows || prev?.time === time-60 && prev.sessions.has(id)) {
        if (runs.at(-1)?.at(-1)?.time !== time-60) runs.push([]);
        runs.at(-1)!.push(sample);
      }
      if (!rows && next?.time === time+60 && next.sessions.has(id)) runs.push([sample]);
      lower = sample.upper;
    }
  });
  return lanes;
}

// Axis positions follow elapsed time, including idle minutes and DST changes.
export function nearest(times: number[], value: number) {
  let lo = 0, hi = times.length - 1;
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (value > (times[mid] + times[mid+1]) / 2) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}
