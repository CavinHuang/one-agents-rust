use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentApprovalKind {
    Command,
    Patch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentApprovalDecision {
    AllowOnce,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequestPayload {
    pub rpc_request_id: String,
    pub turn_id: Option<String>,
    pub kind: AgentApprovalKind,
    pub summary: String,
    pub detail: Value,
    /// False when required verifiable scope fields (command+cwd or file paths+diff) are missing.
    pub mobile_eligible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NormalizedAgentEvent {
    ThreadStarted {
        thread_id: String,
    },
    TurnStarted {
        turn_id: String,
    },
    MessageDelta {
        turn_id: Option<String>,
        item_id: Option<String>,
        delta: String,
    },
    ItemCompleted {
        turn_id: Option<String>,
        item_id: Option<String>,
        item_type: String,
        payload: Value,
    },
    ApprovalRequested(ApprovalRequestPayload),
    TurnCompleted {
        turn_id: Option<String>,
        status: String,
    },
    Error {
        message: String,
    },
    ProcessExited {
        code: Option<i32>,
    },
}
