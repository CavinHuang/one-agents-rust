//! The main pane: what each route shows to the right of the sidebar.
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::{AnyElement, Context, FontWeight, Styled, TestSupportExt as _, div, prelude::*, px};
use rust_i18n::t;

use super::widgets::label;
use super::{AppShell, Route};

pub(super) fn render(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let theme = cx.theme();
    let content: AnyElement = match shell.route() {
        Route::Workspace if shell.data().focused_session().is_none() => ready_stage(cx),
        Route::Workspace => placeholder("workspace-placeholder", "placeholder.workspace", cx),
        Route::Dashboard => placeholder("dashboard-placeholder", "placeholder.dashboard", cx),
        Route::MissionControl => placeholder(
            "mission-control-placeholder",
            "placeholder.mission_control",
            cx,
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
        .child(content)
}

fn placeholder(id: &'static str, key: &str, cx: &Context<AppShell>) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
        .test_support()
        .text_size(px(13.))
        .text_color(theme.muted_foreground)
        .child(t!(key).to_string())
        .into_any_element()
}

/// What the workspace shows until a session is started in it.
fn ready_stage(cx: &Context<AppShell>) -> AnyElement {
    let theme = cx.theme();
    div()
        .id("ready-stage")
        .test_support()
        .flex()
        .flex_col()
        .items_center()
        .child(label(
            &t!("workspace.ready_title"),
            16.,
            FontWeight::SEMIBOLD,
            theme.foreground,
        ))
        .child(div().h(px(5.)))
        .child(label(
            &t!("workspace.ready_sub"),
            12.,
            FontWeight::NORMAL,
            theme.muted_foreground,
        ))
        .child(div().h(px(16.)))
        .child(
            Button::new("change-folder")
                .outline()
                .with_size(gpui_kit::component::Size::Small)
                .label(t!("workspace.change_folder").to_string()),
        )
        .into_any_element()
}
