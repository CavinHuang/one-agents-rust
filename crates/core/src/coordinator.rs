use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use one_agents::drivers::codex::rollout::{
    RolloutRecord, RolloutTailer, find_latest_rollout_file,
};
use one_agents::events::{
    AgentApprovalDecision, AgentApprovalKind, ApprovalRequestPayload, NormalizedAgentEvent,
};
use one_agents::registry::AgentRegistry;
use one_agents::traits::{
    AgentDriverKind, ChatSessionHandle, PrepareCliRequest, SpawnChatRequest,
};
use one_pty::session::{PtySessionHandle, PtySpawnConfig};
use one_worktree::WorktreeSpec;
use one_worktree::diff::{ChangedFile, FileDiff};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::RwLock;
use tracing::{debug, warn};
use uuid::Uuid;

use crate::db::StateDb;
use crate::error::CoreError;
use crate::event_bus::EventBus;
use crate::model::{
    AgentKind, ApprovalDecision, ApprovalKind, ApprovalRecord, ApprovalState, IdempotencyRecord,
    ProjectRecord, SessionMode, SessionOrigin, SessionRecord, SessionState,
};

#[derive(Debug, Clone)]
pub struct CoordinatorConfig {
    pub worktree_base_root: PathBuf,
    pub managed_home_root: PathBuf,
    pub hook_callback_url: Option<String>,
    pub pty_cols: u16,
    pub pty_rows: u16,
    pub pty_scrollback_lines: usize,
    pub codex_binary_override: Option<PathBuf>,
}

