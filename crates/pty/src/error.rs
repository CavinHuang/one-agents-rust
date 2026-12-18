use thiserror::Error;

#[derive(Debug, Error)]
pub enum PtyError {
    #[error("failed to spawn pty: {0}")]
    SpawnFailed(String),

    #[error("failed to write to pty: {0}")]
    WriteFailed(String),

    #[error("failed to resize pty: {0}")]
    ResizeFailed(String),

    #[error("failed to terminate process tree: {0}")]
    TerminateFailed(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
