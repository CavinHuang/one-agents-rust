//! The standalone About window. All geometry is in logical points.
use super::workbench::tr;
use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Corners, FocusHandle, FontWeight, Global,
    KeyDownEvent, MouseButton, PathBuilder, Render, Subscription, Task, TaskExt as _,
    TestSupportExt as _, TitlebarOptions, Window, WindowBounds, WindowKind, WindowOptions,
    WindowVisibility, canvas, div, fill, point, prelude::*, px, rgb, rgba, size,
};
use std::time::{Duration, Instant};

pub const WIDTH: f32 = 640.;
pub const HEIGHT: f32 = 440.;
const PERIOD: f32 = 9.88;
pub const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"), " · Build 1");
struct AboutWindow(AnyWindowHandle);
impl Global for AboutWindow {}

pub(super) fn open(parent: &Window, c: &mut App) {
    if let Some(handle) = c.try_global::<AboutWindow>().map(|slot| slot.0)
        && c.update_window(handle, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let center = parent.bounds().center();
    let bounds = Bounds::new(
        point(center.x - px(WIDTH / 2.), center.y - px(HEIGHT / 2.)),
        size(px(WIDTH), px(HEIGHT)),
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id: parent.display(c).map(|display| display.id()),
        // A standalone fixed-size dialog has only a native Close button on Windows.
        kind: if cfg!(windows) {
            WindowKind::Dialog
        } else {
            WindowKind::Normal
        },
        is_minimizable: !cfg!(windows),
        is_resizable: false,
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: !cfg!(windows),
            traffic_light_position: cfg!(target_os = "macos").then(|| point(px(14.), px(12.))),
        }),
        ..Default::default()
    };
    gpui_kit::open_window(options, c, |w, c| {
        c.set_global(AboutWindow(w.window_handle()));
        w.set_window_title(tr("ui.about_onerust"));
        #[cfg(windows)]
        windows_client::schedule(w);
        c.new(|c| About::new(w, c))
    })
    .detach_and_log_err(c);
}

#[cfg(windows)]
mod windows_client {
    use super::{HEIGHT, WIDTH};
    use gpui_kit::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ptr;
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                GetClientRect, GetWindowRect, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
                SetWindowPos,
            },
        },
    };

    pub fn schedule(window: &Window) {
        let handle = window.window_handle();
        window.on_next_frame(move |_, c| {
            // Run the native resize outside GPUI's window update: Windows
            // can synchronously deliver WM_SIZE to this same window.
            c.spawn(async move |cx| {
                if let Ok(Some(fix)) = handle.update(cx, |_, w, _| measure(w)) {
                    fix.apply();
                }
            })
            .detach();
        });
    }

    struct Fix {
        hwnd: HWND,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    }

    fn measure(window: &Window) -> Option<Fix> {
        let RawWindowHandle::Win32(raw) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let hwnd = raw.hwnd.get() as HWND;
        let mut outer = RECT::default();
        let mut client = RECT::default();
        // SAFETY: HWND belongs to the live About window borrowed above. The
        // getters only read geometry and write to our initialized RECTs.
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0
            || unsafe {
                GetWindowRect(hwnd, &mut outer) == 0 || GetClientRect(hwnd, &mut client) == 0
            }
        {
            return None;
        }
        let dx = corrected_delta(WIDTH, dpi, client.right - client.left);
        let dy = corrected_delta(HEIGHT, dpi, client.bottom - client.top);
        if dx == 0 && dy == 0 {
            return None;
        }
        Some(Fix {
            hwnd,
            x: outer.left - dx / 2,
            y: outer.top - dy / 2,
            width: outer.right - outer.left + dx,
            height: outer.bottom - outer.top + dy,
        })
    }

    fn corrected_delta(target: f32, dpi: u32, measured: i32) -> i32 {
        let scale = dpi as f32 / 96.;
        let wanted = (target * scale).round() as i32;
        let delta = wanted - measured;
        if measured <= 0 || delta.abs() > (64. * scale).round() as i32 {
            0
        } else {
            delta
        }
    }

    impl Fix {
        fn apply(self) {
            // SAFETY: no await happens after measurement. This is the live,
            // app-owned About window on the UI thread. Adjust only its
            // dimensions and position, without changing z-order or focus.
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    ptr::null_mut(),
                    self.x,
                    self.y,
                    self.width,
                    self.height,
                    SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER,
                );
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn client_geometry_uses_the_actual_monitor_dpi() {
            assert_eq!(corrected_delta(WIDTH, 120, 782), 18);
            assert_eq!(corrected_delta(HEIGHT, 120, 503), 47);
            assert_eq!(corrected_delta(WIDTH, 96, 640), 0);
            assert_eq!(corrected_delta(HEIGHT, 96, 0), 0);
        }
    }
}

