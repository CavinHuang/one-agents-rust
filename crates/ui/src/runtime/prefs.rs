use std::fs;
use std::path::{Path, PathBuf};

use one_core::model::SessionMode;
use serde::{Deserialize, Serialize};

/// Persisted desktop runtime preferences stored at `<OneRustData>/desktop_prefs.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivePrefs {
    pub default_session_mode: SessionMode,
    pub default_sandbox_mode: String,
    pub default_approval_policy: String,
    pub hide_to_tray_notice_shown: bool,
}

impl Default for LivePrefs {
    fn default() -> Self {
        Self {
            default_session_mode: SessionMode::Chat,
            default_sandbox_mode: "workspace-write".to_string(),
            default_approval_policy: "on-request".to_string(),
            hide_to_tray_notice_shown: false,
        }
    }
}

impl LivePrefs {
    pub fn file_path(root: &Path) -> PathBuf {
        root.join("desktop_prefs.json")
    }

    pub fn load(root: &Path) -> Self {
        let path = Self::file_path(root);
        let Ok(bytes) = fs::read(&path) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        fs::create_dir_all(root)?;
        let path = Self::file_path(root);
        let data = serde_json::to_vec_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, data)
    }
}
