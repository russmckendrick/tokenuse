//! An uncapped projection for Pulse, Trace and Matrix. Group before IPC so a
//! session with hundreds of similar calls costs one row, without prompt data.
use super::{activity_tokens, capability, desktop_tool_label, GraphNodeKind as Kind};
use crate::{
    app::{Period, ProjectFilter, Tool},
    currency::CurrencyFormatter,
    ingest::{
        in_period, matches_project, matches_tool,
        projects::{project_identity, project_label, project_label_lookup},
        session_key,
    },
    tools::ParsedCall,
};
use chrono::{DateTime, Datelike, Duration, Local, Months, NaiveDate, TimeZone};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Daily estimates in display currency. Keep four complete weeks before
/// today even at a month boundary so the forecast has a stable baseline.
#[derive(Serialize)]
pub struct Runway {
    pub today: NaiveDate,
    pub daily: Vec<f64>,
    pub history: [f64; 28],
    pub prefix: String,
    pub decimals: u8,
}

pub(crate) fn runway(
    calls: &[ParsedCall],
    tool: Tool,
    project: &ProjectFilter,
    currency: &CurrencyFormatter,
    now: DateTime<Local>,
) -> Runway {
    let (rate, prefix, decimals) = currency.display_units();
    let today = now.date_naive();
    let mut daily = vec![0.; today.day() as usize];
    let mut history = [0.; 28];
    for call in calls {
        let Some(ts) = call.timestamp.filter(|t| *t <= now) else {
            continue;
        };
        let date = ts.with_timezone(&Local).date_naive();
        let age = (today - date).num_days();
        if age > 30 || !matches_tool(call, tool) || !matches_project(call, project) {
            continue;
        }
        let cost = call.cost_usd * rate;
        if date.month() == today.month() {
            daily[date.day0() as usize] += cost;
        }
        if (1..=28).contains(&age) {
            history[28 - age as usize] += cost;
        }
    }
    Runway {
        today,
        daily,
        history,
        prefix,
        decimals,
    }
}

#[derive(Serialize)]
pub struct Flow {
    pub entities: Vec<Entity>,
    pub rows: Vec<Row>,
    pub buckets: Vec<String>,
    pub prefix: String,
    pub decimals: u8,
    pub previous: Totals,
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    pub written: u64,
}

#[derive(Serialize)]
pub struct Entity {
    pub kind: Kind,
    pub id: String,
    pub label: String,
    pub provider: String,
}

#[derive(Default, Serialize)]
pub struct Totals {
    pub spend: f64,
    pub tokens: u64,
    pub calls: u64,
}

impl Totals {
    fn add(&mut self, call: &ParsedCall, rate: f64) {
        self.spend += call.cost_usd * rate;
        self.tokens += activity_tokens(call);
        self.calls += 1;
    }
}

#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Group {
    pub bucket: Option<usize>,
    pub session: Option<String>,
    // Project, tool, canonical model, then each capability invocation.
    pub ids: Vec<usize>,
}

#[derive(Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub group: Group,
    #[serde(flatten)]
    pub totals: Totals,
    pub last: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simulated: Option<f64>,
}

/// The first instant of a local date. Midnight is skipped where a clock change
/// starts the day, so fall forward to the first hour that exists.
pub(crate) fn day_start(date: NaiveDate, now: DateTime<Local>) -> DateTime<Local> {
    (0..24)
        .filter_map(|hour| date.and_hms_opt(hour, 0, 0))
        .find_map(|time| Local.from_local_datetime(&time).earliest())
        .unwrap_or(now)
}

