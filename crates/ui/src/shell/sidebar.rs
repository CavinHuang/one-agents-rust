//! The sidebar: the identity block, the navigation, the project list and the
//! status dock. It has a full and a compact-rail form.
use crate::shell::widgets::ui;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, FontWeight, Hsla, InteractiveElement, MouseButton,
    MouseDownEvent, Path, PathBuilder, Pixels, Point, Styled, TestSupportExt as _, Window, canvas,
    div, fill, point, prelude::*, px, size, white,
};
use rust_i18n::t;
use std::{cell::Cell, rc::Rc};

use super::dock;
use super::widgets::{
    agent_initial, agent_tile, icon, key_cap, label, lamp, lamp_color, mono, mono_weight,
    needs_user, plus, target_button,
};
use super::{AppShell, Density, Route, SidebarMode, splitter};
use crate::{
    placeholder::{Project, Session},
    theme::{ShellColors, shell_colors},
};

/// Height of the name and slogan above the navigation.
const IDENTITY_HEIGHT: f32 = 92.;
/// The two lighter bands of the identity block: the one the name sits on, and
/// the fainter one under the slogan.
const IDENTITY_BANDS: [f32; 2] = [46., 33.];
/// The sidebar's width the identity block was measured at.
const IDENTITY_WIDTH: f32 = 365.;
/// The glow behind the name: three shapes stacked on each other, each given as
/// its left edge, `(points below the top of the block, points from its
/// centre)`, from the top down to the bottom. The right edge mirrors it.
const GLOW: [&[(f32, f32)]; 3] = [
    // The outer shape reaches nearly to the sidebar's edges.
    &[
        (-2., 162.5),
        (4., 160.5),
        (8., 158.5),
        (13., 156.5),
        (17., 153.5),
        (21., 150.5),
        (25., 146.5),
        (29., 141.5),
        (33., 135.5),
        (37., 127.5),
        (39., 121.5),
        (40.5, 118.),
        (41.5, 112.),
        (42.2, 104.),
        (42.5, 95.),
        (42.5, 0.),
    ],
    &[
        (-2., 113.),
        (3.5, 112.),
        (6.5, 110.),
        (9.5, 108.),
        (13.5, 104.),
        (17.5, 99.),
        (21.5, 92.),
        (23.5, 86.),
        (24.5, 80.),
        (25., 70.),
        (25., 0.),
    ],
    // The inner shape is a flat dome right under the title bar.
    &[
        (-2., 66.),
        (1., 65.),
        (2., 64.),
        (3., 62.),
        (4., 61.),
        (5., 59.),
        (6., 57.),
        (7., 53.),
        (8., 47.),
        (8.5, 39.),
        (9., 29.),
        (9.3, 19.),
        (9.5, 0.),
    ],
];
/// How much of the glow's color each of the three shapes adds, from the outer
/// one in. Stacked, they give the reference's three levels.
const GLOW_ALPHAS: [f32; 3] = [0.043, 0.049, 0.066];
/// The arc under the slogan is the top of a very large circle. Whatever the
/// sidebar's width, the circle passes this far below the apex at the
/// sidebar's edges, so a narrow sidebar bends it more than a wide one. Then
/// the height of the apex.
const ARC_EDGE_DROP: f32 = 20.8;
const ARC_APEX: f32 = 63.5;
/// How far out the arc steps down in brightness: the shares of the half-width
/// at which it does, the four levels, and the share at which it ends.
const ARC_STEPS: [f32; 3] = [0.411, 0.614, 0.72];
const ARC_LEVELS: [f32; 4] = [1., 0.67, 0.405, 0.15];
const ARC_END: f32 = 0.923;
/// How far below the arc its echo runs, and that both step down together:
/// the echo takes the arc's faintest level, times the level of the stretch
/// it is in. While a session waits for the user, both take the color of that
/// state at these strengths instead of their own, stepping down as before.
const ARC_ECHO: f32 = 7.;
const ARC_ALERT: f32 = 0.57;
const ECHO_ALERT: f32 = 0.105;
/// The bright point on the apex: its radius, and how much of its color it
/// takes.
const APEX_POINT_RADIUS: f32 = 1.6;
const APEX_POINT_STRENGTH: f32 = 0.24;
/// While a session waits for the user the point grows into a dot, given as
/// its radius, with a faint ring of glow around it and a thin one beyond,
/// each given as its radius, the width of its line and how much of the color
/// it takes. The echo then runs out at the thin ring's radius, so that the
/// ring closes on it.
const ALERT_DOT_RADIUS: f32 = 3.;
const ALERT_GLOW: (f32, f32, f32) = (3.45, 1.35, 0.2);
const ALERT_RING: (f32, f32, f32) = (6.5, 1., 0.23);
/// The ruler's ticks: how many steps and a half fit in half the sidebar's
/// width, where the first long one stands counted from the apex in steps,
/// and how many long ones there are, every fourth tick. Long ticks are five
/// points across the arc and short ones three.
const TICK_STEPS: f32 = 13.5;
const TICK_FIRST_LONG: f32 = -4.5;
const TICK_LONG_EVERY: i32 = 4;
const TICK_LONG_COUNT: i32 = 5;
/// Height of the handle that marks the focused session's row on the divider.
const SESSION_TAB_HEIGHT: f32 = 43.;
/// The handle and the glow around it: how far each starts from the handle's
/// left edge, how wide it is, and how bright.
const HANDLE_COLUMNS: [(f32, f32, f32); 4] = [
    (-3., 3., 0.28),
    (0., 2., 1.),
    (2., 1., 0.46),
    (3., 3., 0.125),
];
/// A handle in the color of a session that waits for the user keeps its color
/// longer near the middle than a straight fade would: this much of what the
/// fade has lost is given back where the handle is half way out.
const LIT_HOLD: f32 = 0.265;

pub(super) fn render(shell: &AppShell, width: f32, cx: &Context<AppShell>) -> AnyElement {
    match shell.sidebar().mode {
        SidebarMode::Hidden => div().into_any_element(),
        SidebarMode::Rail => rail(shell, cx).into_any_element(),
        SidebarMode::Full => full(shell, width, cx).into_any_element(),
    }
}

