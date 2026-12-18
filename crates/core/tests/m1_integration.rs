use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use one_agents::registry::AgentRegistry;
use one_core::coordinator::{
    CoordinatorConfig, CreateSessionRequest, DecideApprovalRequest, ResumeSessionRequest,
    SendReplyRequest, SessionCoordinator,
};
use one_core::db::StateDb;
use one_core::error::CoreError;
use one_core::model::{
    AgentKind, ApprovalDecision, ApprovalKind, ApprovalRecord, ApprovalState, SessionMode,
    SessionOrigin, SessionState,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::task::JoinSet;

fn init_temp_git_repo(dir: &Path) {
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git command failed");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(&["init", "-b", "main"]);
    run(&["config", "user.email", "test@onerust.dev"]);
    run(&["config", "user.name", "OneRust Test"]);
    fs::write(dir.join("README.md"), "# test repo\n").unwrap();
    run(&["add", "."]);
    run(&["commit", "-m", "init"]);
}

/// Creates a fake `codex` executable supporting both:
/// - `codex app-server`: JSONL RPC with streaming delta, `thread/resume`, and 2 approvals
/// - `codex ...` (CLI mode): writes a rollout JSONL under `CODEX_HOME/sessions/`, optionally spawns
///   a grandchild subprocess, prints ANSI banner, and waits until interrupted/killed.
fn write_fake_codex_binary(dir: &Path, log_path: &Path) -> PathBuf {
    let script_path = dir.join("fake-codex");
    let script = format!(
        r#"#!/usr/bin/env python3
import json, os, signal, subprocess, sys, time

LOG_PATH = {log_path:?}

def log_line(msg):
    with open(LOG_PATH, "a", encoding="utf-8") as f:
        f.write(msg + "\n")

if len(sys.argv) > 1 and sys.argv[1] == "app-server":
    turn_counter = 0
    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        msg = json.loads(raw)
        method = msg.get("method")
        req_id = msg.get("id")

        if method == "initialize":
            print(json.dumps({{"id": req_id, "result": {{"server": "fake-codex"}}}}), flush=True)
        elif method == "thread/start":
            print(json.dumps({{"id": req_id, "result": {{"threadId": "thr-fake-1"}}}}), flush=True)
        elif method == "thread/resume":
            params = msg.get("params", {{}})
            log_line(
                f"thread_resume:{{params.get('threadId')}}:{{params.get('sandbox')}}:{{params.get('approvalPolicy')}}"
            )
            print(json.dumps({{"id": req_id, "result": {{"threadId": params.get("threadId", "thr-resumed")}}}}), flush=True)
        elif method == "turn/start":
            turn_counter += 1
            tid = f"turn-{{turn_counter}}"
            print(json.dumps({{"id": req_id, "result": {{"turnId": tid}}}}), flush=True)
            print(json.dumps({{"method": "turn/started", "params": {{"turnId": tid}}}}), flush=True)
            print(json.dumps({{
                "method": "item/agentMessage/delta",
                "params": {{"turnId": tid, "itemId": "m1", "delta": "working..."}}
            }}), flush=True)

            prompt_text = ""
            inp = msg.get("params", {{}}).get("input", [])
            if inp and isinstance(inp, list):
                prompt_text = inp[0].get("text", "")

            if "need-approvals" in prompt_text:
                print(json.dumps({{
                    "id": "srv-appr-1",
                    "method": "item/commandExecution/requestApproval",
                    "params": {{
                        "turnId": tid,
                        "command": "cargo test",
                        "cwd": os.getcwd(),
                        "reason": "Run test suite"
                    }}
                }}), flush=True)
                print(json.dumps({{
                    "id": "srv-appr-2",
                    "method": "item/commandExecution/requestApproval",
                    "params": {{
                        "turnId": tid,
                        "command": "rm -rf ./tmp"
                    }}
                }}), flush=True)
            else:
                print(json.dumps({{
                    "method": "turn/completed",
                    "params": {{"turnId": tid, "status": "completed"}}
                }}), flush=True)
        elif method == "turn/interrupt":
            log_line("interrupted")
            print(json.dumps({{"id": req_id, "result": {{}}}}), flush=True)
        elif req_id is not None and "result" in msg:
            log_line(f"approval_response:{{req_id}}:{{json.dumps(msg['result'])}}")
            if req_id == "srv-appr-2":
                print(json.dumps({{
                    "method": "turn/completed",
                    "params": {{"turnId": f"turn-{{turn_counter}}", "status": "completed"}}
                }}), flush=True)
else:
    # CLI TUI mode simulation
    codex_home = os.environ.get("CODEX_HOME")
    if codex_home:
        sess_dir = os.path.join(codex_home, "sessions", "2026", "12", "18")
        os.makedirs(sess_dir, exist_ok=True)
        rollout_file = os.path.join(sess_dir, "rollout-fake-001.jsonl")
        with open(rollout_file, "w", encoding="utf-8") as f:
            f.write(json.dumps({{
                "type": "session_meta",
                "payload": {{"id": "thr-cli-rollout-99", "cwd": os.getcwd(), "cli_version": "0.1.0"}}
            }}) + "\n")
            f.write(json.dumps({{"type": "turn_started", "turn_id": "cli-t1"}}) + "\n")

    # Optionally spawn a grandchild subprocess holding cwd inside the worktree
    if any("spawn-grandchild" in a for a in sys.argv[1:]):
        gc = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
        log_line(f"grandchild_pid:{{gc.pid}}")

    sys.stdout.write("\x1b[32mFakeCodex TUI Ready\x1b[0m\r\n")
    sys.stdout.flush()
    def on_int(signum, frame):
        sys.stdout.write("INTERRUPTED\r\n")
        sys.stdout.flush()
        sys.exit(0)
    signal.signal(signal.SIGINT, on_int)
    time.sleep(30)
"#,
        log_path = log_path.to_string_lossy()
    );
    fs::write(&script_path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&script_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script_path, perms).unwrap();
    }
    script_path
}