pub(crate) fn buckets(period: Period, now: DateTime<Local>, calls: &[&ParsedCall]) -> Vec<String> {
    let today = now.date_naive();
    let days = match period {
        Period::Today => {
            let start = day_start(today, now);
            return (0..=(now - start).num_hours())
                .map(|i| (start + Duration::hours(i)).format("%H:%M").to_string())
                .collect();
        }
        Period::Last24Hours => {
            return (1..=24)
                .rev()
                .map(|i| (now - Duration::hours(i)).format("%H:%M").to_string())
                .collect()
        }
        Period::Week => 7,
        Period::ThirtyDays => 30,
        Period::Month => today.day(),
        Period::AllTime => {
            let Some(start) = calls.iter().filter_map(|c| c.timestamp).min() else {
                return vec![];
            };
            let start = start.with_timezone(&Local).date_naive();
            let count =
                (today.year() - start.year()) * 12 + today.month() as i32 - start.month() as i32;
            return (0..=count)
                .rev()
                .filter_map(|i| today.checked_sub_months(Months::new(i as u32)))
                .map(|d| d.format("%Y-%m").to_string())
                .collect();
        }
    };
    (0..days)
        .rev()
        .map(|i| (today - Duration::days(i.into())).to_string())
        .collect()
}

pub(crate) fn bucket(
    local: DateTime<Local>,
    period: Period,
    now: DateTime<Local>,
    count: usize,
) -> Option<usize> {
    let back = match period {
        Period::Today => {
            let hour = (local - day_start(now.date_naive(), now)).num_hours();
            return usize::try_from(hour).ok().filter(|i| *i < count);
        }
        // Labels denote interval starts. The newest interval also includes now.
        Period::Last24Hours => {
            return usize::try_from((local - (now - Duration::hours(24))).num_hours())
                .ok()
                .map(|i| i.min(23))
        }
        Period::AllTime => {
            i64::from((now.year() - local.year()) * 12 + now.month() as i32 - local.month() as i32)
        }
        _ => (now.date_naive() - local.date_naive()).num_days(),
    };
    count.checked_sub(usize::try_from(back).ok()? + 1)
}

pub(crate) fn aggregate(
    calls: &[ParsedCall],
    period: Period,
    tool: Tool,
    project: &ProjectFilter,
    currency: &CurrencyFormatter,
    now: DateTime<Local>,
) -> Flow {
    let (rate, prefix, decimals) = currency.display_units();
    let window = ComparisonWindow::new(period, now);
    let mut previous = Totals::default();
    let mut scoped = Vec::new();
    let (mut input, mut output, mut cached, mut written) = (0, 0, 0, 0);
    for call in calls
        .iter()
        .filter(|c| matches_tool(c, tool) && matches_project(c, project))
    {
        if in_period(call, period, now) {
            input += call.input_tokens;
            output += call.output_tokens;
            cached += call.cache_read_input_tokens;
            written += call.cache_creation_input_tokens;
            scoped.push(call);
        } else if window
            .as_ref()
            .is_some_and(|w| w.includes_previous(call, now))
        {
            previous.add(call, rate);
        }
    }

    let buckets = buckets(period, now, &scoped);
    let (entities, rows) = project_rows(scoped, rate, true, |call, _| {
        (
            call.timestamp
                .and_then(|ts| bucket(ts.with_timezone(&Local), period, now, buckets.len())),
            None,
        )
    });
    Flow {
        entities,
        buckets,
        rows,
        previous,
        input,
        output,
        cached,
        written,
        prefix,
        decimals,
    }
}

#[derive(Serialize)]
pub struct DayReplay {
    pub days: Vec<String>,
    pub day: Option<String>,
    pub minutes: Vec<i64>,
    pub entities: Vec<Entity>,
    pub rows: Vec<Row>,
    pub prefix: String,
    pub decimals: u8,
}

