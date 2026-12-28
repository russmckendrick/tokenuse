//! Social banners: period totals over the Overview landscape, sized for link
//! previews, square posts and stories.
//!
//! These images are made to be posted in public. Draw from period totals,
//! tools and models only. Nothing here may read a project, session, command
//! or path, and the filename leaves the project out as well.
use super::charts::{Frame, Landscape, WIDTH};
use super::fonts::{MONO, SANS};
use super::summary::{rasterize, readout, share, split_amount, text, Text, BODY};
use super::theme::NIGHT;
use super::*;

/// Positions in drawing units. Every banner is `WIDTH` units wide.
struct Layout {
    pixels: (u32, u32),
    left: f64,
    brand: (f64, f64),
    label: (f64, f64),
    headline: (f64, f64),
    frame: Frame,
    axis: (f64, f64),
    /// First baseline, value size, columns, then the drop to the next row.
    stats: (f64, f64, usize, f64),
    /// Baseline for the leading model and tool, where there is room.
    leaders: Option<f64>,
}

fn layout(format: ReportFormat) -> Layout {
    match format {
        ReportFormat::BannerSquare => Layout {
            pixels: (1080, 1080),
            left: 80.,
            brand: (76., 46.),
            label: (244., 38.),
            headline: (440., 196.),
            frame: Frame {
                base: 1066.,
                floor: 1130.,
                top: 640.,
                shelf: (0., 0.),
                pin: (210., 130.),
            },
            axis: (1118., 30.),
            stats: (1262., 64., 4, 0.),
            leaders: Some(1440.),
        },
        ReportFormat::BannerStory => Layout {
            pixels: (1080, 1920),
            left: 100.,
            // Story controls cover the top and bottom of the frame.
            brand: (372., 60.),
            label: (584., 48.),
            headline: (826., 240.),
            frame: Frame {
                base: 1610.,
                floor: 1690.,
                top: 1100.,
                shelf: (0., 0.),
                pin: (240., 150.),
            },
            axis: (1670., 38.),
            stats: (1856., 96., 2, 204.),
            leaders: Some(2262.),
        },
        _ => Layout {
            pixels: (1200, 630),
            left: 64.,
            brand: (52., 36.),
            label: (160., 30.),
            headline: (300., 136.),
            frame: Frame {
                base: 602.,
                floor: 660.,
                top: 256.,
                shelf: (800., 330.),
                pin: (180., 104.),
            },
            axis: (648., 24.),
            stats: (746., 54., 4, 0.),
            leaders: None,
        },
    }
}

pub(super) fn pixels(format: ReportFormat) -> (u32, u32) {
    layout(format).pixels
}
pub(super) fn write(path: &Path, d: &ReportDataset, format: ReportFormat) -> Result<()> {
    let layout = layout(format);
    let bytes = rasterize(&scene(d, &layout, ""), layout.pixels)?;
    fs::write(path, bytes).wrap_err_with(|| format!("write {}", path.display()))
}
pub(super) fn svg(d: &ReportDataset, format: ReportFormat) -> String {
    scene(d, &layout(format), fonts::css())
}

/// "22 Mar – 28 Dec 2026", from the first and last days with activity.
fn dates(d: &ReportDataset) -> Option<String> {
    let days: Vec<_> = d
        .activity
        .iter()
        .filter(|row| row.calls > 0)
        .filter_map(|row| NaiveDate::parse_from_str(&row.date, "%Y-%m-%d").ok())
        .collect();
    let (first, last) = (days.iter().min()?, days.iter().max()?);
    let end = last.format("%-d %b %Y");
    let same = |part: &str| first.format(part).to_string() == last.format(part).to_string();
    let start = if first == last {
        return Some(end.to_string());
    } else if same("%Y %m") {
        first.format("%-d")
    } else if same("%Y") {
        first.format("%-d %b")
    } else {
        first.format("%-d %b %Y")
    };
    Some(format!("{start} – {end}"))
}

