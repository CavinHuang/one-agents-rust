//! M2 desktop runtime bridge end-to-end verification tests.
//! Exercises `RuntimeBridge`, `LiveSnapshot`, `LivePrefs`, orphan worktree safety,
//! Chat timeline folding, CAS approvals, CLI PTY viewport helpers, worktree diff APIs,
//! and graceful shutdown.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use one_core::coordinator::{CreateSessionRequest, DecideApprovalRequest, SendReplyRequest};
use one_core::model::{AgentKind, ApprovalDecision, SessionMode, SessionOrigin, SessionState};
use one_pty::snapshot::ViewportSnapshot;
use onerust_ui::runtime::view_model::fold_chat_timeline;
use onerust_ui::runtime::{AppPaths, LivePrefs, RuntimeBridge};
use onerust_ui::shell::terminal_view;
use tempfile::TempDir;

fn init_git_repo(dir: &Path) {
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git failed");
        assert!(out.status.success(), "git {:?} failed", args);
    };
    run(&["init", "-b", "main"]);
    run(&["config", "user.email", "m2@onerust.dev"]);
    run(&["config", "user.name", "OneRust M2"]);
    fs::write(dir.join("README.md"), "# M2 Repo\n").unwrap();
    run(&["add", "."]);
    run(&["commit", "-m", "init"]);
}

fn write_fake_codex(dir: &Path) -> PathBuf {
    let path = dir.join("fake-codex-m2");
    let script = r#"#!/usr/bin/env python3
import json, os, sys, time

if len(sys.argv) > 1 and sys.argv[1] == "app-server":
    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        msg = json.loads(raw)
        method = msg.get("method")
        req_id = msg.get("id")
        if method == "initialize":
            print(json.dumps({"id": req_id, "result": {}}), flush=True)
        elif method == "thread/start":
            print(json.dumps({"id": req_id, "result": {"threadId": "thr-m2-1"}}), flush=True)
        elif method == "turn/start":
            print(json.dumps({"id": req_id, "result": {"turnId": "turn-m2-1"}}), flush=True)
            print(json.dumps({"method": "turn/started", "params": {"turnId": "turn-m2-1"}}), flush=True)
            print(json.dumps({"method": "item/agentMessage/delta", "params": {"turnId": "turn-m2-1", "itemId": "i1", "delta": "Hello "}}), flush=True)
            print(json.dumps({"method": "item/agentMessage/delta", "params": {"turnId": "turn-m2-1", "itemId": "i1", "delta": "M2!"}}), flush=True)
            print(json.dumps({
                "id": "appr-m2-1",
                "method": "item/commandExecution/requestApproval",
                "params": {"turnId": "turn-m2-1", "command": "cargo check", "cwd": os.getcwd()}
            }), flush=True)
        elif req_id == "appr-m2-1" and "result" in msg:
            print(json.dumps({"method": "turn/completed", "params": {"turnId": "turn-m2-1", "status": "completed"}}), flush=True)
        elif method == "turn/interrupt":
            print(json.dumps({"id": req_id, "result": {}}), flush=True)
else:
    sys.stdout.write("M2-CLI-VIEWPORT-READY\r\n")
    sys.stdout.flush()
    time.sleep(20)
"#;
    fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).unwrap();
    }
    path
}

