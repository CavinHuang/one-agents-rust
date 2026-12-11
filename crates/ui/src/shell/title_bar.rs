//! The title bar: the window controls on the left, the focused session in the
//! middle, the machine's load and the history button on the right.
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::{ActiveTheme, TitleBar};
use gpui_kit::{Context, Styled, div, prelude::*, px};
use rust_i18n::t;

use super::AppShell;

/// Height of the title bar, in points.
const HEIGHT: f32 = 40.;
/// Space kept for the traffic lights before the first control.
const LEFT_PADDING: f32 = 76.;
/// Space between the last control and the window edge.
const RIGHT_PADDING: f32 = 18.;

pub(super) fn render(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    div().relative().flex_shrink_0().child(
        TitleBar::new()
            .h(px(HEIGHT))
            .pl(px(LEFT_PADDING))
            .pr(px(RIGHT_PADDING))
            .bg(cx.theme().background)
            .child(left(shell, cx)),
    )
}

fn left(shell: &AppShell, cx: &Context<AppShell>) -> impl IntoElement {
    let tooltip = if shell.sidebar().mode == super::SidebarMode::Hidden {
        t!("sidebar.show")
    } else {
        t!("sidebar.hide")
    };
    div().flex_1().min_w_0().flex().items_center().child(
        Button::new("sidebar-toggle")
            .ghost()
            .icon(IconName::PanelLeft)
            .tooltip(tooltip.to_string())
            .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
    )
}