fn full(shell: &AppShell, width: f32, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let mut density = Density::at(width);
    if cfg!(windows) {
        density.show_session_count = width / shell.prefs().scale.factor() >= 200.;
    }
    let colors = shell_colors(cx);
    div()
        .id("sidebar")
        .drag_over::<gpui_kit::ExternalPaths>(|v, _, _, _| {
            v.bg(gpui_kit::rgba(0x9a88ee28))
                .border_2()
                .border_color(gpui_kit::rgb(0xc6abff))
        })
        .on_drop(cx.listener(|s, paths: &gpui_kit::ExternalPaths, w, c| {
            if let Some(p) = paths.paths().first() {
                s.drop_path(p.display().to_string(), true, w, c);
            }
        }))
        .test_support()
        .flex_shrink_0()
        .w(px(width))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme.sidebar)
        .border_r_1()
        .border_color(theme.sidebar_border)
        .overflow_hidden()
        .child(identity(
            width,
            shell.prefs().scale.factor(),
            shell.alert(cx),
            cx,
        ))
        .child(navigation(shell, width, density, cx))
        .child(
            div()
                .id("plugin-navigation")
                .test_support()
                .flex()
                .flex_shrink_0()
                .px(ui(12.))
                .my(ui(5.))
                .gap(ui(5.))
                .children(
                    [
                        ("sidebar-wechat", super::companion::Page::WeChat),
                        ("sidebar-ip", super::companion::Page::Ip),
                    ]
                    .into_iter()
                    .map(|(id, page)| {
                        let status_id = if id == "sidebar-ip" {
                            "sidebar-ip-indicator"
                        } else {
                            "sidebar-wechat-indicator"
                        };
                        div()
                            .id(id)
                            .test_support()
                            .aria_label(page.title())
                            .cursor_pointer()
                            .min_w_0()
                            .flex_1()
                            .h(ui(26.))
                            .px(ui(6.))
                            .flex()
                            .items_center()
                            .gap(ui(5.))
                            .when(!cfg!(windows), |entry| entry.justify_center())
                            .rounded(ui(7.))
                            .when(cfg!(windows), |entry| {
                                entry
                                    .border_1()
                                    .border_color(colors.secondary_text.opacity(0.16))
                                    .child(icon(
                                        if id == "sidebar-ip" {
                                            IconName::Radar
                                        } else {
                                            IconName::Radio
                                        },
                                        12.,
                                        theme.muted_foreground,
                                    ))
                            })
                            .bg(theme.primary.opacity(0.06))
                            .hover(|el| el.bg(theme.primary.opacity(0.14)))
                            .text_color(theme.foreground)
                            .text_size(ui(11.5))
                            .child(div().min_w_0().truncate().child(page.title()))
                            .when(cfg!(windows), |entry| {
                                // An enabled plugin isn't necessarily connected or checked.
                                // These offline previews have no live connection state.
                                entry.child(div().flex_1()).child(
                                    div()
                                        .id(status_id)
                                        .test_support()
                                        .size(ui(5.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .border_1()
                                        .border_color(theme.muted_foreground.opacity(0.65)),
                                )
                            })
                            .on_click(cx.listener(move |s, _, w, c| {
                                s.show(super::Panel::Companion(page), w, c)
                            }))
                    }),
                ),
        )
        .child(section_header(shell, density, cx))
        .child(project_list(shell, cx))
        .when(!shell.ui.hidden, |el| {
            el.child(checklist_capsule(shell, cx))
        })
        .child(dock::render(shell, width, cx))
}

/// The product's mark, name and slogan. They sit on a lighter band with a soft
/// glow, above an arc that carries a ruler.
fn identity(width: f32, scale: f32, lit: Option<Hsla>, cx: &App) -> impl IntoElement {
    let colors = shell_colors(cx);
    // Preserve a real interior gutter when the OS snaps the window and
    // application zoom is high. Width is physical logical pixels, unlike rems.
    let compact = width / scale < 188.;
    let (size, gap, name) = if compact {
        (18., 8., 26.)
    } else {
        (21., 12., 32.)
    };
    div()
        .id("identity")
        .test_support()
        .relative()
        .overflow_hidden()
        .h(px(IDENTITY_HEIGHT))
        .w_full()
        .flex_shrink_0()
        .child(band(0., IDENTITY_BANDS[0], colors.identity_top))
        .child(band(
            IDENTITY_BANDS[0],
            IDENTITY_BANDS[1],
            colors.identity_band,
        ))
        .child(glow(*colors, width))
        .child(horizon(*colors, lit))
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .pt(ui(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(ui(gap))
                        .child(brand_mark(size, cx).id("identity-mark").test_support())
                        .child(
                            div()
                                .id("identity-name")
                                .test_support()
                                .text_size(ui(name))
                                .line_height(ui(32.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(colors.identity_name)
                                .child("OneRust"),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(ui(8.))
                        .mt(px(-1.5))
                        .child(slogan_dash(colors.identity_dash, false))
                        .child(label(
                            &t!("app.slogan"),
                            11.,
                            FontWeight::NORMAL,
                            colors.secondary_text,
                        ))
                        .child(slogan_dash(colors.identity_dash, true)),
                ),
        )
}

/// The glow behind the name.
fn glow(colors: ShellColors, width: f32) -> impl IntoElement {
    let scale = width / IDENTITY_WIDTH;
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            for (edge, alpha) in GLOW.iter().zip(GLOW_ALPHAS) {
                let mut shape = PathBuilder::fill();
                let top = bounds.origin.y;
                let center = bounds.center().x;
                for (down, out) in edge.iter() {
                    let at = point(center - px(out * scale), top + px(*down));
                    if *down == edge[0].0 {
                        shape.move_to(at);
                    } else {
                        shape.line_to(at);
                    }
                }
                for (down, out) in edge.iter().rev() {
                    shape.line_to(point(center + px(out * scale), top + px(*down)));
                }
                shape.close();
                window.paint_path(
                    shape.build().expect("a closed polyline is a valid path"),
                    colors.identity_glow.opacity(alpha),
                );
            }
        },
    )
    .absolute()
    .inset_0()
}

/// A strip of color across the identity block, starting `top` points below
/// its top edge.
fn band(top: f32, height: f32, color: Hsla) -> gpui_kit::Div {
    div()
        .absolute()
        .top(px(top))
        .left_0()
        .w_full()
        .h(px(height))
        .bg(color)
}

/// The product's mark: a rounded tile in its two colors, named by the first
/// letter of its name.
pub(super) fn brand_mark(size: f32, cx: &App) -> gpui_kit::Div {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.27))
        .bg(gpui_kit::linear_gradient(
            135.,
            gpui_kit::linear_color_stop(theme.primary, 0.),
            gpui_kit::linear_color_stop(colors.project_tint, 1.),
        ))
        .text_size(ui(size * 0.57))
        .line_height(ui(size))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.primary_foreground)
        .child("R")
}

