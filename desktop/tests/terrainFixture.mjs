// Writes tests/fixtures/terrain.json, the reference shared by the canvas
// landscape and the report renderer. Run after an intended change to the
// surface, then update src/reports/charts.rs to match:
//   node tests/terrainFixture.mjs
import { mkdirSync, writeFileSync } from 'node:fs';
import { terrain } from '../src/charts/landscape.ts';

const series = [
  [5],
  [3, 0, 8, 2, 9, 1, 4],
  [40, 900, 1500, 700, 2800, 1900, 3500, 4200, 3100, 3900],
  Array.from({ length: 24 }, (_, i) => (i * 7) % 11),
  Array.from({ length: 31 }, (_, i) => (i % 6 ? i * 3 : 0))
];
const cases = series.map((values) => {
  const frame = { width: 1600, pad: 40, base: 540, amp: 400, domain: Math.max(...values) };
  const { profile } = terrain(values, frame);
  const samples = [];
  for (let x = -8; x <= 1608; x += 101)
    for (const d of [0, 0.2, 0.55, 0.9, 1]) samples.push([x, d, Number(profile(x, d).toFixed(9))]);
  return { values, ...frame, samples };
});
mkdirSync(new URL('./fixtures/', import.meta.url), { recursive: true });
writeFileSync(new URL('./fixtures/terrain.json', import.meta.url), JSON.stringify(cases) + '\n');
