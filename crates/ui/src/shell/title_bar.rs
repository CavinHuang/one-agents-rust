//! The title bar: the window controls on the left, the focused session in the
//! middle, the machine's load and the history button on the right.
use crate::shell::widgets::ui;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::{ActiveTheme, TitleBar};
use gpui_kit::{
    AnyElement, App, Context, Div, FontWeight, Hsla, Styled, TestSupportExt as _, div,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use rust_i18n::t;

use super::widgets::{
    self, agent_mark, horizontal, icon, label, lamp, mono_weight, panel_icon, ring, sparkline,
    status_text,
};
use super::{AppShell, Route};
use crate::{
    placeholder::{Quota, Session, SessionStatus, SystemLoad},
    theme::shell_colors,
};

/// Height of the title bar, in points.
pub(super) const HEIGHT: f32 = 40.;
/// Space kept for the traffic lights before the first control.
const LEFT_PADDING: f32 = if cfg!(windows) { 10. } else { 76. };
/// Space between the last control and the window edge.
const RIGHT_PADDING: f32 = 18.;
/// The least width of the part of the capsule that names the agent. The quota
/// takes as much beside it, less the line between the two.
const AGENT_LEAST: f32 = 125.;
/// How strongly the capsule's border takes the color of a session that needs
/// the user.
const ATTENTION: f32 = 0.57;
/// The line along the top of the capsule is two highlights that fade from the
/// middle: a cool one and a shorter warm one over it, each with its strength
/// and its reach, as a share of half the capsule.
const SHEEN_COOL: f32 = 0.4;
const SHEEN_COOL_REACH: f32 = 110. / 127.;
const SHEEN_WARM: f32 = 0.14;
const SHEEN_WARM_REACH: f32 = 70. / 127.;

pub(super) fn render(
    shell: &AppShell,
    window: &gpui_kit::Window,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let chrome = if cfg!(windows) {
        windows_chrome(shell, window, cx).into_any_element()
    } else {
        TitleBar::new()
            .h(px(HEIGHT))
            .pl(px(LEFT_PADDING))
            .pr(px(RIGHT_PADDING))
            .bg(cx.theme().background)
            .border_color(shell_colors(cx).title_border)
            .child(left(shell, cx))
            .child(right(shell, cx))
            .into_any_element()
    };
    div()
        .relative()
        .flex_shrink_0()
        .child(chrome)
        .child(center(shell, cx))
}

/// Do not give Windows HTCAPTION ownership of every child in the custom bar:
/// a non-client release never delivers the GPUI button click. Only the free
/// title gap and the three system controls are non-client hit targets.
fn windows_chrome(
    shell: &AppShell,
    window: &gpui_kit::Window,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    use gpui_kit::WindowControlArea;
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let free_start = 282.;
    let midpoint = window.bounds().size.width.as_f32() * 0.5;
    let free_width = (midpoint - free_start - 165.).max(0.);
    div()
        .flex()
        .relative()
        .id("title-bar")
        .test_support()
        .items_center()
        .h(px(HEIGHT))
        .pl(px(LEFT_PADDING))
        .pr(px(RIGHT_PADDING))
        .border_b_1()
        .border_color(colors.title_border)
        .bg(theme.background)
        .child(left(shell, cx))
        .child(right(shell, cx))
        .child(windows_controls(window, cx))
        .when(free_width > 0., |v| {
            v.child(
                div()
                    .id("title-drag-gap")
                    .test_support()
                    .absolute()
                    .left(px(free_start))
                    .top(px(3.))
                    .bottom_0()
                    .w(px(free_width))
                    .window_control_area(WindowControlArea::Drag),
            )
        })
}

pub(super) fn windows_controls(window: &gpui_kit::Window, cx: &App) -> impl IntoElement {
    use gpui_kit::WindowControlArea;
    let theme = cx.theme();
    div()
        .id("window-controls")
        .test_support()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h_full()
        .children(
            [
                ("minimize", IconName::WindowMinimize, WindowControlArea::Min),
                if window.is_maximized() {
                    ("restore", IconName::WindowRestore, WindowControlArea::Max)
                } else {
                    ("maximize", IconName::WindowMaximize, WindowControlArea::Max)
                },
                ("close", IconName::WindowClose, WindowControlArea::Close),
            ]
            .into_iter()
            .map(|(id, mark, area)| {
                div()
                    .id(id)
                    .test_support()
                    .h_full()
                    .w(px(34.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(theme.foreground)
                    .hover(|v| {
                        v.bg(if id == "close" {
                            theme.danger
                        } else {
                            theme.secondary_hover
                        })
                    })
                    .window_control_area(area)
                    .child(icon(mark, 12., theme.foreground))
            }),
        )
}
fn left(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let on_dashboard = shell.route() == Route::Dashboard;
    let tooltip = if shell.sidebar().mode == super::SidebarMode::Hidden {
        t!("sidebar.show")
    } else {
        t!("sidebar.hide")
    };
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(ui(if cfg!(windows) { 8. } else { 18.75 }))
        .child(
            Button::new("sidebar-toggle")
                .ghost()
                .ml(px(-1.))
                .mt(ui(1.))
                .child(panel_icon(colors.toggle_icon))
                .tooltip(tooltip.to_string())
                .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
        )
        .when(cfg!(windows), |el| {
            el.child(
                Button::new("app-menu")
                    .ghost()
                    .tooltip("OneRust")
                    .child("☰")
                    .on_click(cx.listener(|s, _, w, c| {
                        s.show(super::Panel::Companion(super::companion::Page::Menu), w, c)
                    })),
            )
        })
        .children(shell.data().focused_project().map(|_| {
            let text = tab_text(shell);
            div()
                .id("title-tab")
                .max_w(px(190.))
                .truncate()
                .cursor_pointer()
                .on_click(cx.listener(|s, _, w, c| s.show(super::Panel::Recent, w, c)))
                .test_support()
                .aria_label(text.clone())
                .font_family(if on_dashboard {
                    theme.font_family.clone()
                } else {
                    theme.mono_font_family.clone()
                })
                .text_size(ui(11.))
                .line_height(ui(15.))
                .text_color(if on_dashboard {
                    theme.foreground
                } else {
                    colors.project_tag
                })
                .child(text)
        }))
}

/// The tab's text: the focused project's name in brackets, or the view's name.
fn tab_text(shell: &AppShell) -> String {
    let project = shell.data().focused_project().expect("a project has focus");
    if shell.route() == Route::Dashboard {
        t!("nav.dashboard").to_string()
    } else {
        format!("[{}]", project.name)
    }
}

/// Stretched across the whole bar so its content sits at the centre of the
/// window, whatever the side controls weigh.
fn center(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let group: Option<AnyElement> = shell
        .data()
        .focused_session()
        .and_then(|session| match shell.route() {
            Route::Workspace | Route::Files | Route::ProjectMatrix
                if session.agent.name == "Shell" =>
            {
                Some(
                    div()
                        .id("shell-badge")
                        .test_support()
                        .flex()
                        .items_center()
                        .gap(ui(8.))
                        .h(ui(28.))
                        .px(ui(13.))
                        .rounded_full()
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(shell_colors(cx).pill_bottom)
                        .child(agent_mark(&session.agent, 13.))
                        .child(label(
                            if cfg!(windows) && shell.route() == Route::ProjectMatrix {
                                "pwsh"
                            } else {
                                crate::placeholder::SHELL_LABEL
                            },
                            12.,
                            FontWeight::SEMIBOLD,
                            cx.theme().foreground,
                        ))
                        .into_any_element(),
                )
            }
            Route::Workspace | Route::Files | Route::ProjectMatrix => {
                Some(session_group(session, &shell.data().quota, cx).into_any_element())
            }
            Route::MissionControl => Some(
                status_pill(
                    shell
                        .data()
                        .sessions()
                        .filter(|s| s.status == SessionStatus::Running)
                        .count(),
                    cx,
                )
                .into_any_element(),
            ),
            Route::Dashboard => None,
        });
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .children(group)
}

/// The focused agent and its quota in one capsule. A session that needs the
/// user names its state instead of its quota, in the color of that state.
fn session_group(session: &Session, quota: &Quota, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    let state = widgets::lamp_color(session.status, cx);
    let attention = widgets::needs_user(session.status);
    let (border_top, border_bottom) = if attention {
        (state.opacity(ATTENTION + 0.004), state.opacity(ATTENTION))
    } else {
        (colors.pill_border_top, colors.pill_border_bottom)
    };
    // What the capsule calls the session: the agent, and its state when the
    // state is what matters.
    let state_text = super::details::phase(session);
    let name = if attention {
        format!("{} · {}", session.agent.name, state_text)
    } else {
        session.agent.name.clone()
    };
    // The line between the agent and its quota.
    let split = div()
        .w(px(1.))
        .h_full()
        .bg(vertical(colors.pill_split_top, colors.pill_split_bottom));
    div()
        .id("title-session-group")
        .test_support()
        .flex()
        .h(px(28.))
        .rounded_full()
        .p(px(1.))
        .bg(vertical(border_top, border_bottom))
        .child(
            div()
                .relative()
                .flex()
                .h_full()
                .rounded_full()
                .overflow_hidden()
                .bg(vertical(colors.pill_top, colors.pill_bottom))
                .child(
                    div()
                        .id("title-agent")
                        .test_support()
                        .aria_label(name.clone())
                        .flex()
                        .items_center()
                        .h_full()
                        .min_w(px(AGENT_LEAST))
                        .pl(ui(14.))
                        .pr(ui(9.5))
                        .cursor_pointer()
                        // The agent's color is strongest at the left end.
                        .bg(horizontal(
                            session.agent.glow.opacity(0.3),
                            session.agent.glow.opacity(0.055),
                        ))
                        .child(lamp(session.status, 6., cx))
                        .child(div().w(px(9.)))
                        .child(agent_mark(&session.agent, 16.5))
                        .child(div().w(px(4.)))
                        .child(label(
                            &session.agent.name,
                            13.,
                            FontWeight::MEDIUM,
                            if attention { state } else { theme.foreground },
                        ))
                        .when(attention, |agent| {
                            agent.child(label(
                                &format!(" · {}", super::details::phase(session)),
                                13.,
                                FontWeight::MEDIUM,
                                state,
                            ))
                        })
                        // Either half of the capsule brings up the quota.
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_quota(window, cx))),
                )
                .when(!attention, move |inner| {
                    inner
                        .child(split)
                        .child(quota_half(quota, cx).into_any_element())
                })
                // The line along the top, brightest in the middle.
                .child(sheen(
                    colors.pill_sheen_cool.opacity(SHEEN_COOL),
                    SHEEN_COOL_REACH,
                ))
                .child(sheen(
                    colors.pill_sheen_warm.opacity(SHEEN_WARM),
                    SHEEN_WARM_REACH,
                )),
        )
}

/// The agent's quota: a ring, the window it is measured in, how much of it is
/// used and when it resets.
fn quota_half(quota: &Quota, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .id("title-quota")
        .test_support()
        .flex()
        .items_center()
        .h_full()
        .min_w(px(AGENT_LEAST + 1.))
        .cursor_pointer()
        .pl(ui(11.))
        .pr(ui(18.))
        .pt(ui(1.))
        .child(div().id("title-ring").test_support().child(ring(
            f32::from(quota.remaining_percent.unwrap_or(0)) / 100.,
            colors.lamp_waiting,
            colors.ring_track,
            15.,
            2.,
        )))
        .child(div().w(px(6.)))
        .child(figure(
            &quota.window,
            10.,
            FontWeight::NORMAL,
            theme.foreground,
            cx,
        ))
        .child(div().w(px(7.)))
        .child(figure(
            &quota
                .remaining_percent
                .map_or_else(|| "—".to_string(), |left| format!("{}%", left)),
            11.,
            FontWeight::BOLD,
            colors.lamp_waiting,
            cx,
        ))
        .child(div().w(px(5.)))
        .child(figure(
            &quota.resets_in,
            10.,
            FontWeight::NORMAL,
            colors.quota_reset,
            cx,
        ))
        .on_click(cx.listener(|this, _, window, cx| this.toggle_quota(window, cx)))
}

/// A one-point line along the top of the capsule: transparent at both ends
/// and `color` in the middle, fading out within `reach` of it on each side.
fn sheen(color: Hsla, reach: f32) -> impl IntoElement {
    let share = |weight: f32| px(weight * AGENT_LEAST);
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(1.))
        .flex()
        .child(div().flex_shrink_0().w(share(1. - reach)).h_full())
        .child(
            div()
                .flex_1()
                .h_full()
                .bg(horizontal(color.opacity(0.), color)),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .bg(horizontal(color, color.opacity(0.))),
        )
        .child(div().flex_shrink_0().w(share(1. - reach)).h_full())
}

