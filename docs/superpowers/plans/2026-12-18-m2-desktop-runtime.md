# OneRust M2 工程拆解与实施计划

**阶段：** M2 — 桌面端 GPUI 接真与 Windows 系统托盘常驻

**日期：** 2026 年 12 月 18 日

**上游设计：** `docs/superpowers/specs/2026-12-18-onerust-v0.2-design.md`

**基线分支：** `feat/m1-core-runtime`（提交 `d10b0d7`，已完成 `one-core`、`one-agents`、`one-pty`、`one-worktree` 全部 19 项离线单测/集成测试）

**建议开发分支：** `feat/m2-desktop-runtime`（从 `feat/m1-core-runtime` 切出）

## 1. M2 目标与边界

### 1.1 M2 交付目标

在不破坏现有 `crates/ui` 离线预览与 UI 回归测试（`--preview=*` 与 `cargo test -p onerust-ui` 持续通过）的前提下，将桌面端 `onerust-ui` 正式接入 M1 后端运行时，打通单机桌面完整闭环：

1. **双模式启动架构**：保留 `PreviewScenario` 离线夹具模式用于自动化 UI 回归；默认启动进入 **`Live` 模式**，初始化独立后台 Tokio 多线程运行时、`StateDb`（`%LOCALAPPDATA%\OneRust\state.db`）、`AgentRegistry` 与 `SessionCoordinator`，并执行启动期 `reconcile_on_startup()` 孤儿对账。

2. **主线程与后台运行时解耦**：封装 `RuntimeBridge`（GPUI `Global`），所有 SQLite / Git / Agent RPC / PTY I/O 严格在 Tokio 线程执行，通过异步通道将 `EventRecord` 与 PTY 帧流推送回 GPUI 主线程增量刷新。

3. **双创建模式工作台接真**：

   * 新建项目（选择本地 Git 仓库并校验）与新建会话弹窗新增 **模式选择（`聊天模式 chat` / `CLI 模式 cli`）**、沙箱与审批策略配置，创建后锁定模式。

   * **聊天模式视图**：实时渲染流式消息、工具执行记录、内联结构化审批卡（单次允许/拒绝，调用 SQLite CAS）、多轮追问输入、中断（Interrupt）与冷恢复（`resume_session`）。

   * **CLI 模式嵌入式终端视图**：接入 `PtySessionHandle`（实时字节流 + `alacritty_terminal` 网格渲染 + 键盘输入透传 + 窗口 Resize 同步 + `Ctrl+C` 中断），复用现有 `terminal_find.rs` 与 `terminal_selection.rs`。

4. **Worktree Diff 审阅与清理闭环**：`files.rs` 与 `file_diff.rs` 接入 `list_session_changes` / `get_session_file_diff`，支持查看每个隔离 worktree 的文件变更列表、单文件 Diff 及一键“终止进程树并清理 Worktree 归档”。

5. **Windows 系统托盘常驻与优雅退出**：关闭主窗口（`X`）不再退出进程，而是隐藏窗口并常驻系统托盘（保持后台 Agent 会话存活）；托盘菜单实时显示待处理数并提供“打开主窗口 / 退出 OneRust”；显式退出时若存在活跃会话弹窗警告，确认后优雅中断并回收所有子进程。

### 1.2 M2 非目标

* 不新建 `crates/remote`，不实现 Tailscale Serve 网关、配对二维码与手机端 Web（留给 M3）。

* 不改造 `quota.rs`、`accounts.rs`、`about.rs` 等非闭环静态面板。

* 不做跨模式中途热切换（`Chat ↔ CLI` 已在 v0.2 明确否决）。

## 2. 依赖变更与模块拓扑

### 2.1 `crates/ui/Cargo.toml` 新增依赖

```
[dependencies]
# M2 接入 M1 无头运行时
one-core = { path = "../core" }
one-agents = { path = "../agents" }
one-pty = { path = "../pty" }
one-worktree = { path = "../worktree" }
tokio.workspace = true
dirs.workspace = true
tracing.workspace = true
tracing-subscriber = { version = "0.3", features = ["env-filter"] }

[target.'cfg(windows)'.dependencies]
# 保留现有 raw-window-handle / windows-sys，新增系统托盘
tray-icon = "0.19"

```

> 根 `Cargo.toml` 同步在 `[workspace.dependencies]` 增加 `tracing-subscriber` 与 `tray-icon`（或仅在 `crates/ui` 的 `[target.'cfg(windows)'.dependencies]` 中声明 `tray-icon`），确保非 Windows 平台（macOS / Linux CI）可通过空桩模块零警告编译。

