//! Maintainer refresh only. The desktop downloads the published JSON, never
//! third-party archives, executable code, model traces or evaluation prompts.
use super::{Book, Score, Suite};
use chrono::{DateTime, NaiveDate};
use color_eyre::{
    eyre::{ensure, Context, ContextCompat},
    Result,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read},
    time::Duration,
};

const MIB: u64 = 1024 * 1024;
const EPOCH: &str = "https://epoch.ai/data/benchmark_data.zip";
const ARENA: &str = "https://datasets-server.huggingface.co/rows?dataset=lmarena-ai%2Fleaderboard-dataset&config=agent_capability&split=latest";
const CONFIG: &str = include_str!("../../../costs/benchmark-sources.json");

#[derive(Deserialize)]
struct Sources {
    livebench_release: String,
    livebench_notes_sha256: String,
    livebench: BTreeMap<String, Mapping>,
    mirrorcode: BTreeMap<String, Mapping>,
    arena_code: BTreeMap<String, Mapping>,
}

#[derive(Deserialize)]
struct Mapping {
    target: String,
    effort: String,
    organization: String,
}

impl Mapping {
    fn score(&self, suite: Suite, model: &str, date: NaiveDate, score: f64) -> Score {
        Score {
            suite,
            model: model.to_owned(),
            target: self.target.clone(),
            effort: self.effort.clone(),
            date,
            score,
            stderr: None,
            run: None,
            sessions: None,
            interval: None,
        }
    }
}

pub(in crate::pricing) fn fetch(date: NaiveDate) -> Result<Book> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(45)))
        .build()
        .into();
    let mut hashes = BTreeMap::new();
    let mut get = |url: &str, limit| -> Result<Vec<u8>> {
        let mut response = agent
            .get(url)
            .call()
            .wrap_err_with(|| format!("fetch {url}"))?;
        ensure!(response.status() == 200, "unexpected HTTP status for {url}");
        let raw = response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()?;
        hashes.insert(url.to_owned(), format!("{:x}", Sha256::digest(&raw)));
        Ok(raw)
    };
    let sources: Sources = serde_json::from_str(CONFIG)?;
    let release = &sources.livebench_release;
    let day = NaiveDate::parse_from_str(release, "%Y%m%d")?;
    let base = format!("https://livebench.ai/data/{release}");
    let notes = get(&format!("{base}/notes.json"), MIB)?;
    ensure!(
        format!("{:x}", Sha256::digest(&notes)) == sources.livebench_notes_sha256,
        "LiveBench scoring notes changed, review release and effort mappings"
    );
    let mut scores = livebench(&get(&format!("{base}/table.csv"), MIB)?, &sources, day)
        .wrap_err("parse LiveBench")?;
    scores.extend(mirrorcode(&get(EPOCH, 12 * MIB)?, &sources).wrap_err("parse MirrorCode")?);
    scores.extend(
        arena(&sources, |offset| {
            let raw = get(&format!("{ARENA}&offset={offset}&length=100"), 2 * MIB)?;
            Ok(serde_json::from_slice(&raw)?)
        })
        .wrap_err("parse Arena Coding Index")?,
    );
    scores.sort_by(|a, b| (a.suite, &a.target, &a.effort).cmp(&(b.suite, &b.target, &b.effort)));
    let book = Book {
        checked_at: date,
        input_sha256: hashes,
        scores,
    };
    book.validate().map_err(color_eyre::eyre::Error::msg)?;
    // A renamed column or leaderboard subset must never silently erase a
    // large fraction of the reviewed configurations in the weekly commit.
    for (suite, expected) in [
        (Suite::Coding, sources.livebench.len()),
        (Suite::LongAgentic, sources.livebench.len()),
        (Suite::Mirrorcode, sources.mirrorcode.len()),
        (Suite::Arena, sources.arena_code.len()),
    ] {
        let found = book.scores.iter().filter(|s| s.suite == suite).count();
        ensure!(
            found * 4 >= expected * 3,
            "review benchmark coverage for {suite:?}: {found}/{expected}"
        );
    }
    Ok(book)
}

