//! Renders the shell offscreen and writes each screen as a PNG, for comparison
//! with the reference screenshots in `docs/reference/screenshots`.
//!
//! Nothing appears on screen: the window is opened offscreen and read back from
//! the graphics device. Run from the workspace root:
//!
//! cargo run -p onerust-ui --example screenshots -- <output directory> [prefix]

use std::{cell::RefCell, path::Path, rc::Rc, sync::Arc};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, ElementId, Entity, HeadlessAppContext,
    Pixels, ScrollDelta, Size, WindowBounds, WindowOptions, point, px, size,
};

use onerust_ui::{
    assets,
    placeholder::{SessionStatus, Snapshot},
    shell::{AppShell, Preset, settings::Tab},
    theme,
};

// These repeat the same-named constants in `crates/ui/tests/support/mod.rs`; an example cannot import the test support module, so they must change together.
// The shots to take: those whose name begins with the given text, or all.
thread_local! {
    static ONLY: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The window the reference screenshots were taken in.
const DESKTOP: Size<Pixels> = size(px(1826.), px(1009.));
/// The smallest window the application allows.
const MINIMUM: Size<Pixels> = size(px(960.), px(600.));
/// A laptop's screen, where the sidebar is narrower.
const LAPTOP: Size<Pixels> = size(px(1512.), px(893.));

fn main() {
    let dir = std::env::args().nth(1).expect("an output directory");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the output directory can be created");
    // Only the shots whose name begins with this, when it is given.
    ONLY.with(|only| *only.borrow_mut() = std::env::args().nth(2));

    for locale in ["zh-CN", "en"] {
        onerust_ui::set_locale(locale);

        let mut cx = context();
        let (window, _view) = open(&mut cx, DESKTOP, Snapshot::sample());
        shot(&mut cx, window, dir, &format!("workspace-{locale}"));
        // The same frame without the backdrop, for measuring colors on.
        edit(&mut cx, &_view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        shot(&mut cx, window, dir, &format!("workspace-still-{locale}"));
        edit(&mut cx, &_view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Rainy)
        });
        click(&mut cx, window, "nav-dashboard");
        shot(&mut cx, window, dir, &format!("dashboard-{locale}"));
        click(&mut cx, window, "nav-mission-control");
        shot(&mut cx, window, dir, &format!("mission-control-{locale}"));
        click(&mut cx, window, "sidebar-divider");
        shot(&mut cx, window, dir, &format!("rail-{locale}"));

        let mut cx = context();
        let (window, _view) = open(&mut cx, MINIMUM, Snapshot::sample());
        shot(&mut cx, window, dir, &format!("minimum-{locale}"));

        // A session that waits for the user lights the shell up in the color
        // of that state and puts a strip at the window's edge. The scene is
        // left on for the first shot and switched off for measuring on.
        let mut cx = context();
        let (window, _view) = open(&mut cx, DESKTOP, waiting());
        shot(&mut cx, window, dir, &format!("workspace-waiting-{locale}"));
        edit(&mut cx, &_view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        shot(
            &mut cx,
            window,
            dir,
            &format!("workspace-waiting-still-{locale}"),
        );

        // The same on a laptop's screen, where the sidebar is narrower.
        let mut cx = context();
        let (window, _view) = open(&mut cx, LAPTOP, waiting());
        edit(&mut cx, &_view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        shot(
            &mut cx,
            window,
            dir,
            &format!("laptop-waiting-still-{locale}"),
        );
        click(&mut cx, window, "sidebar-divider");
        shot(
            &mut cx,
            window,
            dir,
            &format!("rail-waiting-still-{locale}"),
        );

        // The command palette, brought up by its key, with nothing and then
        // with something typed. The scene is off, so its colors can be
        // measured on it.
        let mut cx = context();
        let (window, view) = open(&mut cx, DESKTOP, Snapshot::sample());
        edit(&mut cx, &view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        press(&mut cx, window, "cmd-k");
        shot(&mut cx, window, dir, &format!("palette-still-{locale}"));
        type_text(&mut cx, window, "start");
        shot(
            &mut cx,
            window,
            dir,
            &format!("palette-query-still-{locale}"),
        );

        // The settings, brought up by their key: each tab from the top, and
        // the two tabs that are taller than their window as far down as they
        // go.
        let mut cx = context();
        let (window, _view) = open(&mut cx, DESKTOP, Snapshot::sample());
        press(&mut cx, window, "cmd-,");
        shot(
            &mut cx,
            window,
            dir,
            &format!("settings-appearance-{locale}"),
        );
        scroll(&mut cx, window);
        shot(
            &mut cx,
            window,
            dir,
            &format!("settings-appearance-end-{locale}"),
        );
        click(&mut cx, window, tab(Tab::General));
        shot(&mut cx, window, dir, &format!("settings-general-{locale}"));
        scroll(&mut cx, window);
        shot(
            &mut cx,
            window,
            dir,
            &format!("settings-general-end-{locale}"),
        );
        click(&mut cx, window, tab(Tab::Agents));
        shot(&mut cx, window, dir, &format!("settings-agents-{locale}"));

        // The menu of a session and the menu of a project, each opened by a
        // press of the right button, and the menu of a session with the
        // pointer on the line that offers a review. The scene is off, so the
        // menus can be measured on them.
        let mut cx = context();
        let (window, view) = open(&mut cx, DESKTOP, Snapshot::sample());
        edit(&mut cx, &view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        right_click(&mut cx, window, session(0));
        shot(&mut cx, window, dir, &format!("menu-session-{locale}"));
        hover(&mut cx, window, entry(3));
        shot(&mut cx, window, dir, &format!("menu-review-{locale}"));
        press(&mut cx, window, "escape");
        right_click(&mut cx, window, project(0));
        shot(&mut cx, window, dir, &format!("menu-project-{locale}"));

        // The card with the focused session's quota, brought up by a press on
        // the capsule in the title bar, with the pointer off its way to the
        // dashboard and then on it. The session waits for the user, as in the
        // reference, and the scene is off, so the card can be measured on it.
        let mut cx = context();
        let (window, view) = open(&mut cx, DESKTOP, waiting());
        edit(&mut cx, &view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        click(&mut cx, window, "title-agent");
        shot(&mut cx, window, dir, &format!("quota-still-{locale}"));
        hover(&mut cx, window, ElementId::from("quota-dashboard"));
        shot(&mut cx, window, dir, &format!("quota-link-still-{locale}"));

        // Offscreen nothing watches the window, so the scenes hold still. Each
        // one is moved forward by hand before it is photographed.
        for (preset, name, seconds) in [
            (Preset::Fireflies, "fireflies", 3.),
            (Preset::Bokeh, "bokeh", 3.),
        ] {
            let mut cx = context();
            let (window, view) = open(&mut cx, DESKTOP, Snapshot::sample());
            edit(&mut cx, &view, |shell, _| {
                shell.backdrop_mut().set_preset(preset)
            });
            draw(&mut cx, window);
            edit(&mut cx, &view, |shell, _| {
                shell.backdrop_mut().step(seconds)
            });
            shot(&mut cx, window, dir, &format!("backdrop-{name}-{locale}"));
        }
        // Meteors come when an agent finishes; lightning and the sweep of light
        // come at random, so the first one is waited for.
        for (name, preset, ahead, waiting) in [
            ("starfall", Preset::Starfall, 0.35, None),
            (
                "lightning",
                Preset::Rainy,
                0.12,
                Some(striking as fn(&AppShell) -> bool),
            ),
            ("sweep", Preset::Bokeh, 0.9, Some(sweeping)),
        ] {
            let mut cx = context();
            let (window, view) = open(&mut cx, DESKTOP, Snapshot::sample());
            edit(&mut cx, &view, |shell, _| {
                shell.backdrop_mut().set_preset(preset)
            });
            draw(&mut cx, window);
            match waiting {
                None => edit(&mut cx, &view, |shell, _| shell.backdrop().celebrate()),
                Some(waiting) => {
                    for _ in 0..600 {
                        edit(&mut cx, &view, |shell, _| shell.backdrop_mut().step(0.1));
                        if with(&cx, &view, waiting) {
                            break;
                        }
                    }
                }
            }
            edit(&mut cx, &view, |shell, _| shell.backdrop_mut().step(ahead));
            shot(&mut cx, window, dir, &format!("backdrop-{name}-{locale}"));
        }
    }
}

/// The sample workspace, with its session waiting for the user.
fn waiting() -> Snapshot {
    let mut snapshot = Snapshot::sample();
    snapshot.projects[0].sessions[0].status = SessionStatus::Waiting;
    snapshot
}

fn striking(shell: &AppShell) -> bool {
    shell.backdrop().striking()
}

fn sweeping(shell: &AppShell) -> bool {
    shell.backdrop().sweeping()
}

/// Change the shell through its view.
fn edit(
    cx: &mut HeadlessAppContext,
    view: &Entity<AppShell>,
    change: impl FnOnce(&mut AppShell, &mut Context<AppShell>),
) {
    cx.update(|cx| view.update(cx, change));
}

/// Read the shell through its view.
fn with(cx: &HeadlessAppContext, view: &Entity<AppShell>, read: fn(&AppShell) -> bool) -> bool {
    view.read_with(cx, |shell, _| read(shell))
}

/// Draw one frame of the window.
fn draw(cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .expect("the window is open");
}

/// An application set up the way [`onerust_ui::run`] sets it up, with a
/// renderer that can be read back.
fn context() -> HeadlessAppContext {
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(assets::AppAssets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::init(cx);
        onerust_ui::shell::init(cx);
    });
    cx
}

/// Open an invisible window of the given size showing a shell driven by
/// `data`.
fn open(
    cx: &mut HeadlessAppContext,
    window_size: Size<Pixels>,
    data: Snapshot,
) -> (AnyWindowHandle, Entity<AppShell>) {
    let view = Rc::new(RefCell::new(None));
    let opening = cx.update(|cx| {
        let view = view.clone();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(-10000.), px(-10000.)),
                    size: window_size,
                })),
                focus: false,
                show: false,
                ..Default::default()
            },
            cx,
            move |_, cx| {
                let shell = cx.new(|cx| AppShell::with_data(data, cx));
                *view.borrow_mut() = Some(shell.clone());
                shell
            },
        )
    });
    cx.run_until_parked();
    (
        ready(opening).expect("the window opens").0,
        view.borrow_mut()
            .take()
            .expect("the window ran its builder"),
    )
}

