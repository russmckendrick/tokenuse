//! Period-scoped signals shared by visual and tabular reports.
use super::*;
use chrono::{TimeZone, Timelike};

#[derive(Debug, Clone, Serialize)]
pub struct PulseBucket {
    pub start: String,
    pub cost: String,
    pub cost_usd: f64,
    pub calls: u64,
}
#[derive(Debug, Clone, Serialize)]
pub struct WorkHour {
    pub weekday: u32,
    pub hour: u32,
    pub calls: u64,
}
#[derive(Debug, Clone, Serialize)]
pub struct Parallel {
    pub active_minutes: u64,
    pub overlap_minutes: u64,
    pub peak_sessions: u64,
    pub cost: String,
    pub cost_usd: f64,
}

pub(super) fn ai_lines(call: &ParsedCall) -> u64 {
    call.code_blocks.iter().map(|b| b.loc).sum()
}

pub(super) fn parallel(calls: &[&ParsedCall], currency: &CurrencyFormatter) -> Option<Parallel> {
    let mut minutes = HashMap::new();
    for call in calls {
        let Some(time) = call.timestamp else { continue };
        if call.session_id.is_empty() {
            continue;
        }
        let (ids, cost) = minutes
            .entry(time.timestamp().div_euclid(60))
            .or_insert_with(|| (HashSet::new(), 0.0));
        ids.insert((call.tool, call.session_id.as_str()));
        *cost += call.cost_usd;
    }
    let peak_sessions = minutes.values().map(|(ids, _)| ids.len()).max()? as u64;
    let mut overlap_minutes = 0;
    let mut cost_usd = 0.;
    for (ids, cost) in minutes.values() {
        if ids.len() > 1 {
            overlap_minutes += 1;
            cost_usd += cost;
        }
    }
    Some(Parallel {
        active_minutes: minutes.len() as u64,
        overlap_minutes,
        peak_sessions,
        cost_usd,
        cost: currency.format_money(cost_usd),
    })
}

pub(super) fn work_hours(calls: &[&ParsedCall]) -> Vec<WorkHour> {
    let mut hours = BTreeMap::new();
    for ts in calls.iter().filter_map(|c| c.timestamp) {
        let time = ts.with_timezone(&Local);
        *hours
            .entry((time.weekday().number_from_monday(), time.hour()))
            .or_default() += 1;
    }
    hours
        .into_iter()
        .map(|((weekday, hour), calls)| WorkHour {
            weekday,
            hour,
            calls,
        })
        .collect()
}

/// Split a call once per capability family, matching dashboard attribution.
/// Allocate indivisible tokens in source order so totals still reconcile.
fn attribute(
    counts: &mut HashMap<String, Totals>,
    call: &ParsedCall,
    names: impl Iterator<Item = String>,
) {
    let names: Vec<_> = names.filter(|name| !name.is_empty()).collect();
    let n = names.len() as u64;
    let tokens = call_tokens(call);
    for (i, name) in names.into_iter().enumerate() {
        let acc = counts.entry(name).or_default();
        acc.calls += 1;
        acc.cost_usd += call.cost_usd / n as f64;
        acc.tokens += tokens / n + u64::from((i as u64) < tokens % n);
    }
}

pub(super) fn capabilities(
    calls: &[&ParsedCall],
    currency: &CurrencyFormatter,
    redacted: bool,
) -> (Vec<ReportCount>, Vec<ReportCount>, Vec<ReportCount>) {
    let mut core = HashMap::new();
    let mut commands = HashMap::new();
    let mut servers = HashMap::new();
    for call in calls {
        attribute(
            &mut core,
            call,
            call.tools
                .iter()
                .filter(|t| !t.starts_with("mcp__"))
                .cloned(),
        );
        attribute(
            &mut servers,
            call,
            call.tools.iter().filter_map(|t| {
                t.strip_prefix("mcp__")?
                    .split("__")
                    .next()
                    .map(str::to_owned)
            }),
        );
        if !redacted {
            attribute(
                &mut commands,
                call,
                call.bash_commands
                    .iter()
                    .map(|cmd| crate::tools::jsonl::first_word(cmd)),
            );
        }
    }
    (
        report_count_rows(core, currency),
        report_count_rows(commands, currency),
        report_count_rows(servers, currency),
    )
}

