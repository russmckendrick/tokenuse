//! The report deck. HTML follows the reader's colour scheme; PDF renders the
//! same markup with the daylight theme and print sizes.
use super::charts::{
    pulse_geometry, pulse_paint, trend, Frame, Landscape, PIN, PIN_HALF, PULSE, WIDTH,
};
use super::escape_html as esc;
use super::summary::{readout, share, split_amount, stats, FOLDER};
use super::theme::{Tone, DAY, NIGHT, TOKEN_TONES};
use super::*;

/// Page size in the drawing units shared with the share image.
const HERO: f64 = 620.;

pub(super) fn build_html_report(d: &ReportDataset) -> String {
    document(d, false)
}
pub(super) fn write_pdf_report(path: &Path, d: &ReportDataset) -> Result<()> {
    let bytes = Engine::builder()
        .page_size(PageSize::A4)
        .landscape(true)
        .margin(Margin::uniform_mm(0.0))
        .title(report_title(d))
        .assets(fonts::bundle()?)
        .build()
        .render(&document(d, true))
        .wrap_err("render report PDF")?;
    fs::write(path, bytes).wrap_err_with(|| format!("write {}", path.display()))
}

fn styles(pdf: bool) -> String {
    let mut out = String::new();
    if !pdf {
        out.push_str(fonts::css());
    }
    let _ = write!(
        out,
        ":root{{{}--sans:{};--mono:{}}}",
        DAY.variables(),
        fonts::SANS,
        fonts::MONO
    );
    for i in 0..DAY.series.len() {
        let _ = write!(out, ".s{i}{{color:var(--s{i})}}");
    }
    for i in 0..DAY.providers.len() {
        let _ = write!(out, ".p{i}{{color:var(--p{i})}}");
    }
    for i in 0..DAY.heat().len() {
        let _ = write!(out, ".h{i}{{background:var(--h{i})}}");
    }
    out.push_str(include_str!("deck.css"));
    // Fulgur evaluates screen media, so supply print sizing unconditionally there.
    if pdf {
        out.push_str(include_str!("print.css"));
        out.push_str(".pin{opacity:1}");
    } else {
        let _ = write!(
            out,
            "@media screen and (prefers-color-scheme:dark){{:root{{color-scheme:dark;{}}}.day{{display:none}}.night{{display:block}}}}@media print{{{}}}",
            NIGHT.variables(),
            include_str!("print.css")
        );
    }
    out
}

