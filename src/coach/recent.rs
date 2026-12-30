//! Short-window coaching shares the report's detectors, without its setup
//! scan, calendar or scoring. Only aggregate advice leaves the app window.
use super::{exact_timestamp, is_coached, rules, CoachContext};
use crate::{copy, tools::ParsedCall};
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize)]
pub struct Recent {
    pub end: i64,
    pub turns: [u64; 12],
    pub previous: [u64; 12],
    pub signals: Vec<Signal>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Signal {
    pub id: &'static str,
    pub severity: &'static str,
    pub summary: String,
    pub session: Option<String>,
    pub at: Option<i64>,
}

fn bins(ctx: &CoachContext, start: DateTime<Utc>) -> [u64; 12] {
    let mut counts = [0; 12];
    for time in ctx.turns().filter_map(|turn| turn.timestamp) {
        counts[((time - start).num_minutes() / 15).min(11) as usize] += 1;
    }
    counts
}

pub(crate) fn assess<'a>(
    calls: impl Iterator<Item = &'a ParsedCall>,
    now: DateTime<Utc>,
    ignored: &BTreeSet<String>,
) -> Recent {
    let start = now - Duration::hours(3);
    let earlier = start - Duration::hours(3);
    let mut calls: Vec<_> = calls
        .filter(|c| {
            is_coached(c) && exact_timestamp(c).is_some_and(|t| (earlier..=now).contains(&t))
        })
        .collect();
    calls.sort_by_key(|c| c.timestamp);
    let split = calls.partition_point(|c| c.timestamp < Some(start));
    let previous = bins(&CoachContext::new(&calls[..split]), earlier);
    let ctx = CoachContext::new(&calls[split..]).with_ignored_prompts(ignored);
    let mut signals = Vec::new();
    for rule in rules::all_rules() {
        if !matches!(
            rule.id,
            "runaway-agent-loops"
                | "high-cancellation"
                | "repeated-prompts"
                | "slow-responses"
                | "speed-accept"
                | "cache-hit-starvation"
                | "retry-loops"
        ) {
            continue;
        }
        let Some(hit) = (rule.detect)(&ctx) else {
            continue;
        };
        // One interruption in a short session shouldn't trigger a nudge.
        if rule.id == "high-cancellation" && hit.occurrences < 3 {
            continue;
        }
        let evidence = hit
            .examples
            .iter()
            .filter(|e| e.session_key.is_some())
            .max_by_key(|e| e.at);
        let severity = if hit.escalate {
            rules::Severity::High
        } else {
            rule.severity
        };
        let summary = copy::template(
            &copy::copy().coach.rules[rule.id].when_triggered,
            &[
                ("count", hit.occurrences.to_string()),
                ("total", hit.total.to_string()),
                ("stat", hit.stat.unwrap_or_default()),
                ("pct", format!("{}%", hit.pct.unwrap_or_default())),
            ],
        );
        signals.push(Signal {
            id: rule.id,
            severity: severity.id(),
            summary,
            session: evidence.and_then(|e| e.session_key.clone()),
            at: evidence.and_then(|e| e.at).map(|at| at.timestamp()),
        });
    }
    signals.sort_by_key(|s| (s.severity != "high", std::cmp::Reverse(s.at)));
    Recent {
        end: now.timestamp(),
        turns: bins(&ctx, start),
        previous,
        signals,
    }
}

pub(crate) fn sample() -> Recent {
    let now = Utc::now();
    let calls: Vec<_> = (0..42)
        .map(|i| ParsedCall {
            tool: "codex",
            session_id: format!("example-{i}"),
            timestamp: Some(now - Duration::minutes((i * i * 7) % 359)),
            timestamp_quality: crate::tools::TimestampQuality::Exact,
            user_message: format!("Check the output for case {i}").into(),
            is_canceled: i % 4 == 0,
            tools: vec!["Read".to_owned(); if i % 5 == 0 { 42 } else { 2 }],
            ..Default::default()
        })
        .collect();
    assess(calls.iter(), now, &BTreeSet::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coach::testutil::call;

    #[test]
    fn cancellations_need_three_interruptions_with_exact_times() {
        let mut calls = [0, 1, 2].map(|i| call(&format!("s{i}"), i, "test"));
        let now = calls[2].timestamp.unwrap();
        for c in &mut calls {
            c.is_canceled = true;
        }
        let ignored = BTreeSet::new();
        let result = assess(calls.iter(), now, &ignored);
        assert_eq!(result.signals[0].id, "high-cancellation");
        assert_eq!(
            result.signals[0].summary,
            "3 of 3 turns (100%) were interrupted."
        );
        calls[0].timestamp_quality = crate::tools::TimestampQuality::Session;
        assert!(assess(calls.iter(), now, &ignored).signals.is_empty());
    }

    #[test]
    fn recent_windows_exclude_scripts_future_and_ignored_prompt_findings() {
        let mut calls = [0, 179, 180, 340, 360, 361, 350]
            .map(|i| call(&i.to_string(), i, "check the same thing"));
        let now = calls[4].timestamp.unwrap();
        calls[6].interaction_mode = crate::tools::InteractionMode::Headless;
        let result = assess(calls.iter().rev(), now, &BTreeSet::new());
        assert_eq!(result.turns.iter().sum::<u64>(), 3);
        assert_eq!(result.previous.iter().sum::<u64>(), 2);
        assert_eq!(result.signals[0].id, "repeated-prompts");
        assert!(!result.signals[0].summary.contains("check the same"));
        let ignored = BTreeSet::from(["check the same thing".into()]);
        assert!(assess(calls.iter(), now, &ignored).signals.is_empty());
    }
}
