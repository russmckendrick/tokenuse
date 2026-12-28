//! Vector charts shared by the share image and the report deck.
//!
//! Geometry is written once and painted per theme, so an HTML file that
//! follows the reader's colour scheme does not carry every path twice.
use super::theme::{css, hex, mix, Rgb, Theme};
use super::*;

/// All landscapes use this width. Callers scale the finished drawing.
pub(super) const WIDTH: f64 = 1600.;
const PAD: f64 = 40.;
const ROWS: usize = 54;
const STEP: i32 = 8;

/// A port of `terrain` in desktop/src/charts/landscape.ts. Both are tested
/// against desktop/tests/fixtures/terrain.json. Change the two together.
pub(super) struct Terrain {
    coords: Vec<f64>,
    width: f64,
    pad: f64,
    base: f64,
    amp: f64,
}

impl Terrain {
    fn value(&self, j: f64) -> f64 {
        let last = self.coords.len() - 1;
        if j < 0. {
            self.coords[0] * 0.27
        } else if j > last as f64 {
            self.coords[last] * 0.36
        } else {
            self.coords[j as usize]
        }
    }

    // Monotone between buckets, and exact at each centre.
    fn surface(&self, u: f64) -> f64 {
        let j = u.floor();
        let t = u - j;
        let (a, b, d, e) = (
            self.value(j - 1.),
            self.value(j),
            self.value(j + 1.),
            self.value(j + 2.),
        );
        let slope = |x: f64, y: f64| {
            if x * y <= 0. {
                0.
            } else {
                2. * x * y / (x + y)
            }
        };
        let (f, g) = (slope(b - a, d - b), slope(d - b, e - d));
        let interp =
            b + (t * (1. - t).powi(2) * f - t * t * (1. - t) * g) + (d - b) * t * t * (3. - 2. * t);
        let depth = if self.coords.len() == 7 { 0.13 } else { 0.05 };
        let chop = depth
            * (std::f64::consts::PI * t).sin().powi(2)
            * (0.72 + 0.34 * (u * 9. + 1.).cos() + 0.23 * (u * 17.).sin());
        (interp * (1. - chop)).clamp(0., 1.)
    }

    fn at(&self, x: f64) -> f64 {
        (x - self.pad) / (self.width - 2. * self.pad) * self.coords.len() as f64 - 0.5
    }

    fn profile(&self, x: f64, d: f64) -> f64 {
        let n = self.coords.len();
        let zoom = match n {
            7 => 1.,
            16.. => 0.28,
            _ => 0.55,
        };
        let u = self.at(x);
        let ang = (x - self.pad) / (self.width - 2. * self.pad) * std::f64::consts::PI * 2.;
        let offset = zoom
            * d
            * (0.57 * (ang * 1.63 + d * 2.83 + 0.5).sin()
                + 0.69 * (ang * 1.2 - d * 3.2).cos()
                + 0.22 * (ang * 3.8 - d * 4.8).sin())
            + 0.18 * d;
        let value = self.surface(u + offset);
        let wave = (ang * 1.6 - d * 6.).sin() * 0.58
            + (ang * 2.25 + d * 3.3).cos() * 0.24
            + 0.21 * (ang * 4.4 - d * 9.).sin();
        let swell = (ang * 7.3 + d * 14.).sin() + 0.5 * (ang * 11.6 - d * 5.).sin();
        let variance = 1. + d * (0.28 * wave + 0.08 * swell);
        let front = (1. - d).powf(1.24);
        self.base + d * 11.
            - self.amp
                * (value * front * variance * (1. - 0.04 * d)
                    + d * front * (0.34 + 0.28 * wave + 0.06 * swell))
            - d * (1. - d) * ((ang * 4.8 + d * 9.).sin() * 1.1 + (ang * 9.2 - d * 4.).sin() * 0.78)
    }

    /// Contours are decoration. Keep them under the measured silhouette, so a
    /// quiet bucket never looks taller than its value.
    fn contour(&self, x: f64, d: f64) -> f64 {
        self.profile(x, d).max(self.profile(x, 0.))
    }
}

