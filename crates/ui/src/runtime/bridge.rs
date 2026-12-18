use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::Global;
use one_agents::registry::AgentRegistry;
use one_agents::traits::{AgentDriverKind, AgentProbeResult};
use one_core::coordinator::{
    CoordinatorConfig, CreateSessionRequest, DecideApprovalRequest, ResumeSessionRequest,
    SendReplyRequest, SendReplyResponse, SessionCoordinator, StartupReconcileReport,
};
use one_core::db::StateDb;
use one_core::error::CoreError;
use one_core::model::{
    ApprovalRecord, EventRecord, ProjectRecord, SessionRecord, SessionState,
};
use one_pty::session::PtySessionHandle;
use one_worktree::diff::{ChangedFile, FileDiff};
use tokio::runtime::Runtime;
use tokio::sync::broadcast;

use crate::runtime::paths::AppPaths;
use crate::runtime::view_model::LiveSnapshot;

/// Global bridge held on GPUI `App` that owns the background Tokio runtime and
/// `SessionCoordinator`, keeping all blocking/async I/O off the UI thread.
#[derive(Clone)]
pub struct RuntimeBridge {
    rt: Arc<Runtime>,
    paths: AppPaths,
    coordinator: Arc<SessionCoordinator>,
    reconcile_report: Arc<StartupReconcileReport>,
}

impl Global for RuntimeBridge {}

impl RuntimeBridge {
    /// Initializes SQLite WAL storage, runs startup orphan reconciliation, and
    /// spins up the background Tokio multi-thread runtime.
    pub fn initialize(
        paths: AppPaths,
        codex_binary_override: Option<PathBuf>,
    ) -> Result<Self, CoreError> {
        paths
            .ensure_dirs()
            .map_err(|e| CoreError::Runtime(format!("failed to create data directories: {e}")))?;

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("onerust-bg")
            .enable_all()
            .build()
            .map_err(|e| CoreError::Runtime(format!("failed to start tokio runtime: {e}")))?;

        let db = Arc::new(StateDb::open(&paths.db_path)?);
        let registry = Arc::new(AgentRegistry::with_defaults());
        let mut cfg = CoordinatorConfig::new(
            paths.worktrees_root.clone(),
            paths.managed_home_root.clone(),
        );
        cfg.codex_binary_override = codex_binary_override;

        let coordinator = Arc::new(SessionCoordinator::new(db, registry, cfg));
        let reconcile_report = coordinator.reconcile_on_startup()?;

        Ok(Self {
            rt: Arc::new(rt),
            paths,
            coordinator,
            reconcile_report: Arc::new(reconcile_report),
        })
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn coordinator(&self) -> &Arc<SessionCoordinator> {
        &self.coordinator
    }

    pub fn reconcile_report(&self) -> &StartupReconcileReport {
        &self.reconcile_report
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<EventRecord> {
        self.coordinator.event_bus().subscribe()
    }

    /// Spawns a future onto the background Tokio runtime without blocking GPUI.
    pub fn spawn<F>(&self, fut: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.rt.spawn(fut)
    }

    /// Runs a short future synchronously on the background runtime (used for
    /// tests or graceful shutdown before process exit).
    pub fn block_on<F: Future>(&self, fut: F) -> F::Output {
        self.rt.block_on(fut)
    }

    /// Captures a consistent read-only snapshot of projects, ordered sessions,
    /// and pending approvals for UI rendering.
    pub fn load_snapshot(&self) -> Result<LiveSnapshot, CoreError> {
        let projects = self.coordinator.db().list_projects()?;
        let sessions = self.coordinator.list_sessions_ordered()?;
        let mut pending_approvals = std::collections::HashMap::new();
        for s in &sessions {
            let list = self.coordinator.db().list_pending_approvals(&s.id)?;
            if !list.is_empty() {
                pending_approvals.insert(s.id.clone(), list);
            }
        }
        Ok(LiveSnapshot::from_records(
            projects,
            sessions,
            pending_approvals,
            self.reconcile_report.as_ref().clone(),
        ))
    }

    pub fn register_project(
        &self,
        name: impl Into<String>,
        root_path: PathBuf,
    ) -> Result<ProjectRecord, CoreError> {
        self.coordinator.register_project(name, &root_path)
    }

    pub async fn create_session(
        &self,
        req: CreateSessionRequest,
    ) -> Result<SessionRecord, CoreError> {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move { coord.create_session(req).await })
            .await
            .map_err(|e| CoreError::Runtime(format!("create_session task join error: {e}")))?
    }

    pub async fn send_reply(
        &self,
        req: SendReplyRequest,
    ) -> Result<SendReplyResponse, CoreError> {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move { coord.send_reply(req).await })
            .await
            .map_err(|e| CoreError::Runtime(format!("send_reply task join error: {e}")))?
    }

