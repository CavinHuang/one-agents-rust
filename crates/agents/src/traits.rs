use std::path::PathBuf;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::error::AgentError;
use crate::events::{AgentApprovalDecision, NormalizedAgentEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentDriverKind {
    Codex,
}

impl AgentDriverKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Codex => "codex",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentCapabilities {
    pub supports_chat_rpc: bool,
    pub supports_cli_pty: bool,
    pub supports_hooks: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentProbeResult {
    pub binary_path: Option<PathBuf>,
    pub version: Option<String>,
    pub authenticated: bool,
    pub hooks_ready: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SpawnChatRequest {
    pub cwd: PathBuf,
    pub sandbox_mode: String,
    pub approval_policy: String,
    /// When set, cold-resumes an existing thread in a fresh app-server process with pinned policy.
    pub resume_thread_id: Option<String>,
    /// Optional binary override (useful for custom path or tests).
    pub binary_override: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct PrepareCliRequest {
    pub cwd: PathBuf,
    pub sandbox_mode: String,
    pub approval_policy: String,
    pub initial_prompt: Option<String>,
    pub resume_thread_id: Option<String>,
    pub managed_home_dir: PathBuf,
    pub hook_callback_url: Option<String>,
    pub binary_override: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct CliLaunchSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
}

#[async_trait]
pub trait ChatSessionHandle: Send + Sync {
    fn thread_id(&self) -> &str;
    async fn start_turn(&self, prompt: String) -> Result<String, AgentError>;
    async fn interrupt_turn(&self) -> Result<(), AgentError>;
    async fn respond_approval(
        &self,
        rpc_request_id: &str,
        decision: AgentApprovalDecision,
    ) -> Result<(), AgentError>;
    fn subscribe_events(&self) -> broadcast::Receiver<NormalizedAgentEvent>;
    async fn shutdown(&self) -> Result<(), AgentError>;
}

#[async_trait]
pub trait AgentDriver: Send + Sync {
    fn kind(&self) -> AgentDriverKind;
    fn capabilities(&self) -> AgentCapabilities;
    async fn probe(&self) -> AgentProbeResult;
    async fn spawn_chat(
        &self,
        req: SpawnChatRequest,
    ) -> Result<Box<dyn ChatSessionHandle>, AgentError>;
    async fn prepare_cli_launch(
        &self,
        req: PrepareCliRequest,
    ) -> Result<CliLaunchSpec, AgentError>;
}
