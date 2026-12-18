# OneRust M1 工程拆解与实施计划

**阶段：** M1 — 统一 Agent 驱动 + PTY + Worktree 底座

**日期：** 2026 年 12 月 18 日

**上游设计：** `OneRust-v0.2-功能与技术设计.md`

**基线仓库：** [CavinHuang/one-agents-rust](https://github.com/CavinHuang/one-agents-rust)（分支：`feat/m0-app-shell`）

## 1. M1 目标与边界

### 1.1 M1 交付目标

在不改动现有 `crates/ui`（确保 `cargo test -p onerust-ui` 持续通过）的前提下，建成完整的无头后端引擎与持久层，跑通以下端到端能力：

1. 新建 4 个核心无头 crate：`one-core`、`one-agents`、`one-pty`、`one-worktree`。

2. 完整落地 SQLite 持久化、会话状态机、幂等防重表与审批 CAS 单点裁决。

3. 跑通 `one-agents` 统一驱动层与 `drivers/codex` 的两种会话入口：**聊天模式（`chat` / `codex app-server`）** 与 **CLI 模式（`cli` / ConPTY TUI）**。

4. 跑通 Git worktree 并发创建、Diff 计算，以及借助 **Windows Job Object** 的无句柄残留清理。

5. 交付可重复执行的单元测试 + 真实 Git / Codex CLI 集成测试套件。

### 1.2 M1 非目标

* 不改造 `crates/ui`（留给 M2 接真）。

* 不实现 `crates/remote`、Tailscale 网关与手机端网页（留给 M3）。

## 2. Workspace 依赖拓扑与根 `Cargo.toml` 变更

严格保持**无环单向依赖**：

* `one-worktree`：无内部依赖（仅依赖标准库 / `thiserror` / `serde`）。

* `one-pty`：无内部依赖（封装 `portable-pty`、`alacritty_terminal`、`windows-sys`）。

* `one-agents`：无内部依赖（定义 `AgentDriver` Trait 与 `drivers/codex`，通过启动规格描述 `cli` 模式，不直接依赖 `one-pty`）。

* `one-core`：依赖 `one-agents`、`one-pty`、`one-worktree`（负责状态机编排、SQLite 持久化、事件总线与并发裁决）。

* `crates/ui`：M1 阶段保持原依赖不变，M2 再接入 `one-core`。

### 根 `Cargo.toml` 规划片段

```
[workspace]
resolver = "3"
members = [
    "crates/core",
    "crates/agents",
    "crates/pty",
    "crates/worktree",
    "crates/ui",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
publish = false

[workspace.dependencies]
# 保留现有 UI 依赖
gpui-kit = { version = "=0.13.0" }
rust-i18n = "4.2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
similar = "2.7"
regex = "1"
url = "2"

# M1 新增核心运行时与基础设施依赖
tokio = { version = "1", features = ["full"] }
async-trait = "0.1"
rusqlite = { version = "0.32", features = ["bundled"] }
uuid = { version = "1", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
thiserror = "2"
tracing = "0.1"
notify = "7"
portable-pty = "0.9"
alacritty_terminal = "0.25"
dirs = "6"

```

> Windows 平台专属依赖在 `crates/pty/Cargo.toml` 中通过 `[target.'cfg(windows)'.dependencies]` 引入 `windows-sys = { version = "0.59", features = ["Win32_Foundation", "Win32_System_JobObjects", "Win32_System_Threading"] }`。

## 3. 工作包拆解（WP-1 \~ WP-6）

建议按以下 6 个独立工作包顺序推进，每个 WP 对应 1\~2 个可独立 `cargo test` 的提交：

| 编号 | 工作包 | 目标 Crate | 预计产出与核心验收 | 
| ----- | ----- | ----- | ----- | 
| **WP-1** | Workspace 脚手架、领域模型与 SQLite 持久层 | `one-core` | 4 个 crate 空骨架 + `model.rs` + `state.rs` + `db/0001_init.sql` + 幂等与审批 CAS 单测全绿 | 
| **WP-2** | Git Worktree 并发隔离与 Diff 引擎 | `one-worktree` | 仓库校验、worktree 创建/清理、变更列表与单文件 Diff、孤儿扫描 + 真实临时 Git 仓集成测试 | 
| **WP-3** | ConPTY 托管、Windows Job Object 与 ANSI 快照 | `one-pty` | PTY 生命周期、Job Object 进程树强杀、`alacritty_terminal` 网格快照序列化 + Windows 句柄释放测试 | 
| **WP-4** | 统一 `one-agents` Trait 与 Codex 驱动（Chat + CLI） | `one-agents` | `AgentDriver` + `AgentRegistry` + `codex app-server` JSON-RPC + 受管 `CODEX_HOME` hooks + rollout JSONL 解析 | 
| **WP-5** | `SessionCoordinator` 编排与崩溃恢复 | `one-core` | 串行协调建会话/回复/审批/中断/清理 worktree + 启动期 `Orphaned` 对账 + 完整事件流广播 | 
| **WP-6** | M1 端到端集成测试套件 | `crates/core/tests/` | 真实 Git + 真实 Codex CLI 跑通双模式并发、审批 CAS、中断、Job Object 清理与重启恢复 | 

## 4. 各工作包详细工程规格

### WP-1：`one-core` 领域模型、状态机与 SQLite  Schema

**目录结构：**

* `crates/core/src/lib.rs`

* `crates/core/src/model.rs`

* `crates/core/src/state.rs`

* `crates/core/src/error.rs`

* `crates/core/src/db/mod.rs`

* `crates/core/src/db/migrations/0001_init.sql`

**核心枚举定义（`model.rs`）：**

```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    Codex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    Chat,
    Cli,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Starting,
    Running,
    WaitingApproval,
    WaitingReply,
    Completed,
    Failed,
    Cancelled,
    Orphaned,
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    AllowOnce,
    Deny,
}

```

**SQLite 初始化迁移（`0001_init.sql`）：**

```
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

```

**WP-1 验收单测：**

* 验证 `SessionState::can_transition_to` 覆盖全部合法与非法迁移。

* 验证审批 CAS 语句 `UPDATE approvals SET state = ?1, decided_by = ?2, decided_at = ?3 WHERE id = ?4 AND session_id = ?5 AND state = 'pending'` 在并发两次调用时仅第一次返回 `changes == 1`，第二次返回 `0`（映射到 `CoreError::ApprovalAlreadyResolved`）。

* 验证 `idempotency_keys` 重复写入同一 `client_request_id` 返回既有 `response_json`。

### WP-2：`one-worktree` 并发隔离与 Diff 引擎

**目录结构：**

* `crates/worktree/src/lib.rs`

* `crates/worktree/src/git.rs`（统一封装 `git -C <dir>` 命令执行，强制 UTF-8 与 `GIT_TERMINAL_PROMPT=0`）

* `crates/worktree/src/diff.rs`

**核心接口：**

```
pub struct WorktreeSpec {
    pub project_id_short: String,
    pub session_id_short: String,
    pub repo_root: PathBuf,
    pub base_root: PathBuf, // %LOCALAPPDATA%\OneRust\worktrees
}

pub struct CreatedWorktree {
    pub path: PathBuf,
    pub branch: String,          // onerust/<session_id_short>
    pub base_branch: String,
    pub base_commit_sha: String,
}

pub struct ChangedFile {
    pub path: String,
    pub status: FileChangeKind,  // Added / Modified / Deleted / Renamed / Untracked
    pub additions: u32,
    pub deletions: u32,
}

```

**关键实现要点：**

* `validate_git_repo(path)`：执行 `git rev-parse --is-inside-work-tree` 与 `git rev-parse HEAD`；无 commit 的空仓库给出明确错误提示（无法切出 worktree）。

* `create_worktree(spec)`：先确保父目录存在，再执行 `git -C <repo_root> worktree add -b onerust/<short> <path> HEAD`。

* `list_changes(worktree_path, base_commit_sha)`：合并 `git diff --numstat <base_commit_sha>` 与 `git ls-files --others --exclude-standard`（捕获新建未跟踪文件）。

* `file_diff(worktree_path, base_commit_sha, rel_path, max_bytes)`：返回单文件统一 Diff 并支持截断保护，避免二进制或超大文件撑爆内存。

* `remove_worktree(repo_root, worktree_path, branch, delete_branch)`：执行 `git worktree remove --force <path>` + `git worktree prune`，可选 `git branch -D <branch>`。

* `scan_orphans(base_root, known_paths)`：扫描磁盘目录，返回不在 SQLite 活跃记录中的残留目录。

### WP-3：`one-pty` Windows ConPTY + Job Object + ANSI 快照

**目录结构：**

* `crates/pty/src/lib.rs`

* `crates/pty/src/job.rs`（Windows Job Object 封装，非 Windows 平台提供空实现占位以便跨平台编译测试）

* `crates/pty/src/session.rs`（`portable-pty` 读写循环 + `alacritty_terminal` 终端网格）

* `crates/pty/src/snapshot.rs`（将 `alacritty_terminal::Term` 当前视口与近期滚屏序列化为带 SGR 色彩的 ANSI 字节流）

**核心接口：**

```
pub struct PtySpawnConfig {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
    pub scrollback_lines: usize, // 默认 5000
}

pub struct PtySessionHandle { /* 内部持 writer、master_pty、JobHandle、Term 锁、broadcast::Sender<Bytes> */ }

impl PtySessionHandle {
    pub fn write_bytes(&self, data: &[u8]) -> Result<(), PtyError>;
    pub fn send_interrupt(&self) -> Result<(), PtyError>; // 写入 0x03 (Ctrl+C)
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), PtyError>;
    pub fn snapshot_ansi(&self) -> Vec<u8>;
    pub fn subscribe_output(&self) -> broadcast::Receiver<Bytes>;
    pub async fn terminate_tree(&self) -> Result<(), PtyError>; // TerminateJobObject + wait
}

```

**Windows Job Object 关键点（规避 Orca #10004）：**

* 启动 ConPTY 子进程获取子进程 PID 后，立刻 `OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, ...)` 并 `AssignProcessToJobObject`。

* Job 配置 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`，确保即使 `onerust.exe` 异常崩溃，Windows 内核也会自动回收整个 `codex.exe` + shell + MCP 子进程树。

* `terminate_tree()` 调用 `TerminateJobObject` 并等待主进程退出后再返回，保证随后调用 `one-worktree::remove_worktree` 时零目录锁冲突。

### WP-4：`one-agents` 统一抽象层与 `drivers/codex`

**目录结构：**

* `crates/agents/src/lib.rs`

* `crates/agents/src/traits.rs`

* `crates/agents/src/events.rs`

* `crates/agents/src/registry.rs`

* `crates/agents/src/drivers/mod.rs`

* `crates/agents/src/drivers/codex/mod.rs`

* `crates/agents/src/drivers/codex/app_server.rs`

* `crates/agents/src/drivers/codex/hooks.rs`

* `crates/agents/src/drivers/codex/rollout.rs`

**核心 Trait 定义（`traits.rs`）：**

```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentCapabilities {
    pub supports_chat_rpc: bool,
    pub supports_cli_pty: bool,
    pub supports_hooks: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentProbeResult {
    pub binary_path: Option<PathBuf>,
    pub version: Option<String>,
    pub authenticated: bool,
    pub hooks_ready: bool,
    pub warnings: Vec<String>,
}

#[async_trait]
pub trait AgentDriver: Send + Sync {
    fn kind(&self) -> AgentKind;
    fn capabilities(&self) -> AgentCapabilities;
    async fn probe(&self) -> AgentProbeResult;

    /// 启动聊天模式（结构化双向协议）
    async fn spawn_chat(
        &self,
        req: SpawnChatRequest,
    ) -> Result<Box<dyn ChatSessionHandle>, AgentError>;

    /// 生成 CLI 模式的受管启动规格（交由 one-pty 启动）
    async fn prepare_cli_launch(
        &self,
        req: PrepareCliRequest,
    ) -> Result<CliLaunchSpec, AgentError>;
}

#[async_trait]
pub trait ChatSessionHandle: Send + Sync {
    fn thread_id(&self) -> &str;
    async fn start_turn(&self, prompt: String) -> Result<String, AgentError>; // 返回 turn_id
    async fn interrupt_turn(&self) -> Result<(), AgentError>;
    async fn respond_approval(
        &self,
        rpc_request_id: &str,
        decision: ApprovalDecision,
    ) -> Result<(), AgentError>;
    fn subscribe_events(&self) -> broadcast::Receiver<NormalizedAgentEvent>;
    async fn shutdown(&self) -> Result<(), AgentError>;
}

```

**`drivers/codex` 关键实现要点：**

1. **`app_server.rs`**：

   * 使用 `tokio::process::Command::new("codex").arg("app-server")` 启动，独立 reader/writer 任务通过 `BufReader::lines()` 处理 JSONL。

   * 区分三类入站消息：响应（有 `id` 无 `method`）、服务端通知（无 `id` 有 `method`）、服务端反向请求（同时有 `id` 和 `method`，即审批请求）。

   * 解析 `item/commandExecution/requestApproval` / `execCommandApproval` / `applyPatchApproval`，执行字段完备性校验（缺命令行/工作目录或文件路径/Diff 则置 `mobile_eligible = false`）。

   * 冷恢复 `thread/resume` 时强制新建 `app-server` 子进程并显式带入原 `sandbox_mode` 与 `approval_policy`。

2. **`hooks.rs`**：

   * 在 `%LOCALAPPDATA%\OneRust\codex_home\` 生成受管覆层，软链或复用用户认证文件，写入 `hooks.json` 将状态事件（`running` / `waiting_approval` / `idle` / `completed`）通过轻量回调脚本推回本地状态通道。

3. **`rollout.rs`**：

   * 监听受管会话对应的 rollout JSONL 文件，维护已读字节偏移 `offset`，提取 `session_meta.id` 作为 `agent_thread_id` 并写回 `sessions` 表，同时提取摘要事件供总览展示。

### WP-5：`one-core` 会话协调器（`SessionCoordinator`）

**目录结构：**

* `crates/core/src/coordinator.rs`

* `crates/core/src/event_bus.rs`

**核心职责与流程：**

1. **`create_session(cmd)`**：

   * 校验幂等键（若已存在直接返回既有结果）→ 校验项目为有效 Git 仓 → 调 `one-worktree::create_worktree` → 落库 `sessions(state = 'starting')`。

   * 若 `session_mode == Chat`：调 `AgentRegistry.get(kind).spawn_chat(...)`（新建 `thread/start` 并立即 `turn/start` 首条任务）→ 成功后切 `Running`；失败切 `Failed` 并落 `last_error`。

   * 若 `session_mode == Cli`：调 `prepare_cli_launch` → 调 `one-pty` 启动 ConPTY（绑定 Job Object）→ 启动 rollout/hooks 观测任务 → 切 `Running`。

2. **`decide_approval(cmd)`**：

   * 校验会话为 `Chat` 模式 → 执行 SQLite 原子 CAS 更新 `approvals` → 仅当 `rows_affected == 1` 时调用 `ChatSessionHandle::respond_approval` → 写 `events` 并广播 `ApprovalResolved`。

3. **`interrupt_session(session_id)`**：

   * `Chat` 调 `handle.interrupt_turn()`；`Cli` 调 `pty.send_interrupt()` → 更新状态并广播。

4. **`delete_session_worktree(session_id)`**：

   * 先销毁关联进程（`Chat` shutdown + `Cli` `pty.terminate_tree()`）→ 调 `one-worktree::remove_worktree` → 标记会话 `Archived`。

5. **`reconcile_on_startup()`**：

   * 扫描 SQLite 中所有仍为 `Starting` / `Running` / `WaitingApproval` 的历史会话，统一迁移为 `Orphaned`（附带事件记录“应用重启导致原进程终止”），绝不伪装为运行中；将未决 `pending` 审批统一标为 `expired`。

   * 调用 `one-worktree::scan_orphans` 列出磁盘残留目录。

### WP-6：M1 集成测试与出口验收

在 `crates/core/tests/` 下建立两层测试：

1. **离线可重复自动化测试（每次 `cargo test` 必跑）**：

   * 使用模拟 `fake-codex-app-server` 可执行测试桩 + 真实临时 Git 仓库，验证：

     * 双项目并发创建 worktree 与文件修改完全隔离。

     * 审批请求完备性校验（缺字段 `mobile_eligible = false`）。

     * 审批并发 CAS 竞态（10 个并发任务同时点同一审批卡，严格只有 1 个成功，其余 `ApprovalAlreadyResolved`）。

     * 幂等键防重提交（重复调用 `create_session` / `send_reply` 仅生效一次）。

     * 启动期 `reconcile_on_startup` 将异常残留会话准确标为 `Orphaned`、将残留 `pending` 审批标为 `expired`。

   * Windows 专属测试：在临时 worktree 内启动会派生子进程的脚本（如 `pwsh` 派生子进程），调用 `terminate_tree()` 后立即执行 `remove_worktree()` 验证零占用错误。

2. **真实 Codex CLI 冒烟测试（`#[ignore]` 标记，本地带 `codex` 环境手动跑）**：

   * `cargo test -p one-core --test real_codex_smoke -- --ignored --nocapture`

   * 覆盖真实 `codex app-server` 的 `initialize` → `thread/start` → `turn/start` → 审批 allow/deny → `turn/interrupt` → `thread/resume`，以及真实 `codex` TUI 在 ConPTY 中的启动、rollout 捕获 `thread_id` 与 ANSI 快照输出。