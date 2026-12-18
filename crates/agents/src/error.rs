use thiserror::Error;

#[derive(Debug, Error)]
pub enum AgentError {
    #[error("agent driver not found: {0}")]
    DriverNotFound(String),

    #[error("agent process spawn failed: {0}")]
    SpawnFailed(String),

    #[error("rpc protocol error: {0}")]
    Protocol(String),

    #[error("agent channel closed")]
    ChannelClosed,

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}
