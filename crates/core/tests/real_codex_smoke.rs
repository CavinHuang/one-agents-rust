//! Real Codex CLI end-to-end smoke tests (ignored by default).
//! Run manually on a machine with `codex` installed and authenticated:
//!   cargo test -p one-core --test real_codex_smoke -- --ignored --nocapture

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use one_agents::registry::AgentRegistry;
use one_agents::traits::AgentDriverKind;
use one_core::coordinator::{
    CoordinatorConfig, CreateSessionRequest, ResumeSessionRequest, SessionCoordinator,
};
use one_core::db::StateDb;
use one_core::model::{AgentKind, SessionMode, SessionOrigin, SessionState};
use tempfile::TempDir;

fn init_temp_git_repo(dir: &Path) {
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git command failed");
        assert!(out.status.success(), "git {:?} failed", args);
    };
    run(&["init", "-b", "main"]);
    run(&["config", "user.email", "smoke@onerust.dev"]);
    run(&["config", "user.name", "OneRust Smoke"]);
    fs::write(dir.join("README.md"), "# smoke repo\n").unwrap();
    run(&["add", "."]);
    run(&["commit", "-m", "init"]);
}

#[tokio::test]
#[ignore = "requires local codex CLI installation and valid credentials"]
async fn real_codex_chat_app_server_smoke() {
    let registry = Arc::new(AgentRegistry::with_defaults());
    let probe = registry.get(AgentDriverKind::Codex).unwrap().probe().await;
    assert!(probe.binary_path.is_some(), "codex CLI not found in PATH");

    let temp = TempDir::new().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_temp_git_repo(&repo_dir);

    let db = Arc::new(StateDb::open_in_memory().unwrap());
    let cfg = CoordinatorConfig::new(
        temp.path().join("worktrees"),
        temp.path().join("managed-home"),
    );
    let coord = SessionCoordinator::new(db, registry, cfg);
    let project = coord.register_project("SmokeChat", &repo_dir).unwrap();

    let session = coord
        .create_session(CreateSessionRequest {
            project_id: project.id,
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Chat,
            title: "Real Codex Chat Smoke".into(),
            prompt: Some("Reply with exactly: OK".into()),
            sandbox_mode: "read-only".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: None,
            device_id: None,
            binary_override: None,
        })
        .await
        .unwrap();

    assert!(session.agent_thread_id.is_some());
    tokio::time::sleep(Duration::from_secs(3)).await;

    // Interrupt and test cold resume
    let _ = coord.interrupt_session(&session.id).await.unwrap();
    let resumed = coord
        .resume_session(ResumeSessionRequest {
            session_id: session.id.clone(),
            prompt: None,
            binary_override: None,
        })
        .await
        .unwrap();
    assert_eq!(resumed.state, SessionState::Running);

    let archived = coord.cleanup_session_worktree(&session.id).await.unwrap();
    assert_eq!(archived.state, SessionState::Archived);
}

#[tokio::test]
#[ignore = "requires local codex CLI installation and valid credentials"]
async fn real_codex_cli_pty_smoke() {
    let registry = Arc::new(AgentRegistry::with_defaults());
    let probe = registry.get(AgentDriverKind::Codex).unwrap().probe().await;
    assert!(probe.binary_path.is_some(), "codex CLI not found in PATH");

    let temp = TempDir::new().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_temp_git_repo(&repo_dir);

    let db = Arc::new(StateDb::open_in_memory().unwrap());
    let cfg = CoordinatorConfig::new(
        temp.path().join("worktrees"),
        temp.path().join("managed-home"),
    );
    let coord = SessionCoordinator::new(db, registry, cfg);
    let project = coord.register_project("SmokeCli", &repo_dir).unwrap();

    let session = coord
        .create_session(CreateSessionRequest {
            project_id: project.id,
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Cli,
            title: "Real Codex CLI Smoke".into(),
            prompt: None,
            sandbox_mode: "read-only".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: None,
            device_id: None,
            binary_override: None,
        })
        .await
        .unwrap();

    tokio::time::sleep(Duration::from_secs(2)).await;
    let pty = coord.get_pty_handle(&session.id).await.expect("pty handle");
    assert!(!pty.snapshot_ansi().is_empty());

    let archived = coord.cleanup_session_worktree(&session.id).await.unwrap();
    assert_eq!(archived.state, SessionState::Archived);
}
