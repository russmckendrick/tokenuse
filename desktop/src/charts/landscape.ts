// The back ridge passes through the actual bucket values. Interpolation is
// monotone at extrema. Receding contours add depth below the data line.
const clamp = (v: number) => Math.max(0, Math.min(1, v));
const mix = (a: number[], b: number[], t: number) => a.map((n, i) => Math.round(n + (b[i] - n) * t));
const color = (rgb: number[], alpha = 1) => `rgba(${rgb.join(',')},${alpha})`;
// CSS minification shortens six-digit tokens such as white to #fff.
export function hexChannels(token: string) {
  const text = token.trim().slice(1);
  const hex = text.length === 3 ? text.replace(/./g, '$&$&') : text;
  return [0, 2, 4].map((start) => parseInt(hex.slice(start, start + 2), 16));
}

export type Ramp = 'pulse' | 'flow' | 'orchid';

// Shared by the linked markers and the canvas. Each interval is centred on
// its slot, including the first and last partial week.
export const ridgeY = (value: number, max: number) => 96 - 87 * clamp(value / (max || 1));

export type TerrainFrame = { width: number; pad: number; base: number; amp: number; domain: number };

// The contour surface behind the Overview landscape. Reports draw the same
// surface as vectors from src/reports/charts.rs, and both sides are tested
// against tests/fixtures/terrain.json. Change the two together.
export function terrain(values: number[], frame: TerrainFrame, plot = false) {
  const { width, pad, base, amp, domain } = frame;
  const sin = Math.sin,
    cos = Math.cos,
    PI = Math.PI;
  const N = values.length,
    len = width - 2 * pad;
  const coords = values.map((v) => v / domain);
  const val = (j: number) =>
    plot
      ? coords[Math.max(0, Math.min(N - 1, j))]
      : j < 0
        ? coords[0] * 0.27
        : j >= N
          ? coords[N - 1] * 0.36
          : coords[j];
  function surface(u: number) {
    const j = Math.floor(u),
      t = u - j;
    const b = val(j),
      d = val(j + 1),
      a = val(j - 1),
      e = val(j + 2);
    const sl = (x: number, y: number) => (x * y <= 0 ? 0 : (2 * x * y) / (x + y));
    const f = sl(b - a, d - b),
      g = sl(d - b, e - d);
    const interp = b + (t * (1 - t) ** 2 * f - t * t * (1 - t) * g) + (d - b) * t * t * (3 - 2 * t);
    if (plot) return clamp(interp);
    const chop =
      (N === 7 ? 0.13 : 0.05) * sin(PI * t) ** 2 * (0.72 + 0.34 * cos(u * 9 + 1) + 0.23 * sin(u * 17));
    return clamp(interp * (1 - chop));
  }
  const zoom = N === 7 ? 1 : N > 15 ? 0.28 : 0.55;
  const profile = (x: number, d: number) => {
    const z = (x - pad) / len,
      u = z * N - 0.5;
    const ang = z * PI * 2;
    const offset =
      zoom *
        d *
        (0.57 * sin(ang * 1.63 + d * 2.83 + 0.5) +
          0.69 * cos(ang * 1.2 - d * 3.2) +
          0.22 * sin(ang * 3.8 - d * 4.8)) +
      0.18 * d;
    const val = surface(u + offset);
    const wav =
      sin(ang * 1.6 - d * 6) * 0.58 + cos(ang * 2.25 + d * 3.3) * 0.24 + 0.21 * sin(ang * 4.4 - d * 9);
    const sw = sin(ang * 7.3 + d * 14) + 0.5 * sin(ang * 11.6 - d * 5);
    const variance = 1.0 + d * (0.28 * wav + 0.08 * sw);
    if (plot) {
      // Keep the actual profile as the silhouette. The inner contours
      // fan out on the slopes and recede to zero on inactive intervals.
      const roof = surface(u);
      const depth = d * (1 - d);
      const relief = roof * (1 - d + depth * (0.44 * wav + 0.095 * sw));
      return base - amp * Math.max(0, Math.min(roof, relief + depth * 0.32 * (val - roof)));
    }
    const front = (1 - d) ** 1.24;
    return (
      base +
      d * 11 -
      amp * (val * front * variance * (1 - 0.04 * d) + d * front * (0.34 + 0.28 * wav + 0.06 * sw)) -
      d * (1 - d) * (sin(ang * 4.8 + d * 9) * 1.1 + sin(ang * 9.2 - d * 4) * 0.78)
    );
  };
  return { surface, profile };
}

