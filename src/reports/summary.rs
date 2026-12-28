//! A single vector master for the share image, PNG and workbook cover. The
//! composition follows the desktop Overview: headline, landscape, ranked rows.
use super::charts::{trend, Frame, Landscape, PIN, PIN_HALF, WIDTH};
use super::fonts::{MONO, SANS};
use super::theme::{Tone, NIGHT};
use super::*;
use resvg::{tiny_skia, usvg};

const LEFT: f64 = 60.;
const RIGHT: f64 = 1540.;

pub(super) fn write_summary_svg(path: &Path, d: &ReportDataset) -> Result<()> {
    fs::write(path, summary_svg(d)).wrap_err_with(|| format!("write {}", path.display()))
}
pub(super) fn write_summary_png(path: &Path, d: &ReportDataset) -> Result<()> {
    fs::write(path, png(d, 2)?).wrap_err_with(|| format!("write {}", path.display()))
}
pub(super) fn png(d: &ReportDataset, scale: u32) -> Result<Vec<u8>> {
    let size = (WIDTH as u32 * scale, 900 * scale);
    rasterize(&scene(d, ""), size)
}
pub(super) fn rasterize(svg: &str, (w, h): (u32, u32)) -> Result<Vec<u8>> {
    let mut options = usvg::Options::default();
    fonts::load(options.fontdb_mut())?;
    let tree = usvg::Tree::from_str(svg, &options).wrap_err("parse report image")?;
    let fit = w as f32 / tree.size().width();
    let mut surface = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| color_eyre::eyre::eyre!("allocate report image"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(fit, fit),
        &mut surface.as_mut(),
    );
    surface.encode_png().wrap_err("encode report PNG")
}
pub(super) fn summary_svg(d: &ReportDataset) -> String {
    scene(d, fonts::css())
}

/// Overview dims the decimals. Leave amounts such as `<$0.01` or `$0` whole.
pub(super) fn split_amount(cost: &str) -> (&str, &str) {
    match cost.rfind('.') {
        Some(i) if cost[i + 1..].chars().all(|c| c.is_ascii_digit()) => cost.split_at(i),
        _ => (cost, ""),
    }
}

/// The figures under the headline, in Overview's order.
pub(super) fn stats(d: &ReportDataset) -> [(String, String); 4] {
    let c = &copy().reports;
    let s = &d.summary;
    [
        (format_int(s.calls), &c.calls),
        (format_int(s.sessions), &c.sessions),
        (s.cache_hit_rate.clone(), &c.cache),
        (format_compact_u64(s.total_tokens), &c.tokens),
    ]
    .map(|(value, label)| (value, label.to_lowercase()))
}

pub(super) struct Text<'a> {
    pub size: f64,
    pub color: &'a str,
    pub anchor: &'a str,
    pub bold: bool,
    pub mono: bool,
}
pub(super) const BODY: Text = Text {
    size: 17.,
    color: NIGHT.ink,
    anchor: "start",
    bold: false,
    mono: false,
};
pub(super) fn text(out: &mut String, x: f64, y: f64, value: &str, t: Text) {
    let _ = write!(
        out,
        r#"<text x="{x:.1}" y="{y:.1}" fill="{}" text-anchor="{}" font-size="{}" font-weight="{}" font-family="{}">{}</text>"#,
        t.color,
        t.anchor,
        t.size,
        if t.bold { 700 } else { 400 },
        if t.mono { MONO } else { SANS },
        escape_html(value)
    );
}