    pub async fn decide_approval(
        &self,
        req: DecideApprovalRequest,
    ) -> Result<ApprovalRecord, CoreError> {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move { coord.decide_approval(req).await })
            .await
            .map_err(|e| CoreError::Runtime(format!("decide_approval task join error: {e}")))?
    }

    pub async fn interrupt_session(&self, session_id: String) -> Result<SessionRecord, CoreError> {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move { coord.interrupt_session(&session_id).await })
            .await
            .map_err(|e| CoreError::Runtime(format!("interrupt_session task join error: {e}")))?
    }

    pub async fn resume_session(
        &self,
        req: ResumeSessionRequest,
    ) -> Result<SessionRecord, CoreError> {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move { coord.resume_session(req).await })
            .await
            .map_err(|e| CoreError::Runtime(format!("resume_session task join error: {e}")))?
    }

    pub async fn cleanup_session_worktree(
        &self,
        session_id: String,
    ) -> Result<SessionRecord, CoreError> {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move { coord.cleanup_session_worktree(&session_id).await })
            .await
            .map_err(|e| CoreError::Runtime(format!("cleanup_worktree task join error: {e}")))?
    }

    pub async fn get_pty_handle(&self, session_id: String) -> Option<Arc<PtySessionHandle>> {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move { coord.get_pty_handle(&session_id).await })
            .await
            .ok()
            .flatten()
    }

    pub fn list_session_events(
        &self,
        session_id: &str,
        after_seq: i64,
        limit: i64,
    ) -> Result<Vec<EventRecord>, CoreError> {
        self.coordinator
            .list_session_events_after(session_id, after_seq, limit)
    }

    pub fn list_session_changes(&self, session_id: &str) -> Result<Vec<ChangedFile>, CoreError> {
        self.coordinator.list_session_changes(session_id)
    }

    pub fn get_session_file_diff(
        &self,
        session_id: &str,
        rel_path: &str,
        max_bytes: usize,
    ) -> Result<FileDiff, CoreError> {
        self.coordinator
            .get_session_file_diff(session_id, rel_path, max_bytes)
    }

    pub async fn probe_agent(&self, kind: AgentDriverKind) -> Option<AgentProbeResult> {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move {
                let driver = coord.registry().get(kind).ok()?;
                Some(driver.probe().await)
            })
            .await
            .ok()
            .flatten()
    }

    /// Counts active sessions that require user confirmation before exiting the app.
    pub fn active_session_counts(&self) -> (usize, usize) {
        let sessions = self
            .coordinator
            .db()
            .list_sessions()
            .unwrap_or_default();
        let running = sessions
            .iter()
            .filter(|s| matches!(s.state, SessionState::Starting | SessionState::Running))
            .count();
        let waiting = sessions
            .iter()
            .filter(|s| matches!(s.state, SessionState::WaitingApproval | SessionState::WaitingReply))
            .count();
        (running, waiting)
    }

    /// Gracefully interrupts all active sessions before explicit application exit.
    pub fn shutdown_all_active(&self) {
        let coord = Arc::clone(&self.coordinator);
        self.rt.block_on(async move {
            let sessions = coord.db().list_sessions().unwrap_or_default();
            for s in sessions {
                if matches!(
                    s.state,
                    SessionState::Starting
                        | SessionState::Running
                        | SessionState::WaitingApproval
                ) {
                    let _ = coord.interrupt_session(&s.id).await;
                    if let Some(pty) = coord.get_pty_handle(&s.id).await {
                        let _ = pty.terminate_tree().await;
                    }
                }
            }
        });
    }
}
