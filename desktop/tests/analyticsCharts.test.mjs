import { test } from 'node:test';
import assert from 'node:assert/strict';
import { contributions, ribbons, waterfall } from '../src/lib/comparisonChart.ts';
import { breakdown, leaves } from '../src/lib/rankData.ts';
import { trendLayers } from '../src/lib/trendLayers.ts';

const changes = [
  [0, 60],
  [40, 0],
  [18, 30],
  [10, 4],
  [10, 10]
].map(([before, after]) => ({
  before: { spend: before },
  after: { spend: after },
  delta: after - before
}));

test('waterfall joins both totals, including a net tail and intermediate peak', () => {
  const parts = contributions(changes, 'spend', 3, false);
  assert.deepEqual(
    parts.map((p) => p.index),
    [0, 1, -1]
  );
  assert.deepEqual(parts.at(-1), { index: -1, before: 28, after: 34, delta: 6 });
  const { peak, steps } = waterfall(78, 104, parts);
  assert.equal(peak, 138);
  assert.deepEqual(
    steps.map((s) => s.end),
    [78, 138, 98, 104, 104]
  );
  assert.deepEqual(
    waterfall(0, 0, []).steps.map((s) => s.end),
    [0, 0]
  );
});

test('ribbons retain unchanged spend and use one scale for unequal totals', () => {
  const parts = contributions(changes, 'spend', 3, true);
  assert.equal(parts.at(-1).before, 38);
  const bands = ribbons(78, 104, parts);
  const sums = bands.reduce(([left, right], b) => [left + b.y3 - b.y1, right + b.y4 - b.y2], [0, 0]);
  assert.ok(Math.abs(sums[0] / sums[1] - 78 / 104) < 1e-10);
  assert.ok(Math.abs(bands.at(-1).y4 - 100) < 1e-10);
  assert.equal(bands[0].y1, bands[0].y3);
  assert.equal(bands[1].y2, bands[1].y4);
  assert.deepEqual(ribbons(0, 0, []), []);
  assert.deepEqual(changes[2].before, { spend: 18 });
});

const copy = { desktop: { chart_others: 'Other', chart_unassigned: 'Unassigned' }, tables: {} };
test('command maps count invocations before the table cap and keep names as data', () => {
  const commands = [
    { name: '<edit>', calls: 7, value: 100 },
    { name: 'Read', calls: 3, value: 90 }
  ];
  const live = breakdown(
    { by_activity: [], commands, rank_totals: { calls: 5, commands: 27 } },
    'commands',
    copy
  );
  assert.equal(live.total, 27);
  assert.equal(live.items[0].label, '<edit>');
  assert.deepEqual(live.items[2], { label: 'Other', calls: 17, remainder: true });
  assert.equal(breakdown({ by_activity: [], commands }, 'commands', copy).total, 10);
  assert.deepEqual(breakdown({ by_activity: [], commands: [] }, 'commands', copy).items, []);
});

test('treemap cap preserves all activity and the original sort order of the table', () => {
  const rows = [{ calls: 2 }, { calls: 3 }, { calls: 0 }, { calls: 8 }, { calls: 6 }];
  assert.deepEqual(leaves(rows, 3), [
    { index: 3, calls: 8 },
    { index: 4, calls: 6 },
    { index: -1, calls: 5 }
  ]);
  assert.equal(rows[0].calls, 2);
  const sessions = breakdown(
    { sessions: [{ project: 'Atlas', key: 'tool:x', calls: 8 }], total_calls: 10 },
    'sessions',
    copy
  );
  assert.equal(sessions.items[0].target, 'tool:x');
  assert.deepEqual(sessions.items[1], { label: 'Unassigned', calls: 2, remainder: true });
});

test('layers combine repeated projects, retain quiet dates and roll up all remaining series', () => {
  const rows = [
    { label: 'A', history: [1, 0, 2] },
    { label: 'B', history: [4, 0, 0] },
    { label: 'A', history: [3, 0, 9] },
    { label: 'C', history: [1, 0, 2] },
    { label: 'D', history: [0, 0, 0] }
  ];
  const layers = trendLayers(rows, 'Other', 2);
  assert.deepEqual(
    layers.map((l) => [l.label, l.history]),
    [
      ['A', [4, 0, 11]],
      ['Other', [5, 0, 2]]
    ]
  );
  assert.deepEqual(rows[0].history, [1, 0, 2]);
  assert.deepEqual(trendLayers([], 'Other', 3), []);
});
