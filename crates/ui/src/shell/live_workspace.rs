//! Live desktop workspace backed by `RuntimeBridge` (`one-core`, `one-agents`,
//! `one-pty`, and `one-worktree`). Mounted by default when launching `onerust`
//! without `--preview=*` flags.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    AnyElement, ClipboardItem, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent, Render,
    Styled, Window, div, prelude::*, px, rgb, rgba,
};
use one_agents::traits::{AgentDriverKind, AgentProbeResult};
use one_core::coordinator::{
    CreateSessionRequest, DecideApprovalRequest, ResumeSessionRequest, SendReplyRequest,
};
use one_core::model::{
    AgentKind, ApprovalDecision, ApprovalKind, EventRecord, SessionMode, SessionOrigin,
    SessionRecord, SessionState,
};
use one_pty::session::PtySessionHandle;
use one_pty::snapshot::ViewportSnapshot;
use one_worktree::diff::{ChangedFile, FileDiff};

use crate::runtime::view_model::{
    fold_chat_timeline, session_mode_badge, session_state_label,
};
use crate::runtime::{LivePrefs, LiveSnapshot, RuntimeBridge};
use crate::shell::terminal_view;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Workspace,
    FilesDiff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveModal {
    None,
    AddProject,
    NewSession,
    AgentSettings,
    ConfirmCleanupWorktree,
    ConfirmQuit,
}

pub struct LiveWorkspace {
    bridge: Arc<RuntimeBridge>,
    prefs: LivePrefs,
    snapshot: LiveSnapshot,
    selected_session_id: Option<String>,
    selected_session_events: Vec<EventRecord>,
    active_pty: Option<Arc<PtySessionHandle>>,
    pty_snapshot: ViewportSnapshot,
    last_pty_grid: Option<(u16, u16)>,
    active_tab: ActiveTab,
    session_changes: Vec<ChangedFile>,
    selected_diff_path: Option<String>,
    selected_file_diff: Option<FileDiff>,
    active_modal: ActiveModal,
    show_orphan_banner: bool,
    status_notice: Option<String>,
    error_notice: Option<String>,

    // Add project form state
    form_project_name: String,
    form_project_path: String,

    // New session form state
    form_session_project_id: Option<String>,
    form_session_mode: SessionMode,
    form_session_title: String,
    form_session_prompt: String,
    form_sandbox_mode: String,
    form_approval_policy: String,

    // Chat reply composer & CLI find query
    reply_draft: String,
    cli_find_query: String,
    focused_input: Option<&'static str>,

    // Agent probe cache
    codex_probe: Option<AgentProbeResult>,
    is_quitting: bool,

    focus: FocusHandle,
}

impl Focusable for LiveWorkspace {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl LiveWorkspace {
    pub fn new(bridge: Arc<RuntimeBridge>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = bridge.load_prefs();
        let snapshot = bridge.load_snapshot().unwrap_or_else(|_| {
            LiveSnapshot::from_records(
                Vec::new(),
                Vec::new(),
                Default::default(),
                bridge.reconcile_report(),
            )
        });

        let selected_session_id = snapshot.sessions.first().map(|s| s.id.clone());
        let form_session_project_id = snapshot.projects.first().map(|p| p.id.clone());
        let show_orphan_banner = !snapshot.reconcile_report.orphaned_session_ids.is_empty()
            || !snapshot.reconcile_report.orphan_worktrees.is_empty();

        let mut ws = Self {
            bridge: Arc::clone(&bridge),
            form_session_mode: prefs.default_session_mode,
            form_sandbox_mode: prefs.default_sandbox_mode.clone(),
            form_approval_policy: prefs.default_approval_policy.clone(),
            prefs,
            snapshot,
            selected_session_id,
            selected_session_events: Vec::new(),
            active_pty: None,
            pty_snapshot: ViewportSnapshot {
                cols: 120,
                rows: 36,
                cursor_row: 0,
                cursor_col: 0,
                lines: Vec::new(),
            },
            last_pty_grid: None,
            active_tab: ActiveTab::Workspace,
            session_changes: Vec::new(),
            selected_diff_path: None,
            selected_file_diff: None,
            active_modal: ActiveModal::None,
            show_orphan_banner,
            status_notice: None,
            error_notice: None,
            form_project_name: String::new(),
            form_project_path: String::new(),
            form_session_project_id,
            form_session_title: String::new(),
            form_session_prompt: String::new(),
            reply_draft: String::new(),
            cli_find_query: String::new(),
            focused_input: None,
            codex_probe: None,
            is_quitting: false,
            focus: cx.focus_handle(),
        };

        ws.reload_selected_session_data(cx);
        ws.start_background_refresh(cx);
        ws.trigger_agent_probe(cx);
        ws
    }

    pub fn open_quit_confirmation(&mut self, cx: &mut Context<Self>) {
        self.active_modal = ActiveModal::ConfirmQuit;
        cx.notify();
    }

    fn persist_prefs(&mut self) {
        if let Err(err) = self.bridge.save_prefs(&self.prefs) {
            self.error_notice = Some(format!("保存偏好设置失败：{err}"));
        }
    }

