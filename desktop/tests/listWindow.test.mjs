import { test } from 'node:test';
import assert from 'node:assert/strict';
import { listWindow } from '../src/lib/listWindow.ts';

test('large histories mount only visible rows and a small buffer', () => {
  const { start, end } = listWindow(100_000, 42, 42 * 500 + 1, 420);
  assert.ok(start <= 500 && end >= 511);
  assert.ok(end - start <= 27);
  assert.equal(listWindow(477, 42, 1_000_000, 420).end, 477);
});

test('resizing, elastic scrolling and filtering keep every visible index in range', () => {
  assert.deepEqual(listWindow(0, 42, 8000, 420), { start: 0, end: 0 });
  assert.deepEqual(listWindow(3, 42, 8000, 420), { start: 0, end: 3 });
  assert.equal(listWindow(300, 42, -160, 420).start, 0);
  const { start, end } = listWindow(100, 42, 8000, 420);
  assert.ok(start <= 90);
  assert.equal(end, 100);
});