pub(super) fn pulse(
    calls: &[&ParsedCall],
    period: Period,
    now: DateTime<Local>,
    currency: &CurrencyFormatter,
) -> Vec<PulseBucket> {
    let today = now.date_naive();
    let hourly = period.uses_hourly_activity_timeline(now);
    let mut totals = BTreeMap::new();
    let key = |time: DateTime<Local>| {
        if hourly {
            time.timestamp().div_euclid(3600)
        } else {
            i64::from(time.date_naive().num_days_from_ce())
        }
    };
    for call in calls {
        let Some(time) = call.timestamp else { continue };
        let (count, cost) = totals
            .entry(key(time.with_timezone(&Local)))
            .or_insert((0, 0.));
        *count += 1;
        *cost += call.cost_usd;
    }
    let Some((&first, _)) = totals.first_key_value() else {
        return vec![];
    };
    let date = period.day_bounds(today).0.unwrap_or(today);
    // Include both partial edge hours of the rolling window, even across DST.
    let start = match period {
        Period::Today => key(now - Duration::hours(24)),
        Period::AllTime => first,
        _ => date
            .and_hms_opt(0, 0, 0)
            .and_then(|t| Local.from_local_datetime(&t).earliest())
            .map(key)
            .unwrap_or(first)
            .min(first),
    };
    let end = key(now).max(*totals.keys().next_back().unwrap_or(&first));
    // Bound allocation for malformed archive dates, keeping the full interval.
    let step = ((end - start) / 4096 + 1) as usize;
    (start..=end)
        .step_by(step)
        .filter_map(|k| {
            let start = if hourly {
                Local
                    .timestamp_opt(k * 3600, 0)
                    .single()?
                    .format("%Y-%m-%d %H:%M %:z")
                    .to_string()
            } else {
                NaiveDate::from_num_days_from_ce_opt(k as i32)?.to_string()
            };
            let (calls, cost_usd) = totals
                .range(k..k + step as i64)
                .fold((0, 0.), |(n, v), (_, (c, d))| (n + c, v + d));
            Some(PulseBucket {
                start,
                cost: currency.format_money(cost_usd),
                cost_usd,
                calls,
            })
        })
        .collect()
}

pub(super) fn optional(value: Option<impl ToString>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}
pub(super) fn pulse_csv(data: &ReportDataset) -> CsvRows {
    CsvRows {
        headers: vec!["start", "calls", "cost", "cost_usd"],
        rows: data
            .pulse
            .iter()
            .map(|p| {
                vec![
                    p.start.clone(),
                    p.calls.to_string(),
                    p.cost.clone(),
                    p.cost_usd.to_string(),
                ]
            })
            .collect(),
    }
}
pub(super) fn hours_csv(data: &ReportDataset) -> CsvRows {
    CsvRows {
        headers: vec!["iso_weekday", "hour", "calls"],
        rows: data
            .work_hours
            .iter()
            .map(|p| {
                vec![
                    p.weekday.to_string(),
                    p.hour.to_string(),
                    p.calls.to_string(),
                ]
            })
            .collect(),
    }
}

pub(super) struct Rank {
    pub name: String,
    pub value: String,
    pub amount: f64,
}
fn ranked(rows: impl Iterator<Item = Rank>) -> Vec<Rank> {
    let mut rows: Vec<_> = rows.collect();
    rows.sort_by(|a, b| {
        b.amount
            .total_cmp(&a.amount)
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}
pub(super) fn projects(d: &ReportDataset) -> Vec<Rank> {
    ranked(d.projects.iter().map(|r| Rank {
        name: r.project.clone(),
        value: r.cost.clone(),
        amount: r.cost_usd,
    }))
}
pub(super) fn models(d: &ReportDataset) -> Vec<Rank> {
    ranked(d.models.iter().map(|r| Rank {
        name: if r.tool.is_empty() {
            r.model.clone()
        } else {
            format!("{} {}", r.tool, r.model)
        },
        value: r.cost.clone(),
        amount: r.cost_usd,
    }))
}
pub(super) fn sessions(d: &ReportDataset) -> Vec<Rank> {
    ranked(d.sessions.iter().map(|r| Rank {
        name: format!(
            "{} · {} {}",
            r.project,
            r.tool,
            format_short_report_date(&r.started_at)
        ),
        value: r.cost.clone(),
        amount: r.cost_usd,
    }))
}
pub(super) fn spend(rows: &[ReportCount]) -> Vec<Rank> {
    ranked(rows.iter().map(|r| Rank {
        name: r.name.clone(),
        value: r.cost.clone(),
        amount: r.cost_usd,
    }))
}
pub(super) fn counts(rows: &[ReportCount]) -> Vec<Rank> {
    ranked(rows.iter().map(|r| Rank {
        name: r.name.clone(),
        value: format_int(r.calls),
        amount: r.calls as f64,
    }))
}
pub(super) fn ratio(v: f64, total: f64) -> f64 {
    if total > 0. {
        (v / total).clamp(0., 1.)
    } else {
        0.
    }
}
pub(super) fn token_mix(s: &ReportSummary) -> [(&'static str, u64); 4] {
    let c = &copy().reports;
    [
        (&c.input, s.input_tokens),
        (&c.output, s.output_tokens),
        (&c.read, s.cache_read_tokens),
        (&c.written, s.cache_write_tokens),
    ]
}
pub(super) fn redaction_label(d: &ReportDataset) -> &'static str {
    let c = &copy().reports;
    if d.metadata.redacted {
        &c.redaction_on
    } else {
        &c.redaction_off
    }
}
