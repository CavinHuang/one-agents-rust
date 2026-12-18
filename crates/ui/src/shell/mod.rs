//! The application shell: a title bar on top, the sidebar and the main pane below.
use std::{cell::Cell, rc::Rc};

pub mod about;
pub mod live_workspace;
pub mod terminal_view;
pub mod backdrop;
pub mod dock;
pub mod edge_strips;
pub mod menu;
pub mod palette;
pub mod prefs;
pub mod quota;
pub mod settings;
pub mod shortcuts;
pub mod splitter;

mod companion;
mod continuation;
mod dashboard;
mod details;
mod file_diff;
mod file_media;
mod file_window;
mod files;
mod main_pane;
mod native;
mod onboarding;
mod panels;
mod project_matrix;
mod prompt_search;
mod screens;
mod windows;
mod workbench;
use workbench::{Panel, Workbench};
mod setup;
mod sidebar;
mod terminal_find;
mod terminal_selection;
mod title_bar;
mod widgets;

use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    AnyElement, App, Bounds, Context, DispatchPhase, Entity, FocusHandle, Focusable as _, Hsla,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, Styled,
    Subscription, TestSupportExt as _, Window, WindowVisibility, canvas, div, prelude::*, px,
};
use rust_i18n::t;

use crate::{
    perf,
    placeholder::{self, Agent, Session, SessionStatus, Snapshot},
    theme::shell_colors,
};

pub use backdrop::Preset;
pub use palette::CommandId;
pub use splitter::{Density, DragHint, SidebarLayout, SidebarMode, SidebarWidth};

use backdrop::Backdrop;
use menu::{Menu, MenuAction, MenuEvent};
use palette::{Palette, PaletteEvent};
use prefs::{Locale, Prefs};
use quota::{QuotaCard, QuotaEvent};
use settings::{Settings, SettingsEvent};
use shortcuts::{
    NextWaiting, OpenDashboard, OpenOverview, StartShell, TogglePalette, ToggleSettings,
};

/// Bind the shell's shortcuts. Call once, after the component library is
/// initialized.
pub fn init(cx: &mut App) {
    shortcuts::init(cx);
    native::install_initial_menus(cx);
}

/// The screen shown in the main pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The terminal of the focused session.
    Workspace,
    /// Usage and cost statistics.
    Dashboard,
    /// A read-only snapshot of all projects.
    MissionControl,
    /// Interactive preview of up to four sessions in this project.
    ProjectMatrix,
    Files,
}

/// Half the width of the divider's hit area, in points.
const DIVIDER_HALF_HIT: f32 = 3.;
/// Pointer movement, in points, that turns a click on the divider into a drag.
const DIVIDER_DRAG_THRESHOLD: f32 = 2.;

pub struct AppShell {
    activation: Option<Subscription>,
    appearance: Option<Subscription>,
    #[cfg(windows)]
    display_observer: Option<Subscription>,
    file_window_owner: Option<file_window::Origin>,
    file_window_child: Option<gpui_kit::AnyWindowHandle>,
    _file_revisions: Subscription,
    native_menu: Option<native::MenuState>,
    ui: Workbench,
    route: Route,
    sidebar: SidebarLayout,
    /// The pointer held on the divider.
    press: Option<Press>,
    /// Where the focused session's row was last painted. The sidebar reports
    /// it while painting, so the shell knows it one frame later.
    session_row: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The scene drawn over everything.
    backdrop: Backdrop,
    data: Snapshot,
    /// The command palette while it is open, and what it asks the shell for.
    palette: Option<(Entity<Palette>, Subscription)>,
    /// The settings while they are open, and what they tell the shell.
    settings: Option<(Entity<Settings>, Subscription)>,
    /// The context menu while it is open, and what it asks the shell for.
    menu: Option<(Entity<Menu>, Subscription)>,
    /// What was chosen from the last menu.
    chosen: Option<MenuAction>,
    /// The quota of the focused session's agent while its card is open, and
    /// what it asks the shell for.
    quota: Option<(Entity<QuotaCard>, Subscription)>,
    /// What the user chose in the settings.
    prefs: Prefs,
    /// The shell's own focus, so that its shortcuts work while nothing in it
    /// has the focus.
    focus: FocusHandle,
}

#[derive(Debug, Clone, Copy)]
struct Press {
    /// Where the pointer went down.
    origin: f32,
    /// Where the pointer is now.
    x: f32,
    /// Whether the pointer moved far enough to count as a drag.
    dragging: bool,
}

