use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, broadcast, mpsc, oneshot};

use crate::error::AgentError;
use crate::events::{
    AgentApprovalDecision, AgentApprovalKind, ApprovalRequestPayload, NormalizedAgentEvent,
};
use crate::traits::{ChatSessionHandle, SpawnChatRequest};

type PendingMap = Arc<Mutex<HashMap<String, oneshot::Sender<Result<Value, AgentError>>>>>;

pub struct CodexAppServerHandle {
    thread_id: String,
    active_turn_id: Arc<Mutex<Option<String>>>,
    next_id: Arc<AtomicU64>,
    outbound_tx: mpsc::UnboundedSender<String>,
    pending: PendingMap,
    events_tx: broadcast::Sender<NormalizedAgentEvent>,
    child: Arc<Mutex<Child>>,
}

impl CodexAppServerHandle {
    pub async fn spawn(req: SpawnChatRequest) -> Result<Self, AgentError> {
        let bin = req
            .binary_override
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "codex".to_string());

        let mut cmd = Command::new(&bin);
        cmd.arg("app-server")
            .current_dir(&req.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| AgentError::SpawnFailed(format!("failed to spawn `{bin} app-server`: {e}")))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| AgentError::SpawnFailed("missing child stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AgentError::SpawnFailed("missing child stdout".into()))?;

        let (outbound_tx, mut outbound_rx) = mpsc::unbounded_channel::<String>();
        let (events_tx, _) = broadcast::channel::<NormalizedAgentEvent>(512);
        let pending: PendingMap = Arc::new(Mutex::new(HashMap::new()));
        let active_turn_id: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

        // Writer task
        tokio::spawn(async move {
            let mut stdin = stdin;
            while let Some(line) = outbound_rx.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
                if stdin.write_all(b"\n").await.is_err() {
                    break;
                }
                if stdin.flush().await.is_err() {
                    break;
                }
            }
        });

        // Reader task
        let pending_reader = Arc::clone(&pending);
        let events_reader = events_tx.clone();
        let active_turn_reader = Arc::clone(&active_turn_id);
        let outbound_reader = outbound_tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };

                let has_id = msg.get("id").is_some() && !msg.get("id").unwrap().is_null();
                let method = msg.get("method").and_then(Value::as_str);

                match (has_id, method) {
                    // 1. Response to client-initiated RPC request
                    (true, None) => {
                        let id_key = value_id_to_string(msg.get("id").unwrap());
                        if let Some(tx) = pending_reader.lock().await.remove(&id_key) {
                            if let Some(err) = msg.get("error") {
                                let _ = tx.send(Err(AgentError::Protocol(err.to_string())));
                            } else {
                                let _ = tx.send(Ok(msg.get("result").cloned().unwrap_or(Value::Null)));
                            }
                        }
                    }
                    // 2. Server-initiated bidirectional request (approvals!)
                    (true, Some(m)) => {
                        let id_str = value_id_to_string(msg.get("id").unwrap());
                        let params = msg.get("params").cloned().unwrap_or(Value::Null);
                        let current_turn = active_turn_reader.lock().await.clone();
                        if let Some(approval) = parse_approval_request(&id_str, m, &params, current_turn) {
                            let _ = events_reader.send(NormalizedAgentEvent::ApprovalRequested(approval));
                        } else {
                            let err_resp = json!({
                                "id": msg.get("id").cloned().unwrap_or(Value::Null),
                                "error": {
                                    "code": -32601,
                                    "message": format!("method not supported by OneRust: {m}")
                                }
                            });
                            if let Ok(encoded) = serde_json::to_string(&err_resp) {
                                let _ = outbound_reader.send(encoded);
                            }
                        }
                    }
                    // 3. Server notification
                    (false, Some(m)) => {
                        let params = msg.get("params").cloned().unwrap_or(Value::Null);
                        handle_notification(m, &params, &active_turn_reader, &events_reader).await;
                    }
                    (false, None) => {}
                }
            }
            for (_, tx) in pending_reader.lock().await.drain() {
                let _ = tx.send(Err(AgentError::ChannelClosed));
            }
            let _ = events_reader.send(NormalizedAgentEvent::ProcessExited { code: None });
        });

        let mut handle = Self {
            thread_id: String::new(),
            active_turn_id,
            next_id: Arc::new(AtomicU64::new(1)),
            outbound_tx,
            pending,
            events_tx,
            child: Arc::new(Mutex::new(child)),
        };

        // 1. initialize handshake
        handle
            .call_rpc(
                "initialize",
                json!({
                    "clientInfo": {
                        "name": "onerust",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )
            .await?;

        // 2. thread/start or cold thread/resume with pinned sandbox & approval policy
        let thread_res = if let Some(existing_id) = req.resume_thread_id {
            handle
                .call_rpc(
                    "thread/resume",
                    json!({
                        "threadId": existing_id,
                        "cwd": req.cwd.to_string_lossy(),
                        "sandbox": req.sandbox_mode,
                        "approvalPolicy": req.approval_policy
                    }),
                )
                .await?
        } else {
            handle
                .call_rpc(
                    "thread/start",
                    json!({
                        "cwd": req.cwd.to_string_lossy(),
                        "sandbox": req.sandbox_mode,
                        "approvalPolicy": req.approval_policy
                    }),
                )
                .await?
        };

        let thread_id = thread_res
            .get("thread")
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .or_else(|| thread_res.get("threadId").and_then(Value::as_str))
            .or_else(|| thread_res.get("id").and_then(Value::as_str))
            .ok_or_else(|| {
                AgentError::Protocol(format!("thread/start response missing thread id: {thread_res}"))
            })?
            .to_string();

        handle.thread_id = thread_id.clone();
        let _ = handle
            .events_tx
            .send(NormalizedAgentEvent::ThreadStarted { thread_id });

        Ok(handle)
    }

    async fn call_rpc(&self, method: &str, params: Value) -> Result<Value, AgentError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let id_key = id.to_string();
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id_key.clone(), tx);

        let payload = json!({
            "id": id,
            "method": method,
            "params": params
        });
        let encoded = serde_json::to_string(&payload)?;
        self.outbound_tx
            .send(encoded)
            .map_err(|_| AgentError::ChannelClosed)?;

        match tokio::time::timeout(std::time::Duration::from_secs(30), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(AgentError::ChannelClosed),
            Err(_) => {
                self.pending.lock().await.remove(&id_key);
                Err(AgentError::Protocol(format!("RPC request `{method}` timed out after 30s")))
            }
        }
    }
}