// Retain a short, time-based wake so motion is independent of the mouse polling rate.
#[derive(Clone, Copy, Default)]
struct Glow {
    x: f32,
    y: f32,
    intensity: f32,
}
impl Glow {
    fn weight(self, x: f32, y: f32) -> f32 {
        let r2 = ((x - self.x).powi(2) + (y - self.y).powi(2)) / 104f32.powi(2);
        (1. - r2).max(0.).powi(3) * self.intensity
    }
}

#[derive(Default)]
struct Pointer {
    target: Option<(f32, f32)>,
    spots: [Glow; 3],
    last: Option<Instant>,
}
impl Pointer {
    fn enter(&mut self, x: f32, y: f32) {
        if self.target.is_none() {
            for spot in &mut self.spots {
                spot.x = x;
                spot.y = y;
            }
        }
        self.target = Some((x, y));
    }
    fn sample(&mut self, now: Instant) -> [Glow; 3] {
        let dt = self.last.replace(now).map_or(0.04, |prev| {
            now.saturating_duration_since(prev).as_secs_f32()
        });
        for (spot, speed) in self.spots.iter_mut().zip([52., 18., 9.]) {
            if let Some((x, y)) = self.target {
                let k = 1. - (-dt * speed).exp();
                spot.x += (x - spot.x) * k;
                spot.y += (y - spot.y) * k;
                spot.intensity += (1. - spot.intensity) * (1. - (-dt * 26.).exp());
            } else {
                spot.intensity *= (-dt * 11.).exp();
                if spot.intensity < 0.004 {
                    spot.intensity = 0.;
                }
            }
        }
        self.spots
    }
}

pub struct About {
    pointer: Pointer,
    focus: FocusHandle,
    _activation: Subscription,
    start: Instant,
    tick: Option<Task<()>>,
    copied: Option<Task<()>>,
}
impl About {
    pub fn new(w: &mut Window, c: &mut Context<Self>) -> Self {
        let focus = c.focus_handle();
        focus.focus(w, c);
        Self {
            focus,
            pointer: Pointer::default(),
            start: c.background_executor().now(),
            tick: None,
            copied: None,
            _activation: c.observe_window_activation(w, |s, w, c| {
                if !w.is_window_active() {
                    s.pointer = Pointer::default();
                }
                c.notify()
            }),
        }
    }
    fn copy(&mut self, c: &mut Context<Self>) {
        c.write_to_clipboard(gpui_kit::ClipboardItem::new_string(format!(
            "OneRust {VERSION}"
        )));
        self.copied = Some(c.spawn(async move |view, c| {
            c.background_executor()
                .timer(Duration::from_millis(1600))
                .await;
            let _ = view.update(c, |s, c| {
                s.copied = None;
                c.notify()
            });
        }));
        c.notify()
    }
}

