use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum WorktreeError {
    #[error("path is not a valid git repository: {0}")]
    NotAGitRepository(PathBuf),

    #[error("git repository has no commits yet (HEAD is unborn): {0}")]
    EmptyRepository(PathBuf),

    #[error("git command failed (`{cmd}`): {stderr}")]
    GitCommandFailed { cmd: String, stderr: String },

    #[error("invalid relative path inside worktree: {0}")]
    InvalidPath(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
