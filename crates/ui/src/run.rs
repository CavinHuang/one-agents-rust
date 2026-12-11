//! Application bootstrap: assets, theme and the main window.
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::TitleBar;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Pixels, Result, Size, Task,
    TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};
use gpui_kit::{Context, Render, Styled, TestSupportExt as _, Window, div, prelude::*};

use crate::{assets, perf, theme};

/// Size of the main window on first launch, in points.
const WINDOW_WIDTH: f32 = 1280.;
const WINDOW_HEIGHT: f32 = 720.;
/// Smallest the main window can be, in points.
const WINDOW_MIN_WIDTH: f32 = 960.;
const WINDOW_MIN_HEIGHT: f32 = 600.;
/// Where the traffic lights sit inside the 40-point title bar.
const TRAFFIC_LIGHT_X: f32 = 14.;
const TRAFFIC_LIGHT_Y: f32 = 13.;

/// Start the desktop application and block until its last window closes.
pub fn run() {
    perf::mark_launch();
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            theme::init(cx);
            open_main_window(cx).detach_and_log_err(cx);
        });
}

/// Open the main window; resolves to its handle and the view it shows.
pub fn open_main_window(cx: &mut App) -> Task<Result<(AnyWindowHandle, Entity<Boot>)>> {
    gpui_kit::open_window(main_window_options(cx), cx, |_, cx| cx.new(Boot::new))
}

/// What the window shows until the shell is assembled: a surface in the theme's
/// colors.
pub struct Boot;

impl Boot {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Boot {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        perf::log_first_frame();
        div()
            .id("boot")
            .test_support()
            .size_full()
            .bg(cx.theme().background)
    }
}

/// The main window's size, limits and title bar.
pub fn main_window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(centered(
            size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)),
            cx,
        ))),
        window_min_size: Some(size(px(WINDOW_MIN_WIDTH), px(WINDOW_MIN_HEIGHT))),
        titlebar: Some(TitlebarOptions {
            traffic_light_position: Some(point(px(TRAFFIC_LIGHT_X), px(TRAFFIC_LIGHT_Y))),
            ..TitleBar::title_bar_options()
        }),
        ..TitleBar::window_options()
    }
}

/// Place a window of the given size in the middle of the primary display.
fn centered(size: Size<Pixels>, cx: &App) -> Bounds<Pixels> {
    let origin = cx
        .primary_display()
        .map(|display| {
            let visible = display.visible_bounds();
            point(
                visible.origin.x + (visible.size.width - size.width) / 2.,
                visible.origin.y + (visible.size.height - size.height) / 2.,
            )
        })
        .unwrap_or_else(|| point(px(80.), px(60.)));
    Bounds { origin, size }
}
