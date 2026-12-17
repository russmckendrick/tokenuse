import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  bands,
  compareRows,
  matrixGrid,
  matrixLevel,
  invocationBase,
  kinds,
  percent,
  replayFrames,
  select,
  sessions,
  sum,
  timeline
} from '../src/lib/flowData.ts';

const flow = {
  buckets: ['Monday', 'Tuesday'],
  entities: [...kinds, 'project', 'core_tool'].map((kind, i) => ({ kind, id: String(i), label: String(i) })),
  rows: [
    { ids: [0, 1, 2, 3, 3, 4], bucket: 0, session: 'tool:one', calls: 2, spend: 9, tokens: 90, last: 11 },
    { ids: [0, 1, 2, 6], bucket: 1, session: 'tool:one', calls: 1, spend: 1, tokens: 4, last: 12 },
    { ids: [5, 1, 2], bucket: null, session: 'tool:two', calls: 2, spend: 4, tokens: 8, last: 0 }
  ]
};

test('Trace, Matrix and drill-down agree in either axis order', () => {
  for (const left of kinds) {
    for (const right of kinds.filter((k) => k !== left)) {
      for (const row of bands(flow, left, 'spend')) {
        for (const col of bands(flow, right, 'spend')) {
          const a = row.index,
            b = col.index;
          const drill = sum(select(flow, [a, b]));
          assert.deepEqual(sum(select(flow, [b], row.rows)), drill);
          assert.deepEqual(sum(select(flow, [a], col.rows)), drill);
          const branch = bands(flow, right, 'spend', [a]).find((item) => item.index === b);
          assert.deepEqual(branch?.stats ?? sum([]), drill);
          assert.ok(drill.calls <= invocationBase(flow, [a, b], sum(flow.rows).calls));
        }
      }
    }
  }
});

test('matrix totals and dated contours agree with drill-downs for every metric and axis order', () => {
  for (const metric of ['spend', 'calls', 'tokens']) {
    for (const left of kinds) {
      for (const right of kinds.filter((k) => k !== left)) {
        const rows = bands(flow, left, metric);
        const { grid, cellTotals, max } = matrixGrid(flow, rows, right, metric);
        let peak = 0;
        for (const row of rows) {
          let total = 0;
          for (const col of bands(flow, right, metric)) {
            const matching = select(flow, [row.index, col.index]);
            const cell = grid.get(row.index).get(col.index);
            assert.equal(!!cell, matching.length > 0);
            if (!cell) continue;
            assert.equal(cell.value, sum(matching)[metric]);
            assert.deepEqual(
              flow.buckets.map((_, i) => cell.history.get(i) ?? 0),
              timeline(flow, matching).map((stats) => stats[metric])
            );
            total += cell.value;
            peak = Math.max(peak, cell.value);
          }
          assert.equal(cellTotals.get(row.index) ?? 0, total);
        }
        assert.equal(max, peak);
      }
    }
  }
});

test('matrix colours distinguish small nonzero totals and are independent of units', () => {
  assert.equal(matrixLevel(0, 0), 0);
  assert.equal(matrixLevel(0, 50), 0);
  assert.equal(matrixLevel(50, 50), 1);
  assert.equal(matrixLevel(1, 10), matrixLevel(100, 1000));
  const levels = [0, 0.03, 90, 360, 1000, 1800, 8000].map((v) => matrixLevel(v, 8000));
  assert.ok(levels.every((v, i) => !i || v > levels[i - 1]));
});

test('repeat invocations split spend and tokens without duplicating a session', () => {
  const core = sum(select(flow, [3]));
  const server = sum(select(flow, [4]));
  assert.deepEqual(core, { calls: 4, spend: 6, tokens: 60, last: 11 });
  assert.equal(core.spend + server.spend, 9);
  assert.equal(core.tokens + server.tokens, 90);
  assert.equal(invocationBase(flow, [3], 5), 5);
  assert.equal(invocationBase(flow, [3, 4], 5), 4);
  assert.deepEqual(sessions(select(flow, [0])), [
    ['tool:one', { calls: 3, spend: 10, tokens: 94, last: 12 }]
  ]);
});

test('undated usage contributes to the total and stays off the time axis', () => {
  assert.equal(sum(flow.rows).spend, 14);
  assert.deepEqual(
    timeline(flow, flow.rows).map((day) => day.spend),
    [9, 1]
  );
  assert.deepEqual(
    sessions(flow.rows).map(([key]) => key),
    ['tool:one', 'tool:two']
  );
});

test('labels distinguish tiny and zero contributions from a full share', () => {
  assert.equal(percent(0, 10000), '0%');
  assert.equal(percent(1, 10000), '<0.1%');
  assert.equal(percent(9999, 10000), '>99.9%');
  assert.equal(percent(10000, 10000), '100%');
});