/// A short line beside the slogan that fades away from it.
fn slogan_dash(color: Hsla, fades_right: bool) -> gpui_kit::Div {
    let (from, to) = if fades_right {
        (color, color.opacity(0.24))
    } else {
        (color.opacity(0.24), color)
    };
    div()
        .w(px(11.))
        .h(px(1.))
        .flex_shrink_0()
        .bg(gpui_kit::linear_gradient(
            90.,
            gpui_kit::linear_color_stop(from, 0.),
            gpui_kit::linear_color_stop(to, 1.),
        ))
}

/// The arc under the slogan and the ruler across it.
fn horizon(colors: ShellColors, lit: Option<Hsla>) -> impl IntoElement {
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| paint_horizon(bounds, &colors, lit, window),
    )
    // Pinned to the block: left to itself, an absolute element takes the
    // position it would have had in the flow.
    .absolute()
    .inset_0()
}

fn paint_horizon(
    bounds: Bounds<Pixels>,
    colors: &ShellColors,
    lit: Option<Hsla>,
    window: &mut Window,
) {
    // The block stops short of the sidebar's right border, and the arc is
    // centred on the sidebar.
    let half = (bounds.size.width.as_f32() + 1.) / 2.;
    let radius = half * half / (2. * ARC_EDGE_DROP);
    let ink = lit.unwrap_or(colors.identity_arc);
    let center = point(
        bounds.origin.x + px(half),
        bounds.origin.y + px(ARC_APEX + radius),
    );
    let apex = point(center.x, center.y - px(radius));
    let echo = center
        + point(
            px(0.),
            px(if lit.is_some() {
                ALERT_RING.0
            } else {
                ARC_ECHO
            }),
        );

    // The arc and its echo both step down on each side of the apex. Lit,
    // they start from the strengths of the alert instead of their own.
    let (arc, echo_base) = match lit {
        None => (1., ARC_LEVELS[3]),
        Some(_) => (ARC_ALERT, ECHO_ALERT),
    };
    let edges = [0., ARC_STEPS[0], ARC_STEPS[1], ARC_STEPS[2], ARC_END];
    for (index, level) in ARC_LEVELS.iter().enumerate() {
        let (near, far) = (edges[index] * half, edges[index + 1] * half);
        for (at, base) in [(center, arc), (echo, echo_base)] {
            let alpha = base * level;
            window.paint_path(circle_arc(at, radius, near, far), ink.opacity(alpha));
            window.paint_path(circle_arc(at, radius, -far, -near), ink.opacity(alpha));
        }
    }

    // While a session waits for the user the ruler has no ticks: the lines
    // carry the color alone. Otherwise each tick is a hairline across the
    // arc, standing on whole points so that it stays crisp, and fades
    // steadily with its distance from the apex.
    if lit.is_none() {
        let step = half / TICK_STEPS;
        for tick in -8..=17 {
            let offset = (TICK_FIRST_LONG + tick as f32) * step;
            let share = offset.abs() / half;
            let long = (0..TICK_LONG_EVERY * TICK_LONG_COUNT).contains(&tick)
                && tick % TICK_LONG_EVERY == 0;
            if share > ARC_END {
                continue;
            }
            let (length, strength) = if long { (5., 0.375) } else { (3., 0.168) };
            let height = (radius * radius - offset * offset).sqrt();
            let across = px((center.x + px(offset)).as_f32().floor() + 0.5);
            let down = px((center.y - px(height)).as_f32().floor() + 0.5);
            let mut mark = PathBuilder::stroke(px(1.));
            mark.move_to(point(across, down - px(length / 2.)));
            mark.line_to(point(across, down + px(length / 2.)));
            window.paint_path(
                mark.build().expect("a line segment is a valid path"),
                ink.opacity(strength * (1. - share)),
            );
        }
    }

    // A bright point on the apex. Lit, it is a larger dot in the state's
    // color, with a ring of glow around it and a thin one beyond.
    match lit {
        None => window.paint_path(
            disc(apex, APEX_POINT_RADIUS),
            colors.identity_name.opacity(APEX_POINT_STRENGTH),
        ),
        Some(color) => {
            window.paint_path(ring(apex, ALERT_GLOW), ink.opacity(ALERT_GLOW.2));
            window.paint_path(ring(apex, ALERT_RING), ink.opacity(ALERT_RING.2));
            window.paint_path(disc(apex, ALERT_DOT_RADIUS), color);
        }
    }
}