fn scene(d: &ReportDataset, l: &Layout, faces: &str) -> String {
    let c = &copy().reports;
    let s = &d.summary;
    let (w, h) = (f64::from(l.pixels.0), f64::from(l.pixels.1));
    let height = h * WIDTH / w;
    let right = WIDTH - l.left;
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {WIDTH} {height}" role="img"><title>{} · {}</title>"##,
        escape_html(&c.brand),
        escape_html(&d.metadata.period)
    );
    if !faces.is_empty() {
        let _ = write!(out, "<style>{faces}</style>");
    }
    let _ = write!(
        out,
        r#"<rect width="{WIDTH}" height="{height}" fill="{}"/>"#,
        NIGHT.surface
    );
    match Landscape::new(&d.landscape, l.frame) {
        Some(land) => {
            out.push_str(&land.geometry());
            out.push_str(&land.paint(&NIGHT));
            axis(&mut out, d, l, &land);
        }
        None => text(
            &mut out,
            WIDTH / 2.,
            (l.frame.base + l.frame.top) / 2.,
            &c.empty,
            Text {
                size: l.label.1,
                color: NIGHT.muted,
                anchor: "middle",
                ..BODY
            },
        ),
    }

    let (top, size) = l.brand;
    let _ = write!(
        out,
        r#"<g transform="translate({} {top}) scale({:.4})">{}</g>"#,
        l.left,
        size / 420.,
        brand_bars(0)
    );
    text(
        &mut out,
        l.left + size * 1.6,
        top + size,
        &c.brand,
        Text {
            size,
            bold: true,
            ..BODY
        },
    );
    // A banner for one project says so, but never says which.
    let mut scope = vec![d.metadata.period.clone()];
    if d.metadata.sample_note.is_some() {
        scope.insert(0, c.sample_data.clone());
    }
    if d.metadata.project != c.all_projects {
        scope.push(c.one_project.clone());
    }
    let small = Text {
        size: size * 0.68,
        color: NIGHT.muted,
        anchor: "end",
        ..BODY
    };
    scope.extend(dates(d));
    text(
        &mut out,
        right,
        top + size * 0.96,
        &scope.join("  ·  "),
        small,
    );

    // The headline is always the measure drawn in the landscape.
    let spent = s.cost_usd > 0.;
    let (label, value) = if spent {
        (&copy().desktop.estimated, s.cost.clone())
    } else {
        (&c.calls, format_int(s.calls))
    };
    let (y, size) = l.label;
    text(
        &mut out,
        l.left,
        y,
        label,
        Text {
            size,
            color: NIGHT.muted,
            ..BODY
        },
    );
    let (y, size) = l.headline;
    let room = if l.frame.shelf.0 > 0. {
        l.frame.shelf.0
    } else {
        right
    } - l.left;
    let size = size.min(room / (0.525 * value.chars().count().max(1) as f64));
    let (whole, decimals) = split_amount(&value);
    let _ = write!(
        out,
        r#"<text x="{:.1}" y="{y}" font-family="{MONO}" font-size="{size:.1}" letter-spacing="{:.2}" fill="{}">{}<tspan fill="{}">{}</tspan></text>"#,
        l.left - size * 0.045,
        size * -0.075,
        NIGHT.ink,
        escape_html(whole),
        NIGHT.faint,
        escape_html(decimals)
    );

    let _ = write!(
        out,
        r#"<path d="M0 {y}H{WIDTH}" stroke="{}" stroke-width="1.5"/>"#,
        NIGHT.line,
        y = l.frame.floor + l.axis.1 * 0.7
    );
    stats(&mut out, d, l, spent);
    if let Some(y) = l.leaders.filter(|_| spent) {
        let half = (right - l.left) / 2.;
        for (i, (label, rows)) in [(&c.top_model, models(d)), (&c.top_tool, tools(d))]
            .into_iter()
            .enumerate()
        {
            let Some(row) = rows.first().filter(|row| row.amount > 0.) else {
                continue;
            };
            let x = l.left + half * i as f64;
            let (name, small) = (l.label.1 * 1.1, l.label.1 * 0.8);
            text(
                &mut out,
                x,
                y,
                label,
                Text {
                    size: small,
                    color: NIGHT.muted,
                    ..BODY
                },
            );
            let _ = write!(
                out,
                r#"<text x="{x}" y="{:.1}" font-family="{SANS}" font-weight="700" font-size="{name:.1}" fill="{}">{}<tspan font-family="{MONO}" font-weight="400" fill="{}" dx="{:.1}">{}</tspan></text>"#,
                y + name * 1.35,
                NIGHT.ink,
                escape_html(&truncate_middle(&row.name, 22)),
                NIGHT.accent(),
                name * 0.45,
                escape_html(&share(row.amount, s.cost_usd))
            );
        }
    }
    out.push_str("</svg>");
    out
}

