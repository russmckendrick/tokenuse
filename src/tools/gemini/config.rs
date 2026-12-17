use std::path::{Path, PathBuf};

use crate::tools::paths;

// Preserve Gemini CLI history, pricing scopes and user settings.
pub const TOOL_ID: &str = "gemini";
pub const DEFAULT_DIR: &str = ".gemini";
pub const ENV_OVERRIDE: &str = "GEMINI_DIR";
pub const TMP_DIR: &str = "tmp";
pub const CHATS_DIR: &str = "chats";
pub const SESSION_PREFIX: &str = "session-";
pub const JSON_EXT: &str = "json";
pub const JSONL_EXT: &str = "jsonl";

pub const ANTIGRAVITY_DIRS: [&str; 2] = ["antigravity", "antigravity-cli"];
pub const BRAIN_DIR: &str = "brain";
pub const LOG_DIR: &str = ".system_generated/logs";
pub const TRANSCRIPTS: [&str; 2] = ["transcript_full.jsonl", "transcript.jsonl"];
pub const SUMMARIES: &str = "conversation_summaries.db";
pub const WORKSPACES: &str = "SELECT conversation_id, workspace_uris FROM conversation_summaries";
pub const FALLBACK_PROJECT: &str = "antigravity-workspace";

pub fn root() -> Option<PathBuf> {
    paths::env_path(ENV_OVERRIDE).or_else(|| paths::home().map(|home| home.join(DEFAULT_DIR)))
}

pub fn conversation_id(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    if !TRANSCRIPTS.contains(&name) {
        return None;
    }
    let logs = path.parent()?;
    if !logs.ends_with(LOG_DIR) {
        return None;
    }
    logs.parent()?.parent()?.file_name()?.to_str()
}
