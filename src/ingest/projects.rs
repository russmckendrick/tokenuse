use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    path::Path,
};

use crate::currency::CurrencyFormatter;

thread_local! {
    static PROJECT_ROOTS: RefCell<Option<HashMap<String, String>>> = const { RefCell::new(None) };
}

/// Resolve each working directory once per desktop command. A checkout can move
/// between requests, so never retain filesystem answers on the worker thread.
pub fn with_project_roots<T>(query: impl FnOnce() -> T) -> T {
    struct Reset(Option<HashMap<String, String>>);
    impl Drop for Reset {
        fn drop(&mut self) {
            PROJECT_ROOTS.set(self.0.take());
        }
    }
    let _reset = Reset(PROJECT_ROOTS.replace(Some(HashMap::new())));
    query()
}

pub(crate) fn project_identity(raw: &str) -> String {
    PROJECT_ROOTS.with_borrow_mut(|roots| {
        let Some(roots) = roots else {
            return resolve_root(raw);
        };
        if let Some(root) = roots.get(raw) {
            return root.clone();
        }
        let root = resolve_root(raw);
        roots.insert(raw.to_owned(), root.clone());
        root
    })
}

fn resolve_root(raw: &str) -> String {
    let normalized = normalized_project_path(raw);
    nearest_git_root(&normalized).unwrap_or(normalized)
}

pub(crate) fn raw_project_display(raw: &str) -> String {
    normalized_project_path(raw)
}

fn normalized_project_path(raw: &str) -> String {
    let normalized = raw.trim().replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    if trimmed.is_empty() {
        "(unknown)".into()
    } else {
        trimmed.to_string()
    }
}

fn nearest_git_root(project: &str) -> Option<String> {
    let path = Path::new(project);
    if !path.is_absolute() {
        return None;
    }

    path.ancestors()
        .find(|ancestor| ancestor.join(".git").exists())
        .map(path_to_project_string)
}

pub(super) fn path_to_project_string(path: &Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    if trimmed.is_empty() {
        normalized
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn project_label_lookup<I, S>(raw_projects: I) -> HashMap<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let identities: BTreeSet<String> = raw_projects
        .into_iter()
        .map(|raw| project_identity(raw.as_ref()))
        .collect();

    // Count each suffix once instead of scanning every pair of projects.
    let mut counts = HashMap::new();
    for identity in &identities {
        let parts = project_parts(identity);
        for length in 1..=parts.len() {
            *counts
                .entry(project_suffix(&parts, length))
                .or_insert(0usize) += 1;
        }
    }
    identities
        .into_iter()
        .map(|identity| {
            let parts = project_parts(&identity);
            let label = (1..=parts.len())
                .map(|n| project_suffix(&parts, n))
                .find(|suffix| counts[suffix] == 1)
                .unwrap_or_else(|| {
                    if parts.is_empty() {
                        "(unknown)".into()
                    } else {
                        parts.join("/")
                    }
                });
            (identity, label)
        })
        .collect()
}

pub(crate) fn project_label(labels: &HashMap<String, String>, identity: &str) -> String {
    labels.get(identity).cloned().unwrap_or_else(|| {
        shortest_unique_project_label(identity, &BTreeSet::from([identity.to_string()]))
    })
}

fn shortest_unique_project_label(identity: &str, identities: &BTreeSet<String>) -> String {
    let parts = project_parts(identity);
    if parts.is_empty() {
        return "(unknown)".into();
    }

    for suffix_len in 1..=parts.len() {
        let candidate = project_suffix(&parts, suffix_len);
        let conflicts = identities
            .iter()
            .filter(|other| other.as_str() != identity)
            .any(|other| {
                let other_parts = project_parts(other);
                other_parts.len() >= suffix_len
                    && project_suffix(&other_parts, suffix_len) == candidate
            });

        if !conflicts {
            return candidate;
        }
    }

    parts.join("/")
}

fn project_parts(identity: &str) -> Vec<&str> {
    if identity == "(unknown)" {
        return vec![identity];
    }
    identity
        .trim_start_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .collect()
}

fn project_suffix(parts: &[&str], suffix_len: usize) -> String {
    parts[parts.len().saturating_sub(suffix_len)..].join("/")
}

pub(super) fn format_tool_mix(
    tools: &HashMap<&'static str, f64>,
    currency: &CurrencyFormatter,
) -> String {
    let mut rows: Vec<(&'static str, f64)> =
        tools.iter().map(|(tool, cost)| (*tool, *cost)).collect();
    rows.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| tool_short_label(a.0).cmp(tool_short_label(b.0)))
    });

    if rows.is_empty() {
        return "-".into();
    }

    rows.into_iter()
        .take(3)
        .map(|(tool, cost)| {
            format!(
                "{} {}",
                tool_short_label(tool),
                currency.format_money_short(cost)
            )
        })
        .collect::<Vec<_>>()
        .join("  ")
}

pub(crate) fn tool_short_label(tool: &str) -> &'static str {
    match tool {
        "claude-code" => "Claude",
        "cursor" => crate::app::Tool::Cursor.label(),
        "codex" => "Codex",
        "copilot" => "Copilot",
        "gemini" => crate::app::Tool::Gemini.label(),
        "muse-code" => crate::app::Tool::MuseCode.label(),
        _ => "Other",
    }
}

#[cfg(test)]
mod project_lookup_tests {
    use super::*;

    #[test]
    fn scoped_lookup_preserves_disambiguation_and_discards_cached_roots() {
        let paths = [
            "one/src/app",
            "two/src/app",
            "one/src/app",
            "other/app",
            "misc",
            "",
        ];
        with_project_roots(|| {
            let labels = project_label_lookup(paths);
            assert_eq!(labels.len(), 5);
            assert_eq!(labels["one/src/app"], "one/src/app");
            assert_eq!(labels["other/app"], "other/app");
            assert_eq!(labels["misc"], "misc");
            assert_eq!(labels["(unknown)"], "(unknown)");
            PROJECT_ROOTS.with_borrow(|cache| assert_eq!(cache.as_ref().unwrap().len(), 5));
        });
        PROJECT_ROOTS.with_borrow(|cache| assert!(cache.is_none()));
    }
}
