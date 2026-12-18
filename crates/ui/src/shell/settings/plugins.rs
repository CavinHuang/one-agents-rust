//! Plugin entry points open the same offline previews as the sidebar.
use super::{Settings, SettingsEvent, controls, local};
use crate::shell::widgets::ui;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, TestSupportExt as _, assets::IconName, div, prelude::*,
};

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

pub(super) fn render(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let colors = crate::theme::settings_colors(cx);
    let prefs = settings.prefs().preview;
    let off = local(["已关闭", "Off", "已關閉", "オフ", "꺼짐", "Desactivado"]);
    let idle = local([
        "待检测",
        "Not checked",
        "待檢測",
        "未確認",
        "미검사",
        "Sin comprobar",
    ]);
    let disconnected = local([
        "未连接",
        "Disconnected",
        "未連線",
        "未接続",
        "연결 끊김",
        "Desconectado",
    ]);
    let remote = local([
        "微信 ClawBot 远程控制",
        "WeChat ClawBot remote control",
        "微信 ClawBot 遠端控制",
        "WeChat ClawBot リモート操作",
        "WeChat ClawBot 원격 제어",
        "Control remoto con WeChat ClawBot",
    ]);
    let ip = local([
        "网络雷达与 IP 检测",
        "Network radar and IP check",
        "網路雷達與 IP 檢測",
        "ネットワークと IP 確認",
        "네트워크 및 IP 확인",
        "Red y comprobación de IP",
    ]);
    let remote_description = local([
        "在微信里通过 ClawBot 远程查看与操作 One。",
        "Use ClawBot to view and control One remotely from WeChat.",
        "在微信裡透過 ClawBot 遠端查看與操作 One。",
        "WeChat の ClawBot で One をリモート操作できます。",
        "WeChat의 ClawBot에서 One을 원격으로 확인하고 제어합니다.",
        "Consulta y controla One a distancia desde WeChat con ClawBot.",
    ]);
    let ip_description = local([
        "查看本机网络信息与出口 IP 检测结果。",
        "View network information and outgoing IP results.",
        "查看本機網路資訊與出口 IP 檢測結果。",
        "ネットワーク情報と外部 IP の検出結果を確認できます。",
        "네트워크 정보와 외부 IP 확인 결과를 봅니다.",
        "Consulta la red y los resultados de la comprobación de IP de salida.",
    ]);
    let open = local([
        "打开面板",
        "Open panel",
        "開啟面板",
        "パネルを開く",
        "패널 열기",
        "Abrir panel",
    ]);

    let card = |title: &str,
                enabled,
                label: &str,
                id,
                flip: fn(&mut super::Preview),
                icon: IconName,
                description: &str,
                action: Option<AnyElement>,
                status_strip: bool| {
        let toggle = controls::action(
            controls::switch_on(id, title, enabled, false, cx),
            cx.listener(move |s, _, _, cx| s.update(|p| flip(&mut p.preview), cx)),
        );
        controls::section(
            controls::Form {
                head: controls::Head::Toolbar,
                width: None,
                after: 2.,
                bottom: 14.,
            },
            div()
                .flex()
                .items_center()
                .gap(ui(7.))
                .child(controls::titled(icon, title, cx))
                .child(controls::badge(colors.neutral, label, true, false, cx))
                .into_any_element(),
            Some(toggle.into_any_element()),
            {
                let description = div().flex_1().min_w_0().child(controls::line(
                    description,
                    12.,
                    FontWeight::NORMAL,
                    colors.muted,
                ));
                if status_strip {
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(ui(8.))
                        .child(description)
                        .child(
                            div()
                                .id("settings-ip-status-strip")
                                .test_support()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(ui(8.))
                                .rounded(ui(7.))
                                .border_1()
                                .border_color(colors.neutral.border)
                                .px(ui(9.))
                                .py(ui(6.))
                                .child(div().flex_1().min_w_0().child(controls::line(
                                    &format!("IPv4 · {idle}"),
                                    11.,
                                    FontWeight::NORMAL,
                                    colors.muted,
                                )))
                                .children(action),
                        )
                        .into_any_element()
                } else {
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(ui(8.))
                        .child(description)
                        .children(action)
                        .into_any_element()
                }
            },
            cx,
        )
    };
    let action = |id, ip| {
        controls::action(
            controls::button(
                id,
                open,
                controls::Emphasis::Normal,
                controls::face(25., 9., 11.),
                None,
                cx,
            ),
            cx.listener(move |_, _, _, cx| {
                cx.emit(if ip {
                    SettingsEvent::IpCheck
                } else {
                    SettingsEvent::WeChatRemote
                })
            }),
        )
        .into_any_element()
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(ui(super::SECTION_GAP))
        .child(card(
            remote,
            prefs.wechat,
            if prefs.wechat { disconnected } else { off },
            "settings-wechat-preview",
            |p| p.wechat = !p.wechat,
            IconName::Bot,
            remote_description,
            prefs.wechat.then(|| action("settings-wechat", false)),
            false,
        ))
        .child(card(
            ip,
            prefs.ip,
            if prefs.ip { idle } else { off },
            "settings-ip-preview",
            |p| p.ip = !p.ip,
            IconName::Globe,
            ip_description,
            prefs.ip.then(|| action("settings-plugin-ip", true)),
            prefs.ip,
        ))
}
