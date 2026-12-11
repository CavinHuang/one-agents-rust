//! The sidebar: navigation on top, a place for the project list, and a status
//! dock at the bottom. It has a full and a compact-rail form.
use gpui_kit::component::ActiveTheme;
use gpui_kit::{AnyElement, Context, Styled, TestSupportExt as _, div, prelude::*, px};
use rust_i18n::t;

use super::{AppShell, Route, SidebarMode, splitter};
use crate::theme::shell_colors;

pub(super) fn render(shell: &AppShell, width: f32, cx: &Context<AppShell>) -> AnyElement {
    match shell.sidebar().mode {
        SidebarMode::Hidden => div().into_any_element(),
        SidebarMode::Rail => rail(shell, cx).into_any_element(),
        SidebarMode::Full => full(shell, width, cx).into_any_element(),
    }
}

fn full(shell: &AppShell, width: f32, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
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
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .p(px(12.))
                .child(nav_button(
                    "nav-dashboard",
                    &t!("nav.dashboard"),
                    Route::Dashboard,
                    shell.route() == Route::Dashboard,
                    cx,
                ))
                .child(nav_button(
                    "nav-mission-control",
                    &t!("nav.mission_control"),
                    Route::MissionControl,
                    shell.route() == Route::MissionControl,
                    cx,
                )),
        )
        .child(div().flex_1())
}

fn nav_button(
    id: &'static str,
    text: &str,
    route: Route,
    selected: bool,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id(id)
        .test_support()
        .aria_label(text)
        .flex_1()
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(if selected {
            theme.primary.opacity(0.6)
        } else {
            theme.border
        })
        .bg(if selected {
            theme.primary.opacity(0.35)
        } else {
            theme.button
        })
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(theme.foreground)
        .child(text.to_string())
        .on_click(cx.listener(move |this, _, _, cx| this.navigate(route, cx)))
}

fn rail(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id("sidebar")
        .test_support()
        .flex_shrink_0()
        .w(px(splitter::RAIL_WIDTH))
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(48.))
        .gap(px(4.))
        .bg(theme.sidebar)
        .border_r_1()
        .border_color(theme.sidebar_border)
        .overflow_hidden()
        .child(rail_button(
            "rail-dashboard",
            &t!("nav.dashboard"),
            Route::Dashboard,
            shell.route() == Route::Dashboard,
            cx,
        ))
        .child(rail_button(
            "rail-mission-control",
            &t!("nav.mission_control"),
            Route::MissionControl,
            shell.route() == Route::MissionControl,
            cx,
        ))
        .child(div().flex_1())
        .child(
            div()
                .h(px(38.))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .pl(px(4.))
                .bg(shell_colors(cx).dock)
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
                        .text_size(px(12.))
                        .text_color(theme.foreground)
                        .child("›")
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx))),
                ),
        )
}

fn rail_button(
    id: &'static str,
    text: &str,
    route: Route,
    selected: bool,
    cx: &Context<AppShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id(id)
        .test_support()
        .aria_label(text)
        .size(px(40.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(if selected {
            theme.primary.opacity(0.6)
        } else {
            theme.border
        })
        .bg(if selected {
            theme.primary.opacity(0.35)
        } else {
            theme.button
        })
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(theme.foreground)
        .child(text.chars().next().unwrap_or('?').to_string())
        .on_click(cx.listener(move |this, _, _, cx| this.navigate(route, cx)))
}