fn scene(d: &ReportDataset, faces: &str) -> String {
    let c = &copy().reports;
    let m = &d.metadata;
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1600" height="900" viewBox="0 0 1600 900" role="img"><title>{}</title>"##,
        escape_html(&report_title(d))
    );
    if !faces.is_empty() {
        let _ = write!(out, "<style>{faces}</style>");
    }
    let _ = write!(
        out,
        r#"<rect width="1600" height="900" fill="{}"/>"#,
        NIGHT.surface
    );

    let (whole, decimals) = split_amount(&d.summary.cost);
    // The mono advance is 0.6em, less the tracking.
    let size = (620. / (0.525 * d.summary.cost.chars().count().max(1) as f64)).min(92.);
    let stats = stats(d);
    let characters: usize = stats
        .iter()
        .map(|(value, label)| value.chars().count() * 12 + label.chars().count() * 10 + 34)
        .sum();
    let land = Landscape::new(
        &d.landscape,
        Frame {
            base: 628.,
            floor: 686.,
            top: 226.,
            shelf: ((LEFT + characters as f64).max(720.), 316.),
            pin: (PIN_HALF, PIN),
        },
    );
    if let Some(land) = &land {
        out.push_str(&land.geometry());
        out.push_str(&land.paint(&NIGHT));
        axis(&mut out, d, land);
    } else {
        text(
            &mut out,
            800.,
            470.,
            &c.empty,
            Text {
                size: 22.,
                color: NIGHT.muted,
                anchor: "middle",
                ..BODY
            },
        );
    }

    let _ = write!(
        out,
        r#"<g transform="translate({LEFT} 38) scale(.068)">{}</g>"#,
        brand_bars(0)
    );
    text(
        &mut out,
        106.,
        67.,
        &c.brand,
        Text {
            size: 27.,
            bold: true,
            ..BODY
        },
    );
    text(
        &mut out,
        RIGHT,
        66.,
        &format!("{}  ·  {}", m.period, truncate_middle(&m.project, 40)),
        Text {
            size: 19.,
            color: NIGHT.muted,
            anchor: "end",
            ..BODY
        },
    );
    text(
        &mut out,
        LEFT,
        137.,
        &copy().desktop.estimated,
        Text {
            size: 22.,
            color: NIGHT.muted,
            ..BODY
        },
    );
    let _ = write!(
        out,
        r#"<text x="{:.1}" y="230" font-family="{MONO}" font-size="{size:.1}" letter-spacing="{:.2}" fill="{}">{}<tspan fill="{}">{}</tspan></text>"#,
        LEFT - size * 0.045,
        size * -0.075,
        NIGHT.ink,
        escape_html(whole),
        NIGHT.faint,
        escape_html(decimals)
    );
    let _ = write!(
        out,
        r#"<text x="{LEFT}" y="280" font-family="{SANS}" font-size="20" fill="{}">"#,
        NIGHT.muted
    );
    for (i, (value, label)) in stats.iter().enumerate() {
        let _ = write!(
            out,
            r#"{}<tspan font-family="{MONO}" fill="{}">{}</tspan> {}"#,
            if i > 0 { " \u{a0}·\u{a0} " } else { "" },
            NIGHT.ink,
            escape_html(value),
            escape_html(label)
        );
    }
    out.push_str("</text>");

    let _ = write!(out, r#"<path d="M0 700H1600" stroke="{}"/>"#, NIGHT.line);
    let total = d.summary.cost_usd;
    panel(&mut out, LEFT, &c.top_projects, &projects(d), total);
    panel(&mut out, 830., &c.top_models, &models(d), total);

    let small = || Text {
        size: 14.,
        color: NIGHT.faint,
        ..BODY
    };
    text(
        &mut out,
        LEFT,
        886.,
        &format!(
            "{} {}  ·  {}  ·  {}  ·  {} {}",
            c.generated,
            m.generated_at,
            m.source,
            m.currency,
            c.redaction,
            redaction_label(d)
        ),
        small(),
    );
    if !m.fallback_priced_models.is_empty() {
        text(
            &mut out,
            RIGHT,
            886.,
            &format!("{}  {}", c.limited, m.fallback_priced_models.len()),
            Text {
                anchor: "end",
                ..small()
            },
        );
    }
    out.push_str("</svg>");
    out
}

fn axis(out: &mut String, d: &ReportDataset, land: &Landscape) {
    let accent = NIGHT.accent();
    for i in land.ticks(108.) {
        let peak = i == land.peak;
        text(
            out,
            land.points[i].0,
            664.,
            &bucket_label(&d.landscape[i].start),
            Text {
                color: if peak { accent } else { NIGHT.muted },
                anchor: "middle",
                bold: peak,
                ..BODY
            },
        );
    }
    let row = &d.landscape[land.peak];
    let (x, y) = land.points[land.peak];
    let surface = NIGHT.surface;
    let centre = x.clamp(PIN_HALF + 8., 1592. - PIN_HALF);
    let _ = write!(
        out,
        r#"<path d="M{x:.1} {y:.1}V640" stroke="{}" stroke-dasharray="4 4" opacity=".6"/><circle cx="{x:.1}" cy="{y:.1}" r="15" fill="{accent}" opacity=".25"/><circle cx="{x:.1}" cy="{y:.1}" r="8" fill="{accent}" stroke="{surface}" stroke-width="3"/><path d="M{x:.1} {:.1}V{:.1}" stroke="{accent}" stroke-width="1.5"/><rect x="{:.1}" y="{:.1}" width="{:.1}" height="42" rx="7" fill="{surface}" stroke="{accent}" stroke-opacity=".5"/>"#,
        NIGHT.muted,
        y - 10.,
        y - PIN + 48.,
        centre - PIN_HALF + 6.,
        y - PIN + 6.,
        PIN_HALF * 2. - 12.
    );
    text(
        out,
        centre - PIN_HALF + 22.,
        y - PIN + 33.,
        &bucket_label(&row.start),
        Text {
            color: NIGHT.muted,
            ..BODY
        },
    );
    text(
        out,
        centre + PIN_HALF - 22.,
        y - PIN + 33.,
        &readout(row, land.calls),
        Text {
            anchor: "end",
            mono: true,
            ..BODY
        },
    );
}
pub(super) fn readout(row: &PulseBucket, calls: bool) -> String {
    if calls {
        format!("{} {}", format_int(row.calls), copy().reports.calls)
    } else {
        row.cost.clone()
    }
}

