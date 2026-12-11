//! The title bar: the window controls on the left, the focused session in the
//! middle, the machine's load and the history button on the right.
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::{ActiveTheme, TitleBar};
use gpui_kit::{
    AnyElement, App, Context, FontWeight, Styled, TestSupportExt as _, div, linear_color_stop,
    linear_gradient, prelude::*, px,
};
use rust_i18n::t;

use super::widgets::{self, icon, label, lamp, mono, ring, sparkline, status_text};
use super::{AppShell, Route};
use crate::{
    placeholder::{Quota, Session, SessionStatus, SystemLoad},
    theme::shell_colors,
};

/// Height of the title bar, in points.
pub(super) const HEIGHT: f32 = 40.;
/// Space kept for the traffic lights before the first control.
const LEFT_PADDING: f32 = 76.;
/// Space between the last control and the window edge.
const RIGHT_PADDING: f32 = 18.;
/// Width of each half of the agent and quota capsule.
const CAPSULE_HALF: f32 = 126.;

pub(super) fn render(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    div()
        .relative()
        .flex_shrink_0()
        .child(
            TitleBar::new()
                .h(px(HEIGHT))
                .pl(px(LEFT_PADDING))
                .pr(px(RIGHT_PADDING))
                .bg(cx.theme().background)
                .child(left(shell, cx))
                .child(right(shell, cx)),
        )
        .child(center(shell, cx))
}

fn left(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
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
        .gap(px(20.))
        .child(
            Button::new("sidebar-toggle")
                .ghost()
                .icon(IconName::PanelLeft)
                .tooltip(tooltip.to_string())
                .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
        )
        .children(shell.data().focused_project().map(|_| {
            let text = tab_text(shell);
            div()
                .id("title-tab")
                .test_support()
                .aria_label(text.clone())
                .font_family(if on_dashboard {
                    theme.font_family.clone()
                } else {
                    theme.mono_font_family.clone()
                })
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(if on_dashboard {
                    theme.foreground
                } else {
                    theme.green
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
            Route::Workspace => {
                Some(session_group(session, &shell.data().quota, cx).into_any_element())
            }
            Route::MissionControl => Some(status_pill(session.status, cx).into_any_element()),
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

/// The focused agent and its quota, as one capsule of two equal halves.
fn session_group(session: &Session, quota: &Quota, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .id("title-session-group")
        .test_support()
        .flex()
        .items_center()
        .h(px(28.))
        .rounded_full()
        .overflow_hidden()
        .border_1()
        .border_color(colors.pill_border)
        .child(
            div()
                .w(px(CAPSULE_HALF))
                .h_full()
                .flex()
                .items_center()
                .pl(px(14.))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(colors.agent_pill_top, 0.),
                    linear_color_stop(colors.agent_pill_bottom, 1.),
                ))
                .child(lamp(session.status, 6., cx))
                .child(div().w(px(12.)))
                .child(widgets::agent_tile(&session.agent, 16., cx))
                .child(div().w(px(4.)))
                .child(label(
                    &session.agent.name,
                    13.,
                    FontWeight::SEMIBOLD,
                    theme.foreground,
                )),
        )
        .child(quota_pill(quota, cx))
}

fn quota_pill(quota: &Quota, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .w(px(CAPSULE_HALF))
        .h_full()
        .flex()
        .items_center()
        .pl(px(12.))
        .bg(linear_gradient(
            180.,
            linear_color_stop(colors.quota_pill_top, 0.),
            linear_color_stop(colors.quota_pill_bottom, 1.),
        ))
        .child(ring(
            f32::from(quota.used_percent) / 100.,
            colors.lamp_waiting,
            15.,
            2.,
        ))
        .child(div().w(px(7.)))
        .child(mono(&quota.window, 10., theme.foreground, cx))
        .child(div().w(px(5.)))
        .child(mono(
            &format!("{}%", quota.used_percent),
            10.,
            colors.lamp_waiting,
            cx,
        ))
        .child(div().w(px(7.)))
        .child(mono(&quota.resets_in, 10., theme.muted_foreground, cx))
}

/// The focused session's status, for the overview that has no terminal.
fn status_pill(status: SessionStatus, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id("title-status-pill")
        .test_support()
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(22.))
        .px(px(10.))
        .rounded_full()
        .border_1()
        .border_color(theme.border)
        .child(lamp(status, 6., cx))
        .child(label(
            &status_text(status),
            12.,
            FontWeight::NORMAL,
            theme.foreground,
        ))
}

fn right(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let on_dashboard = shell.route() == Route::Dashboard;
    div()
        .flex()
        .items_center()
        .when(on_dashboard, |bar| {
            bar.child(
                Button::new("dashboard-refresh")
                    .ghost()
                    .icon(IconName::RefreshCw),
            )
        })
        .when(!on_dashboard, |bar| {
            bar.child(system_load(&shell.data().system, cx))
        })
        .when(shell.route() == Route::Workspace, |bar| {
            bar.child(div().w(px(12.5)))
                .child(div().w(px(1.)).h(px(14.)).bg(theme.border))
                .child(div().w(px(12.)))
                .child(icon(IconName::RotateCcwClock, 16., theme.muted_foreground))
        })
}

/// The processor's load with its recent history, then the memory in use.
fn system_load(system: &SystemLoad, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let colors = shell_colors(cx);
    div()
        .id("title-system-load")
        .test_support()
        .flex()
        .items_center()
        .child(mono("CPU", 12., theme.muted_foreground, cx))
        .child(div().w(px(10.)))
        .child(mono(
            &format!("{}%", system.cpu_percent),
            12.,
            theme.accent,
            cx,
        ))
        .child(div().w(px(5.5)))
        .child(sparkline(system.cpu_history.clone(), theme.accent))
        .child(div().w(px(5.5)))
        .child(mono("·", 12., theme.muted_foreground.opacity(0.5), cx))
        .child(div().w(px(5.5)))
        .child(mono("MEM", 12., theme.muted_foreground, cx))
        .child(div().w(px(13.5)))
        .child(mono(
            &format!("{:.1}G", system.memory_gb),
            12.,
            colors.memory,
            cx,
        ))
}