#[async_trait]
impl ChatSessionHandle for CodexAppServerHandle {
    fn thread_id(&self) -> &str {
        &self.thread_id
    }

    async fn start_turn(&self, prompt: String) -> Result<String, AgentError> {
        let res = self
            .call_rpc(
                "turn/start",
                json!({
                    "threadId": self.thread_id,
                    "input": [{ "type": "text", "text": prompt }]
                }),
            )
            .await?;

        let turn_id = res
            .get("turn")
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
            .or_else(|| res.get("turnId").and_then(Value::as_str))
            .or_else(|| res.get("id").and_then(Value::as_str))
            .unwrap_or("turn-unknown")
            .to_string();

        *self.active_turn_id.lock().await = Some(turn_id.clone());
        Ok(turn_id)
    }

    async fn interrupt_turn(&self) -> Result<(), AgentError> {
        let turn_id = self.active_turn_id.lock().await.clone();
        let _ = self
            .call_rpc(
                "turn/interrupt",
                json!({
                    "threadId": self.thread_id,
                    "turnId": turn_id
                }),
            )
            .await?;
        Ok(())
    }

    async fn respond_approval(
        &self,
        rpc_request_id: &str,
        decision: AgentApprovalDecision,
    ) -> Result<(), AgentError> {
        let decision_str = match decision {
            AgentApprovalDecision::AllowOnce => "accept",
            AgentApprovalDecision::Deny => "decline",
        };
        let id_val = rpc_request_id
            .parse::<u64>()
            .map(Value::from)
            .unwrap_or_else(|_| Value::String(rpc_request_id.to_string()));

        let payload = json!({
            "id": id_val,
            "result": {
                "decision": decision_str
            }
        });
        let encoded = serde_json::to_string(&payload)?;
        self.outbound_tx
            .send(encoded)
            .map_err(|_| AgentError::ChannelClosed)?;
        Ok(())
    }

    fn subscribe_events(&self) -> broadcast::Receiver<NormalizedAgentEvent> {
        self.events_tx.subscribe()
    }

