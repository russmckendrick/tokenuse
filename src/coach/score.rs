//! Practice-group scoring.
//!
//! Ported from Microsoft's AI-Engineering-Coach `analyzer-patterns.ts` (MIT,
//! Copyright (c) Microsoft Corporation): a group's penalty is the sum of the
//! severity penalties of its *triggered* rules (occurrence counts do not
//! affect the score); `score = max(0, round(100·(1 − penalty/max)))` with
//! `max = rules-in-group × 12`. Trends compare ISO-week scores: WoW is the
//! last week vs the one before; MoM is the mean of the last 4 weeks vs the
//! mean of weeks 5-8 back.

use chrono::{Local, Weekday};

use super::rules::{self, RuleGroup, RuleOutcome};
use super::CoachContext;
use crate::tools::ParsedCall;

/// Weekly trend points kept per group for the report-card sparkline.
const MAX_TREND_WEEKS: usize = 12;

#[derive(Debug, Clone)]
pub struct GroupScore {
    pub group: RuleGroup,
    pub score: u64,
    pub wow_pct: Option<i64>,
    pub mom_pct: Option<i64>,
    pub triggered: u64,
    pub total_rules: u64,
    /// Highest-penalty triggered rule, for the "top issue" line.
    pub top_rule: Option<&'static str>,
    /// Weekly score series, oldest-first, capped to the trailing
    /// [`MAX_TREND_WEEKS`] entries.
    pub trend: Vec<u64>,
}

pub fn score_for(outcomes: &[&RuleOutcome], group: RuleGroup) -> u64 {
    let total_rules = rules::rules_per_group(group);
    let max_penalty = total_rules as u32 * rules::MAX_PENALTY;
    if max_penalty == 0 {
        return 100;
    }
    let penalty: u32 = outcomes
        .iter()
        .filter(|o| o.group == group)
        .map(|o| o.effective_severity().penalty())
        .sum();
    let ratio = f64::from(penalty) / f64::from(max_penalty);
    ((100.0 * (1.0 - ratio)).round()).clamp(0.0, 100.0) as u64
}

/// Weekly per-group scores: bucket calls by local ISO week, run the full
/// rule set per bucket, score each group. Buckets are ordered oldest-first.
pub fn weekly_group_scores(calls: &[&ParsedCall]) -> (Vec<[u64; 4]>, Vec<String>) {
    let mut buckets: std::collections::BTreeMap<chrono::NaiveDate, Vec<&ParsedCall>> =
        std::collections::BTreeMap::new();
    for call in calls {
        let Some(ts) = super::exact_timestamp(call) else {
            continue;
        };
        let key = ts
            .with_timezone(&Local)
            .date_naive()
            .week(Weekday::Mon)
            .first_day();
        buckets.entry(key).or_default().push(call);
    }

    // Only the trailing 12 active weeks feed the chart and the most recent
    // eight feed the comparisons. Avoid running all rules on unused weeks.
    let skip = buckets.len().saturating_sub(MAX_TREND_WEEKS);
    buckets
        .into_iter()
        .skip(skip)
        .map(|(week, bucket)| {
            let ctx = CoachContext::new(&bucket);
            let outcomes = rules::run_rules(&ctx);
            let refs: Vec<&RuleOutcome> = outcomes.iter().collect();
            let scores = [
                score_for(&refs, RuleGroup::PromptQuality),
                score_for(&refs, RuleGroup::SessionHygiene),
                score_for(&refs, RuleGroup::CodeReview),
                score_for(&refs, RuleGroup::ToolMastery),
            ];
            (scores, week.to_string())
        })
        .unzip()
}

/// Rules-weighted mean of the group scores: a group carries the share of the
/// overall grade that its rules hold in the catalog, matching the penalty
/// model (max penalty = rules × 12).
pub fn composite_score(groups: &[GroupScore]) -> u64 {
    let total_rules: u64 = groups.iter().map(|g| g.total_rules).sum();
    if total_rules == 0 {
        return 100;
    }
    let weighted: u64 = groups.iter().map(|g| g.score * g.total_rules).sum();
    ((weighted as f64) / (total_rules as f64)).round() as u64
}