/// The top of the circle of `radius` centred at `center`, between two
/// horizontal offsets from its apex.
fn circle_arc(center: Point<Pixels>, radius: f32, from: f32, to: f32) -> Path {
    let mut path = PathBuilder::stroke(px(1.));
    for step in 0..=8 {
        let offset = from + (to - from) * step as f32 / 8.;
        let height = (radius * radius - offset * offset).sqrt();
        let point = point(center.x + px(offset), center.y - px(height));
        if step == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    path.build().expect("a polyline is a valid path")
}

/// The outline of a circle around `center`, given as its radius and the
/// width of its line.
fn ring(center: Point<Pixels>, (radius, width, _): (f32, f32, f32)) -> Path {
    let mut path = PathBuilder::stroke(px(width));
    for step in 0..=32 {
        let angle = std::f32::consts::TAU * step as f32 / 32.;
        let at = center + point(px(radius * angle.cos()), px(radius * angle.sin()));
        if step == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    path.close();
    path.build().expect("a closed polyline is a valid path")
}

/// A filled circle around `center`.
fn disc(center: Point<Pixels>, radius: f32) -> Path {
    let mut path = PathBuilder::fill();
    for step in 0..=32 {
        let angle = std::f32::consts::TAU * step as f32 / 32.;
        let at = center + point(px(radius * angle.cos()), px(radius * angle.sin()));
        if step == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    path.close();
    path.build().expect("a closed polyline is a valid path")
}

fn navigation(
    shell: &AppShell,
    width: f32,
    density: Density,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    // Keep the full title at high zoom without changing the sidebar's width
    // or shrinking the user's requested interface type size.
    let compact = width / shell.prefs().scale.factor() < 188.;
    let hint = (!cfg!(windows) && density.show_hint)
        .then(|| t!("matrix.count", count = shell.data.sessions().count()).to_string());
    let (overview, light) = if cfg!(windows) {
        let summary = dock::summary(shell.data());
        match summary {
            dock::DockSummary::AllReady => (
                t!("sidebar.overview_ready").to_string(),
                Some(shell_colors(cx).lamp_ready),
            ),
            dock::DockSummary::Running(count) => (
                t!("sidebar.dock_running_other", count = count).to_string(),
                Some(shell_colors(cx).lamp_running),
            ),
            dock::DockSummary::Waiting(count) => (
                t!("sidebar.dock_waiting_other", count = count).to_string(),
                Some(shell_colors(cx).lamp_waiting),
            ),
        }
    } else {
        (t!("nav.mission_control").to_string(), None)
    };
    div()
        .id("navigation")
        .test_support()
        .h(px(32.))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(ui(if compact { 4. } else { 6. }))
        .px(ui(if compact { 8. } else { 12. }))
        .child(nav_button(
            "nav-dashboard",
            IconName::Grid2x2,
            &t!("nav.dashboard"),
            shell.route() == Route::Dashboard,
            None,
            None,
            Route::Dashboard,
            compact,
            cx,
        ))
        .child(nav_button(
            "nav-mission-control",
            IconName::Layers,
            &overview,
            shell.route() == Route::MissionControl,
            hint,
            light,
            Route::MissionControl,
            compact,
            cx,
        ))
}

/// A navigation button. Its icon and label are centred unless it also shows a
/// shortcut hint, which then sits at the right edge.
#[allow(clippy::too_many_arguments)]
fn nav_button(
    id: &'static str,
    icon_name: IconName,
    text: &str,
    selected: bool,
    hint: Option<String>,
    light: Option<Hsla>,
    route: Route,
    compact: bool,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let has_hint = hint.is_some();
    let title = text.to_owned();
    let (content_id, icon_id, label_id) = if route == Route::Dashboard {
        (
            "nav-dashboard-content",
            "nav-dashboard-icon",
            "nav-dashboard-label",
        )
    } else {
        (
            "nav-overview-content",
            "nav-overview-icon",
            "nav-overview-label",
        )
    };
    let (icon_size, gap) = if compact { (12., 2.5) } else { (14., 4.) };
    div()
        .id(id)
        .test_support()
        .aria_label(text)
        .h(px(32.))
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .px(ui(if has_hint {
            8.
        } else if compact {
            2.5
        } else {
            4.
        }))
        .rounded(ui(8.))
        .border_1()
        .border_color(if selected {
            theme.primary.opacity(0.6)
        } else {
            colors.secondary_text.opacity(0.2)
        })
        .bg(if selected {
            theme.primary.opacity(0.35)
        } else if cfg!(windows) && !theme.is_dark() {
            colors.capsule
        } else {
            theme.button
        })
        .cursor_pointer()
        .child(
            div()
                .id(content_id)
                .test_support()
                .flex()
                .items_center()
                .w_full()
                .min_w_0()
                .when(!has_hint && light.is_none(), |content| {
                    content.justify_center()
                })
                .child(
                    div()
                        .id(icon_id)
                        .test_support()
                        .w(px(icon_size + gap))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .child(if let Some(light) = light {
                            div()
                                .size(ui(7.))
                                .rounded_full()
                                .bg(light)
                                .into_any_element()
                        } else {
                            icon(
                                icon_name,
                                icon_size,
                                if selected {
                                    theme.foreground
                                } else {
                                    theme.muted_foreground
                                },
                            )
                            .into_any_element()
                        }),
                )
                .child(
                    div()
                        .id(label_id)
                        .test_support()
                        .min_w_0()
                        .truncate()
                        .text_size(ui(12.))
                        .line_height(ui(16.))
                        .text_color(if selected {
                            theme.foreground
                        } else {
                            colors.secondary_text
                        })
                        .child(text.to_string()),
                )
                .when_some(hint, |content, hint| {
                    content.child(div().flex_1().min_w(px(6.))).child(mono(
                        &hint,
                        11.,
                        theme.muted_foreground,
                        cx,
                    ))
                }),
        )
        .when(compact, |button| {
            button.tooltip(move |w, c| {
                gpui_kit::component::tooltip::Tooltip::new(title.clone()).build(w, c)
            })
        })
        .on_click(cx.listener(move |this, _, _, cx| this.navigate(route, cx)))
}

/// The "current projects" heading with its counts and the new-session button.
fn section_header(shell: &AppShell, density: Density, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let projects = shell.data().projects.len();
    let sessions: usize = shell
        .data()
        .projects
        .iter()
        .map(|project| project.sessions.len())
        .sum();
    let count = if sessions == 1 {
        t!("sidebar.session_count_one", count = sessions)
    } else {
        t!("sidebar.session_count_other", count = sessions)
    };
    div()
        .id("section-header")
        .test_support()
        .mt(ui(12.))
        .h(px(24.))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(ui(15.))
        .pr(ui(8.))
        .child(label(
            &t!("sidebar.current_projects"),
            11.,
            if cfg!(windows) {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            },
            colors.secondary_text,
        ))
        .child(div().w(px(5.)))
        .child(
            div()
                .size(px(16.))
                .flex_shrink_0()
                .rounded_full()
                .bg(colors.badge)
                .flex()
                .items_center()
                .justify_center()
                .child(mono(&projects.to_string(), 11., theme.muted_foreground, cx)),
        )
        .child(
            if cfg!(windows)
                && shell
                    .data()
                    .focused_project()
                    .is_some_and(|project| project.collapsed)
            {
                div().w(ui(5.))
            } else {
                div().flex_1()
            },
        )
        .when(density.show_session_count, |header| {
            header
                .child(
                    label(&count, 11., FontWeight::NORMAL, colors.secondary_text)
                        .id("sidebar-session-count")
                        .aria_label(count.clone())
                        .test_support()
                        .flex_shrink_0(),
                )
                .child(div().w(ui(5.)))
        })
        .child(new_session_button(density, cx))
}

fn new_session_button(density: Density, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .id("new-session")
        .hover(|v| v.bg(colors.new_session_border))
        .on_click(cx.listener(|this, _, w, c| this.show(super::Panel::Project, w, c)))
        .test_support()
        .flex_shrink_0()
        .h(px(21.))
        .flex()
        .items_center()
        .gap(ui(4.5))
        .pl(ui(6.5))
        .pr(px(if density.show_new_label { 4.5 } else { 6.5 }))
        .rounded(ui(5.))
        .border_1()
        .border_color(colors.new_session_border)
        .bg(colors.new_session_fill)
        .cursor_pointer()
        .child(plus(9., theme.accent))
        .when(density.show_new_label, |button| {
            button.child(mono(&t!("sidebar.new"), 11., theme.foreground, cx))
        })
}

/// Every project as one card that holds its header, its files row and the
/// cards of its sessions.
fn project_list(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let colors = shell_colors(cx);
    let (focused_project, focused_session) = shell.data().focused;
    let row = shell.session_row().clone();
    div()
        .id("project-list")
        .test_support()
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .children(
            shell
                .data()
                .projects
                .iter()
                .enumerate()
                .map(|(index, project)| {
                    let selected = index == focused_project;
                    div()
                        .id(ElementId::NamedInteger(
                            "project-group".into(),
                            index as u64,
                        ))
                        .test_support()
                        .flex()
                        .flex_col()
                        .mt(ui(if index == 0 { 2. } else { 10. }))
                        .flex_shrink_0()
                        .mx(px(8.))
                        .rounded(ui(10.))
                        .border_1()
                        .border_color(if selected {
                            colors.project_selected_border
                        } else {
                            colors.secondary_text.opacity(0.15)
                        })
                        .when(selected, |group| group.bg(colors.project_group))
                        .overflow_hidden()
                        .child(project_card(
                            project,
                            index,
                            selected,
                            shell.route == Route::Files,
                            cx,
                        ))
                        .children(
                            project
                                .sessions
                                .iter()
                                .enumerate()
                                .filter(|_| !project.collapsed)
                                .map(|(position, session)| {
                                    session_card(
                                        session,
                                        &project.path,
                                        index,
                                        position,
                                        (
                                            selected
                                                && position == focused_session
                                                && shell.route == Route::Workspace,
                                            shell.ui.unread.contains(&session.id),
                                        ),
                                        &row,
                                        cx,
                                    )
                                }),
                        )
                        // The room between the last session and the card's edge.
                        .when(
                            !project.collapsed && !project.sessions.is_empty(),
                            |group| group.child(div().h(px(5.)).flex_shrink_0()),
                        )
                }),
        )
}

/// A project's header with its name, and the row that opens its files. The
/// card around them and around the project's sessions is drawn by the list.
fn project_card(
    project: &Project,
    position: usize,
    selected: bool,
    files: bool,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let muted = theme.muted_foreground;
    div()
        .id(ElementId::NamedInteger(
            "project-card".into(),
            position as u64,
        ))
        .test_support()
        .flex()
        .flex_col()
        // A press of the right button opens what can be done with the project
        // where the pointer pressed.
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_project_menu(position, event.position, window, cx)
            }),
        )
        .child(
            div()
                .id("project-header")
                .test_support()
                .hover(|v| v.bg(colors.project_selected_top))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, c| {
                    let p = &mut this.data.projects[position];
                    p.collapsed = !p.collapsed;
                    this.session_row.set(None);
                    c.notify()
                }))
                .relative()
                .h(ui(35.))
                .flex()
                .items_center()
                .pl(ui(10.))
                .pr(ui(8.))
                .when(selected, |header| {
                    header.bg(gpui_kit::linear_gradient(
                        180.,
                        gpui_kit::linear_color_stop(colors.project_selected_top, 0.),
                        gpui_kit::linear_color_stop(colors.project_selected, 1.),
                    ))
                })
                .when(selected, |header| {
                    header.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(7.))
                            .w(px(3.))
                            .h(px(21.))
                            .rounded_full()
                            .bg(project.tint),
                    )
                })
                .child(icon(
                    if project.collapsed {
                        IconName::ChevronRight
                    } else {
                        IconName::ChevronDown
                    },
                    12.,
                    muted,
                ))
                .child(div().w(px(8.)))
                .child(icon(IconName::Folder, 12., project.tint))
                .child(div().w(px(4.)))
                .child(
                    {
                        let ink = if selected {
                            theme.foreground
                        } else {
                            colors.secondary_text
                        };
                        if cfg!(windows) {
                            label(&project.name, 14., FontWeight::BOLD, ink)
                        } else {
                            mono_weight(&project.name, 13., FontWeight::BOLD, ink, cx)
                        }
                    }
                    .flex_1()
                    .min_w_0()
                    .truncate(),
                )
                .when(
                    cfg!(windows) && project.collapsed && !project.sessions.is_empty(),
                    |header| {
                        let count = project.sessions.len().to_string();
                        header.child(
                            div()
                                .id(("collapsed-project-count", position))
                                .test_support()
                                .aria_label(count.clone())
                                .mx(ui(4.))
                                .size(ui(15.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(colors.badge)
                                .child(label(
                                    &count,
                                    10.,
                                    FontWeight::MEDIUM,
                                    colors.secondary_text,
                                )),
                        )
                    },
                )
                .when(
                    selected && project.sessions.len() >= 2 && !project.collapsed,
                    |header| {
                        header.child(
                            div()
                                .id("sidebar-project-matrix")
                                .test_support()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(ui(22.))
                                .mr(ui(3.))
                                .rounded(ui(5.))
                                .hover(|button| button.bg(colors.target_fill))
                                .cursor_pointer()
                                .tooltip(|w, c| {
                                    gpui_kit::component::tooltip::Tooltip::new(
                                        super::workbench::tr("matrix.command"),
                                    )
                                    .build(w, c)
                                })
                                .on_click(cx.listener(|this, _, _, c| {
                                    c.stop_propagation();
                                    this.toggle_project_matrix(c);
                                }))
                                .child(icon(IconName::Grid2x2, 12., colors.unfold_icon)),
                        )
                    },
                )
                .child(
                    target_button(cx)
                        .id("wheel-launch")
                        .hover(|v| v.bg(colors.target_border))
                        .test_support()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, e: &gpui_kit::ClickEvent, w, c| {
                            c.stop_propagation();
                            let pos = e.position();
                            this.ui.anchor = (pos.x.as_f32(), pos.y.as_f32());
                            this.show(super::Panel::Wheel(position), w, c)
                        })),
                )
                .child(div().w(px(12.)))
                .child(
                    div()
                        .id("pin")
                        .test_support()
                        .hover(|v| v.bg(colors.target_fill))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, c| {
                            c.stop_propagation();
                            this.pin(position, c)
                        }))
                        .child(icon(
                            IconName::Pin,
                            10.,
                            if project.pinned {
                                theme.accent
                            } else {
                                colors.unfold_icon
                            },
                        )),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(1.))
                .flex_shrink_0()
                .bg(colors.card_divider),
        )
        .when(!project.collapsed, |el| {
            el.child(files_row(selected, position, files, cx))
        })
        // The line under the files row. The card's own fill shows in the
        // one-point gap between it and the first session.
        .when(selected, |card| {
            card.child(
                div()
                    .w_full()
                    .h(px(1.))
                    .flex_shrink_0()
                    .bg(colors.files_row_border),
            )
        })
}