impl CoordinatorConfig {
    pub fn new(worktree_base_root: PathBuf, managed_home_root: PathBuf) -> Self {
        Self {
            worktree_base_root,
            managed_home_root,
            hook_callback_url: None,
            pty_cols: 120,
            pty_rows: 36,
            pty_scrollback_lines: 5000,
            codex_binary_override: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CreateSessionRequest {
    pub project_id: String,
    pub agent_kind: AgentKind,
    pub session_mode: SessionMode,
    pub title: String,
    pub prompt: Option<String>,
    pub sandbox_mode: String,
    pub approval_policy: String,
    pub origin: SessionOrigin,
    pub client_request_id: Option<String>,
    pub device_id: Option<String>,
    pub binary_override: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct ResumeSessionRequest {
    pub session_id: String,
    pub prompt: Option<String>,
    pub binary_override: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct SendReplyRequest {
    pub session_id: String,
    pub prompt: String,
    pub client_request_id: Option<String>,
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendReplyResponse {
    pub session_id: String,
    pub turn_id: String,
}

#[derive(Debug, Clone)]
pub struct DecideApprovalRequest {
    pub session_id: String,
    pub approval_id: String,
    pub decision: ApprovalDecision,
    pub decided_by: String,
    /// True when the decision originates from a remote mobile client.
    pub from_mobile: bool,
}

#[derive(Debug, Clone)]
pub struct StartupReconcileReport {
    pub orphaned_session_ids: Vec<String>,
    pub orphan_worktrees: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShutdownReport {
    pub interrupted_sessions: usize,
    pub closed_chat_handles: usize,
    pub terminated_pty_handles: usize,
}

pub struct SessionCoordinator {
    db: Arc<StateDb>,
    registry: Arc<AgentRegistry>,
    event_bus: EventBus,
    config: CoordinatorConfig,
    chat_handles: Arc<RwLock<HashMap<String, Arc<dyn ChatSessionHandle>>>>,
    pty_handles: Arc<RwLock<HashMap<String, Arc<PtySessionHandle>>>>,
}

impl SessionCoordinator {
    pub fn new(
        db: Arc<StateDb>,
        registry: Arc<AgentRegistry>,
        config: CoordinatorConfig,
    ) -> Self {
        Self {
            db,
            registry,
            event_bus: EventBus::default(),
            config,
            chat_handles: Arc::new(RwLock::new(HashMap::new())),
            pty_handles: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn db(&self) -> &Arc<StateDb> {
        &self.db
    }

    pub fn registry(&self) -> &Arc<AgentRegistry> {
        &self.registry
    }

    pub fn list_session_events_after(
        &self,
        session_id: &str,
        after_seq: i64,
        limit: i64,
    ) -> Result<Vec<crate::model::EventRecord>, CoreError> {
        self.db.list_session_events_after(session_id, after_seq, limit)
    }

    pub fn event_bus(&self) -> &EventBus {
        &self.event_bus
    }

    pub async fn get_pty_handle(&self, session_id: &str) -> Option<Arc<PtySessionHandle>> {
        self.pty_handles.read().await.get(session_id).cloned()
    }

    /// Returns the number of live in-memory `(chat_handles, pty_handles)` currently tracked.
    pub async fn active_handle_counts(&self) -> (usize, usize) {
        let chat = self.chat_handles.read().await.len();
        let pty = self.pty_handles.read().await.len();
        (chat, pty)
    }

    /// Gracefully interrupts all active sessions and concurrently shuts down every live
    /// `ChatSessionHandle` and `PtySessionHandle` so no child processes outlive the app.
    pub async fn shutdown_all(&self) -> ShutdownReport {
        let mut report = ShutdownReport::default();

        // 1. Interrupt active sessions so in-flight turns receive a clean cancellation.
        let sessions = self.db.list_sessions().unwrap_or_default();
        for s in sessions {
            if matches!(
                s.state,
                SessionState::Starting
                    | SessionState::Running
                    | SessionState::WaitingApproval
            ) {
                if self.interrupt_session(&s.id).await.is_ok() {
                    report.interrupted_sessions += 1;
                }
            }
        }

        // 2. Drain and concurrently shut down all live Chat app-server processes.
        let chat_handles = {
            let mut guard = self.chat_handles.write().await;
            std::mem::take(&mut *guard)
        };
        report.closed_chat_handles = chat_handles.len();
        let mut chat_set = tokio::task::JoinSet::new();
        for (_sid, handle) in chat_handles {
            chat_set.spawn(async move {
                let _ = handle.shutdown().await;
            });
        }
        while chat_set.join_next().await.is_some() {}

        // 3. Drain and concurrently terminate all live CLI PTY process trees.
        let pty_handles = {
            let mut guard = self.pty_handles.write().await;
            std::mem::take(&mut *guard)
        };
        report.terminated_pty_handles = pty_handles.len();
        let mut pty_set = tokio::task::JoinSet::new();
        for (_sid, pty) in pty_handles {
            pty_set.spawn(async move {
                let _ = pty.terminate_tree().await;
            });
        }
        while pty_set.join_next().await.is_some() {}

        report
    }

    /// Returns all sessions ordered by overview priority (human-attention states first)
    /// and then most recently updated first.
    pub fn list_sessions_ordered(&self) -> Result<Vec<SessionRecord>, CoreError> {
        let mut sessions = self.db.list_sessions()?;
        sessions.sort_by(|a, b| {
            a.state
                .overview_priority()
                .cmp(&b.state.overview_priority())
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
        Ok(sessions)
    }

    /// Lists modified, added, deleted, and untracked files in a session's worktree
    /// relative to its recorded `base_commit_sha`.
    pub fn list_session_changes(&self, session_id: &str) -> Result<Vec<ChangedFile>, CoreError> {
        let session = self
            .db
            .get_session(session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {session_id}")))?;
        Ok(one_worktree::diff::list_changes(
            Path::new(&session.worktree_path),
            &session.base_commit_sha,
        )?)
    }

    /// Computes a unified diff (with truncation guard) for a single file in a session's worktree.
    pub fn get_session_file_diff(
        &self,
        session_id: &str,
        rel_path: &str,
        max_bytes: usize,
    ) -> Result<FileDiff, CoreError> {
        let session = self
            .db
            .get_session(session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {session_id}")))?;
        Ok(one_worktree::diff::file_diff(
            Path::new(&session.worktree_path),
            &session.base_commit_sha,
            rel_path,
            max_bytes,
        )?)
    }

    pub fn register_project(
        &self,
        name: impl Into<String>,
        root_path: &Path,
    ) -> Result<ProjectRecord, CoreError> {
        let info = one_worktree::validate_git_repo(root_path)?;
        let project = ProjectRecord {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            root_path: info.root_path.to_string_lossy().to_string(),
            default_branch: info.current_branch,
            created_at: Utc::now().to_rfc3339(),
        };
        self.db.insert_project(&project)?;
        Ok(project)
    }

    pub async fn create_session(
        &self,
        req: CreateSessionRequest,
    ) -> Result<SessionRecord, CoreError> {
        if let Some(ref key) = req.client_request_id {
            if let Some(existing) = self.db.get_idempotency(key)? {
                let record: SessionRecord = serde_json::from_str(&existing.response_json)?;
                return Ok(record);
            }
        }

        let project = self
            .db
            .get_project(&req.project_id)?
            .ok_or_else(|| CoreError::NotFound(format!("project {}", req.project_id)))?;

        let session_id = Uuid::new_v4().to_string();
        let project_short = short_id(&project.id);
        let session_short = short_id(&session_id);

        let wt = one_worktree::create_worktree(&WorktreeSpec {
            project_id_short: project_short,
            session_id_short: session_short,
            repo_root: PathBuf::from(&project.root_path),
            base_root: self.config.worktree_base_root.clone(),
        })?;

        let now = Utc::now().to_rfc3339();
        let initial_record = SessionRecord {
            id: session_id.clone(),
            project_id: project.id.clone(),
            agent_kind: req.agent_kind,
            title: req.title.clone(),
            session_mode: req.session_mode,
            agent_thread_id: None,
            rollout_path: None,
            worktree_path: wt.path.to_string_lossy().to_string(),
            worktree_branch: wt.branch.clone(),
            base_commit_sha: wt.base_commit_sha.clone(),
            sandbox_mode: req.sandbox_mode.clone(),
            approval_policy: req.approval_policy.clone(),
            state: SessionState::Starting,
            origin: req.origin,
            last_error: None,
            created_at: now.clone(),
            updated_at: now,
        };
        self.db.insert_session(&initial_record)?;
        self.emit_event(
            &session_id,
            None,
            "session_created",
            &json!({
                "project_id": project.id,
                "mode": req.session_mode.as_str(),
                "worktree_path": initial_record.worktree_path,
                "worktree_branch": initial_record.worktree_branch,
            }),
        )?;

        self.launch_runtime(
            &initial_record,
            None,
            req.prompt,
            req.binary_override,
        )
        .await?;

        let final_record = self
            .db
            .get_session(&session_id)?
            .ok_or_else(|| CoreError::NotFound(session_id.clone()))?;

        if let Some(key) = req.client_request_id {
            self.db.put_idempotency(&IdempotencyRecord {
                client_request_id: key,
                device_id: req.device_id.unwrap_or_else(|| "desktop".to_string()),
                action_type: "create_session".to_string(),
                resource_id: final_record.id.clone(),
                response_json: serde_json::to_string(&final_record)?,
                created_at: Utc::now().to_rfc3339(),
            })?;
        }

        Ok(final_record)
    }

    /// Cold-resumes an `Orphaned`, `Completed`, `Failed`, or `Cancelled` session in its
    /// existing worktree by spawning a fresh agent process with pinned `sandbox_mode` and
    /// `approval_policy` (mitigating Codex `thread/resume` in-process policy override bugs).
    pub async fn resume_session(
        &self,
        req: ResumeSessionRequest,
    ) -> Result<SessionRecord, CoreError> {
        let session = self
            .db
            .get_session(&req.session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {}", req.session_id)))?;

        session.state.validate_transition(SessionState::Running)?;

        if !Path::new(&session.worktree_path).is_dir() {
            return Err(CoreError::Runtime(format!(
                "worktree directory no longer exists: {}",
                session.worktree_path
            )));
        }

        // Ensure any stale runtime handle is shut down before spawning a fresh process.
        if let Some(old_chat) = self.chat_handles.write().await.remove(&session.id) {
            let _ = old_chat.shutdown().await;
        }
        if let Some(old_pty) = self.pty_handles.write().await.remove(&session.id) {
            let _ = old_pty.terminate_tree().await;
        }

        let resume_tid = session.agent_thread_id.clone();
        self.launch_runtime(&session, resume_tid, req.prompt, req.binary_override)
            .await?;

        let resumed = self
            .db
            .get_session(&session.id)?
            .ok_or_else(|| CoreError::NotFound(session.id.clone()))?;

        self.emit_event(
            &session.id,
            None,
            "session_resumed",
            &json!({
                "mode": resumed.session_mode.as_str(),
                "agent_thread_id": resumed.agent_thread_id,
            }),
        )?;

        Ok(resumed)
    }

    async fn launch_runtime(
        &self,
        session: &SessionRecord,
        resume_thread_id: Option<String>,
        prompt: Option<String>,
        binary_override: Option<PathBuf>,
    ) -> Result<(), CoreError> {
        let driver = self
            .registry
            .get(map_agent_kind(session.agent_kind))
            .map_err(|e| CoreError::Runtime(e.to_string()))?;

        let binary_override = binary_override.or_else(|| self.config.codex_binary_override.clone());
        let cwd = PathBuf::from(&session.worktree_path);

        match session.session_mode {
            SessionMode::Chat => {
                let spawn_res = driver
                    .spawn_chat(SpawnChatRequest {
                        cwd,
                        sandbox_mode: session.sandbox_mode.clone(),
                        approval_policy: session.approval_policy.clone(),
                        resume_thread_id,
                        binary_override,
                    })
                    .await;

                let handle: Arc<dyn ChatSessionHandle> = match spawn_res {
                    Ok(h) => Arc::from(h),
                    Err(err) => {
                        let msg = err.to_string();
                        let _ = self.db.update_session_state(
                            &session.id,
                            SessionState::Failed,
                            Some(&msg),
                        );
                        return Err(CoreError::Runtime(msg));
                    }
                };

                self.db.set_session_thread_info(
                    &session.id,
                    Some(handle.thread_id()),
                    session.rollout_path.as_deref(),
                )?;

                let rx = handle.subscribe_events();
                self.chat_handles
                    .write()
                    .await
                    .insert(session.id.clone(), Arc::clone(&handle));

                spawn_chat_event_pump(
                    session.id.clone(),
                    Arc::clone(&self.db),
                    self.event_bus.clone(),
                    rx,
                );

                self.db
                    .update_session_state(&session.id, SessionState::Running, None)?;
                self.emit_event(
                    &session.id,
                    None,
                    "session_state_changed",
                    &json!({ "state": SessionState::Running.as_str() }),
                )?;

                if let Some(prompt) = prompt.filter(|p| !p.trim().is_empty()) {
                    handle
                        .start_turn(prompt)
                        .await
                        .map_err(|e| CoreError::Runtime(e.to_string()))?;
                }
            }
            SessionMode::Cli => {
                let managed_home = self.config.managed_home_root.join(&session.id);
                let launch = driver
                    .prepare_cli_launch(PrepareCliRequest {
                        cwd,
                        sandbox_mode: session.sandbox_mode.clone(),
                        approval_policy: session.approval_policy.clone(),
                        initial_prompt: prompt,
                        resume_thread_id,
                        managed_home_dir: managed_home.clone(),
                        hook_callback_url: self.config.hook_callback_url.clone(),
                        binary_override,
                    })
                    .await
                    .map_err(|e| CoreError::Runtime(e.to_string()))?;

                let pty_res = PtySessionHandle::spawn(PtySpawnConfig {
                    program: launch.program,
                    args: launch.args,
                    cwd: launch.cwd,
                    env: launch.env,
                    cols: self.config.pty_cols,
                    rows: self.config.pty_rows,
                    scrollback_lines: self.config.pty_scrollback_lines,
                });

                let pty = match pty_res {
                    Ok(p) => Arc::new(p),
                    Err(err) => {
                        let msg = err.to_string();
                        let _ = self.db.update_session_state(
                            &session.id,
                            SessionState::Failed,
                            Some(&msg),
                        );
                        return Err(CoreError::Runtime(msg));
                    }
                };

                self.pty_handles
                    .write()
                    .await
                    .insert(session.id.clone(), Arc::clone(&pty));

                self.db
                    .update_session_state(&session.id, SessionState::Running, None)?;
                self.emit_event(
                    &session.id,
                    None,
                    "session_state_changed",
                    &json!({ "state": SessionState::Running.as_str() }),
                )?;

                spawn_cli_rollout_watcher(
                    session.id.clone(),
                    managed_home,
                    Arc::clone(&self.db),
                    self.event_bus.clone(),
                    pty,
                );
            }
        }

        Ok(())
    }

    /// Applies a lifecycle status callback emitted by a CLI session's managed `hooks.json`.
    pub fn handle_cli_hook_event(
        &self,
        session_id: &str,
        event_type: &str,
        payload: serde_json::Value,
    ) -> Result<SessionRecord, CoreError> {
        let session = self
            .db
            .get_session(session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {session_id}")))?;

        if session.session_mode != SessionMode::Cli {
            return Err(CoreError::UnsupportedMode(
                "CLI hook events only apply to cli mode sessions".to_string(),
            ));
        }

        let target_state = match event_type {
            "turn_started" | "running" => Some(SessionState::Running),
            "waiting_approval" => Some(SessionState::WaitingApproval),
            "waiting_reply" | "idle" => Some(SessionState::WaitingReply),
            "turn_completed" | "completed" => Some(SessionState::Completed),
            _ => None,
        };

        let updated = if let Some(next) = target_state {
            if session.state.can_transition_to(next) {
                self.db.update_session_state(session_id, next, None)?
            } else {
                session
            }
        } else {
            session
        };

        self.emit_event(
            session_id,
            None,
            &format!("cli_hook_{event_type}"),
            &payload,
        )?;

        Ok(updated)
    }

    pub async fn send_reply(
        &self,
        req: SendReplyRequest,
    ) -> Result<SendReplyResponse, CoreError> {
        if let Some(ref key) = req.client_request_id {
            if let Some(existing) = self.db.get_idempotency(key)? {
                let resp: SendReplyResponse = serde_json::from_str(&existing.response_json)?;
                return Ok(resp);
            }
        }

        let session = self
            .db
            .get_session(&req.session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {}", req.session_id)))?;

        if session.session_mode != SessionMode::Chat {
            return Err(CoreError::UnsupportedMode(
                "send_reply is only supported in chat mode; use PTY input for cli mode"
                    .to_string(),
            ));
        }

        let handle = self
            .chat_handles
            .read()
            .await
            .get(&req.session_id)
            .cloned()
            .ok_or_else(|| {
                CoreError::Runtime(format!("no active chat handle for session {}", req.session_id))
            })?;

        if matches!(
            session.state,
            SessionState::Completed
                | SessionState::WaitingReply
                | SessionState::Cancelled
                | SessionState::Failed
                | SessionState::Orphaned
        ) {
            self.db
                .update_session_state(&req.session_id, SessionState::Running, None)?;
        }

        let turn_id = handle
            .start_turn(req.prompt)
            .await
            .map_err(|e| CoreError::Runtime(e.to_string()))?;

        let response = SendReplyResponse {
            session_id: req.session_id.clone(),
            turn_id,
        };

        if let Some(key) = req.client_request_id {
            self.db.put_idempotency(&IdempotencyRecord {
                client_request_id: key,
                device_id: req.device_id.unwrap_or_else(|| "desktop".to_string()),
                action_type: "send_reply".to_string(),
                resource_id: req.session_id,
                response_json: serde_json::to_string(&response)?,
                created_at: Utc::now().to_rfc3339(),
            })?;
        }

        Ok(response)
    }

    pub async fn decide_approval(
        &self,
        req: DecideApprovalRequest,
    ) -> Result<ApprovalRecord, CoreError> {
        let session = self
            .db
            .get_session(&req.session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {}", req.session_id)))?;

        if session.session_mode != SessionMode::Chat {
            return Err(CoreError::UnsupportedMode(
                "structured approval decisions are only supported in chat mode".to_string(),
            ));
        }

        if req.from_mobile {
            let pending = self.db.list_pending_approvals(&req.session_id)?;
            if let Some(target) = pending.into_iter().find(|a| a.id == req.approval_id) {
                if !target.mobile_eligible {
                    return Err(CoreError::Runtime(
                        "approval payload is incomplete and must be reviewed on desktop"
                            .to_string(),
                    ));
                }
            }
        }

        // Atomic SQLite CAS ensures only one caller wins the decision race.
        let updated = self.db.decide_approval_cas(
            &req.session_id,
            &req.approval_id,
            req.decision,
            &req.decided_by,
        )?;

        if let Some(handle) = self.chat_handles.read().await.get(&req.session_id).cloned() {
            let agent_decision = match req.decision {
                ApprovalDecision::AllowOnce => AgentApprovalDecision::AllowOnce,
                ApprovalDecision::Deny => AgentApprovalDecision::Deny,
            };
            handle
                .respond_approval(&updated.rpc_request_id, agent_decision)
                .await
                .map_err(|e| CoreError::Runtime(e.to_string()))?;
        }

        if self.db.list_pending_approvals(&req.session_id)?.is_empty() {
            if let Some(curr) = self.db.get_session(&req.session_id)? {
                if curr.state == SessionState::WaitingApproval {
                    let _ = self.db.update_session_state(
                        &req.session_id,
                        SessionState::Running,
                        None,
                    );
                }
            }
        }

        self.emit_event(
            &req.session_id,
            updated.turn_id.as_deref(),
            "approval_resolved",
            &json!({
                "approval_id": updated.id,
                "state": updated.state.as_str(),
                "decided_by": updated.decided_by,
            }),
        )?;

        Ok(updated)
    }

    pub async fn interrupt_session(&self, session_id: &str) -> Result<SessionRecord, CoreError> {
        let session = self
            .db
            .get_session(session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {session_id}")))?;

        match session.session_mode {
            SessionMode::Chat => {
                if let Some(handle) = self.chat_handles.read().await.get(session_id).cloned() {
                    let _ = handle.interrupt_turn().await;
                }
            }
            SessionMode::Cli => {
                if let Some(pty) = self.pty_handles.read().await.get(session_id).cloned() {
                    let _ = pty.send_interrupt();
                }
            }
        }

        let updated = if session.state.can_transition_to(SessionState::Cancelled) {
            self.db
                .update_session_state(session_id, SessionState::Cancelled, None)?
        } else {
            session
        };

        self.emit_event(
            session_id,
            None,
            "session_interrupted",
            &json!({ "state": updated.state.as_str() }),
        )?;

        Ok(updated)
    }

    pub async fn cleanup_session_worktree(
        &self,
        session_id: &str,
    ) -> Result<SessionRecord, CoreError> {
        let session = self
            .db
            .get_session(session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {session_id}")))?;

        let project = self
            .db
            .get_project(&session.project_id)?
            .ok_or_else(|| CoreError::NotFound(format!("project {}", session.project_id)))?;

        // Always terminate active process tree before removing the worktree directory.
        match session.session_mode {
            SessionMode::Chat => {
                if let Some(handle) = self.chat_handles.write().await.remove(session_id) {
                    let _ = handle.shutdown().await;
                }
            }
            SessionMode::Cli => {
                if let Some(pty) = self.pty_handles.write().await.remove(session_id) {
                    let _ = pty.terminate_tree().await;
                }
                let managed_home = self.config.managed_home_root.join(session_id);
                let _ = one_agents::drivers::codex::hooks::cleanup_managed_codex_home(&managed_home);
            }
        }

        one_worktree::remove_worktree(
            Path::new(&project.root_path),
            Path::new(&session.worktree_path),
            Some(session.worktree_branch.as_str()),
            true,
        )?;

        // Ensure valid state transition path to Archived.
        let curr = self
            .db
            .get_session(session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {session_id}")))?;
        if curr.state != SessionState::Archived {
            if !curr.state.can_transition_to(SessionState::Archived)
                && curr.state.can_transition_to(SessionState::Cancelled)
            {
                let _ = self
                    .db
                    .update_session_state(session_id, SessionState::Cancelled, None);
            }
            self.db
                .update_session_state(session_id, SessionState::Archived, None)?;
        }

        let archived = self
            .db
            .get_session(session_id)?
            .ok_or_else(|| CoreError::NotFound(format!("session {session_id}")))?;

        self.emit_event(
            session_id,
            None,
            "session_archived",
            &json!({ "worktree_path": archived.worktree_path }),
        )?;

        Ok(archived)
    }

    pub fn reconcile_on_startup(&self) -> Result<StartupReconcileReport, CoreError> {
        let orphaned_session_ids = self.db.reconcile_startup_orphans()?;
        for sid in &orphaned_session_ids {
            let _ = self.emit_event(
                sid,
                None,
                "session_orphaned",
                &json!({
                    "reason": "application restarted while session was active; original process terminated"
                }),
            );
        }

        let known: HashSet<PathBuf> = self
            .db
            .list_sessions()?
            .into_iter()
            .filter(|s| s.state != SessionState::Archived)
            .map(|s| PathBuf::from(s.worktree_path))
            .collect();
        let orphan_worktrees =
            one_worktree::scan_orphans(&self.config.worktree_base_root, &known)?;

        Ok(StartupReconcileReport {
            orphaned_session_ids,
            orphan_worktrees,
        })
    }

    fn emit_event(
        &self,
        session_id: &str,
        turn_id: Option<&str>,
        event_type: &str,
        payload: &serde_json::Value,
    ) -> Result<(), CoreError> {
        let payload_json = serde_json::to_string(payload)?;
        let record = self
            .db
            .append_event(session_id, turn_id, event_type, &payload_json)?;
        self.event_bus.publish(record);
        Ok(())
    }
}

fn spawn_cli_rollout_watcher(
    session_id: String,
    managed_home: PathBuf,
    db: Arc<StateDb>,
    event_bus: EventBus,
    pty: Arc<PtySessionHandle>,
) {
    tokio::spawn(async move {
        let mut tailer: Option<RolloutTailer> = None;

        loop {
            if tailer.is_none() {
                if let Some(path) = find_latest_rollout_file(&managed_home) {
                    tailer = Some(RolloutTailer::new(path));
                }
            }

            if let Some(ref mut t) = tailer {
                if let Ok(records) = t.poll_new() {
                    let rollout_path_str = t.path().to_string_lossy().to_string();
                    for rec in records {
                        match rec {
                            RolloutRecord::SessionMeta { thread_id, .. } => {
                                let _ = db.set_session_thread_info(
                                    &session_id,
                                    Some(&thread_id),
                                    Some(&rollout_path_str),
                                );
                                if let Ok(ev) = db.append_event(
                                    &session_id,
                                    None,
                                    "cli_session_meta",
                                    &json!({
                                        "thread_id": thread_id,
                                        "rollout_path": rollout_path_str,
                                    })
                                    .to_string(),
                                ) {
                                    event_bus.publish(ev);
                                }
                            }
                            RolloutRecord::TurnEvent {
                                event_type,
                                payload,
                            } => {
                                if let Ok(ev) = db.append_event(
                                    &session_id,
                                    None,
                                    &format!("cli_rollout_{event_type}"),
                                    &payload.to_string(),
                                ) {
                                    event_bus.publish(ev);
                                }
                            }
                        }
                    }
                }
            }

            if !pty.is_alive() {
                if let Ok(Some(curr)) = db.get_session(&session_id) {
                    if curr.state == SessionState::Running {
                        let _ = db.update_session_state(
                            &session_id,
                            SessionState::Completed,
                            None,
                        );
                    }
                }
                break;
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
}

fn spawn_chat_event_pump(
    session_id: String,
    db: Arc<StateDb>,
    event_bus: EventBus,
    mut rx: tokio::sync::broadcast::Receiver<NormalizedAgentEvent>,
) {
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    handle_normalized_event(&session_id, &db, &event_bus, ev);
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                    warn!(session_id = %session_id, skipped, "chat event pump lagged");
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                    debug!(session_id = %session_id, "chat event pump closed");
                    break;
                }
            }
        }
    });
}

fn handle_normalized_event(
    session_id: &str,
    db: &StateDb,
    event_bus: &EventBus,
    event: NormalizedAgentEvent,
) {
    let publish = |turn_id: Option<&str>, event_type: &str, payload: serde_json::Value| {
        if let Ok(json_str) = serde_json::to_string(&payload) {
            if let Ok(rec) = db.append_event(session_id, turn_id, event_type, &json_str) {
                event_bus.publish(rec);
            }
        }
    };

    match event {
        NormalizedAgentEvent::ThreadStarted { thread_id } => {
            let _ = db.set_session_thread_info(session_id, Some(&thread_id), None);
            publish(None, "thread_started", json!({ "thread_id": thread_id }));
        }
        NormalizedAgentEvent::TurnStarted { turn_id } => {
            publish(
                Some(&turn_id),
                "turn_started",
                json!({ "turn_id": turn_id }),
            );
        }
        NormalizedAgentEvent::MessageDelta {
            turn_id,
            item_id,
            delta,
        } => {
            publish(
                turn_id.as_deref(),
                "message_delta",
                json!({ "item_id": item_id, "delta": delta }),
            );
        }
        NormalizedAgentEvent::ItemCompleted {
            turn_id,
            item_id,
            item_type,
            payload,
        } => {
            publish(
                turn_id.as_deref(),
                "item_completed",
                json!({ "item_id": item_id, "item_type": item_type, "payload": payload }),
            );
        }
        NormalizedAgentEvent::ApprovalRequested(ApprovalRequestPayload {
            rpc_request_id,
            turn_id,
            kind,
            summary,
            detail,
            mobile_eligible,
        }) => {
            let approval_id = Uuid::new_v4().to_string();
            let now = Utc::now().to_rfc3339();
            let rec = ApprovalRecord {
                id: approval_id.clone(),
                session_id: session_id.to_string(),
                turn_id: turn_id.clone(),
                rpc_request_id: rpc_request_id.clone(),
                kind: match kind {
                    AgentApprovalKind::Command => ApprovalKind::Command,
                    AgentApprovalKind::Patch => ApprovalKind::Patch,
                },
                summary: summary.clone(),
                detail_json: detail.to_string(),
                mobile_eligible,
                state: ApprovalState::Pending,
                decided_by: None,
                decided_at: None,
                created_at: now,
            };
            if let Err(err) = db.insert_approval(&rec) {
                warn!(session_id = %session_id, %err, "failed to persist approval");
            }
            if let Ok(Some(curr)) = db.get_session(session_id) {
                if curr.state.can_transition_to(SessionState::WaitingApproval) {
                    let _ = db.update_session_state(
                        session_id,
                        SessionState::WaitingApproval,
                        None,
                    );
                }
            }
            publish(
                turn_id.as_deref(),
                "approval_requested",
                json!({
                    "approval_id": approval_id,
                    "rpc_request_id": rpc_request_id,
                    "kind": rec.kind.as_str(),
                    "summary": summary,
                    "mobile_eligible": mobile_eligible,
                }),
            );
        }
        NormalizedAgentEvent::TurnCompleted { turn_id, status } => {
            publish(
                turn_id.as_deref(),
                "turn_completed",
                json!({ "status": status }),
            );
            let next = if status.eq_ignore_ascii_case("failed") {
                SessionState::Failed
            } else {
                SessionState::Completed
            };
            if let Ok(Some(curr)) = db.get_session(session_id) {
                if curr.state.can_transition_to(next) {
                    let _ = db.update_session_state(session_id, next, None);
                }
            }
        }
        NormalizedAgentEvent::Error { message } => {
            publish(None, "agent_error", json!({ "message": message }));
            if let Ok(Some(curr)) = db.get_session(session_id) {
                if curr.state.can_transition_to(SessionState::Failed) {
                    let _ = db.update_session_state(
                        session_id,
                        SessionState::Failed,
                        Some(&message),
                    );
                }
            }
        }
        NormalizedAgentEvent::ProcessExited { code } => {
            publish(None, "process_exited", json!({ "code": code }));
            if let Ok(Some(curr)) = db.get_session(session_id) {
                if matches!(curr.state, SessionState::Running | SessionState::WaitingApproval) {
                    let next = if code == Some(0) {
                        SessionState::Completed
                    } else {
                        SessionState::Failed
                    };
                    if curr.state.can_transition_to(next) {
                        let _ = db.update_session_state(session_id, next, None);
                    }
                }
            }
        }
    }
}

fn map_agent_kind(kind: AgentKind) -> AgentDriverKind {
    match kind {
        AgentKind::Codex => AgentDriverKind::Codex,
    }
}

fn short_id(id: &str) -> String {
    id.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect()
}