fn paint(t: f32, spots: [Glow; 3], light: bool, w: &mut Window) {
    let tone = |dark, pale| if light { pale } else { dark };
    let tau = std::f32::consts::TAU;
    let angle = t * tau / PERIOD;
    let wave = (angle * 3.).sin();
    let pulse = 0.5 + 0.5 * wave;
    let rect = |w: &mut Window, x, y, width, height, r, color: u32, alpha: f32| {
        let bounds = Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
        w.paint_quad(
            fill(bounds, gpui_kit::Hsla::from(rgb(color)).opacity(alpha))
                .corner_radii(Corners::all(px(r))),
        );
    };
    // Nested pools of light behind the wordmark and the terminal prompt.
    for (radius, opacity) in [
        (340., 0.06),
        (266., 0.09),
        (205., 0.12),
        (150., 0.11),
        (102., 0.18),
        (54., 0.25),
    ] {
        let r = radius * (1. + wave * 0.045);
        rect(
            w,
            320. - r,
            220. - r,
            2. * r,
            2. * r,
            r,
            tone(0x384e85, 0xbd8d7a),
            opacity * 0.63,
        );
    }
    for radius in [67., 43., 25.] {
        let r = radius + wave * 3.;
        rect(
            w,
            161. - r,
            111. - r,
            2. * r,
            2. * r,
            r,
            tone(0x7393d9, 0xc5a18f),
            0.06 + pulse * 0.04,
        );
    }
    let [head, mid, tail] = spots;
    if head.intensity > 0. {
        for i in 1..=18 {
            let r = i as f32 * 5.;
            rect(
                w,
                head.x - r,
                head.y - r,
                2. * r,
                2. * r,
                r,
                tone(0x527fed, 0xaa795f),
                head.intensity * 0.012,
            );
        }
    }
    let sweep = (t - 2.98) * 490.;
    for iy in 0..28 {
        for ix in 0..47 {
            let x = 6. + ix as f32 * 13.95;
            let y = 5. + iy as f32 * 16.3;
            let distance = (x - 320.).hypot(y - 220.);
            let ring = ((distance * 0.033 - angle * 4. - 2.2).cos().max(0.)).powi(4);
            let noise = ((ix * 59 + iy * 71 + ix * iy * 19) % 97) as f32 / 97.;
            let glow = (1. - distance / 365.).max(0.);
            let scan = (1. - (x + y * 0.46 - sweep).abs() / 74.).max(0.);
            let alpha = (0.14 + 0.24 * noise + ring * 0.48) * glow;
            let logo_dot = (x - 205.).abs() < 50. && (y - 110.).abs() < 35.;
            let near = head.weight(x, y);
            let wake = (near * 0.8 + mid.weight(x, y) * 0.38 + tail.weight(x, y) * 0.22).min(1.);
            let h = 1.4 + ring * 5. * noise + scan * 10. + wake * (2. + noise * 5.);
            let x = x + (x - head.x) * near * 0.24;
            let y = y + (y - head.y) * near * 0.24 - wake * 2.;
            rect(
                w,
                x,
                y,
                1.45 + 2. * wake,
                h,
                0.7 + wake,
                if near > 0.36 {
                    0xadfaff
                } else if wake > 0.09 {
                    0x79baff
                } else if scan > 0. {
                    0x6ff9f2
                } else if y > 120. {
                    0xafabff
                } else {
                    0x749deb
                },
                (alpha + scan * glow + wake * 0.86).min(1.),
            );
            if logo_dot {
                rect(
                    w,
                    x - 1.5,
                    y,
                    4.5,
                    4.5,
                    1.,
                    0x85baff,
                    0.32 + noise * 0.42 + near * 0.24,
                );
            }
        }
    }
    let polygon = |w: &mut Window, pts: &[(f32, f32)], color, alpha| {
        let mut path = PathBuilder::fill();
        for (index, &(x, y)) in pts.iter().enumerate() {
            if index == 0 {
                path.move_to(point(px(x), px(y)))
            } else {
                path.line_to(point(px(x), px(y)))
            }
        }
        path.close();
        if let Ok(path) = path.build() {
            w.paint_path(path, gpui_kit::Hsla::from(rgb(color)).opacity(alpha))
        }
    };
    // A narrow wash of light crosses the top third of the dot field.
    if (-80.0..760.0).contains(&sweep) {
        for (width, opacity) in [(75., 0.035), (32., 0.045), (3., 0.09)] {
            polygon(
                w,
                &[
                    (sweep - width, 55.),
                    (sweep + width, 55.),
                    (sweep - 85. + width, 179.),
                    (sweep - 85. - width, 179.),
                ],
                0x7eedff,
                opacity,
            );
        }
    }
    for i in -3i32..=3 {
        for j in 0..4 - i.abs() {
            let x = 94. + j as f32 * 14. + (3 - i.abs()) as f32 * 13.;
            let y = 111. + i as f32 * 16.3;
            let alpha = 0.47 + 0.32 * (angle * 6. - j as f32 * 1.2).cos();
            polygon(
                w,
                &[
                    (x, y - 3.),
                    (x + 5., y),
                    (x, y + 3.),
                    (x, y + 1.5),
                    (x + 2.6, y),
                    (x, y - 1.5),
                ],
                0xdce6ff,
                alpha,
            );
        }
    }
    let x = 128. + wave * 1.3 + head.weight(163., 111.) * 6.;
    let y = 111.;
    let mark = |w: &mut Window, pts: &[(f32, f32)], color| {
        polygon(
            w,
            &pts.iter()
                .map(|&(dx, dy)| (x + dx, y + dy))
                .collect::<Vec<_>>(),
            color,
            1.,
        );
    };
    rect(
        w,
        x + 45.,
        y - 15.,
        23.,
        30.,
        5.,
        tone(0x7ca2db, 0x9e5431),
        1.,
    );
    mark(
        w,
        &[(34., -15.), (52., -15.), (52., 15.), (34., 15.), (49., 0.)],
        tone(0x7ca2db, 0x9e5431),
    );
    mark(
        w,
        &[(0., -28.), (15., -28.), (43., 0.), (28., 0.)],
        tone(0xeaf0f9, 0x25211d),
    );
    mark(
        w,
        &[(0., 28.), (15., 28.), (43., 0.), (28., 0.)],
        tone(0x929eb8, 0x81786b),
    );
    let blink = 0.5 + 0.5 * (angle * 10.).cos();
    rect(
        w,
        499.,
        88.,
        16.,
        46.,
        7.,
        tone(0x7babff, 0x934c31),
        0.05 + blink * 0.12,
    );
    rect(
        w,
        505.,
        95.,
        4.,
        32.,
        1.,
        tone(0xa7caff, 0xa96b56),
        0.22 + blink * 0.74,
    );
    for (y, x0, x1) in [(251., 213., 427.), (405., 116., 236.), (405., 404., 524.)] {
        for i in 0..48 {
            let k = i as f32 / 48.;
            let a = if y < 300. {
                1. - (2. * k - 1.).abs()
            } else if x0 < 320. {
                k
            } else {
                1. - k
            };
            rect(
                w,
                x0 + k * (x1 - x0),
                y,
                (x1 - x0) / 48. + 0.1,
                1.,
                0.,
                tone(0x7da5f6, 0x9c7f6a),
                a * 0.38,
            );
        }
    }
}
impl Render for About {
    fn render(&mut self, w: &mut Window, c: &mut Context<Self>) -> impl IntoElement {
        let reduce = c.reduce_motion();
        let light = !c.theme().is_dark();
        let tone = |dark, pale| if light { pale } else { dark };
        let t = if reduce {
            0.
        } else {
            c.background_executor()
                .now()
                .duration_since(self.start)
                .as_secs_f32()
                % PERIOD
        };
        if !reduce
            && w.is_window_active()
            && w.visibility() == WindowVisibility::Visible
            && self.tick.is_none()
        {
            self.tick = Some(c.spawn(async move |view, c| {
                c.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                let _ = view.update(c, |s, c| {
                    s.tick = None;
                    c.notify()
                });
            }));
        }
        let band = |y, h| {
            div()
                .absolute()
                .top(px(y))
                .left_0()
                .w_full()
                .h(px(h))
                .flex()
                .items_center()
                .justify_center()
        };
        let copied = self.copied.is_some();
        let spots = if reduce {
            [Glow::default(); 3]
        } else {
            self.pointer.sample(c.background_executor().now())
        };
        div()
            .id("about-window")
            .test_support()
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(gpui_kit::linear_gradient(
                180.,
                gpui_kit::linear_color_stop(rgb(tone(0x060811, 0xffffff)), 0.),
                gpui_kit::linear_color_stop(rgb(tone(0x060811, 0xf0ece3)), 1.),
            ))
            .on_mouse_move(c.listener(|s, event: &gpui_kit::MouseMoveEvent, _, c| {
                if !c.reduce_motion() {
                    s.pointer
                        .enter(event.position.x.as_f32(), event.position.y.as_f32());
                    c.notify();
                }
            }))
            .on_hover(c.listener(|s, inside: &bool, _, c| {
                if !inside && s.pointer.target.take().is_some() {
                    c.notify()
                }
            }))
            .on_key_down(c.listener(|s, e: &KeyDownEvent, w, c| {
                let key = &e.keystroke;
                let primary = key.modifiers.platform || (cfg!(windows) && key.modifiers.control);
                if key.key == "escape" || (primary && key.key == "w") {
                    w.remove_window()
                } else if primary && key.key == "c" {
                    s.copy(c)
                }
            }))
            .child(
                canvas(|_, _, _| {}, move |_, _, w, _| paint(t, spots, light, w))
                    .absolute()
                    .inset_0(),
            )
            .child(
                band(69., 89.)
                    .pl(px(73.))
                    .font_family(if cfg!(windows) {
                        "Segoe UI"
                    } else {
                        "Avenir Next"
                    })
                    .text_size(px(69.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(tone(0xf0f6fa, 0x221d18)))
                    .child("OneRust"),
            )
            .child(
                band(159., 25.).child(
                    div()
                        .id("about-version")
                        .test_support()
                        .cursor_pointer()
                        .rounded_full()
                        .border_1()
                        .border_color(rgba(tone(0x80adf460, 0xa97b6255)))
                        .bg(rgba(tone(0x5372aa2d, 0xbe86602b)))
                        .hover(|v| {
                            v.bg(rgba(tone(0x507dbc88, 0xd5b09888)))
                                .border_color(rgb(tone(0x9cdbff, 0xab7960)))
                                .text_color(rgb(tone(0xf0faff, 0x633821)))
                        })
                        .min_w(px(134.))
                        .justify_center()
                        .px(px(13.))
                        .h(px(24.))
                        .flex()
                        .items_center()
                        .font_family(super::prefs::FONTS[0])
                        .text_size(px(11.))
                        .text_color(rgb(if copied {
                            tone(0x91e7c5, 0x2a6446)
                        } else {
                            tone(0x93baf0, 0x875637)
                        }))
                        .child(if copied {
                            format!("✓  {}", tr("ui.copied"))
                        } else {
                            VERSION.to_string()
                        })
                        .on_click(c.listener(|s, _, _, c| s.copy(c))),
                ),
            )
            .child(
                band(211., 32.)
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(tone(0xe6ebf5, 0x24201a)))
                    .child("A L L   A G E N T S   I N   O N E ."),
            )
            .child(
                band(260., 27.)
                    .text_size(px(14.))
                    .text_color(rgb(tone(0x9da5b3, 0x584e42)))
                    .child(tr("app.slogan")),
            )
            .child(
                div()
                    .id("about-footer")
                    .test_support()
                    .absolute()
                    // At the verified Windows client size the reference
                    // baseline is four logical points higher than the old footer.
                    .bottom(px(if cfg!(windows) { 23. } else { 19. }))
                    .left_0()
                    .w_full()
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .font_family(super::prefs::FONTS[0])
                    .text_size(px(11.))
                    .text_color(rgb(tone(0x777d86, 0x62574c)))
                    .child("Powered by ")
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(tone(0xdce8f9, 0x31241c)))
                            .child("Rust + GPUI"),
                    ),
            )
            .when(!cfg!(windows), |el| {
                el.child(
                    band(0., 37.).on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move()),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_leaves_a_short_local_wake_then_fades() {
        let mut pointer = Pointer::default();
        let start = Instant::now();
        pointer.enter(90., 120.);
        let first = pointer.sample(start);
        assert!(first[0].weight(90., 120.) > 0.5);
        assert_eq!(first[0].weight(210., 120.), 0.);
        pointer.enter(290., 120.);
        let moved = pointer.sample(start + Duration::from_millis(40));
        assert!(moved[0].x > moved[1].x && moved[1].x > moved[2].x);
        pointer.target = None;
        assert!(pointer.sample(start + Duration::from_millis(100))[0].intensity > 0.);
        assert_eq!(
            pointer.sample(start + Duration::from_secs(1))[0].intensity,
            0.
        );
    }
}
