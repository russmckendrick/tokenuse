import test from 'node:test';
import assert from 'node:assert/strict';
import { hexChannels, ridgeY } from '../src/charts/landscape.ts';

test('daylight gradients accept minified CSS tokens and full hex stops', () => {
  assert.deepEqual(hexChannels(' #fff'), [255, 255, 255]);
  assert.deepEqual(hexChannels(' #afd '), hexChannels('#aaffdd'));
  assert.deepEqual(hexChannels('#0c0c10'), [12, 12, 16]);
});

test('contour marker scale keeps inactive buckets at baseline and scores on a fixed domain', () => {
  assert.equal(ridgeY(0, 0), 96);
  assert.equal(ridgeY(0, 200), 96);
  assert.equal(ridgeY(0.012, 0.012), 9);
  assert.equal(ridgeY(50, 100), (9 + 96) / 2);
});
