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
use chrono::{DateTime, Datelike, Duration, Local, Months};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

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
}

pub(crate) fn buckets(period: Period, now: DateTime<Local>, calls: &[&ParsedCall]) -> Vec<String> {
    let today = now.date_naive();
    let days = match period {
        Period::Today => {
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
        // Labels denote interval starts. The newest interval also includes now.
        Period::Today => {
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
    let previous_start = match period {
        Period::Today => Some(now - Duration::hours(48)),
        Period::Week => Some(now - Duration::days(13)),
        Period::ThirtyDays => Some(now - Duration::days(59)),
        Period::Month => Some(now - Duration::days(i64::from(now.day() * 2 - 1))),
        Period::AllTime => None,
    };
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
        } else if let (Some(start), Some(time)) = (previous_start, call.timestamp) {
            let local = time.with_timezone(&Local);
            if local <= now
                && (if period == Period::Today {
                    local >= start
                } else {
                    local.date_naive() >= start.date_naive()
                })
            {
                previous.add(call, rate);
            }
        }
    }

    let buckets = buckets(period, now, &scoped);
    let labels = project_label_lookup(scoped.iter().map(|call| &call.project));
    let mut entities = Vec::new();
    let mut index = HashMap::new();
    let mut groups = BTreeMap::<Group, (Totals, i64)>::new();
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
        ids.extend(
            call.tools
                .iter()
                .filter_map(|name| capability(name))
                .map(|(kind, name)| entity(kind, name.clone(), name, String::new())),
        );
        ids[3..].sort_unstable();
        let group = Group {
            ids,
            bucket: call
                .timestamp
                .and_then(|ts| bucket(ts.with_timezone(&Local), period, now, buckets.len())),
            session: session_key(call),
        };
        let (totals, last) = groups.entry(group).or_default();
        totals.add(call, rate);
        if let Some(time) = call.timestamp {
            *last = (*last).max(time.timestamp());
        }
    }
    let rows = groups
        .into_iter()
        .map(|(group, (totals, last))| Row {
            group,
            totals,
            last,
        })
        .collect();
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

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
            Period::Today,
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
}