### 2.2 线程与数据流边界

```
┌────────────────────────────────────────────────────────────────────┐
│ GPUI 主线程 (UI Render + Windows Message Loop + Tray Events)       │
│  AppShell / MainPane / TerminalView / FileDiff / TrayController    │
│    ▲  async mpsc / gpui cx.spawn 增量刷新（严禁阻塞 I/O）            │
│    │  Command Dispatch (create/reply/approve/interrupt/cleanup)    │
└────┼───────────────────────────────────────────────────────────────┘
     ▼
┌────────────────────────────────────────────────────────────────────┐
│ RuntimeBridge (GPUI Global, 持有 Arc<tokio::runtime::Runtime>)     │
│  ├── Arc<SessionCoordinator> (SQLite WAL + EventBus + Handles)     │
│  ├── EventPump: 订阅 EventBus -> 转发 UiEvent 到 GPUI 主线程        │
│  └── PtyBridge: 订阅 PtySessionHandle::subscribe_output -> 终端帧   │
└────────────────────────────────────────────────────────────────────┘

```

## 3. 工作包拆解（WP-1 \~ WP-6）

按“先底座桥接、再视图接真、最后托盘与端到端回归”的顺序拆为 6 个可独立编译验收的工作包：

| 编号 | 工作包 | 主要涉及文件 | 核心验收标准 | 
| ----- | ----- | ----- | ----- | 
| **WP-1** | 桌面运行时桥接与数据目录初始化 | `crates/ui/src/runtime/`（新建）、`run.rs`、`lib.rs` | `Live` 模式启动自动建库/对账、`--preview=*` 原有测试 100% 不受影响、`RuntimeBridge` 可从 GPUI 异步派发命令并接收 `EventRecord` | 
| **WP-2** | 侧边栏、总览矩阵与项目/会话创建接真 | `shell/sidebar.rs`、`shell/project_matrix.rs`、`shell/panels.rs`、`shell/mod.rs` | 支持注册真实 Git 项目、创建会话选择 `Chat`/`CLI` 模式、按 `overview_priority` 展示状态徽章与 `onerust/<short>` 分支、重启孤儿横幅提示 | 
| **WP-3** | 聊天模式工作台（流式输出、审批卡、中断与冷恢复） | `shell/main_pane.rs`、`shell/continuation.rs`、`shell/widgets.rs` | 完整渲染流式增量消息、内联结构化审批卡（单次允许/拒绝走 CAS）、追问发送、中断任务及 `Orphaned` 会话一键冷恢复 | 
| **WP-4** | CLI 模式嵌入式终端视图（PTY 渲染、输入与查找选区） | `shell/terminal_view.rs`（新建）、`shell/main_pane.rs`、`terminal_find.rs`、`terminal_selection.rs` | 绑定 `PtySessionHandle`，实现 ANSI 视口渲染、键盘按键透传、窗口缩放 `resize`、`Ctrl+C` 中断，且原有终端查找/选区可用 | 
| **WP-5** | Worktree Diff 审阅、清理归档与 Agent 设置接真 | `shell/files.rs`、`shell/file_diff.rs`、`shell/settings/agents.rs` | 真实展示会话 worktree 变更文件列表与单文件 Diff；支持一键清理 worktree 并归档；Agent 设置页由 `AgentRegistry` 与 `probe()` 动态驱动 | 
| **WP-6** | Windows 系统托盘常驻、优雅退出与 M2 验收测试 | `crates/ui/src/tray/`（新建）、`run.rs`、`crates/ui/tests/` | 点 `X` 隐藏主窗口常驻托盘且后台会话持续运行；托盘菜单可唤回窗口/显示待处理数；显式退出遇活跃任务弹确认框并干净回收全部子进程 | 

## 4. 各工作包详细工程规格

### WP-1：`RuntimeBridge` 与 `Live` / `Preview` 双模式启动

**新增目录：**

* `crates/ui/src/runtime/mod.rs`

* `crates/ui/src/runtime/paths.rs`（跨平台数据目录：`%LOCALAPPDATA%\OneRust\` 下 `state.db`、`worktrees\`、`managed-home\`、`logs\`）

* `crates/ui/src/runtime/bridge.rs`

**核心数据结构（`runtime/bridge.rs`）：**

```
pub enum AppDataMode {
    Preview(PreviewScenario),
    Live(Arc<RuntimeBridge>),
}

pub struct RuntimeBridge {
    rt: Arc<tokio::runtime::Runtime>,
    coordinator: Arc<SessionCoordinator>,
    reconcile_report: StartupReconcileReport,
}