    async fn shutdown(&self) -> Result<(), AgentError> {
        let mut child = self.child.lock().await;
        let _ = child.kill().await;
        let _ = child.wait().await;
        Ok(())
    }
}

fn value_id_to_string(v: &Value) -> String {
    match v {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

async fn handle_notification(
    method: &str,
    params: &Value,
    active_turn: &Arc<Mutex<Option<String>>>,
    tx: &broadcast::Sender<NormalizedAgentEvent>,
) {
    match method {
        "turn/started" => {
            if let Some(tid) = params
                .get("turn")
                .and_then(|t| t.get("id"))
                .and_then(Value::as_str)
                .or_else(|| params.get("turnId").and_then(Value::as_str))
            {
                *active_turn.lock().await = Some(tid.to_string());
                let _ = tx.send(NormalizedAgentEvent::TurnStarted {
                    turn_id: tid.to_string(),
                });
            }
        }
        "item/agentMessage/delta" => {
            let delta = params
                .get("delta")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let turn_id = active_turn.lock().await.clone();
            let item_id = params.get("itemId").and_then(Value::as_str).map(str::to_string);
            let _ = tx.send(NormalizedAgentEvent::MessageDelta {
                turn_id,
                item_id,
                delta,
            });
        }
        "item/completed" => {
            let turn_id = active_turn.lock().await.clone();
            let item_id = params
                .get("item")
                .and_then(|i| i.get("id"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let item_type = params
                .get("item")
                .and_then(|i| i.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let _ = tx.send(NormalizedAgentEvent::ItemCompleted {
                turn_id,
                item_id,
                item_type,
                payload: params.clone(),
            });
        }
        "turn/completed" => {
            let turn_id = active_turn.lock().await.take();
            let status = params
                .get("turn")
                .and_then(|t| t.get("status"))
                .and_then(Value::as_str)
                .or_else(|| params.get("status").and_then(Value::as_str))
                .unwrap_or("completed")
                .to_string();
            let _ = tx.send(NormalizedAgentEvent::TurnCompleted { turn_id, status });
        }
        "error" => {
            let message = params
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
                .or_else(|| params.get("message").and_then(Value::as_str))
                .unwrap_or("unknown agent error")
                .to_string();
            let _ = tx.send(NormalizedAgentEvent::Error { message });
        }
        _ => {}
    }
}

/// Validates and parses server-initiated approval requests.
/// Enforces v0.2 safety invariant: missing verifiable scope fields => `mobile_eligible = false`.
pub fn parse_approval_request(
    rpc_request_id: &str,
    method: &str,
    params: &Value,
    turn_id: Option<String>,
) -> Option<ApprovalRequestPayload> {
    match method {
        "item/commandExecution/requestApproval" | "execCommandApproval" => {
            let command = params
                .get("command")
                .and_then(|c| {
                    c.as_str().map(str::to_string).or_else(|| {
                        c.as_array().map(|arr| {
                            arr.iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                    })
                })
                .filter(|s| !s.trim().is_empty());
            let cwd = params
                .get("cwd")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty());

            let mobile_eligible = command.is_some() && cwd.is_some();
            let summary = command
                .clone()
                .unwrap_or_else(|| "<command scope unavailable>".to_string());

            Some(ApprovalRequestPayload {
                rpc_request_id: rpc_request_id.to_string(),
                turn_id,
                kind: AgentApprovalKind::Command,
                summary,
                detail: params.clone(),
                mobile_eligible,
            })
        }
        "item/fileChange/requestApproval" | "applyPatchApproval" => {
            let has_files = params
                .get("files")
                .and_then(Value::as_array)
                .map(|a| !a.is_empty())
                .unwrap_or(false)
                || params
                    .get("fileChanges")
                    .and_then(Value::as_object)
                    .map(|o| !o.is_empty())
                    .unwrap_or(false);
            let has_diff = params
                .get("diff")
                .and_then(Value::as_str)
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
                || params.get("fileChanges").is_some();

            let mobile_eligible = has_files && has_diff;
            let summary = params
                .get("summary")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| "File patch approval".to_string());

            Some(ApprovalRequestPayload {
                rpc_request_id: rpc_request_id.to_string(),
                turn_id,
                kind: AgentApprovalKind::Patch,
                summary,
                detail: params.clone(),
                mobile_eligible,
            })
        }
        _ => None,
    }
}
