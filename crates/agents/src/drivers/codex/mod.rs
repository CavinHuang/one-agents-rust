pub mod app_server;
pub mod hooks;
pub mod rollout;

use std::path::PathBuf;
use std::process::Command;

use async_trait::async_trait;

use crate::drivers::codex::app_server::CodexAppServerHandle;
use crate::drivers::codex::hooks::materialize_managed_codex_home;
use crate::error::AgentError;
use crate::traits::{
    AgentCapabilities, AgentDriver, AgentDriverKind, AgentProbeResult, ChatSessionHandle,
    CliLaunchSpec, PrepareCliRequest, SpawnChatRequest,
};

pub struct CodexDriver {
    binary: String,
}

impl Default for CodexDriver {
    fn default() -> Self {
        Self {
            binary: "codex".to_string(),
        }
    }
}

impl CodexDriver {
    pub fn with_binary(binary: impl Into<String>) -> Self {
        Self {
            binary: binary.into(),
        }
    }
}

#[async_trait]
impl AgentDriver for CodexDriver {
    fn kind(&self) -> AgentDriverKind {
        AgentDriverKind::Codex
    }

    fn capabilities(&self) -> AgentCapabilities {
        AgentCapabilities {
            supports_chat_rpc: true,
            supports_cli_pty: true,
            supports_hooks: true,
        }
    }

    async fn probe(&self) -> AgentProbeResult {
        let mut warnings = Vec::new();
        let output = Command::new(&self.binary).arg("--version").output();
        let (binary_path, version) = match output {
            Ok(out) if out.status.success() => (
                Some(PathBuf::from(&self.binary)),
                Some(String::from_utf8_lossy(&out.stdout).trim().to_string()),
            ),
            _ => {
                warnings.push("codex CLI not found in PATH".to_string());
                (None, None)
            }
        };

        let authenticated = std::env::var("OPENAI_API_KEY").is_ok()
            || std::env::var("CODEX_HOME")
                .map(PathBuf::from)
                .ok()
                .map(|p| p.join("auth.json").exists())
                .unwrap_or(false);

        let hooks_ready = binary_path.is_some();
        AgentProbeResult {
            binary_path,
            version,
            authenticated,
            hooks_ready,
            warnings,
        }
    }

    async fn spawn_chat(
        &self,
        mut req: SpawnChatRequest,
    ) -> Result<Box<dyn ChatSessionHandle>, AgentError> {
        if req.binary_override.is_none() {
            req.binary_override = Some(PathBuf::from(&self.binary));
        }
        let handle = CodexAppServerHandle::spawn(req).await?;
        Ok(Box::new(handle))
    }

    async fn prepare_cli_launch(
        &self,
        req: PrepareCliRequest,
    ) -> Result<CliLaunchSpec, AgentError> {
        let managed_home = materialize_managed_codex_home(
            &req.managed_home_dir,
            req.hook_callback_url.as_deref(),
        )?;

        let program = req
            .binary_override
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.binary.clone());

        let mut args = Vec::new();
        if let Some(tid) = req.resume_thread_id {
            args.push("resume".to_string());
            args.push(tid);
        } else {
            args.push("-s".to_string());
            args.push(req.sandbox_mode);
            args.push("-a".to_string());
            args.push(req.approval_policy);
            if let Some(prompt) = req.initial_prompt {
                if !prompt.trim().is_empty() {
                    args.push(prompt);
                }
            }
        }

        Ok(CliLaunchSpec {
            program,
            args,
            cwd: req.cwd,
            env: vec![(
                "CODEX_HOME".to_string(),
                managed_home.to_string_lossy().into_owned(),
            )],
        })
    }
}