impl AppShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::with_data(Snapshot::sample(), cx)
    }

    pub fn preview(
        scenario: crate::run::PreviewScenario,
        w: &mut Window,
        c: &mut Context<Self>,
    ) -> Self {
        use crate::run::PreviewScenario::*;
        let mut data = Snapshot::sample();
        if scenario == Empty {
            data.projects.clear();
            data.checklist_done = 0;
            data.quota.remaining_percent = None;
            data.quota.elapsed_percent = None;
            data.quota.resets_in.clear();
            data.quota.resets_at.clear();
        }
        if scenario == SidebarError {
            let project = &mut data.projects[0];
            project.name = "sample-project".into();
            project.tint = gpui_kit::rgb(0x408963).into();
            let session = &mut project.sessions[0];
            session.title = Some("样例会话".into());
            session.status = placeholder::SessionStatus::Stopped;
            session.activity.phase = 10;
            session.activity.model = Some("sample-model".into());
            session.updated_hours_ago = 30;
            data.checklist_done = data.checklist_total;
        }
        let mut shell = Self::with_data(data, c);
        shell.ui.dashboard.empty_ledger = scenario == Empty;
        shell.ui.dashboard.fail_next_refresh = scenario == UsageRefreshFailure;
        if scenario == Empty {
            shell.show(Panel::Guide, w, c);
        }
        shell
    }

    /// A shell showing the given data.
    pub fn with_data(mut data: Snapshot, cx: &mut Context<Self>) -> Self {
        for session in data.projects.iter_mut().flat_map(|p| p.sessions.iter_mut()) {
            session.id = windows::next_id(cx);
        }
        Self {
            activation: None,
            appearance: None,
            #[cfg(windows)]
            display_observer: None,
            native_menu: None,
            file_window_owner: None,
            file_window_child: None,
            _file_revisions: files::observe_revisions(cx),
            ui: Workbench {
                steps: std::array::from_fn(|i| i < data.checklist_done as usize),
                permissions: [1, 1],
                installed: native::DEFAULT_TOOLS,
                synced: native::DEFAULT_SYNCED,
                ..Default::default()
            },
            route: Route::Workspace,
            sidebar: SidebarLayout::DEFAULT,
            press: None,
            session_row: Rc::default(),
            backdrop: Backdrop::default(),
            data,
            palette: None,
            settings: None,
            menu: None,
            chosen: None,
            quota: None,
            prefs: Prefs::default(),
            focus: cx.focus_handle(),
        }
    }

    pub fn route(&self) -> Route {
        self.route
    }

    pub fn sidebar(&self) -> SidebarLayout {
        self.sidebar
    }

    pub fn data(&self) -> &Snapshot {
        &self.data
    }

    pub fn backdrop(&self) -> &Backdrop {
        &self.backdrop
    }

    pub fn backdrop_mut(&mut self) -> &mut Backdrop {
        &mut self.backdrop
    }

    /// The command palette, while it is open.
    pub fn palette(&self) -> Option<&Entity<Palette>> {
        self.palette.as_ref().map(|(palette, _)| palette)
    }

    /// The settings, while they are open.
    pub fn settings(&self) -> Option<&Entity<Settings>> {
        self.settings.as_ref().map(|(settings, _)| settings)
    }

    /// The context menu while it is open.
    pub fn menu(&self) -> Option<&Entity<Menu>> {
        self.menu.as_ref().map(|(menu, _)| menu)
    }

    /// The most recent menu selection.
    pub fn last_menu_action(&self) -> Option<MenuAction> {
        self.chosen
    }

    /// The card with the focused session's quota, while it is open.
    pub fn quota_card(&self) -> Option<&Entity<QuotaCard>> {
        self.quota.as_ref().map(|(card, _)| card)
    }

    /// What the user chose in the settings.
    pub fn prefs(&self) -> Prefs {
        self.prefs
    }

    fn session_row(&self) -> &Rc<Cell<Option<Bounds<Pixels>>>> {
        &self.session_row
    }

    fn navigate(&mut self, route: Route, cx: &mut Context<Self>) {
        // The capsule the card hangs under is not on every screen.
        self.close_quota(cx);
        if self.ui.handoff.as_ref().is_some_and(|job| {
            self.data
                .focused_session()
                .is_none_or(|item| item.id != job.parent)
        }) {
            self.ui.handoff = None;
        }
        if self.ui.background.is_none() {
            self.ui.install_task = None;
        }
        self.ui.stage = setup::Stage::Choose;
        self.ui.panel = None;
        self.ui.prompt_search = None;
        self.ui.project_picker = None;
        self.ui.field = None;
        self.ui.message = None;
        self.session_row.set(None);
        self.ui.selection.clear();
        if route != Route::ProjectMatrix && self.ui.project_matrix.take().is_some() {
            self.ui.find = None;
        }
        self.route = route;
        self.ui.refocus = true;
        cx.notify();
    }

    /// Bring the card with the focused session's quota up under the title
    /// bar's capsule, or close it when it is up. It shows the session and its
    /// agent as they stand.
    fn toggle_quota(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quota.is_some() {
            self.close_quota(cx);
            return;
        }
        let Some(session) = self.data.focused_session() else {
            return;
        };
        let (agent, running_for) = (session.agent.clone(), session.running_for.clone());
        let quota = self.data.quota.clone();
        // One thing is over the shell at a time.
        self.close_menu(cx);
        self.press = None;
        let card =
            cx.new(|cx| QuotaCard::new(agent, running_for, quota, window.window_handle(), cx));
        let asks = cx.subscribe_in(&card, window, |this, _, event, window, cx| {
            this.quota_asked(event, window, cx)
        });
        self.quota = Some((card, asks));
        cx.notify();
    }

    fn close_quota(&mut self, cx: &mut Context<Self>) {
        if self.quota.take().is_some() {
            cx.notify();
        }
    }

    fn quota_asked(&mut self, event: &QuotaEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            // The dashboard opens with the card out of the way.
            QuotaEvent::Dashboard => {
                self.close_quota(cx);
                self.run(CommandId::Dashboard, window, cx);
            }
            QuotaEvent::Close => self.close_quota(cx),
        }
    }

    /// Bring the command palette up, or close it when it is up.
    fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
            return;
        }
        // One thing is over the shell at a time.
        self.close_settings(window, cx);
        self.close_quota(cx);
        self.close_menu(cx);
        self.dismiss(window, cx);
        let palette = cx.new(|cx| Palette::new(palette::commands(self), window, cx));
        let asks = cx.subscribe_in(&palette, window, |this, _, event, window, cx| {
            this.palette_asked(event, window, cx)
        });
        self.palette = Some((palette, asks));
        self.press = None;
        cx.notify();
    }

    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.take().is_some() {
            if self.ui.preview.take().is_some() {
                prefs::apply_theme(self.prefs.theme, cx)
            }
            // The palette's field had the focus. Give it back to the shell,
            // or its shortcuts would stop working.
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn palette_asked(&mut self, event: &PaletteEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            // A command runs with the palette out of the way.
            PaletteEvent::Run(id) => {
                self.close_palette(window, cx);
                self.run(*id, window, cx);
            }
            PaletteEvent::Preview(index) => {
                if self.ui.preview != *index {
                    self.ui.preview = *index;
                    prefs::apply_theme(index.unwrap_or(self.prefs.theme), cx)
                }
            }
            PaletteEvent::Close => self.close_palette(window, cx),
        }
    }

    /// Open the menu of the session at `session` in the project at `project`
    /// with its corner where the pointer pressed, `at`. The agents that are
    /// installed, other than the one the session runs, can review it.
    fn open_session_menu(
        &mut self,
        project: usize,
        session: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = self
            .data
            .projects
            .get(project)
            .and_then(|project| project.sessions.get(session))
            .map(|session| session.agent.name.clone());
        let Some(own) = own else {
            return;
        };
        if own == "Shell" {
            let has_matrix = self.data.projects[project].sessions.len() > 1;
            self.open_menu(
                window,
                |cx| Menu::for_shell(project, session, has_matrix, at, cx),
                cx,
            );
            return;
        }
        let kind = self.data.projects[project].sessions[session]
            .source
            .as_ref()
            .map(|link| link.kind);
        let reviewers = self
            .data
            .agents
            .iter()
            .take(placeholder::SHELL)
            .zip(self.ui.installed)
            .filter(|(agent, found)| agent.name != own && *found)
            .map(|(agent, _)| agent.clone())
            .collect();
        self.open_menu(
            window,
            |cx| Menu::for_session(project, session, reviewers, at, cx).with_source(kind),
            cx,
        );
    }

    /// Open the menu of the project at `project` with its corner where the
    /// pointer pressed, `at`.
    fn open_project_menu(
        &mut self,
        project: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pinned = self.data.projects[project].pinned;
        self.open_menu(
            window,
            |cx| {
                let mut menu = Menu::for_project(project, at, cx);
                menu.pinned = pinned;
                menu
            },
            cx,
        );
    }

    fn open_menu(
        &mut self,
        window: &mut Window,
        make: impl FnOnce(&mut Context<Menu>) -> Menu,
        cx: &mut Context<Self>,
    ) {
        // One thing is over the shell at a time.
        self.close_menu(cx);
        self.close_quota(cx);
        self.press = None;
        let menu = cx.new(|cx| {
            let mut menu = make(cx);
            menu.owner = Some(window.window_handle());
            menu
        });
        let asks = cx.subscribe_in(&menu, window, |this, _, event, window, cx| {
            this.menu_told(event, window, cx)
        });
        self.menu = Some((menu, asks));
        cx.notify();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    fn menu_told(&mut self, event: &MenuEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            // An entry runs with the menu out of the way.
            MenuEvent::Run(action) => {
                self.close_menu(cx);
                self.menu_action(*action, window, cx);
            }
            MenuEvent::Close => self.close_menu(cx),
        }
    }

    /// Bring the settings up, or close them when they are up. They show the
    /// choices as they stand, the scene as the palette last left it.
    fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            self.settings_told(&SettingsEvent::Close, window, cx);
            return;
        }
        // One thing is over the shell at a time.
        self.close_palette(window, cx);
        self.close_quota(cx);
        self.close_menu(cx);
        self.dismiss(window, cx);
        let mut prefs = self.prefs;
        prefs.scene = self.backdrop.preset();
        prefs.still = self.backdrop.eco();
        prefs.locale = Locale::current();
        let found = self
            .data
            .agents
            .iter()
            .take(placeholder::SHELL)
            .cloned()
            .zip(placeholder::detections())
            .enumerate()
            .map(|(i, (a, found))| {
                let live = self
                    .data
                    .sessions()
                    .filter(|s| s.agent.name == a.name)
                    .count();
                let found = match found {
                    placeholder::Detection::Installed {
                        version,
                        accounts,
                        note_key,
                        ..
                    } => placeholder::Detection::Installed {
                        version,
                        accounts,
                        note_key,
                        live,
                    },
                    _ if self.ui.installed[i] => placeholder::Detection::Installed {
                        version: "preview",
                        accounts: true,
                        note_key: None,
                        live,
                    },
                    v => v,
                };
                (a, found)
            })
            .collect();
        let settings = cx.new(|cx| Settings::new(prefs, found, window, cx));
        settings.update(cx, |settings, cx| {
            settings.profiles = self.ui.accounts.clone();
            settings.synced = self.ui.synced;
            settings.permissions = self.ui.permissions;
            settings.profile_backup = self.ui.profile_backup.clone();
            settings.restore_fields(&self.ui.proxy_fields, window, cx)
        });
        let tells = cx.subscribe_in(&settings, window, |this, _, event, window, cx| {
            this.settings_told(event, window, cx)
        });
        self.settings = Some((settings, tells));
        self.press = None;
        cx.notify();
    }

    fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ui.return_to_update = false;
        self.ui.retry_after_settings = None;
        if let Some((settings, _)) = self.settings.take() {
            self.ui.proxy_fields = settings.read(cx).fields(cx);
            self.ui.accounts = settings.read(cx).profiles.clone();
            self.ui.permissions = settings.read(cx).permissions;
            self.ui.profile_backup = settings.read(cx).profile_backup.clone();
            prefs::apply_theme(self.prefs.theme, cx);
            // The settings had the focus. Give it back to the shell, or its
            // shortcuts would stop working.
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn settings_told(
        &mut self,
        event: &SettingsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SettingsEvent::WeChatRemote | SettingsEvent::IpCheck => {
                let page = if matches!(event, SettingsEvent::IpCheck) {
                    companion::Page::Ip
                } else {
                    companion::Page::WeChat
                };
                let tab = self.settings().map(|v| v.read(cx).tab());
                self.close_settings(window, cx);
                self.show(Panel::Companion(page), window, cx);
                self.ui.plugin_return = tab;
            }
            SettingsEvent::About => about::open(window, cx),
            SettingsEvent::Changed(prefs) => self.apply(*prefs, cx),
            SettingsEvent::Close => {
                let update = self.ui.return_to_update;
                let retry = self.ui.retry_after_settings.take();
                self.close_settings(window, cx);
                if update {
                    self.show(Panel::Update, window, cx);
                } else if let Some((tool, path)) = retry {
                    self.show(Panel::Guide, window, cx);
                    self.guide_path(path, window, cx);
                    self.focus.focus(window, cx);
                    self.ui.stage = setup::Stage::Failed(tool);
                    self.ui.guide_theme = false;
                }
            }
            SettingsEvent::Guide => {
                self.close_settings(window, cx);
                self.show(Panel::Guide, window, cx);
            }
            SettingsEvent::Diagnostics => {
                self.close_settings(window, cx);
                self.show(Panel::Diagnostics, window, cx);
                self.ui.plugin_return = Some(settings::Tab::System);
            }
            SettingsEvent::Connection(i, tab) => {
                self.close_settings(window, cx);
                self.show(Panel::Connection(*i), window, cx);
                self.ui.option = *tab;
            }
        }
    }

    /// Keep the choices `prefs`, and do the ones that change what is shown.
    fn apply(&mut self, prefs: Prefs, cx: &mut Context<Self>) {
        // The palette may have moved the scene on since the settings were
        // opened; the choice is what stands now.
        self.backdrop
            .configure(prefs.preview.rain, prefs.preview.lightning);
        if self.backdrop.preset() != prefs.scene {
            self.backdrop.set_preset(prefs.scene);
        }
        if self.backdrop.eco() != prefs.still {
            self.backdrop.set_eco(prefs.still);
        }

        if self.prefs.theme != prefs.theme {
            prefs::apply_theme(prefs.theme, cx);
        }
        self.prefs = prefs;
        if prefs.locale != Locale::current() {
            crate::set_locale(prefs.locale.code());
            // Every view writes its text again in the new language.
            cx.refresh_windows();
            if let Some((settings, _)) = &self.settings {
                settings.update(cx, |_, cx| cx.notify());
            }
        }
        cx.notify();
    }

    fn sync_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locale = Locale::current();
        if self.ui.rendered_locale != Some(locale) {
            self.prefs.locale = locale;
            self.ui.rendered_locale = Some(locale);
            self.ui.refresh_placeholders(window, cx);
            if let Some(settings) = self.settings() {
                settings.update(cx, |s, c| s.refresh_language(locale, window, c));
            }
        }
    }

    fn open_account(&mut self, tool: usize, w: &mut Window, c: &mut Context<Self>) {
        if self.settings.is_none() {
            self.toggle_settings(w, c);
        }
        if let Some(settings) = self.settings() {
            settings.update(c, |s, c| s.open_account(tool, None, w, c))
        }
    }
    fn open_window_preview(&mut self, options: gpui_kit::WindowOptions, cx: &mut Context<Self>) {
        use gpui_kit::TaskExt as _;
        let mut data = self.data.clone();
        for project in &mut data.projects {
            project.sessions.clear();
        }
        let project = data.focused.0.min(data.projects.len().saturating_sub(1));
        data.focused = (project, 0);
        let preview_shell = cfg!(windows) && !data.projects.is_empty();
        let prefs = self.prefs;
        let scene = self.backdrop.preset();
        let still = self.backdrop.eco();
        let accounts = self.ui.accounts.clone();
        let installed = self.ui.installed;
        let synced = self.ui.synced;
        let backups = self.ui.backups;
        let steps = self.ui.steps;
        let hidden = self.ui.hidden;
        let empty_ledger = self.ui.dashboard.empty_ledger;
        gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(|cx| {
                let mut shell = Self::with_data(data, cx);
                shell.prefs = prefs;
                shell.ui.accounts = accounts;
                shell.ui.installed = installed;
                shell.ui.synced = synced;
                shell.ui.backups = backups;
                shell.ui.steps = steps;
                shell.ui.hidden = hidden;
                shell.ui.dashboard.empty_ledger = empty_ledger;
                shell
                    .backdrop
                    .configure(prefs.preview.rain, prefs.preview.lightning);
                shell.backdrop.set_preset(scene);
                shell.backdrop.set_eco(still);
                if preview_shell {
                    // Match the Windows window's initial Shell without opening a PTY.
                    shell.launch(project, placeholder::SHELL, cx);
                }
                shell
            })
        })
        .detach_and_log_err(cx);
    }

    /// Do what a command of the palette says.
    fn run(&mut self, id: CommandId, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            CommandId::Shortcuts => self.show(Panel::Shortcuts, window, cx),
            CommandId::Repair(i) | CommandId::Config(i) => {
                self.show(Panel::Connection(i), window, cx);
                self.ui.option = usize::from(matches!(id, CommandId::Config(_)))
            }
            CommandId::Project => self.show(Panel::Project, window, cx),
            CommandId::Files => self.files(self.data.focused.0, cx),
            CommandId::FileWindow => file_window::open(self, window, cx),
            CommandId::Rename => {
                if self.data.focused_session().is_some() {
                    self.show(Panel::Rename, window, cx)
                }
            }
            CommandId::Next => self.cycle(1, cx),
            CommandId::WeChat => self.show(Panel::Companion(companion::Page::WeChat), window, cx),
            CommandId::Ip => self.show(Panel::Companion(companion::Page::Ip), window, cx),
            CommandId::Recent => self.show(Panel::Recent, window, cx),
            CommandId::PromptSearch => self.toggle_prompt_search(window, cx),
            CommandId::MarkUnread => self.mark_unread(cx),
            CommandId::History => {
                if matches!(self.ui.panel, Some(Panel::Prompts | Panel::HistoryList)) {
                    self.dismiss(window, cx)
                } else if self.data.focused_session().is_some() {
                    self.close_palette(window, cx);
                    self.show(Panel::Prompts, window, cx)
                } else if !self.ui.closed.is_empty() || self.data.sessions().next().is_some() {
                    self.close_palette(window, cx);
                    self.show(Panel::HistoryList, window, cx)
                }
            }
            CommandId::Scale(scale) => {
                self.prefs.scale = scale;
                cx.notify()
            }
            CommandId::CheckUpdate => {
                self.show(Panel::Update, window, cx);
                self.check_version(true, cx)
            }
            CommandId::DataDir => self.notice(placeholder::DATA_DIR, cx),
            CommandId::Install(i) => {
                self.show(Panel::Guide, window, cx);
                self.ui.guide_theme = false;
                if self.ui.installed[i] {
                    self.ui.agent = i
                } else {
                    self.request_install(i)
                }
            }
            CommandId::AddAccount => self.open_account(1, window, cx),
            CommandId::Rescan => {
                self.run(CommandId::Agents, window, cx);
                if let Some(settings) = self.settings() {
                    settings.update(cx, |s, c| {
                        s.feedback(workbench::tr("ui.sample_detection_refreshed"), c)
                    })
                }
            }
            CommandId::Previous => {
                if let Some(at) = self.ui.previous {
                    self.select(at, cx)
                }
            }
            CommandId::Find if self.route == Route::Files && self.ui.files.editing => {
                files::find(self, window, cx)
            }
            CommandId::Find => self.open_find(window, cx),
            CommandId::Fork => self.fork_session(window, cx),
            CommandId::Review => self.show(Panel::Review, window, cx),
            CommandId::Handoff => self.show(Panel::Handoff, window, cx),
            CommandId::Restore => self.restore(cx),
            CommandId::Zoom(step) if self.route == Route::ProjectMatrix => {
                self.zoom_matrix(step);
                cx.notify();
            }
            CommandId::Zoom(step) => {
                let (p, i) = self.data.focused;
                if let Some(session) = self
                    .data
                    .projects
                    .get_mut(p)
                    .and_then(|p| p.sessions.get_mut(i))
                {
                    session.font_size = (step != 0).then(|| {
                        session
                            .font_size
                            .unwrap_or(self.prefs.font_size)
                            .saturating_add_signed(step)
                            .clamp(10, 28)
                    });
                }
                cx.notify()
            }
            CommandId::Language(locale) => {
                self.prefs.locale = locale;
                crate::set_locale(locale.code());
                self.sync_language(window, cx);
                window.refresh();
                cx.refresh_windows()
            }
            CommandId::ThemeMode(mode) => {
                use gpui_kit::WindowAppearance::{Light, VibrantLight};
                let light = matches!(window.appearance(), Light | VibrantLight);
                let mut prefs = self.prefs;
                prefs.select_theme_mode(mode, light);
                self.apply(prefs, cx);
            }
            CommandId::Theme(index) => {
                let light = index >= prefs::FIRST_LIGHT;
                if light != (self.prefs.theme >= prefs::FIRST_LIGHT) {
                    self.prefs.select_theme_mode(
                        if light {
                            prefs::ThemeModeChoice::Light
                        } else {
                            prefs::ThemeModeChoice::Dark
                        },
                        light,
                    );
                }
                self.prefs.theme = index;
                self.prefs.remembered_themes[usize::from(light)] = index;
                prefs::apply_theme(index, cx);
                cx.notify();
            }
            CommandId::Guide => self.show(Panel::Guide, window, cx),
            CommandId::Diagnostics => self.show(Panel::Diagnostics, window, cx),
            CommandId::About => {
                if self.ui.panel == Some(Panel::Companion(companion::Page::Menu)) {
                    self.dismiss(window, cx);
                }
                about::open(window, cx);
            }
            CommandId::Agents => {
                self.toggle_settings(window, cx);
                if let Some(settings) = self.settings() {
                    settings.update(cx, |s, c| s.show(settings::Tab::Agents, c))
                }
            }
            CommandId::NewWindow => {
                self.open_window_preview(crate::run::main_window_options(cx), cx)
            }
            #[cfg(windows)]
            CommandId::OpenOnDisplay => {
                self.show(Panel::DisplayChooser(screens::Placement::Open), window, cx)
            }
            #[cfg(windows)]
            CommandId::MoveToDisplay => {
                self.show(Panel::DisplayChooser(screens::Placement::Move), window, cx)
            }
            CommandId::Agent(index) => {
                if self.ui.installed.get(index) == Some(&false) {
                    self.run(CommandId::Install(index), window, cx);
                    return;
                }
                if self.data.projects.is_empty() {
                    self.show(Panel::Project, window, cx);
                    self.ui.agent = index;
                    return;
                }
                if let Some(agent) = self.data.agents.get(index).cloned() {
                    self.start_session(&agent, cx);
                }
            }
            CommandId::Dashboard => self.navigate(Route::Dashboard, cx),
            CommandId::Overview => self.navigate(Route::MissionControl, cx),
            CommandId::ProjectMatrix => self.toggle_project_matrix(cx),
            CommandId::ToggleSidebar => self.toggle_sidebar(cx),
            CommandId::ToggleRail => self.toggle_rail(cx),
            CommandId::NextWaiting => self.next_waiting(cx),
            CommandId::Settings => self.toggle_settings(window, cx),
            CommandId::SettingsTab(tab) => {
                if self.settings.is_none() {
                    self.toggle_settings(window, cx);
                }
                if let Some(settings) = self.settings() {
                    settings.update(cx, |s, c| s.show(tab, c));
                }
            }
            CommandId::Scene(preset) => {
                self.prefs.scene = preset;
                self.backdrop.set_preset(preset);
                cx.notify();
            }
            CommandId::Still(frozen) => {
                self.prefs.still = frozen;
                self.backdrop.set_eco(frozen);
                cx.notify();
            }
        }
    }

    /// Start a session with `agent` in the focused project, and focus it.
    fn start_session(&mut self, agent: &Agent, cx: &mut Context<Self>) {
        let Some(project) = self.data.projects.len().checked_sub(1) else {
            return;
        };
        let project = self.data.focused.0.min(project);
        self.start_in(project, agent, cx);
    }

    fn start_in(&mut self, project: usize, agent: &Agent, cx: &mut Context<Self>) {
        let sessions = &mut self.data.projects[project].sessions;
        sessions.push(Session {
            title: None,
            automatic_title: None,
            id: windows::next_id(cx),
            source: None,
            account: None,
            font_size: None,
            mode: 0,
            hide_tip: false,
            show_starters: false,
            activity: Default::default(),
            prompts: vec![],
            draft: String::new(),
            attachments: Default::default(),
            agent: agent.clone(),
            status: SessionStatus::Ready,
            updated_hours_ago: 0,
            running_for: "0h".into(),
        });

        let index = sessions.len() - 1;
        if self.data.sessions().count() > 1 {
            self.step(2)
        }
        self.select((project, index), cx);
        // The card shows the session that had the focus.
        self.close_quota(cx);
        cx.notify();
    }

    /// Start the plain shell, as its key does.
    fn start_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run(CommandId::Agent(placeholder::SHELL), window, cx);
    }

    fn mark_unread(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.data.focused_session() {
            self.ui.unread.insert(session.id);
            cx.notify();
        }
    }

    /// Go to the session that waits for the user after the focused one. It is
    /// shown where it was hidden.
    fn next_waiting(&mut self, cx: &mut Context<Self>) {
        let unread_next = self
            .data
            .projects
            .iter()
            .enumerate()
            .flat_map(|(pi, p)| {
                p.sessions
                    .iter()
                    .enumerate()
                    .map(move |(i, s)| ((pi, i), s))
            })
            .filter(|(seat, s)| *seat != self.data.focused && self.ui.unread.contains(&s.id))
            .map(|(seat, _)| seat)
            .min_by_key(|seat| (*seat <= self.data.focused, *seat));
        if let Some(focused) = dock::next_waiting(&self.data).or(unread_next) {
            self.select(focused, cx);
            // The card shows the session that had the focus.
            self.close_quota(cx);
            if self.sidebar.mode == SidebarMode::Hidden {
                self.sidebar.toggle_visibility();
            }
            cx.notify();
        }
    }

    /// The color of the state the dock reports, when a session waits for the
    /// user. The shell then lights up in it.
    fn alert(&self, cx: &App) -> Option<Hsla> {
        dock::summary(&self.data)
            .needs_user()
            .then(|| shell_colors(cx).lamp_waiting)
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar.toggle_visibility();
        self.press = None;
        cx.notify();
    }

    fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        self.sidebar.toggle_rail();
        self.press = None;
        cx.notify();
    }

    /// Points the sidebar occupies in this window, following the pointer during a drag.
    fn sidebar_width(&self, window: &Window) -> f32 {
        if self.file_window_owner.is_some() {
            return 0.;
        }
        let window_width = window.bounds().size.width.as_f32();
        match self.press {
            Some(press) if press.dragging => self.sidebar.drag_width(press.x, window_width),
            _ => self.sidebar.resolve(window_width),
        }
    }

    /// The pointer went down on the divider.
    fn press_divider(&mut self, x: f32, cx: &mut Context<Self>) {
        self.press = Some(Press {
            origin: x,
            x,
            dragging: false,
        });
        cx.notify();
    }

    /// Follow the pointer while it is held on the divider.
    fn drag_divider(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(press) = self.press.as_mut() else {
            return;
        };
        press.x = x;
        // Once the threshold is crossed it stays a drag until the pointer is released.
        press.dragging = press.dragging || (x - press.origin).abs() >= DIVIDER_DRAG_THRESHOLD;
        if press.dragging {
            cx.notify();
        }
    }

    /// The pointer came up: a click switches to the rail, a drag sets the width.
    fn release_divider(&mut self, x: f32, window: &Window, cx: &mut Context<Self>) {
        let Some(press) = self.press.take() else {
            return;
        };
        if press.dragging {
            self.sidebar.release(x, window.bounds().size.width.as_f32());
        } else {
            self.sidebar.toggle_rail();
        }
        cx.notify();
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        perf::log_first_frame();
        if self.file_window_owner.is_some() {
            return file_window::render(self, window, cx).into_any_element();
        }
        if self.activation.is_none() {
            windows::register(window, cx);
            #[cfg(windows)]
            {
                let shell = cx.entity().downgrade();
                self.display_observer = Some(cx.observe_displays(move |_, c| {
                    if let Some(view) = shell.upgrade() {
                        view.update(c, |s, c| {
                            if matches!(s.ui.panel, Some(Panel::DisplayChooser(_))) {
                                c.notify();
                            }
                        });
                    }
                }));
            }
            window.set_window_title("OneRust");
            self.appearance = Some(cx.observe_window_appearance(window, |s, w, c| {
                if s.prefs.theme_mode == prefs::ThemeModeChoice::System {
                    use gpui_kit::WindowAppearance::{Light, VibrantLight};
                    let light = matches!(w.appearance(), Light | VibrantLight);
                    let mut prefs = s.prefs;
                    prefs.select_theme_mode(prefs::ThemeModeChoice::System, light);
                    s.apply(prefs, c);
                    if let Some(settings) = s.settings() {
                        settings.update(c, |view, c| view.system_mode(light, c));
                    }
                }
            }));
            self.activation = Some(cx.observe_window_activation(window, |s, w, c| {
                if !w.is_window_active() {
                    s.ui.selection.stop();
                }
                s.sync_menus(w, c);
                c.notify();
            }));
        }
        self.sync_language(window, cx);
        window.set_rem_size(px(13. * self.prefs.scale.factor()));
        self.sync_menus(window, cx);
        // The shortcuts reach the shell while it, or anything in it, has the
        // focus. A window that has just opened has none, so the shell takes it,
        // unless the settings are up: they stand outside the shell's shortcuts
        // and take the keys themselves.
        // A removed input can hold focus until after the next frame. Restore the
        // shell before dispatching the next shortcut, unless a new form owns it.
        let refocus = std::mem::take(&mut self.ui.refocus)
            && self.ui.panel.is_none()
            && self.palette.is_none();
        if refocus || window.focused(cx).is_none() {
            match self.settings.as_ref() {
                Some((settings, _)) => settings.read(cx).focus().clone().focus(window, cx),
                None => self.focus.focus(window, cx),
            }
        }
        // Nothing reports where the focused session's row is unless a sidebar
        // shows one, and the mark on the divider has to go with it.
        let mode = self.sidebar.mode;
        if mode == SidebarMode::Hidden || self.data.focused_session().is_none() {
            let stale = self.session_row.replace(None).is_some();
            if stale && mode != SidebarMode::Hidden {
                cx.notify();
            }
        }

        let sidebar_width = self.sidebar_width(window);
        let main = main_pane::render(self, window, cx);
        if matches!(self.route, Route::Workspace | Route::ProjectMatrix)
            && self.ui.panel.is_none()
            && self.settings.is_none()
            && self.palette.is_none()
            && self.menu.is_none()
            && self.ui.find.is_none()
            && self.focus.is_focused(window)
            && let Some(field) = &self.ui.terminal
        {
            field.input.read(cx).focus_handle(cx).focus(window, cx);
        }
        let tracker = self.press.is_some().then(|| drag_tracker(cx));
        let hint = self.press.filter(|press| press.dragging).and_then(|press| {
            self.sidebar
                .drag_hint(press.x, window.bounds().size.width.as_f32())
        });

        let side = match mode {
            SidebarMode::Hidden => None,
            _ => Some(sidebar::render(self, sidebar_width, cx)),
        };
        let theme = cx.theme();
        let divider = (mode == SidebarMode::Full).then(|| divider(sidebar_width, cx));
        // The mark goes after the main pane: it reaches past the sidebar, which
        // the pane would otherwise paint over.
        let session_tab = (mode != SidebarMode::Hidden)
            .then(|| {
                sidebar::session_tab(self.session_row.get(), sidebar_width, self.alert(cx), cx)
            })
            .flatten();
        // The scene goes over everything in the flow of the window; popovers
        // are drawn after it. It only moves while the window is on screen and
        // active.
        let watched = window.visibility() == WindowVisibility::Visible && window.is_window_active();
        let now = cx.background_executor().now();
        let backdrop = self.backdrop.render(
            if mode == SidebarMode::Hidden {
                0.
            } else {
                sidebar_width
            },
            now,
            watched,
            cx,
        );

        let focus = self.focus.clone();
        let shell = div()
            .id("shell")
            .test_support()
            .key_context(shortcuts::CONTEXT)
            .on_action(
                cx.listener(|s, _: &shortcuts::History, w, c| s.run(CommandId::History, w, c)),
            )
            .on_action(
                cx.listener(|s, _: &shortcuts::PromptSearch, w, c| s.toggle_prompt_search(w, c)),
            )
            .on_action(cx.listener(|s, _: &shortcuts::MarkUnread, _, c| s.mark_unread(c)))
            .on_action(cx.listener(|s, _: &shortcuts::Rename, w, c| {
                if s.ui.panel.is_none() && s.palette.is_none() && s.data.focused_session().is_some()
                {
                    s.show(Panel::Rename, w, c);
                }
            }))
            .on_action(cx.listener(|s, _: &shortcuts::CycleMode, _, c| {
                if s.route == Route::Workspace
                    && s.ui.panel.is_none()
                    && s.palette.is_none()
                    && s.data.focused_session().is_some()
                {
                    let (pi, si) = s.data.focused;
                    let session = &mut s.data.projects[pi].sessions[si];
                    session.mode = (session.mode + 1) % workbench::MODES.len();
                    s.ui.selection.clear();
                    if let Some(find) = &mut s.ui.find {
                        find.invalidate()
                    }
                    c.notify()
                } else {
                    c.propagate()
                }
            }))
            .on_action(cx.listener(|s, _: &shortcuts::SaveEdit, w, c| {
                if s.route == Route::Files && s.ui.panel.is_none() {
                    files::save(s, w, c)
                }
            }))
            .on_action(
                cx.listener(|s, _: &shortcuts::ZoomIn, w, c| s.run(CommandId::Zoom(1), w, c)),
            )
            .on_action(
                cx.listener(|s, _: &shortcuts::ZoomOut, w, c| s.run(CommandId::Zoom(-1), w, c)),
            )
            .on_action(
                cx.listener(|s, _: &shortcuts::ZoomReset, w, c| s.run(CommandId::Zoom(0), w, c)),
            )
            .on_action(cx.listener(|this, _: &shortcuts::Files, w, c| {
                if this.route == Route::Files {
                    files::leave(this, true, w, c)
                } else {
                    this.files(this.data.focused.0, c)
                }
            }))
            .on_action(cx.listener(|this, _: &shortcuts::NewWindow, w, c| {
                this.run(CommandId::NewWindow, w, c)
            }))
            .on_action(cx.listener(|this, _: &shortcuts::Restore, _, c| this.restore(c)))
            .on_action(
                cx.listener(|this, _: &shortcuts::Find, w, c| this.run(CommandId::Find, w, c)),
            )
            .on_action(cx.listener(|this, _: &shortcuts::Previous, _, c| {
                if let Some(at) = this.ui.previous {
                    this.select(at, c)
                }
            }))
            .on_action(cx.listener(|this, _: &shortcuts::Next, _, c| this.cycle(1, c)))
            .on_action(cx.listener(|this, _: &shortcuts::Back, _, c| this.cycle(-1, c)))
            .on_action(cx.listener(|this, _: &shortcuts::Close, w, c| {
                if this.ui.panel.is_some() {
                    this.cancel_panel(w, c)
                } else if this.route == Route::Files {
                    files::leave(this, true, w, c)
                } else if this.route == Route::ProjectMatrix {
                    this.leave_project_matrix(c);
                } else if this.route != Route::Workspace {
                    this.navigate(Route::Workspace, c)
                } else if this.palette.is_none() {
                    this.close_session(this.data.focused, c)
                }
            }))
            .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, w, c| {
                if this.palette.is_some()
                    || this.settings.is_some()
                    || this.menu.is_some()
                    || this.quota.is_some()
                {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if key == "enter"
                    && this.ui.panel == Some(Panel::Guide)
                    && this.ui.guide_theme
                    && this.ui.stage == setup::Stage::Choose
                {
                    this.confirm(w, c);
                } else if key == "escape" {
                    if this.ui.panel.is_some() || this.ui.message.is_some() {
                        this.cancel_panel(w, c)
                    } else if matches!(this.route, Route::Workspace | Route::ProjectMatrix)
                        && this.ui.find.is_some()
                    {
                        this.close_find(w, c);
                    } else if this.route == Route::Workspace && this.ui.handoff.is_some() {
                        this.cancel_handoff(c);
                    } else if this.route == Route::Files && this.ui.files.search.is_some() {
                        files::find(this, w, c)
                    } else if this.route == Route::Files {
                        files::leave(this, true, w, c)
                    } else if matches!(this.route, Route::Workspace | Route::ProjectMatrix)
                        && this.data.focused_session().is_some()
                    {
                        let (pi, si) = this.data.focused;
                        this.ui.selection.clear();
                        this.data.projects[pi].sessions[si].hide_tip = true;
                        c.notify()
                    } else if this.route != Route::ProjectMatrix {
                        this.navigate(Route::Workspace, c);
                        this.focus.focus(w, c)
                    }
                } else if this.route == Route::ProjectMatrix
                    && this.ui.panel.is_none()
                    && !cfg!(windows)
                    && key == "f6"
                    && !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.alt
                    && !event.keystroke.modifiers.platform
                {
                    this.cycle_matrix_cell(
                        if event.keystroke.modifiers.shift {
                            -1
                        } else {
                            1
                        },
                        c,
                    );
                    c.stop_propagation();
                } else if this.route == Route::ProjectMatrix && this.ui.panel.is_none() {
                    #[cfg(windows)]
                    {
                        let modifiers = event.keystroke.modifiers;
                        if modifiers.control && !modifiers.alt && !modifiers.platform {
                            match (key, modifiers.shift) {
                                ("1" | "2" | "3" | "4", false) => {
                                    this.focus_matrix_slot((key.as_bytes()[0] - b'1') as usize, c);
                                    c.stop_propagation();
                                }
                                ("pageup" | "pagedown", true) => {
                                    this.cycle_matrix_cell(if key == "pageup" { -1 } else { 1 }, c);
                                    c.stop_propagation();
                                }
                                _ => {}
                            }
                        }
                    }
                } else if this.ui.panel.is_none()
                    && this.route == Route::Dashboard
                    && !this.ui.dashboard.searching(w, c)
                    && !event.keystroke.modifiers.modified()
                {
                    this.dashboard_key(key, c)
                }
            }))
            .track_focus(&focus)
            .on_action(
                cx.listener(|this, _: &TogglePalette, window, cx| this.toggle_palette(window, cx)),
            )
            .on_action(cx.listener(|this, _: &NextWaiting, _, cx| this.next_waiting(cx)))
            .on_action(
                cx.listener(|this, _: &shortcuts::ToggleSidebar, _, cx| this.toggle_sidebar(cx)),
            )
            .on_action(
                cx.listener(|this, _: &OpenDashboard, _, cx| this.navigate(Route::Dashboard, cx)),
            )
            .on_action(cx.listener(|this, _: &OpenOverview, _, cx| this.toggle_project_matrix(cx)))
            .on_action(cx.listener(|this, _: &StartShell, window, cx| this.start_shell(window, cx)))
            .on_action(
                cx.listener(|this, _: &ToggleSettings, window, cx| {
                    this.toggle_settings(window, cx)
                }),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .font_family(theme.font_family.clone())
            .text_size(theme.font_size * self.prefs.scale.factor())
            .child(title_bar::render(self, window, cx))
            .child(
                div()
                    .id("shell-body")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .relative()
                    .children(side)
                    .child(main)
                    .children(divider)
                    .children(session_tab)
                    .children(tracker)
                    .when_some(hint, |body, hint| {
                        body.child(snap_badge(hint, sidebar_width, cx))
                    }),
            )
            // The strips hug the window's right edge over everything, the
            // scene included, and the palette goes over the strips.
            .children(backdrop)
            .children(edge_strips::render(self, cx))
            .children(panels::render(self, window, cx))
            .children(self.palette.as_ref().map(|(palette, _)| palette.clone()));
        self.backdrop.schedule(now, watched, window, cx);

        // The settings go over everything, outside the shell's key context,
        // so that nothing behind them runs on a keystroke.
        div()
            .id("window")
            .on_action(cx.listener(Self::invoke))
            .size_full()
            .relative()
            .child(shell)
            .children(self.quota.as_ref().map(|(card, _)| card.clone()))
            .children(self.settings.as_ref().map(|(settings, _)| settings.clone()))
            .children(self.menu.as_ref().map(|(menu, _)| menu.clone()))
            .into_any_element()
    }
}