fn build_coordinator(temp: &TempDir, fake_codex: PathBuf) -> Arc<SessionCoordinator> {
    let db = Arc::new(StateDb::open_in_memory().unwrap());
    let registry = Arc::new(AgentRegistry::with_defaults());
    let mut cfg = CoordinatorConfig::new(
        temp.path().join("worktrees"),
        temp.path().join("managed-home"),
    );
    cfg.codex_binary_override = Some(fake_codex);
    Arc::new(SessionCoordinator::new(db, registry, cfg))
}

#[tokio::test]
async fn concurrent_chat_sessions_use_isolated_worktrees_and_idempotency() {
    let temp = TempDir::new().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_temp_git_repo(&repo_dir);

    let log_path = temp.path().join("fake-codex.log");
    let fake_codex = write_fake_codex_binary(temp.path(), &log_path);
    let coord = build_coordinator(&temp, fake_codex);

    let project = coord.register_project("Demo", &repo_dir).unwrap();

    let s1 = coord
        .create_session(CreateSessionRequest {
            project_id: project.id.clone(),
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Chat,
            title: "Session A".into(),
            prompt: Some("hello A".into()),
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: Some("idem-create-1".into()),
            device_id: None,
            binary_override: None,
        })
        .await
        .unwrap();

    let s1_dup = coord
        .create_session(CreateSessionRequest {
            project_id: project.id.clone(),
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Chat,
            title: "Session A".into(),
            prompt: Some("hello A".into()),
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: Some("idem-create-1".into()),
            device_id: None,
            binary_override: None,
        })
        .await
        .unwrap();
    assert_eq!(s1.id, s1_dup.id);

    let s2 = coord
        .create_session(CreateSessionRequest {
            project_id: project.id.clone(),
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Chat,
            title: "Session B".into(),
            prompt: Some("hello B".into()),
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Mobile,
            client_request_id: Some("idem-create-2".into()),
            device_id: Some("dev-1".into()),
            binary_override: None,
        })
        .await
        .unwrap();

    assert_ne!(s1.id, s2.id);
    assert_ne!(s1.worktree_path, s2.worktree_path);
    assert_ne!(s1.worktree_branch, s2.worktree_branch);

    // Verify filesystem isolation and worktree diff APIs on SessionCoordinator.
    fs::write(Path::new(&s1.worktree_path).join("only_in_a.txt"), "hello A\n").unwrap();
    assert!(!Path::new(&s2.worktree_path).join("only_in_a.txt").exists());
    assert!(!repo_dir.join("only_in_a.txt").exists());

    let changes = coord.list_session_changes(&s1.id).unwrap();
    assert!(changes.iter().any(|c| c.path == "only_in_a.txt"));
    let diff = coord
        .get_session_file_diff(&s1.id, "only_in_a.txt", 4096)
        .unwrap();
    assert!(diff.diff.contains("+hello A"));

    tokio::time::sleep(Duration::from_millis(150)).await;
    let a1 = coord.cleanup_session_worktree(&s1.id).await.unwrap();
    let a2 = coord.cleanup_session_worktree(&s2.id).await.unwrap();
    assert_eq!(a1.state, SessionState::Archived);
    assert_eq!(a2.state, SessionState::Archived);
    assert!(!Path::new(&s1.worktree_path).exists());
    assert!(!Path::new(&s2.worktree_path).exists());
}

