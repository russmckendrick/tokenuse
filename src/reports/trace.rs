//! Two adjacent spend projections. Only the tool column is shared:
//! a ribbon ends there and does not imply a project-to-model attribution.
use super::summary::share;
use super::theme::{Tone, DAY};
use super::*;

const HEIGHT: f64 = 440.;
/// Ribbon edges: project side, tool column, and their mirror image.
const EDGES: [(f64, f64); 2] = [(214., 430.), (786., 570.)];

struct Group<'a> {
    name: &'a str,
    amounts: Vec<f64>,
    total: f64,
}
fn groups<'a>(
    rows: impl Iterator<Item = (&'a str, &'a str, f64)>,
    tools: &[Rank],
) -> Vec<Group<'a>> {
    let mut map = BTreeMap::new();
    for (name, tool, value) in rows {
        if value <= 0. {
            continue;
        }
        let Some(index) = tools.iter().position(|t| t.name == tool) else {
            continue;
        };
        let g = map.entry(name).or_insert_with(|| Group {
            name,
            amounts: vec![0.; tools.len()],
            total: 0.,
        });
        g.amounts[index] += value;
        g.total += value;
    }
    let mut result: Vec<_> = map.into_values().collect();
    result.sort_by(|a, b| b.total.total_cmp(&a.total));
    if result.len() > 7 {
        let mut other = Group {
            name: &copy().reports.other,
            amounts: vec![0.; tools.len()],
            total: 0.,
        };
        for g in result.drain(6..) {
            other.total += g.total;
            for (total, v) in other.amounts.iter_mut().zip(g.amounts) {
                *total += v;
            }
        }
        result.push(other);
    }
    result
}

fn centres(amounts: impl Iterator<Item = f64>, count: usize, scale: f64, total: f64) -> Vec<f64> {
    let gap = (HEIGHT - scale * total) / count.max(1) as f64;
    let mut y = gap / 2.;
    amounts
        .map(|v| {
            let mid = y + v * scale / 2.;
            y += v * scale + gap;
            mid
        })
        .collect()
}

pub(super) fn draw(out: &mut String, d: &ReportDataset) {
    let c = &copy().reports;
    let tools: Vec<_> = tools(d).into_iter().filter(|t| t.amount > 0.).collect();
    let total = tools.iter().map(|r| r.amount).sum::<f64>();
    if total <= 0. {
        return;
    }
    let left = groups(
        d.project_tools
            .iter()
            .map(|r| (r.project.as_str(), r.tool.as_str(), r.cost_usd)),
        &tools,
    );
    let right = groups(
        d.models
            .iter()
            .map(|r| (r.model.as_str(), r.tool.as_str(), r.cost_usd)),
        &tools,
    );
    // Reserve room for two lines even when a tool has a tiny share.
    let scale = (HEIGHT - 38. * tools.len() as f64).clamp(40., 270.) / total;
    let centres_tool = centres(tools.iter().map(|t| t.amount), tools.len(), scale, total);
    let _ = write!(
        out,
        r#"<div class="caption"><h2>{}</h2><h2>{}</h2><h2>{}</h2></div><div class="scroll"><div class="flow"><svg xmlns="http://www.w3.org/2000/svg" width="1000" height="{HEIGHT}" viewBox="0 0 1000 {HEIGHT}" role="img"><title>{}</title>"#,
        escape_html(&c.sheet_projects),
        escape_html(&c.tools),
        escape_html(&c.sheet_models),
        escape_html(&c.trace)
    );
    let mut labels = String::new();
    let mut label = |class: &str, y: f64, body: String| {
        let _ = write!(
            labels,
            r#"<div class="{class}" style="top:{:.2}%">{body}</div>"#,
            100. * y / HEIGHT
        );
    };
    for (t, y) in tools.iter().zip(&centres_tool) {
        label(
            "tool",
            y.clamp(18., HEIGHT - 18.),
            format!(
                "<b>{}</b><em>{}</em>",
                escape_html(&t.name),
                escape_html(&share(t.amount, total))
            ),
        );
    }
    for (index, side) in [left, right].iter().enumerate() {
        let ys = centres(side.iter().map(|g| g.total), side.len(), scale, total);
        let mut offsets: Vec<_> = tools
            .iter()
            .zip(&centres_tool)
            .map(|(t, y)| y - t.amount * scale / 2.)
            .collect();
        let (x, end) = EDGES[index];
        let mid = (x + end) / 2.;
        for (g, centre) in side.iter().zip(ys) {
            let mut y = centre - g.total * scale / 2.;
            let name = format!(
                r#"<span title="{}">{}</span>"#,
                escape_html(g.name),
                escape_html(&truncate_middle(g.name, 19))
            );
            let part = format!("<em>{}</em>", escape_html(&share(g.total, total)));
            let (class, body) = if index == 0 {
                ("left", format!("{name} \u{a0}{part}"))
            } else {
                ("right", format!("{part} \u{a0}{name}"))
            };
            label(class, centre.clamp(10., HEIGHT - 10.), body);
            for (i, amount) in g.amounts.iter().enumerate() {
                if *amount <= 0. {
                    continue;
                }
                let h = amount * scale;
                let z = offsets[i];
                let tone = Tone::tool(&tools[i].name);
                let _ = write!(
                    out,
                    r#"<g class="strand {}" color="{}" fill="none" stroke="currentColor"><title>{} · {} · {:.2}%</title><path fill="currentColor" fill-opacity=".17" stroke="none" d="M{x} {y:.2}C{mid} {y:.2} {mid} {z:.2} {end} {z:.2}v{h:.2}C{mid} {b:.2} {mid} {a:.2} {x} {a:.2}Z"/>"#,
                    tone.class(),
                    tone.color(&DAY),
                    escape_html(g.name),
                    escape_html(&tools[i].name),
                    100. * ratio(*amount, total),
                    a = y + h,
                    b = z + h
                );
                // The app's Trace draws each connection as fine threads. They
                // stay inside the band, which carries the measured width.
                let threads = ((h / 4.) as usize).min(18);
                for n in 0..=threads {
                    let shift = if threads == 0 {
                        h / 2.
                    } else {
                        h * n as f64 / threads as f64
                    };
                    let edge = n == 0 || n == threads;
                    let _ = write!(
                        out,
                        r#"<path stroke-width="{}" stroke-opacity="{:.2}" d="M{x} {a:.2}C{mid} {a:.2} {mid} {b:.2} {end} {b:.2}"/>"#,
                        if edge { 1.05 } else { 0.72 },
                        if edge {
                            0.9
                        } else {
                            0.42 + (n as f64 * 8.).cos() * 0.2
                        },
                        a = y + shift,
                        b = z + shift
                    );
                }
                out.push_str("</g>");
                offsets[i] += h;
                y += h;
            }
        }
    }
    let _ = write!(
        out,
        "</svg>{labels}</div></div><p>{}</p>",
        escape_html(&c.trace_note)
    );
}