/// The output of a task the executor has already run to completion.
fn ready<T: 'static>(task: gpui_kit::Task<T>) -> T {
    use std::future::Future as _;
    let mut task = std::pin::pin!(task);
    match task
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("the window has not opened; run the executor first"),
    }
}

fn click(cx: &mut HeadlessAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    let id = id.into();
    cx.update_window(window, |_, window, cx| window.click(id, cx))
        .unwrap();
}

/// A tab of the settings, in the window.
fn tab(tab: Tab) -> ElementId {
    ElementId::NamedInteger("settings-tab".into(), tab as u64)
}

/// The card of a session, and of a project, in the window.
fn session(session: u64) -> ElementId {
    ElementId::NamedInteger("session-card".into(), session)
}

fn project(project: u64) -> ElementId {
    ElementId::NamedInteger("project-card".into(), project)
}

/// A line of the menu that offers something, counted from the top.
fn entry(entry: u64) -> ElementId {
    ElementId::NamedInteger("menu-entry".into(), entry)
}

/// Press the right button on something in the window.
fn right_click(cx: &mut HeadlessAppContext, window: AnyWindowHandle, id: ElementId) {
    cx.update_window(window, |_, window, cx| window.right_click(id, cx))
        .unwrap();
}

/// Rest the pointer on something in the window.
fn hover(cx: &mut HeadlessAppContext, window: AnyWindowHandle, id: ElementId) {
    cx.update_window(window, |_, window, cx| window.hover(id, cx))
        .unwrap();
}

