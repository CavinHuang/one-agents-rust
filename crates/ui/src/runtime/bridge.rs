use std::collections::HashSet;
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, RwLock};

use gpui_kit::Global;
use one_agents::registry::AgentRegistry;
use one_agents::traits::{AgentDriverKind, AgentProbeResult};
use one_core::coordinator::{
    CoordinatorConfig, CreateSessionRequest, DecideApprovalRequest, ResumeSessionRequest,
    SendReplyRequest, SendReplyResponse, SessionCoordinator, ShutdownReport,
    StartupReconcileReport,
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
use crate::runtime::prefs::LivePrefs;
use crate::runtime::view_model::LiveSnapshot;

/// Global bridge held on GPUI `App` that owns the background Tokio runtime and
/// `SessionCoordinator`, keeping all blocking/async I/O off the UI thread.
#[derive(Clone)]
pub struct RuntimeBridge {
    rt: Arc<Runtime>,
    paths: AppPaths,
    coordinator: Arc<SessionCoordinator>,
    reconcile_report: Arc<RwLock<StartupReconcileReport>>,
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
            reconcile_report: Arc::new(RwLock::new(reconcile_report)),
        })
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn coordinator(&self) -> &Arc<SessionCoordinator> {
        &self.coordinator
    }

    pub fn reconcile_report(&self) -> StartupReconcileReport {
        self.reconcile_report
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn load_prefs(&self) -> LivePrefs {
        LivePrefs::load(&self.paths.root)
    }

    pub fn save_prefs(&self, prefs: &LivePrefs) -> Result<(), CoreError> {
        prefs
            .save(&self.paths.root)
            .map_err(|e| CoreError::Runtime(format!("failed to save desktop preferences: {e}")))
    }

    /// Rescans `worktrees_root` against active SQLite session paths and updates
    /// the cached `reconcile_report.orphan_worktrees` list.
    pub fn rescan_orphan_worktrees(&self) -> Result<Vec<PathBuf>, CoreError> {
        let sessions = self.coordinator.db().list_sessions()?;
        let known: HashSet<PathBuf> = sessions
            .into_iter()
            .filter(|s| !s.worktree_path.is_empty())
            .map(|s| PathBuf::from(s.worktree_path))
            .collect();
        let orphans = one_worktree::scan_orphans(&self.paths.worktrees_root, &known)
            .map_err(|e| CoreError::Runtime(format!("failed to scan orphan worktrees: {e}")))?;
        if let Ok(mut guard) = self.reconcile_report.write() {
            guard.orphan_worktrees = orphans.clone();
        }
        Ok(orphans)
    }

    /// Safely deletes an orphan worktree directory strictly inside `worktrees_root`,
    /// rejecting any path that escapes the managed root.
    pub fn cleanup_orphan_worktree(&self, path: &Path) -> Result<(), CoreError> {
        let canon_root = fs::canonicalize(&self.paths.worktrees_root).map_err(|e| {
            CoreError::Runtime(format!("failed to canonicalize worktrees_root: {e}"))
        })?;
        let canon_target = fs::canonicalize(path).map_err(|e| {
            CoreError::Runtime(format!(
                "failed to canonicalize orphan worktree {}: {e}",
                path.display()
            ))
        })?;

        if !canon_target.starts_with(&canon_root) || canon_target == canon_root {
            return Err(CoreError::Runtime(format!(
                "refusing to delete path outside worktrees_root: {}",
                path.display()
            )));
        }

        fs::remove_dir_all(&canon_target).map_err(|e| {
            CoreError::Runtime(format!(
                "failed to delete orphan worktree {}: {e}",
                canon_target.display()
            ))
        })?;

        // Clean up empty parent project bucket if it became empty
        if let Some(parent) = canon_target.parent() {
            if parent != canon_root && parent.starts_with(&canon_root) {
                let _ = fs::remove_dir(parent);
            }
        }

        let _ = self.rescan_orphan_worktrees();
        Ok(())
    }

    /// Opens a local directory in the OS native file manager.
    pub fn open_in_file_manager(path: &Path) -> Result<(), CoreError> {
        if !path.exists() {
            return Err(CoreError::Runtime(format!(
                "directory does not exist: {}",
                path.display()
            )));
        }

        #[cfg(target_os = "windows")]
        let mut cmd = {
            let mut c = Command::new("explorer.exe");
            c.arg(path);
            c
        };
        #[cfg(target_os = "macos")]
        let mut cmd = {
            let mut c = Command::new("open");
            c.arg(path);
            c
        };
        #[cfg(all(unix, not(target_os = "macos")))]
        let mut cmd = {
            let mut c = Command::new("xdg-open");
            c.arg(path);
            c
        };

        cmd.spawn().map_err(|e| {
            CoreError::Runtime(format!(
                "failed to open directory {} in file manager: {e}",
                path.display()
            ))
        })?;
        Ok(())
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
            self.reconcile_report(),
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

    /// Returns live in-memory `(chat_handles, pty_handles)` counts.
    pub fn active_handle_counts(&self) -> (usize, usize) {
        let coord = Arc::clone(&self.coordinator);
        self.rt.block_on(async move { coord.active_handle_counts().await })
    }

    /// Gracefully interrupts all active sessions and shuts down every live Chat/PTY
    /// child process synchronously on the background Tokio runtime.
    pub fn shutdown_all_active(&self) -> ShutdownReport {
        let coord = Arc::clone(&self.coordinator);
        self.rt.block_on(async move { coord.shutdown_all().await })
    }

    /// Non-blocking variant of `shutdown_all_active` for UI exit confirmation tasks.
    pub async fn shutdown_all_async(&self) -> ShutdownReport {
        let coord = Arc::clone(&self.coordinator);
        self.rt
            .spawn(async move { coord.shutdown_all().await })
            .await
            .unwrap_or_default()
    }
}
