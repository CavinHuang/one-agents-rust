//! Display metadata, app-window placement, and per-display visual samples.
//! Does not configure the OS display, spawn a terminal, or access files.
use super::*;
#[cfg(windows)]
use super::{widgets::ui, workbench::*};
use gpui_kit::DisplayId;
#[cfg(windows)]
use gpui_kit::{Div, FontWeight};

pub(super) struct Screen {
    pub id: DisplayId,
    pub name: String,
    pub current: bool,
}

pub(super) fn catalog(window: &Window, c: &App) -> Vec<Screen> {
    let current = window
        .display(c)
        .or_else(|| c.primary_display())
        .map(|display| display.id());
    let mut displays = c.displays();
    // A deterministic order, including monitors left/above the primary.
    displays.sort_by_key(|display| {
        (
            display.bounds().origin.x,
            display.bounds().origin.y,
            u64::from(display.id()),
        )
    });
    displays
        .into_iter()
        .enumerate()
        .map(|(index, display)| {
            let id = display.id();
            let fallback = t!("display.number", index = index + 1).to_string();
            #[cfg(windows)]
            let name = if let Some(name) = platform::friendly_name(id) {
                format!("{fallback} · {name}")
            } else {
                fallback
            };
            #[cfg(not(windows))]
            let name = fallback;
            Screen {
                id,
                name,
                current: current == Some(id),
            }
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(super) struct Look {
    pub theme: usize,
    pub scale: prefs::Scale,
}

#[derive(Default)]
struct Looks(std::collections::HashMap<Option<DisplayId>, Look>);
impl gpui_kit::Global for Looks {}

pub(super) fn look(id: Option<DisplayId>, defaults: Prefs, c: &App) -> Look {
    c.try_global::<Looks>()
        .and_then(|looks| looks.0.get(&id).copied())
        .unwrap_or(Look {
            theme: defaults.theme,
            scale: defaults.scale,
        })
}
pub(super) fn set_look(id: Option<DisplayId>, look: Look, c: &mut App) {
    c.default_global::<Looks>().0.insert(id, look);
}
pub(super) fn reset_looks(c: &mut App) {
    c.default_global::<Looks>().0.clear();
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Placement {
    Open,
    Move,
}

#[cfg(windows)]
impl Placement {
    pub fn title(self) -> &'static str {
        tr(match self {
            Self::Open => "display.open_window",
            Self::Move => "display.move_window",
        })
    }

    pub fn description(self) -> &'static str {
        tr(match self {
            Self::Open => "display.open_hint",
            Self::Move => "display.move_hint",
        })
    }
}

#[cfg(windows)]
pub(super) fn render(placement: Placement, window: &Window, c: &Ctx) -> Div {
    let screen_colors = shell_colors(c);
    let screens: Vec<_> = catalog(window, c)
        .into_iter()
        .filter(|display| !display.current)
        .collect();
    let can_move =
        placement != Placement::Move || !(window.is_maximized() || window.is_fullscreen());
    let empty = screens.is_empty();
    surface_frame(c)
        .absolute()
        .top(px(title_bar::HEIGHT + 18.))
        .left(((window.bounds().size.width - px(400.)) / 2.).max(px(12.)))
        .w(px(400.).min(window.bounds().size.width - px(24.)))
        .max_h(window.bounds().size.height - px(title_bar::HEIGHT + 30.))
        .p(ui(14.))
        .gap(ui(8.))
        .shadow_lg()
        .child(
            row()
                .child(
                    surface_title(c, placement.title(), 14.)
                        .min_w_0()
                        .truncate(),
                )
                .child(spacer())
                .child(surface_button(
                    "display-cancel",
                    tr("ui.cancel"),
                    false,
                    c,
                    AppShell::dismiss,
                )),
        )
        .child(surface_caption(c, placement.description()))
        .when(empty, |it| {
            it.child(
                surface_caption(c, tr("display.no_other"))
                    .id("display-empty")
                    .test_support(),
            )
        })
        .when(!empty && !can_move, |it| {
            it.child(surface_caption(c, tr("display.restore_first")))
        })
        .when(can_move, |it| {
            it.children(screens.into_iter().enumerate().map(|(index, d)| {
                click(
                    row()
                        .p(ui(8.))
                        .gap(ui(8.))
                        .rounded(ui(5.))
                        .child(widgets::icon(
                            gpui_kit::assets::IconName::Monitor,
                            13.,
                            screen_colors.menu_icon,
                        ))
                        .child(
                            surface_ink(d.name, 12., screen_colors.menu_text)
                                .font_weight(FontWeight::MEDIUM)
                                .min_w_0()
                                .truncate(),
                        ),
                    ("display-target", index),
                    c,
                    move |s, w, c| choose(s, placement, d.id, w, c),
                )
            }))
        })
}

#[cfg(windows)]
fn choose(s: &mut AppShell, placement: Placement, id: DisplayId, w: &mut Window, c: &mut Ctx) {
    if !catalog(w, c).iter().any(|d| d.id == id && !d.current) {
        s.notice(tr("display.disappeared"), c);
        return;
    }
    if placement == Placement::Move && (w.is_maximized() || w.is_fullscreen()) {
        s.notice(tr("display.restore_first"), c);
        return;
    }
    s.dismiss(w, c);
    if placement == Placement::Open {
        if let Some(options) = crate::run::window_options_for_display(id, c) {
            s.open_window_preview(options, c);
        } else {
            s.notice(tr("display.disappeared"), c);
        }
    } else {
        // This is the same window/entity; every draft, editor and item of
        // focus state stays in that window rather than being copied.
        platform::schedule_move(id, w, c);
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            DISPLAY_DEVICEW, EnumDisplayDevicesW, GetMonitorInfoW, HMONITOR, MONITORINFO,
            MONITORINFOEXW,
        },
        UI::{
            HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI},
            WindowsAndMessaging::{
                GetWindowRect, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos,
            },
        },
    };

    // GPUI Windows represents a DisplayId as the HMONITOR. Only use IDs
    // obtained from this App's latest native display enumeration.
    fn handle(id: DisplayId) -> HMONITOR {
        u64::from(id) as HMONITOR
    }

    fn work_area(id: DisplayId) -> Option<MONITORINFOEXW> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: the initialized buffer is large enough for the stated size.
        // This is a read; a stale monitor returns false.
        (unsafe {
            GetMonitorInfoW(
                handle(id),
                (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>(),
            )
        } != 0)
            .then_some(info)
    }

    pub(super) fn friendly_name(id: DisplayId) -> Option<String> {
        let info = work_area(id)?;
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: Windows supplied a terminated display device name and a
        // writable display-device structure is passed. Never read or surface
        // the device ID or key (only its public-facing description).
        if unsafe { EnumDisplayDevicesW(info.szDevice.as_ptr(), 0, &mut device, 0) } == 0 {
            return None;
        }
        let len = device
            .DeviceString
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(device.DeviceString.len());
        let name = String::from_utf16_lossy(&device.DeviceString[..len]);
        (!name.trim().is_empty()).then_some(name)
    }

    pub(super) fn schedule_move(id: DisplayId, w: &Window, c: &Ctx) {
        let owner = w.window_handle();
        let weak = c.entity().downgrade();
        w.on_next_frame(move |_, c| {
            c.spawn(async move |cx| {
                if let Ok(Some(moved)) = owner.update(cx, |_, w, c| {
                    (c.find_display(id).is_some() && !w.is_maximized() && !w.is_fullscreen())
                        .then(|| measure(w, id))
                }) {
                    if moved.is_some_and(apply) {
                        return;
                    }
                } else if weak.upgrade().is_none() {
                    return;
                }
                let _ = weak.update(cx, |s, c| s.notice(tr("display.move_failed"), c));
            })
            .detach();
        });
    }

    struct Move {
        hwnd: HWND,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    }
    fn measure(w: &Window, id: DisplayId) -> Option<Move> {
        let RawWindowHandle::Win32(raw) = HasWindowHandle::window_handle(w).ok()?.as_raw() else {
            return None;
        };
        let hwnd = raw.hwnd.get() as HWND;
        let monitor = work_area(id)?.monitorInfo.rcWork;
        let mut outer = RECT::default();
        let (mut dpi_x, mut dpi_y) = (0, 0);
        // SAFETY: live app window and validated target monitor; output buffers
        // are initialized and calls only read window/DPI geometry.
        let source_dpi = unsafe { GetDpiForWindow(hwnd) };
        if source_dpi == 0
            || unsafe { GetWindowRect(hwnd, &mut outer) } == 0
            || unsafe { GetDpiForMonitor(handle(id), MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
                < 0
            || dpi_x == 0
            || dpi_y == 0
        {
            return None;
        }
        let (x, y, width, height) = destination(outer, monitor, source_dpi, (dpi_x, dpi_y))?;
        Some(Move {
            hwnd,
            x,
            y,
            width,
            height,
        })
    }
    fn destination(
        window: RECT,
        work: RECT,
        from: u32,
        to: (u32, u32),
    ) -> Option<(i32, i32, i32, i32)> {
        let (safe_w, safe_h) = (work.right - work.left, work.bottom - work.top);
        if safe_w <= 0 || safe_h <= 0 || window.right <= window.left || window.bottom <= window.top
        {
            return None;
        }
        let scaled = |length: i32, dpi: u32| {
            (f64::from(length) * f64::from(dpi) / f64::from(from)).round() as i32
        };
        let width = scaled(window.right - window.left, to.0).clamp(1, safe_w);
        let height = scaled(window.bottom - window.top, to.1).clamp(1, safe_h);
        Some((
            work.left + (safe_w - width) / 2,
            work.top + (safe_h - height) / 2,
            width,
            height,
        ))
    }
    fn apply(pos: Move) -> bool {
        // SAFETY: synchronous on the UI thread after measurement, outside the
        // borrowed GPUI window update (WM_SIZE may re-enter). Window only:
        // focus, z-order, handles and OS display configuration are untouched.
        unsafe {
            SetWindowPos(
                pos.hwnd,
                std::ptr::null_mut(),
                pos.x,
                pos.y,
                pos.width,
                pos.height,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER,
            ) != 0
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn placement_handles_negative_coordinates_and_mixed_dpi() {
            let src = RECT {
                left: 0,
                top: 0,
                right: 1000,
                bottom: 700,
            };
            let target = RECT {
                left: -1920,
                top: -60,
                right: 0,
                bottom: 980,
            };
            assert_eq!(
                destination(src, target, 96, (120, 120)),
                Some((-1585, 22, 1250, 875))
            );
            let small = RECT {
                left: 0,
                top: 0,
                right: 800,
                bottom: 500,
            };
            assert_eq!(
                destination(src, small, 96, (120, 120)),
                Some((0, 0, 800, 500))
            );
        }
    }
}
