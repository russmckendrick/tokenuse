//! Numeric columns are opt-in. Identifiers and user text must never be
//! interpreted as formulas, links or numbers, even if they look like them.
use super::*;
use rust_xlsxwriter::{
    Chart, ChartSolidFill, ChartType, Color, Format, FormatAlign, Workbook, Worksheet,
};

const NAVY: Color = Color::RGB(0x111B35);
const INDIGO: Color = Color::RGB(0x4745D9);
const PAPER: Color = Color::RGB(0xEFF2F9);
/// Excel's limit for one cell. Longer text makes the whole workbook fail.
const CELL: usize = 32_767;

pub(super) fn write_xlsx_report(path: &Path, d: &ReportDataset) -> Result<()> {
    let mut book = Workbook::new();
    let c = &copy().reports;
    let header = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(NAVY)
        .set_align(FormatAlign::VerticalCenter);
    let cover = book.add_worksheet();
    cover
        .set_name(&c.overview)?
        .set_screen_gridlines(false)
        .set_tab_color(INDIGO)
        .set_landscape()
        .set_print_fit_to_pages(1, 1);
    let image = rust_xlsxwriter::Image::new_from_buffer(&summary::png(d, 1)?)?
        .set_scale_to_size(1024, 576, true);
    cover.insert_image(0, 0, &image)?;
    summary_sheet(book.add_worksheet(), d, &header)?;
    let mut sheet = |name: &str, rows| write_sheet(book.add_worksheet(), name, rows, &header);
    sheet(&c.activity, activity_csv(&d.activity))?;
    sheet(&c.sheet_pulse, pulse_csv(d))?;
    sheet(&c.sheet_hours, hours_csv(d))?;
    sheet(&c.sheet_projects, projects_csv(&d.projects))?;
    sheet(&c.sheet_project_tools, project_tools_csv(&d.project_tools))?;
    sheet(&c.sessions, sessions_csv(&d.sessions))?;
    sheet(&c.calls, calls_csv(&d.calls))?;
    sheet(&c.sheet_models, models_csv(&d.models))?;
    sheet(&c.sheet_tools, counts_csv(&d.tools))?;
    sheet(&c.sheet_core, counts_csv(&d.core_tools))?;
    sheet(&c.commands, counts_csv(&d.commands))?;
    sheet(&c.sheet_servers, counts_csv(&d.mcp_servers))?;
    sheet(&c.sheet_tasks, counts_csv(&d.task_categories))?;
    sheet(&c.sheet_latest, limits_latest_csv(&d.limits_latest))?;
    sheet(&c.sheet_raw, limits_raw_csv(&d.limits_raw))?;
    sheet(&c.sheet_meta, metadata_csv(&d.metadata))?;
    book.save(path)
        .wrap_err_with(|| format!("write {}", path.display()))
}