#[test]
fn live_runtime_bridge_drives_chat_cli_diff_and_graceful_shutdown() {
    let temp = TempDir::new().unwrap();
    let repo_dir = temp.path().join("demo-repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_git_repo(&repo_dir);

    let fake_codex = write_fake_codex(temp.path());
    let paths = AppPaths::from_root(temp.path().join("OneRustData"));
    let bridge = RuntimeBridge::initialize(paths, Some(fake_codex)).unwrap();

    let project = bridge.register_project("DemoM2", repo_dir.clone()).unwrap();

    // 1. Create a Chat session and verify streaming delta folding + inline approval CAS
    let chat_sess = bridge
        .block_on(bridge.create_session(CreateSessionRequest {
            project_id: project.id.clone(),
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Chat,
            title: "M2 Chat".into(),
            prompt: Some("run check".into()),
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: Some("m2-chat-1".into()),
            device_id: Some("desktop".into()),
            binary_override: None,
        }))
        .unwrap();

    // Wait for approval to land in snapshot
    let mut snap = bridge.load_snapshot().unwrap();
    for _ in 0..40 {
        snap = bridge.load_snapshot().unwrap();
        if snap.pending_count_for(&chat_sess.id) == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(snap.pending_count_for(&chat_sess.id), 1);

    let events = bridge.list_session_events(&chat_sess.id, 0, 100).unwrap();
    let timeline = fold_chat_timeline(&events);
    assert!(
        timeline.iter().any(|t| t.body == "Hello M2!"),
        "expected folded streaming delta 'Hello M2!', got: {timeline:?}"
    );

    let appr = snap.pending_approvals.get(&chat_sess.id).unwrap()[0].clone();
    bridge
        .block_on(bridge.decide_approval(DecideApprovalRequest {
            session_id: chat_sess.id.clone(),
            approval_id: appr.id,
            decision: ApprovalDecision::AllowOnce,
            decided_by: "desktop".into(),
            from_mobile: false,
        }))
        .unwrap();

    // Follow-up reply
    let reply = bridge
        .block_on(bridge.send_reply(SendReplyRequest {
            session_id: chat_sess.id.clone(),
            prompt: "next".into(),
            client_request_id: Some("m2-reply-1".into()),
            device_id: Some("desktop".into()),
        }))
        .unwrap();
    assert_eq!(reply.turn_id, "turn-m2-1");

    // 2. Create a CLI session and verify structured PTY viewport snapshot + worktree diff
    let cli_sess = bridge
        .block_on(bridge.create_session(CreateSessionRequest {
            project_id: project.id,
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Cli,
            title: "M2 CLI".into(),
            prompt: None,
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: Some("m2-cli-1".into()),
            device_id: Some("desktop".into()),
            binary_override: None,
        }))
        .unwrap();

    let pty = bridge
        .block_on(bridge.get_pty_handle(cli_sess.id.clone()))
        .expect("pty handle");
    let mut joined = String::new();
    for _ in 0..40 {
        let vp = pty.snapshot_lines();
        joined = vp.lines.join("\n");
        if joined.contains("M2-CLI-VIEWPORT-READY") {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        joined.contains("M2-CLI-VIEWPORT-READY"),
        "PTY viewport snapshot missing expected line: {joined:?}"
    );

    // Modify file in CLI worktree and inspect via bridge diff APIs
    fs::write(Path::new(&cli_sess.worktree_path).join("m2_change.rs"), "fn ok() {}\n").unwrap();
    let changes = bridge.list_session_changes(&cli_sess.id).unwrap();
    assert!(changes.iter().any(|c| c.path == "m2_change.rs"));
    let diff = bridge
        .get_session_file_diff(&cli_sess.id, "m2_change.rs", 4096)
        .unwrap();
    assert!(diff.diff.contains("+fn ok() {}"));

    // 3. Verify active counts + graceful shutdown + worktree cleanup
    let (running, waiting) = bridge.active_session_counts();
    assert!(running + waiting >= 1);
    bridge.shutdown_all_active();

    let arch_chat = bridge
        .block_on(bridge.cleanup_session_worktree(chat_sess.id))
        .unwrap();
    let arch_cli = bridge
        .block_on(bridge.cleanup_session_worktree(cli_sess.id))
        .unwrap();
    assert_eq!(arch_chat.state, SessionState::Archived);
    assert_eq!(arch_cli.state, SessionState::Archived);
}

#[test]
fn prefs_persistence_and_orphan_worktree_cleanup_safety() {
    let temp = TempDir::new().unwrap();
    let paths = AppPaths::from_root(temp.path().join("OneRustData"));
    let bridge = RuntimeBridge::initialize(paths.clone(), None).unwrap();

    // 1. LivePrefs roundtrip
    let mut prefs = bridge.load_prefs();
    assert_eq!(prefs, LivePrefs::default());
    prefs.default_session_mode = SessionMode::Cli;
    prefs.default_sandbox_mode = "read-only".to_string();
    prefs.default_approval_policy = "never".to_string();
    prefs.hide_to_tray_notice_shown = true;
    bridge.save_prefs(&prefs).unwrap();

    let loaded = bridge.load_prefs();
    assert_eq!(loaded, prefs);

    // 2. Orphan worktree cleanup refuses paths outside worktrees_root
    let outside_dir = temp.path().join("outside-do-not-delete");
    fs::create_dir_all(&outside_dir).unwrap();
    let err = bridge.cleanup_orphan_worktree(&outside_dir).unwrap_err();
    assert!(
        err.to_string().contains("outside worktrees_root"),
        "unexpected error: {err}"
    );
    assert!(outside_dir.exists());

    // 3. Orphan worktree cleanup deletes stray directory inside worktrees_root and updates report
    let stray = paths.worktrees_root.join("proj1234").join("sess9999");
    fs::create_dir_all(&stray).unwrap();
    fs::write(stray.join("leftover.txt"), "stale").unwrap();

    let found = bridge.rescan_orphan_worktrees().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(bridge.reconcile_report().orphan_worktrees.len(), 1);

    bridge.cleanup_orphan_worktree(&stray).unwrap();
    assert!(!stray.exists());
    assert!(bridge.reconcile_report().orphan_worktrees.is_empty());
}

#[test]
fn terminal_view_grid_estimation_and_plain_text_copy() {
    let (cols, rows) = terminal_view::estimate_terminal_grid(960.0, 600.0);
    assert!((80..=160).contains(&cols), "unexpected cols: {cols}");
    assert!((24..=45).contains(&rows), "unexpected rows: {rows}");

    let (min_cols, min_rows) = terminal_view::estimate_terminal_grid(50.0, 50.0);
    assert_eq!(min_cols, 40);
    assert_eq!(min_rows, 10);

    let snap = ViewportSnapshot {
        cols: 80,
        rows: 5,
        cursor_row: 1,
        cursor_col: 0,
        lines: vec![
            "$ cargo check".into(),
            "Finished dev profile".into(),
            "".into(),
            "   ".into(),
            "".into(),
        ],
    };
    assert_eq!(
        terminal_view::viewport_plain_text(&snap),
        "$ cargo check\nFinished dev profile"
    );
}

#[test]
fn graceful_shutdown_closes_all_live_chat_and_cli_handles() {
    let tmp = TempDir::new().unwrap();
    let repo_dir = tmp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_git_repo(&repo_dir);

    let fake_codex = write_fake_codex(tmp.path());
    let paths = AppPaths::from_root(tmp.path().join("onerust-data"));
    let bridge = RuntimeBridge::initialize(paths, Some(fake_codex.clone())).unwrap();
    let proj = bridge.register_project("Shutdown Demo", repo_dir).unwrap();

    // Launch both a Chat session and a CLI session concurrently on the same project.
    let chat_sess = bridge
        .block_on(bridge.create_session(CreateSessionRequest {
            project_id: proj.id.clone(),
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Chat,
            origin: SessionOrigin::Desktop,
            title: "Shutdown Chat".into(),
            prompt: Some("Start and wait for approval".into()),
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            client_request_id: None,
            device_id: None,
            binary_override: Some(fake_codex.clone()),
        }))
        .unwrap();

    let cli_sess = bridge
        .block_on(bridge.create_session(CreateSessionRequest {
            project_id: proj.id.clone(),
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Cli,
            origin: SessionOrigin::Desktop,
            title: "Shutdown CLI".into(),
            prompt: None,
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            client_request_id: None,
            device_id: None,
            binary_override: Some(fake_codex),
        }))
        .unwrap();

    assert_eq!(bridge.active_handle_counts(), (1, 1));
    let (running, waiting) = bridge.active_session_counts();
    assert!(running + waiting >= 1, "expected active sessions before shutdown");

    // Graceful shutdown must drain and terminate both live Chat and CLI handles.
    let report = bridge.shutdown_all_active();
    assert_eq!(report.closed_chat_handles, 1);
    assert_eq!(report.terminated_pty_handles, 1);
    assert_eq!(bridge.active_handle_counts(), (0, 0));

    // Verify shutdown is idempotent.
    let second = bridge.shutdown_all_active();
    assert_eq!(second.interrupted_sessions, 0);
    assert_eq!(second.closed_chat_handles, 0);
    assert_eq!(second.terminated_pty_handles, 0);

    // Clean up worktrees cleanly now that all child processes are stopped.
    let _ = bridge.block_on(bridge.cleanup_session_worktree(chat_sess.id));
    let _ = bridge.block_on(bridge.cleanup_session_worktree(cli_sess.id));
}

#[test]
fn tray_status_formatting_and_preview_flag_parsing() {
    assert_eq!(
        onerust_ui::tray::format_tray_tooltip(2, 1),
        "OneRust — 运行中: 2 · 待审批: 1"
    );
    assert_eq!(
        onerust_ui::tray::format_tray_status_label(2, 1),
        "状态：运行中 2 / 待审批 1"
    );
    assert_eq!(
        onerust_ui::run::PreviewScenario::from_flag("--preview=workspace"),
        Some(onerust_ui::run::PreviewScenario::Workspace)
    );
    assert_eq!(
        onerust_ui::run::PreviewScenario::from_flag("--preview=empty"),
        Some(onerust_ui::run::PreviewScenario::Empty)
    );
    assert_eq!(
        onerust_ui::run::PreviewScenario::from_flag("--preview=sync-failure"),
        Some(onerust_ui::run::PreviewScenario::UsageRefreshFailure)
    );
    assert_eq!(
        onerust_ui::run::PreviewScenario::from_flag("--preview=sidebar-error"),
        Some(onerust_ui::run::PreviewScenario::SidebarError)
    );
    assert_eq!(onerust_ui::run::PreviewScenario::from_flag("--live"), None);
}