fn csv<'a>(raw: &'a [u8], required: &[&str]) -> Result<csv::Reader<&'a [u8]>> {
    let mut reader = csv::Reader::from_reader(raw);
    let headers = reader.headers()?;
    ensure!(
        required
            .iter()
            .all(|name| headers.iter().filter(|h| h == name).count() == 1),
        "missing or ambiguous CSV column"
    );
    Ok(reader)
}

fn livebench(raw: &[u8], sources: &Sources, day: NaiveDate) -> Result<Vec<Score>> {
    #[derive(Deserialize)]
    struct Row {
        model: String,
        coding: String,
        long_agentic: String,
    }
    let mut data = Vec::new();
    let mut reader = csv(raw, &["model", "coding", "long_agentic"])?;
    for row in reader.deserialize::<Row>() {
        let row = row?;
        let Some(mapping) = sources.livebench.get(&row.model) else {
            continue;
        };
        for (suite, value) in [
            (Suite::Coding, row.coding),
            (Suite::LongAgentic, row.long_agentic),
        ] {
            let value = value.trim();
            if !value.is_empty() && !value.eq_ignore_ascii_case("n/a") {
                data.push(mapping.score(suite, &row.model, day, value.parse()?));
            }
        }
    }
    Ok(data)
}

fn mirrorcode(raw: &[u8], sources: &Sources) -> Result<Vec<Score>> {
    #[derive(Deserialize)]
    struct Run {
        #[serde(rename = "Model version")]
        model: String,
        #[serde(rename = "Organization")]
        organization: String,
        #[serde(rename = "Started at")]
        started: String,
        id: String,
        mean_score: f64,
        stderr: Option<f64>,
    }

    let mut zip = zip::ZipArchive::new(Cursor::new(raw))?;
    ensure!(zip.len() <= 1024, "too many Epoch ZIP members");
    let file = zip.by_name("mirrorcode.csv")?;
    let size = file.size();
    ensure!(
        size <= 2 * MIB && file.is_file(),
        "invalid MirrorCode file size or type"
    );
    let mut bytes = Vec::new();
    file.take(2 * MIB + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 == size, "unexpected MirrorCode size");
    let mut reader = csv(
        &bytes,
        &[
            "Model version",
            "Organization",
            "Started at",
            "id",
            "mean_score",
            "stderr",
        ],
    )?;
    let mut scores = Vec::new();
    let mut runs = BTreeSet::new();
    for r in reader.deserialize::<Run>() {
        let r = r?;
        let Some(mapping) = sources.mirrorcode.get(&r.model) else {
            continue;
        };
        ensure!(
            r.organization == mapping.organization && runs.insert(r.id.clone()),
            "ambiguous MirrorCode run"
        );
        let date = DateTime::parse_from_rfc3339(&r.started)?.date_naive();
        let mut score = mapping.score(Suite::Mirrorcode, &r.model, date, r.mean_score * 100.);
        score.stderr = r.stderr.map(|s| s * 100.);
        score.run = Some(r.id);
        scores.push(score);
    }
    Ok(scores)
}

#[derive(Deserialize)]
struct Page {
    num_rows_total: usize,
    partial: bool,
    rows: Vec<Element>,
}