fn vertical(top: Hsla, bottom: Hsla) -> gpui_kit::Background {
    linear_gradient(
        180.,
        linear_color_stop(top, 0.),
        linear_color_stop(bottom, 1.),
    )
}

/// The focused session's status, for the overview that has no terminal.
fn status_pill(count: usize, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id("title-status-pill")
        .test_support()
        .flex()
        .items_center()
        .gap(ui(6.))
        .h(px(22.))
        .px(ui(10.))
        .rounded_full()
        .border_1()
        .border_color(theme.border)
        .child(lamp(SessionStatus::Running, 6., cx))
        .child(label(
            &format!("{count} {}", status_text(SessionStatus::Running)),
            12.,
            FontWeight::NORMAL,
            theme.foreground,
        ))
}

fn right(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let colors = shell_colors(cx);
    let on_dashboard = shell.route() == Route::Dashboard;
    div()
        .flex()
        .items_center()
        .children(
            [
                ("app-logs", "≡", super::companion::Page::Logs),
                (
                    "app-notifications",
                    "◉",
                    super::companion::Page::Notifications,
                ),
            ]
            .into_iter()
            .filter(|(id, _, _)| !on_dashboard || *id != "app-logs")
            .map(|(id, glyph, page)| {
                Button::new(id)
                    .ghost()
                    .tooltip(page.title())
                    .child(glyph)
                    .on_click(
                        cx.listener(move |s, _, w, c| s.show(super::Panel::Companion(page), w, c)),
                    )
            }),
        )
        .when(!on_dashboard, |bar| {
            bar.child(system_load(
                &shell.data().system,
                shell.ui.panel == Some(super::Panel::Resources),
                cx,
            ))
        })
        .when(
            matches!(shell.route(), Route::Workspace | Route::Files),
            |bar| {
                bar.child(div().w(px(14.5)))
                    .child(
                        div()
                            .id("title-divider")
                            .test_support()
                            .mt(ui(1.))
                            .w(px(1.))
                            .h(px(13.))
                            .bg(colors.stat_divider),
                    )
                    .child(div().w(px(5.5)))
                    .child(
                        Button::new("session-history")
                            .when(shell.ui.panel == Some(super::Panel::Prompts), |el| {
                                el.bg(colors.history_icon.opacity(0.2))
                            })
                            .on_click(cx.listener(|this, _, w, c| {
                                this.run(super::CommandId::History, w, c)
                            }))
                            .ghost()
                            .mt(ui(1.))
                            .child(icon(IconName::RotateCcwClock, 13., colors.history_icon))
                            .mr(px(-6.5)),
                    )
            },
        )
}

