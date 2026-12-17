//! The public site publishes a literal release list in its entry bundle.
//! Treat both documents strictly as data. No script or URL is ever evaluated.
use super::{
    download::{livebench, Sources, MIB},
    Book, Score, Suite,
};
use chrono::NaiveDate;
use color_eyre::{
    eyre::{ensure, ContextCompat},
    Result,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const HOST: &str = "https://livebench.ai";

fn bundle(html: &str) -> Result<String> {
    let mut scripts = html.split("src=\"./static/js/main.").skip(1);
    let hash = scripts
        .next()
        .and_then(|s| s.split_once(".js\""))
        .map(|(h, _)| h)
        .context("missing LiveBench bundle")?;
    ensure!(
        scripts.next().is_none()
            && (8..=64).contains(&hash.len())
            && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "unexpected LiveBench bundle"
    );
    Ok(format!("{HOST}/static/js/main.{hash}.js"))
}

fn latest(js: &str, today: NaiveDate) -> Result<NaiveDate> {
    let mut found = None;
    for part in js.split('[').filter(|s| s.starts_with("\"20")) {
        let Some((list, _)) = part.split_once(']') else {
            continue;
        };
        // The page also carries a separate ISO-dated v1 archive.
        if list.as_bytes().get(5) == Some(&b'-') {
            continue;
        }
        if list.len() > 4096 || !list.contains("\",\"20") {
            continue;
        }
        let mut previous = None;
        for date in list.split(',') {
            let value = date
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .context("invalid release list")?;
            ensure!(
                value.len() == 8 && value.bytes().all(|b| b.is_ascii_digit()),
                "invalid release date"
            );
            let day = NaiveDate::parse_from_str(value, "%Y%m%d")?;
            ensure!(
                day <= today && previous.is_none_or(|p| p < day),
                "future or unordered LiveBench release"
            );
            previous = Some(day);
        }
        ensure!(found.is_none(), "ambiguous LiveBench release lists");
        found = previous;
    }
    found.context("no LiveBench release list")
}

fn validate(rows: &[Score], sources: &Sources) -> Result<()> {
    for suite in [Suite::Coding, Suite::LongAgentic] {
        let mut keys = std::collections::BTreeSet::new();
        for row in rows.iter().filter(|r| r.suite == suite) {
            ensure!(
                (0.0..=100.).contains(&row.score) && keys.insert((&row.target, &row.effort)),
                "duplicate or invalid LiveBench score"
            );
        }
        ensure!(
            !keys.is_empty() && keys.len() * 4 >= sources.livebench.len() * 3,
            "LiveBench coverage dropped"
        );
    }
    Ok(())
}

pub(super) struct Snapshot {
    pub rows: Vec<Score>,
    pub history: Vec<Score>,
    pub hashes: BTreeMap<String, String>,
}

// Older scores are independently inspected by edition, never blended into a newer one.
pub(super) fn update(
    today: NaiveDate,
    sources: &Sources,
    previous: &Book,
    mut get: impl FnMut(&str, u64) -> Result<Vec<u8>>,
) -> Result<Snapshot> {
    let mut hashes = BTreeMap::new();
    let mut read = |path: &str| -> Result<Vec<u8>> {
        let raw = get(path, MIB)?;
        hashes.insert(path.to_string(), format!("{:x}", Sha256::digest(&raw)));
        Ok(raw)
    };
    let entry = bundle(std::str::from_utf8(&read(&format!("{HOST}/"))?)?)?;
    let day = latest(std::str::from_utf8(&read(&entry)?)?, today)?;
    let current = previous
        .scores
        .iter()
        .find(|s| s.suite.live())
        .context("no previous edition")?
        .date;
    ensure!(day >= current, "LiveBench release moved backwards");
    let base = format!("{HOST}/data/{}", day.format("%Y%m%d"));
    let notes = read(&format!("{base}/notes.json"))?;
    let text: Vec<String> = serde_json::from_slice(&notes)?;
    // Normalise JSON whitespace. A changed scoring or effort rule needs review.
    let canonical = serde_json::to_vec(&text)?;
    ensure!(
        [&notes, &canonical].iter().any(|b| sources
            .livebench_reviewed_notes
            .contains(&format!("{:x}", Sha256::digest(b)))),
        "LiveBench methodology changed"
    );
    let categories: serde_json::Value =
        serde_json::from_slice(&read(&format!("{base}/categories.json"))?)?;
    ensure!(
        categories["Coding"] == serde_json::json!(["coding"])
            && categories["Long Agentic"] == serde_json::json!(["long_agentic"]),
        "LiveBench categories changed"
    );
    let rows = livebench(&read(&format!("{base}/table.csv"))?, sources, day)?;
    validate(&rows, sources)?;

    let mut history = previous.livebench_history.clone();
    if current < day {
        history.extend(previous.scores.iter().filter(|s| s.suite.live()).cloned());
    }
    let mut dates = history.iter().map(|s| s.date).collect::<Vec<_>>();
    dates.sort_unstable_by(|a, b| b.cmp(a));
    dates.dedup();
    dates.truncate(6);
    history.retain(|s| dates.contains(&s.date));
    for date in dates {
        let prefix = format!("{HOST}/data/{}/", date.format("%Y%m%d"));
        for (url, digest) in &previous.input_sha256 {
            if url.starts_with(&prefix) {
                hashes.insert(url.clone(), digest.clone());
            }
        }
    }
    Ok(Snapshot {
        rows,
        history,
        hashes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_compatible_new_release_archives_the_old_pair_but_changed_rules_are_rejected() {
        let mut sources: Sources =
            serde_json::from_str(include_str!("../../../costs/benchmark-sources.json")).unwrap();
        let previous = crate::pricing::PriceTable::embedded()
            .benchmarks
            .as_ref()
            .unwrap();
        let current = previous
            .scores
            .iter()
            .find(|s| s.suite.live())
            .unwrap()
            .date;
        let today = current.succ_opt().unwrap();
        let notes = br#"["same scoring"]"#;
        sources.livebench_reviewed_notes = vec![format!("{:x}", Sha256::digest(notes))];
        let table = "model,coding,long_agentic\n".to_owned()
            + &sources
                .livebench
                .keys()
                .map(|k| format!("{k},52,66\n"))
                .collect::<String>();
        let read = |url: &str, _limit: u64| {
            Ok(match url.rsplit('/').next().unwrap() {
                "" => br#"src="./static/js/main.abc01234.js""#.to_vec(),
                "main.abc01234.js" => format!(
                    r#"["{}","{}"]"#,
                    current.format("%Y%m%d"),
                    today.format("%Y%m%d")
                )
                .into_bytes(),
                "categories.json" => {
                    br#"{"Coding":["coding"],"Long Agentic":["long_agentic"]}"#.to_vec()
                }
                "notes.json" => notes.to_vec(),
                "table.csv" => table.as_bytes().to_vec(),
                _ => panic!("unexpected URL"),
            })
        };
        let next = update(today, &sources, previous, read).unwrap();
        assert!(next.rows.iter().all(|s| s.date == today));
        assert!(next.history.iter().any(|s| s.date == current));
        sources.livebench_reviewed_notes.clear();
        assert!(update(today, &sources, previous, read).is_err());
    }

    #[test]
    fn allow_only_one_same_origin_entry_and_an_ordered_calendar() {
        let today = NaiveDate::from_ymd_opt(2027, 1, 7).unwrap();
        assert!(bundle("src=\"./static/js/main.1234abcd.js\"").is_ok());
        for path in [
            "src=\"https://bad.example/main.1234abcd.js\"",
            "src=\"./static/js/main.1234/../../foo.js\"",
        ] {
            assert!(bundle(path).is_err());
        }
        assert_eq!(
            latest(
                "v1=[\"2024-01-01\",\"2024-02-02\"];x=[\"20261216\",\"20270107\"]",
                today
            )
            .unwrap(),
            today
        );
        for bad in [
            "[]",
            "[\"20261131\",\"20261216\"]",
            "[\"20261216\",\"20270108\"]",
            "[\"20261216\",\"20261201\"]",
            "[\"20261010\",\"20261216\"],[\"20261010\",\"20261216\"]",
        ] {
            assert!(latest(bad, today).is_err());
        }
    }
}