test('replay totals group simultaneous calls, skip gaps and count a session once', () => {
  const rows = [
    { ...flow.rows[1], bucket: 1, last: 3710 },
    { ...flow.rows[0], bucket: 0, last: 26 },
    { ...flow.rows[2], bucket: 0, last: 15 },
    flow.rows[2]
  ];
  const { frames, ordered, peak, peakSpend } = replayFrames([0, 3660], rows);
  assert.equal(peak, 0);
  assert.equal(peakSpend, 13);
  assert.deepEqual(ordered.map(r => r.last), [15, 26, 3710]);
  assert.deepEqual(frames.map(f => [f.time, f.calls, f.activity, f.end, f.sessions, f.spend, f.tokens]),
    [[0, 4, 4, 2, 2, 13, 98], [3660, 5, 1, 3, 2, 14, 102]]);
  assert.deepEqual(frames.map(f => f.minuteSpend), [13, 1]);
  assert.deepEqual(replayFrames([], []).frames, []);
  assert.equal(replayFrames([0], [{...rows[1], session:null}]).frames[0].sessions, 0);
});

test('replay uses stable project colours and reconciles all minutes including other projects', () => {
  const row = (id, bucket, spend, calls) =>
    ({ ...flow.rows[0], ids:[id, 1, 2], bucket, spend, calls });
  const { projects, frames } = replayFrames([60, 120, 240], [
    row(0, 1, 20, 1), row(1, 0, 12, 6), row(0, 1, 2, 5), row(0, 2, 1, 6),
    row(2, 0, 10, 1), row(3, 2, 9, 3), row(4, 1, 7, 5), row(5, 1, 1, 3),
    row(5, 0, 2, 7), row(6, null, 1000, 50)
  ]);
  assert.deepEqual(projects.map(p => p.id), [0, 1, 2, 3, null]);
  assert.deepEqual(projects[0].spend, [0, 22, 23]);
  assert.equal(projects[0].busiest, 1);
  assert.deepEqual(projects[4].calls, [7, 8, 0]);
  assert.equal(projects[4].busiest, 1);
  frames.forEach((frame, i) => {
    assert.equal(projects.reduce((sum, p) => sum + p.spend[i], 0), frame.spend);
    assert.equal(projects.reduce((sum, p) => sum + p.calls[i], 0), frame.activity);
  });
});

test('sparse replay keeps unpriced projects and only groups a real overflow', () => {
  const rows = Array.from({ length: 5 }, (_, id) =>
    ({ ...flow.rows[0], ids: [id, 1, 2], calls: id + 1, spend: 0 }));
  const { projects } = replayFrames([60], rows);
  assert.deepEqual(projects.map(p => p.id), [4, 3, 2, 1, 0]);
  assert.equal(projects[0].busiest, 0);
  assert.deepEqual(replayFrames([], []).projects, []);
});

test('peak spend selects the earliest most expensive minute and ignores a zero-cost day', () => {
  const rows = [0, 1, 2].map(bucket => ({...flow.rows[0], bucket, spend: bucket ? 3 : 1}));
  assert.equal(replayFrames([0, 120, 540], rows).peak, 1);
  assert.equal(replayFrames([0], [{...rows[0], spend: 0}]).peak, -1);
});

test('comparisons reconcile increases, new activity and previous-only sessions on every axis', () => {
  const rows = [
    ...flow.rows.slice(0,2),
    { ...flow.rows[2], bucket: 0 },
    { ...flow.rows[2], ids: [7,1,2], session: null, bucket: 1, spend: 3 }
  ];
  for (const axis of ['project','model','tool','session']) {
    const result = compareRows(rows, axis, 'spend', false);
    assert.equal(result.before.spend, 13);
    assert.equal(result.after.spend, 4);
    assert.equal(result.delta, -9);
    assert.equal(result.ranked.reduce((n, group) => n + group.delta,0), -9);
  }
  const sessions = compareRows(rows,'session','tokens',false);
  assert.deepEqual(sessions.ranked.map(s => s.delta), [-86,8,-8]);
  assert.equal(sessions.ranked[1].session, null);
  assert.equal(compareRows(rows, 'session','spend',false,-1,5).before.calls, 2);
  assert.deepEqual(compareRows([], 'project','calls',false).ranked, []);
});

test('simulator uses matching coverage and filters before aggregating', () => {
  const rows = [
    { ...flow.rows[0], simulated: 2 },
    flow.rows[1],
    { ...flow.rows[2], ids: [5,1,8], simulated: 0 }
  ];
  const result = compareRows(rows,'project','spend',true);
  assert.equal(result.totalCalls,5);
  assert.equal(result.before.calls,4);
  assert.equal(result.after.calls,4);
  assert.equal(result.before.spend,13);
  assert.equal(result.delta,-11);
  const filtered = compareRows(rows,'tool','spend',true,2);
  assert.equal(filtered.totalCalls,3);
  assert.equal(filtered.delta,-7);
  assert.equal(compareRows(rows,'session','spend',true,8).after.spend,0);
});