fn stats(out: &mut String, d: &ReportDataset, l: &Layout, spent: bool) {
    let c = &copy().reports;
    let s = &d.summary;
    let days = d.activity.iter().filter(|row| row.calls > 0).count();
    let mut rows = vec![(format_compact_u64(s.total_tokens), &c.tokens)];
    if spent {
        rows.push((format_int(s.calls), &c.calls));
    }
    rows.push((format_int(s.sessions), &c.sessions));
    // A rolling day always touches one or two dates, which says nothing.
    if days > 2 {
        rows.push((days.to_string(), &c.active));
    }
    rows.push((s.cache_hit_rate.clone(), &c.cache));
    rows.truncate(4);
    let (y, size, columns, drop) = l.stats;
    let width = (WIDTH - 2. * l.left) / columns as f64;
    let longest = rows
        .iter()
        .map(|(value, _)| value.chars().count())
        .max()
        .unwrap_or(1);
    let size = size.min((width - 32.) / (0.6 * longest as f64));
    for (i, (value, label)) in rows.iter().enumerate() {
        let x = l.left + width * (i % columns) as f64;
        let y = y + drop * (i / columns) as f64;
        text(
            out,
            x,
            y,
            value,
            Text {
                size,
                mono: true,
                ..BODY
            },
        );
        text(
            out,
            x,
            y + l.label.1 * 1.35,
            label,
            Text {
                size: l.label.1 * 0.84,
                color: NIGHT.muted,
                ..BODY
            },
        );
    }
}

fn axis(out: &mut String, d: &ReportDataset, l: &Layout, land: &Landscape) {
    let accent = NIGHT.accent();
    let surface = NIGHT.surface;
    let (baseline, size) = l.axis;
    for i in land.ticks(size * 5.4) {
        let peak = i == land.peak;
        text(
            out,
            land.points[i].0,
            baseline,
            &bucket_label(&d.landscape[i].start),
            Text {
                size,
                color: if peak { accent } else { NIGHT.muted },
                anchor: "middle",
                bold: peak,
                ..BODY
            },
        );
    }
    let row = &d.landscape[land.peak];
    let (x, y) = land.points[land.peak];
    let (half, room) = l.frame.pin;
    let centre = x.clamp(half + 24., WIDTH - half - 24.);
    let tall = size * 2.2;
    let top = y - room;
    let _ = write!(
        out,
        r#"<path d="M{x:.1} {y:.1}V{:.1}" stroke="{}" stroke-width="1.5" stroke-dasharray="6 6" opacity=".6"/><circle cx="{x:.1}" cy="{y:.1}" r="{:.1}" fill="{accent}" opacity=".25"/><path d="M{x:.1} {y:.1}V{:.1}" stroke="{accent}" stroke-width="2.5"/><circle cx="{x:.1}" cy="{y:.1}" r="{:.1}" fill="{accent}" stroke="{surface}" stroke-width="4"/><rect x="{:.1}" y="{top:.1}" width="{:.1}" height="{tall:.1}" rx="9" fill="{surface}" stroke="{accent}" stroke-opacity=".6" stroke-width="2"/>"#,
        baseline - size * 1.1,
        NIGHT.muted,
        size * 0.86,
        top + tall,
        size * 0.46,
        centre - half,
        half * 2.
    );
    for (x, value, mono) in [
        (centre - half + size, bucket_label(&row.start), false),
        (centre + half - size, readout(row, land.calls), true),
    ] {
        text(
            out,
            x,
            top + tall / 2. + size * 0.36,
            &value,
            Text {
                size,
                color: if mono { NIGHT.ink } else { NIGHT.muted },
                anchor: if mono { "end" } else { "start" },
                mono,
                ..BODY
            },
        );
    }
}
