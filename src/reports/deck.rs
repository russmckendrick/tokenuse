use super::escape_html as esc;
use super::summary::{domain, kpis, landscape, peaks};
use super::*;

pub(super) fn build_html_report(d: &ReportDataset) -> String {
    document(d, false)
}
pub(super) fn write_pdf_report(path: &Path, d: &ReportDataset) -> Result<()> {
    let bytes = Engine::builder()
        .page_size(PageSize::A4)
        .landscape(true)
        .margin(Margin::uniform_mm(10.0))
        .title(report_title(d))
        .build()
        .render(&document(d, true))
        .wrap_err("render report PDF")?;
    fs::write(path, bytes).wrap_err_with(|| format!("write {}", path.display()))
}

fn document(d: &ReportDataset, pdf: bool) -> String {
    let c = &copy().reports;
    let mut out = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{}</title><style>{}"#,
        esc(&report_title(d)),
        include_str!("deck.css")
    );
    // Fulgur evaluates screen media, so supply print sizing unconditionally there.
    if !pdf {
        out.push_str("@media print {");
    }
    out.push_str(include_str!("print.css"));
    if !pdf {
        out.push('}');
    }
    out.push_str("</style></head><body><main>");
    page(&mut out, d, "overview", &c.overview, 1);
    overview(&mut out, d, pdf);
    footer(&mut out, d);
    page(&mut out, d, "activity", &c.activity, 2);
    activity(&mut out, d);
    footer(&mut out, d);
    page(&mut out, d, "breakdown", &c.breakdown, 3);
    breakdown(&mut out, d);
    footer(&mut out, d);
    let trace = d.metadata.sample_note.is_none() && d.summary.cost_usd > 0.;
    if trace {
        page(&mut out, d, "trace", &c.trace, 4);
        super::trace::draw(&mut out, d);
        out.push_str(r#"<div class="four stats">"#);
        for (title, rows) in [
            (&c.project_share, projects(d)),
            (&c.model_share, models(d)),
            (&c.tools, spend(&d.tools)),
            (&c.tasks, spend(&d.task_categories)),
        ] {
            if let Some(row) = rows.first() {
                fact(
                    &mut out,
                    title,
                    &format!("{:.1}%", 100. * ratio(row.amount, d.summary.cost_usd)),
                    &row.name,
                );
            }
        }
        out.push_str("</div>");
        footer(&mut out, d);
    }
    for (i, limits) in d.limits_latest.chunks(6).enumerate() {
        page(&mut out, d, "limits", &c.usage, i + 4 + usize::from(trace));
        quota(&mut out, limits);
        footer(&mut out, d);
    }
    out.push_str("</main></body></html>");
    out
}
fn page(out: &mut String, d: &ReportDataset, id: &str, title: &str, n: usize) {
    let m = &d.metadata;
    let _ = write!(
        out,
        r#"<section data-report-page="{id}"><header><div class="wordmark"><svg width="22" height="28" viewBox="0 0 440 560" aria-hidden="true" xmlns="http://www.w3.org/2000/svg">{}</svg><b>{}</b></div><h1><em>{n:02}</em>{}</h1><span title="{}">{}　/　{}</span></header>"#,
        brand_bars(n),
        esc(&copy().reports.brand),
        esc(title),
        esc(&m.project),
        esc(&m.period),
        esc(&truncate_middle(&m.project, 46))
    );
}
fn footer(out: &mut String, d: &ReportDataset) {
    let c = &copy().reports;
    let m = &d.metadata;
    let _ = write!(
        out,
        "<footer><span>{}　·　{}　·　{} {}</span><span>{} {}　/　{}</span></footer></section>",
        esc(&m.source),
        esc(&m.currency),
        esc(&c.redaction),
        esc(redaction_label(d)),
        esc(&c.generated),
        esc(&m.generated_at),
        esc(&m.report_id)
    );
}
fn fact(out: &mut String, label: &str, value: &str, detail: &str) {
    let _ = write!(
        out,
        r#"<div class="fact"><small>{}</small><strong>{}</strong><span title="{}">{}</span></div>"#,
        esc(label),
        esc(value),
        esc(detail),
        esc(&truncate_middle(detail, 29))
    );
}
fn overview(out: &mut String, d: &ReportDataset, pdf: bool) {
    let c = &copy().reports;
    out.push_str(r#"<div class="hero">"#);
    for (name, v) in kpis(d) {
        let class = if v.chars().count() > 10 { "long" } else { "" };
        let _ = write!(
            out,
            r#"<div class="fact {class}"><small>{}</small><strong>{}</strong></div>"#,
            esc(name),
            esc(&v)
        );
    }
    out.push_str("</div>");
    let (a, b) = domain(d);
    let (cost, calls) = peaks(d);
    let _ = write!(
        out,
        r#"<div class="caption"><h2>{}</h2><span>{}</span></div>"#,
        esc(&c.pulse),
        esc(&c.pulse_legend)
    );
    if d.pulse.is_empty() {
        let _ = write!(out, r#"<p class="empty">{}</p>"#, esc(&c.empty));
    } else {
        for light in [true, false] {
            if !light && pdf {
                continue;
            }
            let _ = write!(
                out,
                r#"<svg class="pulse {}" viewBox="0 0 1440 264" width="1440" height="264" role="img" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><title>{}</title>{}"#,
                if light { "day" } else { "night" },
                esc(&c.pulse_legend),
                landscape(d, light)
            );
            if !pdf {
                let width = 1440. / d.pulse.len() as f64;
                for (i, p) in d.pulse.iter().enumerate() {
                    let _ = write!(
                        out,
                        r#"<rect x="{}" width="{width}" height="264" fill="transparent"><title>{} · {} · {} {}</title></rect>"#,
                        i as f64 * width,
                        esc(&p.start),
                        esc(&p.cost),
                        format_int(p.calls),
                        esc(&c.calls)
                    );
                }
            }
            out.push_str("</svg>");
        }
        let _ = write!(
            out,
            r#"<div class="axis"><span>{}</span><b>{}　↑ {}　↓ {} {}</b><span>{}</span></div>"#,
            esc(&a),
            esc(&c.peak),
            esc(&cost),
            calls,
            esc(&c.calls),
            esc(&b)
        );
    }
    let _ = write!(out, r#"<h2>{}</h2><div class="mix">"#, esc(&c.mix));
    for (_, v) in token_mix(&d.summary) {
        let _ = write!(
            out,
            r#"<i style="width:{:.5}%"></i>"#,
            100. * ratio(v as f64, d.summary.total_tokens as f64)
        );
    }
    out.push_str(r#"</div><div class="four mix-values">"#);
    for (name, v) in token_mix(&d.summary) {
        fact(out, name, &format_int(v), "");
    }
    out.push_str("</div>");
    if !d.metadata.fallback_priced_models.is_empty() {
        let _ = write!(
            out,
            "<p class=\"warn\">{}　{}</p>",
            esc(&c.limited),
            d.metadata.fallback_priced_models.len()
        );
    }
    if let Some(note) = &d.metadata.sample_note {
        let _ = write!(out, "<p>{}</p>", esc(note));
    }
    if d.activity.iter().map(|p| p.calls).sum::<u64>() < d.summary.calls
        && d.metadata.sample_note.is_none()
    {
        let _ = write!(out, "<p>{}</p>", esc(&c.note));
    }
}
fn activity(out: &mut String, d: &ReportDataset) {
    let c = &copy().reports;
    let s = &d.summary;
    let days = d.activity.iter().filter(|p| p.calls > 0).count();
    let dated = d.activity.iter().map(|p| p.calls).sum::<u64>();
    let busy = d
        .activity
        .iter()
        .filter(|p| p.calls > 0)
        .max_by_key(|p| p.calls);
    out.push_str(r#"<div class="four stats">"#);
    fact(out, &c.active, &days.to_string(), "");
    fact(
        out,
        &c.busiest,
        busy.map_or("—", |p| &p.date),
        &busy
            .map(|p| format!("{} {}", format_int(p.calls), c.calls))
            .unwrap_or_default(),
    );
    fact(
        out,
        &c.per_day,
        &if days > 0 {
            format!("{:.1}", dated as f64 / days as f64)
        } else {
            "—".into()
        },
        "",
    );
    fact(
        out,
        &c.average,
        s.avg_session_cost.as_deref().unwrap_or("—"),
        "",
    );
    out.push_str("</div>");
    if let Some(note) = &d.metadata.sample_note {
        // Samples have dated aggregate rows, but no per-call time or session
        // evidence for the live work-hours matrix or overlap metrics.
        let _ = write!(
            out,
            r#"<div class="caption"><h2>{}</h2><small>{} · {}</small></div>"#,
            esc(&c.activity),
            esc(&c.calls),
            esc(&c.spend)
        );
        let peak = d.activity.iter().map(|r| r.calls).max().unwrap_or_default();
        for r in &d.activity {
            let _ = write!(
                out,
                r#"<div class="rank"><i style="width:{:.4}%"></i><span>{}</span><b>{}　·　{}</b></div>"#,
                100. * ratio(r.calls as f64, peak as f64),
                esc(&r.date),
                format_int(r.calls),
                esc(&r.cost)
            );
        }
        let _ = write!(out, "<p>{}</p>", esc(note));
        return;
    }
    let _ = write!(
        out,
        r#"<div class="caption"><h2>{}</h2><span>{}</span></div>"#,
        esc(&c.hours),
        esc(&c.local)
    );
    if d.work_hours.is_empty() {
        let _ = write!(out, "<p>{}</p>", esc(&c.no_data));
    } else {
        let mut matrix = [[0; 24]; 7];
        for row in &d.work_hours {
            matrix[row.weekday as usize - 1][row.hour as usize] = row.calls;
        }
        let max = d.work_hours.iter().map(|p| p.calls).max().unwrap_or(0);
        out.push_str(r#"<table class="matrix"><thead><tr><th></th>"#);
        for h in 0..24 {
            let _ = write!(out, "<th>{h:02}</th>");
        }
        out.push_str("</tr></thead><tbody>");
        for (day, hours) in matrix.iter().enumerate() {
            let weekday = esc(&copy().export.calendar_weekdays[day]);
            let _ = write!(out, "<tr><th>{weekday}</th>");
            for (h, v) in hours.iter().enumerate() {
                let intensity = (ratio(*v as f64, max as f64).sqrt() * 5.).ceil() as u8;
                let _ = write!(
                    out,
                    r#"<td class="l{intensity}" title="{weekday} {h:02} · {v} {}"></td>"#,
                    esc(&c.calls)
                );
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table>");
        let _ = write!(
            out,
            r#"<div class="key"><small>{}</small><i class="l1"></i><i class="l2"></i><i class="l3"></i><i class="l4"></i><i class="l5"></i><small>{} · {}</small></div>"#,
            esc(&c.low),
            esc(&c.high),
            format_int(max)
        );
    }
    out.push_str(r#"<div class="four stats">"#);
    let p = s.parallel.as_ref();
    for (name, v) in [
        (&c.measured, p.map(|v| v.active_minutes)),
        (&c.parallel, p.map(|v| v.peak_sessions)),
        (&c.overlap, p.map(|v| v.overlap_minutes)),
    ] {
        fact(
            out,
            name,
            &v.map(format_int).unwrap_or_else(|| "—".into()),
            "",
        );
    }
    fact(out, &c.overlap_cost, p.map_or("—", |v| &v.cost), "");
    out.push_str(r#"</div><div class="four">"#);
    fact(
        out,
        &c.lines,
        &s.ai_lines.map(format_int).unwrap_or_else(|| "—".into()),
        "",
    );
    fact(out, &c.reasoning, &format_int(s.reasoning_tokens), "");
    fact(out, &c.search, &format_int(s.web_search_requests), "");
    fact(
        out,
        &c.limited,
        &d.metadata.fallback_priced_models.len().to_string(),
        "",
    );
    let _ = write!(out, "</div><p>{}</p>", esc(&c.coverage));
}
fn breakdown(out: &mut String, d: &ReportDataset) {
    let c = &copy().reports;
    out.push_str(r#"<div class="ranks">"#);
    let mut commands = counts(&d.commands);
    for row in &mut commands {
        if let Some(basename) = row.name.rsplit(['/', '\\']).next() {
            row.name = basename.to_owned();
        }
    }
    for (name, measure, rows) in [
        (&c.top_projects, &c.spend, projects(d)),
        (&c.top_models, &c.spend, models(d)),
        (&c.top_sessions, &c.spend, sessions(d)),
        (&c.tasks, &c.spend, spend(&d.task_categories)),
        (&c.tools, &c.spend, spend(&d.tools)),
        (&c.core, &c.invocations, counts(&d.core_tools)),
        (&c.commands, &c.invocations, commands),
        (&c.servers, &c.invocations, counts(&d.mcp_servers)),
    ] {
        let _ = write!(
            out,
            r#"<article><div class="caption"><h2>{}</h2><small>{}</small></div>"#,
            esc(name),
            esc(measure)
        );
        if rows.is_empty() {
            let _ = write!(
                out,
                "<p>{}</p>",
                esc(if name == &c.commands && d.metadata.redacted {
                    &c.redacted
                } else {
                    &c.no_data
                })
            );
        }
        for r in rows.iter().take(4) {
            let _ = write!(
                out,
                r#"<div class="rank"><i style="width:{:.4}%"></i><span title="{}">{}</span><b>{}</b></div>"#,
                ratio(r.amount, rows[0].amount) * 100.,
                esc(&r.name),
                esc(&truncate_middle(&r.name, 36)),
                esc(&r.value)
            );
        }
        out.push_str("</article>");
    }
    out.push_str("</div>");
}
fn quota(out: &mut String, limits: &[ReportLimitLatest]) {
    let c = &copy().reports;
    let _ = write!(out, r#"<p>{}</p><div class="gauges">"#, esc(&c.account));
    let mut windows: Vec<_> = limits
        .iter()
        .flat_map(|l| {
            [
                (&c.primary, l.primary_used_percent),
                (&c.secondary, l.secondary_used_percent),
            ]
            .into_iter()
            .filter_map(move |(label, p)| p.map(|v| (l, label, v)))
        })
        .collect();
    windows.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (l, label, v) in windows.iter().take(4) {
        let color = if *v > 88. {
            "#c22458"
        } else if *v >= 60. {
            "#df8528"
        } else {
            "#00a485"
        };
        let filled = v.clamp(0., 100.) * std::f64::consts::PI;
        let _ = write!(
            out,
            r##"<div><svg viewBox="0 0 140 140" width="140" height="140" xmlns="http://www.w3.org/2000/svg"><circle cx="70" cy="70" r="50" stroke="#93919d" stroke-opacity=".2" fill="none" stroke-width="13"/><circle cx="70" cy="70" r="50" stroke="{color}" stroke-width="13" fill="none" stroke-dasharray="{filled:.4} 315" transform="rotate(-90 70 70)"/></svg><strong>{v:.1}%</strong><b>{} · {}</b><small>{}</small></div>"##,
            esc(&l.tool),
            esc(label),
            esc(&truncate_middle(&l.limit_name, 23))
        );
    }
    out.push_str("</div><table class=\"quota\"><thead><tr>");
    for h in [&c.tools, &c.observed, &c.primary, &c.secondary, &c.credits] {
        let _ = write!(out, "<th>{}</th>", esc(h));
    }
    out.push_str("</tr></thead><tbody>");
    for l in limits {
        let _ = write!(
            out,
            "<tr><td>{} · {}</td><td>{}</td>",
            esc(&l.tool),
            esc(&truncate_middle(
                if l.limit_name.is_empty() {
                    &l.limit_id
                } else {
                    &l.limit_name
                },
                24
            )),
            esc(&l.observed_at)
        );
        for v in [l.primary_used_percent, l.secondary_used_percent] {
            if let Some(v) = v {
                let tone = if v > 88. {
                    "danger"
                } else if v >= 60. {
                    "warn"
                } else {
                    "good"
                };
                let _ = write!(
                    out,
                    r#"<td class="{tone}">{v}%<div><i style="width:{}%"></i></div></td>"#,
                    v.clamp(0., 100.)
                );
            } else {
                out.push_str("<td>—</td>");
            }
        }
        let _ = write!(
            out,
            "<td>{}</td></tr>",
            l.credits_balance
                .map(|v| v.to_string())
                .unwrap_or_else(|| "—".into())
        );
    }
    out.push_str("</tbody></table>");
}
