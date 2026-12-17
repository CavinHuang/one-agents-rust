//! Local interaction model. No command, project path or agent request is executed.
use super::*;
use crate::placeholder::Project;
use crate::shell::widgets::ui;
use gpui_kit::{
    ClipboardItem, Div, ElementId, FontWeight,
    component::input::{Input, InputEvent, InputState},
    rgb, rgba,
};

pub(super) type Ctx<'a> = Context<'a, AppShell>;
pub(super) const MODES: [&str; 3] = ["Auto", "Plan", "Ask"];
pub(super) type Location = (usize, usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Panel {
    Project,
    Companion(super::companion::Page),
    ReplacePrompt(usize),
    Paste,
    ImagePreview(Option<usize>, usize),
    Link,
    DiscardEdit(bool),
    Conflict(bool),
    FileMenu(usize),
    ClearHistory,
    Shortcuts,
    Mode,
    Wheel(usize),
    Checklist,
    Prompts,
    Resources,
    Rename,
    Timeline,
    Document,
    Review,
    Handoff,
    Guide,
    Recent,
    Connection(usize),
    PickAccount(usize, usize),
    Diagnostics,
    Update,
    Telemetry,
    HistoryList,
    Pricing,
    FileInfo,
    DropBlocked,
    Samples,
}
#[derive(Default)]
pub(super) struct Workbench {
    pub probe: Option<gpui_kit::Task<()>>,
    pub guide_theme: bool,
    pub plugin_return: Option<settings::Tab>,
    pub update: super::details::Update,
    pub return_to_update: bool,
    pub update_task: Option<gpui_kit::Task<()>>,
    pub profile_backup: Option<(Option<usize>, Profile)>,
    pub permissions: [u8; 2],
    pub drop_source: String,
    pub background: Option<usize>,
    pub rendered_locale: Option<Locale>,
    pub stage: super::setup::Stage,
    pub handoff: Option<super::continuation::PendingHandoff>,
    pub install_progress: u8,
    pub install_task: Option<gpui_kit::Task<()>>,
    pub retry_after_settings: Option<(usize, String)>,
    pub preview: Option<usize>,

    pub refocus: bool,
    pub paste: String,
    pub links: Vec<String>,
    pub selection: super::terminal_selection::Selection,
    pub terminal_scroll: gpui_kit::ScrollHandle,
    pub panel: Option<Panel>,
    pub anchor: (f32, f32),
    pub agent: usize,
    pub option: usize,
    pub expanded: Option<usize>,
    pub field: Option<Field>,
    pub terminal: Option<Field>,
    pub find: Option<super::terminal_find::FindBar>,
    pub previous: Option<Location>,
    pub closed: Vec<(String, Session)>,
    pub hidden: bool,
    pub steps: [bool; 4],
    pub dashboard: super::dashboard::Dashboard,
    pub files: super::files::Files,
    pub editors: std::collections::HashMap<String, super::files::Draft>,
    pub message: Option<String>,
    pub accounts: Vec<Profile>,
    pub backups: [usize; 6],
    pub installed: [bool; 6],
    pub synced: [bool; 6],
    pub proxy_fields: [String; 2],
}
#[derive(Clone, Debug)]
pub(super) struct Profile {
    pub tool: usize,
    pub alias: String,
    pub label: String,
    pub directory: String,
    pub expose: bool,
    pub signed_in: bool,
}
impl Profile {
    pub fn display(&self) -> &str {
        if self.label.is_empty() {
            &self.alias
        } else {
            &self.label
        }
    }
}
pub(super) struct Field {
    pub input: Entity<InputState>,
    _events: Subscription,
}
impl Field {
    pub fn new(
        value: &str,
        hint: &str,
        focus: bool,
        window: &mut Window,
        cx: &mut Ctx,
        submit: fn(&mut AppShell, &mut Window, &mut Ctx),
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(hint.to_string())
                .default_value(value.to_string())
        });
        if focus {
            input.update(cx, |state, cx| state.focus(window, cx));
        }
        let events = cx.subscribe_in(&input, window, move |this, field, event, window, cx| {
            if matches!(event, InputEvent::Change)
                && this.ui.terminal.as_ref().is_some_and(|f| f.input == *field)
            {
                let (pi, si) = this.data.focused;
                this.ui.selection.clear();
                this.data.projects[pi].sessions[si].draft = field.read(cx).value().to_string();
            }
            if let InputEvent::PressEnter { shift, .. } = event {
                if *shift
                    && this
                        .ui
                        .find
                        .as_ref()
                        .is_some_and(|bar| bar.field.input == *field)
                {
                    this.find_next(true, cx)
                } else {
                    submit(this, window, cx)
                }
            }
            cx.notify();
        });
        Self {
            input,
            _events: events,
        }
    }
    pub fn set_hint(&self, key: &'static str, w: &mut Window, c: &mut Ctx) {
        self.input
            .update(c, |i, c| i.set_placeholder(tr(key), w, c));
    }
    pub fn text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }
    pub fn render(&self) -> Input {
        Input::new(&self.input).appearance(false).p_0()
    }
}
/// Plain labels come from the built-in, static rust-i18n tables. Use
/// t! directly for messages that need interpolation.
pub(super) fn tr(key: &'static str) -> &'static str {
    match rust_i18n::t!(key) {
        std::borrow::Cow::Borrowed(label) => label,
        std::borrow::Cow::Owned(_) => key,
    }
}
pub(super) fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}
pub(super) fn row() -> Div {
    div().flex().items_center()
}
pub(super) fn col() -> Div {
    div().flex().flex_col()
}
pub(super) fn spacer() -> Div {
    div().flex_1()
}
pub(super) fn txt(value: impl Into<String>, size: f32, hex: u32) -> Div {
    div()
        .text_size(ui(size))
        .line_height(ui(size * 1.4))
        .text_color(rgb(hex))
        .child(value.into())
}
pub(super) fn bold(value: impl Into<String>, size: f32) -> Div {
    txt(value, size, 0xf5f5fa).font_weight(FontWeight::SEMIBOLD)
}
pub(super) fn muted(value: impl Into<String>) -> Div {
    txt(value, 11.5, 0xb7b8c6)
}
pub(super) fn frame() -> Div {
    col()
        .border_1()
        .border_color(rgba(0xffffff18))
        .rounded(ui(10.))
        .bg(rgba(0xffffff03))
}
pub(super) fn click(
    base: Div,
    id: impl Into<ElementId>,
    cx: &Ctx,
    action: impl Fn(&mut AppShell, &mut Window, &mut Ctx) + 'static,
) -> AnyElement {
    interactive(base, id, cx, None, action)
}
pub(super) fn interactive(
    base: Div,
    id: impl Into<ElementId>,
    cx: &Ctx,
    hint: Option<String>,
    action: impl Fn(&mut AppShell, &mut Window, &mut Ctx) + 'static,
) -> AnyElement {
    base.id(id)
        .when_some(hint, |el, hint| {
            el.tooltip(move |w, c| {
                gpui_kit::component::tooltip::Tooltip::new(hint.clone()).build(w, c)
            })
        })
        .cursor_pointer()
        .hover(|el| el.bg(rgba(0xc8a8ff2e)))
        .on_click(cx.listener(move |this, _, w, c| {
            c.stop_propagation();
            action(this, w, c);
            c.notify()
        }))
        .test_support()
        .into_any_element()
}
pub(super) fn button(
    id: impl Into<ElementId>,
    text: impl Into<String>,
    active: bool,
    cx: &Ctx,
    action: impl Fn(&mut AppShell, &mut Window, &mut Ctx) + 'static,
) -> AnyElement {
    click(
        row()
            .justify_center()
            .h(ui(28.))
            .px(ui(9.))
            .rounded(ui(6.))
            .border_1()
            .border_color(if active {
                rgba(0xcaa5ff69)
            } else {
                rgba(0xffffff15)
            })
            .bg(if active {
                rgba(0xcaa5ff42)
            } else {
                rgba(0xffffff07)
            })
            .child(txt(text, 12., if active { 0xffffff } else { 0xcacbd8 }).whitespace_nowrap()),
        id,
        cx,
        action,
    )
}
pub(super) fn copy(value: String, cx: &mut Ctx) {
    cx.write_to_clipboard(ClipboardItem::new_string(value));
}
impl Workbench {
    pub fn refresh_placeholders(&self, w: &mut Window, c: &mut Ctx) {
        self.dashboard.refresh_language(w, c);
        if let Some(terminal) = &self.terminal {
            terminal.set_hint("ui.enter_a_task_and_press_return", w, c)
        }
        if let Some(find) = &self.find {
            find.field.set_hint("terminal.find_placeholder", w, c)
        }
        if let Some(find) = &self.files.search {
            find.set_hint("ui.find_in_document", w, c)
        }
        if let Some(f) = &self.field {
            let key = match self.panel {
                Some(Panel::Project) if self.option == 3 => "terminal.directory",
                Some(Panel::Guide) => "terminal.directory",
                Some(Panel::Project) => "ui.project_name_e_g_my_app",
                Some(Panel::Rename) => "terminal.rename_hint",
                Some(Panel::Review) => "ui.what_should_the_reviewer_focus_on",
                Some(Panel::Handoff) => "ui.goal_for_the_next_stage",
                _ => return,
            };
            f.set_hint(key, w, c)
        }
    }
}
impl AppShell {
    pub(super) fn open_directory(&mut self, path: String, w: &mut Window, c: &mut Ctx) {
        self.show(Panel::Project, w, c);
        self.ui.option = 3;
        if let Some(field) = &self.ui.field {
            field.set_hint("terminal.directory", w, c);
            field.input.update(c, |i, c| {
                i.set_value(path, w, c);
                i.focus(w, c);
                i.select_all(w, c)
            });
        }
    }
    pub(super) fn preview_link(&mut self, link: String, w: &mut Window, c: &mut Ctx) {
        self.show(Panel::Link, w, c);
        self.ui.links.push(link);
    }
    pub(super) fn reuse_prompt(&mut self, index: usize, append: bool, w: &mut Window, c: &mut Ctx) {
        let (p, i) = self.data.focused;
        let session = &mut self.data.projects[p].sessions[i];
        let Some(prompt) = session.prompts.get(index) else {
            return;
        };
        let (value, images) = session
            .attachments
            .sent
            .get(&index)
            .cloned()
            .unwrap_or_else(|| (prompt.clone(), Vec::new()));
        if append {
            if !session.draft.is_empty() && !value.is_empty() {
                session.draft.push('\n');
            }
            session.draft.push_str(&value);
            session.attachments.pending.extend(images);
        } else {
            session.draft = value;
            session.attachments.pending = images;
        }
        self.ui.terminal = None;
        self.dismiss(w, c);
        self.navigate(Route::Workspace, c);
    }