/// The strip between the sidebar and the main pane. Pressing it starts a drag
/// that [`drag_tracker`] then follows.
fn divider(sidebar_width: f32, cx: &Context<AppShell>) -> AnyElement {
    div()
        .id("sidebar-divider")
        .absolute()
        .left(px(sidebar_width - DIVIDER_HALF_HIT))
        .top_0()
        .bottom_0()
        .w(px(DIVIDER_HALF_HIT * 2.))
        .cursor_col_resize()
        .test_support()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.press_divider(event.position.x.as_f32(), cx)
            }),
        )
        .into_any_element()
}

/// An element that listens for the pointer on the whole window while the
/// divider is held. Mouse listeners only last for the frame they were
/// registered in, and an element only hears the pointer while the pointer
/// hovers it; so this is painted every frame of the drag, and the drag follows
/// a pointer that outruns the divider and ends wherever it is released.
fn drag_tracker(cx: &Context<AppShell>) -> impl IntoElement {
    let on_move = cx.listener(|this, event: &MouseMoveEvent, _, cx| {
        this.drag_divider(event.position.x.as_f32(), cx)
    });
    let on_up = cx.listener(|this, event: &MouseUpEvent, window, cx| {
        if event.button == MouseButton::Left {
            this.release_divider(event.position.x.as_f32(), window, cx);
        }
    });
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    on_move(event, window, cx)
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    on_up(event, window, cx)
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// The promise the divider shows while it is dragged into a snapping position.
fn snap_badge(hint: DragHint, sidebar_width: f32, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let text = match hint {
        DragHint::SnapRail => t!("divider.release_to_rail"),
        DragHint::SnapDefault => t!("divider.release_to_default"),
    };
    div()
        .absolute()
        .left(px(sidebar_width + 8.))
        .top(px(12.))
        .px(px(8.))
        .py(px(3.))
        .rounded(px(6.))
        .bg(theme.popover)
        .border_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(theme.popover_foreground)
        .child(text.to_string())
}
