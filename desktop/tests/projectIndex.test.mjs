import { test } from 'node:test';
import assert from 'node:assert/strict';
import { projectMatches } from '../src/lib/projectIndex.ts';

const row = {
  name: 'Docs',
  identity: '/src/Docs',
  tool_mix: 'Claude $9',
  tools: [
    { key: 'claude-code', label: 'Claude', spend: 9 },
    { key: 'gemini', label: 'Gemini', spend: 0.01 }
  ],
  spend: 9.01,
  calls: 4,
  sessions: 2,
  session_indices: [0, 1],
  history: [5, 0, 3]
};
const index = {
  buckets: ['a', 'b', 'c'],
  rows: [
    row,
    {
      ...row,
      name: 'Planner',
      identity: '/tmp/planner',
      history: [2, 0, 4],
      spend: 6,
      session_indices: [1, 2],
      tools: [],
      tool_mix: ''
    }
  ]
};

test('project search includes tools outside the short label and unabridged project paths', () => {
  for (const term of ['docs', '/src/', 'gemini', 'claude-code', 'claude code']) {
    assert.deepEqual(projectMatches(index, term), {
      rows: [row],
      spend: 9.01,
      sessions: 2,
      calls: 4,
      history: [5, 0, 3]
    });
  }
  assert.deepEqual(projectMatches(index, 'absent'), {
    rows: [],
    spend: 0,
    sessions: 0,
    calls: 0,
    history: [0, 0, 0]
  });
});

test('project totals cover all matched rows and retain inactive dates', () => {
  const result = projectMatches({ ...index, rows: Array(380).fill(index.rows[1]) }, '');
  assert.equal(result.spend, 2280);
  assert.equal(result.calls, 1520);
  assert.equal(result.sessions, 2);
  assert.equal(projectMatches(index, '').sessions, 3);
  assert.deepEqual(result.history, [760, 0, 1520]);
});
