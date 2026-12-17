import type { GraphMetricId } from '../types';
import type { ComparisonGroup } from './flowData';

export type Slice = { index: number; before: number; after: number; delta: number };

// Only the labels are limited. Fold the tail into one real contribution on
// both sides so the steps and ribbon widths still reconcile to the totals.
export function contributions(
  rows: ComparisonGroup[],
  metric: GraphMetricId,
  limit: number,
  simulation: boolean
) {
  const parts: Slice[] = [];
  for (let i = 0; i < rows.length; i++) {
    const r = rows[i];
    if (!r.delta && (!simulation || !r.before[metric])) continue;
    const item = { index: i, before: r.before[metric], after: r.after[metric], delta: r.delta };
    if (parts.length < limit) parts.push(item);
    else {
      const rest = parts[limit - 1];
      rest.index = -1;
      rest.before += item.before;
      rest.after += item.after;
      rest.delta += item.delta;
    }
  }
  return parts;
}

export function waterfall(before: number, after: number, parts: Slice[]) {
  let running = before;
  let peak = Math.max(before, after);
  const steps = parts.map(({ index, delta }) => {
    const start = running;
    running = Math.max(0, running + delta);
    peak = Math.max(peak, running);
    return { index, start, end: running, delta };
  });
  steps.unshift({ index: -2, start: 0, end: before, delta: before });
  steps.push({ index: -3, start: 0, end: after, delta: after });
  return { steps, peak };
}

// Both columns share a scale. Smaller totals contract towards the centre.
// The gap is excluded from the scale so a zero-cost endpoint stays a point.
export function ribbons(before: number, after: number, parts: Slice[]) {
  const scale = (100 - Math.max(0, parts.length - 1) * 1.6) / (Math.max(before, after) || 1);
  let left = (Math.max(0, after - before) * scale) / 2;
  let right = (Math.max(0, before - after) * scale) / 2;
  return parts.map((part) => {
    const y1 = left,
      y2 = right;
    const y3 = y1 + scale * part.before,
      y4 = y2 + scale * part.after;
    left = y3 + 1.6;
    right = y4 + 1.6;
    const path =
      'M0 ' +
      y1 +
      ' C44 ' +
      y1 +
      ' 56 ' +
      y2 +
      ' 100 ' +
      y2 +
      ' V' +
      y4 +
      ' C56 ' +
      y4 +
      ' 44 ' +
      y3 +
      ' 0 ' +
      y3 +
      ' Z';
    return { ...part, path, y1, y2, y3, y4 };
  });
}
