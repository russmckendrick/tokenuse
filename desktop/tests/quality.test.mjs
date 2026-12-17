import { test } from 'node:test';
import assert from 'node:assert/strict';
import { annotations, editionRows, frontier, pricedScores, qualityPoints, scorecard } from '../src/lib/quality.ts';

const targets = ['a', 'b', 'c', 'unscored'];
const sample = {
  targets: targets.map(id => ({ id, label: id.toUpperCase() })),
  quality: {
    targets,
    scores: [
      { target: 'a', suite: 'coding', score: 70, effort: 'high' },
      { target: 'a', suite: 'coding', score: 60, effort: 'max' },
      { target: 'b', suite: 'coding', score: 90, effort: 'max' },
      { target: 'c', suite: 'coding', score: 80, effort: 'max' },
      { target: 'a', suite: 'arena', score: 1055, effort: 'max' },
      { target: 'unknown', suite: 'coding', score: 100, effort: 'max' }
    ],
    quotes: [
      { ids: [0, 2, 4], source_target: 0, costs: [4, 0, 3, 1] },
      { ids: [0, 3, 5], costs: [5, 6, 6, 1] },
      { ids: [1, 3, 4], costs: [1, null, 5, 1] }
    ]
  }
};

test('whole-workload quotes exclude partial pricing and keep efforts and suites independent', () => {
  const points = qualityPoints(sample, 'coding', -1, -1);
  assert.deepEqual(points.map(p => [p.target, p.cost, p.effort]),
    [['a', 10, 'high'], ['a', 10, 'max'], ['c', 14, 'max']]);
  assert.equal(new Set(points.map(p=>p.key)).size, 3);
  assert.deepEqual(frontier(points).map(p=>p.score), [70, 80]);
  assert.equal(points.find(p=>p.score>=75).target, 'c');
  assert.equal(qualityPoints(sample, 'arena', -1, -1)[0].score, 1055);
  assert.deepEqual(qualityPoints(sample, 'mirrorcode', -1, -1), []);
});

test('drill-down and source filtering can restore complete pricing, including true zero', () => {
  const scoped = qualityPoints(sample, 'coding', 4, 0);
  assert.equal(scoped[0].cost, 0);
  assert.equal(scoped.find(p=>p.target==='a').original, true);
  assert.ok(!qualityPoints(sample, 'coding', 4, -1).some(p=>p.original));
  assert.equal(scoped[0].target, 'b');
  assert.deepEqual(frontier(scoped), [scoped[0]]);
  assert.deepEqual(qualityPoints(sample, 'coding', 5, 2), []);
  assert.equal(qualityPoints(sample, 'coding', -1, 3)[0].cost, 6);
  assert.deepEqual(qualityPoints({}, 'coding', -1, -1), []);
});

test('labels avoid dense neighbours and stay inside the plot', () => {
  const points = qualityPoints(sample, 'coding', -1, -1);
  const dots = points.map((point,i)=>({point,x:i===2?120:19,y:40}));
  const labels = annotations(dots,140,80);
  assert.ok(labels.length);
  for (const label of labels) {
    assert.ok(label.x>=0 && label.x+label.size<=140 && label.y>=0 && label.y+18<=80);
    for (const {x,y} of dots) {
      assert.ok(x<label.x || x>label.x+label.size || y<label.y || y>label.y+18);
    }
  }
});

test('scorecard shows exact model results independently of missing prices and efforts', () => {
  const rows = editionRows(sample, '');
  const points = pricedScores(sample, rows, -1, -1);
  const card = (id, run) => scorecard(rows, points, id, run);
  assert.equal(card('a').length, 7);
  assert.equal(card('a')[0].run.score, 60);
  assert.equal(card('a', points.find(p=>p.target==='a' && p.effort==='high'))[0].run.score, 70);
  assert.equal(card('b')[0].priced, false);
  assert.equal(card('b')[0].count, 2);
  assert.equal(card('b')[0].run.score, 90);
  assert.ok(card('unscored').every(d => !d.run));
  assert.equal(card('a').find(d => d.suite==='arena').maximum, 1055);
});

test('historical LiveBench pairs replace both current suites without changing other scores', () => {
  const data = { quality: { scores: [
    ...sample.quality.scores, { suite:'long_agentic', score:84 }, { suite:'aider', score:0 }
  ], history: [
    { suite:'coding', date:'2026-11-06', score:66 },
    { suite:'coding', date:'2026-10-25', score:56 },
    { suite:'long_agentic', date:'2026-11-06', score:71 }
  ] } };
  const rows = editionRows(data,'2026-11-06');
  assert.deepEqual(rows.map(r=>r.score), [1055,0,66,71]);
  assert.equal(editionRows(data,'').length, data.quality.scores.length);
  assert.deepEqual(editionRows({},''), []);
});