/// A colour for inline SVG. The class follows the reader's scheme, and the
/// attribute serves Fulgur, which draws SVG without the page's styles.
fn paint(tone: Tone) -> String {
    format!(r#"class="{}" color="{}""#, tone.class(), tone.color(&DAY))
}

fn document(d: &ReportDataset, pdf: bool) -> String {
    let c = &copy().reports;
    let mut out = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{}</title><style>{}</style></head><body><main>"#,
        esc(&report_title(d)),
        styles(pdf)
    );
    let trace = d.metadata.sample_note.is_none() && d.summary.cost_usd > 0.;
    page(&mut out, d, "overview", &c.overview, |out| {
        overview(out, d, pdf)
    });
    page(&mut out, d, "activity", &c.activity, |out| {
        activity(out, d, pdf)
    });
    page(&mut out, d, "breakdown", &c.breakdown, |out| {
        breakdown(out, d, pdf)
    });
    if trace {
        page(&mut out, d, "trace", &c.trace, |out| {
            out.push_str(r#"<div class="body">"#);
            super::trace::draw(out, d);
            out.push_str(r#"<div class="facts four">"#);
            for (title, rows) in [
                (&c.project_share, projects(d)),
                (&c.model_share, models(d)),
                (&c.tools, tools(d)),
                (&c.tasks, spend(&d.task_categories)),
            ] {
                if let Some(row) = rows.first() {
                    fact(
                        out,
                        title,
                        &share(row.amount, d.summary.cost_usd),
                        &row.name,
                    );
                }
            }
            out.push_str("</div></div>");
        });
    }
    for limits in d.limits_latest.chunks(6) {
        page(&mut out, d, "limits", &c.usage, |out| quota(out, limits));
    }
    out.push_str("</main></body></html>");
    out
}
fn page(
    out: &mut String,
    d: &ReportDataset,
    id: &str,
    title: &str,
    content: impl FnOnce(&mut String),
) {
    let c = &copy().reports;
    let m = &d.metadata;
    // Each mark needs its own gradient, so number them by position.
    let mark = out.matches("<section").count() + 1;
    let _ = write!(
        out,
        r#"<section data-report-page="{id}"><header><div class="wordmark"><svg width="20" height="26" viewBox="0 0 440 560" aria-hidden="true" xmlns="http://www.w3.org/2000/svg">{}</svg><b>{}</b></div><h1>{}</h1><span title="{}">{} &#160;·&#160; {}</span></header>"#,
        brand_bars(mark),
        esc(&c.brand),
        esc(title),
        esc(&m.project),
        esc(&m.period),
        esc(&truncate_middle(&m.project, 46))
    );
    content(out);
    let _ = write!(
        out,
        "<footer><span>{} \u{a0}·\u{a0} {} \u{a0}·\u{a0} {} {}</span><span>{} {} \u{a0}·\u{a0} {}</span></footer></section>",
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
        r#"<div class="fact"><small>{}</small><strong>{}</strong>"#,
        esc(label),
        esc(value)
    );
    if !detail.is_empty() {
        let _ = write!(
            out,
            r#"<span title="{}">{}</span>"#,
            esc(detail),
            esc(&truncate_middle(detail, 29))
        );
    }
    out.push_str("</div>");
}

fn overview(out: &mut String, d: &ReportDataset, pdf: bool) {
    let c = &copy().reports;
    let (whole, decimals) = split_amount(&d.summary.cost);
    let long = if d.summary.cost.chars().count() > 12 {
        " class=\"long\""
    } else {
        ""
    };
    let _ = write!(
        out,
        r#"<div class="hero"><div class="headline"><small>{}</small><strong{long}>{}<i>{}</i></strong><p>"#,
        esc(&copy().desktop.estimated),
        esc(whole),
        esc(decimals)
    );
    for (i, (value, label)) in stats(d).iter().enumerate() {
        let _ = write!(
            out,
            "{}<span><b>{}</b> {}</span>",
            // Fulgur trims a separator that has its own element.
            match (i, pdf) {
                (0, _) => "",
                (_, true) => " \u{a0}·\u{a0} ",
                (_, false) => "<i> \u{a0}·\u{a0} </i>",
            },
            esc(value),
            esc(label)
        );
    }
    out.push_str("</p></div>");
    let land = Landscape::new(
        &d.landscape,
        Frame {
            base: 548.,
            floor: 612.,
            top: 138.,
            shelf: (850., 238.),
            pin: (PIN_HALF, PIN),
        },
    );
    match &land {
        Some(land) => landscape_plot(out, d, land, pdf),
        None => {
            let _ = write!(out, r#"<p class="empty">{}</p>"#, esc(&c.empty));
        }
    }
    out.push_str(r#"</div><div class="body"><div class="mix">"#);
    let mix = token_mix(&d.summary);
    for ((_, v), tone) in mix.iter().zip(TOKEN_TONES) {
        let _ = write!(
            out,
            r#"<i class="{}" style="width:{:.5}%;background:currentColor"></i>"#,
            tone.class(),
            100. * ratio(*v as f64, d.summary.total_tokens as f64)
        );
    }
    out.push_str(r#"</div><div class="legend">"#);
    for ((name, v), tone) in mix.iter().zip(TOKEN_TONES) {
        let _ = write!(
            out,
            r#"<span>{} &#160;<b class="{}">{}</b></span>"#,
            esc(name),
            tone.class(),
            format_int(*v)
        );
    }
    out.push_str(r#"</div><div class="ranks">"#);
    let total = d.summary.cost_usd;
    panel(
        out,
        &c.top_projects,
        &c.spend,
        &fit(projects(d), pdf),
        4,
        total,
        &c.no_data,
    );
    panel(
        out,
        &c.top_models,
        &c.spend,
        &fit(models(d), pdf),
        4,
        total,
        &c.no_data,
    );
    out.push_str("</div></div>");
}

fn landscape_plot(out: &mut String, d: &ReportDataset, land: &Landscape, pdf: bool) {
    let title = format!(
        "{} · {}",
        copy().desktop.estimated,
        d.landscape
            .iter()
            .map(|b| format!("{} {}", bucket_label(&b.start), readout(b, land.calls)))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = write!(
        out,
        r#"<div class="plot"><svg class="terrain" viewBox="0 0 {WIDTH} {HERO}" width="{WIDTH}" height="{HERO}" preserveAspectRatio="none" role="img" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><title>{}</title>{}{}"#,
        esc(&title),
        land.geometry(),
        land.paint(&DAY)
    );
    if !pdf {
        out.push_str(&land.paint(&NIGHT));
    }
    out.push_str(r#"</svg><div class="slots">"#);
    let ticks = land.ticks(130.);
    let width = 95. / land.points.len() as f64;
    for (i, (x, y)) in land.points.iter().enumerate() {
        let peak = i == land.peak;
        if pdf && !peak && !ticks.contains(&i) {
            continue;
        }
        let label = esc(&bucket_label(&d.landscape[i].start));
        let _ = write!(
            out,
            r#"<div class="slot{}" style="left:{:.3}%;width:{width:.3}%">"#,
            if peak { " peak" } else { "" },
            100. * x / WIDTH - width / 2.
        );
        if ticks.contains(&i) {
            let _ = write!(out, "<time>{label}</time>");
        }
        if peak || !pdf {
            let side = if *x < PIN_HALF {
                " start"
            } else if *x > WIDTH - PIN_HALF {
                " end"
            } else {
                ""
            };
            let _ = write!(
                out,
                r#"<div class="pin{side}" style="top:{:.2}%"><i class="stem"></i><i class="dot"></i><div class="badge">{label}<b>{}</b></div></div>"#,
                100. * y / HERO,
                esc(&readout(&d.landscape[i], land.calls))
            );
        }
        out.push_str("</div>");
    }
    out.push_str("</div></div>");
}

/// Cut names to one line for the PDF, where Fulgur ignores `text-overflow`.
/// HTML keeps the full name and lets the column decide.
fn fit(mut rows: Vec<Rank>, pdf: bool) -> Vec<Rank> {
    const MAX: usize = 25;
    for row in rows.iter_mut().filter(|_| pdf) {
        if row.name.chars().count() > MAX {
            let kept: String = row.name.chars().take(MAX - 1).collect();
            row.name = format!("{}…", kept.trim_end_matches([' ', '·', '-']));
        }
    }
    rows
}

/// Ranked rows in the style of Overview's lists: mark, name, trend, share of
/// the full total and the exact value.
fn panel(
    out: &mut String,
    title: &str,
    measure: &str,
    rows: &[Rank],
    limit: usize,
    total: f64,
    empty: &str,
) {
    let _ = write!(
        out,
        r#"<article><div class="caption"><h2>{}</h2><span>{}</span></div>"#,
        esc(title),
        esc(measure)
    );
    if rows.is_empty() {
        let _ = write!(out, "<p>{}</p>", esc(empty));
    }
    for (i, r) in rows.iter().take(limit).enumerate() {
        let series = Tone::series(i);
        out.push_str(r#"<div class="rank">"#);
        match r.mark {
            Mark::Project => {
                let _ = write!(
                    out,
                    r#"<svg class="folder" color="{}" width="15" height="15" viewBox="0 0 24 24" aria-hidden="true" xmlns="http://www.w3.org/2000/svg"><path d="{FOLDER}" fill="none" stroke="currentColor" stroke-width="1.8"/></svg>"#,
                    DAY.faint
                );
            }
            Mark::Tone(tone) => {
                let _ = write!(out, r#"<i class="dot8 {}"></i>"#, tone.class());
            }
            Mark::Series => {
                let _ = write!(out, r#"<i class="dot8 {}"></i>"#, series.class());
            }
        }
        let _ = write!(
            out,
            r#"<span title="{}">{}</span>"#,
            esc(&r.name),
            esc(&r.name)
        );
        if let Some((path, (x, y))) = trend(&r.history, 104., 18.) {
            let _ = write!(
                out,
                r#"<svg {} width="110" height="24" viewBox="-3 -3 110 24" aria-hidden="true" xmlns="http://www.w3.org/2000/svg"><path d="{path}V18H0Z" fill="currentColor" fill-opacity=".14"/><path d="{path}" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="{x:.1}" cy="{y:.1}" r="2.4" fill="currentColor"/></svg>"#,
                paint(series)
            );
        } else {
            let _ = write!(
                out,
                r#"<div class="bar {}"><i style="width:{:.2}%"></i></div>"#,
                series.class(),
                100. * ratio(r.amount, rows[0].amount)
            );
        }
        let _ = write!(
            out,
            "<em>{}</em><b>{}</b></div>",
            esc(&share(r.amount, total)),
            esc(&r.value)
        );
    }
    out.push_str("</article>");
}

fn activity(out: &mut String, d: &ReportDataset, pdf: bool) {
    let c = &copy().reports;
    let s = &d.summary;
    out.push_str(r#"<div class="body">"#);
    pulse_plot(out, d, pdf);
    if let Some(note) = &d.metadata.sample_note {
        // Samples have dated aggregate rows, but no per-call time or session
        // evidence for the live work-hours matrix or overlap metrics.
        let _ = write!(out, "<p>{}</p></div>", esc(note));
        return;
    }
    heatmap(out, d);
    let days = d.activity.iter().filter(|p| p.calls > 0).count();
    let dated = d.activity.iter().map(|p| p.calls).sum::<u64>();
    let busy = d
        .activity
        .iter()
        .filter(|p| p.calls > 0)
        .max_by_key(|p| p.calls);
    let or_dash = |v: Option<u64>| v.map(format_int).unwrap_or_else(|| "—".into());
    let p = s.parallel.as_ref();
    let per_day = if days > 0 {
        let tenths = (dated as f64 * 10. / days as f64).round() as u64;
        format!("{}.{}", format_int(tenths / 10), tenths % 10)
    } else {
        "—".into()
    };
    out.push_str(r#"<div class="facts six">"#);
    for (name, value) in [
        (&c.active, days.to_string()),
        (&c.busiest, busy.map_or("—".into(), |p| p.date.clone())),
        (&c.per_day, per_day),
        (
            &c.average,
            s.avg_session_cost.clone().unwrap_or_else(|| "—".into()),
        ),
        (&c.lines, or_dash(s.ai_lines)),
        (&c.reasoning, format_int(s.reasoning_tokens)),
        (&c.measured, or_dash(p.map(|v| v.active_minutes))),
        (&c.parallel, or_dash(p.map(|v| v.peak_sessions))),
        (&c.overlap, or_dash(p.map(|v| v.overlap_minutes))),
        (&c.overlap_cost, p.map_or("—".into(), |v| v.cost.clone())),
        (&c.search, format_int(s.web_search_requests)),
        (
            &c.limited,
            d.metadata.fallback_priced_models.len().to_string(),
        ),
    ] {
        fact(out, name, &value, "");
    }
    let _ = write!(out, "</div><p>{}", esc(&c.coverage));
    if dated < s.calls {
        let _ = write!(out, " {}", esc(&c.note));
    }
    out.push_str("</p></div>");
}

fn pulse_plot(out: &mut String, d: &ReportDataset, pdf: bool) {
    let c = &copy().reports;
    let _ = write!(
        out,
        r#"<div class="caption"><h2>{}</h2><span>{}</span></div>"#,
        esc(&c.pulse),
        esc(&c.pulse_legend)
    );
    let (Some(first), Some(last)) = (d.pulse.first(), d.pulse.last()) else {
        let _ = write!(out, "<p>{}</p>", esc(&c.empty));
        return;
    };
    let (w, h) = PULSE;
    let _ = write!(
        out,
        r#"<svg class="pulse" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><title>{}</title>{}{}"#,
        esc(&c.pulse_legend),
        pulse_geometry(d),
        pulse_paint(d, &DAY)
    );
    if !pdf {
        out.push_str(&pulse_paint(d, &NIGHT));
        let width = w / d.pulse.len() as f64;
        out.push_str(r#"<g fill="transparent">"#);
        for (i, p) in d.pulse.iter().enumerate() {
            let _ = write!(
                out,
                r#"<rect x="{:.2}" width="{width:.2}" height="{h}"><title>{} · {} · {} {}</title></rect>"#,
                i as f64 * width,
                esc(&p.start),
                esc(&p.cost),
                format_int(p.calls),
                esc(&c.calls)
            );
        }
        out.push_str("</g>");
    }
    let spend = d
        .pulse
        .iter()
        .max_by(|a, b| a.cost_usd.total_cmp(&b.cost_usd))
        .unwrap_or(first);
    let calls = d.pulse.iter().map(|p| p.calls).max().unwrap_or_default();
    let label = |p: &PulseBucket| p.start.chars().take(16).collect::<String>();
    let _ = write!(
        out,
        r#"</svg><div class="axis"><span>{}</span><b>{} &#160;↑ {} &#160;↓ {} {}</b><span>{}</span></div>"#,
        esc(&label(first)),
        esc(&c.peak),
        esc(&spend.cost),
        format_int(calls),
        esc(&c.calls),
        esc(&label(last))
    );
}

fn heatmap(out: &mut String, d: &ReportDataset) {
    let c = &copy().reports;
    let _ = write!(
        out,
        r#"<div class="caption"><h2>{}</h2><span>{}</span></div>"#,
        esc(&c.hours),
        esc(&c.local)
    );
    if d.work_hours.is_empty() {
        let _ = write!(out, "<p>{}</p>", esc(&c.no_data));
        return;
    }
    let mut matrix = [[0; 24]; 7];
    for row in &d.work_hours {
        matrix[row.weekday as usize - 1][row.hour as usize] = row.calls;
    }
    let max = d.work_hours.iter().map(|p| p.calls).max().unwrap_or(0);
    out.push_str(r#"<div class="heat"><span class="hour"></span>"#);
    for h in 0..24 {
        let _ = write!(out, r#"<span class="hour">{h:02}</span>"#);
    }
    for (day, hours) in matrix.iter().enumerate() {
        let weekday = esc(&copy().export.calendar_weekdays[day]);
        let _ = write!(out, "<span>{weekday}</span>");
        for (h, v) in hours.iter().enumerate() {
            let level = (ratio(*v as f64, max as f64).sqrt() * 6.).ceil() as u8;
            let _ = write!(
                out,
                r#"<i class="h{level}" title="{weekday} {h:02}:00 · {} {}"></i>"#,
                format_int(*v),
                esc(&c.calls)
            );
        }
    }
    let _ = write!(
        out,
        r#"</div><div class="key"><small>{}</small>"#,
        esc(&c.low)
    );
    for level in 0..7 {
        let _ = write!(out, r#"<i class="h{level}"></i>"#);
    }
    let _ = write!(
        out,
        "<small>{} · {}</small></div>",
        esc(&c.high),
        format_int(max)
    );
}

fn breakdown(out: &mut String, d: &ReportDataset, pdf: bool) {
    let c = &copy().reports;
    out.push_str(r#"<div class="body"><div class="ranks">"#);
    let commands = counts(&d.commands);
    let hidden = if d.metadata.redacted {
        &c.redacted
    } else {
        &c.no_data
    };
    let cost = d.summary.cost_usd;
    for (name, measure, rows, empty) in [
        (&c.tasks, &c.spend, spend(&d.task_categories), &c.no_data),
        (&c.tools, &c.spend, tools(d), &c.no_data),
        (&c.top_sessions, &c.spend, sessions(d), &c.no_data),
        (&c.core, &c.invocations, counts(&d.core_tools), &c.no_data),
        (&c.commands, &c.invocations, commands, hidden),
        (
            &c.servers,
            &c.invocations,
            counts(&d.mcp_servers),
            &c.no_data,
        ),
    ] {
        // Shares cover every row, including the ones not listed.
        let total = if measure == &c.spend {
            cost
        } else {
            rows.iter().map(|r| r.amount).sum()
        };
        panel(out, name, measure, &fit(rows, pdf), 5, total, empty);
    }
    out.push_str("</div></div>");
}

fn quota(out: &mut String, limits: &[ReportLimitLatest]) {
    let c = &copy().reports;
    let tone = |v: f64| {
        Tone::series(if v > 88. {
            6
        } else if v >= 60. {
            5
        } else {
            3
        })
    };
    let _ = write!(
        out,
        r#"<div class="body"><p>{}</p><div class="gauges">"#,
        esc(&c.account)
    );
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
        let _ = write!(
            out,
            r#"<div class="gauge"><div class="dial"><svg {} width="140" height="140" viewBox="0 0 140 140" aria-hidden="true" xmlns="http://www.w3.org/2000/svg"><circle cx="70" cy="70" r="56" stroke="{}" stroke-opacity=".25" fill="none" stroke-width="9"/>"#,
            paint(tone(*v)),
            DAY.faint
        );
        // A zero stays empty. Round caps would draw a dot.
        if *v > 0. {
            let length = std::f64::consts::TAU * 56.;
            let _ = write!(
                out,
                r#"<circle cx="70" cy="70" r="56" stroke="currentColor" stroke-width="9" stroke-linecap="round" fill="none" stroke-dasharray="{:.2} {length:.2}" transform="rotate(-90 70 70)"/>"#,
                v.clamp(0., 100.) / 100. * length
            );
        }
        let _ = write!(
            out,
            r#"</svg><strong>{v:.1}%</strong></div><span>{} · {}</span><small>{}</small></div>"#,
            esc(&l.tool),
            esc(label),
            esc(&truncate_middle(&l.limit_name, 23))
        );
    }
    out.push_str(r#"</div><div class="quota head">"#);
    for h in [&c.tools, &c.observed, &c.primary, &c.secondary, &c.credits] {
        let _ = write!(out, "<span>{}</span>", esc(h));
    }
    out.push_str("</div>");
    for l in limits {
        let _ = write!(
            out,
            r#"<div class="quota"><span>{} · {}</span><span class="mono">{}</span>"#,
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
                let class = tone(v).class();
                let _ = write!(
                    out,
                    r#"<div><span class="mono {class}">{v}%</span><div class="bar {class}"><i style="width:{}%"></i></div></div>"#,
                    v.clamp(0., 100.)
                );
            } else {
                out.push_str(r#"<span class="mono">—</span>"#);
            }
        }
        let _ = write!(
            out,
            r#"<span class="mono">{}</span></div>"#,
            l.credits_balance
                .map(|v| v.to_string())
                .unwrap_or_else(|| "—".into())
        );
    }
    out.push_str("</div>");
}
