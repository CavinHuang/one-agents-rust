//! Application bootstrap: assets, theme, Live runtime + Windows system tray,
//! and offline Preview scenarios for UI tests.
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::TitleBar;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Pixels, Result, Size, Task,
    TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};

use crate::{
    assets, perf,
    runtime::{AppPaths, RuntimeBridge},
    shell::{self, AppShell, live_workspace::LiveWorkspace},
    theme,
    tray::{TrayCommand, TrayController},
};

/// Size of the main window on first launch, in points.
const WINDOW_WIDTH: f32 = 1280.;
const WINDOW_HEIGHT: f32 = 720.;
/// Smallest the main window can be, in points.
const WINDOW_MIN_WIDTH: f32 = 960.;
const WINDOW_MIN_HEIGHT: f32 = 600.;
/// Where the traffic lights sit inside the 40-point title bar.
const TRAFFIC_LIGHT_X: f32 = 14.;
const TRAFFIC_LIGHT_Y: f32 = 13.;

/// Modes for offline UI acceptance, never interpreted as paths or command lines.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum PreviewScenario {
    #[default]
    Workspace,
    Empty,
    UsageRefreshFailure,
    SidebarError,
}

impl PreviewScenario {
    fn from_flag(flag: &str) -> Option<Self> {
        match flag {
            "--preview=workspace" => Some(Self::Workspace),
            "--preview=empty" => Some(Self::Empty),
            "--preview=sync-failure" => Some(Self::UsageRefreshFailure),
            "--preview=sidebar-error" => Some(Self::SidebarError),
            _ => None,
        }
    }
}

/// Start the desktop application. Launches Live mode by default, or an offline
/// Preview scenario when `--preview=*` is explicitly supplied.
pub fn run() {
    let preview = std::env::args()
        .skip(1)
        .find_map(|arg| PreviewScenario::from_flag(&arg));

    if let Some(scenario) = preview {
        run_preview(scenario);
    } else {
        run_live();
    }
}

/// Start OneRust in Live mode backed by `one-core`, `one-agents`, `one-pty`,
/// `one-worktree`, and (on Windows) single-process system tray residency.
pub fn run_live() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    perf::mark_launch();
    crate::set_locale("zh-CN");

    let paths = AppPaths::default_platform();
    let bridge = match RuntimeBridge::initialize(paths, None) {
        Ok(b) => Arc::new(b),
        Err(err) => {
            tracing::error!(%err, "failed to initialize Live RuntimeBridge; falling back to preview");
            run_preview(PreviewScenario::Workspace);
            return;
        }
    };

    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::init(cx);
            shell::init(cx);
            cx.set_global((*bridge).clone());

            let tray = TrayController::install().ok();

            // On Windows, closing the main window hides/keeps the app resident in
            // the system tray instead of terminating active agent sessions.
            #[cfg(not(windows))]
            {
                let b_close = Arc::clone(&bridge);
                cx.on_window_closed(move |cx, _| {
                    if cx.windows().is_empty() {
                        b_close.shutdown_all_active();
                        cx.quit();
                    }
                })
                .detach();
            }

            let main_handle: Arc<std::sync::Mutex<Option<(AnyWindowHandle, Entity<LiveWorkspace>)>>> =
                Arc::new(std::sync::Mutex::new(None));

            let b_open = Arc::clone(&bridge);
            let h_open = Arc::clone(&main_handle);
            cx.spawn(async move |cx| {
                let task = cx.update(|cx| open_live_window(cx, b_open));
                if let Ok(pair) = task.await {
                    if let Ok(mut guard) = h_open.lock() {
                        *guard = Some(pair);
                    }
                }
            })
            .detach();

            // Poll tray events and refresh tray tooltip counts periodically.
            if let Some(tray) = tray {
                let b_tray = Arc::clone(&bridge);
                let h_tray = Arc::clone(&main_handle);
                cx.spawn(async move |cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(250))
                            .await;
                        let (running, waiting) = b_tray.active_session_counts();
                        tray.update_counts(running, waiting);

                        if let Some(cmd) = tray.poll_command() {
                            match cmd {
                                TrayCommand::ShowMainWindow => {
                                    let b_reopen = Arc::clone(&b_tray);
                                    let h_reopen = Arc::clone(&h_tray);
                                    let _ = cx.update(|cx| {
                                        let has_live_window = !cx.windows().is_empty();
                                        if has_live_window {
                                            cx.activate(true);
                                        } else {
                                            let task = open_live_window(cx, b_reopen);
                                            cx.spawn(async move |_| {
                                                if let Ok(pair) = task.await {
                                                    if let Ok(mut guard) = h_reopen.lock() {
                                                        *guard = Some(pair);
                                                    }
                                                }
                                            })
                                            .detach();
                                        }
                                    });
                                }
                                TrayCommand::RequestQuit => {
                                    let (r, w) = b_tray.active_session_counts();
                                    if r + w == 0 {
                                        b_tray.shutdown_all_active();
                                        let _ = cx.update(|cx| cx.quit());
                                        break;
                                    } else {
                                        let b_reopen = Arc::clone(&b_tray);
                                        let h_reopen = Arc::clone(&h_tray);
                                        let _ = cx.update(|cx| {
                                            if let Ok(guard) = h_reopen.lock() {
                                                if let Some((win, entity)) = guard.as_ref() {
                                                    let _ = cx.update_window(*win, |_, _, cx| {
                                                        entity.update(cx, |ws, cx| {
                                                            ws.open_quit_confirmation(cx);
                                                        });
                                                    });
                                                    cx.activate(true);
                                                    return;
                                                }
                                            }
                                            let task = open_live_window(cx, b_reopen);
                                            cx.spawn(async move |cx| {
                                                if let Ok((win, entity)) = task.await {
                                                    let _ = cx.update_window(win, |_, _, cx| {
                                                        entity.update(cx, |ws, cx| {
                                                            ws.open_quit_confirmation(cx);
                                                        });
                                                    });
                                                    if let Ok(mut guard) = h_reopen.lock() {
                                                        *guard = Some((win, entity));
                                                    }
                                                }
                                            })
                                            .detach();
                                        });
                                    }
                                }
                            }
                        }
                    }
                })
                .detach();
            }
        });
}