/// The processor's load with its recent history, then the memory in use.
fn system_load(system: &SystemLoad, active: bool, cx: &Context<AppShell>) -> impl IntoElement {
    let colors = shell_colors(cx);
    div()
        .id("title-system-load")
        .rounded(ui(6.))
        .when(active, |el| el.bg(colors.history_icon.opacity(0.18)))
        .hover(|el| el.bg(colors.history_icon.opacity(0.12)))
        .cursor_pointer()
        .on_click(cx.listener(|this, _, w, c| this.show(super::Panel::Resources, w, c)))
        .test_support()
        .flex()
        .items_center()
        .pt(ui(1.))
        .child(figure(
            "CPU",
            10.,
            FontWeight::NORMAL,
            colors.stat_label,
            cx,
        ))
        .child(div().w(px(11.)))
        .child(figure(
            &format!("{}%", system.cpu_percent),
            11.,
            FontWeight::NORMAL,
            colors.stat_cpu,
            cx,
        ))
        .child(div().w(px(5.)))
        .child(div().id("title-sparkline").test_support().child(sparkline(
            system.cpu_history.clone(),
            colors.spark_fill,
            colors.stat_cpu,
        )))
        .child(div().w(px(7.5)))
        .child(figure("·", 11., FontWeight::NORMAL, colors.stat_dot, cx))
        .child(div().w(px(3.)))
        .child(figure(
            "MEM",
            10.,
            FontWeight::NORMAL,
            colors.stat_label,
            cx,
        ))
        .child(div().w(px(11.5)))
        .child(figure(
            &format!("{:.1}G", system.memory_gb),
            11.,
            FontWeight::NORMAL,
            colors.memory,
            cx,
        ))
}

/// A figure in the title bar. They all share one line height, so figures of
/// different sizes stand on the same line when they are centred together.
fn figure(text: &str, size: f32, weight: FontWeight, color: Hsla, cx: &App) -> Div {
    let line = px(14.);
    if text.chars().all(char::is_uppercase) {
        // The labels are words, so they take the interface font.
        label(text, size, weight, color).line_height(line)
    } else {
        mono_weight(text, size, weight, color, cx).line_height(line)
    }
}
