import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { drawParticles, hexChannels, particleField, ridgeY, terrain } from '../src/charts/landscape.ts';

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

test('particles move independently above active ridges and never resample the chart per frame', () => {
  let samples = 0;
  const field = particleField(600, 180, 170, x => {
    samples++;
    return x < 300 ? 170 : 94;
  }, 'currentColor');
  const initialSamples = samples;
  assert.ok(field.particles.length > 20);
  assert.ok(field.particles.every(p => p.x >= 300 && p.y === 94));
  function frame(seconds) {
    const marks = [];
    const context = {
      clearRect() {},
      fillRect(x, y, w, h) { marks.push([x, y, w, h, this.globalAlpha]); }
    };
    drawParticles(context, field, seconds);
    assert.equal(context.globalAlpha, 1);
    assert.ok(marks.every(([, y, , , alpha]) => y < 94 && alpha >= 0 && alpha <= 1));
    return marks;
  }
  assert.notDeepEqual(frame(0), frame(1));
  assert.deepEqual(frame(1), frame(1));
  assert.equal(samples, initialSamples);
  assert.equal(particleField(400, 200, 190, () => 190, '').particles.length, 0);
  assert.ok(particleField(10000, 300, 290, () => 180, '').particles.length <= 1100);
});

test('the landscape surface matches the fixture shared with report exports', () => {
  const cases = JSON.parse(readFileSync(new URL('./fixtures/terrain.json', import.meta.url), 'utf8'));
  for (const { values, samples, ...frame } of cases) {
    const { profile } = terrain(values, frame);
    for (const [x, d, y] of samples) assert.ok(Math.abs(profile(x, d) - y) < 1e-6, `${values.length} buckets at ${x}`);
  }
});