/// Project just one local date on demand. Keep absolute minutes distinct
/// across a clock change and omit idle minutes from playback.
pub(crate) fn day_replay<'a>(
    calls: impl IntoIterator<Item = &'a ParsedCall>,
    period: Period,
    tool: Tool,
    project: &ProjectFilter,
    currency: &CurrencyFormatter,
    now: DateTime<Local>,
    requested: Option<&str>,
) -> DayReplay {
    let (rate, prefix, decimals) = currency.display_units();
    let mut days = BTreeSet::new();
    let mut selected = requested.and_then(|s| s.parse::<chrono::NaiveDate>().ok());
    let choose_latest = selected.is_none();
    let mut scoped = Vec::new();
    for call in calls {
        let Some(ts) = call.timestamp else { continue };
        if !matches_tool(call, tool)
            || !in_period(call, period, now)
            || !matches_project(call, project)
        {
            continue;
        }
        let date = ts.with_timezone(&Local).date_naive();
        days.insert(date);
        if choose_latest && selected.is_none_or(|day| date > day) {
            scoped.clear();
            selected = Some(date);
        }
        if Some(date) == selected {
            scoped.push(call);
        }
    }
    let minute = |ts: DateTime<chrono::Utc>| ts.timestamp().div_euclid(60) * 60;
    let minutes: Vec<_> = scoped
        .iter()
        .filter_map(|c| c.timestamp.map(minute))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let (entities, rows) = project_rows(scoped, rate, false, |call, _| {
        (
            call.timestamp
                .and_then(|ts| minutes.binary_search(&minute(ts)).ok()),
            None,
        )
    });
    DayReplay {
        days: days.into_iter().rev().map(|d| d.to_string()).collect(),
        day: selected.map(|d| d.to_string()),
        minutes,
        entities,
        rows,
        prefix,
        decimals,
    }
}

/// Both Overview and What changed? use equal numbers of local calendar
/// dates. Today and the rolling 24-hour view measure elapsed time across DST.
struct ComparisonWindow {
    previous: String,
    current: String,
    first_date: NaiveDate,
    elapsed: Option<(DateTime<Local>, DateTime<Local>)>,
}

impl ComparisonWindow {
    fn new(period: Period, now: DateTime<Local>) -> Option<Self> {
        let elapsed = |start: DateTime<Local>, end: DateTime<Local>, middle: DateTime<Local>| {
            let label = |t: DateTime<Local>| t.format("%m-%d %H:%M").to_string();
            Some(Self {
                previous: format!("{} – {}", label(start), label(end)),
                current: format!("{} – {}", label(middle), label(now)),
                first_date: start.date_naive(),
                elapsed: Some((start, end)),
            })
        };
        let days = match period {
            // A partial day against all of yesterday always looks like a fall.
            // Compare the same stretch of yesterday instead.
            Period::Today => {
                let middle = day_start(now.date_naive(), now);
                let start = day_start(now.date_naive() - Duration::days(1), now);
                return elapsed(start, (start + (now - middle)).min(middle), middle);
            }
            Period::Last24Hours => {
                let middle = now - Duration::hours(24);
                return elapsed(now - Duration::hours(48), middle, middle);
            }
            Period::Week => 7,
            Period::ThirtyDays => 30,
            Period::Month => i64::from(now.day()),
            Period::AllTime => return None,
        };
        let today = now.date_naive();
        let middle = today - Duration::days(days - 1);
        let first = middle - Duration::days(days);
        Some(Self {
            previous: format!("{first} – {}", middle - Duration::days(1)),
            current: format!("{middle} – {today}"),
            first_date: first,
            elapsed: None,
        })
    }

    fn includes_previous(&self, call: &ParsedCall, now: DateTime<Local>) -> bool {
        call.timestamp.is_some_and(|ts| {
            let local = ts.with_timezone(&Local);
            local <= now
                && self.elapsed.map_or_else(
                    || local.date_naive() >= self.first_date,
                    |(start, end)| local >= start && local <= end,
                )
        })
    }
}

#[derive(Serialize)]
pub struct Comparison {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
    pub entities: Vec<Entity>,
    pub rows: Vec<Row>,
    pub prefix: String,
    pub decimals: u8,
    pub previous: String,
    pub current: String,
    pub targets: Vec<Entity>,
    pub target: Option<String>,
}

/// One quote per project/tool/source, independent of the number of sessions or
/// benchmark settings. An unavailable rate invalidates the whole group for
/// that alternative, so the chart never ranks partially priced workloads.
#[derive(Serialize)]
pub struct Quote {
    pub ids: [usize; 3],
    pub costs: Vec<Option<f64>>,
    // The raw model ID must match throughout. A billing alias, revision or
    // mixed source must not inherit a benchmark from its canonical family.
    pub source_target: Option<usize>,
}

#[derive(Serialize)]
pub struct Quality {
    pub scores: Vec<crate::pricing::benchmarks::Score>,
    pub history: Vec<crate::pricing::benchmarks::Score>,
    pub targets: Vec<String>,
    pub quotes: Vec<Quote>,
}

