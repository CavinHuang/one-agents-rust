//! Renders the shell offscreen and writes each screen as a PNG, for comparison
//! with the reference screenshots in `docs/reference/screenshots`.
//!
//! Nothing appears on screen: the window is opened offscreen and read back from
//! the graphics device. Run from the workspace root:
//!
//! cargo run -p onerust-ui --example screenshots -- <output directory>

use std::{path::Path, sync::Arc};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, HeadlessAppContext, Pixels, Size, WindowBounds,
    WindowOptions, point, px, size,
};

use onerust_ui::{assets, shell::AppShell, theme};

// These repeat the same-named constants in `crates/ui/tests/support/mod.rs`; an example cannot import the test support module, so they must change together.
/// The window the reference screenshots were taken in.
const DESKTOP: Size<Pixels> = size(px(1826.), px(1009.));
/// The smallest window the application allows.
const MINIMUM: Size<Pixels> = size(px(960.), px(600.));

fn main() {
    let dir = std::env::args().nth(1).expect("an output directory");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the output directory can be created");

    for locale in ["zh-CN", "en"] {
        onerust_ui::set_locale(locale);

        let mut cx = context();
        let window = open(&mut cx, DESKTOP);
        shot(&mut cx, window, dir, &format!("workspace-{locale}"));
        click(&mut cx, window, "nav-dashboard");
        shot(&mut cx, window, dir, &format!("dashboard-{locale}"));
        click(&mut cx, window, "nav-mission-control");
        shot(&mut cx, window, dir, &format!("mission-control-{locale}"));
        click(&mut cx, window, "sidebar-divider");
        shot(&mut cx, window, dir, &format!("rail-{locale}"));

        let mut cx = context();
        let window = open(&mut cx, MINIMUM);
        shot(&mut cx, window, dir, &format!("minimum-{locale}"));
    }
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
    });
    cx
}

/// Open an invisible window of the given size showing a shell.
fn open(cx: &mut HeadlessAppContext, window_size: Size<Pixels>) -> AnyWindowHandle {
    let opening = cx.update(|cx| {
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
            |_, cx| cx.new(AppShell::new),
        )
    });
    cx.run_until_parked();
    ready(opening).expect("the window opens").0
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

fn click(cx: &mut HeadlessAppContext, window: AnyWindowHandle, id: &'static str) {
    cx.update_window(window, |_, window, cx| window.click(id, cx))
        .unwrap();
}

/// Draw the window and save it as `<dir>/<name>.png`.
fn shot(cx: &mut HeadlessAppContext, window: AnyWindowHandle, dir: &Path, name: &str) {
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    let image = cx.capture_screenshot(window).expect("offscreen rendering");
    let path = dir.join(format!("{name}.png"));
    image.save(&path).expect("the screenshot can be written");
    println!("{} {}x{}", path.display(), image.width(), image.height());
}
