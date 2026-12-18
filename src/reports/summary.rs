//! A single vector master for the share image, PNG and report landscapes.
use super::*;
use resvg::{tiny_skia, usvg};

const UI: &str = "Inter, Helvetica Neue, Arial, Liberation Sans, DejaVu Sans, sans-serif";
const MONO: &str = "JetBrains Mono, Menlo, Consolas, Liberation Mono, DejaVu Sans Mono, monospace";
const INK: &str = "#faf8f4";
const SUB: &str = "#b3b1bc";
const WARM: &str = "#ff9259";
const COOL: &str = "#68d4d2";
const MIX: [&str; 4] = ["#9e9cff", "#ff9259", "#68d4d2", "#dc91ea"];

pub(super) fn write_summary_svg(path: &Path, d: &ReportDataset) -> Result<()> {
    fs::write(path, summary_svg(d)).wrap_err_with(|| format!("write {}", path.display()))
}
pub(super) fn write_summary_png(path: &Path, d: &ReportDataset) -> Result<()> {
    fs::write(path, png(d, 2)?).wrap_err_with(|| format!("write {}", path.display()))
}
pub(super) fn png(d: &ReportDataset, scale: u32) -> Result<Vec<u8>> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(&summary_svg(d), &options).wrap_err("parse report image")?;
    let mut surface = tiny_skia::Pixmap::new(1600 * scale, 900 * scale)
        .ok_or_else(|| color_eyre::eyre::eyre!("allocate report image"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale as f32, scale as f32),
        &mut surface.as_mut(),
    );
    surface.encode_png().wrap_err("encode report PNG")
}

pub(super) fn domain(d: &ReportDataset) -> (String, String) {
    let label = |p: &PulseBucket| p.start.chars().take(16).collect();
    (
        d.pulse.first().map(label).unwrap_or_default(),
        d.pulse.last().map(label).unwrap_or_default(),
    )
}
pub(super) fn peaks(d: &ReportDataset) -> (String, String) {
    let spend = d
        .pulse
        .iter()
        .max_by(|a, b| a.cost_usd.total_cmp(&b.cost_usd));
    (
        spend.map(|p| p.cost.clone()).unwrap_or_else(|| "—".into()),
        d.pulse
            .iter()
            .map(|p| p.calls)
            .max()
            .map(format_int)
            .unwrap_or_else(|| "—".into()),
    )
}

