//! Task-specific results shipped with the upstream rates. Benchmark identities
//! are intentionally independent of billing aliases and tool display names.
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "refresh-prices")]
pub(crate) mod download;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Suite {
    Coding,
    LongAgentic,
    Mirrorcode,
    Arena,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    pub suite: Suite,
    pub target: String,
    pub model: String,
    pub effort: String,
    pub date: NaiveDate,
    pub score: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stderr: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sessions: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Book {
    pub checked_at: NaiveDate,
    pub input_sha256: BTreeMap<String, String>,
    pub scores: Vec<Score>,
}

impl Book {
    pub(super) fn validate(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        let mut dates = BTreeMap::new();
        let mut suites = BTreeSet::new();
        let valid_text = |s: &str| !s.is_empty() && s.len() <= 160 && !s.contains(char::is_control);
        if self.scores.len() > 4096
            || self.input_sha256.is_empty()
            || self
                .input_sha256
                .values()
                .any(|v| v.len() != 64 || !v.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Err("invalid benchmark snapshot".into());
        }
        for row in &self.scores {
            let valid = match row.suite {
                Suite::Arena => {
                    row.interval.is_some_and(|[lo, hi]| {
                        lo.is_finite()
                            && hi.is_finite()
                            && lo <= row.score
                            && row.score <= hi
                            && lo >= 0.
                            && hi <= 100_000.
                    }) && row.sessions.is_some_and(|n| n > 0 && n <= 1_000_000_000)
                }
                Suite::Mirrorcode => {
                    (0.0..=100.).contains(&row.score)
                        && row.stderr.is_none_or(|v| (0.0..=100.).contains(&v))
                        && row.run.as_deref().is_some_and(valid_text)
                }
                Suite::Coding | Suite::LongAgentic => (0.0..=100.).contains(&row.score),
            };
            if !valid
                || row.date > self.checked_at
                || !valid_text(&row.model)
                || !valid_text(&row.target)
                || !matches!(
                    row.effort.as_str(),
                    "" | "max" | "xhigh" | "high" | "medium" | "low"
                )
                || !seen.insert((row.suite, &row.target, &row.effort))
            {
                return Err("invalid or duplicate benchmark result".into());
            }
            // MirrorCode records individual experiment dates. Both LiveBench
            // suites must describe the exact same release.
            if row.suite != Suite::Mirrorcode
                && *dates.entry(row.suite == Suite::Arena).or_insert(row.date) != row.date
            {
                return Err("mixed benchmark releases".into());
            }
            suites.insert(row.suite);
        }
        if suites.len() != 4 {
            return Err("missing benchmark suite".into());
        }
        Ok(())
    }
}

pub(crate) fn scores() -> Vec<Score> {
    super::with_configured(|book| {
        book.benchmarks
            .as_ref()
            .or_else(|| super::PriceTable::embedded().benchmarks.as_ref())
            .map(|b| b.scores.clone())
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_snapshot_is_complete_and_invalid_updates_are_rejected() {
        let mut book =
            serde_json::from_str::<super::super::UpstreamBook>(super::super::EMBEDDED_UPSTREAM)
                .unwrap()
                .benchmarks
                .unwrap();
        book.validate().unwrap();
        book.scores.push(book.scores[0].clone());
        assert!(book.validate().is_err());
        book.scores.pop();
        let idx = book
            .scores
            .iter()
            .position(|s| s.suite == Suite::Arena)
            .unwrap();
        book.scores[idx].interval = Some([10., 1.]);
        assert!(book.validate().is_err());
        book.scores.retain(|r| r.suite != Suite::Arena);
        assert!(book.validate().is_err());
        book.scores[0].score = f64::NAN;
        assert!(book.validate().is_err());
    }
}