fn summary_sheet(ws: &mut Worksheet, d: &ReportDataset, header: &Format) -> Result<()> {
    let c = &copy().reports;
    let s = &d.summary;
    ws.set_name(&c.summary)?
        .set_screen_gridlines(false)
        .set_tab_color(INDIGO)
        .set_zoom(90);
    ws.set_column_width(0, 32)?
        .set_column_width(1, 23)?
        .set_column_width(2, 3)?
        .set_column_width(3, 50)?
        .set_column_width(4, 28)?;
    let title = header.clone().set_font_size(18);
    let label = Format::new()
        .set_font_color(NAVY)
        .set_background_color(PAPER);
    let number = Format::new()
        .set_font_color(INDIGO)
        .set_bold()
        .set_num_format("#,##0");
    let money = number.clone().set_num_format("$#,##0.00####");
    ws.set_row_height(0, 38)?
        .merge_range(0, 0, 0, 4, &report_title(d), &title)?;
    ws.merge_range(
        1,
        0,
        1,
        4,
        &format!(
            "{}    ·    {}    ·    {}    ·    {} {}",
            d.metadata.generated_at,
            d.metadata.source,
            d.metadata.currency,
            c.redaction,
            redaction_label(d)
        ),
        &label,
    )?;
    ws.write_string_with_format(3, 0, &c.metric, header)?
        .write_string_with_format(3, 1, &c.value, header)?;
    let p = s.parallel.as_ref();
    for (i, (name, value)) in [
        (&c.calls, Some(s.calls)),
        (&c.sessions, Some(s.sessions)),
        (&c.tokens, Some(s.total_tokens)),
        (&c.input, Some(s.input_tokens)),
        (&c.output, Some(s.output_tokens)),
        (&c.read, Some(s.cache_read_tokens)),
        (&c.written, Some(s.cache_write_tokens)),
        (&c.reasoning, Some(s.reasoning_tokens)),
        (&c.search, Some(s.web_search_requests)),
        (&c.lines, s.ai_lines),
        (&c.measured, p.map(|p| p.active_minutes)),
        (&c.overlap, p.map(|p| p.overlap_minutes)),
        (&c.parallel, p.map(|p| p.peak_sessions)),
        (&c.raw, Some(d.calls.len() as u64)),
        (
            &c.limited,
            Some(d.metadata.fallback_priced_models.len() as u64),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let row = i as u32 + 6;
        ws.set_row_height(row, 20)?
            .write_string_with_format(row, 0, name, &label)?;
        if let Some(v) = value {
            ws.write_number_with_format(row, 1, v as f64, &number)?;
        }
    }
    for (row, name, value) in [
        (4, &c.cost, s.cost.as_str()),
        (21, &c.cache, &s.cache_hit_rate),
        (22, &c.average, s.avg_session_cost.as_deref().unwrap_or("—")),
        (23, &c.overlap_cost, p.map_or("—", |v| &v.cost)),
    ] {
        ws.set_row_height(row, 20)?
            .write_string_with_format(row, 0, name, &label)?
            .write_string_with_format(
                row,
                1,
                value,
                &number.clone().set_align(FormatAlign::Right),
            )?;
    }
    ws.set_row_height(5, 20)?
        .write_string_with_format(5, 0, &c.usd, &label)?
        .write_number_with_format(5, 1, s.cost_usd, &money)?;
    if !d.pulse.is_empty() {
        for (row, col, name, color) in [
            (3, 3, &c.usd, INDIGO),
            (14, 1, &c.calls, Color::RGB(0x006CA4)),
        ] {
            let mut chart = Chart::new(ChartType::Area);
            let end = d.pulse.len() as u32;
            chart
                .add_series()
                .set_categories((c.sheet_pulse.as_str(), 1, 0, end, 0))
                .set_values((c.sheet_pulse.as_str(), 1, col, end, col))
                .set_format(ChartSolidFill::new().set_color(color));
            chart.title().set_name(name.as_str());
            chart.legend().set_hidden();
            chart.set_width(534).set_height(243);
            ws.insert_chart(row, 3, &chart)?;
        }
    }
    ws.set_freeze_panes(4, 0)?;
    Ok(())
}

fn write_sheet(ws: &mut Worksheet, name: &str, rows: CsvRows, header: &Format) -> Result<()> {
    ws.set_name(name)?
        .set_screen_gridlines(false)
        .set_tab_color(INDIGO)
        .set_freeze_panes(1, 1)?
        .set_row_height(0, 25)?;
    let text = Format::new().set_font_color(NAVY);
    let formats = [text.clone(), text.set_background_color(PAPER)].map(|f| {
        [
            f.clone(),
            f.clone().set_num_format("#,##0"),
            f.clone().set_num_format("$#,##0.00####"),
            f.set_num_format("0.00##"),
        ]
    });
    if !rows.rows.is_empty() {
        ws.autofilter(0, 0, rows.rows.len() as u32, rows.headers.len() as u16 - 1)?;
    }
    for (i, h) in rows.headers.iter().enumerate() {
        let col = i as u16;
        let kind = match *h {
            "cost_usd" => 2,
            "credits_balance" | "primary_used_percent" | "secondary_used_percent" => 3,
            "calls"
            | "sessions"
            | "tokens"
            | "duration_minutes"
            | "web_search_requests"
            | "intensity"
            | "ai_lines"
            | "elapsed_ms"
            | "iso_weekday"
            | "hour" => 1,
            x if x.ends_with("_tokens") => 1,
            _ => 0,
        };
        ws.write_string_with_format(0, col, *h, header)?;
        let mut width = h.len() + 6;
        for (i, row) in rows.rows.iter().enumerate() {
            let v = &row[col as usize];
            let r = i as u32 + 1;
            let style = &formats[i % 2];
            width = width.max(v.chars().take(55).count() + 3);
            if kind != 0 && !v.is_empty() {
                ws.write_number_with_format(r, col, v.parse::<f64>()?, &style[kind])?;
            } else {
                match v.char_indices().nth(CELL) {
                    // CSV and JSON keep the full text.
                    Some(_) => ws.write_string_with_format(r, col, clip(v), &style[0])?,
                    None => ws.write_string_with_format(r, col, v, &style[0])?,
                };
            }
        }
        ws.set_column_width(col, width.clamp(15, 58) as f64)?;
    }
    Ok(())
}

/// Shorten text to one cell, ending in an ellipsis so the cut is visible.
fn clip(text: &str) -> String {
    let mut out: String = text.chars().take(CELL - 1).collect();
    out.push('…');
    out
}