fn files_row(
    selected: bool,
    position: usize,
    files: bool,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .id("project-files")
        .hover(|v| v.bg(colors.session_selected_top))
        .test_support()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, c| this.files(position, c)))
        .h(ui(31.))
        .flex()
        .items_center()
        .pl(ui(10.))
        .pr(ui(10.))
        .when(selected, |row| {
            row.bg(gpui_kit::linear_gradient(
                105.,
                gpui_kit::linear_color_stop(colors.project_files_top, 0.),
                gpui_kit::linear_color_stop(colors.project_files_bottom, 1.),
            ))
        })
        .when(selected && files, |el| {
            let el = el.bg(if cfg!(windows) && !theme.is_dark() {
                colors.target_fill
            } else {
                colors.session_selected_top
            });
            el.when(cfg!(windows), |el| {
                el.relative().child(
                    div()
                        .absolute()
                        .left_0()
                        .top(ui(4.))
                        .bottom(ui(4.))
                        .w(ui(2.))
                        .rounded_full()
                        .bg(colors.target_ring),
                )
            })
        })
        .child(icon(IconName::PanelLeft, 12., colors.project_tint))
        .child(div().w(px(5.)))
        .child(mono(&t!("sidebar.files"), 12., theme.foreground, cx))
        .child(div().flex_1())
        .child(key_cap(super::shortcuts::FILES_KEY, cx))
}