    fn start_background_refresh(&self, cx: &mut Context<Self>) {
        let mut rx = self.bridge.subscribe_events();
        cx.spawn(async move |this, cx| {
            loop {
                // Poll either a live EventBus notification or a 100ms tick for PTY viewport refresh
                let ev_res = tokio::time::timeout(Duration::from_millis(100), rx.recv()).await;
                let maybe_diff_session = match ev_res {
                    Ok(Ok(ev))
                        if matches!(
                            ev.event_type.as_str(),
                            "turn_completed" | "item_completed"
                        ) =>
                    {
                        Some(ev.session_id)
                    }
                    _ => None,
                };

                let ok = this.update(cx, |ws, cx| {
                    ws.refresh_from_db();
                    if let Some(ref sid) = maybe_diff_session {
                        if ws.selected_session_id.as_deref() == Some(sid.as_str()) {
                            ws.refresh_selected_diff();
                        }
                    }
                    if let Some(ref pty) = ws.active_pty {
                        ws.pty_snapshot = pty.snapshot_lines();
                    }
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn trigger_agent_probe(&self, cx: &mut Context<Self>) {
        let bridge = Arc::clone(&self.bridge);
        cx.spawn(async move |this, cx| {
            let probe = bridge.probe_agent(AgentDriverKind::Codex).await;
            let _ = this.update(cx, |ws, cx| {
                ws.codex_probe = probe;
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_from_db(&mut self) {
        if let Ok(snap) = self.bridge.load_snapshot() {
            if self.form_session_project_id.is_none() {
                self.form_session_project_id = snap.projects.first().map(|p| p.id.clone());
            }
            self.snapshot = snap;
        }
        if let Some(ref sid) = self.selected_session_id {
            if let Ok(events) = self.bridge.list_session_events(sid, 0, 500) {
                self.selected_session_events = events;
            }
        }
    }

    fn refresh_selected_diff(&mut self) {
        let Some(ref sid) = self.selected_session_id else {
            return;
        };
        if let Ok(changes) = self.bridge.list_session_changes(sid) {
            self.session_changes = changes;
        }
        if let Some(ref rel) = self.selected_diff_path {
            if let Ok(diff) = self.bridge.get_session_file_diff(sid, rel, 256 * 1024) {
                self.selected_file_diff = Some(diff);
            }
        }
    }

    fn reload_selected_session_data(&mut self, cx: &mut Context<Self>) {
        self.selected_session_events.clear();
        self.session_changes.clear();
        self.selected_diff_path = None;
        self.selected_file_diff = None;
        self.active_pty = None;
        self.last_pty_grid = None;

        let Some(sid) = self.selected_session_id.clone() else {
            return;
        };

        if let Ok(events) = self.bridge.list_session_events(&sid, 0, 500) {
            self.selected_session_events = events;
        }
        if let Ok(changes) = self.bridge.list_session_changes(&sid) {
            self.session_changes = changes;
        }

        let is_cli = self
            .selected_session()
            .map(|s| s.session_mode == SessionMode::Cli)
            .unwrap_or(false);
        if is_cli {
            let bridge = Arc::clone(&self.bridge);
            let sid_clone = sid.clone();
            cx.spawn(async move |this, cx| {
                let handle = bridge.get_pty_handle(sid_clone.clone()).await;
                let _ = this.update(cx, |ws, cx| {
                    if ws.selected_session_id.as_deref() == Some(sid_clone.as_str()) {
                        if let Some(ref pty) = handle {
                            ws.pty_snapshot = pty.snapshot_lines();
                        }
                        ws.active_pty = handle;
                        ws.last_pty_grid = None;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    fn selected_session(&self) -> Option<&SessionRecord> {
        let sid = self.selected_session_id.as_deref()?;
        self.snapshot.sessions.iter().find(|s| s.id == sid)
    }

    fn select_session(&mut self, session_id: String, cx: &mut Context<Self>) {
        self.selected_session_id = Some(session_id);
        self.active_tab = ActiveTab::Workspace;
        self.error_notice = None;
        self.reload_selected_session_data(cx);
        cx.notify();
    }

    fn submit_register_project(&mut self, cx: &mut Context<Self>) {
        let name = self.form_project_name.trim().to_string();
        let path_str = self.form_project_path.trim().to_string();
        if name.is_empty() || path_str.is_empty() {
            self.error_notice = Some("请填写项目名称和本地 Git 仓库路径。".to_string());
            cx.notify();
            return;
        }
        match self.bridge.register_project(name, PathBuf::from(path_str)) {
            Ok(proj) => {
                self.form_project_name.clear();
                self.form_project_path.clear();
                self.form_session_project_id = Some(proj.id);
                self.active_modal = ActiveModal::None;
                self.focused_input = None;
                self.error_notice = None;
                self.status_notice = Some(format!("已注册项目：{}", proj.name));
                self.refresh_from_db();
            }
            Err(err) => {
                self.error_notice = Some(format!("注册项目失败：{err}"));
            }
        }
        cx.notify();
    }

    fn submit_create_session(&mut self, cx: &mut Context<Self>) {
        let Some(project_id) = self.form_session_project_id.clone() else {
            self.error_notice = Some("请先注册一个 Git 项目。".to_string());
            cx.notify();
            return;
        };
        let title = if self.form_session_title.trim().is_empty() {
            format!("{} 会话", session_mode_badge(self.form_session_mode))
        } else {
            self.form_session_title.trim().to_string()
        };
        let prompt = if self.form_session_prompt.trim().is_empty() {
            None
        } else {
            Some(self.form_session_prompt.trim().to_string())
        };

        let req = CreateSessionRequest {
            project_id,
            agent_kind: AgentKind::Codex,
            session_mode: self.form_session_mode,
            title,
            prompt,
            sandbox_mode: self.form_sandbox_mode.clone(),
            approval_policy: self.form_approval_policy.clone(),
            origin: SessionOrigin::Desktop,
            client_request_id: Some(format!(
                "desktop-create-{}",
                chrono::Utc::now().timestamp_millis()
            )),
            device_id: Some("desktop".to_string()),
            binary_override: None,
        };

        let bridge = Arc::clone(&self.bridge);
        self.active_modal = ActiveModal::None;
        self.focused_input = None;
        self.form_session_title.clear();
        self.form_session_prompt.clear();
        self.status_notice = Some("正在创建隔离 Worktree 并启动会话...".to_string());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = bridge.create_session(req).await;
            let _ = this.update(cx, |ws, cx| {
                match res {
                    Ok(rec) => {
                        ws.error_notice = None;
                        ws.status_notice = Some(format!("会话已启动：{}", rec.title));
                        ws.refresh_from_db();
                        ws.select_session(rec.id, cx);
                    }
                    Err(err) => {
                        ws.error_notice = Some(format!("创建会话失败：{err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn submit_chat_reply(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.selected_session_id.clone() else {
            return;
        };
        let prompt = self.reply_draft.trim().to_string();
        if prompt.is_empty() {
            return;
        }
        self.reply_draft.clear();
        let req = SendReplyRequest {
            session_id: sid,
            prompt,
            client_request_id: Some(format!(
                "desktop-reply-{}",
                chrono::Utc::now().timestamp_millis()
            )),
            device_id: Some("desktop".to_string()),
        };
        let bridge = Arc::clone(&self.bridge);
        cx.spawn(async move |this, cx| {
            let res = bridge.send_reply(req).await;
            let _ = this.update(cx, |ws, cx| {
                if let Err(err) = res {
                    ws.error_notice = Some(format!("发送回复失败：{err}"));
                } else {
                    ws.refresh_from_db();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn submit_approval_decision(
        &mut self,
        session_id: String,
        approval_id: String,
        decision: ApprovalDecision,
        cx: &mut Context<Self>,
    ) {
        let bridge = Arc::clone(&self.bridge);
        cx.spawn(async move |this, cx| {
            let res = bridge
                .decide_approval(DecideApprovalRequest {
                    session_id,
                    approval_id,
                    decision,
                    decided_by: "desktop".to_string(),
                    from_mobile: false,
                })
                .await;
            let _ = this.update(cx, |ws, cx| {
                match res {
                    Ok(_) => {
                        ws.status_notice = Some("审批结果已提交。".to_string());
                        ws.refresh_from_db();
                    }
                    Err(err) => {
                        ws.error_notice = Some(format!("审批处理失败：{err}"));
                        ws.refresh_from_db();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_interrupt(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.selected_session_id.clone() else {
            return;
        };
        let bridge = Arc::clone(&self.bridge);
        cx.spawn(async move |this, cx| {
            let res = bridge.interrupt_session(sid).await;
            let _ = this.update(cx, |ws, cx| {
                match res {
                    Ok(_) => {
                        ws.status_notice = Some("已发送中断指令。".to_string());
                        ws.refresh_from_db();
                    }
                    Err(err) => ws.error_notice = Some(format!("中断失败：{err}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_cold_resume(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.selected_session_id.clone() else {
            return;
        };
        let bridge = Arc::clone(&self.bridge);
        cx.spawn(async move |this, cx| {
            let res = bridge
                .resume_session(ResumeSessionRequest {
                    session_id: sid.clone(),
                    prompt: None,
                    binary_override: None,
                })
                .await;
            let _ = this.update(cx, |ws, cx| {
                match res {
                    Ok(_) => {
                        ws.status_notice = Some("已按原模式冷恢复会话。".to_string());
                        ws.refresh_from_db();
                        ws.reload_selected_session_data(cx);
                    }
                    Err(err) => ws.error_notice = Some(format!("冷恢复失败：{err}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_cleanup_worktree(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.selected_session_id.clone() else {
            return;
        };
        self.active_modal = ActiveModal::None;
        let bridge = Arc::clone(&self.bridge);
        cx.spawn(async move |this, cx| {
            let res = bridge.cleanup_session_worktree(sid).await;
            let _ = this.update(cx, |ws, cx| {
                match res {
                    Ok(_) => {
                        ws.error_notice = None;
                        ws.status_notice =
                            Some("已终止进程树、清理 Worktree 并归档会话。".to_string());
                        ws.refresh_from_db();
                        ws.selected_session_id = ws
                            .snapshot
                            .sessions
                            .iter()
                            .find(|s| s.state != SessionState::Archived)
                            .map(|s| s.id.clone());
                        ws.reload_selected_session_data(cx);
                    }
                    Err(err) => ws.error_notice = Some(format!("清理 Worktree 失败：{err}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_cleanup_orphan_worktrees(&mut self, cx: &mut Context<Self>) {
        let orphans = self.snapshot.reconcile_report.orphan_worktrees.clone();
        if orphans.is_empty() {
            return;
        }
        let mut removed = 0usize;
        let mut last_err: Option<String> = None;
        for path in orphans {
            match self.bridge.cleanup_orphan_worktree(&path) {
                Ok(()) => removed += 1,
                Err(err) => last_err = Some(err.to_string()),
            }
        }
        self.refresh_from_db();
        if let Some(err) = last_err {
            self.error_notice = Some(format!("已清理 {removed} 个残留目录，部分失败：{err}"));
        } else {
            self.error_notice = None;
            self.status_notice = Some(format!("已清理 {removed} 个磁盘残留 Worktree 目录。"));
        }
        if self.snapshot.reconcile_report.orphaned_session_ids.is_empty()
            && self.snapshot.reconcile_report.orphan_worktrees.is_empty()
        {
            self.show_orphan_banner = false;
        }
        cx.notify();
    }

    fn load_file_diff(&mut self, rel_path: String, cx: &mut Context<Self>) {
        let Some(ref sid) = self.selected_session_id else {
            return;
        };
        self.selected_diff_path = Some(rel_path.clone());
        match self.bridge.get_session_file_diff(sid, &rel_path, 256 * 1024) {
            Ok(diff) => {
                self.selected_file_diff = Some(diff);
                self.error_notice = None;
            }
            Err(err) => {
                self.error_notice = Some(format!("加载 Diff 失败：{err}"));
            }
        }
        cx.notify();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let is_accel = ks.modifiers.control || ks.modifiers.platform;

        // Global CLI search shortcut (Ctrl+F / Cmd+F)
        if is_accel
            && ks.key.eq_ignore_ascii_case("f")
            && self.active_modal == ActiveModal::None
            && self.active_tab == ActiveTab::Workspace
            && self
                .selected_session()
                .map(|s| s.session_mode == SessionMode::Cli)
                .unwrap_or(false)
        {
            self.focused_input = Some("cli_find");
            cx.notify();
            return;
        }

        // 1. If a text input is focused, route keystrokes & clipboard paste into that field
        if let Some(target) = self.focused_input {
            if ks.key == "escape" {
                self.focused_input = None;
                cx.notify();
                return;
            }
            if is_accel && ks.key.eq_ignore_ascii_case("v") {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let single_line = matches!(
                        target,
                        "project_name" | "project_path" | "session_title" | "cli_find"
                    );
                    let cleaned = if single_line {
                        text.replace(['\r', '\n'], "")
                    } else {
                        text
                    };
                    let buf = match target {
                        "project_name" => &mut self.form_project_name,
                        "project_path" => &mut self.form_project_path,
                        "session_title" => &mut self.form_session_title,
                        "session_prompt" => &mut self.form_session_prompt,
                        "reply_draft" => &mut self.reply_draft,
                        "cli_find" => &mut self.cli_find_query,
                        _ => return,
                    };
                    buf.push_str(&cleaned);
                    cx.notify();
                }
                return;
            }
            if ks.key == "enter" {
                match target {
                    "reply_draft" => self.submit_chat_reply(cx),
                    "project_path" => self.submit_register_project(cx),
                    "session_prompt" => self.submit_create_session(cx),
                    _ => {}
                }
                return;
            }
            let buf = match target {
                "project_name" => &mut self.form_project_name,
                "project_path" => &mut self.form_project_path,
                "session_title" => &mut self.form_session_title,
                "session_prompt" => &mut self.form_session_prompt,
                "reply_draft" => &mut self.reply_draft,
                "cli_find" => &mut self.cli_find_query,
                _ => return,
            };
            if ks.key == "backspace" {
                buf.pop();
            } else if ks.key == "space" {
                buf.push(' ');
            } else if let Some(ref ch) = ks.key_char {
                if !is_accel {
                    buf.push_str(ch);
                }
            }
            cx.notify();
            return;
        }

        // 2. Otherwise, if viewing an active CLI session, forward paste & keystrokes to PTY
        if self.active_modal == ActiveModal::None && self.active_tab == ActiveTab::Workspace {
            if let Some(ref pty) = self.active_pty {
                if is_accel && ks.key.eq_ignore_ascii_case("v") {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        if terminal_view::forward_paste_to_pty(pty, &text) {
                            cx.notify();
                        }
                    }
                    return;
                }
                if terminal_view::forward_key_to_pty(pty, ev) {
                    cx.notify();
                }
            }
        }
    }

    fn render_title_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let summary = self.snapshot.summary();
        div()
            .w_full()
            .h(px(42.))
            .px(px(14.))
            .bg(rgb(0x161b22))
            .border_b_1()
            .border_color(rgba(0xffffff1a))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xf0f6fc))
                            .child("OneRust"),
                    )
                    .child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(99.))
                            .bg(rgba(0x58a6ff22))
                            .text_size(px(11.5))
                            .text_color(rgb(0xa5d6ff))
                            .child(format!(
                                "运行中 {} · 待审批 {} · 待恢复 {}",
                                summary.running_count,
                                summary.waiting_approval_count,
                                summary.orphaned_count
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(action_btn("btn-add-project", "+ 项目", false).on_click(cx.listener(
                        |ws, _, _, cx| {
                            ws.active_modal = ActiveModal::AddProject;
                            ws.focused_input = Some("project_name");
                            ws.error_notice = None;
                            cx.notify();
                        },
                    )))
                    .child(action_btn("btn-new-session", "+ 新建会话", true).on_click(cx.listener(
                        |ws, _, _, cx| {
                            ws.form_session_mode = ws.prefs.default_session_mode;
                            ws.form_sandbox_mode = ws.prefs.default_sandbox_mode.clone();
                            ws.form_approval_policy = ws.prefs.default_approval_policy.clone();
                            ws.active_modal = ActiveModal::NewSession;
                            ws.focused_input = Some("session_title");
                            ws.error_notice = None;
                            cx.notify();
                        },
                    )))
                    .child(action_btn("btn-agent-settings", "Agent 设置", false).on_click(
                        cx.listener(|ws, _, _, cx| {
                            ws.active_modal = ActiveModal::AgentSettings;
                            ws.focused_input = None;
                            ws.trigger_agent_probe(cx);
                            cx.notify();
                        }),
                    ))
                    .child(action_btn("btn-quit", "退出", false).on_click(cx.listener(
                        |ws, _, _, cx| {
                            let (running, waiting) = ws.bridge.active_session_counts();
                            if running + waiting > 0 {
                                ws.active_modal = ActiveModal::ConfirmQuit;
                                cx.notify();
                            } else {
                                ws.bridge.shutdown_all_active();
                                cx.quit();
                            }
                        },
                    ))),
            )
            .into_any_element()
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div()
            .id("live-sidebar")
            .w(px(270.))
            .h_full()
            .bg(rgb(0x12161d))
            .border_r_1()
            .border_color(rgba(0xffffff16))
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .overflow_y_scroll();

        if self.snapshot.projects.is_empty() {
            list = list.child(
                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(rgba(0xffffff08))
                    .text_size(px(12.))
                    .text_color(rgb(0x8b949e))
                    .child("暂无项目，点击右上角“+ 项目”注册本地 Git 仓库。"),
            );
            return list.into_any_element();
        }

        for proj in &self.snapshot.projects {
            let sessions = self.snapshot.sessions_for_project(&proj.id);
            let mut section = div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .px(px(6.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xc9d1d9))
                                .child(proj.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(0x6e7681))
                                .child(proj.default_branch.clone()),
                        ),
                );

            for sess in sessions {
                let selected = self.selected_session_id.as_deref() == Some(sess.id.as_str());
                let pending = self.snapshot.pending_count_for(&sess.id);
                let sid = sess.id.clone();

                let mut row = div()
                    .id(gpui_kit::SharedString::from(format!("sess-{}", sess.id)))
                    .px(px(8.))
                    .py(px(7.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .bg(if selected {
                        rgba(0x58a6ff24)
                    } else {
                        rgba(0xffffff06)
                    })
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        ws.select_session(sid.clone(), cx);
                    }));

                row = row.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(0xf0f6fc))
                                .child(sess.title.clone()),
                        )
                        .child(
                            div()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(rgba(0xffffff14))
                                .text_size(px(10.5))
                                .text_color(rgb(0x8b949e))
                                .child(session_mode_badge(sess.session_mode)),
                        ),
                );

                let meta_text = if pending > 0 {
                    format!(
                        "{} · {} 项待审批 · {}",
                        session_state_label(sess.state),
                        pending,
                        sess.worktree_branch
                    )
                } else {
                    format!(
                        "{} · {}",
                        session_state_label(sess.state),
                        sess.worktree_branch
                    )
                };

                row = row.child(
                    div()
                        .text_size(px(11.))
                        .text_color(if pending > 0 {
                            rgb(0xf2cc60)
                        } else {
                            rgb(0x8b949e)
                        })
                        .child(meta_text),
                );

                section = section.child(row);
            }

            list = list.child(section);
        }

        list.into_any_element()
    }

    fn render_main_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut pane = div()
            .flex_1()
            .h_full()
            .min_w_0()
            .bg(rgb(0x0b0e14))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.));

        if self.show_orphan_banner {
            let orphaned_n = self.snapshot.reconcile_report.orphaned_session_ids.len();
            let stray_n = self.snapshot.reconcile_report.orphan_worktrees.len();
            let first_orphaned = self
                .snapshot
                .reconcile_report
                .orphaned_session_ids
                .first()
                .cloned();

            let mut banner_actions = div().flex().items_center().gap(px(6.));
            if let Some(oid) = first_orphaned {
                banner_actions = banner_actions.child(
                    action_btn("btn-jump-orphan", "查看待恢复会话", false).on_click(cx.listener(
                        move |ws, _, _, cx| {
                            ws.select_session(oid.clone(), cx);
                        },
                    )),
                );
            }
            if stray_n > 0 {
                banner_actions = banner_actions.child(
                    action_btn("btn-clean-orphan-wt", "清理残留 Worktree", true).on_click(
                        cx.listener(|ws, _, _, cx| {
                            ws.trigger_cleanup_orphan_worktrees(cx);
                        }),
                    ),
                );
            }
            banner_actions = banner_actions.child(
                action_btn("btn-dismiss-orphan", "忽略", false).on_click(cx.listener(
                    |ws, _, _, cx| {
                        ws.show_orphan_banner = false;
                        cx.notify();
                    },
                )),
            );

            pane = pane.child(
                div()
                    .w_full()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(6.))
                    .bg(rgba(0xd2992226))
                    .border_1()
                    .border_color(rgba(0xd2992266))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(0xf2cc60))
                            .child(format!(
                                "启动对账提醒：发现 {orphaned_n} 个重启中断会话（已标为待恢复）与 {stray_n} 个磁盘残留 Worktree。"
                            )),
                    )
                    .child(banner_actions),
            );
        }

        if let Some(ref err) = self.error_notice {
            pane = pane.child(
                div()
                    .w_full()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .bg(rgba(0xf8514924))
                    .text_size(px(12.))
                    .text_color(rgb(0xff7b72))
                    .child(err.clone()),
            );
        } else if let Some(ref info) = self.status_notice {
            pane = pane.child(
                div()
                    .w_full()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .bg(rgba(0x3fb95020))
                    .text_size(px(12.))
                    .text_color(rgb(0x7ee787))
                    .child(info.clone()),
            );
        }

        let Some(sess) = self.selected_session().cloned() else {
            pane = pane.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(rgb(0x8b949e))
                    .child("请选择左侧会话，或点击右上角“+ 新建会话”开始工作。"),
            );
            return pane.into_any_element();
        };

        // Session header bar
        let can_interrupt = matches!(
            sess.state,
            SessionState::Starting | SessionState::Running | SessionState::WaitingApproval
        );
        let can_resume = matches!(
            sess.state,
            SessionState::Orphaned
                | SessionState::Cancelled
                | SessionState::Failed
                | SessionState::Completed
        );

        let mut header_actions = div().flex().items_center().gap(px(6.));
        header_actions = header_actions
            .child(
                action_btn("tab-workspace", "工作区", self.active_tab == ActiveTab::Workspace)
                    .on_click(cx.listener(|ws, _, _, cx| {
                        ws.active_tab = ActiveTab::Workspace;
                        cx.notify();
                    })),
            )
            .child(
                action_btn("tab-diff", "文件与 Diff", self.active_tab == ActiveTab::FilesDiff)
                    .on_click(cx.listener(|ws, _, _, cx| {
                        ws.active_tab = ActiveTab::FilesDiff;
                        ws.refresh_selected_diff();
                        cx.notify();
                    })),
            );

        if can_interrupt {
            header_actions = header_actions.child(
                action_btn("btn-interrupt", "停止/中断", false).on_click(cx.listener(
                    |ws, _, _, cx| {
                        ws.trigger_interrupt(cx);
                    },
                )),
            );
        }
        if can_resume {
            header_actions = header_actions.child(
                action_btn("btn-resume", "冷恢复会话", true).on_click(cx.listener(|ws, _, _, cx| {
                    ws.trigger_cold_resume(cx);
                })),
            );
        }
        if sess.state != SessionState::Archived {
            header_actions = header_actions.child(
                action_btn("btn-cleanup-wt", "清理 Worktree", false).on_click(cx.listener(
                    |ws, _, _, cx| {
                        ws.active_modal = ActiveModal::ConfirmCleanupWorktree;
                        ws.focused_input = None;
                        cx.notify();
                    },
                )),
            );
        }

        pane = pane.child(
            div()
                .w_full()
                .pb(px(8.))
                .border_b_1()
                .border_color(rgba(0xffffff16))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xf0f6fc))
                                .child(format!(
                                    "{}  [{} · {}]",
                                    sess.title,
                                    session_mode_badge(sess.session_mode),
                                    session_state_label(sess.state)
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgb(0x8b949e))
                                .child(format!("分支 {} · {}", sess.worktree_branch, sess.worktree_path)),
                        ),
                )
                .child(header_actions),
        );

        match self.active_tab {
            ActiveTab::FilesDiff => pane = pane.child(self.render_files_diff_tab(&sess, cx)),
            ActiveTab::Workspace => match sess.session_mode {
                SessionMode::Chat => pane = pane.child(self.render_chat_workspace(&sess, cx)),
                SessionMode::Cli => pane = pane.child(self.render_cli_workspace(&sess, cx)),
            },
        }

        pane.into_any_element()
    }

    fn render_chat_workspace(&self, sess: &SessionRecord, cx: &mut Context<Self>) -> AnyElement {
        let timeline = fold_chat_timeline(&self.selected_session_events);
        let pending = self
            .snapshot
            .pending_approvals
            .get(&sess.id)
            .cloned()
            .unwrap_or_default();

        let mut scroll = div()
            .id("live-chat-timeline")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(8.));

        if timeline.is_empty() {
            scroll = scroll.child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(0x8b949e))
                    .child("会话已就绪，输入任务消息即可开始多轮协作。"),
            );
        }

        for item in timeline {
            scroll = scroll.child(
                div()
                    .w_full()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(if item.role == "error" {
                        rgba(0xf851491c)
                    } else if item.role == "warning" {
                        rgba(0xd299221c)
                    } else {
                        rgba(0xffffff08)
                    })
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xa5d6ff))
                            .child(item.title),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(0xe6edf3))
                            .child(item.body),
                    ),
            );
        }

        // Inline structured approval cards
        for appr in pending {
            let sid_allow = sess.id.clone();
            let aid_allow = appr.id.clone();
            let sid_deny = sess.id.clone();
            let aid_deny = appr.id.clone();
            let kind_str = match appr.kind {
                ApprovalKind::Command => "命令执行审批",
                ApprovalKind::Patch => "文件补丁审批",
            };
            let scope_badge = if appr.mobile_eligible {
                "完整作用域"
            } else {
                "字段不完整 · 仅限桌面端审查"
            };

            scroll = scroll.child(
                div()
                    .w_full()
                    .p(px(12.))
                    .rounded(px(8.))
                    .bg(rgba(0xd299221f))
                    .border_1()
                    .border_color(rgba(0xd2992288))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xf2cc60))
                            .child(format!("{kind_str} · {scope_badge}")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(0xf0f6fc))
                            .child(appr.summary.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                action_btn(
                                    gpui_kit::SharedString::from(format!("allow-{}", appr.id)),
                                    "允许一次",
                                    true,
                                )
                                .on_click(cx.listener(move |ws, _, _, cx| {
                                    ws.submit_approval_decision(
                                        sid_allow.clone(),
                                        aid_allow.clone(),
                                        ApprovalDecision::AllowOnce,
                                        cx,
                                    );
                                })),
                            )
                            .child(
                                action_btn(
                                    gpui_kit::SharedString::from(format!("deny-{}", appr.id)),
                                    "拒绝",
                                    false,
                                )
                                .on_click(cx.listener(move |ws, _, _, cx| {
                                    ws.submit_approval_decision(
                                        sid_deny.clone(),
                                        aid_deny.clone(),
                                        ApprovalDecision::Deny,
                                        cx,
                                    );
                                })),
                            ),
                    ),
            );
        }

        let input_focused = self.focused_input == Some("reply_draft");
        let composer = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .id("chat-reply-input")
                    .flex_1()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(6.))
                    .bg(rgb(0x161b22))
                    .border_1()
                    .border_color(if input_focused {
                        rgb(0x58a6ff)
                    } else {
                        rgba(0xffffff22)
                    })
                    .text_size(px(12.5))
                    .text_color(if self.reply_draft.is_empty() {
                        rgb(0x6e7681)
                    } else {
                        rgb(0xf0f6fc)
                    })
                    .on_click(cx.listener(|ws, _, _, cx| {
                        ws.focused_input = Some("reply_draft");
                        cx.notify();
                    }))
                    .child(if self.reply_draft.is_empty() {
                        "输入追问内容（支持 Ctrl+V 粘贴，回车发送）...".to_string()
                    } else {
                        self.reply_draft.clone()
                    }),
            )
            .child(action_btn("btn-send-reply", "发送", true).on_click(cx.listener(
                |ws, _, _, cx| {
                    ws.submit_chat_reply(cx);
                },
            )));

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(scroll)
            .child(composer)
            .into_any_element()
    }

    fn render_cli_workspace(&self, _sess: &SessionRecord, cx: &mut Context<Self>) -> AnyElement {
        let alive = self
            .active_pty
            .as_ref()
            .map(|p| p.is_alive())
            .unwrap_or(false);
        let find_focused = self.focused_input == Some("cli_find");

        let toolbar = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(terminal_view::render_cli_mode_banner(
                self.pty_snapshot.cols,
                self.pty_snapshot.rows,
                alive,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(action_btn("btn-cli-ctrl-c", "Ctrl+C", false).on_click(cx.listener(
                        |ws, _, _, cx| {
                            if let Some(ref pty) = ws.active_pty {
                                match pty.send_interrupt() {
                                    Ok(()) => {
                                        ws.status_notice = Some("已向终端发送 Ctrl+C。".to_string());
                                    }
                                    Err(err) => {
                                        ws.error_notice = Some(format!("发送 Ctrl+C 失败：{err}"));
                                    }
                                }
                                cx.notify();
                            }
                        },
                    )))
                    .child(action_btn("btn-cli-copy", "复制输出", false).on_click(cx.listener(
                        |ws, _, _, cx| {
                            let plain = terminal_view::viewport_plain_text(&ws.pty_snapshot);
                            cx.write_to_clipboard(ClipboardItem::new_string(plain));
                            ws.status_notice = Some("已复制当前终端可视区文本。".to_string());
                            cx.notify();
                        },
                    )))
                    .child(action_btn("btn-cli-clear", "清空视图", false).on_click(cx.listener(
                        |ws, _, _, cx| {
                            ws.cli_find_query.clear();
                            if let Some(ref pty) = ws.active_pty {
                                let _ = pty.write_bytes(b"\x0c");
                            }
                            ws.status_notice = Some("已发送清屏指令并清空查找关键字。".to_string());
                            cx.notify();
                        },
                    )))
                    .child(
                        div()
                            .id("cli-find-input")
                            .w(px(190.))
                            .px(px(8.))
                            .py(px(5.))
                            .rounded(px(6.))
                            .bg(rgb(0x161b22))
                            .border_1()
                            .border_color(if find_focused {
                                rgb(0x58a6ff)
                            } else {
                                rgba(0xffffff22)
                            })
                            .text_size(px(11.5))
                            .text_color(if self.cli_find_query.is_empty() {
                                rgb(0x6e7681)
                            } else {
                                rgb(0xf0f6fc)
                            })
                            .on_click(cx.listener(|ws, _, _, cx| {
                                ws.focused_input = Some("cli_find");
                                cx.notify();
                            }))
                            .child(if self.cli_find_query.is_empty() {
                                "终端查找 (Ctrl+F)...".to_string()
                            } else {
                                self.cli_find_query.clone()
                            }),
                    ),
            );

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(toolbar)
            .child(
                terminal_view::render_terminal_surface(
                    &self.pty_snapshot,
                    &self.cli_find_query,
                    alive,
                )
                .on_click(cx.listener(|ws, _, _, cx| {
                    ws.focused_input = None;
                    cx.notify();
                })),
            )
            .into_any_element()
    }

    fn render_files_diff_tab(&self, sess: &SessionRecord, cx: &mut Context<Self>) -> AnyElement {
        let wt_path = sess.worktree_path.clone();
        let diff_toolbar = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0x8b949e))
                    .child(format!("共 {} 个变更文件", self.session_changes.len())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(action_btn("btn-refresh-diff", "刷新 Diff", false).on_click(
                        cx.listener(|ws, _, _, cx| {
                            ws.refresh_selected_diff();
                            ws.status_notice = Some("已刷新 Worktree 变更列表。".to_string());
                            cx.notify();
                        }),
                    ))
                    .child(action_btn("btn-open-wt-dir", "打开目录", false).on_click(
                        cx.listener(move |ws, _, _, cx| {
                            match RuntimeBridge::open_in_file_manager(Path::new(&wt_path)) {
                                Ok(()) => {
                                    ws.status_notice = Some("已在文件管理器中打开 Worktree 目录。".to_string());
                                }
                                Err(err) => {
                                    ws.error_notice = Some(format!("打开目录失败：{err}"));
                                }
                            }
                            cx.notify();
                        }),
                    )),
            );

        let mut left = div()
            .id("live-diff-list")
            .w(px(260.))
            .h_full()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(rgba(0xffffff16))
            .pr(px(10.))
            .flex()
            .flex_col()
            .gap(px(4.));

        if self.session_changes.is_empty() {
            left = left.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(0x8b949e))
                    .child("当前 Worktree 暂无文件变更。"),
            );
        } else {
            for ch in &self.session_changes {
                let rel = ch.path.clone();
                let selected = self.selected_diff_path.as_deref() == Some(ch.path.as_str());
                left = left.child(
                    div()
                        .id(gpui_kit::SharedString::from(format!("chg-{}", ch.path)))
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(5.))
                        .cursor_pointer()
                        .bg(if selected {
                            rgba(0x58a6ff24)
                        } else {
                            rgba(0xffffff06)
                        })
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            ws.load_file_diff(rel.clone(), cx);
                        }))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(0xe6edf3))
                                .child(ch.path.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(0x8b949e))
                                .child(format!("+{} / -{}", ch.additions, ch.deletions)),
                        ),
                );
            }
        }

        let right = div()
            .id("live-diff-viewer")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .pl(px(10.))
            .text_size(px(12.))
            .text_color(rgb(0xe6edf3))
            .child(match &self.selected_file_diff {
                Some(fd) => {
                    if fd.truncated {
                        format!("{}\n\n[内容已截断]", fd.diff)
                    } else {
                        fd.diff.clone()
                    }
                }
                None => "点击左侧变更文件查看统一 Diff。".to_string(),
            });

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(diff_toolbar)
            .child(div().flex_1().min_h_0().flex().child(left).child(right))
            .into_any_element()
    }

    fn render_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.active_modal == ActiveModal::None {
            return None;
        }

        let body = match self.active_modal {
            ActiveModal::AddProject => div()
                .w(px(460.))
                .p(px(18.))
                .rounded(px(10.))
                .bg(rgb(0x161b22))
                .border_1()
                .border_color(rgba(0xffffff22))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xf0f6fc))
                        .child("注册本地 Git 项目"),
                )
                .child(
                    text_field_box(
                        "input-project-name",
                        "项目名称",
                        &self.form_project_name,
                        self.focused_input == Some("project_name"),
                    )
                    .on_click(cx.listener(|ws, _, _, cx| {
                        ws.focused_input = Some("project_name");
                        cx.notify();
                    })),
                )
                .child(
                    text_field_box(
                        "input-project-path",
                        "本地 Git 仓库路径（支持 Ctrl+V 粘贴，例如 C:\\code\\my-repo）",
                        &self.form_project_path,
                        self.focused_input == Some("project_path"),
                    )
                    .on_click(cx.listener(|ws, _, _, cx| {
                        ws.focused_input = Some("project_path");
                        cx.notify();
                    })),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(action_btn("cancel-proj", "取消", false).on_click(cx.listener(
                            |ws, _, _, cx| {
                                ws.active_modal = ActiveModal::None;
                                ws.focused_input = None;
                                cx.notify();
                            },
                        )))
                        .child(action_btn("confirm-proj", "注册项目", true).on_click(cx.listener(
                            |ws, _, _, cx| {
                                ws.submit_register_project(cx);
                            },
                        ))),
                ),
            ActiveModal::NewSession => {
                let mut proj_row = div().flex().flex_wrap().items_center().gap(px(6.));
                if self.snapshot.projects.is_empty() {
                    proj_row = proj_row.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(0xff7b72))
                            .child("尚未注册项目，请先点击右上角“+ 项目”。"),
                    );
                } else {
                    for p in &self.snapshot.projects {
                        let pid = p.id.clone();
                        let active = self.form_session_project_id.as_deref() == Some(p.id.as_str());
                        proj_row = proj_row.child(
                            div()
                                .id(gpui_kit::SharedString::from(format!("pick-proj-{}", p.id)))
                                .px(px(10.))
                                .py(px(4.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .bg(if active {
                                    rgb(0x1f6feb)
                                } else {
                                    rgba(0xffffff12)
                                })
                                .text_size(px(12.))
                                .text_color(rgb(0xf0f6fc))
                                .on_click(cx.listener(move |ws, _, _, cx| {
                                    ws.form_session_project_id = Some(pid.clone());
                                    cx.notify();
                                }))
                                .child(p.name.clone()),
                        );
                    }
                }

                div()
                    .w(px(540.))
                    .p(px(18.))
                    .rounded(px(10.))
                    .bg(rgb(0x161b22))
                    .border_1()
                    .border_color(rgba(0xffffff22))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xf0f6fc))
                            .child("新建会话（独立 Git Worktree 隔离）"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(0x8b949e))
                            .child("目标项目"),
                    )
                    .child(proj_row)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                action_btn(
                                    "mode-chat",
                                    "聊天模式 (App Server)",
                                    self.form_session_mode == SessionMode::Chat,
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.form_session_mode = SessionMode::Chat;
                                    cx.notify();
                                })),
                            )
                            .child(
                                action_btn(
                                    "mode-cli",
                                    "CLI 模式 (终端 TUI)",
                                    self.form_session_mode == SessionMode::Cli,
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.form_session_mode = SessionMode::Cli;
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(0x8b949e))
                                    .child("沙箱："),
                            )
                            .child(
                                action_btn(
                                    "sb-write",
                                    "workspace-write",
                                    self.form_sandbox_mode == "workspace-write",
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.form_sandbox_mode = "workspace-write".to_string();
                                    cx.notify();
                                })),
                            )
                            .child(
                                action_btn(
                                    "sb-ro",
                                    "read-only",
                                    self.form_sandbox_mode == "read-only",
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.form_sandbox_mode = "read-only".to_string();
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(0x8b949e))
                                    .child("审批："),
                            )
                            .child(
                                action_btn(
                                    "ap-req",
                                    "on-request",
                                    self.form_approval_policy == "on-request",
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.form_approval_policy = "on-request".to_string();
                                    cx.notify();
                                })),
                            )
                            .child(
                                action_btn(
                                    "ap-never",
                                    "never",
                                    self.form_approval_policy == "never",
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.form_approval_policy = "never".to_string();
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(0x8b949e))
                            .child("说明：会话创建后模式锁定，不支持中途切换。"),
                    )
                    .child(
                        text_field_box(
                            "input-sess-title",
                            "会话标题（可选）",
                            &self.form_session_title,
                            self.focused_input == Some("session_title"),
                        )
                        .on_click(cx.listener(|ws, _, _, cx| {
                            ws.focused_input = Some("session_title");
                            cx.notify();
                        })),
                    )
                    .child(
                        text_field_box(
                            "input-sess-prompt",
                            "初始任务 Prompt（可选，支持 Ctrl+V 粘贴）",
                            &self.form_session_prompt,
                            self.focused_input == Some("session_prompt"),
                        )
                        .on_click(cx.listener(|ws, _, _, cx| {
                            ws.focused_input = Some("session_prompt");
                            cx.notify();
                        })),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(action_btn("cancel-sess", "取消", false).on_click(cx.listener(
                                |ws, _, _, cx| {
                                    ws.active_modal = ActiveModal::None;
                                    ws.focused_input = None;
                                    cx.notify();
                                },
                            )))
                            .child(action_btn("confirm-sess", "创建并启动", true).on_click(
                                cx.listener(|ws, _, _, cx| {
                                    ws.submit_create_session(cx);
                                }),
                            )),
                    )
            }
            ActiveModal::AgentSettings => {
                let probe_summary = match &self.codex_probe {
                    Some(p) => format!(
                        "路径：{:?}\n版本：{}\n认证：{}\nHooks：{}",
                        p.binary_path,
                        p.version.as_deref().unwrap_or("未检测到"),
                        if p.authenticated { "已配置" } else { "未检测到认证" },
                        if p.hooks_ready { "就绪" } else { "不可用" },
                    ),
                    None => "正在探测本机 Codex CLI...".to_string(),
                };
                div()
                    .w(px(500.))
                    .p(px(18.))
                    .rounded(px(10.))
                    .bg(rgb(0x161b22))
                    .border_1()
                    .border_color(rgba(0xffffff22))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xf0f6fc))
                            .child("Agent 驱动与默认偏好设置（自动持久化）"),
                    )
                    .child(
                        div()
                            .p(px(10.))
                            .rounded(px(6.))
                            .bg(rgba(0xffffff08))
                            .text_size(px(12.))
                            .text_color(rgb(0xc9d1d9))
                            .child(probe_summary),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                action_btn(
                                    "def-chat",
                                    "默认：聊天模式",
                                    self.prefs.default_session_mode == SessionMode::Chat,
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.prefs.default_session_mode = SessionMode::Chat;
                                    ws.persist_prefs();
                                    cx.notify();
                                })),
                            )
                            .child(
                                action_btn(
                                    "def-cli",
                                    "默认：CLI 模式",
                                    self.prefs.default_session_mode == SessionMode::Cli,
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.prefs.default_session_mode = SessionMode::Cli;
                                    ws.persist_prefs();
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(0x8b949e))
                                    .child("默认沙箱："),
                            )
                            .child(
                                action_btn(
                                    "def-sb-write",
                                    "workspace-write",
                                    self.prefs.default_sandbox_mode == "workspace-write",
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.prefs.default_sandbox_mode = "workspace-write".to_string();
                                    ws.persist_prefs();
                                    cx.notify();
                                })),
                            )
                            .child(
                                action_btn(
                                    "def-sb-ro",
                                    "read-only",
                                    self.prefs.default_sandbox_mode == "read-only",
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.prefs.default_sandbox_mode = "read-only".to_string();
                                    ws.persist_prefs();
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(0x8b949e))
                                    .child("默认审批："),
                            )
                            .child(
                                action_btn(
                                    "def-ap-req",
                                    "on-request",
                                    self.prefs.default_approval_policy == "on-request",
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.prefs.default_approval_policy = "on-request".to_string();
                                    ws.persist_prefs();
                                    cx.notify();
                                })),
                            )
                            .child(
                                action_btn(
                                    "def-ap-never",
                                    "never",
                                    self.prefs.default_approval_policy == "never",
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.prefs.default_approval_policy = "never".to_string();
                                    ws.persist_prefs();
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(0x8b949e))
                                    .child("关闭窗口隐藏托盘提示："),
                            )
                            .child(
                                action_btn(
                                    "toggle-tray-notice",
                                    if self.prefs.hide_to_tray_notice_shown {
                                        "已关闭（点击重置提示）"
                                    } else {
                                        "已开启（首次隐藏时提示）"
                                    },
                                    !self.prefs.hide_to_tray_notice_shown,
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.prefs.hide_to_tray_notice_shown =
                                        !ws.prefs.hide_to_tray_notice_shown;
                                    ws.persist_prefs();
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(0x8b949e))
                            .child("Claude Code / OpenCode 驱动：即将支持（复用统一 one-agents 驱动注册表）。"),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(action_btn("reprobe-agent", "重新检测", false).on_click(
                                cx.listener(|ws, _, _, cx| {
                                    ws.trigger_agent_probe(cx);
                                }),
                            ))
                            .child(action_btn("close-agent-settings", "关闭", true).on_click(
                                cx.listener(|ws, _, _, cx| {
                                    ws.active_modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            )),
                    )
            }
            ActiveModal::ConfirmCleanupWorktree => {
                let (title, branch, path) = self
                    .selected_session()
                    .map(|s| {
                        (
                            s.title.clone(),
                            s.worktree_branch.clone(),
                            s.worktree_path.clone(),
                        )
                    })
                    .unwrap_or_default();
                div()
                    .w(px(460.))
                    .p(px(18.))
                    .rounded(px(10.))
                    .bg(rgb(0x161b22))
                    .border_1()
                    .border_color(rgba(0xf8514966))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xff7b72))
                            .child("确认清理 Worktree 并归档会话？"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(0xe6edf3))
                            .child(format!(
                                "会话：{title}\n分支：{branch}\n目录：{path}\n\n此操作将终止关联子进程、删除隔离 Worktree 及其未提交变更，并将该会话归档（历史记录保留只读）。"
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(action_btn("cancel-cleanup-wt", "取消", false).on_click(
                                cx.listener(|ws, _, _, cx| {
                                    ws.active_modal = ActiveModal::None;
                                    cx.notify();
                                }),
                            ))
                            .child(action_btn("confirm-cleanup-wt", "确认清理并归档", true).on_click(
                                cx.listener(|ws, _, _, cx| {
                                    ws.trigger_cleanup_worktree(cx);
                                }),
                            )),
                    )
            }
            ActiveModal::ConfirmQuit => {
                let (running, waiting) = self.bridge.active_session_counts();
                let active_titles: Vec<String> = self
                    .snapshot
                    .sessions
                    .iter()
                    .filter(|s| {
                        matches!(
                            s.state,
                            SessionState::Starting
                                | SessionState::Running
                                | SessionState::WaitingApproval
                                | SessionState::WaitingReply
                        )
                    })
                    .map(|s| format!("• [{}] {} ({})", s.session_mode.as_str(), s.title, s.state.as_str()))
                    .collect();
                let shown_count = active_titles.len().min(5);
                let extra_count = active_titles.len().saturating_sub(shown_count);
                let is_quitting = self.is_quitting;

                let mut active_list = div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .p(px(8.))
                    .rounded(px(6.))
                    .bg(rgb(0x0d1117))
                    .border_1()
                    .border_color(rgba(0xffffff14));
                for line in active_titles.iter().take(shown_count) {
                    active_list = active_list.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(0xc9d1d9))
                            .child(line.clone()),
                    );
                }
                if extra_count > 0 {
                    active_list = active_list.child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(0x8b949e))
                            .child(format!("… 以及另外 {extra_count} 个活跃会话")),
                    );
                }

                div()
                    .w(px(460.))
                    .p(px(18.))
                    .rounded(px(10.))
                    .bg(rgb(0x161b22))
                    .border_1()
                    .border_color(rgba(0xf8514966))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xff7b72))
                            .child("确认退出 OneRust？"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(0xe6edf3))
                            .child(format!(
                                "当前仍有 {running} 个运行中、{waiting} 个待处理会话。确认退出将优雅中断并关闭全部关联子进程。"
                            )),
                    )
                    .when(!active_titles.is_empty(), |el| el.child(active_list))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(action_btn("cancel-quit", "保持托盘运行", false).on_click(
                                cx.listener(|ws, _, _, cx| {
                                    if !ws.is_quitting {
                                        ws.active_modal = ActiveModal::None;
                                        cx.notify();
                                    }
                                }),
                            ))
                            .child(
                                action_btn(
                                    "confirm-quit",
                                    if is_quitting {
                                        "正在回收子进程…"
                                    } else {
                                        "确认中断并退出"
                                    },
                                    true,
                                )
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    if ws.is_quitting {
                                        return;
                                    }
                                    ws.is_quitting = true;
                                    cx.notify();
                                    let bridge = Arc::clone(&ws.bridge);
                                    cx.spawn(async move |_, cx| {
                                        let _ = bridge.shutdown_all_async().await;
                                        let _ = cx.update(|cx| cx.quit());
                                    })
                                    .detach();
                                })),
                            ),
                    )
            }
            ActiveModal::None => unreachable!(),
        };

        Some(
            div()
                .absolute()
                .inset_0()
                .bg(rgba(0x00000088))
                .flex()
                .items_center()
                .justify_center()
                .child(body)
                .into_any_element(),
        )
    }
}