/// Coach grades on a curve (DESIGN.md "Gauges"): only A-tier scores earn the
/// good tone, B/C read as needs-attention, D/F as trouble. The desktop mirrors
/// these in `desktop/src/lib/coachTone.ts`.
pub const GRADE_TONE_GOOD: u64 = 90;
pub const GRADE_TONE_WARN: u64 = 70;

/// Report-card grade id for a 0-100 score; copy maps ids to letters.
pub fn grade_id(score: u64) -> &'static str {
    match score {
        s if s >= 97 => "a_plus",
        s if s >= 90 => "a",
        s if s >= 85 => "b_plus",
        s if s >= 80 => "b",
        s if s >= 70 => "c",
        s if s >= 60 => "d",
        _ => "f",
    }
}

fn pct_change(current: f64, previous: f64) -> Option<i64> {
    if previous <= 0.0 {
        return None;
    }
    Some((((current - previous) / previous) * 100.0).round() as i64)
}

fn group_index(group: RuleGroup) -> usize {
    match group {
        RuleGroup::PromptQuality => 0,
        RuleGroup::SessionHygiene => 1,
        RuleGroup::CodeReview => 2,
        RuleGroup::ToolMastery => 3,
    }
}

pub fn group_scores(outcomes: &[RuleOutcome], weekly: &[[u64; 4]]) -> Vec<GroupScore> {
    RuleGroup::ALL
        .into_iter()
        .map(|group| {
            let refs: Vec<&RuleOutcome> = outcomes.iter().collect();
            let score = score_for(&refs, group);
            let triggered: Vec<&RuleOutcome> =
                outcomes.iter().filter(|o| o.group == group).collect();
            let top_rule = triggered
                .iter()
                .max_by_key(|o| o.effective_severity().penalty())
                .map(|o| o.id);

            let idx = group_index(group);
            let series: Vec<u64> = weekly.iter().map(|w| w[idx]).collect();
            let wow_pct = if series.len() >= 2 {
                pct_change(
                    series[series.len() - 1] as f64,
                    series[series.len() - 2] as f64,
                )
            } else {
                None
            };
            let mom_pct = if series.len() >= 8 {
                let recent: f64 = series[series.len() - 4..].iter().sum::<u64>() as f64 / 4.0;
                let prior: f64 = series[series.len() - 8..series.len() - 4]
                    .iter()
                    .sum::<u64>() as f64
                    / 4.0;
                pct_change(recent, prior)
            } else {
                None
            };

            let trend = series[series.len().saturating_sub(MAX_TREND_WEEKS)..].to_vec();

            GroupScore {
                group,
                score,
                wow_pct,
                mom_pct,
                triggered: triggered.len() as u64,
                total_rules: rules::rules_per_group(group),
                top_rule,
                trend,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coach::rules::{RuleHit, Severity};

    fn outcome(id: &'static str, group: RuleGroup, severity: Severity) -> RuleOutcome {
        RuleOutcome {
            id,
            group,
            severity,
            hit: RuleHit::default(),
        }
    }

    #[test]
    fn score_arithmetic_matches_reference() {
        // Prompt-quality has 8 rules -> max penalty 96.
        let outcomes = [
            outcome("a", RuleGroup::PromptQuality, Severity::High), // 12
            outcome("b", RuleGroup::PromptQuality, Severity::Medium), // 7
            outcome("c", RuleGroup::PromptQuality, Severity::Low),  // 3
        ];
        let refs: Vec<&RuleOutcome> = outcomes.iter().collect();
        // 100 * (1 - 22/96) = 77.08 -> 77
        assert_eq!(score_for(&refs, RuleGroup::PromptQuality), 77);
        assert_eq!(score_for(&refs, RuleGroup::CodeReview), 100);
    }

    #[test]
    fn escalated_outcomes_penalize_as_high() {
        let mut escalated = outcome("a", RuleGroup::CodeReview, Severity::Low);
        escalated.hit.escalate = true;
        let refs = [&escalated];
        // Code-review has 5 rules -> max 60; penalty 12 -> 100*(1-0.2)=80.
        assert_eq!(score_for(&refs, RuleGroup::CodeReview), 80);
    }

    #[test]
    fn weekly_labels_follow_the_last_twelve_active_local_weeks() {
        use chrono::TimeZone;
        let calls: Vec<_> = (0..14)
            .rev()
            .map(|week| {
                let mut call = crate::coach::testutil::call("a", 0, "test");
                let start = Local.with_ymd_and_hms(2025, 12, 30, 12, 0, 0).unwrap();
                call.timestamp = Some((start + chrono::Duration::weeks(week * 2)).to_utc());
                call
            })
            .collect();
        let (scores, dates) = weekly_group_scores(&calls.iter().collect::<Vec<_>>());
        assert_eq!(scores.len(), MAX_TREND_WEEKS);
        assert_eq!(dates.len(), scores.len());
        assert_eq!(dates[0], "2026-01-26");
        assert_eq!(dates[1], "2026-02-09");
        assert_eq!(dates.last().unwrap(), "2026-06-29");
    }

    #[test]
    fn trends_need_enough_weeks() {
        let outcomes: Vec<RuleOutcome> = Vec::new();
        let weekly = vec![[80, 100, 100, 100], [90, 100, 100, 100]];
        let scores = group_scores(&outcomes, &weekly);
        let pq = &scores[0];
        assert_eq!(pq.wow_pct, Some(13), "90 vs 80 rounds to +13%");
        assert_eq!(pq.mom_pct, None, "needs 8 weekly buckets");
        assert_eq!(pq.score, 100);
        assert_eq!(pq.triggered, 0);
        assert_eq!(pq.trend, vec![80, 90], "weekly series kept oldest-first");
    }

    #[test]
    fn trend_caps_at_trailing_twelve_weeks() {
        let outcomes: Vec<RuleOutcome> = Vec::new();
        let weekly: Vec<[u64; 4]> = (0..15).map(|i| [60 + i, 100, 100, 100]).collect();
        let scores = group_scores(&outcomes, &weekly);
        let pq = &scores[0];
        assert_eq!(pq.trend.len(), MAX_TREND_WEEKS);
        assert_eq!(pq.trend[0], 63, "oldest retained week first");
        assert_eq!(*pq.trend.last().unwrap(), 74, "newest week last");
    }

    fn weighted(group: RuleGroup, score: u64, total_rules: u64) -> GroupScore {
        GroupScore {
            group,
            score,
            wow_pct: None,
            mom_pct: None,
            triggered: 0,
            total_rules,
            top_rule: None,
            trend: Vec::new(),
        }
    }

    #[test]
    fn composite_weights_groups_by_rule_count() {
        let groups = [
            weighted(RuleGroup::PromptQuality, 78, 8),
            weighted(RuleGroup::SessionHygiene, 88, 9),
            weighted(RuleGroup::CodeReview, 100, 5),
            weighted(RuleGroup::ToolMastery, 88, 5),
        ];
        // (78*8 + 88*9 + 100*5 + 88*5) / 27 = 2356/27 = 87.26 -> 87
        assert_eq!(composite_score(&groups), 87);
        assert_eq!(composite_score(&[]), 100, "no groups -> clean slate");
    }

    #[test]
    fn grade_boundaries_match_scale() {
        for (score, id) in [
            (100, "a_plus"),
            (97, "a_plus"),
            (96, "a"),
            (90, "a"),
            (89, "b_plus"),
            (85, "b_plus"),
            (84, "b"),
            (80, "b"),
            (79, "c"),
            (70, "c"),
            (69, "d"),
            (60, "d"),
            (59, "f"),
            (0, "f"),
        ] {
            assert_eq!(grade_id(score), id, "score {score}");
        }
    }
}
