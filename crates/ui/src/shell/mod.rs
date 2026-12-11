//! The application shell: a title bar on top, the sidebar and the main pane below.
use std::{cell::Cell, rc::Rc};

pub mod backdrop;
pub mod dock;
pub mod edge_strips;
pub mod splitter;

mod main_pane;
mod sidebar;
mod title_bar;
mod widgets;

use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    AnyElement, App, Bounds, Context, DispatchPhase, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Render, Styled, TestSupportExt as _, Window,
    WindowVisibility, canvas, div, prelude::*, px,
};
use rust_i18n::t;

use crate::{perf, placeholder::Snapshot, theme::shell_colors};

pub use backdrop::Preset;
pub use splitter::{Density, DragHint, SidebarLayout, SidebarMode, SidebarWidth};

use backdrop::Backdrop;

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
    pub fn with_data(data: Snapshot, _cx: &mut Context<Self>) -> Self {
        Self {
            route: Route::Workspace,
            sidebar: SidebarLayout::DEFAULT,
            press: None,
            session_row: Rc::default(),
            backdrop: Backdrop::default(),
            data,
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

    fn session_row(&self) -> &Rc<Cell<Option<Bounds<Pixels>>>> {
        &self.session_row
    }

    fn navigate(&mut self, route: Route, cx: &mut Context<Self>) {
        self.route = route;
        cx.notify();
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

        let shell = div()
            .id("shell")
            .test_support()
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
            // scene included.
            .children(backdrop)
            .children(edge_strips::render(self));
        self.backdrop.schedule(now, watched, window, cx);

        shell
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
