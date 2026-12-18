use std::fs;
use std::path::{Path, PathBuf};

/// Platform-aware persistent storage paths for OneRust desktop runtime.
/// On Windows, resolves under `%LOCALAPPDATA%\OneRust\`.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub db_path: PathBuf,
    pub worktrees_root: PathBuf,
    pub managed_home_root: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    pub fn default_platform() -> Self {
        let base = dirs::data_local_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::from_root(base.join("OneRust"))
    }

    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref().to_path_buf();
        Self {
            db_path: root.join("state.db"),
            worktrees_root: root.join("worktrees"),
            managed_home_root: root.join("managed-home"),
            logs_dir: root.join("logs"),
            root,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.root)?;
        fs::create_dir_all(&self.worktrees_root)?;
        fs::create_dir_all(&self.managed_home_root)?;
        fs::create_dir_all(&self.logs_dir)?;
        Ok(())
    }
}
