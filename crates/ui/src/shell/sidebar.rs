//! The sidebar: the identity block, the navigation, the project list and the
//! status dock. It has a full and a compact-rail form.
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, FontWeight, Hsla, Path, PathBuilder, Pixels,
    Point, Styled, TestSupportExt as _, Window, canvas, div, point, prelude::*, px, white,
};
use rust_i18n::t;
use std::{cell::Cell, rc::Rc};

use super::dock::{self, DockSummary};
use super::widgets::{
    agent_initial, agent_tile, icon, key_cap, label, mono, mono_weight, plus, status_text,
    target_button,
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
/// The arc under the slogan is the top of a very large circle: its radius, the
/// height of its apex, and how far below it a fainter echo runs.
const ARC_RADIUS: f32 = 800.;
const ARC_APEX: f32 = 63.4;
const ARC_ECHO: f32 = 7.;
/// How far out the arc steps down in brightness: the shares of the half-width
/// at which it does, the four levels, and the share at which it ends.
const ARC_STEPS: [f32; 3] = [0.411, 0.614, 0.72];
const ARC_LEVELS: [f32; 4] = [1., 0.67, 0.405, 0.15];
const ARC_END: f32 = 0.923;
/// The ruler's ticks: their spacing, the offset of the first long one from the
/// centre, and how many long ones there are, every fourth tick. Each fades
/// with its distance from the apex.
const TICK_STEP: f32 = 13.5;
const TICK_FIRST: f32 = -60.75;
const TICK_LONG_EVERY: i32 = 4;
const TICK_LONG_COUNT: i32 = 5;
/// Height of the handle that marks the focused session's row on the divider.
const SESSION_TAB_HEIGHT: f32 = 43.;

pub(super) fn render(shell: &AppShell, width: f32, cx: &Context<AppShell>) -> AnyElement {
    match shell.sidebar().mode {
        SidebarMode::Hidden => div().into_any_element(),
        SidebarMode::Rail => rail(shell, cx).into_any_element(),
        SidebarMode::Full => full(shell, width, cx).into_any_element(),
    }
}

fn full(shell: &AppShell, width: f32, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let density = Density::at(width);
    div()
        .id("sidebar")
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
        .child(identity(width, cx))
        .child(navigation(shell, density, cx))
        .child(section_header(shell, density, cx))
        .child(project_list(shell, cx))
        .child(checklist_capsule(shell, cx))
        .child(dock(shell, cx))
}

/// The product's mark, name and slogan. They sit on a lighter band with a soft
/// glow, above an arc that carries a ruler.
fn identity(width: f32, cx: &App) -> impl IntoElement {
    let colors = shell_colors(cx);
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
        .child(horizon(*colors))
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .pt(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(brand_mark(21., cx).id("identity-mark").test_support())
                        .child(
                            div()
                                .id("identity-name")
                                .test_support()
                                .text_size(px(32.))
                                .line_height(px(32.))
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
                        .gap(px(8.))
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
fn brand_mark(size: f32, cx: &App) -> gpui_kit::Div {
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
        .text_size(px(size * 0.57))
        .line_height(px(size))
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

/// The arc under the slogan and the ticks across it.
fn horizon(colors: ShellColors) -> impl IntoElement {
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| paint_horizon(bounds, &colors, window),
    )
    // Pinned to the block: left to itself, an absolute element takes the
    // position it would have had in the flow.
    .absolute()
    .inset_0()
}

fn paint_horizon(bounds: Bounds<Pixels>, colors: &ShellColors, window: &mut Window) {
    let ink = colors.identity_arc;
    let center = point(
        bounds.center().x,
        bounds.origin.y + px(ARC_APEX + ARC_RADIUS),
    );
    let half = bounds.size.width.as_f32() / 2.;
    let echo = center + point(px(0.), px(ARC_ECHO));

    // The echo keeps its one brightness from end to end.
    window.paint_path(
        circle_arc(echo, -ARC_END * half, ARC_END * half),
        ink.opacity(ARC_LEVELS[3]),
    );

    // The arc itself steps down on both sides of the apex.
    let edges = [0., ARC_STEPS[0], ARC_STEPS[1], ARC_STEPS[2], ARC_END];
    for (index, alpha) in ARC_LEVELS.iter().enumerate() {
        let (near, far) = (edges[index] * half, edges[index + 1] * half);
        window.paint_path(circle_arc(center, near, far), ink.opacity(*alpha));
        window.paint_path(circle_arc(center, -far, -near), ink.opacity(*alpha));
    }

    // Each tick fades with its distance from the apex: by the quarter of the
    // half-width it is in. Long ticks are brighter than short ones.
    let fade = [0.875, 0.625, 0.375, 0.125];
    for (long, brightness) in [(true, 0.62), (false, 0.23)] {
        for (group, fade) in fade.iter().enumerate() {
            let mut ticks = PathBuilder::stroke(px(1.));
            let mut any = false;
            for tick in -8..=17 {
                let offset = TICK_FIRST + TICK_STEP * tick as f32;
                let share = offset.abs() / half;
                let is_long = (0..TICK_LONG_EVERY * TICK_LONG_COUNT).contains(&tick)
                    && tick % TICK_LONG_EVERY == 0;
                if share > ARC_END || (share * 4.) as usize != group || is_long != long {
                    continue;
                }
                let length = if long { 5. } else { 3. };
                let height = (ARC_RADIUS * ARC_RADIUS - offset * offset).sqrt();
                // Ticks point at the circle's centre, which is far below.
                let along = point(px(offset / ARC_RADIUS), px(-height / ARC_RADIUS));
                let on_arc = point(center.x + px(offset), center.y - px(height));
                let half_length = along * (length / 2.);
                ticks.move_to(on_arc - half_length);
                ticks.line_to(on_arc + half_length);
                any = true;
            }
            if any {
                window.paint_path(
                    ticks
                        .build()
                        .expect("a set of line segments is a valid path"),
                    ink.opacity(brightness * fade),
                );
            }
        }
    }

    // A bright, slightly flat point on the apex.
    let (across, down) = (1.5, 1.3);
    let apex = center.y - px(ARC_RADIUS);
    let mut dot = PathBuilder::fill();
    for step in 0..=16 {
        let angle = std::f32::consts::TAU * step as f32 / 16.;
        let at = point(
            center.x + px(across * angle.cos()),
            apex + px(down * angle.sin()),
        );
        if step == 0 {
            dot.move_to(at);
        } else {
            dot.line_to(at);
        }
    }
    dot.close();
    window.paint_path(
        dot.build().expect("a closed polyline is a valid path"),
        colors.identity_name.opacity(0.24),
    );
}

/// The top of the circle centred at `center`, between two horizontal offsets
/// from its apex.
fn circle_arc(center: Point<Pixels>, from: f32, to: f32) -> Path {
    let mut path = PathBuilder::stroke(px(1.));
    for step in 0..=8 {
        let offset = from + (to - from) * step as f32 / 8.;
        let height = (ARC_RADIUS * ARC_RADIUS - offset * offset).sqrt();
        let point = point(center.x + px(offset), center.y - px(height));
        if step == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    path.build().expect("a polyline is a valid path")
}

fn navigation(shell: &AppShell, density: Density, cx: &Context<AppShell>) -> impl IntoElement {
    let hint = density
        .show_hint
        .then(|| t!("nav.mission_control_hint").to_string());
    div()
        .id("navigation")
        .test_support()
        .h(px(32.))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(12.))
        .pr(px(12.))
        .child(nav_button(
            "nav-dashboard",
            IconName::Grid2x2,
            &t!("nav.dashboard"),
            shell.route() == Route::Dashboard,
            None,
            Route::Dashboard,
            cx,
        ))
        .child(nav_button(
            "nav-mission-control",
            IconName::Layers,
            &t!("nav.mission_control"),
            shell.route() == Route::MissionControl,
            hint,
            Route::MissionControl,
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
    route: Route,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let has_hint = hint.is_some();
    div()
        .id(id)
        .test_support()
        .aria_label(text)
        .h(px(32.))
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .px(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(if selected {
            theme.primary.opacity(0.6)
        } else {
            colors.secondary_text.opacity(0.2)
        })
        .bg(if selected {
            theme.primary.opacity(0.35)
        } else {
            theme.button
        })
        .cursor_pointer()
        .when(!has_hint, |button| button.justify_center())
        .child(icon(
            icon_name,
            14.,
            if selected {
                theme.foreground
            } else {
                theme.muted_foreground
            },
        ))
        .child(div().w(px(6.)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(if selected {
                    theme.foreground
                } else {
                    colors.secondary_text
                })
                .child(text.to_string()),
        )
        .when_some(hint, |button, hint| {
            button.child(div().flex_1().min_w(px(6.))).child(mono(
                &hint,
                11.,
                theme.muted_foreground,
                cx,
            ))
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
        .mt(px(12.))
        .h(px(24.))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(15.))
        .pr(px(8.))
        .child(label(
            &t!("sidebar.current_projects"),
            11.,
            FontWeight::NORMAL,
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
        .child(div().flex_1())
        .when(density.show_session_count, |header| {
            header
                .child(mono(&count, 12., colors.secondary_text, cx))
                .child(div().w(px(2.)))
        })
        .child(new_session_button(density, cx))
}

fn new_session_button(density: Density, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .id("new-session")
        .test_support()
        .flex_shrink_0()
        .h(px(21.))
        .flex()
        .items_center()
        .gap(px(4.5))
        .pl(px(6.5))
        .pr(px(if density.show_new_label { 4.5 } else { 6.5 }))
        .rounded(px(5.))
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
        .overflow_hidden()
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
                        .mt(px(2.))
                        .mx(px(8.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(if selected {
                            colors.project_selected_border
                        } else {
                            colors.secondary_text.opacity(0.15)
                        })
                        .when(selected, |group| group.bg(colors.project_group))
                        .overflow_hidden()
                        .child(project_card(project, index, selected, cx))
                        .children(
                            project
                                .sessions
                                .iter()
                                .enumerate()
                                .map(|(position, session)| {
                                    session_card(
                                        session,
                                        position,
                                        selected && position == focused_session,
                                        &row,
                                        cx,
                                    )
                                }),
                        )
                        // The room between the last session and the card's edge.
                        .when(!project.sessions.is_empty(), |group| {
                            group.child(div().h(px(5.)).flex_shrink_0())
                        })
                }),
        )
}

/// A project's header with its name, and the row that opens its files. The
/// card around them and around the project's sessions is drawn by the list.
fn project_card(project: &Project, position: usize, selected: bool, cx: &App) -> impl IntoElement {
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
        .child(
            div()
                .relative()
                .h(px(35.))
                .flex()
                .items_center()
                .pl(px(10.))
                .pr(px(8.))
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
                .child(icon(IconName::ChevronDown, 12., muted))
                .child(div().w(px(8.)))
                .child(icon(IconName::Folder, 12., project.tint))
                .child(div().w(px(4.)))
                .child(
                    mono_weight(
                        &project.name,
                        13.,
                        FontWeight::BOLD,
                        if selected {
                            theme.foreground
                        } else {
                            colors.secondary_text
                        },
                        cx,
                    )
                    .flex_1()
                    .min_w_0()
                    .truncate(),
                )
                .child(target_button(cx))
                .child(div().w(px(12.)))
                .child(icon(IconName::ExternalLink, 10., colors.unfold_icon)),
        )
        .child(
            div()
                .w_full()
                .h(px(1.))
                .flex_shrink_0()
                .bg(colors.card_divider),
        )
        .child(files_row(selected, cx))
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

fn files_row(selected: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .h(px(31.))
        .flex()
        .items_center()
        .pl(px(10.))
        .pr(px(10.))
        .when(selected, |row| {
            row.bg(gpui_kit::linear_gradient(
                105.,
                gpui_kit::linear_color_stop(colors.project_files_top, 0.),
                gpui_kit::linear_color_stop(colors.project_files_bottom, 1.),
            ))
        })
        .child(icon(IconName::PanelLeft, 12., colors.project_tint))
        .child(div().w(px(5.)))
        .child(mono(&t!("sidebar.files"), 12., theme.foreground, cx))
        .child(div().flex_1())
        .child(key_cap("⌘ O", cx))
}

/// A session under its project, joined to it by a line. The focused one
/// reports where its row is, so the shell can mark it on the divider.
fn session_card(
    session: &Session,
    position: usize,
    focused: bool,
    row: &Rc<Cell<Option<Bounds<Pixels>>>>,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let line = colors.project_tint.opacity(0.8);
    let title = session
        .title
        .clone()
        .unwrap_or_else(|| t!("session.untitled").to_string());
    div()
        .id(ElementId::NamedInteger(
            "session-card".into(),
            position as u64,
        ))
        .test_support()
        .relative()
        .mt(px(1.))
        .mx(px(5.))
        .h(px(60.))
        .flex_shrink_0()
        .rounded(px(8.))
        .border_1()
        .border_color(colors.session_selected_border)
        .bg(gpui_kit::linear_gradient(
            180.,
            gpui_kit::linear_color_stop(colors.session_selected_top, 0.),
            gpui_kit::linear_color_stop(colors.session_selected_bottom, 1.),
        ))
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(13.))
                .w(px(1.5))
                .h(px(30.))
                .bg(line),
        )
        .child(
            div()
                .absolute()
                .top(px(28.5))
                .left(px(13.))
                .h(px(1.5))
                .w(px(19.))
                .bg(line),
        )
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .pl(px(30.))
                .pr(px(9.))
                .child(agent_tile(&session.agent, 26., cx))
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
                                    mono_weight(
                                        &title,
                                        13.,
                                        FontWeight::NORMAL,
                                        colors.secondary_text,
                                        cx,
                                    )
                                    .flex_1()
                                    .min_w_0()
                                    .truncate(),
                                )
                                .child(
                                    mono(
                                        &t!(
                                            "session.updated_hours_ago",
                                            hours = session.updated_hours_ago
                                        ),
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
                                .mt(px(5.))
                                .flex()
                                .items_center()
                                .pl(px(7.))
                                .gap(px(7.))
                                .child(super::widgets::lamp(session.status, 6., cx))
                                .child(mono(
                                    &status_text(session.status),
                                    11.,
                                    colors.secondary_text,
                                    cx,
                                )),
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
        .test_support()
        .mx(px(8.))
        .mb(px(5.))
        .h(px(26.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(11.))
        .pr(px(10.))
        .rounded(px(4.))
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
                .gap(px(3.))
                .children((0..total).map(|step| {
                    div()
                        .w(px(6.5))
                        .h(px(3.))
                        .rounded_full()
                        .bg(if step < done {
                            theme.accent
                        } else {
                            theme.muted_foreground.opacity(0.35)
                        })
                })),
        )
        .child(div().w(px(10.)))
        .child(icon(IconName::Close, 8., theme.muted_foreground))
}

/// The one-line summary of every session, and the buttons at the very bottom.
fn dock(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let statuses: Vec<_> = shell
        .data()
        .sessions()
        .map(|session| session.status)
        .collect();
    let (lamp, text) = match dock::summarize(&statuses) {
        DockSummary::AllReady => (colors.lamp_ready, t!("sidebar.all_ready").to_string()),
        DockSummary::Running(count) => (
            colors.lamp_running,
            if count == 1 {
                t!("sidebar.dock_running_one", count = count)
            } else {
                t!("sidebar.dock_running_other", count = count)
            }
            .to_string(),
        ),
        DockSummary::Waiting(count) => (
            colors.lamp_waiting,
            if count == 1 {
                t!("sidebar.dock_waiting_one", count = count)
            } else {
                t!("sidebar.dock_waiting_other", count = count)
            }
            .to_string(),
        ),
    };
    div()
        .id("dock")
        .test_support()
        .aria_label(text.clone())
        .h(px(38.))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(13.))
        .pr(px(14.))
        .bg(colors.dock)
        .border_t_1()
        .border_color(theme.border)
        .child(div().size(px(7.)).flex_shrink_0().rounded_full().bg(lamp))
        .child(div().w(px(9.)))
        .child(mono(&text, 11., colors.secondary_text, cx))
        .child(div().flex_1())
        .child(icon(IconName::Command, 14., colors.secondary_text))
        .child(div().w(px(10.)))
        .child(icon(IconName::PanelLeft, 14., colors.secondary_text))
        .child(div().w(px(10.)))
        .child(icon(
            IconName::SlidersHorizontal,
            14.,
            colors.secondary_text,
        ))
}

/// The handle on the divider that marks the focused session's row. The sidebar
/// reports the row while painting, so this is one frame behind it.
pub(super) fn session_tab(
    row: Option<Bounds<Pixels>>,
    sidebar_width: f32,
    cx: &App,
) -> Option<AnyElement> {
    let row = row?;
    let color = shell_colors(cx).session_tab;
    // The row is reported in window coordinates, while the handle sits in the
    // shell's body, which starts under the title bar.
    let top = row.center().y - px(super::title_bar::HEIGHT) - px(SESSION_TAB_HEIGHT / 2.);
    // The handle and the glow around it: how far each starts from the
    // handle's left edge, how wide it is, and how bright.
    let columns = [
        (-3., 3., 0.28),
        (0., 2., 1.),
        (2., 1., 0.46),
        (3., 3., 0.125),
    ];
    Some(
        div()
            .id("session-tab")
            .test_support()
            .absolute()
            .left(px(sidebar_width - 1.2))
            .top(top)
            .w(px(2.))
            .h(px(SESSION_TAB_HEIGHT))
            .children(columns.map(|(offset, width, alpha)| {
                fading_column(color, alpha)
                    .absolute()
                    .left(px(offset))
                    .top_0()
                    .w(px(width))
                    .h_full()
            }))
            .into_any_element(),
    )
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
        .data()
        .focused_project()
        .map(|project| project.sessions.as_slice())
        .unwrap_or_default();
    let focused = shell.data().focused.1;
    let row = shell.session_row().clone();
    div()
        .id("sidebar")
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
        .pt(px(1.))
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
        .children(sessions.iter().enumerate().map(|(index, session)| {
            div()
                .id(ElementId::NamedInteger("rail-session".into(), index as u64))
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
                        .rounded(px(8.))
                        .border_1()
                        .border_color(colors.session_selected_border)
                        .bg(colors.session_selected_top)
                        .font_weight(FontWeight::BOLD)
                        .text_color(session.agent.tint)
                        .child(agent_initial(&session.agent, 16.)),
                )
                // The shell marks the focused session's tile on the rail's edge.
                .when(index == focused, |tile| {
                    tile.child(row_reporter(row.clone(), cx))
                })
        }))
        .child(div().flex_1())
        .child(
            div()
                .h(px(38.))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .pr(px(10.))
                .bg(colors.dock)
                .border_t_1()
                .border_color(theme.border)
                .child(
                    div()
                        .id("rail-expand")
                        .test_support()
                        .aria_label(t!("sidebar.rail_expand").to_string())
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .cursor_pointer()
                        .child(icon(IconName::ChevronRight, 14., colors.secondary_text))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx))),
                )
                .child(div().flex_1())
                .child(icon(IconName::SlidersVertical, 14., colors.secondary_text)),
        )
}

/// The tile that starts a session, in the style of the button in the full
/// sidebar.
fn rail_new_session(cx: &Context<AppShell>) -> impl IntoElement {
    let colors = shell_colors(cx);
    div()
        .id("rail-new-session")
        .test_support()
        .aria_label(t!("sidebar.new").to_string())
        .w(px(RAIL_TILE))
        .h(px(34.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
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
        .rounded(px(8.))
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
                .rounded(px(6.))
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
