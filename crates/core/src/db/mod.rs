use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};

use crate::error::CoreError;
use crate::model::{
    AgentKind, ApprovalDecision, ApprovalKind, ApprovalRecord, ApprovalState, DeviceRecord,
    EventRecord, IdempotencyRecord, ProjectRecord, SessionMode, SessionOrigin, SessionRecord,
    SessionState,
};

const MIGRATION_0001: &str = include_str!("migrations/0001_init.sql");

#[derive(Clone)]
pub struct StateDb {
    conn: Arc<Mutex<Connection>>,
}

impl StateDb {
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CoreError::Runtime(format!("failed to create db dir: {e}")))?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, CoreError> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, CoreError> {
        conn.execute_batch(MIGRATION_0001)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    // --- Projects ---

    pub fn insert_project(&self, project: &ProjectRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO projects (id, name, root_path, default_branch, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                project.id,
                project.name,
                project.root_path,
                project.default_branch,
                project.created_at
            ],
        )?;
        Ok(())
    }

    pub fn get_project(&self, id: &str) -> Result<Option<ProjectRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let rec = conn
            .query_row(
                "SELECT id, name, root_path, default_branch, created_at FROM projects WHERE id = ?1",
                params![id],
                |row| {
                    Ok(ProjectRecord {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        root_path: row.get(2)?,
                        default_branch: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(rec)
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, root_path, default_branch, created_at FROM projects ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ProjectRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                root_path: row.get(2)?,
                default_branch: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // --- Sessions ---

    pub fn insert_session(&self, s: &SessionRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO sessions (
                id, project_id, agent_kind, title, session_mode, agent_thread_id, rollout_path,
                worktree_path, worktree_branch, base_commit_sha, sandbox_mode, approval_policy,
                state, origin, last_error, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![
                s.id,
                s.project_id,
                s.agent_kind.as_str(),
                s.title,
                s.session_mode.as_str(),
                s.agent_thread_id,
                s.rollout_path,
                s.worktree_path,
                s.worktree_branch,
                s.base_commit_sha,
                s.sandbox_mode,
                s.approval_policy,
                s.state.as_str(),
                s.origin.as_str(),
                s.last_error,
                s.created_at,
                s.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_session(&self, id: &str) -> Result<Option<SessionRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let rec = conn
            .query_row(
                "SELECT id, project_id, agent_kind, title, session_mode, agent_thread_id, rollout_path,
                        worktree_path, worktree_branch, base_commit_sha, sandbox_mode, approval_policy,
                        state, origin, last_error, created_at, updated_at
                 FROM sessions WHERE id = ?1",
                params![id],
                Self::map_session_row,
            )
            .optional()?;
        Ok(rec)
    }

    pub fn list_sessions(&self) -> Result<Vec<SessionRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, project_id, agent_kind, title, session_mode, agent_thread_id, rollout_path,
                    worktree_path, worktree_branch, base_commit_sha, sandbox_mode, approval_policy,
                    state, origin, last_error, created_at, updated_at
             FROM sessions ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], Self::map_session_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        out.sort_by_key(|s| s.state.overview_priority());
        Ok(out)
    }

    pub fn update_session_state(
        &self,
        session_id: &str,
        next: SessionState,
        last_error: Option<&str>,
    ) -> Result<SessionRecord, CoreError> {
        let conn = self.conn.lock().unwrap();
        let current_str: Option<String> = conn
            .query_row(
                "SELECT state FROM sessions WHERE id = ?1",
                params![session_id],
                |r| r.get(0),
            )
            .optional()?;
        let current_str = current_str
            .ok_or_else(|| CoreError::NotFound(format!("session {session_id}")))?;
        let current = SessionState::parse(&current_str)
            .ok_or_else(|| CoreError::Runtime(format!("unknown session state: {current_str}")))?;
        current.validate_transition(next)?;

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE sessions SET state = ?1, last_error = COALESCE(?2, last_error), updated_at = ?3 WHERE id = ?4",
            params![next.as_str(), last_error, now, session_id],
        )?;

        let updated = conn.query_row(
            "SELECT id, project_id, agent_kind, title, session_mode, agent_thread_id, rollout_path,
                    worktree_path, worktree_branch, base_commit_sha, sandbox_mode, approval_policy,
                    state, origin, last_error, created_at, updated_at
             FROM sessions WHERE id = ?1",
            params![session_id],
            Self::map_session_row,
        )?;
        Ok(updated)
    }

    pub fn set_session_thread_info(
        &self,
        session_id: &str,
        thread_id: Option<&str>,
        rollout_path: Option<&str>,
    ) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE sessions
             SET agent_thread_id = COALESCE(?1, agent_thread_id),
                 rollout_path = COALESCE(?2, rollout_path),
                 updated_at = ?3
             WHERE id = ?4",
            params![thread_id, rollout_path, now, session_id],
        )?;
        Ok(())
    }

    /// Marks any session left in Starting/Running/WaitingApproval as Orphaned and expires pending approvals.
    /// Returns the IDs of sessions marked orphaned.
    pub fn reconcile_startup_orphans(&self) -> Result<Vec<String>, CoreError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut orphaned_ids = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id FROM sessions WHERE state IN ('starting', 'running', 'waiting_approval')",
            )?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            for id in rows {
                orphaned_ids.push(id?);
            }
        }
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "UPDATE sessions SET state = 'orphaned', updated_at = ?1
             WHERE state IN ('starting', 'running', 'waiting_approval')",
            params![now],
        )?;
        tx.execute(
            "UPDATE approvals SET state = 'expired', decided_at = ?1 WHERE state = 'pending'",
            params![now],
        )?;
        tx.commit()?;
        Ok(orphaned_ids)
    }

    fn map_session_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRecord> {
        let agent_str: String = row.get(2)?;
        let mode_str: String = row.get(4)?;
        let state_str: String = row.get(12)?;
        let origin_str: String = row.get(13)?;
        Ok(SessionRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            agent_kind: AgentKind::parse(&agent_str).unwrap_or(AgentKind::Codex),
            title: row.get(3)?,
            session_mode: SessionMode::parse(&mode_str).unwrap_or(SessionMode::Chat),
            agent_thread_id: row.get(5)?,
            rollout_path: row.get(6)?,
            worktree_path: row.get(7)?,
            worktree_branch: row.get(8)?,
            base_commit_sha: row.get(9)?,
            sandbox_mode: row.get(10)?,
            approval_policy: row.get(11)?,
            state: SessionState::parse(&state_str).unwrap_or(SessionState::Failed),
            origin: SessionOrigin::parse(&origin_str).unwrap_or(SessionOrigin::Desktop),
            last_error: row.get(14)?,
            created_at: row.get(15)?,
            updated_at: row.get(16)?,
        })
    }

    // --- Events ---

    pub fn append_event(
        &self,
        session_id: &str,
        turn_id: Option<&str>,
        event_type: &str,
        payload_json: &str,
    ) -> Result<EventRecord, CoreError> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO events (session_id, turn_id, event_type, payload_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![session_id, turn_id, event_type, payload_json, now],
        )?;
        let seq = conn.last_insert_rowid();
        Ok(EventRecord {
            seq,
            session_id: session_id.to_string(),
            turn_id: turn_id.map(str::to_string),
            event_type: event_type.to_string(),
            payload_json: payload_json.to_string(),
            created_at: now,
        })
    }

    pub fn list_events_after(&self, after_seq: i64, limit: i64) -> Result<Vec<EventRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT seq, session_id, turn_id, event_type, payload_json, created_at
             FROM events WHERE seq > ?1 ORDER BY seq ASC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![after_seq, limit], |row| {
            Ok(EventRecord {
                seq: row.get(0)?,
                session_id: row.get(1)?,
                turn_id: row.get(2)?,
                event_type: row.get(3)?,
                payload_json: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_session_events_after(
        &self,
        session_id: &str,
        after_seq: i64,
        limit: i64,
    ) -> Result<Vec<EventRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT seq, session_id, turn_id, event_type, payload_json, created_at
             FROM events WHERE session_id = ?1 AND seq > ?2 ORDER BY seq ASC LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![session_id, after_seq, limit], |row| {
            Ok(EventRecord {
                seq: row.get(0)?,
                session_id: row.get(1)?,
                turn_id: row.get(2)?,
                event_type: row.get(3)?,
                payload_json: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn latest_seq(&self) -> Result<i64, CoreError> {
        let conn = self.conn.lock().unwrap();
        let seq: i64 = conn.query_row("SELECT COALESCE(MAX(seq), 0) FROM events", [], |r| r.get(0))?;
        Ok(seq)
    }

    // --- Approvals (CAS) ---

    pub fn insert_approval(&self, a: &ApprovalRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO approvals (
                id, session_id, turn_id, rpc_request_id, kind, summary, detail_json,
                mobile_eligible, state, decided_by, decided_at, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                a.id,
                a.session_id,
                a.turn_id,
                a.rpc_request_id,
                a.kind.as_str(),
                a.summary,
                a.detail_json,
                if a.mobile_eligible { 1 } else { 0 },
                a.state.as_str(),
                a.decided_by,
                a.decided_at,
                a.created_at,
            ],
        )?;
        Ok(())
    }

    /// Atomic CAS transition from `pending` to `approved` or `denied`.
    /// Returns `Err(CoreError::ApprovalAlreadyResolved)` if already decided or expired.
    pub fn decide_approval_cas(
        &self,
        session_id: &str,
        approval_id: &str,
        decision: ApprovalDecision,
        decided_by: &str,
    ) -> Result<ApprovalRecord, CoreError> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        let affected = conn.execute(
            "UPDATE approvals
             SET state = ?1, decided_by = ?2, decided_at = ?3
             WHERE id = ?4 AND session_id = ?5 AND state = 'pending'",
            params![
                decision.target_state().as_str(),
                decided_by,
                now,
                approval_id,
                session_id,
            ],
        )?;
        if affected == 0 {
            return Err(CoreError::ApprovalAlreadyResolved(approval_id.to_string()));
        }
        let rec = conn.query_row(
            "SELECT id, session_id, turn_id, rpc_request_id, kind, summary, detail_json,
                    mobile_eligible, state, decided_by, decided_at, created_at
             FROM approvals WHERE id = ?1",
            params![approval_id],
            Self::map_approval_row,
        )?;
        Ok(rec)
    }

    pub fn list_pending_approvals(&self, session_id: &str) -> Result<Vec<ApprovalRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, session_id, turn_id, rpc_request_id, kind, summary, detail_json,
                    mobile_eligible, state, decided_by, decided_at, created_at
             FROM approvals WHERE session_id = ?1 AND state = 'pending' ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![session_id], Self::map_approval_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    fn map_approval_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ApprovalRecord> {
        let kind_str: String = row.get(4)?;
        let mobile_int: i64 = row.get(7)?;
        let state_str: String = row.get(8)?;
        Ok(ApprovalRecord {
            id: row.get(0)?,
            session_id: row.get(1)?,
            turn_id: row.get(2)?,
            rpc_request_id: row.get(3)?,
            kind: ApprovalKind::parse(&kind_str).unwrap_or(ApprovalKind::Command),
            summary: row.get(5)?,
            detail_json: row.get(6)?,
            mobile_eligible: mobile_int != 0,
            state: ApprovalState::parse(&state_str).unwrap_or(ApprovalState::Expired),
            decided_by: row.get(9)?,
            decided_at: row.get(10)?,
            created_at: row.get(11)?,
        })
    }

    // --- Devices & Project Grants ---

    pub fn insert_device(&self, d: &DeviceRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO devices (id, name, token_hash, tailscale_user, created_at, last_seen_at, revoked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                d.id,
                d.name,
                d.token_hash,
                d.tailscale_user,
                d.created_at,
                d.last_seen_at,
                d.revoked_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_active_device_by_token_hash(&self, token_hash: &str) -> Result<Option<DeviceRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let rec = conn
            .query_row(
                "SELECT id, name, token_hash, tailscale_user, created_at, last_seen_at, revoked_at
                 FROM devices WHERE token_hash = ?1 AND revoked_at IS NULL",
                params![token_hash],
                |row| {
                    Ok(DeviceRecord {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        token_hash: row.get(2)?,
                        tailscale_user: row.get(3)?,
                        created_at: row.get(4)?,
                        last_seen_at: row.get(5)?,
                        revoked_at: row.get(6)?,
                    })
                },
            )
            .optional()?;
        Ok(rec)
    }

    pub fn revoke_device(&self, device_id: &str) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE devices SET revoked_at = ?1 WHERE id = ?2 AND revoked_at IS NULL",
            params![now, device_id],
        )?;
        Ok(())
    }

    pub fn grant_project(&self, device_id: &str, project_id: &str) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO device_project_grants (device_id, project_id, granted_at)
             VALUES (?1, ?2, ?3)",
            params![device_id, project_id, now],
        )?;
        Ok(())
    }

    pub fn revoke_project_grant(&self, device_id: &str, project_id: &str) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM device_project_grants WHERE device_id = ?1 AND project_id = ?2",
            params![device_id, project_id],
        )?;
        Ok(())
    }

    pub fn is_project_granted(&self, device_id: &str, project_id: &str) -> Result<bool, CoreError> {
        let conn = self.conn.lock().unwrap();
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM device_project_grants g
             JOIN devices d ON d.id = g.device_id
             WHERE g.device_id = ?1 AND g.project_id = ?2 AND d.revoked_at IS NULL",
            params![device_id, project_id],
            |r| r.get(0),
        )?;
        Ok(exists > 0)
    }

    // --- Idempotency Keys ---

    pub fn get_idempotency(&self, client_request_id: &str) -> Result<Option<IdempotencyRecord>, CoreError> {
        let conn = self.conn.lock().unwrap();
        let rec = conn
            .query_row(
                "SELECT client_request_id, device_id, action_type, resource_id, response_json, created_at
                 FROM idempotency_keys WHERE client_request_id = ?1",
                params![client_request_id],
                |row| {
                    Ok(IdempotencyRecord {
                        client_request_id: row.get(0)?,
                        device_id: row.get(1)?,
                        action_type: row.get(2)?,
                        resource_id: row.get(3)?,
                        response_json: row.get(4)?,
                        created_at: row.get(5)?,
                    })
                },
            )
            .optional()?;
        Ok(rec)
    }

    pub fn put_idempotency(&self, rec: &IdempotencyRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO idempotency_keys (
                client_request_id, device_id, action_type, resource_id, response_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                rec.client_request_id,
                rec.device_id,
                rec.action_type,
                rec.resource_id,
                rec.response_json,
                rec.created_at,
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed_project_and_session(db: &StateDb, state: SessionState) -> (ProjectRecord, SessionRecord) {
        let now = Utc::now().to_rfc3339();
        let project = ProjectRecord {
            id: "proj-1".into(),
            name: "sample-a".into(),
            root_path: "/tmp/sample-a".into(),
            default_branch: "main".into(),
            created_at: now.clone(),
        };
        db.insert_project(&project).unwrap();

        let session = SessionRecord {
            id: "sess-1".into(),
            project_id: project.id.clone(),
            agent_kind: AgentKind::Codex,
            title: "Fix bug".into(),
            session_mode: SessionMode::Chat,
            agent_thread_id: Some("thr-1".into()),
            rollout_path: None,
            worktree_path: "/tmp/wt/sess-1".into(),
            worktree_branch: "onerust/sess-1".into(),
            base_commit_sha: "deadbeef".into(),
            sandbox_mode: "workspace-write".into(),
            approval_policy: "on-request".into(),
            state,
            origin: SessionOrigin::Desktop,
            last_error: None,
            created_at: now.clone(),
            updated_at: now,
        };
        db.insert_session(&session).unwrap();
        (project, session)
    }

    #[test]
    fn approval_cas_allows_only_first_decision() {
        let db = StateDb::open_in_memory().unwrap();
        let (_p, s) = seed_project_and_session(&db, SessionState::WaitingApproval);
        let approval = ApprovalRecord {
            id: "appr-1".into(),
            session_id: s.id.clone(),
            turn_id: Some("turn-1".into()),
            rpc_request_id: "42".into(),
            kind: ApprovalKind::Command,
            summary: "cargo test".into(),
            detail_json: r#"{"command":"cargo test","cwd":"/tmp/wt/sess-1"}"#.into(),
            mobile_eligible: true,
            state: ApprovalState::Pending,
            decided_by: None,
            decided_at: None,
            created_at: Utc::now().to_rfc3339(),
        };
        db.insert_approval(&approval).unwrap();

        let first = db
            .decide_approval_cas(&s.id, &approval.id, ApprovalDecision::AllowOnce, "desktop")
            .unwrap();
        assert_eq!(first.state, ApprovalState::Approved);
        assert_eq!(first.decided_by.as_deref(), Some("desktop"));

        let second = db.decide_approval_cas(&s.id, &approval.id, ApprovalDecision::Deny, "device:dev-1");
        assert!(matches!(second, Err(CoreError::ApprovalAlreadyResolved(_))));
    }

    #[test]
    fn startup_reconcile_marks_running_sessions_orphaned_and_expires_approvals() {
        let db = StateDb::open_in_memory().unwrap();
        let (_p, s) = seed_project_and_session(&db, SessionState::Running);
        let approval = ApprovalRecord {
            id: "appr-2".into(),
            session_id: s.id.clone(),
            turn_id: None,
            rpc_request_id: "99".into(),
            kind: ApprovalKind::Patch,
            summary: "edit main.rs".into(),
            detail_json: "{}".into(),
            mobile_eligible: false,
            state: ApprovalState::Pending,
            decided_by: None,
            decided_at: None,
            created_at: Utc::now().to_rfc3339(),
        };
        db.insert_approval(&approval).unwrap();

        let orphaned = db.reconcile_startup_orphans().unwrap();
        assert_eq!(orphaned, vec!["sess-1".to_string()]);
        assert_eq!(db.get_session(&s.id).unwrap().unwrap().state, SessionState::Orphaned);
        assert!(db.list_pending_approvals(&s.id).unwrap().is_empty());
    }

    #[test]
    fn device_revocation_blocks_project_grants() {
        let db = StateDb::open_in_memory().unwrap();
        let (p, _s) = seed_project_and_session(&db, SessionState::Completed);
        let dev = DeviceRecord {
            id: "dev-1".into(),
            name: "iPhone".into(),
            token_hash: "hash-abc".into(),
            tailscale_user: Some("leo@example.com".into()),
            created_at: Utc::now().to_rfc3339(),
            last_seen_at: None,
            revoked_at: None,
        };
        db.insert_device(&dev).unwrap();
        db.grant_project(&dev.id, &p.id).unwrap();
        assert!(db.is_project_granted(&dev.id, &p.id).unwrap());

        db.revoke_device(&dev.id).unwrap();
        assert!(db.get_active_device_by_token_hash("hash-abc").unwrap().is_none());
        assert!(!db.is_project_granted(&dev.id, &p.id).unwrap());
    }

    #[test]
    fn idempotency_key_returns_cached_response() {
        let db = StateDb::open_in_memory().unwrap();
        let rec = IdempotencyRecord {
            client_request_id: "req-uuid-1".into(),
            device_id: "dev-1".into(),
            action_type: "create_session".into(),
            resource_id: "sess-1".into(),
            response_json: r#"{"id":"sess-1"}"#.into(),
            created_at: Utc::now().to_rfc3339(),
        };
        db.put_idempotency(&rec).unwrap();
        let fetched = db.get_idempotency("req-uuid-1").unwrap().unwrap();
        assert_eq!(fetched.resource_id, "sess-1");
    }
}