// Both ridges pass through the bucket centres. Horizontal Bezier tangents
// keep each segment monotone, including runs of empty hours.
pub(super) fn landscape(d: &ReportDataset, light: bool) -> String {
    let mut svg = String::new();
    let w = 1440.;
    let step = w / d.pulse.len().max(1) as f64;
    let ramps = if light {
        [
            ["#fc509d", "#bb36e3", "#4e52e5", "#bdccff"],
            ["#00b79e", "#06a8e5", "#175dd5", "#a9dfff"],
        ]
    } else {
        [
            ["#ffe1a5", "#ff612d", "#a73a77", "#372e66"],
            ["#d9ffef", "#1fd5df", "#4054ce", "#302858"],
        ]
    };
    let id = if light { "day" } else { "night" };
    for (i, colors) in ramps.iter().enumerate() {
        let values: Vec<_> = d
            .pulse
            .iter()
            .map(|p| if i == 0 { p.cost_usd } else { p.calls as f64 })
            .collect();
        let max = values.iter().copied().fold(0., f64::max);
        if max <= 0. {
            continue;
        }
        let amplitude = if i == 0 { -156. } else { 86. };
        let mut path = String::from("M0 0");
        for (n, v) in values.iter().enumerate() {
            let x = (n as f64 + 0.5) * step;
            let y = ratio(*v, max) * amplitude;
            let previous = if n == 0 {
                0.
            } else {
                ratio(values[n - 1], max) * amplitude
            };
            let middle = x - if n == 0 { step * 0.25 } else { step * 0.5 };
            let _ = write!(
                path,
                "C{middle:.2} {previous:.2} {middle:.2} {y:.2} {x:.2} {y:.2}"
            );
        }
        let end = w - step * 0.25;
        let last = ratio(*values.last().unwrap_or(&0.), max) * amplitude;
        let _ = write!(path, "C{end:.2} {last:.2} {end:.2} 0 1440 0");
        let [tip, high, mid, low] = colors;
        let ridge = if light { high } else { tip };
        let _ = write!(
            svg,
            r##"<defs><linearGradient id="{id}{i}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{amplitude}"><stop stop-color="{low}" stop-opacity=".2"/><stop offset=".28" stop-color="{mid}"/><stop offset=".76" stop-color="{high}"/><stop offset="1" stop-color="{tip}"/></linearGradient><path id="r{id}{i}" d="{path}"/></defs><g transform="translate(0 166)"><use xlink:href="#r{id}{i}" fill="url(#{id}{i})"/>"##
        );
        for j in 1..12 {
            let scale = j as f64 / 12.;
            let _ = write!(
                svg,
                r##"<use xlink:href="#r{id}{i}" transform="scale(1 {scale:.3})" fill="none" stroke="{ridge}" stroke-width="1.4" stroke-opacity=".28"/>"##
            );
        }
        let _ = write!(
            svg,
            r##"<use xlink:href="#r{id}{i}" stroke="{high}" stroke-width="7" stroke-opacity=".2" fill="none"/><use xlink:href="#r{id}{i}" stroke="{ridge}" stroke-width="2" fill="none"/></g>"##
        );
    }
    svg.push_str(r##"<path d="M0 166H1440" stroke="#93919d" stroke-opacity=".5"/>"##);
    svg
}

fn label(
    out: &mut String,
    (x, y): (i32, i32),
    text: &str,
    size: i32,
    color: &str,
    right: bool,
    mono: bool,
) {
    let family = if mono { MONO } else { UI };
    let anchor = if right { "end" } else { "start" };
    let weight = if size > 20 { 700 } else { 500 };
    let _ = write!(
        out,
        r#"<text x="{x}" y="{y}" fill="{color}" text-anchor="{anchor}" font-size="{size}" font-weight="{weight}" font-family="{family}">{}</text>"#,
        escape_html(text)
    );
}

pub(super) fn kpis(d: &ReportDataset) -> [(&'static str, String); 5] {
    let c = &copy().reports;
    let s = &d.summary;
    [
        (&c.cost, s.cost.clone()),
        (&c.calls, format_int(s.calls)),
        (&c.sessions, format_int(s.sessions)),
        (&c.tokens, format_compact_u64(s.total_tokens)),
        (&c.cache, s.cache_hit_rate.clone()),
    ]
}
pub(super) fn summary_svg(d: &ReportDataset) -> String {
    let c = &copy().reports;
    let m = &d.metadata;
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1600" height="900" viewBox="0 0 1600 900" role="img"><title>{}</title><defs><radialGradient id="sky"><stop stop-color="#262039"/><stop offset="1" stop-color="#101013"/></radialGradient></defs><rect width="1600" height="900" fill="#101013"/><rect x="0" y="154" width="1600" height="470" fill="url(#sky)"/>"##,
        escape_html(&report_title(d))
    );
    let _ = write!(
        out,
        r#"<g transform="translate(60 34) scale(.065)">{}</g>"#,
        brand_bars(0)
    );
    label(&mut out, (104, 63), &c.brand, 29, INK, false, false);
    label(
        &mut out,
        (312, 61),
        &format!("{}   /   {}", m.period, truncate_middle(&m.project, 32)),
        22,
        SUB,
        false,
        false,
    );
    label(
        &mut out,
        (1540, 60),
        &format!(
            "{}    ·    {}    ·    {} {}",
            m.source,
            m.currency,
            c.redaction,
            redaction_label(d)
        ),
        18,
        SUB,
        true,
        false,
    );
    for ((title, value), x) in kpis(d).iter().zip([60, 448, 726, 1000, 1320]) {
        label(
            &mut out,
            (x, 129),
            &title.to_uppercase(),
            16,
            SUB,
            false,
            false,
        );
        let size = if x == 60 { 50 } else { 38 };
        let width = if x == 60 { 530 } else { 340 };
        label(
            &mut out,
            (x, 187),
            value,
            size.min(width / value.chars().count().max(1) as i32),
            if x == 60 { WARM } else { INK },
            false,
            true,
        );
    }
    let (cost, calls) = peaks(d);
    label(&mut out, (60, 246), &c.pulse, 23, INK, false, false);
    label(
        &mut out,
        (1540, 245),
        &format!(
            "{}    ↑  {}  {}     ↓  {}  {}",
            c.peak, c.spend, cost, c.calls, calls
        ),
        18,
        SUB,
        true,
        true,
    );
    let _ = write!(
        out,
        r#"<g transform="translate(60 262) scale(1.02778 1)">{}</g>"#,
        landscape(d, false)
    );
    if d.pulse.is_empty() {
        label(&mut out, (595, 390), &c.empty, 24, SUB, false, false);
    }
    let (first, last) = domain(d);
    label(&mut out, (60, 543), &first, 17, SUB, false, true);
    label(&mut out, (1540, 543), &last, 17, SUB, true, true);
    let mut x = 60.;
    for (i, (name, value)) in token_mix(&d.summary).iter().enumerate() {
        let width = 1480. * ratio(*value as f64, d.summary.total_tokens as f64);
        let _ = write!(
            out,
            r#"<rect x="{x:.2}" y="571" width="{width:.2}" height="7" fill="{}"/>"#,
            MIX[i]
        );
        x += width;
        label(
            &mut out,
            (60 + i as i32 * 370, 610),
            &format!("{}    {}", name, format_compact_u64(*value)),
            18,
            MIX[i],
            false,
            true,
        );
    }
    for (i, (title, rows)) in [
        (&c.top_projects, projects(d)),
        (&c.top_models, models(d)),
        (&c.tasks, spend(&d.task_categories)),
    ]
    .iter()
    .enumerate()
    {
        let x = 60 + 510 * i as i32;
        label(&mut out, (x, 670), title, 23, INK, false, false);
        if rows.is_empty() {
            label(&mut out, (x, 720), &c.no_data, 18, SUB, false, false);
        }
        for (n, r) in rows.iter().take(4).enumerate() {
            let y = 712 + 36 * n as i32;
            let width = 458. * ratio(r.amount, rows[0].amount);
            let _ = write!(
                out,
                r##"<rect x="{x}" y="{}" width="{width:.2}" height="32" fill="#9e9cff" opacity=".11"/>"##,
                y - 23
            );
            let available = 419_usize.saturating_sub(r.value.chars().count() * 11);
            let max = available / if r.name.is_ascii() { 13 } else { 18 };
            label(
                &mut out,
                (x + 9, y),
                &truncate_middle(&r.name, max),
                18,
                INK,
                false,
                false,
            );
            label(&mut out, (x + 450, y), &r.value, 17, COOL, true, true);
        }
    }
    label(
        &mut out,
        (60, 871),
        &format!("{}  {}", c.generated, m.generated_at),
        16,
        SUB,
        false,
        true,
    );
    if !m.fallback_priced_models.is_empty() {
        label(
            &mut out,
            (1540, 871),
            &format!("{}  {}", c.limited, m.fallback_priced_models.len()),
            17,
            WARM,
            true,
            false,
        );
    }
    out.push_str("</svg>");
    out
}
