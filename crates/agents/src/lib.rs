pub mod drivers;
pub mod error;
pub mod events;
pub mod registry;
pub mod traits;

pub use error::AgentError;
pub use events::{
    AgentApprovalDecision, AgentApprovalKind, ApprovalRequestPayload, NormalizedAgentEvent,
};
pub use registry::AgentRegistry;
pub use traits::{
    AgentCapabilities, AgentDriver, AgentDriverKind, AgentProbeResult, ChatSessionHandle,
    CliLaunchSpec, PrepareCliRequest, SpawnChatRequest,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivers::codex::app_server::parse_approval_request;
    use crate::drivers::codex::rollout::{RolloutRecord, RolloutTailer};
    use serde_json::json;
    use std::fs;
    use std::io::Write;
    use std::time::Duration;
    use tempfile::TempDir;

    #[test]
    fn approval_payload_validation_rejects_incomplete_scope_for_mobile() {
        let complete = parse_approval_request(
            "42",
            "item/commandExecution/requestApproval",
            &json!({"command": "cargo test", "cwd": "/repo/wt"}),
            Some("turn-1".into()),
        )
        .unwrap();
        assert!(complete.mobile_eligible);
        assert_eq!(complete.summary, "cargo test");

        let incomplete = parse_approval_request(
            "43",
            "item/commandExecution/requestApproval",
            &json!({"command": "rm -rf /"}),
            Some("turn-1".into()),
        )
        .unwrap();
        assert!(!incomplete.mobile_eligible);
    }

    #[test]
    fn rollout_tailer_reads_incrementally_by_byte_offset() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("rollout.jsonl");
        let mut f = fs::File::create(&path).unwrap();
        writeln!(
            f,
            r#"{{"type":"session_meta","payload":{{"id":"thr_abc","cwd":"/wt","cli_version":"0.167.0"}}}}"#
        )
        .unwrap();
        f.flush().unwrap();

        let mut tailer = RolloutTailer::new(&path);
        let first = tailer.poll_new().unwrap();
        assert_eq!(first.len(), 1);
        assert!(matches!(
            &first[0],
            RolloutRecord::SessionMeta { thread_id, .. } if thread_id == "thr_abc"
        ));

        // Second poll with no new data yields empty
        assert!(tailer.poll_new().unwrap().is_empty());

        // Append a turn event
        writeln!(f, r#"{{"type":"turn_completed","status":"completed"}}"#).unwrap();
        f.flush().unwrap();

        let second = tailer.poll_new().unwrap();
        assert_eq!(second.len(), 1);
        assert!(matches!(
            &second[0],
            RolloutRecord::TurnEvent { event_type, .. } if event_type == "turn_completed"
        ));
    }

    #[tokio::test]
    async fn codex_app_server_fake_roundtrip_handles_streaming_and_approvals() {
        let tmp = TempDir::new().unwrap();
        let fake_bin = tmp.path().join("fake-codex.sh");
        fs::write(
            &fake_bin,
            r#"#!/usr/bin/env python3
import sys, json

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    mid = msg.get("id")
    method = msg.get("method")
    if method == "initialize":
        print(json.dumps({"id": mid, "result": {"serverInfo": {"name": "fake-codex"}}}), flush=True)
    elif method == "thread/start":
        print(json.dumps({"id": mid, "result": {"thread": {"id": "thr_fake_001"}}}), flush=True)
    elif method == "turn/start":
        print(json.dumps({"id": mid, "result": {"turn": {"id": "turn_001"}}}), flush=True)
        print(json.dumps({"method": "turn/started", "params": {"turn": {"id": "turn_001"}}}), flush=True)
        print(json.dumps({"method": "item/agentMessage/delta", "params": {"itemId": "i1", "delta": "Running tests..."}}), flush=True)
        # Server-initiated approval request
        print(json.dumps({
            "id": 77,
            "method": "item/commandExecution/requestApproval",
            "params": {"command": "cargo test", "cwd": "/tmp/wt"}
        }), flush=True)
    elif mid == 77 and "result" in msg:
        decision = msg["result"].get("decision")
        print(json.dumps({"method": "item/agentMessage/delta", "params": {"itemId": "i2", "delta": f"Decision:{decision}"}}), flush=True)
        print(json.dumps({"method": "turn/completed", "params": {"turn": {"id": "turn_001", "status": "completed"}}}), flush=True)
"#,
        )
        .unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&fake_bin, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let reg = AgentRegistry::with_defaults();
        let driver = reg.get(AgentDriverKind::Codex).unwrap();
        let handle = driver
            .spawn_chat(SpawnChatRequest {
                cwd: tmp.path().to_path_buf(),
                sandbox_mode: "workspace-write".into(),
                approval_policy: "on-request".into(),
                resume_thread_id: None,
                binary_override: Some(fake_bin),
            })
            .await
            .unwrap();

        assert_eq!(handle.thread_id(), "thr_fake_001");
        let mut rx = handle.subscribe_events();
        let turn_id = handle.start_turn("Run cargo test".into()).await.unwrap();
        assert_eq!(turn_id, "turn_001");

        let mut saw_approval = false;
        let mut saw_completed = false;
        let mut collected = String::new();

        for _ in 0..10 {
            let ev = tokio::time::timeout(Duration::from_secs(3), rx.recv())
                .await
                .unwrap()
                .unwrap();
            match ev {
                NormalizedAgentEvent::MessageDelta { delta, .. } => collected.push_str(&delta),
                NormalizedAgentEvent::ApprovalRequested(req) => {
                    assert!(req.mobile_eligible);
                    assert_eq!(req.rpc_request_id, "77");
                    saw_approval = true;
                    handle
                        .respond_approval(&req.rpc_request_id, AgentApprovalDecision::AllowOnce)
                        .await
                        .unwrap();
                }
                NormalizedAgentEvent::TurnCompleted { status, .. } => {
                    assert_eq!(status, "completed");
                    saw_completed = true;
                    break;
                }
                _ => {}
            }
        }

        assert!(saw_approval);
        assert!(saw_completed);
        assert!(collected.contains("Decision:accept"));
        handle.shutdown().await.unwrap();
    }
}