/// A session under its project, joined to it by a line. The focused one
/// reports where its row is, so the shell can mark it on the divider.
fn session_card(
    session: &Session,
    project_path: &str,
    project: usize,
    position: usize,
    (focused, unread): (bool, bool),
    row: &Rc<Cell<Option<Bounds<Pixels>>>>,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let line = colors.project_tint.opacity(0.8);
    let shell_session = session.agent.name == "Shell";
    let title = if let Some(link) = &session.source
        && session.title == session.automatic_title
    {
        link.title.clone()
    } else {
        session.title.clone().unwrap_or_else(|| {
            if shell_session {
                project_path.to_owned()
            } else {
                t!("session.untitled").to_string()
            }
        })
    };
    // A session that needs the user names its state in the color of that
    // state, and its tile is framed in it too.
    let state = lamp_color(session.status, cx);
    let attention = needs_user(session.status) || (cfg!(windows) && session.activity.phase == 10);
    div()
        .id(ElementId::NamedInteger(
            "session-card".into(),
            position as u64,
        ))
        .test_support()
        .relative()
        .cursor_pointer()
        .when(!focused, |v| {
            v.hover(|v| v.bg(colors.session_selected_top.opacity(0.54)))
        })
        .on_click(cx.listener(move |this, _, _, c| this.select((project, position), c)))
        // A press of the right button opens what can be done with the session
        // where the pointer pressed.
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_session_menu(project, position, event.position, window, cx)
            }),
        )
        .mt(ui(1.))
        .mx(px(5.))
        .h(ui(60.))
        .flex_shrink_0()
        .rounded(ui(8.))
        .border_1()
        .border_color(
            colors
                .session_selected_border
                .opacity(if focused { 1. } else { 0. }),
        )
        .when(focused, |el| {
            el.bg(gpui_kit::linear_gradient(
                180.,
                gpui_kit::linear_color_stop(colors.session_selected_top, 0.),
                gpui_kit::linear_color_stop(
                    if cfg!(windows) && !theme.is_dark() {
                        colors.session_selected_top
                    } else {
                        colors.session_selected_bottom
                    },
                    1.,
                ),
            ))
        })
        .child(
            div()
                .absolute()
                .top_0()
                .left(ui(11.))
                .w(ui(18.))
                .h(ui(30.))
                .rounded_bl(ui(6.))
                .border_l_1()
                .border_b_1()
                .border_color(line),
        )
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .pl(ui(30.))
                .pr(ui(9.))
                .child(agent_tile(
                    &session.agent,
                    26.,
                    if attention {
                        state.opacity(0.55)
                    } else {
                        colors.agent_tile_border
                    },
                ))
                .child(div().w(px(8.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .child(
                                    label(
                                        &title,
                                        13.,
                                        if cfg!(windows) && focused {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        },
                                        if focused {
                                            theme.foreground
                                        } else {
                                            colors.secondary_text
                                        },
                                    )
                                    .flex_1()
                                    .min_w_0()
                                    .truncate(),
                                )
                                .when(unread, |v| {
                                    v.child(
                                        div()
                                            .id(("session-unread", position))
                                            .test_support()
                                            .aria_label(super::workbench::tr(
                                                "prompt_search.unread",
                                            ))
                                            .size(px(6.))
                                            .mr(ui(4.))
                                            .rounded_full()
                                            .bg(colors.lamp_waiting),
                                    )
                                })
                                .child(
                                    mono(
                                        &match session.updated_hours_ago {
                                            0 => super::workbench::tr("ui.now").into(),
                                            24..48 if cfg!(windows) => {
                                                super::workbench::tr("sidebar.yesterday").into()
                                            }
                                            h if h >= 24 => format!("{}d", h / 24),
                                            hours => t!("session.updated_hours_ago", hours = hours)
                                                .to_string(),
                                        },
                                        11.,
                                        theme.muted_foreground,
                                        cx,
                                    )
                                    .id(ElementId::NamedInteger(
                                        "session-updated".into(),
                                        position as u64,
                                    ))
                                    .test_support()
                                    .flex_shrink_0(),
                                ),
                        )
                        .child(
                            div()
                                .mt(ui(5.))
                                .flex()
                                .items_center()
                                .pl(ui(if cfg!(windows) { 3. } else { 7. }))
                                .gap(ui(if cfg!(windows) { 5. } else { 7. }))
                                .when(!shell_session, |v| v.child(lamp(session.status, 6., cx)))
                                .child(mono(
                                    &if shell_session {
                                        crate::placeholder::SHELL_LABEL.to_string()
                                    } else if cfg!(windows) && session.activity.phase == 10 {
                                        super::workbench::tr("sidebar.session_error").into()
                                    } else {
                                        super::details::phase(session)
                                    },
                                    11.,
                                    if attention {
                                        state
                                    } else {
                                        colors.secondary_text
                                    },
                                    cx,
                                ))
                                .when_some(
                                    session
                                        .activity
                                        .model
                                        .as_deref()
                                        .filter(|_| cfg!(windows) && !shell_session),
                                    |v, model| {
                                        v.child(label(
                                            "·",
                                            11.,
                                            FontWeight::NORMAL,
                                            colors.secondary_text,
                                        ))
                                        .child(
                                            mono(model, 11., colors.secondary_text, cx)
                                                .id(("sidebar-session-model", position))
                                                .aria_label(model)
                                                .test_support()
                                                .min_w_0()
                                                .truncate(),
                                        )
                                    },
                                )
                                .when_some(session.source.as_ref(), |v, link| {
                                    v.child(
                                        label(
                                            super::continuation::label(link.kind),
                                            10.,
                                            FontWeight::MEDIUM,
                                            colors.secondary_text,
                                        )
                                        .px(ui(4.))
                                        .rounded(ui(3.))
                                        .bg(session.agent.tint.opacity(0.14))
                                        .min_w_0()
                                        .truncate(),
                                    )
                                }),
                        ),
                ),
        )
        .when(focused, |card| card.child(row_reporter(row.clone(), cx)))
}