export function landscape(
  canvas: HTMLCanvasElement,
  values: number[],
  W: number,
  H: number,
  light: boolean,
  bars: boolean,
  plot?: { ramp: Ramp; maximum: number }
) {
  const c = canvas.getContext('2d');
  if (!c || !W || !H) return;
  const scale = Math.min(2, window.devicePixelRatio || 1);
  canvas.width = Math.round(W * scale);
  canvas.height = Math.round(H * scale);
  c.scale(scale, scale);
  const style = getComputedStyle(canvas);
  const bg = hexChannels(style.getPropertyValue('--color-surface'));
  const palette = style
    .getPropertyValue(`--${plot?.ramp ?? 'pulse'}-ramp`)
    .split(',')
    .map(hexChannels);
  const ramp = (x: number) => {
    const index = clamp(x) * (palette.length - 1);
    return mix(palette[Math.floor(index)], palette[Math.ceil(index)], index % 1);
  };
  const peak = values.reduce((best, v) => Math.max(v, best), 0);
  if (!peak) return;
  const N = values.length,
    pad = plot ? 0 : 26,
    len = W - 2 * pad;
  const step = len / N,
    center = (i: number) => pad + (i + 0.5) * step;
  const base = plot ? (H * ridgeY(0, 1)) / 100 : H - 49;
  const inset = plot
    ? (H * ridgeY(1, 1)) / 100
    : values.some((v, i) => center(i) < 395 && v > 0.65 * peak)
      ? 225
      : 133;
  const amp = base - inset;
  const domain = plot?.maximum || peak;
  const height = (v: number) => base - (amp * v) / domain;
  const points = values.map((v, i) => ({ x: center(i), y: height(v) }));
  if (plot) {
    c.fillStyle = color(palette[4], 0.16);
    c.fillRect(0, base, W, 1);
  } else
    for (const { x } of points) {
      c.fillStyle = color(palette[5], 0.09);
      c.fillRect(x, H * 0.32, 1, base - H * 0.32);
    }
  if (bars) {
    if (!plot)
      for (let i = 0; i < 4; i++) {
        c.fillStyle = color(palette[5], 0.14);
        c.fillRect(pad, base - (amp * i) / 3, len, 1);
      }
    for (const { x, y } of points) {
      if (y === base) continue;
      const fill = c.createLinearGradient(0, y, 0, base + 1);
      fill.addColorStop(0, color(palette[light ? 3 : 1]));
      fill.addColorStop(0.52, color(palette[light ? 4 : 3], 0.92));
      fill.addColorStop(1, color(palette[5], 0.45));
      c.fillStyle = fill;
      const width = Math.min(54, step * (step < 6 ? 0.85 : 0.68));
      c.fillRect(x - width / 2, y, width, base - y);
      c.fillStyle = color(palette[light ? 1 : 0]);
      c.fillRect(x - width / 2, y, width, Math.min(1.5, base - y));
    }
    return { points };
  }
  const { profile } = terrain(values, { width: W, pad, base, amp, domain }, !!plot);

  const top = points[values.indexOf(peak)];
  const radius = plot ? Math.min(W * 0.5, H * 1.6) : W * 0.38;
  const sky = c.createRadialGradient(top.x, top.y + 18, 0, top.x, top.y + 18, radius);
  sky.addColorStop(0, color(palette[2], light ? 0.09 : 0.16));
  sky.addColorStop(1, color(palette[3], 0));
  c.fillStyle = sky;
  c.fillRect(0, 0, W, H);
  if (plot) {
    // Fade the sky before the edge of a compact plot, particularly when a
    // high point is near the start or end of the series.
    c.save();
    c.globalCompositeOperation = 'destination-in';
    for (const fade of [c.createLinearGradient(0, 0, 0, H), c.createLinearGradient(0, 0, W, 0)]) {
      fade.addColorStop(0, color(bg, 0));
      fade.addColorStop(0.16, color(bg));
      fade.addColorStop(0.84, color(bg));
      fade.addColorStop(1, color(bg, 0));
      c.fillStyle = fade;
      c.fillRect(0, 0, W, H);
    }
    c.restore();
  }
  const skyParticles = particleField(W, H, base, x => profile(x, 0), color(palette[1]));
  // At subpixel spacing, spend the available resolution on the outer
  // silhouette. Keep the work for decorative lines bounded on long histories.
  const rows = plot ? Math.max(1, Math.min(56, Math.round(H / 4), Math.floor(52000 / N))) : 76;
  // Include exact bucket centres in the silhouette even on dense timelines.
  const steps = plot ? 2 * N * Math.max(1, Math.ceil(Math.min(1120, W) / (2 * N))) : Math.min(740, W);
  const dx = W / steps;
  for (let i = 0; i <= rows; i++) {
    const d = i / rows;
    const ridge = new Path2D();
    for (let sample = 0; sample <= steps; sample++) {
      const x = sample * dx;
      const y = profile(x, d);
      if (x === 0) ridge.moveTo(x, y);
      else ridge.lineTo(x, y);
    }
    const fill = c.createLinearGradient(0, plot ? inset : inset - 15, 0, plot ? base : base + 14);
    const line = c.createLinearGradient(0, plot ? inset : inset - 15, 0, plot ? base : base + 14);
    for (let b = 0; b <= 10; b++) {
      const f = b / 10;
      const tone = light ? ramp(0.025 + 0.53 * f + 0.44 * d) : ramp(0.012 + 0.515 * f + 0.47 * d);
      const mult = 0.31 + 0.39 * (1 - d) + 0.12 * Math.cos(f * 13 + d * 6);
      fill.addColorStop(f, color(mix(bg, tone, light ? mult * 0.93 : mult)));
      const col = light
        ? mix(tone, bg, d * 0.35)
        : mix(tone, palette[0], clamp(0.15 - d * 0.21 + 0.11 * Math.cos(d * 16 - 1)));
      line.addColorStop(f, color(col, i === 0 ? 0.98 : 0.89 - d * 0.25));
    }
    const area = new Path2D(ridge);
    area.lineTo(W, plot ? base : H + 1);
    area.lineTo(-1, plot ? base : H + 1);
    area.closePath();
    c.fillStyle = fill;
    c.fill(area);
    c.strokeStyle = line;
    c.lineWidth = i === 0 ? 1.55 : 0.8;
    c.stroke(ridge);
  }
  if (plot) return { points, skyParticles };
  const shade = c.createLinearGradient(0, base - 23, 0, H - 20);
  shade.addColorStop(0, color(bg, 0));
  shade.addColorStop(1, color(bg));
  c.fillStyle = shade;
  c.fillRect(0, base - 23, W, H - base + 23);
  return { points, skyParticles };
}

