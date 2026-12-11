//! The sidebar: the identity block, the navigation, the project list and the
//! status dock. It has a full and a compact-rail form.
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::{
    AnyElement, App, Context, ElementId, FontWeight, Keystroke, Styled, TestSupportExt as _, div,
    prelude::*, px, transparent_black,
};
use rust_i18n::t;

use super::dock::{self, DockSummary};
use super::widgets::{agent_tile, icon, label, mono, status_text};
use super::{AppShell, Density, Route, SidebarMode, splitter};
use crate::{
    placeholder::{Project, Session},
    theme::shell_colors,
};

/// Height of the name and slogan above the navigation.
const IDENTITY_HEIGHT: f32 = 92.;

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
        .child(identity(cx))
        .child(navigation(shell, density, cx))
        .child(section_header(shell, density, cx))
        .child(project_list(shell, cx))
        .child(checklist_capsule(shell, cx))
        .child(dock(shell, cx))
}

/// The product's name and its one-line promise. The name sits where the
/// reference layout keeps its logo, so a mark can be added without moving
/// anything below.
fn identity(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id("identity")
        .test_support()
        .h(px(IDENTITY_HEIGHT))
        .w_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(8.))
        .child(
            div()
                .text_size(px(32.))
                .line_height(px(32.))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.foreground)
                .child("OneRust"),
        )
        .child(
            label(
                &t!("app.slogan"),
                11.,
                FontWeight::NORMAL,
                theme.muted_foreground,
            )
            .mt(px(-1.5)),
        )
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
                .child(label(
                    &projects.to_string(),
                    11.,
                    FontWeight::NORMAL,
                    theme.muted_foreground,
                )),
        )
        .child(div().flex_1())
        .when(density.show_session_count, |header| {
            header
                .child(label(
                    &count,
                    11.,
                    FontWeight::NORMAL,
                    colors.secondary_text,
                ))
                .child(div().w(px(7.)))
        })
        .child(new_session_button(density, cx))
}

fn new_session_button(density: Density, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id("new-session")
        .test_support()
        .flex_shrink_0()
        .h(px(22.))
        .flex()
        .items_center()
        .gap(px(3.))
        .px(px(if density.show_new_label { 7. } else { 4. }))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.primary)
        .bg(theme.primary.opacity(0.12))
        .child(icon(IconName::Plus, 9., theme.accent))
        .when(density.show_new_label, |button| {
            button.child(label(
                &t!("sidebar.new"),
                11.,
                FontWeight::NORMAL,
                theme.foreground,
            ))
        })
}

/// Every project as a card, each followed by its sessions' cards.
fn project_list(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let focused = shell.data().focused.0;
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
                    div()
                        .id(ElementId::NamedInteger("project".into(), index as u64))
                        .flex()
                        .flex_col()
                        .child(project_card(project, index, index == focused, cx))
                        .children(
                            project
                                .sessions
                                .iter()
                                .enumerate()
                                .map(|(position, session)| session_card(session, position, cx)),
                        )
                }),
        )
}