/// None requests a period comparison. Some("") chooses a different priced
/// model automatically. A client can only select an ID from the local book.
pub(crate) fn compare(
    calls: &[ParsedCall],
    period: Period,
    tool: Tool,
    project: &ProjectFilter,
    currency: &CurrencyFormatter,
    now: DateTime<Local>,
    simulation: Option<&str>,
) -> Comparison {
    let (rate, prefix, decimals) = currency.display_units();
    let window = ComparisonWindow::new(period, now);
    let scoped: Vec<_> = calls
        .iter()
        .filter(|call| {
            if !matches_tool(call, tool) || !matches_project(call, project) {
                return false;
            }
            if simulation.is_some() {
                return in_period(call, period, now);
            }
            window
                .as_ref()
                .is_some_and(|w| in_period(call, period, now) || w.includes_previous(call, now))
        })
        .collect();
    let mut targets = Vec::new();
    if simulation.is_some() {
        for (id, label, provider) in crate::pricing::simulation_targets() {
            targets.push(Entity {
                kind: Kind::Model,
                id,
                label,
                provider,
            });
        }
    }
    let (mut scores, mut history) = (Vec::new(), Vec::new());
    if simulation.is_some() {
        (scores, history) = crate::pricing::benchmarks::scores();
        history.retain(|score| targets.iter().any(|t| t.id == score.target));
        scores.retain(|score| targets.iter().any(|t| t.id == score.target));
    }
    let target = simulation
        .and_then(|id| {
            targets
                .iter()
                .find(|t| t.id == id)
                .or_else(|| {
                    let current = scoped
                        .first()
                        .map(|c| crate::models::resolve(c.tool, &c.model).display);
                    let alternatives = targets
                        .iter()
                        .filter(|t| Some(&t.label) != current.as_ref());
                    alternatives
                        .clone()
                        .find(|t| {
                            scores.iter().any(|s| {
                                s.target == t.id
                                    && s.suite == crate::pricing::benchmarks::Suite::Coding
                            })
                        })
                        .or_else(|| alternatives.into_iter().next())
                })
                .or_else(|| targets.first())
        })
        .map(|t| t.id.clone());
    // Rates depend on tool and UTC billing date. Reuse them across calls,
    // while retaining the exact token mix and web searches for each call.
    let mut quoted: Vec<_> = targets
        .iter()
        .filter(|t| scores.iter().chain(&history).any(|s| s.target == t.id))
        .map(|t| t.id.clone())
        .collect();
    // A model without a score is still a valid cost-only simulation.
    if let Some(id) = &target {
        if !quoted.contains(id) {
            quoted.push(id.clone());
        }
    }
    let selected = quoted.iter().position(|id| Some(id) == target.as_ref());
    let indices: HashMap<_, _> = quoted
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut rates = HashMap::new();
    let mut quotes = BTreeMap::new();
    let (entities, rows) = project_rows(scoped, rate, false, |call, ids| {
        if simulation.is_none() {
            return (Some(usize::from(in_period(call, period, now))), None);
        }
        let key = (call.tool, call.timestamp.map(|time| time.date_naive()));
        let prices = rates.entry(key).or_insert_with(|| {
            quoted
                .iter()
                .map(|id| crate::pricing::simulation_rate(id, call))
                .collect::<Vec<_>>()
        });
        let origin = indices.get(call.model.as_str()).copied();
        let quote = quotes.entry(ids).or_insert_with(|| Quote {
            ids,
            costs: vec![Some(0.); quoted.len()],
            source_target: origin,
        });
        if quote.source_target != origin {
            quote.source_target = None;
        }
        let mut cost = None;
        for (i, (price, total)) in prices.iter().zip(&mut quote.costs).enumerate() {
            let value = price
                .as_ref()
                .map(|p| crate::pricing::price_cost(p, call, crate::tools::Speed::Standard) * rate);
            *total = total.zip(value).map(|(a, b)| a + b);
            if Some(i) == selected {
                cost = value;
            }
        }
        (None, cost)
    });
    let (previous, current) = window.map(|w| (w.previous, w.current)).unwrap_or_default();
    Comparison {
        entities,
        rows,
        prefix,
        decimals,
        previous,
        current,
        targets,
        target,
        quality: simulation.map(|_| Quality {
            scores,
            history,
            targets: quoted,
            quotes: quotes.into_values().collect(),
        }),
    }
}