#[derive(Deserialize)]
struct Element {
    row: ArenaRow,
    truncated_cells: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct ArenaRow {
    model_name: String,
    organization: String,
    category: String,
    leaderboard_publish_date: NaiveDate,
    index_score: Option<f64>,
    index_score_ci_lower: Option<f64>,
    index_score_ci_upper: Option<f64>,
    session_count: Option<u64>,
}

fn arena(sources: &Sources, mut page: impl FnMut(usize) -> Result<Page>) -> Result<Vec<Score>> {
    let mut total = None;
    let mut date = None;
    let mut seen = BTreeSet::new();
    let mut scores = Vec::new();
    loop {
        let offset = seen.len();
        let batch = page(offset)?;
        let end = *total.get_or_insert(batch.num_rows_total);
        ensure!(
            !batch.partial
                && end == batch.num_rows_total
                && (1..=2000).contains(&end)
                && batch.rows.len() == (end - offset).min(100),
            "incomplete Arena snapshot"
        );
        for elem in batch.rows {
            let r = elem.row;
            ensure!(
                elem.truncated_cells.is_none_or(|v| v.is_empty())
                    && *date.get_or_insert(r.leaderboard_publish_date)
                        == r.leaderboard_publish_date
                    && seen.insert((r.category.clone(), r.model_name.clone())),
                "mixed or duplicate Arena rows"
            );
            if r.category != "code" {
                continue;
            }
            let Some(mapping) = sources.arena_code.get(&r.model_name) else {
                continue;
            };
            ensure!(
                mapping.organization == r.organization,
                "Arena organization changed"
            );
            let mut score = mapping.score(
                Suite::Arena,
                &r.model_name,
                r.leaderboard_publish_date,
                r.index_score.wrap_err("missing Arena index")?,
            );
            score.interval = r
                .index_score_ci_lower
                .zip(r.index_score_ci_upper)
                .map(|(lo, hi)| [lo, hi]);
            score.sessions = r.session_count;
            scores.push(score);
        }
        if seen.len() == end {
            break;
        }
    }
    Ok(scores)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn config() -> Sources {
        serde_json::from_str(CONFIG).unwrap()
    }

    #[test]
    fn livebench_preserves_zero_and_requires_exact_snapshots() {
        let raw =
            b"model,coding,long_agentic\nclaude-fable-5.2,0,n/a\nclaude-fable-5.2-20260414,74,88\n";
        let rows = livebench(raw, &config(), NaiveDate::default()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].target.as_str(), rows[0].effort.as_str()),
            ("claude-fable-5-2", "xhigh")
        );
        assert_eq!(rows[0].score, 0.);
        assert!(livebench(b"model,coding,coding", &config(), NaiveDate::default()).is_err());
    }

    fn archive(name: &str, data: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn mirrorcode_preserves_efforts_and_uses_mean_not_best() {
        let csv = b"Model version,Organization,id,Started at,mean_score,stderr,Best score\n\
        claude-opus-5-5_max,Anthropic,a,2026-12-01T12:00:00Z,0.5,0.1,1\n\
        claude-opus-5-5_high,Anthropic,b,2026-11-01T12:00:00Z,0.6,,1\n";
        let rows = mirrorcode(&archive("mirrorcode.csv", csv), &config()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].score, rows[0].stderr), (50., Some(10.)));
        assert_eq!(rows[0].target, rows[1].target);
        assert_ne!(rows[0].effort, rows[1].effort);
        assert!(mirrorcode(&archive("../mirrorcode.csv", csv), &config()).is_err());
        assert!(mirrorcode(
            &archive("mirrorcode.csv", &vec![0; 2 * MIB as usize + 1]),
            &config()
        )
        .is_err());
    }

    fn page(offset: usize) -> Page {
        let rows = (offset..(offset + 100).min(101))
            .map(|i| Element {
                truncated_cells: None,
                row: ArenaRow {
                    model_name: if i == 100 {
                        "Claude Opus 5.5 (Max)".into()
                    } else {
                        i.to_string()
                    },
                    organization: "anthropic".into(),
                    category: if i == 100 {
                        "code".into()
                    } else {
                        "overall".into()
                    },
                    leaderboard_publish_date: NaiveDate::default(),
                    index_score: Some(1200.),
                    index_score_ci_lower: Some(1190.),
                    index_score_ci_upper: Some(1210.),
                    session_count: Some(700),
                },
            })
            .collect();
        Page {
            num_rows_total: 101,
            partial: false,
            rows,
        }
    }

    #[test]
    fn arena_pages_only_include_code_and_require_one_complete_publication() {
        let sources = config();
        let rows = arena(&sources, |i| Ok(page(i))).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].interval, Some([1190., 1210.]));
        assert_eq!(rows[0].sessions, Some(700));
        assert!(arena(&sources, |i| Ok(Page {
            partial: true,
            ..page(i)
        }))
        .is_err());
        assert!(arena(&sources, |i| {
            let mut p = page(i);
            if i > 0 {
                p.rows[0].row.leaderboard_publish_date = NaiveDate::MAX;
            }
            Ok(p)
        })
        .is_err());
    }
}