/// A project: a header with its name, and a row that opens its files.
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
        .relative()
        .mt(px(2.))
        .mx(px(8.))
        .rounded(px(10.))
        .border_1()
        .border_color(if selected {
            colors.project_selected_border
        } else {
            colors.secondary_text.opacity(0.15)
        })
        .when(selected, |card| card.bg(colors.project_selected))
        .overflow_hidden()
        .when(selected, |card| {
            card.child(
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
        .child(
            div()
                .h(px(35.))
                .flex()
                .items_center()
                .pl(px(10.))
                .pr(px(8.))
                .child(icon(IconName::ChevronDown, 14., muted))
                .child(div().w(px(5.)))
                .child(icon(IconName::Folder, 16., project.tint))
                .child(div().w(px(6.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if selected {
                            theme.foreground
                        } else {
                            colors.secondary_text
                        })
                        .child(project.name.clone()),
                )
                .child(
                    div()
                        .size(px(22.))
                        .flex_shrink_0()
                        .rounded_full()
                        .border_1()
                        .border_color(muted.opacity(0.5))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(IconName::Target, 13., theme.accent.opacity(0.9))),
                )
                .child(div().w(px(12.)))
                .child(icon(IconName::UnfoldVertical, 14., muted.opacity(0.7))),
        )
        .child(
            div()
                .w_full()
                .h(px(1.))
                .flex_shrink_0()
                .bg(colors.card_divider),
        )
        .child(files_row(selected, cx))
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
        .when(selected, |row| row.bg(colors.project_files))
        .child(icon(IconName::PanelLeft, 16., colors.project_tint))
        .child(div().w(px(6.)))
        .child(label(
            &t!("sidebar.files"),
            12.,
            FontWeight::NORMAL,
            theme.foreground,
        ))
        .child(div().flex_1())
        .child(Kbd::new(Keystroke::parse("cmd-o").expect("cmd-o is a valid keystroke")).outline())
}

/// A session under its project, joined to it by a line.
fn session_card(session: &Session, position: usize, cx: &App) -> impl IntoElement {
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
        .mx(px(14.))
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
                .child(agent_tile(&session.agent, 24.))
                .child(div().w(px(10.)))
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
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(14.))
                                        .line_height(px(20.))
                                        .text_color(colors.secondary_text)
                                        .child(title),
                                )
                                .child(
                                    mono(
                                        &t!(
                                            "session.updated_hours_ago",
                                            hours = session.updated_hours_ago
                                        ),
                                        12.,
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
                                .pl(px(2.))
                                .gap(px(7.))
                                .child(super::widgets::lamp(session.status, 6., cx))
                                .child(label(
                                    &status_text(session.status),
                                    12.,
                                    FontWeight::NORMAL,
                                    colors.secondary_text,
                                )),
                        ),
                ),
        )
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
        .rounded_full()
        .border_1()
        .border_color(colors.capsule_border)
        .bg(colors.capsule)
        .cursor_pointer()
        .child(icon(IconName::Sparkles, 10., theme.accent))
        .child(div().w(px(6.)))
        .child(label(
            &t!("sidebar.checklist"),
            11.,
            FontWeight::SEMIBOLD,
            theme.foreground,
        ))
        .child(div().w(px(5.)))
        .child(label(
            &t!("sidebar.checklist_progress", done = done, total = total),
            11.,
            FontWeight::SEMIBOLD,
            theme.accent,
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
        .pr(px(11.))
        .bg(colors.dock)
        .border_t_1()
        .border_color(theme.border)
        .child(div().size(px(7.)).flex_shrink_0().rounded_full().bg(lamp))
        .child(div().w(px(9.)))
        .child(label(&text, 11., FontWeight::NORMAL, colors.secondary_text))
        .child(div().flex_1())
        .child(icon(IconName::Command, 16., colors.secondary_text))
        .child(div().w(px(8.)))
        .child(icon(IconName::PanelLeft, 16., colors.secondary_text))
        .child(div().w(px(8.)))
        .child(icon(
            IconName::SlidersHorizontal,
            16.,
            colors.secondary_text,
        ))
}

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
    div()
        .id("sidebar")
        .test_support()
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
        .pt(px(8.))
        .child(mark(cx))
        .child(div().h(px(9.)))
        .child(rail_button(
            "rail-dashboard",
            IconName::Grid2x2,
            shell.route() == Route::Dashboard,
            Route::Dashboard,
            cx,
        ))
        .child(rail_button(
            "rail-mission-control",
            IconName::Layers,
            shell.route() == Route::MissionControl,
            Route::MissionControl,
            cx,
        ))
        .child(
            div()
                .w(px(RAIL_TILE))
                .h(px(34.))
                .flex()
                .items_center()
                .justify_center()
                .mt(px(1.))
                .rounded(px(8.))
                .border_1()
                .border_color(colors.secondary_text.opacity(0.2))
                .bg(theme.button)
                .cursor_pointer()
                .child(icon(IconName::Plus, 14., theme.foreground)),
        )
        .child(div().h(px(20.)))
        .children(sessions.iter().enumerate().map(|(index, session)| {
            // The tile, and the bar that marks the focused one at the rail's edge.
            div()
                .relative()
                .w(px(splitter::RAIL_WIDTH))
                .h(px(40.))
                .mt(px(2.))
                .flex()
                .items_center()
                .justify_center()
                .when(index == focused, |row| {
                    row.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(6.))
                            .w(px(3.))
                            .h(px(28.))
                            .rounded_full()
                            .bg(session.agent.tint),
                    )
                })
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
                        .child(agent_tile(&session.agent, 24.)),
                )
        }))
        .child(div().flex_1())
        .child(
            div()
                .h(px(38.))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .pl(px(4.))
                .pr(px(7.))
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
                        .child(icon(IconName::ChevronRight, 14., theme.foreground))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx))),
                )
                .child(icon(
                    IconName::SlidersHorizontal,
                    16.,
                    colors.secondary_text,
                )),
        )
}

/// Width and height of a destination tile in the rail.
const RAIL_TILE: f32 = 40.;

/// The product's mark, as a round tile when there is no room for its name.
fn mark(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .size(px(46.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(theme.border)
        .bg(theme.button)
        .text_size(px(18.))
        .line_height(px(22.))
        .font_weight(FontWeight::BOLD)
        .text_color(theme.accent)
        .child("R")
}

fn rail_button(
    id: &'static str,
    icon_name: IconName,
    selected: bool,
    route: Route,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .id(id)
        .test_support()
        .size(px(RAIL_TILE))
        .flex()
        .items_center()
        .justify_center()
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
            transparent_black()
        })
        .cursor_pointer()
        .child(icon(
            icon_name,
            16.,
            if selected {
                theme.foreground
            } else {
                theme.muted_foreground
            },
        ))
        .on_click(cx.listener(move |this, _, _, cx| this.navigate(route, cx)))
}
