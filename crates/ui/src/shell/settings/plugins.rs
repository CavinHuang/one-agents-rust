//! Plugin entry points open the same offline previews as the sidebar.
use super::{Settings, SettingsEvent, controls, local};
use crate::shell::{widgets::ui, workbench::tr};
use gpui_kit::{AnyElement, Context, Div, assets::IconName, div, prelude::*};

pub(super) fn wechat() -> &'static str {
    local([
        "微信 ClawBot",
        "WeChat ClawBot",
        "微信 ClawBot",
        "WeChat ClawBot",
        "WeChat ClawBot",
        "WeChat ClawBot",
    ])
}

pub(super) fn ip_check() -> &'static str {
    local([
        "IP 检测",
        "IP check",
        "IP 檢測",
        "IP チェック",
        "IP 확인",
        "Comprobar IP",
    ])
}

pub(super) fn ip_button(id: &'static str, cx: &Context<Settings>) -> AnyElement {
    controls::action(
        controls::button(
            id,
            ip_check(),
            controls::Emphasis::Normal,
            controls::face(28., 10., 12.),
            Some(IconName::Globe),
            cx,
        ),
        cx.listener(|_, _, _, c| c.emit(SettingsEvent::IpCheck)),
    )
    .into_any_element()
}

pub(super) fn render(cx: &mut Context<Settings>) -> Div {
    let remote = local([
        "微信远程",
        "Remote control",
        "微信遠端",
        "リモート操作",
        "원격 제어",
        "Control remoto",
    ]);
    let open = controls::action(
        controls::button(
            "settings-wechat",
            remote,
            controls::Emphasis::Normal,
            controls::face(28., 10., 12.),
            Some(IconName::Bot),
            cx,
        ),
        cx.listener(|_, _, _, c| c.emit(SettingsEvent::WeChatRemote)),
    );
    let card = |icon, title: &str, description: &str, button: AnyElement| {
        controls::section(
            controls::Form {
                head: controls::Head::Toolbar,
                width: None,
                after: 10.,
                bottom: 16.,
            },
            controls::titled(icon, title, cx).into_any_element(),
            Some(button),
            controls::line(
                description,
                12.,
                gpui_kit::FontWeight::NORMAL,
                crate::theme::settings_colors(cx).muted,
            )
            .line_height(ui(17.))
            .into_any_element(),
            cx,
        )
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(ui(super::SECTION_GAP))
        .child(card(
            IconName::Bot,
            wechat(),
            tr("ui.window_preview_only_no_authorization_will"),
            open.into_any_element(),
        ))
        .child(card(
            IconName::Globe,
            ip_check(),
            tr("ui.preview_only_no_network_request"),
            ip_button("settings-plugin-ip", cx),
        ))
}