    pub(super) fn insert_draft(&mut self, text: &str, w: &mut Window, c: &mut Ctx) {
        if let Some(field) = &self.ui.terminal {
            let (p, i) = self.data.focused;
            field.input.update(c, |i, c| {
                i.replace(text.to_owned(), w, c);
                i.focus(w, c)
            });
            self.data.projects[p].sessions[i].draft = field.text(c);
        }
    }
    pub(super) fn notice(&mut self, text: impl Into<String>, cx: &mut Ctx) {
        self.ui.message = Some(text.into());
        cx.notify();
    }
    pub(super) fn step(&mut self, n: usize) {
        self.ui.steps[n] = true;
        self.data.checklist_done = self.ui.steps.iter().filter(|&&v| v).count() as u8;
    }
    pub(super) fn dismiss(&mut self, w: &mut Window, c: &mut Ctx) {
        self.ui.stage = super::setup::Stage::Choose;
        if self.ui.background.is_none() {
            self.ui.install_task = None;
        }
        self.ui.probe = None;
        self.ui.panel = None;
        self.ui.paste.clear();
        self.ui.links.clear();
        self.ui.field = None;
        self.ui.message = None;
        self.focus.focus(w, c);
        c.notify();
    }
    pub(super) fn show(&mut self, p: Panel, w: &mut Window, c: &mut Ctx) {
        self.close_menu(c);
        self.close_quota(c);
        self.dismiss(w, c);
        self.ui.selection.stop();
        self.ui.panel = Some(p);
        self.ui.plugin_return = None;
        self.ui.guide_theme = p == Panel::Guide && self.ui.background.is_none();
        if p == Panel::Guide
            && let Some(i) = self.ui.background.take()
        {
            self.ui.stage = setup::Stage::Installing(i);
        }
        self.ui.option = 0;
        self.ui.expanded = None;
        let s = self.data.focused_session();
        self.ui.agent = if matches!(p, Panel::Review | Panel::Handoff) {
            let Some(agent) = self.default_target(p == Panel::Review) else {
                self.ui.panel = None;
                self.notice(tr("flow.no_target"), c);
                return;
            };
            agent
        } else {
            0
        };
        let field = match p {
            Panel::Project => Some(("", tr("ui.project_name_e_g_my_app"))),
            Panel::Guide => Some((GUIDE_PATHS[0], tr("terminal.directory"))),
            Panel::Rename => Some((
                s.filter(|s| s.title != s.automatic_title)
                    .and_then(|s| s.title.as_deref())
                    .unwrap_or(""),
                tr("terminal.rename_hint"),
            )),
            Panel::Review => Some(("", tr("ui.what_should_the_reviewer_focus_on"))),
            Panel::Handoff => Some(("", tr("ui.goal_for_the_next_stage"))),

            _ => None,
        };
        self.ui.field = field
            .map(|(value, hint)| Field::new(value, hint, p != Panel::Guide, w, c, Self::confirm));
    }
    pub(super) fn select(&mut self, at: Location, c: &mut Ctx) {
        if self
            .data
            .projects
            .get(at.0)
            .and_then(|p| p.sessions.get(at.1))
            .is_none()
        {
            return;
        }
        if self.data.focused != at {
            self.ui.find = None;
            self.ui.previous = Some(self.data.focused);
        }
        self.data.focused = at;
        self.data.projects[at.0].collapsed = false;
        self.ui.terminal = None;
        self.navigate(Route::Workspace, c);
    }
    pub(super) fn launch(&mut self, project: usize, agent: usize, c: &mut Ctx) {
        if let Some(a) = self.data.agents.get(agent).cloned() {
            self.start_in(project, &a, c);
        }
    }
    pub(super) fn files(&mut self, index: usize, c: &mut Ctx) {
        if index >= self.data.projects.len() {
            return;
        }
        if index != self.data.focused.0 {
            self.data.focused = (index, 0);
            self.ui.terminal = None;
        }
        self.ui.files = Default::default();
        self.step(1);
        self.navigate(Route::Files, c);
    }
    pub(super) fn cycle(&mut self, direction: isize, c: &mut Ctx) {
        let all: Vec<_> = self
            .data
            .projects
            .iter()
            .enumerate()
            .flat_map(|(p, item)| (0..item.sessions.len()).map(move |s| (p, s)))
            .collect();
        if !all.is_empty() {
            let i = all
                .iter()
                .position(|&at| at == self.data.focused)
                .unwrap_or(0);
            self.select(
                all[(i as isize + direction).rem_euclid(all.len() as isize) as usize],
                c,
            );
        }
    }
    pub(super) fn close_session(&mut self, at: Location, c: &mut Ctx) {
        let Some(p) = self.data.projects.get(at.0) else {
            return;
        };
        let path = p.path.clone();
        if let Some(session) = self.detach_session(at, c) {
            self.ui.closed.push((path, session));
        }
    }
    pub(super) fn detach_session(&mut self, at: Location, c: &mut Ctx) -> Option<Session> {
        let p = self.data.projects.get_mut(at.0)?;
        if at.1 >= p.sessions.len() {
            return None;
        }
        let session = p.sessions.remove(at.1);
        self.ui.previous = None;
        self.ui.find = None;
        if self.data.focused.0 == at.0 {
            let old = self.data.focused.1;
            self.data.focused.1 = if old > at.1 {
                old - 1
            } else {
                old.min(p.sessions.len().saturating_sub(1))
            };
            self.ui.terminal = None;
        }
        self.navigate(Route::Workspace, c);
        Some(session)
    }
    pub(super) fn restore(&mut self, c: &mut Ctx) {
        if let Some((path, s)) = self.ui.closed.pop()
            && let Some(p) = self.data.projects.iter().position(|p| p.path == path)
        {
            let sessions = &mut self.data.projects[p].sessions;
            sessions.push(s);
            let n = sessions.len();
            self.select((p, n - 1), c);
        }
    }
    pub(super) fn pin(&mut self, i: usize, c: &mut Ctx) {
        let path = self.data.focused_project().map(|p| p.path.clone());
        let p = &mut self.data.projects[i];
        p.pinned = !p.pinned;
        self.data.projects.sort_by_key(|p| !p.pinned);
        self.data.focused.0 = self
            .data
            .projects
            .iter()
            .position(|p| Some(&p.path) == path.as_ref())
            .unwrap_or(0);
        self.ui.previous = None;
        c.notify()
    }
    pub(super) fn confirm(&mut self, w: &mut Window, c: &mut Ctx) {
        let text = self
            .ui
            .field
            .as_ref()
            .map(|f| f.text(c).trim().to_owned())
            .unwrap_or_default();
        let agent = self.ui.agent;
        let at = self.data.focused;
        let Some(panel) = self.ui.panel else { return };
        match panel {
            Panel::Paste => {
                let text = std::mem::take(&mut self.ui.paste);
                self.dismiss(w, c);
                self.insert_draft(&text, w, c);
                return;
            }
            Panel::Guide if self.ui.guide_theme && self.ui.stage == setup::Stage::Choose => {
                self.ui.guide_theme = false;
                c.notify();
                return;
            }
            Panel::Guide if self.ui.option == 0 => {
                if !matches!(self.ui.stage, setup::Stage::Choose | setup::Stage::Ready(_))
                    || !self.ui.installed[agent]
                {
                    return;
                }
                self.ui.option = 1;
                self.ui.expanded = None;
                if let Some(field) = &self.ui.field {
                    field.input.update(c, |f, c| {
                        f.focus(w, c);
                        f.select_all(w, c)
                    });
                }
                c.notify();
                return;
            }
            Panel::Project | Panel::Guide => {
                let directory = self.ui.option == 3 || panel == Panel::Guide;
                if text.is_empty()
                    || matches!(text.as_str(), "." | "..")
                    || (!directory && text.contains(['/', '\\']))
                {
                    self.notice(tr("ui.enter_a_valid_project_name"), c);
                    return;
                }
                let path = if directory {
                    text.trim_end_matches(['/', '\\']).to_string()
                } else {
                    format!(
                        "{}{}{}",
                        locations()[self.ui.option.min(2)],
                        if cfg!(windows) { "\\" } else { "/" },
                        text
                    )
                };
                let name = path
                    .trim_end_matches(['/', '\\'])
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("")
                    .to_owned();
                if name.is_empty() || matches!(name.as_str(), "." | "..") {
                    self.notice(tr("terminal.invalid_path"), c);
                    return;
                }
                let project = self
                    .data
                    .projects
                    .iter()
                    .position(|p| p.path == path)
                    .unwrap_or_else(|| {
                        self.data.projects.push(Project {
                            name,
                            path,
                            pinned: false,
                            collapsed: false,
                            tint: color(0x87c7e4),
                            sessions: vec![],
                        });
                        self.data.projects.len() - 1
                    });
                self.launch(project, agent, c);
                if panel == Panel::Guide && agent != placeholder::SHELL {
                    self.ui.hidden = false;
                    let (p, i) = self.data.focused;
                    self.data.projects[p].sessions[i].show_starters = true;
                }
            }
            Panel::Rename => {
                let session = &mut self.data.projects[at.0].sessions[at.1];
                session.title = if text.is_empty() {
                    session.automatic_title.clone()
                } else {
                    Some(text)
                };
            }
            Panel::ClearHistory => self.ui.closed.clear(),
            Panel::Handoff
                if self
                    .data
                    .focused_session()
                    .is_some_and(|s| !s.prompts.is_empty()) =>
            {
                self.prepare_handoff(agent, text, w, c);
                return;
            }
            Panel::Handoff | Panel::Review => {
                let kind = if panel == Panel::Review {
                    crate::placeholder::Continuation::Review
                } else {
                    crate::placeholder::Continuation::Handoff
                };
                self.continue_session(kind, agent, text, self.ui.option == 1, w, c);
                return;
            }
            _ => return,
        }
        self.dismiss(w, c)
    }
    pub(super) fn menu_action(&mut self, action: MenuAction, w: &mut Window, c: &mut Ctx) {
        use MenuAction::*;
        self.chosen = Some(action);
        match action {
            History { project, session } => {
                self.select((project, session), c);
                self.show(Panel::Prompts, w, c)
            }
            Rename { project, session }
            | Review {
                project, session, ..
            }
            | ReviewScope { project, session }
            | ShowDocument { project, session }
            | Parent {
                project, session, ..
            }
            | HandOff { project, session } => {
                self.select((project, session), c);
                match action {
                    Rename { .. } => self.show(Panel::Rename, w, c),
                    ReviewScope { .. } => self.show(Panel::Review, w, c),
                    ShowDocument { .. } => self.show(Panel::Document, w, c),
                    Parent { send, .. } => self.go_to_parent(send, w, c),
                    HandOff { .. } => self.show(Panel::Handoff, w, c),
                    Review { reviewer, .. } => {
                        let target = self.targets(true).nth(reviewer);
                        if let Some(agent) = target {
                            self.continue_session(
                                crate::placeholder::Continuation::Review,
                                agent,
                                String::new(),
                                false,
                                w,
                                c,
                            )
                        } else {
                            self.notice(tr("flow.no_target"), c)
                        }
                    }
                    _ => unreachable!(),
                }
            }
            Close { project, session } => self.close_session((project, session), c),
            NewSession { project } => {
                self.ui.anchor = (self.sidebar_width(w) - 56., 220.);
                self.show(Panel::Wheel(project), w, c)
            }
            Pin { project } => self.pin(project, c),
            CopyName { project } | CopyPath { project } => {
                let p = &self.data.projects[project];
                copy(
                    if matches!(action, CopyName { .. }) {
                        p.name.clone()
                    } else {
                        p.path.clone()
                    },
                    c,
                );
                self.notice(tr("ui.copied"), c);
            }
        }
    }
}
pub(super) const GUIDE_PATHS: [&str; 3] = if cfg!(windows) {
    [
        r"C:\Projects\one-workspace",
        r"C:\Projects\demo",
        r"C:\Projects\scratch",
    ]
} else {
    [
        "~/projects/one-workspace",
        "~/projects/demo",
        "~/projects/scratch",
    ]
};

pub(super) fn locations() -> [&'static str; 3] {
    if cfg!(windows) {
        [r"C:\Projects", r"D:\Workspaces", r"C:\Users\Demo\Desktop"]
    } else {
        ["~/projects", "~/workspace", "~/Desktop"]
    }
}