/// Turn the wheel over whatever is under the pointer until it can scroll no
/// further.
fn scroll(cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, window, cx| {
        for _ in 0..40 {
            window.scroll(
                "settings-sections",
                ScrollDelta::Pixels(point(px(0.), px(100.))),
                cx,
            );
        }
    })
    .unwrap();
}

/// Press a key combination in the window, as `cmd-k` writes it.
fn press(cx: &mut HeadlessAppContext, window: AnyWindowHandle, key: &str) {
    cx.update_window(window, |_, window, cx| window.press(key, cx))
        .unwrap();
}

/// Type text into whatever has the focus.
fn type_text(cx: &mut HeadlessAppContext, window: AnyWindowHandle, text: &str) {
    cx.update_window(window, |_, window, cx| window.input(text, cx))
        .unwrap();
}

/// Draw the window and save it as `<dir>/<name>.png`.
fn shot(cx: &mut HeadlessAppContext, window: AnyWindowHandle, dir: &Path, name: &str) {
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    if ONLY.with(|only| {
        only.borrow()
            .as_deref()
            .is_some_and(|only| !name.starts_with(only))
    }) {
        return;
    }
    let image = cx.capture_screenshot(window).expect("offscreen rendering");
    let path = dir.join(format!("{name}.png"));
    image.save(&path).expect("the screenshot can be written");
    println!("{} {}x{}", path.display(), image.width(), image.height());
}
