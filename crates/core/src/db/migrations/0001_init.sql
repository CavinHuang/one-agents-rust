PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS projects (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    root_path       TEXT NOT NULL UNIQUE,
    default_branch  TEXT NOT NULL,
    created_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id               TEXT PRIMARY KEY,
    project_id       TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    agent_kind       TEXT NOT NULL,
    title            TEXT NOT NULL,
    session_mode     TEXT NOT NULL CHECK (session_mode IN ('chat', 'cli')),
    agent_thread_id  TEXT,
    rollout_path     TEXT,
    worktree_path    TEXT NOT NULL,
    worktree_branch  TEXT NOT NULL,
    base_commit_sha  TEXT NOT NULL,
    sandbox_mode     TEXT NOT NULL,
    approval_policy  TEXT NOT NULL,
    state            TEXT NOT NULL,
    origin           TEXT NOT NULL CHECK (origin IN ('desktop', 'mobile')),
    last_error       TEXT,
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sessions_project_state ON sessions(project_id, state);

CREATE TABLE IF NOT EXISTS events (
    seq          INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id   TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id      TEXT,
    event_type   TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    created_at   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_events_session_seq ON events(session_id, seq);

CREATE TABLE IF NOT EXISTS approvals (
    id              TEXT PRIMARY KEY,
    session_id      TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id         TEXT,
    rpc_request_id  TEXT NOT NULL,
    kind            TEXT NOT NULL CHECK (kind IN ('command', 'patch')),
    summary         TEXT NOT NULL,
    detail_json     TEXT NOT NULL,
    mobile_eligible INTEGER NOT NULL CHECK (mobile_eligible IN (0, 1)),
    state           TEXT NOT NULL CHECK (state IN ('pending', 'approved', 'denied', 'expired')),
    decided_by      TEXT,
    decided_at      TEXT,
    created_at      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_approvals_session_state ON approvals(session_id, state);

CREATE TABLE IF NOT EXISTS devices (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    token_hash      TEXT NOT NULL UNIQUE,
    tailscale_user  TEXT,
    created_at      TEXT NOT NULL,
    last_seen_at    TEXT,
    revoked_at      TEXT
);

CREATE TABLE IF NOT EXISTS device_project_grants (
    device_id   TEXT NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    project_id  TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    granted_at  TEXT NOT NULL,
    PRIMARY KEY (device_id, project_id)
);

CREATE TABLE IF NOT EXISTS idempotency_keys (
    client_request_id TEXT PRIMARY KEY,
    device_id         TEXT NOT NULL,
    action_type       TEXT NOT NULL,
    resource_id       TEXT NOT NULL,
    response_json     TEXT NOT NULL,
    created_at        TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_idempotency_created_at ON idempotency_keys(created_at);
