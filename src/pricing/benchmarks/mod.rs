//! Task-specific results shipped with the upstream rates. Benchmark identities
//! are intentionally independent of billing aliases and tool display names.
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "refresh-prices")]
pub(crate) mod download;
#[cfg(feature = "refresh-prices")]
mod live;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Suite {
    Coding,
    LongAgentic,
    Mirrorcode,
    Arena,
    Terminal,
    Aider,
    Frontier,
}

impl Suite {
    pub(crate) fn live(self) -> bool {
        matches!(self, Self::Coding | Self::LongAgentic)
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Book {
    pub checked_at: NaiveDate,
    pub input_sha256: BTreeMap<String, String>,
    pub scores: Vec<Score>,
    // v1.4.0 reads the same book and knows only the original four suite IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_scores: Vec<Score>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub livebench_history: Vec<Score>,
}

impl Book {
    pub(super) fn validate(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        let mut dates = BTreeMap::new();
        let mut suites = BTreeSet::new();
        let valid_text = |s: &str| !s.is_empty() && s.len() <= 160 && !s.contains(char::is_control);
        let extra = |s: &Score| matches!(s.suite, Suite::Terminal | Suite::Aider | Suite::Frontier);
        if self.scores.len() + self.additional_scores.len() + self.livebench_history.len() > 4096
            || self.scores.iter().any(extra)
            || !self.additional_scores.iter().all(extra)
            || self.input_sha256.is_empty()
            || self
                .input_sha256
                .values()
                .any(|v| v.len() != 64 || !v.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Err("invalid benchmark snapshot".into());
        }
        let mut archived = BTreeMap::<NaiveDate, BTreeSet<Suite>>::new();
        for (row, historical) in self
            .scores
            .iter()
            .chain(&self.additional_scores)
            .map(|r| (r, false))
            .chain(self.livebench_history.iter().map(|r| (r, true)))
        {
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
                Suite::Terminal | Suite::Aider | Suite::Frontier => {
                    (0.0..=100.).contains(&row.score)
                        && row.stderr.is_none_or(|v| (0.0..=100.).contains(&v))
                        && row.harness.as_deref().is_some_and(valid_text)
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
                || row.harness.as_deref().is_some_and(|s| !valid_text(s))
                || !seen.insert((
                    row.suite,
                    &row.target,
                    &row.effort,
                    historical.then_some(row.date),
                ))
            {
                return Err("invalid or duplicate benchmark result".into());
            }
            // MirrorCode records individual experiment dates. Both LiveBench
            // suites must describe the exact same release.
            if historical {
                if !row.suite.live() || dates.get(&false).is_none_or(|date| row.date >= *date) {
                    return Err("invalid LiveBench history".into());
                }
                archived.entry(row.date).or_default().insert(row.suite);
                continue;
            }
            if (row.suite.live() || row.suite == Suite::Arena)
                && *dates.entry(row.suite == Suite::Arena).or_insert(row.date) != row.date
            {
                return Err("mixed benchmark releases".into());
            }
            suites.insert(row.suite);
        }
        if archived.len() > 6
            || archived.values().any(|s| s.len() != 2)
            || suites.len()
                != if self.additional_scores.is_empty() {
                    4
                } else {
                    7
                }
        {
            return Err("missing benchmark suite".into());
        }
        Ok(())
    }
}

pub(crate) fn scores() -> (Vec<Score>, Vec<Score>) {
    super::with_configured(|book| {
        book.benchmarks
            .as_ref()
            // A previously downloaded v1.4.0 book can have the same checked
            // date as this build. Keep its rates and use the complete scores.
            .filter(|b| !b.additional_scores.is_empty())
            .or_else(|| super::PriceTable::embedded().benchmarks.as_ref())
            .map(|b| {
                (
                    b.scores
                        .iter()
                        .chain(&b.additional_scores)
                        .cloned()
                        .collect(),
                    b.livebench_history.clone(),
                )
            })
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
        // Books published before extended coverage remain usable.
        let extra = std::mem::take(&mut book.additional_scores);
        book.validate().unwrap();
        book.additional_scores = extra;
        let mut archived = book.scores.iter().find(|s| s.suite.live()).unwrap().clone();
        book.livebench_history.push(archived.clone());
        assert!(book.validate().is_err());
        book.livebench_history.pop();
        archived.suite = Suite::Terminal;
        book.scores.push(archived);
        assert!(book.validate().is_err());
        book.scores.pop();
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
