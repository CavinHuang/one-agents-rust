use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::error::AgentError;

/// Materializes a managed `CODEX_HOME` overlay directory containing `hooks.json`
/// so TUI sessions launched by OneRust emit structured lifecycle status callbacks
/// without mutating the user's personal `~/.codex/hooks.json`.
pub fn materialize_managed_codex_home(
    managed_home_dir: &Path,
    callback_url: Option<&str>,
) -> Result<PathBuf, AgentError> {
    fs::create_dir_all(managed_home_dir)?;

    let hooks_path = managed_home_dir.join("hooks.json");
    let hooks_doc = if let Some(url) = callback_url {
        json!({
            "version": 1,
            "managed_by": "onerust",
            "callback_url": url,
            "events": ["turn_started", "waiting_approval", "waiting_reply", "turn_completed"]
        })
    } else {
        json!({
            "version": 1,
            "managed_by": "onerust",
            "events": []
        })
    };
    fs::write(&hooks_path, serde_json::to_vec_pretty(&hooks_doc)?)?;

    Ok(managed_home_dir.to_path_buf())
}