/// Where a landscape sits. The shelf keeps the ridge clear of a headline in
/// the top left corner, whatever shape the data takes. `pin` is half the
/// width and the full height of the readout above the peak.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub base: f64,
    pub floor: f64,
    pub top: f64,
    pub shelf: (f64, f64),
    pub pin: (f64, f64),
}

pub(super) struct Landscape {
    terrain: Terrain,
    frame: Frame,
    /// Bucket centres on the ridge, in drawing units.
    pub points: Vec<(f64, f64)>,
    pub peak: usize,
    /// A period can have calls without any spend. Show those instead.
    pub calls: bool,
}

/// Room for the readout above the peak.
pub(super) const PIN: f64 = 82.;
pub(super) const PIN_HALF: f64 = 132.;

impl Landscape {
    pub fn new(rows: &[PulseBucket], frame: Frame) -> Option<Self> {
        let calls = rows.iter().all(|r| r.cost_usd <= 0.);
        let values: Vec<f64> = rows
            .iter()
            .map(|r| {
                if calls {
                    r.calls as f64
                } else {
                    r.cost_usd.max(0.)
                }
            })
            .collect();
        let max = values.iter().copied().fold(0., f64::max);
        if max <= 0. {
            return None;
        }
        let peak = values.iter().position(|v| *v == max)?;
        let mut terrain = Terrain {
            coords: values.iter().map(|v| v / max).collect(),
            width: WIDTH,
            pad: PAD,
            base: frame.base,
            amp: frame.base - frame.top,
        };
        let step = (WIDTH - 2. * PAD) / values.len() as f64;
        let centre = |i: usize| PAD + (i as f64 + 0.5) * step;
        let (right, bottom) = frame.shelf;
        let mut amp = terrain.amp;
        for x in (0..=WIDTH as i32).step_by(STEP as usize).map(f64::from) {
            let value = terrain.surface(terrain.at(x));
            if x < right && value > 0. {
                amp = amp.min((frame.base - bottom) / value);
            }
        }
        let (half, height) = frame.pin;
        if centre(peak) - half < right {
            amp = amp.min(frame.base - bottom - height);
        }
        terrain.amp = amp;
        let points = terrain
            .coords
            .iter()
            .enumerate()
            .map(|(i, v)| (centre(i), frame.base - amp * v))
            .collect();
        Some(Self {
            terrain,
            frame,
            points,
            peak,
            calls,
        })
    }

    /// Buckets to label, stepping out from the peak so it always has one and
    /// no two labels are closer than `spacing`.
    pub fn ticks(&self, spacing: f64) -> Vec<usize> {
        let n = self.points.len();
        let step = (WIDTH - 2. * PAD) / n as f64;
        let stride = (spacing / step).ceil().max(1.) as usize;
        (self.peak % stride..n).step_by(stride).collect()
    }

