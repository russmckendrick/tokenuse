import test from 'node:test';
import assert from 'node:assert/strict';
import { bucketAt, calendarDays, chartDate, ticks } from '../src/lib/chartMath.ts';

test('axis labels keep both edges, stay unique and adapt to width', () => {
  assert.deepEqual(ticks(0, 0), []);
  assert.deepEqual(ticks(1, 900), [0]);
  assert.deepEqual(ticks(2, 0), [0, 1]);
  assert.deepEqual(ticks(12, 260, 80), [0, 6, 11]);
  const dense = ticks(3650, 1040);
  assert.equal(dense[0], 0);
  assert.equal(dense.at(-1), 3649);
  assert.equal(dense.length, new Set(dense).size);
  assert.ok(dense.length <= 1040 / 82);
});

test('chart pointer maps to intervals and clamps at either edge', () => {
  assert.equal(bucketAt(0.1, 0), -1);
  assert.equal(bucketAt(-0.02, 24), 0);
  assert.equal(bucketAt(0.499, 24), 11);
  assert.equal(bucketAt(0.5, 24), 12);
  assert.equal(bucketAt(1.1, 24), 23);
  assert.equal(bucketAt(0.99, 1), 0);
});

test('daily dates stay unique across New Year, daylight savings and leap days', () => {
  const days = calendarDays('2023-12-31/2023-12-31', 368);
  assert.equal(days[60], '2024-02-29');
  assert.equal(days.at(-1), '2025-01-01');
  assert.equal(new Set(days).size, days.length);
  assert.match(chartDate(days.at(-1)), /2025/);
});
test('local weekly readouts distinguish years and partial weeks', () => {
  const span = chartDate('2025-12-29/2026-01-04');
  assert.match(span, /2025/);
  assert.match(span, /2026/);
  const one = chartDate('2026-01-04/2026-01-04');
  assert.equal(
    one,
    new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'short', year: 'numeric' }).format(
      new Date(2026, 0, 4)
    )
  );
  assert.match(chartDate('06-01 16h'), /16h/);
  assert.equal(chartDate('18h'), '18h');
});