fn project_rows(
    scoped: Vec<&ParsedCall>,
    rate: f64,
    include_capabilities: bool,
    mut measure: impl FnMut(&ParsedCall, [usize; 3]) -> (Option<usize>, Option<f64>),
) -> (Vec<Entity>, Vec<Row>) {
    let labels = project_label_lookup(scoped.iter().map(|call| &call.project));
    let mut entities = Vec::new();
    let mut index = HashMap::new();
    let mut groups = BTreeMap::<(Group, bool), (Totals, i64, f64)>::new();
    let mut entity = |kind, id: String, label, provider: String| {
        *index.entry((kind, id.clone())).or_insert_with(|| {
            entities.push(Entity {
                kind,
                id,
                label,
                provider,
            });
            entities.len() - 1
        })
    };
    let mut projects = HashMap::new();
    let mut models = HashMap::new();
    let mut tools = HashMap::new();
    for call in scoped {
        let project = *projects.entry(&call.project).or_insert_with(|| {
            let id = project_identity(&call.project);
            let label = project_label(&labels, &id);
            entity(Kind::Project, id, label, String::new())
        });
        let tool = *tools.entry(call.tool).or_insert_with(|| {
            entity(
                Kind::Tool,
                call.tool.into(),
                desktop_tool_label(call.tool),
                call.tool.into(),
            )
        });
        let model = *models.entry((call.tool, &call.model)).or_insert_with(|| {
            let model = crate::models::resolve(call.tool, &call.model);
            entity(
                Kind::Model,
                model.canonical_id,
                model.display,
                model.provider.id().into(),
            )
        });
        let mut ids = vec![project, tool, model];
        // Replay groups the whole minute by project, tool, model and session.
        // Capability lists only participate in Trace and Matrix breakdowns.
        if include_capabilities {
            ids.extend(
                call.tools
                    .iter()
                    .filter_map(|name| capability(name))
                    .map(|(kind, name)| entity(kind, name.clone(), name, String::new())),
            );
            ids[3..].sort_unstable();
        }
        let (bucket, cost) = measure(call, [project, tool, model]);
        let group = Group {
            ids,
            bucket,
            session: session_key(call),
        };
        let (totals, last, simulated) = groups.entry((group, cost.is_some())).or_default();
        *simulated += cost.unwrap_or_default();
        totals.add(call, rate);
        if let Some(time) = call.timestamp {
            *last = (*last).max(time.timestamp());
        }
    }
    let rows = groups
        .into_iter()
        .map(|((group, priced), (totals, last, simulated))| Row {
            simulated: priced.then_some(simulated),
            group,
            totals,
            last,
        })
        .collect();
    (entities, rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn runway_keeps_complete_history_across_the_new_year() {
        use chrono::TimeZone;
        let now = Local
            .with_ymd_and_hms(2026, 1, 2, 12, 0, 0)
            .single()
            .unwrap();
        let mut calls = [0, 1, 2, 28, 29, -1, 0].map(|days| ParsedCall {
            tool: "codex",
            timestamp: Some((now - Duration::days(days)).to_utc()),
            cost_usd: 1.5,
            ..Default::default()
        });
        calls[6].tool = "gemini";
        let result = runway(
            &calls,
            Tool::Codex,
            &ProjectFilter::All,
            &CurrencyFormatter::usd(),
            now,
        );
        assert_eq!(result.daily, [1.5, 1.5]);
        assert_eq!(result.history[0], 1.5);
        assert_eq!(result.history.iter().sum::<f64>(), 4.5);
    }

    #[test]
    fn replay_keeps_local_days_active_minutes_and_filters_separate() {
        use chrono::TimeZone;
        let now = Local
            .with_ymd_and_hms(2026, 12, 11, 12, 0, 0)
            .single()
            .unwrap();
        let call = |seconds: i64| ParsedCall {
            tool: "gemini",
            model: "gemini-4-neon-medium".into(),
            project: "work/one".into(),
            session_id: "one".into(),
            timestamp: Some((now - Duration::seconds(seconds)).to_utc()),
            input_tokens: 12,
            cache_read_input_tokens: 20,
            cost_usd: 0.75,
            user_message: "private prompt".into(),
            bash_commands: vec!["private command".into()],
            ..Default::default()
        };
        let mut with_tools = call(45);
        with_tools.tools.push("Read".into());
        let mut other = call(1);
        other.project = "work/two".into();
        let mut codex = call(1);
        codex.tool = "codex";
        let calls = [
            call(43201),
            call(3),
            call(3600),
            with_tools,
            other,
            codex,
            ParsedCall::default(),
        ];
        let replay = |day| {
            day_replay(
                &calls,
                Period::AllTime,
                Tool::Gemini,
                &ProjectFilter::Selected {
                    identity: "work/one".into(),
                    label: "one".into(),
                },
                &CurrencyFormatter::usd(),
                now,
                day,
            )
        };
        let latest = replay(None);
        assert_eq!(latest.days, ["2026-12-11", "2026-12-10"]);
        assert_eq!(latest.day.as_deref(), Some("2026-12-11"));
        assert_eq!(latest.minutes.len(), 2);
        assert_eq!(latest.rows.len(), 2);
        assert_eq!(latest.rows[1].totals.calls, 2);
        assert_eq!(latest.rows[1].totals.spend, 1.5);
        assert_eq!(latest.rows[1].totals.tokens, 64);
        assert_eq!(latest.rows[1].group.session.as_deref(), Some("gemini:one"));
        assert!(!serde_json::to_string(&latest).unwrap().contains("private"));
        assert_eq!(replay(Some("2026-12-10")).rows.len(), 1);
        assert!(replay(Some("2026-12-09")).rows.is_empty());
    }

    #[test]
    fn combines_calls_without_losing_capabilities_sessions_or_empty_dates() {
        let now = Local::now();
        let call = ParsedCall {
            tool: "codex",
            model: "gpt-5".into(),
            project: "work/one".into(),
            timestamp: Some(now.with_timezone(&Utc)),
            session_id: "example".into(),
            input_tokens: 100,
            cost_usd: 0.125,
            tools: vec!["Read".into(), "Read".into(), "mcp__docs__list".into()],
            ..Default::default()
        };
        let mut previous = call.clone();
        previous.timestamp = Some(Utc::now() - Duration::days(8));
        let mut other = call.clone();
        other.tool = "cursor";
        let result = aggregate(
            &[call.clone(), call, previous, other],
            Period::Week,
            Tool::Codex,
            &ProjectFilter::All,
            &CurrencyFormatter::usd(),
            now,
        );
        assert_eq!(result.buckets.len(), 7);
        assert_eq!(result.rows.len(), 1);
        let row = &result.rows[0];
        assert_eq!(row.group.bucket, Some(6));
        assert_eq!(row.group.session.as_deref(), Some("codex:example"));
        assert_eq!(row.group.ids.len(), 6);
        assert_eq!(row.totals.calls, 2);
        assert_eq!(row.totals.tokens, 200);
        assert_eq!(row.totals.spend, 0.25);
        assert_eq!(result.previous.calls, 1);
    }

    #[test]
    fn rolling_hours_include_the_start_and_separate_previous_usage() {
        let now = Local::now();
        let calls = [0, 60, 61, 1_440, 1_441, 2_880, 2_881, -1].map(|minutes| ParsedCall {
            tool: "codex",
            timestamp: Some(now.to_utc() - Duration::minutes(minutes)),
            ..Default::default()
        });
        let result = aggregate(
            &calls,
            Period::Last24Hours,
            Tool::All,
            &ProjectFilter::All,
            &CurrencyFormatter::usd(),
            now,
        );
        assert_eq!(result.buckets.len(), 24);
        assert_eq!(result.previous.calls, 2);
        let buckets: Vec<_> = result
            .rows
            .iter()
            .map(|r| (r.group.bucket, r.totals.calls))
            .collect();
        assert_eq!(buckets, [(Some(0), 1), (Some(22), 1), (Some(23), 2)]);
    }

    #[test]
    fn today_compares_with_the_same_stretch_of_yesterday() {
        let at = |day, hour, minute| {
            Local
                .with_ymd_and_hms(2026, 12, day, hour, minute, 0)
                .single()
                .unwrap()
        };
        let now = at(11, 9, 30);
        let calls = [
            at(11, 0, 0),
            at(11, 9, 15),
            at(10, 0, 0),
            at(10, 9, 30),
            // Later yesterday and the day before belong to neither window.
            at(10, 9, 31),
            at(10, 23, 59),
            at(9, 23, 59),
        ]
        .map(|time| ParsedCall {
            tool: "codex",
            timestamp: Some(time.to_utc()),
            ..Default::default()
        });
        let run = |now| {
            aggregate(
                &calls,
                Period::Today,
                Tool::All,
                &ProjectFilter::All,
                &CurrencyFormatter::usd(),
                now,
            )
        };
        let result = run(now);
        assert_eq!(result.buckets.len(), 10);
        assert_eq!(result.buckets[0], "00:00");
        assert_eq!(result.buckets[9], "09:00");
        assert_eq!(result.previous.calls, 2);
        let slots: Vec<_> = result.rows.iter().map(|r| r.group.bucket).collect();
        assert_eq!(slots, [Some(0), Some(9)]);
        // The first minutes of a day still have one bucket to draw.
        assert_eq!(run(at(11, 0, 0)).buckets, ["00:00"]);

        let window = ComparisonWindow::new(Period::Today, now).unwrap();
        assert_eq!(window.previous, "12-10 00:00 – 12-10 09:30");
        assert_eq!(window.current, "12-11 00:00 – 12-11 09:30");
    }

    #[test]
    fn all_time_keeps_undated_usage_without_sending_transcript_content() {
        let now = Local::now();
        let calls: Vec<_> = (0..200)
            .map(|i| ParsedCall {
                tool: "codex",
                project: format!("work/{i}"),
                session_id: format!("session:{i}"),
                user_message: "private prompt".into(),
                bash_commands: vec!["private command".into()],
                ..Default::default()
            })
            .collect();
        let all = aggregate(
            &calls,
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &CurrencyFormatter::usd(),
            now,
        );
        assert_eq!(all.rows.len(), calls.len());
        assert!(all.buckets.is_empty());
        assert!(all.rows.iter().all(|r| r.group.bucket.is_none()));
        assert!(!serde_json::to_string(&all).unwrap().contains("private"));

        let project = ProjectFilter::Selected {
            identity: "work/154".into(),
            label: "154".into(),
        };
        let filtered = aggregate(
            &calls,
            Period::AllTime,
            Tool::All,
            &project,
            &CurrencyFormatter::usd(),
            now,
        );
        assert_eq!(filtered.rows.len(), 1);
        assert_eq!(
            filtered.rows[0].group.session.as_deref(),
            Some("codex:session:154")
        );
        let week = aggregate(
            &calls,
            Period::Week,
            Tool::All,
            &project,
            &CurrencyFormatter::usd(),
            now,
        );
        assert!(week.rows.is_empty());
        assert_eq!(week.previous.calls, 0);
    }

    #[test]
    fn comparison_covers_both_windows_and_matches_overview() {
        use chrono::TimeZone;
        let now = Local
            .with_ymd_and_hms(2026, 12, 11, 14, 0, 0)
            .single()
            .unwrap();
        let call = |hours| ParsedCall {
            tool: "codex",
            model: "gpt-5".into(),
            project: "demo".into(),
            timestamp: Some((now - Duration::hours(hours)).to_utc()),
            cost_usd: 1.5,
            input_tokens: 10,
            session_id: format!("s{hours}"),
            user_message: "secret".into(),
            bash_commands: vec!["secret".into()],
            tools: vec!["Read".into(), "Read".into()],
            ..Default::default()
        };
        let mut other = call(1);
        other.tool = "muse-code";
        let calls = [
            call(0),
            call(24),
            call(25),
            call(48),
            call(49),
            call(24 * 7),
            call(24 * 14),
            call(24 * 45),
            other,
        ];
        for period in [
            Period::Today,
            Period::Last24Hours,
            Period::Week,
            Period::ThirtyDays,
            Period::Month,
        ] {
            let result = compare(
                &calls,
                period,
                Tool::Codex,
                &ProjectFilter::All,
                &CurrencyFormatter::usd(),
                now,
                None,
            );
            let overview = aggregate(
                &calls,
                period,
                Tool::Codex,
                &ProjectFilter::All,
                &CurrencyFormatter::usd(),
                now,
            );
            let count = |n| {
                result
                    .rows
                    .iter()
                    .filter(|r| r.group.bucket == Some(n))
                    .map(|r| r.totals.calls)
                    .sum::<u64>()
            };
            assert_eq!(count(0), overview.previous.calls);
            assert_eq!(
                count(1),
                overview.rows.iter().map(|r| r.totals.calls).sum::<u64>()
            );
            if period == Period::Last24Hours {
                assert_eq!((count(0), count(1)), (2, 2));
            }
            assert!(result.rows.iter().all(|r| r.group.ids.len() == 3));
            assert!(!serde_json::to_string(&result).unwrap().contains("secret"));
        }
        assert!(compare(
            &calls,
            Period::AllTime,
            Tool::All,
            &ProjectFilter::All,
            &CurrencyFormatter::usd(),
            now,
            None
        )
        .rows
        .is_empty());
    }

    #[test]
    fn simulation_quality_matches_the_selected_model_on_every_sample_call() {
        let app = crate::app::App::default();
        let result = app.comparison(Some(""));
        let quality = result.quality.unwrap();
        assert!(!quality.quotes.is_empty());
        assert!(app.comparison(None).quality.is_none());
        for (index, id) in quality.targets.iter().enumerate() {
            let selected = app.comparison(Some(id));
            for quote in &quality.quotes {
                let prices: Option<f64> = selected
                    .rows
                    .iter()
                    .filter(|r| r.group.ids == quote.ids)
                    .map(|r| r.simulated)
                    .sum();
                match (prices, quote.costs[index]) {
                    (Some(a), Some(b)) => assert!((a - b).abs() < 1e-8, "{id}"),
                    (a, b) => assert_eq!(a, b, "{id}"),
                }
            }
        }
    }

    #[test]
    fn simulation_prices_only_the_selected_scope_and_preserves_history() {
        use crate::tools::Speed;
        let now = Local::now();
        let call = ParsedCall {
            tool: "muse-code",
            model: "muse-spark-1.3-contributor".into(),
            input_tokens: 500,
            output_tokens: 23,
            cache_read_input_tokens: 40,
            cache_creation_input_tokens: 20,
            web_search_requests: 1,
            cost_usd: 4.5,
            project: "work/sample".into(),
            speed: Speed::Fast,
            transcript_user: Some("private".into()),
            ..Default::default()
        };
        let mut other = call.clone();
        other.project = "elsewhere".into();
        let calls = [call.clone(), other];
        let simulate = |id| {
            compare(
                &calls,
                Period::AllTime,
                Tool::MuseCode,
                &ProjectFilter::Selected {
                    identity: "work/sample".into(),
                    label: "sample".into(),
                },
                &CurrencyFormatter::usd(),
                now,
                Some(id),
            )
        };
        let result = simulate("gpt-5");
        assert_eq!(result.target.as_deref(), Some("gpt-5"));
        assert!(result.quality.as_ref().unwrap().quotes[0]
            .source_target
            .is_none());
        assert_eq!(result.rows.len(), 1);
        let row = &result.rows[0];
        assert_eq!(row.totals.spend, 4.5);
        let expected = crate::pricing::cost("gpt-5", &call, Speed::Standard);
        assert!(expected > 0.);
        assert_eq!(row.simulated, Some(expected));
        assert_eq!(row.totals.tokens, 583);
        assert_eq!(calls[0], call);
        assert!(!serde_json::to_string(&result).unwrap().contains("private"));
        assert_ne!(
            simulate("nonexistent").target.as_deref(),
            Some("nonexistent")
        );
        assert_eq!(crate::pricing::simulation_rate("nonexistent", &call), None);
    }
}