#[tokio::test]
async fn chat_approval_cas_concurrency_and_incomplete_mobile_rejection() {
    let temp = TempDir::new().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_temp_git_repo(&repo_dir);

    let log_path = temp.path().join("fake-codex.log");
    let fake_codex = write_fake_codex_binary(temp.path(), &log_path);
    let coord = build_coordinator(&temp, fake_codex);

    let project = coord.register_project("Demo", &repo_dir).unwrap();
    let session = coord
        .create_session(CreateSessionRequest {
            project_id: project.id,
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Chat,
            title: "Approval Test".into(),
            prompt: Some("need-approvals".into()),
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: None,
            device_id: None,
            binary_override: None,
        })
        .await
        .unwrap();

    let mut pending = Vec::new();
    for _ in 0..40 {
        pending = coord.db().list_pending_approvals(&session.id).unwrap();
        if pending.len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(pending.len(), 2, "expected 2 pending approvals");

    let complete_appr = pending
        .iter()
        .find(|a| a.rpc_request_id == "srv-appr-1")
        .unwrap()
        .clone();
    let incomplete_appr = pending
        .iter()
        .find(|a| a.rpc_request_id == "srv-appr-2")
        .unwrap()
        .clone();

    assert!(complete_appr.mobile_eligible);
    assert!(!incomplete_appr.mobile_eligible);

    let mobile_err = coord
        .decide_approval(DecideApprovalRequest {
            session_id: session.id.clone(),
            approval_id: incomplete_appr.id.clone(),
            decision: ApprovalDecision::AllowOnce,
            decided_by: "mobile-dev-1".into(),
            from_mobile: true,
        })
        .await
        .unwrap_err();
    assert!(matches!(mobile_err, CoreError::Runtime(_)));

    let mut set = JoinSet::new();
    for idx in 0..10 {
        let c = Arc::clone(&coord);
        let sid = session.id.clone();
        let aid = complete_appr.id.clone();
        set.spawn(async move {
            c.decide_approval(DecideApprovalRequest {
                session_id: sid,
                approval_id: aid,
                decision: ApprovalDecision::AllowOnce,
                decided_by: format!("actor-{idx}"),
                from_mobile: true,
            })
            .await
        });
    }

    let mut wins = 0;
    let mut cas_conflicts = 0;
    while let Some(res) = set.join_next().await {
        match res.unwrap() {
            Ok(_) => wins += 1,
            Err(CoreError::ApprovalAlreadyResolved(_)) => cas_conflicts += 1,
            Err(other) => panic!("unexpected error: {other}"),
        }
    }
    assert_eq!(wins, 1);
    assert_eq!(cas_conflicts, 9);

    let desktop_res = coord
        .decide_approval(DecideApprovalRequest {
            session_id: session.id.clone(),
            approval_id: incomplete_appr.id.clone(),
            decision: ApprovalDecision::Deny,
            decided_by: "desktop".into(),
            from_mobile: false,
        })
        .await
        .unwrap();
    assert_eq!(desktop_res.state, ApprovalState::Denied);

    tokio::time::sleep(Duration::from_millis(120)).await;
    let log_text = fs::read_to_string(&log_path).unwrap_or_default();
    let appr1_count = log_text
        .lines()
        .filter(|l| l.starts_with("approval_response:srv-appr-1:"))
        .count();
    assert_eq!(appr1_count, 1, "RPC response must be sent exactly once");

    let r1 = coord
        .send_reply(SendReplyRequest {
            session_id: session.id.clone(),
            prompt: "follow up".into(),
            client_request_id: Some("idem-reply-1".into()),
            device_id: Some("dev-1".into()),
        })
        .await
        .unwrap();
    let r2 = coord
        .send_reply(SendReplyRequest {
            session_id: session.id.clone(),
            prompt: "follow up".into(),
            client_request_id: Some("idem-reply-1".into()),
            device_id: Some("dev-1".into()),
        })
        .await
        .unwrap();
    assert_eq!(r1.turn_id, r2.turn_id);

    coord.cleanup_session_worktree(&session.id).await.unwrap();
}

#[tokio::test]
async fn chat_cold_resume_spawns_fresh_app_server_with_pinned_policy() {
    let temp = TempDir::new().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_temp_git_repo(&repo_dir);

    let log_path = temp.path().join("fake-codex.log");
    let fake_codex = write_fake_codex_binary(temp.path(), &log_path);
    let coord = build_coordinator(&temp, fake_codex);

    let project = coord.register_project("ResumeDemo", &repo_dir).unwrap();
    let session = coord
        .create_session(CreateSessionRequest {
            project_id: project.id,
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Chat,
            title: "Cold Resume".into(),
            prompt: None,
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: None,
            device_id: None,
            binary_override: None,
        })
        .await
        .unwrap();
    assert_eq!(session.agent_thread_id.as_deref(), Some("thr-fake-1"));

    // Simulate app restart reconciliation -> Orphaned
    let report = coord.reconcile_on_startup().unwrap();
    assert!(report.orphaned_session_ids.contains(&session.id));

    // Cold-resume spawns a fresh app-server with thread/resume and pinned sandbox/approvalPolicy
    let resumed = coord
        .resume_session(ResumeSessionRequest {
            session_id: session.id.clone(),
            prompt: Some("continue after restart".into()),
            binary_override: None,
        })
        .await
        .unwrap();
    assert!(matches!(resumed.state, SessionState::Running | SessionState::Completed));

    tokio::time::sleep(Duration::from_millis(120)).await;
    let log_text = fs::read_to_string(&log_path).unwrap_or_default();
    assert!(
        log_text.contains("thread_resume:thr-fake-1:workspace-write:on-request"),
        "expected thread/resume with pinned policy in log, got: {log_text}"
    );

    coord.cleanup_session_worktree(&session.id).await.unwrap();
}

#[tokio::test]
async fn cli_session_pty_snapshot_rollout_hooks_process_tree_and_cleanup() {
    let temp = TempDir::new().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_temp_git_repo(&repo_dir);

    let log_path = temp.path().join("fake-codex.log");
    let fake_codex = write_fake_codex_binary(temp.path(), &log_path);
    let coord = build_coordinator(&temp, fake_codex);

    let project = coord.register_project("CliDemo", &repo_dir).unwrap();
    let session = coord
        .create_session(CreateSessionRequest {
            project_id: project.id,
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Cli,
            title: "CLI Session".into(),
            prompt: Some("spawn-grandchild".into()),
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: None,
            device_id: None,
            binary_override: None,
        })
        .await
        .unwrap();

    // 1. Verify ANSI snapshot captures rendered TUI output
    let pty = coord.get_pty_handle(&session.id).await.expect("pty handle");
    let mut snap_text = String::new();
    for _ in 0..40 {
        snap_text = String::from_utf8_lossy(&pty.snapshot_ansi()).to_string();
        if snap_text.contains("FakeCodex TUI Ready") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert!(
        snap_text.contains("FakeCodex TUI Ready"),
        "snapshot missing expected TUI banner: {snap_text:?}"
    );

    // 2. Verify CLI rollout watcher captures `session_meta.id` into SQLite
    let mut captured_tid = None;
    for _ in 0..40 {
        if let Some(rec) = coord.db().get_session(&session.id).unwrap() {
            if rec.agent_thread_id.is_some() {
                captured_tid = rec.agent_thread_id;
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert_eq!(captured_tid.as_deref(), Some("thr-cli-rollout-99"));

    // 3. Verify CLI hook callback updates session state and overview ordering
    let waiting = coord
        .handle_cli_hook_event(
            &session.id,
            "waiting_approval",
            json!({"source": "hooks.json"}),
        )
        .unwrap();
    assert_eq!(waiting.state, SessionState::WaitingApproval);
    let ordered = coord.list_sessions_ordered().unwrap();
    assert_eq!(ordered[0].id, session.id);

    // 4. Chat-only APIs must reject CLI sessions with UnsupportedMode
    let reply_err = coord
        .send_reply(SendReplyRequest {
            session_id: session.id.clone(),
            prompt: "nope".into(),
            client_request_id: None,
            device_id: None,
        })
        .await
        .unwrap_err();
    assert!(matches!(reply_err, CoreError::UnsupportedMode(_)));

    let appr_err = coord
        .decide_approval(DecideApprovalRequest {
            session_id: session.id.clone(),
            approval_id: "any".into(),
            decision: ApprovalDecision::AllowOnce,
            decided_by: "desktop".into(),
            from_mobile: false,
        })
        .await
        .unwrap_err();
    assert!(matches!(appr_err, CoreError::UnsupportedMode(_)));

    // 5. Cleanup terminates process tree (including grandchild) and removes worktree cleanly
    let archived = coord.cleanup_session_worktree(&session.id).await.unwrap();
    assert_eq!(archived.state, SessionState::Archived);
    assert!(!Path::new(&session.worktree_path).exists());

    // Verify grandchild PID was spawned and is no longer alive on Unix
    #[cfg(unix)]
    {
        let log_text = fs::read_to_string(&log_path).unwrap_or_default();
        if let Some(pid_line) = log_text.lines().find(|l| l.starts_with("grandchild_pid:")) {
            let pid = pid_line.trim_start_matches("grandchild_pid:").trim();
            // Give OS a brief moment to reap the killed process group
            tokio::time::sleep(Duration::from_millis(80)).await;
            let out = Command::new("ps").args(["-p", pid, "-o", "stat="]).output().unwrap();
            let stat = String::from_utf8_lossy(&out.stdout).trim().to_string();
            assert!(
                !out.status.success() || stat.is_empty() || stat.starts_with('Z'),
                "grandchild pid {pid} should be terminated, still alive with stat={stat:?}"
            );
        }
    }
}

#[tokio::test]
async fn startup_reconciliation_marks_orphans_emits_event_and_detects_stray_worktrees() {
    let temp = TempDir::new().unwrap();
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();
    init_temp_git_repo(&repo_dir);

    let log_path = temp.path().join("fake-codex.log");
    let fake_codex = write_fake_codex_binary(temp.path(), &log_path);
    let coord = build_coordinator(&temp, fake_codex);

    let project = coord.register_project("ReconcileDemo", &repo_dir).unwrap();
    let session = coord
        .create_session(CreateSessionRequest {
            project_id: project.id,
            agent_kind: AgentKind::Codex,
            session_mode: SessionMode::Cli,
            title: "Crashed Session".into(),
            prompt: None,
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            origin: SessionOrigin::Desktop,
            client_request_id: None,
            device_id: None,
            binary_override: None,
        })
        .await
        .unwrap();

    coord
        .db()
        .insert_approval(&ApprovalRecord {
            id: "appr-orphan".into(),
            session_id: session.id.clone(),
            turn_id: None,
            rpc_request_id: "rpc-orphan".into(),
            kind: ApprovalKind::Command,
            summary: "pending before crash".into(),
            detail_json: "{}".into(),
            mobile_eligible: true,
            state: ApprovalState::Pending,
            decided_by: None,
            decided_at: None,
            created_at: chrono::Utc::now().to_rfc3339(),
        })
        .unwrap();

    let stray_wt = temp.path().join("worktrees").join("projXXXX").join("stray999");
    fs::create_dir_all(&stray_wt).unwrap();

    let report = coord.reconcile_on_startup().unwrap();
    assert_eq!(report.orphaned_session_ids, vec![session.id.clone()]);
    assert!(report.orphan_worktrees.contains(&stray_wt));

    let reloaded = coord.db().get_session(&session.id).unwrap().unwrap();
    assert_eq!(reloaded.state, SessionState::Orphaned);
    assert!(coord.db().list_pending_approvals(&session.id).unwrap().is_empty());

    // Verify `session_orphaned` audit event was appended
    let events = coord.db().list_events_after(0, 100).unwrap();
    assert!(events.iter().any(|e| e.session_id == session.id && e.event_type == "session_orphaned"));

    coord.cleanup_session_worktree(&session.id).await.unwrap();
}