/// Open the Live desktop workspace window backed by `RuntimeBridge`.
pub fn open_live_window(
    cx: &mut App,
    bridge: Arc<RuntimeBridge>,
) -> Task<Result<(AnyWindowHandle, Entity<LiveWorkspace>)>> {
    gpui_kit::open_window(main_window_options(cx), cx, move |w, cx| {
        cx.new(|cx| LiveWorkspace::new(bridge, w, cx))
    })
}

/// Open a named offline fixture in the native app.
pub fn run_preview(scenario: PreviewScenario) {
    perf::mark_launch();
    crate::set_locale("zh-CN");
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::init(cx);
            shell::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            open_preview_window(cx, scenario).detach_and_log_err(cx);
        });
}

/// Open the main window; resolves to its handle and the shell it shows.
pub fn open_main_window(cx: &mut App) -> Task<Result<(AnyWindowHandle, Entity<AppShell>)>> {
    open_preview_window(cx, PreviewScenario::Workspace)
}

/// Open a reproducible in-memory scenario using the normal native window.
pub fn open_preview_window(
    cx: &mut App,
    scenario: PreviewScenario,
) -> Task<Result<(AnyWindowHandle, Entity<AppShell>)>> {
    gpui_kit::open_window(main_window_options(cx), cx, move |w, cx| {
        cx.new(|cx| AppShell::preview(scenario, w, cx))
    })
}

/// The main window's bounds, minimum size and title-bar style.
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

/// Open a normal workspace on an explicitly chosen live display. Passing
/// both bounds and the display ID lets Windows convert to its own DPI.
#[cfg(windows)]
pub(crate) fn window_options_for_display(
    id: gpui_kit::DisplayId,
    cx: &App,
) -> Option<WindowOptions> {
    let visible = cx.find_display(id)?.visible_bounds();
    let fitted = size(
        px(WINDOW_WIDTH).min(visible.size.width),
        px(WINDOW_HEIGHT).min(visible.size.height),
    );
    let bounds = Bounds {
        origin: point(
            visible.origin.x + (visible.size.width - fitted.width) / 2.,
            visible.origin.y + (visible.size.height - fitted.height) / 2.,
        ),
        size: fitted,
    };
    Some(WindowOptions {
        display_id: Some(id),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..main_window_options(cx)
    })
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