// Each particle starts at a fixed point on the ridge. Sample that point once
// so animation cost depends on the viewport, never on the history length.
export function particleField(
  width: number, height: number, baseline: number, roof: (x: number) => number, ink: string
) {
  let seed = 188;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const particles = [];
  const reach = Math.min(114, height * .38);
  const count = Math.min(1100, Math.ceil(width * .58));
  for (let i = 0; i < count; i++) {
    const x = random() * width;
    const y = roof(x);
    const depth = random();
    const phase = random();
    if (y >= baseline - 1) continue;
    particles.push({
      x, y, phase,
      distance: reach * (.48 + .52 * random()),
      speed: .09 + .11 * depth,
      size: .65 + 1.1 * depth,
      brightness: .26 + .55 * depth,
      sway: 3 + 8 * random()
    });
  }
  return { width, height, ink, particles };
}

export type ParticleField = ReturnType<typeof particleField>;

export function drawParticles(c: CanvasRenderingContext2D, field: ParticleField, seconds: number) {
  c.clearRect(0, 0, field.width, field.height);
  c.fillStyle = field.ink;
  for (const p of field.particles) {
    const age = (p.phase + seconds * p.speed) % 1;
    const wave = seconds * .84 + p.phase * Math.PI * 2 + p.x * .018;
    const x = p.x + age * p.sway * Math.sin(wave);
    const y = p.y - 2 - p.distance * age * (.6 + .4 * age);
    // Fade in near the ridge and out before recycling. The terrain canvas
    // sits above this one so drift behind a steeper slope stays occluded.
    const fade = Math.min(1, age * 9) * (1 - age);
    c.globalAlpha = p.brightness * fade * (.78 + .22 * Math.sin(wave * 2));
    c.fillRect(x, y, p.size, p.size);
  }
  c.globalAlpha = 1;
}
