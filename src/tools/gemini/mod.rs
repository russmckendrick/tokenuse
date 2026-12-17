use std::collections::HashSet;

use color_eyre::Result;

use super::{fingerprint_source, ParsedCall, SessionSource, ToolAdapter};

pub mod config;
pub mod discovery;
pub mod parser;

pub struct Gemini;

/// Bump when the parser learns to extract new fields so archived sessions
/// re-parse through it on the next sync.
const SOURCE_FINGERPRINT_VERSION: &str = "gemini-v3-transcripts";

impl ToolAdapter for Gemini {
    fn id(&self) -> &'static str {
        config::TOOL_ID
    }

    fn display_name(&self) -> &'static str {
        crate::app::Tool::Gemini.label()
    }

    fn discover(&self) -> Result<Vec<SessionSource>> {
        discovery::discover()
    }

    fn parse(&self, source: &SessionSource, seen: &mut HashSet<String>) -> Result<Vec<ParsedCall>> {
        parser::parse_session(source, seen)
    }

    fn source_fingerprint(&self, source: &SessionSource) -> Result<String> {
        if config::conversation_id(&source.path).is_some() {
            return Ok(format!(
                "antigravity-v1:{}:{}",
                source.project,
                fingerprint_source(source)?
            ));
        }
        Ok(format!(
            "{SOURCE_FINGERPRINT_VERSION}:{}",
            fingerprint_source(source)?
        ))
    }

    fn probe_roots(&self) -> Vec<super::ProbeRoot> {
        config::root().map_or_else(Vec::new, |root| {
            let mut probes = vec![super::ProbeRoot::new(
                "sessions",
                root.join(config::TMP_DIR),
            )];
            for app in config::ANTIGRAVITY_DIRS {
                probes.push(super::ProbeRoot::new(
                    app,
                    root.join(app).join(config::BRAIN_DIR),
                ));
            }
            probes
        })
    }

    fn env_overrides(&self) -> &'static [&'static str] {
        &[config::ENV_OVERRIDE]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_version_forces_archived_sessions_through_new_parser() {
        let source = SessionSource::session(
            "/tokenuse-gemini-fingerprint-test-missing".into(),
            "Gemini",
            config::TOOL_ID,
        );
        let legacy = fingerprint_source(&source).unwrap();

        assert_eq!(
            Gemini.source_fingerprint(&source).unwrap(),
            format!("{SOURCE_FINGERPRINT_VERSION}:{legacy}")
        );
    }
}