/// Reports where the element is while it is painted. The shell reads it one
/// frame later to mark the row on the divider, and asks for that frame
/// whenever the row moves or first appears.
fn row_reporter(row: Rc<Cell<Option<Bounds<Pixels>>>>, cx: &Context<AppShell>) -> impl IntoElement {
    let shell = cx.entity_id();
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, _, cx| {
            if row.replace(Some(bounds)) != Some(bounds) {
                cx.notify(shell);
            }
        },
    )
    .absolute()
    .inset_0()
}

/// The capsule that opens the getting-started checklist.
fn checklist_capsule(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let done = shell.data().checklist_done;
    let total = shell.data().checklist_total;
    div()
        .id("checklist-capsule")
        .on_click(cx.listener(|this, _, w, c| this.show(super::Panel::Checklist, w, c)))
        .test_support()
        .mx(px(8.))
        .mb(ui(5.))
        .h(ui(26.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(ui(11.))
        .pr(ui(10.))
        .rounded(ui(4.))
        .border_1()
        .border_color(colors.capsule_border)
        .bg(colors.capsule)
        .cursor_pointer()
        .child(icon(IconName::Sparkles, 10., theme.accent))
        .child(div().w(px(6.)))
        .child(mono_weight(
            &t!("sidebar.checklist"),
            11.,
            FontWeight::SEMIBOLD,
            theme.foreground,
            cx,
        ))
        .child(div().w(px(5.)))
        .child(mono_weight(
            &t!("sidebar.checklist_progress", done = done, total = total),
            11.,
            FontWeight::SEMIBOLD,
            theme.accent,
            cx,
        ))
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .items_center()
                .gap(ui(3.))
                .children((0..total).map(|step| {
                    div().w(px(6.5)).h(px(3.)).rounded_full().bg(
                        if shell.ui.steps.get(step as usize).copied().unwrap_or(false) {
                            theme.accent
                        } else {
                            theme.muted_foreground.opacity(0.35)
                        },
                    )
                })),
        )
        .child(div().w(px(10.)))
        .child(
            div()
                .id("hide-guide")
                .on_click(cx.listener(|this, _, _, c| {
                    c.stop_propagation();
                    this.ui.hidden = true;
                    c.notify()
                }))
                .child(icon(IconName::Close, 8., theme.muted_foreground)),
        )
}

/// The handle on the divider that marks the focused session's row. The sidebar
/// reports the row while painting, so this is one frame behind it. While a
/// session waits for the user, the handle takes the color of that state.
pub(super) fn session_tab(
    row: Option<Bounds<Pixels>>,
    sidebar_width: f32,
    lit: Option<Hsla>,
    cx: &App,
) -> Option<AnyElement> {
    let row = row?;
    // The row is reported in window coordinates, while the handle sits in the
    // shell's body, which starts under the title bar.
    let top = row.center().y - px(super::title_bar::HEIGHT) - px(SESSION_TAB_HEIGHT / 2.);
    let handle = div()
        .id("session-tab")
        .test_support()
        .absolute()
        .left(px(sidebar_width - 1.2))
        .top(top)
        .w(px(2.))
        .h(px(SESSION_TAB_HEIGHT));
    Some(match lit {
        None => handle
            .children(HANDLE_COLUMNS.map(|(offset, width, alpha)| {
                fading_column(shell_colors(cx).session_tab, alpha)
                    .absolute()
                    .left(px(offset))
                    .top_0()
                    .w(px(width))
                    .h_full()
            }))
            .into_any_element(),
        Some(color) => handle
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |bounds, _, window, _| paint_lit_handle(bounds, color, window),
                )
                // As wide as the handle and the glow around it together.
                .absolute()
                .left(px(-3.))
                .top_0()
                .w(px(9.))
                .h_full(),
            )
            .into_any_element(),
    })
}

/// The handle of a session that waits for the user: the same columns as any
/// other, painted a row at a time so that each keeps its color longer near
/// the middle than a straight fade would.
fn paint_lit_handle(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let half = bounds.size.height.as_f32() / 2.;
    // Rows of half a point keep their edges on the pixels of a 2x display.
    for row in 0..(half * 4.) as usize {
        let down = row as f32 * 0.5;
        // How far out of the point of full color the row's middle is, as a
        // share of the way to the handle's end.
        let out = ((down + 0.25 - half).abs() - 0.5).max(0.) / (half - 0.5);
        for (left, width, alpha) in HANDLE_COLUMNS {
            // The canvas starts three points left of the handle.
            let strip = Bounds::new(
                point(bounds.origin.x + px(left + 3.), bounds.origin.y + px(down)),
                size(px(width), px(0.5)),
            );
            window.paint_quad(fill(strip, color.opacity(alpha * lit_strength(out))));
        }
    }
}

/// How much of its color a lit handle has left, `out` of the way from the
/// point of full color at its middle to an end.
fn lit_strength(out: f32) -> f32 {
    1. - out + LIT_HOLD * out * (1. - out)
}

/// A strip that is brightest in the middle and fades out toward both ends.
fn fading_column(color: Hsla, alpha: f32) -> gpui_kit::Div {
    let half = px(SESSION_TAB_HEIGHT / 2.);
    // A gradient takes its first stop as its start and its second as its end,
    // so each half needs its own pair.
    let fade = |from: Hsla, to: Hsla| {
        gpui_kit::linear_gradient(
            180.,
            gpui_kit::linear_color_stop(from, 0.),
            gpui_kit::linear_color_stop(to, 1.),
        )
    };
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .h(half)
                .w_full()
                .bg(fade(color.opacity(0.), color.opacity(alpha))),
        )
        .child(
            div()
                .h(half)
                .w_full()
                .bg(fade(color.opacity(alpha), color.opacity(0.))),
        )
}