impl gpui_kit::Global for RuntimeBridge {}

```

**关键实现要点：**

1. `run.rs` 解析命令行参数：仅当显式传入 `--preview=*` 时进入 `Preview` 模式；默认启动进入 `Live` 模式，初始化 `tracing_subscriber` 日志与 `RuntimeBridge` 并注入 GPUI `Global`。

2. `RuntimeBridge::new(paths)` 在 Tokio 运行时中打开 `StateDb::open(&paths.db_path)`，构造 `AgentRegistry::with_defaults()` 与 `SessionCoordinator`，并立即同步执行 `reconcile_on_startup()`，将 `StartupReconcileReport` 缓存供 UI 首屏提示。

3. 提供非阻塞桥接方法 `spawn_tokio<F, T>(&self, fut: F) -> Task<T>`，让 GPUI 视图在 `cx.spawn(...)` 中无缝 `await` 后端操作，杜绝主线程卡顿。

4. 提供 `subscribe_events(&self) -> broadcast::Receiver<EventRecord>`，由 `AppShell` 在初始化时起一个轻量 GPUI 异步任务监听事件并局部触发 `cx.notify()`。

### WP-2：侧边栏、总览矩阵与项目/会话创建弹窗接真

**核心改动点：**

1. **数据模型映射层**（`crates/ui/src/runtime/view_model.rs`）：

   * 将 `one_core::model::{ProjectRecord, SessionRecord, ApprovalRecord, EventRecord}` 映射为 UI 侧只读快照结构 `LiveSnapshot`，保持现有 `AppShell` 渲染管线清晰且无需在渲染回调里持锁查库。

2. **项目管理**：

   * 在侧边栏“添加项目”操作中支持选择/输入本地目录路径，调用 `coordinator.register_project(name, path)`；若非 Git 仓库或空仓库（无 commit），在表单内联展示中文友好错误提示。

3. **新建会话弹窗（`shell/panels.rs`）**：

   * 新增必选控件：**会话模式分段选择器** —— `聊天模式 (App Server)` vs `CLI 模式 (终端 TUI)`，附带一句模式锁定说明（“创建后模式锁定，不支持中途切换”）。

   * 支持配置：Agent（默认 `Codex`，从 `AgentRegistry` 读取）、会话标题、初始任务 Prompt（CLI 模式可选）、沙箱模式（默认 `workspace-write`）、审批策略（默认 `on-request`）。

4. **总览与侧边栏（`shell/sidebar.rs`、`shell/project_matrix.rs`）**：

   * 会话列表按 `coordinator.list_sessions_ordered()` 排序，`WaitingApproval` / `WaitingReply` 置顶高亮并显示未决审批计数徽章。

   * 每条会话展示模式标签（`Chat` / `CLI`）、状态色点、worktree 分支名（`onerust/<short>`）。

5. **启动孤儿对账横幅**：

   * 若 `reconcile_report.orphaned_session_ids` 或 `orphan_worktrees` 非空，在主区域顶部展示可关闭的提示条，支持直接跳转至 `Orphaned` 会话执行冷恢复，或查看/清理磁盘孤儿 worktree。

### WP-3：聊天模式工作台（流式输出 + 内联审批卡 + 中断与冷恢复）

**核心改动点（`shell/main_pane.rs`、`shell/continuation.rs`）：**

1. **事件流回放与增量拼接**：

   * 选中 `Chat` 会话时，调用 `coordinator.list_session_events_after(session_id, 0, 500)` 加载历史时间线，并增量合并 `EventBus` 推来的 `message_delta`、`item_completed`、`turn_completed`、`agent_error`、`session_orphaned`。

   * 对同一 `turn_id` + `item_id` 的连续 `message_delta` 在内存视图态中合并为流式气泡，避免每字节重排 DOM。

2. **结构化内联审批卡**：

   * 渲染 `db.list_pending_approvals(session_id)` 返回的待审批项：展示类型（命令执行 / 文件补丁）、完整命令与 `cwd` 或文件 Diff 摘要。

   * 若 `mobile_eligible == false`，在桌面卡上标注“字段不完整，仅限桌面端审查”。

   * 提供 **允许一次（AllowOnce）** 与 **拒绝（Deny）** 按钮，点击后置为提交中状态并调用 `coordinator.decide_approval(..., from_mobile: false)`；若收到 `ApprovalAlreadyResolved` 冲突则自动刷新卡片为已裁决态。

3. **多轮追问、中断与冷恢复**：

   * 运行中显示 **停止 / 中断（Interrupt）** 按钮，调用 `coordinator.interrupt_session(session_id)`。

   * 空闲/完成后通过底部输入框调用 `coordinator.send_reply` 发起下一轮（自动生成 `client_request_id` 防连点重复提交）。

   * 当会话处于 `Orphaned` / `Failed` / `Cancelled` 时，显示 **恢复会话（Cold Resume）** 操作条，点击调用 `coordinator.resume_session(...)` 按原策略拉起全新 `app-server` 并续接上下文。

### WP-4：CLI 模式嵌入式终端视图（PTY 渲染 + 输入透传 + 查找/选区）

**新增文件：**

* `crates/ui/src/shell/terminal_view.rs`

**核心实现要点：**

1. **视口数据源**：

   * 选中 `Cli` 会话时通过 `coordinator.get_pty_handle(session_id)` 获取 `Arc<PtySessionHandle>`。

   * 初次挂载先拉取 `snapshot_ansi()` 初始化本地轻量终端渲染缓冲（或在 `one-pty` 上暴露只读结构化行快照接口 `viewport_lines()` 直接读取 `alacritty_terminal::Term` 网格单元与前/背景色，避免二次 ANSI 解析开销——**推荐在 `one-pty` 补充 `snapshot_lines()` 供 GPUI 直接绘制，同时保留 `snapshot_ansi()` 供 M3 手机端 `xterm.js` 使用**）。

   * 订阅 `pty.subscribe_output()`，按约 30\~60fps 节流触发 GPUI 重绘，防止高频刷屏拖垮 UI 线程。

2. **键盘与焦点交互**：

   * 终端获得焦点后，拦截普通字符、退格、回车、方向键、Tab、`Ctrl+C`/`Ctrl+D`/`Ctrl+L` 等组合键，编码为 VT/ANSI 字节序列调用 `pty.write_bytes(...)`。

   * 工具栏提供显式 **中断（Ctrl+C）** 与 **清空视图** 按钮。

3. **窗口尺寸自适应（Resize）**：

   * 根据 GPUI 终端容器实际像素宽高与等宽字体单元格尺寸计算 `(cols, rows)`，变化时防抖（\~80ms）调用 `pty.resize(cols, rows)`。

4. **复用现有查找与选区模块**：

   * 将现有 `shell/terminal_find.rs`（`Ctrl+F` 搜索高亮）与 `shell/terminal_selection.rs`（鼠标拖选复制）对接到 `terminal_view.rs` 的真实文本行缓冲。

5. **CLI 会话模式守卫提示**：

   * `Cli` 会话不渲染聊天审批卡与聊天追问框，顶部状态栏标注 `CLI 模式 · 终端内直接审批与交互`，并在状态为 `Orphaned` 时提供“重启恢复终端（`codex resume`）”按钮。

### WP-5：Worktree Diff 审阅、清理归档与 Agent 设置接真

**核心改动点：**

1. **文件变更与 Diff 面板（`shell/files.rs`、`shell/file_diff.rs`）**：

   * 切换到会话右侧“文件与变更”面板时，调用 `coordinator.list_session_changes(session_id)` 列出 `Added / Modified / Deleted / Renamed / Untracked` 文件及 `+additions / -deletions` 统计。

   * 点击文件调用 `coordinator.get_session_file_diff(session_id, rel_path, 256 * 1024)`，使用现有 diff 高亮视图渲染；若 `truncated == true` 展示截断提示。

   * 提供手动刷新按钮，并在收到 `turn_completed` / `item_completed` 事件时自动刷新变更列表。

2. **Worktree 操作条**：

   * 展示当前会话的 `worktree_branch` 与路径摘要。

   * 提供 **在资源管理器打开目录**（Windows `explorer.exe <worktree_path>`）与 **归档并清理 Worktree** 按钮（二次确认后调用 `coordinator.cleanup_session_worktree(session_id)`，底层先强杀进程树再移除目录与分支）。

3. **Agent 设置页接真（`shell/settings/agents.rs`）**：

   * 由 `AgentRegistry::list_kinds()` 驱动列表，展示 `Codex` 驱动的实时 `probe()` 结果（可执行路径、版本号、认证状态、hooks 就绪状态及警告信息），支持点击“重新检测”。

   * 持久化默认创建模式（`Chat` / `CLI`）、默认沙箱与审批策略到本地偏好文件（`shell/prefs.rs`）。

   * 其他尚未实现的 Agent（如 Claude Code / OpenCode）保留占位项并清晰标注“即将支持”。

### WP-6：Windows 系统托盘常驻、优雅退出与 M2 验收测试

**新增目录：**

* `crates/ui/src/tray/mod.rs`（跨平台门面：Windows 真实实现，非 Windows 空实现）

* `crates/ui/src/tray/windows.rs`（基于 `tray-icon` 集成 Windows 系统托盘）

**核心交互与生命周期规格（对应 v0.2 AC-09）：**

1. **主窗口关闭拦截（`run.rs`）**：

   * `Preview` 模式保持原逻辑（关窗即退出）。

   * `Live` 模式下移除“所有窗口关闭即 `cx.quit()`”的行为：点击标题栏关闭按钮（`X`）时关闭/隐藏主窗口，托盘图标保持常驻，Tokio 运行时与所有活跃 `Chat` / `CLI` 会话继续在后台执行。

   * 首次隐藏到托盘时，可选弹出一次轻量提示（“OneRust 已最小化到系统托盘，活跃任务仍在后台运行”），偏好可关闭。

2. **托盘图标与右键菜单**：

   * 图标悬浮提示（Tooltip）实时更新，例如：`OneRust — 运行中: 2 · 待审批: 1`。

   * 左键单击/双击托盘图标：若主窗口已隐藏则重新打开/前置聚焦。

   * 右键菜单项：

     * `打开 OneRust 主窗口`

     * `状态：运行中 X / 待审批 Y`（只读状态行）

     * 分隔线

     * `退出 OneRust`

3. **显式退出与优雅停机**：

   * 从托盘菜单或应用菜单点击“退出 OneRust”时，先检查 `coordinator.db().list_sessions()` 是否存在 `Starting` / `Running` / `WaitingApproval` 会话。

   * 若存在活跃会话：唤起/前置主窗口并弹出确认框，列出当前活跃会话数与警告（“退出将中断全部运行中任务并关闭本地服务”）。

   * 用户确认退出后：并发对所有活跃会话调用 `interrupt_session` + 关闭全部 `ChatSessionHandle::shutdown()` 与 `PtySessionHandle::terminate_tree()`，待进程树全部退出后移除托盘图标并调用 `cx.quit()`。

4. **M2 验收测试套件（`crates/ui/tests/`）**：

   * **回归保护**：确保原有 `crates/ui/tests/*.rs`（`app`、`shell`、`workbench`、`files_alignment`、`i18n`、`menu`、`palette`、`project_matrix`、`quota`、`settings`）在 `Preview` 模式下全部通过。

   * **M2 新增集成测试**：

     * `live_bridge_smoke`：使用临时目录 + 假 `codex` 桩构造 `RuntimeBridge`，验证 `LiveSnapshot` 同步、`Chat` 流式消息与审批卡状态流转、`CLI` 会话 PTY 视口行快照与模式守卫、以及 `reconcile_on_startup` 孤儿数据透传到 UI 状态。

     * **Windows 本机手工验收清单**（对照 AC-07 / AC-08 / AC-09 / AC-10）：

       1. 在同一真实 Git 仓并发创建 1 个 `Chat` 会话 + 1 个 `CLI` 会话，各自修改文件互不覆盖，桌面端可查看各自 Diff 并一键清理 worktree 无目录占用报错。

       2. 在桌面端完成 `Chat` 模式审批（允许/拒绝）与中断；在 `CLI` 模式终端内正常按键交互、`Ctrl+F` 查找与复制。

       3. 有运行中会话时点击窗口 `X` 隐藏到托盘，确认进程与任务继续运行；点击托盘图标恢复窗口；点击“退出 OneRust”触发活跃任务确认框并干净退出（任务管理器确认无残留 `codex.exe` / 子 shell）。

       4. 任务管理器强杀 `onerust.exe` 后重启，确认原活跃会话显示为 `Orphaned` 并可通过“恢复会话”按原模式续聊。

## 5. 推荐实施节奏

1. **第一批（底座打通）**：`WP-1`（`RuntimeBridge` + `Live` 启动）+ `WP-2`（侧边栏/项目注册/双模式新建会话弹窗）。

2. **第二批（双工作台接真）**：`WP-3`（聊天视图 + 审批卡 + 冷恢复）+ `WP-4`（`one-pty` 网格行快照 + `terminal_view.rs` 嵌入式终端）。

3. **第三批（收尾与保活）**：`WP-5`（Worktree Diff 面板 + 清理归档 + Agent 设置页）+ `WP-6`（Windows 系统托盘常驻 + 优雅退出 + 全量回归测试）。