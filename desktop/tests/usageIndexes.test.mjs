import { test } from 'node:test';
import assert from 'node:assert/strict';
import { browseTranscripts } from '../src/lib/transcriptIndex.ts';
import { sidebarTools, toolIndex } from '../src/lib/toolIndex.ts';

const bucket = {
  key: 'codex:a',
  tool: 'codex',
  project: 'one',
  label: 'One',
  prompt_only: true,
  entries: 2,
  last_timestamp: '2026-04-10T16:13:00'
};
const archive = [
  bucket,
  { ...bucket, project: 'two', entries: 3, prompt_only: false, last_timestamp: '2026-04-08T16:29:00' },
  { ...bucket, tool: 'cursor', key: 'cursor:b', last_timestamp: '2026-02-10T11:13:00' },
  { ...bucket, key: 'codex:c', last_timestamp: null }
];

test('metadata browsing keeps recent order, combines sessions and fills missing months', () => {
  const view = browseTranscripts(archive, '', '');
  assert.deepEqual(
    view.rows.map((s) => s.key),
    ['codex:a', 'cursor:b', 'codex:c']
  );
  assert.deepEqual(view.labels, ['2026-02', '2026-03', '2026-04']);
  assert.deepEqual(view.values, [2, 0, 5]);
  assert.deepEqual(view.series, [
    { tool: 'codex', history: [0, 0, 5] },
    { tool: 'cursor', history: [2, 0, 0] }
  ]);
  assert.equal(view.entries, 9);
  assert.equal(view.projects, 2);
  assert.equal(view.tools, 2);
  assert.equal(view.rows[0].hours[16], 5);
  assert.equal(view.rows[0].prompt_only, false);
  assert.equal(view.rows[2].latest, null);
});
test('quarter-hour buckets combine by local hour and day across midnight', () => {
  const rows = ['00:46', '00:31', '00:15', '00:14', '23:59'].map((time, index) => ({
    ...bucket,
    last_timestamp: `2026-04-${index === 4 ? '09' : '10'}T${time}:00`
  }));
  const view = browseTranscripts(rows, '', '');
  assert.equal(view.rows.length, 1);
  assert.equal(view.rows[0].hours[0], 8);
  assert.equal(view.rows[0].hours[23], 2);
  assert.deepEqual(view.values, [2, 8]);
  assert.deepEqual(view.series, [{ tool: 'codex', history: [2, 8] }]);
  assert.equal(view.entries, 10);
});
test('filters apply before grouping and a single month uses daily buckets', () => {
  const codex = browseTranscripts(archive, 'codex', '');
  assert.deepEqual(codex.labels, ['2026-04-08', '2026-04-09', '2026-04-10']);
  assert.deepEqual(codex.values, [3, 0, 2]);
  const one = browseTranscripts(archive, 'codex', 'one');
  assert.equal(one.entries, 4);
  assert.equal(one.rows[0].prompt_only, true);
  assert.equal(browseTranscripts(archive, 'cursor', 'two').rows.length, 0);
});
const tool = (name, calls, model) => ({
  tool: name,
  models: [{ name: model }],
  usage: { calls, hourly_tokens: [calls * 4, ...Array(22).fill(0), calls] }
});
const tools = [tool('A', 1, 'First'), tool('B', 5, 'Second'), tool('C', 0, 'Idle')];
test('Tools totals cover every elapsed hour and respond to name and model filters', () => {
  const view = toolIndex(tools, '');
  assert.deepEqual(
    view.rows.map((s) => s.tool),
    ['B', 'A', 'C']
  );
  assert.equal(view.calls, 6);
  assert.equal(view.tokens, 30);
  assert.equal(view.hourly.length, 24);
  assert.equal(view.hourly[23], 6);
  assert.equal(toolIndex(tools, ' SeCoNd ').tokens, 25);
  assert.equal(toolIndex(tools, 'B').calls, 5);
  assert.equal(toolIndex(tools, 'none').rows.length, 0);
  // Just after midnight Today has a single hour.
  const early = tools.map((t) => ({ ...t, usage: { calls: t.usage.calls, hourly_tokens: [t.usage.calls] } }));
  assert.deepEqual(toolIndex(early, '').hourly, [6]);
});
test('sample percentages never get added as tokens', () => {
  const sample = toolIndex(
    [...tools, { tool: 'D', models: [], usage: { buckets: Array(24).fill(100), calls: 2 } }],
    ''
  );
  assert.equal(sample.calls, 8);
  assert.deepEqual(sample.hourly, []);
});

test('sidebar keeps quiet tools with data and only expands to unused tools on request', () => {
  const options = ['All', 'A', 'B', 'C', 'D'].map(label => ({ label, value: label.toLowerCase() }));
  const sections = tools.map(t => ({ ...t, has_data: true }));
  sections.push({ tool: 'D', usage: { calls: 0 }, has_data: false });
  const labels = (showAll) => sidebarTools(options, sections, showAll).map(t => t.label);
  assert.deepEqual(labels(false), ['B', 'A', 'C']);
  assert.deepEqual(labels(true), ['B', 'A', 'C', 'D']);
  assert.deepEqual(sidebarTools(options, [], false), []);
  assert.deepEqual(sidebarTools(options, [], true), options.slice(1));
  assert.equal(options.length, 5);
});
