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

pub(super) const MIB: u64 = 1024 * 1024;
const EPOCH: &str = "https://epoch.ai/data/benchmark_data.zip";
const ARENA: &str = "https://datasets-server.huggingface.co/rows?dataset=lmarena-ai%2Fleaderboard-dataset&config=agent_capability&split=latest";
const CONFIG: &str = include_str!("../../../costs/benchmark-sources.json");

#[derive(Deserialize)]
pub(super) struct Sources {
    pub(super) livebench_reviewed_notes: Vec<String>,
    pub(super) livebench: BTreeMap<String, Mapping>,
    mirrorcode: BTreeMap<String, Mapping>,
    arena_code: BTreeMap<String, Mapping>,
    terminal: BTreeMap<String, Mapping>,
    aider: BTreeMap<String, Mapping>,
    frontier: BTreeMap<String, Mapping>,
}

#[derive(Deserialize)]
pub(super) struct Mapping {
    harness: Option<String>,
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
            harness: self.harness.clone(),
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
    let read = |url: &str, limit| -> Result<Vec<u8>> {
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
        Ok(raw)
    };
    let sources: Sources = serde_json::from_str(CONFIG)?;
    let previous = super::super::PriceTable::embedded()
        .benchmarks
        .as_ref()
        .context("missing embedded benchmarks")?;
    let super::live::Snapshot {
        rows: mut scores,
        history: livebench_history,
        mut hashes,
    } = super::live::update(date, &sources, previous, read).unwrap_or_else(|error| {
        eprintln!(
            "::warning::LiveBench refresh blocked. Keeping the last validated edition for review."
        );
        eprintln!(
            "LiveBench diagnostics: {:?}",
            error.to_string().chars().take(180).collect::<String>()
        );
        super::live::Snapshot {
            rows: previous
                .scores
                .iter()
                .filter(|s| s.suite.live())
                .cloned()
                .collect(),
            history: previous.livebench_history.clone(),
            hashes: previous
                .input_sha256
                .iter()
                .filter(|(k, _)| k.starts_with("https://livebench.ai/"))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        }
    });
    let mut get = |url: &str, limit| -> Result<Vec<u8>> {
        let raw = read(url, limit)?;
        hashes.insert(url.to_owned(), format!("{:x}", Sha256::digest(&raw)));
        Ok(raw)
    };
    let epoch = get(EPOCH, 12 * MIB)?;
    scores.extend(mirrorcode(&epoch, &sources).wrap_err("parse MirrorCode")?);
    let mut additional_scores = Vec::new();
    for (suite, file, mappings) in [
        (
            Suite::Terminal,
            "terminalbench_external.csv",
            &sources.terminal,
        ),
        (Suite::Aider, "aider_polyglot_external.csv", &sources.aider),
        (
            Suite::Frontier,
            "frontiercode_external.csv",
            &sources.frontier,
        ),
    ] {
        let extra = external(&member(&epoch, file)?, suite, mappings, date)
            .wrap_err_with(|| format!("parse {file}"))?;
        ensure!(
            !extra.is_empty() && extra.len() * 4 >= mappings.len() * 3,
            "review coverage for {suite:?}"
        );
        additional_scores.extend(extra);
    }
    additional_scores
        .sort_by(|a, b| (a.suite, &a.target, &a.effort).cmp(&(b.suite, &b.target, &b.effort)));
    scores.extend(
        arena(&sources, |offset| {
            let raw = get(&format!("{ARENA}&offset={offset}&length=100"), 2 * MIB)?;
            Ok(serde_json::from_slice(&raw)?)
        })
        .wrap_err("parse Arena Coding Index")?,
    );
    scores.sort_by(|a, b| (a.suite, &a.target, &a.effort).cmp(&(b.suite, &b.target, &b.effort)));
    let book = Book {
        additional_scores,
        livebench_history,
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

pub(super) fn livebench(raw: &[u8], sources: &Sources, day: NaiveDate) -> Result<Vec<Score>> {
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

fn member(raw: &[u8], name: &str) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(raw))?;
    ensure!(zip.len() <= 1024, "too many Epoch ZIP members");
    let file = zip.by_name(name)?;
    let size = file.size();
    ensure!(
        size <= 2 * MIB && file.is_file(),
        "invalid benchmark file size or type"
    );
    let mut bytes = Vec::new();
    file.take(2 * MIB + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 == size, "unexpected benchmark size");
    Ok(bytes)
}

fn external(
    raw: &[u8],
    suite: Suite,
    mappings: &BTreeMap<String, Mapping>,
    today: NaiveDate,
) -> Result<Vec<Score>> {
    let required: &[&str] = match suite {
        Suite::Terminal => &["Agent", "Accuracy mean", "Accuracy SE", "Run date"],
        Suite::Aider => &["Percent correct", "Date of evaluation", "Edit format"],
        Suite::Frontier => &["Main score", "Harness", "Aggregation", "Reasoning effort"],
        _ => return Err(color_eyre::eyre::eyre!("unsupported external benchmark")),
    };
    let mut columns = vec!["Model version", "Organization", "Source"];
    columns.extend_from_slice(required);
    let mut reader = csv(raw, &columns)?;
    let header = reader.headers()?.clone();
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for record in reader.records() {
        let record = record?;
        let field = |column: &str| {
            header
                .iter()
                .position(|h| h == column)
                .and_then(|i| record.get(i))
                .unwrap_or_default()
                .trim()
        };
        let model = field("Model version");
        let Some(mapping) = mappings.get(model) else {
            continue;
        };
        // The ZIP also contains rounded duplicates and other agent runs.
        if suite == Suite::Terminal
            && (field("Agent") != "Terminus 2"
                || field("Source") != "https://www.tbench.ai/leaderboard/terminal-bench/2.0")
        {
            continue;
        }
        ensure!(
            field("Organization") == mapping.organization && seen.insert(model.to_owned()),
            "unreviewed or duplicate benchmark configuration"
        );
        let parse_date = |name: &str| NaiveDate::parse_from_str(field(name), "%Y-%m-%d");
        let row = match suite {
            Suite::Terminal => {
                let mut row = mapping.score(
                    suite,
                    model,
                    parse_date("Run date")?,
                    field("Accuracy mean").parse::<f64>()? * 100.,
                );
                row.harness = Some("Terminus 2".into());
                if !field("Accuracy SE").is_empty() {
                    row.stderr = Some(field("Accuracy SE").parse::<f64>()? * 100.);
                }
                row
            }
            Suite::Aider => {
                ensure!(
                    matches!(
                        field("Source"),
                        "https://aider.chat/docs/leaderboards/" | "Aider LLM Leaderboards"
                    ),
                    "unexpected Aider source"
                );
                let mut row = mapping.score(
                    suite,
                    model,
                    parse_date("Date of evaluation")?,
                    field("Percent correct").parse()?,
                );
                row.harness = Some(field("Edit format").to_string());
                row
            }
            Suite::Frontier => {
                ensure!(
                    field("Source") == "https://cognition.com/frontiercode"
                        && field("Aggregation") == "Mean@5"
                        && Some(field("Harness")) == mapping.harness.as_deref()
                        && field("Reasoning effort")
                            == if mapping.effort.is_empty() {
                                "none"
                            } else {
                                &mapping.effort
                            },
                    "FrontierCode configuration changed"
                );
                // This source publishes no evaluation dates. Display snapshot date instead.
                mapping.score(
                    suite,
                    model,
                    today,
                    field("Main score").parse::<f64>()? * 100.,
                )
            }
            _ => unreachable!(),
        };
        ensure!(
            row.date <= today
                && (0.0..=100.).contains(&row.score)
                && row.stderr.is_none_or(|s| (0.0..=100.).contains(&s)),
            "invalid external result"
        );
        rows.push(row);
    }
    Ok(rows)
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

    let bytes = member(raw, "mirrorcode.csv")?;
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

    #[test]
    fn keep_only_canonical_terminal_runs_and_reject_malformed_scores() {
        let header = "Model version,Organization,Source,Agent,Accuracy mean,Accuracy SE,Run date\n";
        let row="gpt-5.3-codex,OpenAI,https://www.tbench.ai/leaderboard/terminal-bench/2.0,Terminus 2,0.64,0.01,2026-02-05\n";
        let parse = |s: &str| {
            external(
                format!("{header}{s}").as_bytes(),
                Suite::Terminal,
                &config().terminal,
                NaiveDate::from_ymd_opt(2026, 12, 17).unwrap(),
            )
        };
        let other = row.replace("Terminus 2", "Other harness");
        let result = parse(&format!("{other}{row}")).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].score, 64.);
        assert_eq!(result[0].stderr, Some(1.));
        for bad in [
            row.repeat(2),
            row.replace("0.64", "NaN"),
            row.replace("0.64", "1.02"),
            row.replace("OpenAI", "Other"),
            row.replace("2026-", "2027-"),
        ] {
            assert!(parse(&bad).is_err());
        }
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
