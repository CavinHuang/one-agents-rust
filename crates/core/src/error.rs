use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("not found: {0}")]
    NotFound(String),

    #[error("invalid state transition from {from} to {to}")]
    InvalidStateTransition { from: String, to: String },

    #[error("approval already resolved or expired: {0}")]
    ApprovalAlreadyResolved(String),

    #[error("device revoked or unauthorized")]
    UnauthorizedDevice,

    #[error("project not granted for device: {0}")]
    ProjectNotGranted(String),

    #[error("operation not supported for session mode: {0}")]
    UnsupportedMode(String),

    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("worktree error: {0}")]
    Worktree(#[from] one_worktree::WorktreeError),

    #[error("runtime error: {0}")]
    Runtime(String),
}
