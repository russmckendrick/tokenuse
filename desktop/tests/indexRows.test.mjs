import { test } from 'node:test';
import assert from 'node:assert/strict';
import { compareModels, modelMatches, sessionMatches, indexTotals } from '../src/lib/indexRows.ts';

const first = {
  canonical_id: 'vendor-1:pro',
  name: 'Pro',
  family: 'Family',
  provider: 'vendor-1',
  provider_label: 'Vendor One',
  history: [0, 3, 5],
  spend: 9,
  calls: 14
};
const second = {
  ...first,
  canonical_id: 'vendor-2:mini',
  name: 'Mini',
  provider: 'vendor-2',
  provider_label: 'Second',
  spend: 6,
  calls: 5,
  history: [3, 2, 1]
};
const third = {
  ...second,
  name: 'Micro',
  canonical_id: 'vendor-2:micro',
  spend: 1,
  calls: 2,
  history: [0, 1, 0]
};
const recent = { ...second, spend: 0.001, calls: 1, history: [0.001, 0] };
const all = new Map([
  ['all-time', { rows: [first, second, third] }],
  ['week', { rows: [recent] }]
]);

test('models retain every comparison period but only count the selected one', () => {
  const rows = compareModels(all, 'week');
  assert.deepEqual(
    rows.map((row) => row.model.name),
    ['Mini', 'Pro', 'Micro']
  );
  assert.equal(rows[0].ranges['all-time'], second);
  assert.equal(rows[0].ranges.week, recent);
  const result = modelMatches(rows, 'week', ['a', 'b'], '');
  assert.equal(result.length, 3);
  assert.equal(result.active, 1);
  assert.equal(result.calls, 1);
  assert.equal(result.spend, 0.001);
  assert.deepEqual(result.history, [0.001, 0]);
  assert.deepEqual(
    result.groups.map((g) => g.spend),
    [0.001, 0]
  );
  assert.equal(modelMatches(rows, 'week', ['a', 'b'], 'vendor one').active, 0);
});

test('matching providers, families and canonical IDs recompute spend and preserve gaps', () => {
  const query = (needle) => modelMatches(compareModels(all, 'all-time'), 'all-time', ['a', 'b', 'c'], needle);
  assert.equal(query('second').groups[0].spend, 7);
  assert.deepEqual(query('vendor-2:m').history, [3, 3, 1]);
  assert.equal(query('family').calls, 21);
  assert.equal(query('pro').spend, 9);
  assert.deepEqual(query('pro').history, [0, 3, 5]);
  assert.deepEqual(query('missing').groups, []);
});

test('session search includes secondary models, tool-qualified keys and all of each matching session', () => {
  const row = {
    project: 'Notes',
    tool: 'Codex',
    key: 'codex:work',
    date: '2026-09-04',
    displayDate: '4 Sep 2026 · 17:24',
    calls: 8,
    models: [
      ['Pro', 7],
      ['Mini', 1]
    ],
    spend: 4,
    history: [3, 0, 0]
  };
  const sample = { project: 'Docs', tool: 'Claude', date: '2026-08-22', key: 'claude-code:work' };
  for (const term of ['notes', 'codex', 'codex:work', '2026-09', '4 sep', '17:24', 'mini']) {
    const matches = sessionMatches([row, sample], term);
    assert.deepEqual(matches, [row]);
    assert.deepEqual(indexTotals(matches, ['a', 'b', 'c']), { calls: 8, spend: 4, history: [3, 0, 0] });
  }
  assert.deepEqual(sessionMatches([row, sample], 'claude'), [sample]);
  assert.deepEqual(sessionMatches([row, sample], 'wrong'), []);
});