impl Render for LiveWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_window_title("OneRust");

        // Sync active CLI PTY dimensions when window bounds change
        if self.active_tab == ActiveTab::Workspace {
            if let Some(ref pty) = self.active_pty {
                let vp = window.viewport_size();
                let approx_w = (f32::from(vp.width) - 270.0 - 28.0).max(320.0);
                let approx_h = (f32::from(vp.height) - 42.0 - 150.0).max(200.0);
                let grid = terminal_view::estimate_terminal_grid(approx_w, approx_h);
                if self.last_pty_grid != Some(grid) {
                    let _ = pty.resize(grid.0, grid.1);
                    self.last_pty_grid = Some(grid);
                }
            }
        }

        let mut root = div()
            .id("live-workspace-root")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::handle_key_down))
            .relative()
            .size_full()
            .bg(rgb(0x0b0e14))
            .flex()
            .flex_col()
            .child(self.render_title_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .child(self.render_sidebar(cx))
                    .child(self.render_main_pane(cx)),
            );

        if let Some(modal) = self.render_modal(cx) {
            root = root.child(modal);
        }

        root
    }
}

fn action_btn(
    id: impl Into<gpui_kit::SharedString>,
    label: &'static str,
    primary: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id.into())
        .px(px(10.))
        .py(px(5.))
        .rounded(px(6.))
        .cursor_pointer()
        .bg(if primary {
            rgb(0x238636)
        } else {
            rgba(0xffffff14)
        })
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(0xf0f6fc))
        .child(label)
}

fn text_field_box(
    id: &'static str,
    placeholder: &'static str,
    value: &str,
    focused: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .w_full()
        .px(px(10.))
        .py(px(8.))
        .rounded(px(6.))
        .bg(rgb(0x0d1117))
        .border_1()
        .border_color(if focused {
            rgb(0x58a6ff)
        } else {
            rgba(0xffffff22)
        })
        .text_size(px(12.5))
        .text_color(if value.is_empty() {
            rgb(0x6e7681)
        } else {
            rgb(0xf0f6fc)
        })
        .child(if value.is_empty() {
            placeholder.to_string()
        } else {
            value.to_string()
        })
}
