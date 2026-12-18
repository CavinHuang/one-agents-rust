use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::error::AgentError;

/// Resolves the user's base Codex home directory (`CODEX_HOME` if set, otherwise `~/.codex`).
pub fn resolve_base_codex_home() -> Option<PathBuf> {
    if let Ok(env_home) = std::env::var("CODEX_HOME") {
        let p = PathBuf::from(env_home);
        if !p.as_os_str().is_empty() {
            return Some(p);
        }
    }
    dirs::home_dir().map(|h| h.join(".codex"))
}

/// Materializes a managed `CODEX_HOME` overlay directory containing `hooks.json`
/// and reusing the user's `auth.json` and `config.toml` (when present) so TUI
/// sessions launched by OneRust authenticate cleanly without mutating `~/.codex/hooks.json`.
pub fn materialize_managed_codex_home(
    managed_home_dir: &Path,
    callback_url: Option<&str>,
) -> Result<PathBuf, AgentError> {
    materialize_managed_codex_home_with_base(
        managed_home_dir,
        resolve_base_codex_home().as_deref(),
        callback_url,
    )
}

pub fn materialize_managed_codex_home_with_base(
    managed_home_dir: &Path,
    base_codex_home: Option<&Path>,
    callback_url: Option<&str>,
) -> Result<PathBuf, AgentError> {
    fs::create_dir_all(managed_home_dir)?;

    if let Some(base) = base_codex_home {
        if base != managed_home_dir {
            for filename in ["auth.json", "config.toml"] {
                let src = base.join(filename);
                let dst = managed_home_dir.join(filename);
                if src.is_file() && !dst.exists() {
                    let _ = fs::copy(&src, &dst);
                }
            }
        }
    }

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

/// Removes a session's managed `CODEX_HOME` overlay directory (including any copied
/// `auth.json` / `config.toml`) once the session is archived.
pub fn cleanup_managed_codex_home(managed_home_dir: &Path) -> Result<(), AgentError> {
    if managed_home_dir.exists() {
        fs::remove_dir_all(managed_home_dir)?;
    }
    Ok(())
}