    /// Contour paths in tenths of a unit, with relative steps to keep them
    /// short. Paint them with `paint`, once per theme.
    pub fn geometry(&self) -> String {
        let mut out = format!(
            r#"<defs><clipPath id="land"><rect width="{WIDTH}" height="{}"/></clipPath>"#,
            self.frame.floor
        );
        let floor = (self.frame.floor * 10.) as i32 + 200;
        for i in 0..=ROWS {
            let d = i as f64 / ROWS as f64;
            let y = |x: i32| (self.terrain.contour(f64::from(x), d) * 10.).round() as i32;
            let mut last = y(-STEP);
            let _ = write!(out, r#"<path id="c{i}" d="M{} {last}l"#, -STEP * 10);
            for x in (0..=WIDTH as i32 + STEP).step_by(STEP as usize) {
                let next = y(x);
                let _ = write!(
                    out,
                    "{}{}{}{}",
                    if x == 0 { "" } else { " " },
                    STEP * 10,
                    if next < last { "" } else { " " },
                    next - last
                );
                last = next;
            }
            let _ = write!(out, r#"V{floor}H{}Z"/>"#, -STEP * 10);
        }
        out.push_str("</defs>");
        out
    }

    pub fn paint(&self, theme: &Theme) -> String {
        let id = theme.id;
        let ramp = if self.calls { theme.flow } else { theme.pulse }.map(hex);
        let tone = |t: f64| {
            let i = t.clamp(0., 1.) * 8.;
            mix(ramp[i.floor() as usize], ramp[i.ceil() as usize], i.fract())
        };
        let surface = hex(theme.surface);
        let Frame { base, floor, .. } = self.frame;
        let (top_x, top_y) = self.points[self.peak];
        let mut out = format!(
            r#"<defs><radialGradient id="{id}sky" gradientUnits="userSpaceOnUse" cx="{top_x:.0}" cy="{:.0}" r="608"><stop stop-color="{}" stop-opacity="{}"/><stop offset="1" stop-color="{}" stop-opacity="0"/></radialGradient><linearGradient id="{id}fade" gradientUnits="userSpaceOnUse" x1="0" y1="{}" x2="0" y2="{}"><stop stop-color="{}" stop-opacity="0"/><stop offset="1" stop-color="{}"/></linearGradient>"#,
            top_y + 18.,
            css(ramp[2]),
            if theme.light { 0.09 } else { 0.16 },
            css(ramp[3]),
            base - 23.,
            floor - 6.,
            theme.surface,
            theme.surface,
        );
        let (y1, y2) = ((top_y - 15.) * 10., (base + 14.) * 10.);
        for i in 0..=ROWS {
            let d = i as f64 / ROWS as f64;
            let gradient = |kind: &str, color: &dyn Fn(f64) -> Rgb| {
                let mut g = format!(
                    r#"<linearGradient id="{id}{kind}{i}" gradientUnits="userSpaceOnUse" x1="0" y1="{y1:.0}" x2="0" y2="{y2:.0}">"#
                );
                for stop in 0..=10 {
                    let f = f64::from(stop) / 10.;
                    let _ = write!(g, r#"<stop offset="{f}" stop-color="{}"/>"#, css(color(f)));
                }
                g + "</linearGradient>"
            };
            let at = |f: f64| {
                if theme.light {
                    tone(0.025 + 0.53 * f + 0.44 * d)
                } else {
                    tone(0.012 + 0.515 * f + 0.47 * d)
                }
            };
            out.push_str(&gradient("f", &|f| {
                let strength = 0.31 + 0.39 * (1. - d) + 0.12 * (f * 13. + d * 6.).cos();
                let strength = strength * if theme.light { 0.93 } else { 1. };
                mix(surface, at(f), strength)
            }));
            out.push_str(&gradient("l", &|f| {
                if theme.light {
                    mix(at(f), surface, d * 0.35)
                } else {
                    let lift = 0.15 - d * 0.21 + 0.11 * (d * 16. - 1.).cos();
                    mix(at(f), ramp[0], lift.clamp(0., 1.))
                }
            }));
        }
        let _ = write!(
            out,
            r##"</defs><g class="{id}" clip-path="url(#land)"><rect width="{WIDTH}" height="{floor}" fill="url(#{id}sky)"/><g transform="scale(.1)"><g fill="none" stroke="url(#{id}l0)" stroke-linejoin="round">"##
        );
        // A soft halo from stacked strokes. A blur filter would turn into a
        // bitmap in the PDF.
        for (width, opacity) in [
            (620, 0.025),
            (460, 0.035),
            (320, 0.05),
            (200, 0.07),
            (110, 0.1),
        ] {
            let opacity = opacity * if theme.light { 0.6 } else { 1. };
            let _ = write!(
                out,
                r##"<use xlink:href="#c0" stroke-width="{width}" stroke-opacity="{opacity:.3}"/>"##
            );
        }
        let _ = write!(out, r#"</g><g fill="{}">"#, css(ramp[1]));
        out.push_str(&self.dust());
        out.push_str(r#"</g><g stroke-width="10.5">"#);
        for i in 0..=ROWS {
            let d = i as f64 / ROWS as f64;
            let edge = if i == 0 {
                r#" stroke-width="21""#.into()
            } else {
                format!(r#" stroke-opacity="{:.2}""#, 0.89 - d * 0.25)
            };
            let _ = write!(
                out,
                r##"<use xlink:href="#c{i}" fill="url(#{id}f{i})" stroke="url(#{id}l{i})"{edge}/>"##
            );
        }
        let _ = write!(
            out,
            r#"</g></g><rect y="{}" width="{WIDTH}" height="{}" fill="url(#{id}fade)"/></g>"#,
            base - 23.,
            floor - base + 23.
        );
        out
    }

    // One still frame of the app's drifting particles.
    fn dust(&self) -> String {
        let mut seed: i64 = 188;
        let mut random = || {
            seed = seed * 16807 % 2147483647;
            seed as f64 / 2147483647.
        };
        let (right, bottom) = self.frame.shelf;
        let mut levels = vec![String::new(); 7];
        for _ in 0..800 {
            let x = random() * WIDTH;
            let (depth, phase) = (random(), random());
            let reach = 150. * (0.48 + 0.52 * random());
            let sway = 3. + 8. * random();
            let roof = self.terrain.profile(x, 0.);
            if roof >= self.frame.base - 1. {
                continue;
            }
            let wave = phase * std::f64::consts::TAU + x * 0.018;
            let (px, py) = (
                x + phase * sway * wave.sin(),
                roof - 2. - reach * phase * (0.6 + 0.4 * phase),
            );
            if px < right && py < bottom {
                continue;
            }
            let fade = (phase * 9.).min(1.) * (1. - phase);
            let opacity = (0.26 + 0.55 * depth) * fade * (0.78 + 0.22 * (wave * 2.).sin());
            let level = (opacity * 8.).round() as usize;
            if level == 0 {
                continue;
            }
            let size = 9. + 15. * depth;
            let _ = write!(
                levels[level.min(6)],
                "M{:.0} {:.0}h{size:.0}v{size:.0}h-{size:.0}z",
                px * 10.,
                py * 10.
            );
        }
        levels
            .iter()
            .enumerate()
            .filter(|(_, d)| !d.is_empty())
            .map(|(level, d)| format!(r#"<path opacity="{}" d="{d}"/>"#, level as f64 / 8.))
            .collect()
    }
}

pub(super) const PULSE: (f64, f64) = (1440., 264.);

/// Activity pulse outlines. Both ridges pass through the bucket centres.
/// Horizontal Bezier tangents keep each segment monotone, including runs of
/// empty hours.
pub(super) fn pulse_geometry(d: &ReportDataset) -> String {
    let step = PULSE.0 / d.pulse.len().max(1) as f64;
    let mut out = String::from("<defs>");
    for (i, amplitude) in [-156., 86.].into_iter().enumerate() {
        let values = pulse_values(d, i);
        let max = values.iter().copied().fold(0., f64::max);
        if max <= 0. {
            continue;
        }
        let mut path = String::from("M0 0");
        let mut last = 0.;
        for (n, v) in values.iter().enumerate() {
            let x = (n as f64 + 0.5) * step;
            let y = ratio(*v, max) * amplitude;
            let middle = x - step * if n == 0 { 0.25 } else { 0.5 };
            let _ = write!(
                path,
                "C{middle:.1} {last:.1} {middle:.1} {y:.1} {x:.1} {y:.1}"
            );
            last = y;
        }
        let end = PULSE.0 - step * 0.25;
        let _ = write!(
            out,
            r#"<path id="r{i}" d="{path}C{end:.1} {last:.1} {end:.1} 0 {} 0"/>"#,
            PULSE.0
        );
    }
    out + "</defs>"
}
fn pulse_values(d: &ReportDataset, side: usize) -> Vec<f64> {
    d.pulse
        .iter()
        .map(|p| {
            if side == 0 {
                p.cost_usd
            } else {
                p.calls as f64
            }
        })
        .collect()
}

pub(super) fn pulse_paint(d: &ReportDataset, theme: &Theme) -> String {
    let id = theme.id;
    let mut out = format!(r#"<g class="{id}" transform="translate(0 166)">"#);
    for (i, (ramp, amplitude)) in [(theme.pulse, -156), (theme.flow, 86)]
        .into_iter()
        .enumerate()
    {
        if !pulse_values(d, i).iter().any(|v| *v > 0.) {
            continue;
        }
        let (tip, high, mid) = (ramp[0], ramp[2], ramp[4]);
        let low = ramp[if theme.light { 7 } else { 6 }];
        let ridge = if theme.light { high } else { tip };
        let _ = write!(
            out,
            r##"<defs><linearGradient id="{id}p{i}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{amplitude}"><stop stop-color="{low}" stop-opacity=".2"/><stop offset=".28" stop-color="{mid}"/><stop offset=".76" stop-color="{high}"/><stop offset="1" stop-color="{tip}"/></linearGradient></defs><use xlink:href="#r{i}" fill="url(#{id}p{i})"/><g fill="none" stroke="{ridge}" stroke-width="1.4" stroke-opacity=".28">"##
        );
        for j in 1..12 {
            let scale = f64::from(j) / 12.;
            let _ = write!(
                out,
                r##"<use xlink:href="#r{i}" transform="scale(1 {scale:.3})"/>"##
            );
        }
        let _ = write!(
            out,
            r##"</g><use xlink:href="#r{i}" stroke="{high}" stroke-width="7" stroke-opacity=".2" fill="none"/><use xlink:href="#r{i}" stroke="{ridge}" stroke-width="2" fill="none"/>"##
        );
    }
    let _ = write!(
        out,
        r#"<path d="M0 0H{}" stroke="{}" stroke-opacity=".5"/></g>"#,
        PULSE.0, theme.faint
    );
    out
}

/// A row trend and its peak marker, using d3's `curveMonotoneX` like Overview.
/// `None` without at least two buckets and some activity.
pub(super) fn trend(values: &[f64], width: f64, height: f64) -> Option<(String, (f64, f64))> {
    let max = values.iter().copied().fold(0., f64::max);
    let n = values.len();
    if n < 2 || max <= 0. {
        return None;
    }
    let step = width / (n - 1) as f64;
    let y: Vec<f64> = values
        .iter()
        .map(|v| height * (1. - ratio(*v, max)))
        .collect();
    let slope: Vec<f64> = y.windows(2).map(|p| (p[1] - p[0]) / step).collect();
    let inner: Vec<f64> = slope
        .windows(2)
        .map(|s| {
            if s[0] * s[1] <= 0. {
                0.
            } else {
                s[0].signum() * 2. * s[0].abs().min(s[1].abs()).min((s[0] + s[1]).abs() / 4.)
            }
        })
        .collect();
    let end = |s: f64, t: Option<&f64>| t.map_or(s, |t| (3. * s - t) / 2.);
    let mut tangent = vec![end(slope[0], inner.first())];
    tangent.extend(&inner);
    tangent.push(end(slope[n - 2], inner.last()));
    let mut path = format!("M0 {:.1}", y[0]);
    for i in 1..n {
        let (a, b) = ((i - 1) as f64 * step, i as f64 * step);
        let _ = write!(
            path,
            "C{:.1} {:.1} {:.1} {:.1} {b:.1} {:.1}",
            a + step / 3.,
            y[i - 1] + tangent[i - 1] * step / 3.,
            b - step / 3.,
            y[i] - tangent[i] * step / 3.,
            y[i]
        );
    }
    let peak = values.iter().position(|v| *v == max)?;
    Some((path, (peak as f64 * step, y[peak])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(path: &str) -> String {
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
    }

    #[test]
    fn terrain_matches_the_desktop_landscape() {
        let cases: serde_json::Value =
            serde_json::from_str(&read("desktop/tests/fixtures/terrain.json")).unwrap();
        let cases = cases.as_array().unwrap();
        assert!(cases.len() > 3);
        for case in cases {
            let number = |key: &str| case[key].as_f64().unwrap();
            let terrain = Terrain {
                coords: case["values"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_f64().unwrap() / number("domain"))
                    .collect(),
                width: number("width"),
                pad: number("pad"),
                base: number("base"),
                amp: number("amp"),
            };
            for sample in case["samples"].as_array().unwrap() {
                let [x, d, y] = [0, 1, 2].map(|i| sample[i].as_f64().unwrap());
                let actual = terrain.profile(x, d);
                assert!(
                    (actual - y).abs() < 1e-6,
                    "{} buckets at {x}, {d}: {actual} != {y}",
                    terrain.coords.len()
                );
            }
        }
    }

    #[test]
    fn themes_match_the_desktop_tokens() {
        let tokens = read("desktop/src/styles/tokens.css");
        let (night, day) = tokens.split_once(r#":root[data-theme="light"]"#).unwrap();
        for (css, theme) in [(night, theme::NIGHT), (day, theme::DAY)] {
            let token = |name: &str| {
                // Tokens shared by both themes are only written once.
                [css, night]
                    .iter()
                    .find_map(|css| css.split_once(&format!("--{name}:")))
                    .map(|(_, rest)| rest.split(';').next().unwrap().trim().to_owned())
                    .unwrap_or_else(|| panic!("missing token {name}"))
            };
            for (name, value) in [
                ("color-surface", theme.surface),
                ("color-surface-sunken", theme.canvas),
                ("color-neutral", theme.neutral),
                ("color-on-surface", theme.ink),
                ("color-muted", theme.muted),
                ("color-muted-2", theme.faint),
                ("color-border-soft", theme.line),
                ("color-bar-empty", theme.empty),
                ("trace-pink", theme.trace[0]),
                ("trace-coral", theme.trace[1]),
                ("trace-warm", theme.trace[2]),
            ] {
                assert_eq!(token(name), value, "{} {name}", theme.id);
            }
            for (i, value) in theme.series.iter().enumerate() {
                let alias = token(&format!("chart-series-{}", i + 1));
                let name = alias.trim_start_matches("var(--").trim_end_matches(')');
                assert_eq!(token(name), *value, "{} {name}", theme.id);
            }
            let providers = [
                "anthropic",
                "openai",
                "google",
                "github",
                "cursor",
                "xai",
                "meta",
                "other",
            ];
            for (name, value) in providers.iter().zip(theme.providers) {
                assert_eq!(token(&format!("provider-{name}")), value);
            }
            assert_eq!(token("pulse-ramp"), theme.pulse.join(", "));
            assert_eq!(token("flow-ramp"), theme.flow.join(", "));
        }
    }

    fn rows(costs: &[f64]) -> Vec<PulseBucket> {
        costs
            .iter()
            .map(|c| PulseBucket {
                start: String::new(),
                cost: String::new(),
                cost_usd: *c,
                calls: 1,
            })
            .collect()
    }
    fn frame() -> Frame {
        Frame {
            base: 540.,
            floor: 600.,
            top: 130.,
            shelf: (760., 240.),
            pin: (PIN_HALF, PIN),
        }
    }

    #[test]
    fn landscape_keeps_the_headline_clear_and_contours_under_the_data() {
        for costs in [
            vec![900., 1., 1., 1.],
            vec![1., 1., 1., 900.],
            vec![5.; 31],
            vec![7.],
        ] {
            let land = Landscape::new(&rows(&costs), frame()).unwrap();
            for x in (0..=1600).step_by(5).map(f64::from) {
                let roof = land.terrain.profile(x, 0.);
                assert!(roof >= if x < 760. { 240. } else { 130. } - 0.01);
                for d in [0.1, 0.5, 0.9] {
                    assert!(land.terrain.contour(x, d) >= roof);
                }
            }
            let (x, y) = land.points[land.peak];
            assert!((land.terrain.profile(x, 0.) - y).abs() < 1e-9);
            assert!(x - PIN_HALF >= 760. || y - PIN >= 239.9);
        }
        // Zero spend with activity draws calls, and no activity draws nothing.
        assert!(Landscape::new(&rows(&[0., 0.]), frame()).unwrap().calls);
        assert!(Landscape::new(&[], frame()).is_none());
    }

    #[test]
    fn axis_labels_include_the_peak_without_collisions() {
        for n in [1, 2, 7, 10, 24, 31, 120] {
            for peak in 0..n {
                let mut costs = vec![1.; n];
                costs[peak] = 9.;
                let land = Landscape::new(&rows(&costs), frame()).unwrap();
                let ticks = land.ticks(108.);
                assert!(ticks.contains(&peak));
                for pair in ticks.windows(2) {
                    let gap = land.points[pair[1]].0 - land.points[pair[0]].0;
                    assert!(gap >= 108., "{n} buckets, peak {peak}: {gap}");
                }
            }
        }
    }

    #[test]
    fn trends_need_two_buckets_and_mark_the_peak() {
        assert!(trend(&[1.], 100., 20.).is_none());
        assert!(trend(&[0., 0.], 100., 20.).is_none());
        let (path, peak) = trend(&[0., 4., 1.], 100., 20.).unwrap();
        assert_eq!(peak, (50., 0.));
        assert!(path.starts_with("M0 20.0C") && path.ends_with("100.0 15.0"));
    }
}