/// lucide's folder, the mark the app puts beside a project.
pub(super) const FOLDER: &str = "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z";

fn panel(out: &mut String, x: f64, title: &str, rows: &[Rank], total: f64) {
    let width = 710.;
    let line = NIGHT.line;
    text(
        out,
        x,
        735.,
        title,
        Text {
            size: 20.,
            bold: true,
            ..BODY
        },
    );
    if rows.is_empty() {
        text(
            out,
            x,
            776.,
            &copy().reports.no_data,
            Text {
                color: NIGHT.muted,
                ..BODY
            },
        );
    }
    for (i, r) in rows.iter().take(4).enumerate() {
        let y = 748. + 29. * i as f64;
        let _ = write!(out, r#"<path d="M{x} {y}h{width}" stroke="{line}"/>"#);
        let series = Tone::series(i);
        match r.mark {
            Mark::Project => {
                let _ = write!(
                    out,
                    r#"<path transform="translate({x} {}) scale(.86)" d="{FOLDER}" fill="none" stroke="{}" stroke-width="1.8"/>"#,
                    y + 4.,
                    NIGHT.faint
                );
            }
            mark => {
                let tone = if let Mark::Tone(tone) = mark {
                    tone
                } else {
                    series
                };
                let _ = write!(
                    out,
                    r#"<circle cx="{}" cy="{}" r="4.5" fill="{}"/>"#,
                    x + 10.,
                    y + 15.,
                    tone.color(&NIGHT)
                );
            }
        }
        let max = if r.name.is_ascii() { 30 } else { 16 };
        let baseline = y + 21.;
        text(out, x + 30., baseline, &truncate_middle(&r.name, max), BODY);
        let color = series.color(&NIGHT);
        if let Some((path, (px, py))) = trend(&r.history, 140., 19.) {
            let _ = write!(
                out,
                r#"<g transform="translate({} {})"><path d="{path}V19H0Z" fill="{color}" opacity=".14"/><path d="{path}" fill="none" stroke="{color}" stroke-width="2"/><circle cx="{px:.1}" cy="{py:.1}" r="3.2" fill="{color}"/></g>"#,
                x + 330.,
                y + 5.
            );
        } else {
            // Without dated rows, show relative size and no invented shape.
            let _ = write!(
                out,
                r#"<g transform="translate({} {})"><rect width="140" height="4" rx="2" fill="{line}"/><rect width="{:.1}" height="4" rx="2" fill="{color}"/></g>"#,
                x + 330.,
                y + 13.,
                140. * ratio(r.amount, rows[0].amount)
            );
        }
        for (right, value, muted) in [
            (560., share(r.amount, total), true),
            (width, r.value.clone(), false),
        ] {
            text(
                out,
                x + right,
                baseline,
                &value,
                Text {
                    size: 16.5,
                    anchor: "end",
                    mono: true,
                    color: if muted { NIGHT.muted } else { NIGHT.ink },
                    ..BODY
                },
            );
        }
    }
}
/// A share of the total. As in the app, a small part never reads as zero and
/// a large one never reads as everything.
pub(super) fn share(amount: f64, total: f64) -> String {
    let percent = 100. * ratio(amount, total);
    if percent > 0. && percent < 0.1 {
        "<0.1%".into()
    } else if percent > 99.9 && percent < 100. - 1e-9 {
        ">99.9%".into()
    } else {
        format!("{percent:.1}%")
    }
}
