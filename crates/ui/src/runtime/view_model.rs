use std::collections::HashMap;

use one_core::coordinator::StartupReconcileReport;
use one_core::model::{
    ApprovalRecord, EventRecord, ProjectRecord, SessionMode, SessionRecord, SessionState,
};
use serde_json::Value;

/// Read-only view-model snapshot consumed by GPUI views during render passes.
#[derive(Debug, Clone)]
pub struct LiveSnapshot {
    pub projects: Vec<ProjectRecord>,
    pub sessions: Vec<SessionRecord>,
    pub pending_approvals: HashMap<String, Vec<ApprovalRecord>>,
    pub reconcile_report: StartupReconcileReport,
}

#[derive(Debug, Clone)]
pub struct LiveSessionSummary {
    pub running_count: usize,
    pub waiting_approval_count: usize,
    pub waiting_reply_count: usize,
    pub orphaned_count: usize,
}

#[derive(Debug, Clone)]
pub struct ChatTimelineItem {
    pub seq: i64,
    pub role: String,
    pub title: String,
    pub body: String,
}

impl LiveSnapshot {
    pub fn from_records(
        projects: Vec<ProjectRecord>,
        sessions: Vec<SessionRecord>,
        pending_approvals: HashMap<String, Vec<ApprovalRecord>>,
        reconcile_report: StartupReconcileReport,
    ) -> Self {
        Self {
            projects,
            sessions,
            pending_approvals,
            reconcile_report,
        }
    }

    pub fn summary(&self) -> LiveSessionSummary {
        let mut s = LiveSessionSummary {
            running_count: 0,
            waiting_approval_count: 0,
            waiting_reply_count: 0,
            orphaned_count: 0,
        };
        for sess in &self.sessions {
            match sess.state {
                SessionState::Starting | SessionState::Running => s.running_count += 1,
                SessionState::WaitingApproval => s.waiting_approval_count += 1,
                SessionState::WaitingReply => s.waiting_reply_count += 1,
                SessionState::Orphaned => s.orphaned_count += 1,
                _ => {}
            }
        }
        s
    }

    pub fn sessions_for_project(&self, project_id: &str) -> Vec<&SessionRecord> {
        self.sessions
            .iter()
            .filter(|s| s.project_id == project_id && s.state != SessionState::Archived)
            .collect()
    }

    pub fn pending_count_for(&self, session_id: &str) -> usize {
        self.pending_approvals
            .get(session_id)
            .map(Vec::len)
            .unwrap_or(0)
    }
}

/// Folds sequential `EventRecord`s (including streaming `message_delta` chunks)
/// into display-ready `ChatTimelineItem`s for the Chat workspace pane.
pub fn fold_chat_timeline(events: &[EventRecord]) -> Vec<ChatTimelineItem> {
    let mut items: Vec<ChatTimelineItem> = Vec::new();
    let mut active_stream_key: Option<(Option<String>, Option<String>)> = None;

    for ev in events {
        let payload: Value = serde_json::from_str(&ev.payload_json).unwrap_or(Value::Null);
        match ev.event_type.as_str() {
            "message_delta" => {
                let item_id = payload
                    .get("item_id")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let delta = payload
                    .get("delta")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let key = (ev.turn_id.clone(), item_id);
                if active_stream_key.as_ref() == Some(&key) {
                    if let Some(last) = items.last_mut() {
                        last.body.push_str(delta);
                        continue;
                    }
                }
                active_stream_key = Some(key);
                items.push(ChatTimelineItem {
                    seq: ev.seq,
                    role: "assistant".to_string(),
                    title: "Codex".to_string(),
                    body: delta.to_string(),
                });
            }
            "turn_started" => {
                active_stream_key = None;
                let tid = payload
                    .get("turn_id")
                    .and_then(Value::as_str)
                    .unwrap_or("turn");
                items.push(ChatTimelineItem {
                    seq: ev.seq,
                    role: "system".to_string(),
                    title: format!("回合开始 ({tid})"),
                    body: String::new(),
                });
            }
            "turn_completed" => {
                active_stream_key = None;
                let status = payload
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("completed");
                items.push(ChatTimelineItem {
                    seq: ev.seq,
                    role: "system".to_string(),
                    title: format!("回合结束 · {status}"),
                    body: String::new(),
                });
            }
            "approval_requested" => {
                active_stream_key = None;
                let summary = payload
                    .get("summary")
                    .and_then(Value::as_str)
                    .unwrap_or("请求审批");
                items.push(ChatTimelineItem {
                    seq: ev.seq,
                    role: "approval".to_string(),
                    title: "审批请求".to_string(),
                    body: summary.to_string(),
                });
            }
            "approval_resolved" => {
                active_stream_key = None;
                let state = payload
                    .get("state")
                    .and_then(Value::as_str)
                    .unwrap_or("resolved");
                let by = payload
                    .get("decided_by")
                    .and_then(Value::as_str)
                    .unwrap_or("desktop");
                items.push(ChatTimelineItem {
                    seq: ev.seq,
                    role: "system".to_string(),
                    title: format!("审批已处理：{state}（{by}）"),
                    body: String::new(),
                });
            }
            "agent_error" => {
                active_stream_key = None;
                let msg = payload
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("未知错误");
                items.push(ChatTimelineItem {
                    seq: ev.seq,
                    role: "error".to_string(),
                    title: "运行时错误".to_string(),
                    body: msg.to_string(),
                });
            }
            "session_orphaned" => {
                active_stream_key = None;
                items.push(ChatTimelineItem {
                    seq: ev.seq,
                    role: "warning".to_string(),
                    title: "会话因应用重启已中断（Orphaned）".to_string(),
                    body: "点击上方“恢复会话”按原模式冷恢复上下文。".to_string(),
                });
            }
            "session_resumed" => {
                active_stream_key = None;
                items.push(ChatTimelineItem {
                    seq: ev.seq,
                    role: "system".to_string(),
                    title: "会话已冷恢复".to_string(),
                    body: String::new(),
                });
            }
            _ => {}
        }
    }

    items
}

pub fn session_mode_badge(mode: SessionMode) -> &'static str {
    match mode {
        SessionMode::Chat => "Chat",
        SessionMode::Cli => "CLI",
    }
}

pub fn session_state_label(state: SessionState) -> &'static str {
    match state {
        SessionState::Starting => "启动中",
        SessionState::Running => "运行中",
        SessionState::WaitingApproval => "待审批",
        SessionState::WaitingReply => "待回复",
        SessionState::Completed => "已完成",
        SessionState::Failed => "失败",
        SessionState::Cancelled => "已中断",
        SessionState::Orphaned => "待恢复",
        SessionState::Archived => "已归档",
    }
}
