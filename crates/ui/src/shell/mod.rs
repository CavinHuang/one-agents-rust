//! The application shell: a title bar on top, the sidebar and the main pane below.
use std::{cell::Cell, rc::Rc};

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

mod main_pane;
mod sidebar;
mod title_bar;
mod widgets;

use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    AnyElement, App, Bounds, Context, DispatchPhase, Entity, FocusHandle, Hsla, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, Styled, Subscription,
    TestSupportExt as _, Window, WindowVisibility, canvas, div, prelude::*, px,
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
}

/// The screen shown in the main pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The terminal of the focused session.
    Workspace,
    /// Usage and cost statistics.
    Dashboard,
    /// A live snapshot of every session.
    MissionControl,
}

/// Half the width of the divider's hit area, in points.
const DIVIDER_HALF_HIT: f32 = 3.;
/// Pointer movement, in points, that turns a click on the divider into a drag.
const DIVIDER_DRAG_THRESHOLD: f32 = 2.;

pub struct AppShell {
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

    /// A shell showing the given data.
    pub fn with_data(data: Snapshot, cx: &mut Context<Self>) -> Self {
        Self {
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

    /// What was chosen from the last menu. Nothing is done with it yet: each
    /// entry does its work from its own milestone on.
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
        self.route = route;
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
        let card = cx.new(|cx| QuotaCard::new(agent, running_for, quota, cx));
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
        let reviewers = self
            .data
            .agents
            .iter()
            .zip(placeholder::detections())
            .filter(|(agent, found)| {
                agent.name != own && matches!(found, placeholder::Detection::Installed { .. })
            })
            .map(|(agent, _)| agent.clone())
            .collect();
        self.open_menu(
            window,
            |cx| Menu::for_session(project, session, reviewers, at, cx),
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
        self.open_menu(window, |cx| Menu::for_project(project, at, cx), cx);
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
        let menu = cx.new(make);
        let asks = cx.subscribe_in(&menu, window, |this, _, event, _, cx| {
            this.menu_told(event, cx)
        });
        self.menu = Some((menu, asks));
        cx.notify();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    fn menu_told(&mut self, event: &MenuEvent, cx: &mut Context<Self>) {
        match event {
            // An entry runs with the menu out of the way.
            MenuEvent::Run(action) => {
                self.close_menu(cx);
                self.menu_action(*action);
            }
            MenuEvent::Close => self.close_menu(cx),
        }
    }

    /// Do what an entry of a menu says. None of it is built yet: the entries
    /// are offered as the reference offers them, and each does its work from
    /// its own milestone on. What was chosen is kept, so that it can be told.
    fn menu_action(&mut self, action: MenuAction) {
        self.chosen = Some(action);
    }

    /// Bring the settings up, or close them when they are up. They show the
    /// choices as they stand, the scene as the palette last left it.
    fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            self.close_settings(window, cx);
            return;
        }
        // One thing is over the shell at a time.
        self.close_palette(window, cx);
        self.close_quota(cx);
        self.close_menu(cx);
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
            .collect();
        let settings = cx.new(|cx| Settings::new(prefs, found, window, cx));
        let tells = cx.subscribe_in(&settings, window, |this, _, event, window, cx| {
            this.settings_told(event, window, cx)
        });
        self.settings = Some((settings, tells));
        self.press = None;
        cx.notify();
    }

    fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.take().is_some() {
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
            SettingsEvent::Changed(prefs) => self.apply(*prefs, cx),
            SettingsEvent::Close => self.close_settings(window, cx),
        }
    }

    /// Keep the choices `prefs`, and do the ones that change what is shown.
    fn apply(&mut self, prefs: Prefs, cx: &mut Context<Self>) {
        // The palette may have moved the scene on since the settings were
        // opened; the choice is what stands now.
        if self.backdrop.preset() != prefs.scene {
            self.backdrop.set_preset(prefs.scene);
        }
        if self.backdrop.eco() != prefs.still {
            self.backdrop.set_eco(prefs.still);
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

    /// Do what a command of the palette says.
    fn run(&mut self, id: CommandId, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            CommandId::Agent(index) => {
                if let Some(agent) = self.data.agents.get(index).cloned() {
                    self.start_session(&agent, cx);
                }
            }
            CommandId::Dashboard => self.navigate(Route::Dashboard, cx),
            CommandId::Overview => self.navigate(Route::MissionControl, cx),
            CommandId::ToggleSidebar => self.toggle_sidebar(cx),
            CommandId::ToggleRail => self.toggle_rail(cx),
            CommandId::NextWaiting => self.next_waiting(cx),
            CommandId::Settings => self.toggle_settings(window, cx),
            CommandId::Scene(preset) => {
                self.backdrop.set_preset(preset);
                cx.notify();
            }
            CommandId::Still(frozen) => {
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
        let sessions = &mut self.data.projects[project].sessions;
        sessions.push(Session {
            title: None,
            agent: agent.clone(),
            status: SessionStatus::Ready,
            updated_hours_ago: 0,
            running_for: "0h".into(),
        });
        self.data.focused = (project, sessions.len() - 1);
        // The card shows the session that had the focus.
        self.close_quota(cx);
        cx.notify();
    }

    /// Start the plain shell, as its key does.
    fn start_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run(CommandId::Agent(placeholder::SHELL), window, cx);
    }

    /// Go to the session that waits for the user after the focused one. It is
    /// shown where it was hidden.
    fn next_waiting(&mut self, cx: &mut Context<Self>) {
        if let Some(focused) = dock::next_waiting(&self.data) {
            self.data.focused = focused;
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
        // The shortcuts reach the shell while it, or anything in it, has the
        // focus. A window that has just opened has none, so the shell takes it,
        // unless the settings are up: they stand outside the shell's shortcuts
        // and take the keys themselves.
        if window.focused(cx).is_none() {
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

        let theme = cx.theme();
        let sidebar_width = self.sidebar_width(window);
        let tracker = self.press.is_some().then(|| drag_tracker(cx));
        let hint = self.press.filter(|press| press.dragging).and_then(|press| {
            self.sidebar
                .drag_hint(press.x, window.bounds().size.width.as_f32())
        });

        let side = match mode {
            SidebarMode::Hidden => None,
            _ => Some(sidebar::render(self, sidebar_width, cx)),
        };
        let main = main_pane::render(self, cx);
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
            .on_action(
                cx.listener(|this, _: &OpenOverview, _, cx| {
                    this.navigate(Route::MissionControl, cx)
                }),
            )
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
            .text_size(theme.font_size)
            .child(title_bar::render(self, cx))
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
            .children(edge_strips::render(self))
            .children(self.palette.as_ref().map(|(palette, _)| palette.clone()));
        self.backdrop.schedule(now, watched, window, cx);

        // The settings go over everything, outside the shell's key context,
        // so that nothing behind them runs on a keystroke.
        div()
            .id("window")
            .size_full()
            .relative()
            .child(shell)
            .children(self.quota.as_ref().map(|(card, _)| card.clone()))
            .children(self.settings.as_ref().map(|(settings, _)| settings.clone()))
            .children(self.menu.as_ref().map(|(menu, _)| menu.clone()))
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
