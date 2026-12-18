//! Two adjacent spend projections. Only the tool column is shared:
//! a ribbon ends there and does not imply a project-to-model attribution.
use super::*;

// Match desktop/src/charts/colors.ts regardless of the sort order.
fn tool_tone(label: &str) -> &'static str {
    match label {
        l if l == tool_short_label("codex") => "#ff9259",
        l if l == tool_short_label("claude-code") => "#dc91ea",
        l if l == tool_short_label("copilot") => "#72deb1",
        l if l == tool_short_label("gemini") => "#68d4d2",
        l if l == tool_short_label("muse-code") => "#ffc075",
        _ => "#9e9cff",
    }
}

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
    let gap = (380. - scale * total) / count.max(1) as f64;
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
    let tools: Vec<_> = spend(&d.tools)
        .into_iter()
        .filter(|t| t.amount > 0.)
        .collect();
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
    let scale = (380. - 36. * tools.len() as f64).min(260.) / total;
    let centres_tool = centres(tools.iter().map(|t| t.amount), tools.len(), scale, total);
    let _ = write!(
        out,
        r#"<div class="flow"><div class="caption"><h2>{}</h2><h2>{}</h2><h2>{}</h2></div><svg xmlns="http://www.w3.org/2000/svg" width="1000" height="380" font-family="Arial, sans-serif" viewBox="0 0 1000 380" role="img"><title>{}</title>"#,
        escape_html(&c.sheet_projects),
        escape_html(&c.tools),
        escape_html(&c.sheet_models),
        escape_html(&c.trace)
    );
    for (i, t) in tools.iter().enumerate() {
        let y = centres_tool[i].clamp(16., 364.);
        let color = tool_tone(&t.name);
        let _ = write!(
            out,
            r#"<defs><linearGradient id="band{i}"><stop stop-color="{color}" stop-opacity=".36"/><stop offset=".5" stop-color="{color}" stop-opacity=".95"/><stop offset="1" stop-color="{color}" stop-opacity=".36"/></linearGradient></defs><text x="500" y="{:.1}" text-anchor="middle" font-size="15" font-weight="bold">{}</text><text x="500" y="{:.1}" text-anchor="middle" font-size="13">{:.1}%</text>"#,
            y - 2.,
            escape_html(&t.name),
            y + 14.,
            100. * ratio(t.amount, total)
        );
    }
    for (index, side) in [left, right].iter().enumerate() {
        let ys = centres(side.iter().map(|g| g.total), side.len(), scale, total);
        let mut offsets: Vec<_> = tools
            .iter()
            .zip(&centres_tool)
            .map(|(t, y)| y - t.amount * scale / 2.)
            .collect();
        let (x, end, tx, anchor) = if index == 0 {
            (174, 439, 162, "end")
        } else {
            (826, 561, 838, "start")
        };
        let mid = (x + end) / 2;
        for (j, g) in side.iter().enumerate() {
            let centre = ys[j];
            let mut y = centre - g.total * scale / 2.;
            let label = centre.clamp(14., 375.);
            let _ = write!(
                out,
                r#"<text x="{tx}" y="{:.1}" text-anchor="{anchor}" font-size="14"><title>{}</title>{}</text>"#,
                label + 4.,
                escape_html(g.name),
                escape_html(&truncate_middle(g.name, 19))
            );
            for (i, amount) in g.amounts.iter().enumerate() {
                if *amount <= 0. {
                    continue;
                }
                let h = amount * scale;
                let z = offsets[i];
                let _ = write!(
                    out,
                    r#"<path fill="url(#band{i})" d="M{x} {y:.3} C{mid} {y:.3} {mid} {z:.3} {end} {z:.3} v{h:.3} C{mid} {b:.3} {mid} {a:.3} {x} {a:.3}Z"><title>{} · {} · {:.2}%</title></path>"#,
                    escape_html(g.name),
                    escape_html(&tools[i].name),
                    100. * ratio(*amount, total),
                    a = y + h,
                    b = z + h
                );
                offsets[i] += h;
                y += h;
            }
        }
    }
    out.push_str("</svg></div>");
    let _ = write!(out, "<p>{}</p>", escape_html(&c.trace_note));
}
