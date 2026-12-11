//! The main pane: what each route shows to the right of the sidebar.
use gpui_kit::component::ActiveTheme;
use gpui_kit::{Context, Styled, TestSupportExt as _, div, prelude::*, px};
use rust_i18n::t;

use super::{AppShell, Route};

pub(super) fn render(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let (placeholder, text) = match shell.route() {
        Route::Workspace => ("workspace-placeholder", t!("placeholder.workspace")),
        Route::Dashboard => ("dashboard-placeholder", t!("placeholder.dashboard")),
        Route::MissionControl => (
            "mission-control-placeholder",
            t!("placeholder.mission_control"),
        ),
    };
    div()
        .id("main-pane")
        .test_support()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.background)
        .child(
            div()
                .id(placeholder)
                .test_support()
                .text_size(px(13.))
                .text_color(theme.muted_foreground)
                .child(text.to_string()),
        )
}