/// Height of the brand's band in the compact rail, where no slogan and no
/// arc fit under the mark.
const RAIL_IDENTITY: f32 = 73.;
/// Width and height of a destination tile in the rail, and of a session's.
const RAIL_TILE: f32 = 40.;

/// The 56-point rail the sidebar collapses into: one tile per destination.
fn rail(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let sessions = shell
        .data
        .projects
        .iter()
        .enumerate()
        .flat_map(|(p, project)| {
            project
                .sessions
                .iter()
                .enumerate()
                .map(move |(i, s)| (p, i, s))
        });
    let row = shell.session_row().clone();
    let lit = shell.alert(cx);
    div()
        .id("sidebar")
        .drag_over::<gpui_kit::ExternalPaths>(|v, _, _, _| {
            v.bg(gpui_kit::rgba(0x9a88ee28))
                .border_2()
                .border_color(gpui_kit::rgb(0xc6abff))
        })
        .on_drop(cx.listener(|s, paths: &gpui_kit::ExternalPaths, w, c| {
            if let Some(p) = paths.paths().first() {
                s.drop_path(p.display().to_string(), true, w, c);
            }
        }))
        .test_support()
        .relative()
        .flex_shrink_0()
        .w(px(splitter::RAIL_WIDTH))
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .bg(theme.sidebar)
        .border_r_1()
        .border_color(theme.sidebar_border)
        .overflow_hidden()
        .child(band(0., IDENTITY_BANDS[0], colors.identity_top))
        .child(band(
            IDENTITY_BANDS[0],
            RAIL_IDENTITY - IDENTITY_BANDS[0],
            colors.identity_band,
        ))
        .pt(ui(1.))
        .child(mark(cx))
        .child(div().h(px(3.)))
        .child(rail_button(
            "rail-dashboard",
            IconName::Grid2x2,
            32.,
            shell.route() == Route::Dashboard,
            Route::Dashboard,
            cx,
        ))
        .child(rail_button(
            "rail-mission-control",
            IconName::Layers,
            RAIL_TILE,
            shell.route() == Route::MissionControl,
            Route::MissionControl,
            cx,
        ))
        .child(div().h(px(8.)))
        .child(rail_new_session(cx))
        .child(div().h(px(19.)))
        .child(
            div()
                .id("rail-list")
                .min_h_0()
                .flex_1()
                .overflow_y_scroll()
                .children(
                    sessions
                        .enumerate()
                        .map(|(index, (project, position, session))| {
                            let focused = (project, position) == shell.data.focused;
                            div()
                                .id(ElementId::NamedInteger("rail-session".into(), index as u64))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, c| {
                                    this.select((project, position), c)
                                }))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, e: &MouseDownEvent, w, c| {
                                        this.open_session_menu(project, position, e.position, w, c)
                                    }),
                                )
                                .test_support()
                                .relative()
                                .w(px(splitter::RAIL_WIDTH))
                                .h(px(RAIL_TILE))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .size(px(RAIL_TILE))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(ui(8.))
                                        .border_1()
                                        .border_color(if focused {
                                            colors.session_selected_border
                                        } else {
                                            colors.card_divider
                                        })
                                        .when(focused, |v| v.bg(colors.session_selected_top))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(session.agent.tint)
                                        .child(agent_initial(&session.agent, 16.)),
                                )
                                // The shell marks the focused session's tile on the rail's edge.
                                .when(focused, |tile| tile.child(row_reporter(row.clone(), cx)))
                        }),
                ),
        )
        .child(
            div()
                .relative()
                .h(px(38.))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .bg(colors.dock)
                .children(lit.map(|color| dock::alert(color, splitter::RAIL_WIDTH)))
                .when(lit.is_none(), |dock| {
                    dock.border_t_1().border_color(theme.border)
                })
                .when(lit.is_some(), |dock| dock.pt(ui(1.)))
                .pr(ui(10.))
                .child(
                    div()
                        .id("rail-expand")
                        .test_support()
                        .aria_label(t!("sidebar.rail_expand").to_string())
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(ui(6.))
                        .cursor_pointer()
                        .child(icon(IconName::ChevronRight, 14., colors.secondary_text))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx))),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .id("rail-settings")
                        .test_support()
                        .aria_label(t!("dock.settings").to_string())
                        .cursor_pointer()
                        .child(icon(IconName::SlidersVertical, 14., colors.secondary_text))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.toggle_settings(window, cx)),
                        ),
                ),
        )
}

/// The tile that starts a session, in the style of the button in the full
/// sidebar.
fn rail_new_session(cx: &Context<AppShell>) -> impl IntoElement {
    let colors = shell_colors(cx);
    div()
        .id("rail-new-session")
        .on_click(cx.listener(|this, _, w, c| this.show(super::Panel::Project, w, c)))
        .test_support()
        .aria_label(t!("sidebar.new").to_string())
        .w(px(RAIL_TILE))
        .h(px(34.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(ui(8.))
        .border_1()
        .border_color(colors.new_session_border)
        .bg(colors.new_session_fill)
        .cursor_pointer()
        .child(plus(10., colors.secondary_text))
}

/// The product's mark in the rail: its tile inside a dark round well, on the
/// band that carries the name in the full sidebar.
fn mark(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id("rail-mark")
        .test_support()
        .size(px(splitter::RAIL_WIDTH))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme.sidebar)
        .child(
            div()
                .size(px(RAIL_TILE))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(theme.sidebar_border)
                .child(brand_mark(20., cx)),
        )
}

fn rail_button(
    id: &'static str,
    icon_name: IconName,
    height: f32,
    selected: bool,
    route: Route,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .id(id)
        .test_support()
        .relative()
        .w(px(RAIL_TILE))
        .h(px(height))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(ui(8.))
        .border_1()
        .border_color(if selected {
            theme.primary.opacity(0.6)
        } else {
            colors.rail_tile_border
        })
        .bg(if selected {
            theme.primary.opacity(0.35)
        } else {
            colors.rail_tile
        })
        .cursor_pointer()
        // A hairline inside the frame.
        .child(
            div()
                .absolute()
                .inset(px(2.))
                .rounded(ui(6.))
                .border_1()
                .border_color(white().opacity(0.03)),
        )
        .child(icon(
            icon_name,
            14.,
            if selected {
                theme.foreground
            } else {
                theme.muted_foreground
            },
        ))
        .on_click(cx.listener(move |this, _, _, cx| this.navigate(route, cx)))
}
