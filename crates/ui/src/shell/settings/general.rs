//! The General, Network proxy and System & permissions tabs.
use super::SettingsEvent;
use crate::shell::widgets::ui;
use crate::shell::workbench::tr;
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, ParentElement, Stateful, Styled,
    TestSupportExt as _, div, prelude::*,
};
use rust_i18n::t;

use super::{SECTION_GAP, Settings, controls, local};
use crate::{
    placeholder::{DATA_DIR, DETECTED_PROXY, DIAGNOSTIC_REPORTS},
    shell::{
        prefs::{EdgeStrips, Locale, Prefs, Proxy},
        widgets::mono,
    },
    theme::settings_colors,
};

/// What a chip of a language stands at, the room on either side of what it
/// says, and the room between two.
const CHIP: f32 = 34.;
const CHIP_PADDING: f32 = 13.5;
const CHIP_GAP: f32 = 8.;
/// The same for the segments of the row about the edge strips, and for the
/// proxy's, which stand a little lower in their row than the title does.
const SEGMENT: f32 = 30.;
const SEGMENT_PADDING: f32 = 10.;
const SEGMENT_GAP: f32 = 8.;
const PROXY_SEGMENT: f32 = 28.4;
const PROXY_PADDING: f32 = 11.;
const PROXY_GAP: f32 = 7.;
const PROXY_OVER: f32 = 1.1;
/// What the small buttons beside a status line stand at, the buttons under
/// it, the buttons of a row, and the proxy's way to refresh what was found.
const SMALL_BUTTON: f32 = 27.8;
const CARD_BUTTON: f32 = 26.5;
const ROW_BUTTON: f32 = 28.;
const REFRESH: f32 = 25.;
/// What a field to type in stands at, and the box the proxy's state is in.
const FIELD: f32 = 29.5;
const STATE: f32 = 41.4;

/// The tab's sections, one under another.
pub(super) fn render(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .gap(ui(SECTION_GAP))
        .child(language(settings, cx))
        .child(workspace(settings, cx))
}

/// The languages the interface speaks, each named in itself.
fn language(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let current = settings.prefs().locale;
    let chips = div()
        .flex()
        .flex_wrap()
        .gap(ui(CHIP_GAP))
        .children(Locale::ALL.iter().map(|locale| {
            let chosen = *locale == current;
            controls::action(
                controls::segment_border(
                    controls::choice(
                        locale.key(),
                        locale.name(),
                        chosen,
                        CHIP,
                        CHIP_PADDING,
                        controls::SEGMENT,
                        cx,
                    ),
                    chosen,
                    cx,
                ),
                cx.listener(move |this, _, _, cx| this.update(|prefs| prefs.locale = *locale, cx)),
            )
        }));
    controls::section(
        controls::Form {
            head: controls::Head::Line,
            width: None,
            after: 12.4,
            bottom: controls::UNDER,
        },
        controls::titled(IconName::Globe, &t!("settings.language"), cx).into_any_element(),
        None,
        chips.into_any_element(),
        cx,
    )
}

/// What the workspace and the terminal do on their own. Its rows begin a
/// point over where the title's line ends.
fn workspace(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let strips =
        div()
            .flex()
            .gap(ui(SEGMENT_GAP))
            .children(
                EdgeStrips::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, mode)| {
                        let chosen = prefs.edge_strips == mode;
                        controls::action(
                            controls::segment_border(
                                controls::choice(
                                    controls::numbered("settings-strips", index),
                                    &mode.name(),
                                    chosen,
                                    SEGMENT,
                                    SEGMENT_PADDING,
                                    if chosen {
                                        controls::SEGMENT
                                    } else {
                                        controls::SEGMENT_REST
                                    },
                                    cx,
                                ),
                                chosen,
                                cx,
                            ),
                            cx.listener(move |this, _, _, cx| {
                                this.update(|prefs| prefs.edge_strips = mode, cx)
                            }),
                        )
                    }),
            );
    let options = div()
        .w_full()
        .flex()
        .flex_col()
        .child(toggled(
            "settings.restore",
            "settings.restore_sub",
            prefs.restore_workspace,
            "settings-restore",
            |prefs| prefs.restore_workspace = !prefs.restore_workspace,
            cx,
        ))
        .child(controls::rule(cx))
        .child(toggled(
            "settings.copy_on_select",
            "settings.copy_on_select_sub",
            prefs.copy_on_select,
            "settings-copy",
            |prefs| prefs.copy_on_select = !prefs.copy_on_select,
            cx,
        ))
        .child(controls::rule(cx))
        .child(controls::row(
            &t!("settings.edge_strips"),
            &t!("settings.edge_strips_sub"),
            strips.into_any_element(),
            cx,
        ))
        .child(controls::rule(cx))
        .child(toggled(
            "settings.shell",
            "settings.shell_sub",
            prefs.enhanced_shell,
            "settings-shell",
            |prefs| prefs.enhanced_shell = !prefs.enhanced_shell,
            cx,
        ))
        .child(controls::rule(cx))
        .child(controls::row(
            local([
                "外链图片",
                "Remote images",
                "外部圖片",
                "外部画像",
                "외부 이미지",
                "Imágenes externas",
            ]),
            tr("ui.preview_only_no_network_request"),
            controls::action(
                controls::switch_on(
                    "settings-external-images",
                    tr("ui.image"),
                    prefs.preview.external_images,
                    false,
                    cx,
                ),
                cx.listener(|s, _, _, c| {
                    s.update(
                        |p| p.preview.external_images = !p.preview.external_images,
                        c,
                    )
                }),
            )
            .into_any_element(),
            cx,
        ));
    controls::section(
        controls::Form {
            head: controls::Head::Line,
            width: None,
            after: -1.,
            bottom: 4.6,
        },
        controls::title_label(&t!("settings.workspace"), cx).into_any_element(),
        None,
        options.into_any_element(),
        cx,
    )
}

/// A row with a switch that turns the option `name` names on and off with
/// `flip`. `description` is the key of what the option does under its name.
fn toggled(
    name: &'static str,
    description: &'static str,
    on: bool,
    id: &'static str,
    flip: fn(&mut Prefs),
    cx: &mut Context<Settings>,
) -> Div {
    let name = t!(name).to_string();
    let description = t!(description).to_string();
    controls::row(
        &name,
        &description,
        controls::action(
            controls::switch_on(id, &name, on, false, cx),
            cx.listener(move |this, _, _, cx| this.update(flip, cx)),
        )
        .into_any_element(),
        cx,
    )
}

/// Where agents, installers and terminals take their proxy from, what
/// bypasses it, and whether plain shells get it too.
pub(super) fn proxy(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let colors = settings_colors(cx);
    let modes = div().flex().mt(ui(PROXY_OVER)).gap(ui(PROXY_GAP)).children(
        Proxy::ALL.into_iter().enumerate().map(|(index, mode)| {
            let chosen = prefs.proxy == mode;
            controls::action(
                controls::segment_border(
                    controls::choice(
                        controls::numbered("settings-proxy", index),
                        &mode.name(),
                        chosen,
                        PROXY_SEGMENT,
                        PROXY_PADDING,
                        if chosen {
                            controls::SEGMENT - 0.5
                        } else {
                            controls::SEGMENT_REST
                        },
                        cx,
                    ),
                    chosen,
                    cx,
                ),
                cx.listener(move |this, _, _, cx| this.update(|prefs| prefs.proxy = mode, cx)),
            )
        }),
    );
    // What the system has, what the user gives, or nothing.
    let state: AnyElement = match prefs.proxy {
        Proxy::System => {
            let found = div()
                .flex()
                .items_center()
                .gap(ui(8.))
                .child(controls::dot(colors.ok))
                .child(controls::line(
                    &t!("settings.proxy_system"),
                    13.,
                    FontWeight::SEMIBOLD,
                    colors.label,
                ))
                .child(controls::line(
                    DETECTED_PROXY,
                    13.,
                    FontWeight::NORMAL,
                    colors.label,
                ));
            found.into_any_element()
        }
        Proxy::Custom => field(&settings.address, "settings-proxy-address", cx).into_any_element(),
        Proxy::Off => {
            let off = t!("settings.proxy_off").to_string();
            div()
                .flex()
                .items_center()
                .gap(ui(8.))
                .child(controls::dot(colors.neutral))
                .child(controls::line(&off, 13., FontWeight::NORMAL, colors.label))
                .into_any_element()
        }
    };
    let options =
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_start()
            .child(
                div()
                    .id("settings-proxy-state")
                    .test_support()
                    .w_full()
                    .h(ui(STATE))
                    .pl(ui(10.))
                    .pr(ui(7.9))
                    .rounded(ui(8.))
                    .border_1()
                    .border_color(colors.card)
                    .bg(colors.field_fill)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(state)
                    .child(
                        controls::button(
                            "settings-proxy-refresh",
                            &t!("settings.proxy_refresh"),
                            controls::Emphasis::Normal,
                            controls::face(REFRESH, 6., 12.),
                            Some(IconName::RotateCw),
                            cx,
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(move |s, _, _, c| {
                            s.feedback(tr("ui.sample_proxy_refreshed"), c)
                        })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .mt(ui(16.3))
                    .h(ui(12.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(controls::line(
                        &t!("settings.proxy_bypass"),
                        12.,
                        FontWeight::SEMIBOLD,
                        colors.text,
                    ))
                    .child(controls::line(
                        &t!("settings.proxy_bypass_hint"),
                        10.5,
                        FontWeight::NORMAL,
                        colors.faint,
                    )),
            )
            .child(div().h(ui(7.)))
            .child(field(&settings.bypass, "settings-proxy-bypass", cx))
            .child(div().h(ui(12.8)))
            .child(controls::rule(cx))
            .child(
                controls::row(
                    &t!("settings.proxy_for_shell"),
                    &t!("settings.proxy_for_shell_sub"),
                    controls::action(
                        controls::switch_on(
                            "settings-proxy-shell",
                            &t!("settings.proxy_for_shell"),
                            prefs.proxy_for_shell,
                            false,
                            cx,
                        ),
                        cx.listener(|this, _, _, cx| {
                            this.update(|prefs| prefs.proxy_for_shell = !prefs.proxy_for_shell, cx)
                        }),
                    )
                    .into_any_element(),
                    cx,
                )
                // The row ends sooner where the way to try the proxy follows it.
                .pb(ui(11.2)),
            )
            .child(div().h(ui(2.)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(ui(8.))
                    .child(
                        controls::button(
                            "settings-proxy-test",
                            &t!("settings.proxy_test"),
                            controls::Emphasis::Normal,
                            controls::face(ROW_BUTTON, 10., 12.),
                            Some(IconName::Zap),
                            cx,
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(move |s, _, _, c| {
                            let address = s.address.read(c).value().to_string();
                            let invalid = !s.prefs.proxy.valid(&address);
                            s.feedback(
                                if invalid {
                                    tr("ui.invalid_proxy_address")
                                } else {
                                    tr("ui.preview_only_no_network_request")
                                },
                                c,
                            )
                        })),
                    )
                    .child(super::plugins::ip_button("settings-proxy-ip", cx)),
            )
            .child(div().mt(ui(15.2)).child(controls::line(
                &t!("ui.preview_only_no_network_request"),
                11.5,
                FontWeight::NORMAL,
                colors.faint,
            )));
    controls::section(
        controls::Form {
            head: controls::Head::Toolbar,
            width: None,
            after: 15.3,
            bottom: 17.,
        },
        controls::titled(IconName::Network, &t!("settings.proxy"), cx).into_any_element(),
        Some(modes.into_any_element()),
        options.into_any_element(),
        cx,
    )
}

/// A field to type in, with the text of `input` in it.
fn field(
    input: &Entity<InputState>,
    key: &'static str,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    div()
        .id(key)
        .test_support()
        .w_full()
        .h(ui(FIELD))
        .pl(ui(13.))
        .pr(ui(8.))
        .rounded(ui(8.))
        .border_1()
        .border_color(colors.field_border)
        .bg(colors.field_fill)
        .flex()
        .items_center()
        .child(
            Input::new(input)
                .appearance(false)
                .p_0()
                .text_size(ui(11.5))
                .line_height(ui(FIELD)),
        )
}

/// What the system lets the application do, and the ways to look after it.
pub(super) fn permissions(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let colors = settings_colors(cx);
    let summary = settings
        .permissions
        .iter()
        .copied()
        .max()
        .filter(|state| *state >= 2)
        .or_else(|| settings.permissions.contains(&0).then_some(0));
    let status = div()
        .w_full()
        .py(ui(7.))
        .flex()
        .items_center()
        .justify_between()
        .child(controls::status(
            if summary.is_none() {
                colors.ok
            } else {
                colors.neutral
            },
            summary
                .map(permission_text)
                .unwrap_or_else(|| tr("settings.permissions_ready")),
            cx,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(ui(7.))
                .child(
                    controls::button(
                        "settings-permissions-check",
                        &t!("settings.permissions_check"),
                        controls::Emphasis::Normal,
                        controls::face(SMALL_BUTTON, 10., 12.),
                        None,
                        cx,
                    )
                    .cursor_pointer()
                    .on_click(cx.listener(move |s, _, _, c| {
                        s.feedback(
                            format!(
                                "{} · {}",
                                permission_text(s.permissions[0]),
                                permission_text(s.permissions[1])
                            ),
                            c,
                        )
                    })),
                )
                .child(
                    controls::button(
                        "settings-permissions-details",
                        &if settings.permissions_open {
                            tr("ui.collapse").to_owned()
                        } else {
                            t!("settings.permissions_details").to_string()
                        },
                        controls::Emphasis::Quiet,
                        controls::face(SMALL_BUTTON, 10., 12.),
                        None,
                        cx,
                    )
                    .cursor_pointer()
                    .on_click(cx.listener(move |s, _, _, c| {
                        s.permissions_open = !s.permissions_open;
                        c.notify()
                    })),
                ),
        );
    let buttons = div().flex().flex_wrap().gap(ui(8.)).children([
        controls::button(
            "settings-diagnostics",
            &t!("settings.diagnostics", count = DIAGNOSTIC_REPORTS),
            controls::Emphasis::Normal,
            controls::face(CARD_BUTTON, 10., 12.),
            Some(IconName::FileText),
            cx,
        )
        .cursor_pointer()
        .on_click(cx.listener(move |_, _, _, c| c.emit(SettingsEvent::Diagnostics))),
        controls::button(
            "settings-data-dir",
            &t!("settings.open_data_dir"),
            controls::Emphasis::Normal,
            controls::face(CARD_BUTTON, 10., 12.),
            Some(IconName::FolderOpen),
            cx,
        )
        .cursor_pointer()
        .on_click(cx.listener(move |s, _, _, c| s.feedback(DATA_DIR, c))),
        controls::button(
            "settings-onboarding",
            &t!("settings.restart_onboarding"),
            controls::Emphasis::Normal,
            controls::face(CARD_BUTTON, 10., 12.),
            Some(IconName::Sparkles),
            cx,
        )
        .cursor_pointer()
        .on_click(cx.listener(move |_, _, _, c| c.emit(SettingsEvent::Guide))),
    ]);
    let options = div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .child(status)
        .when(settings.permissions_open, |v| {
            v.child(
                div()
                    .id("permission-rows")
                    .test_support()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children([true, false].map(|notifications| {
                        let (name, state, hint, action) = if notifications {
                            (
                                tr("ui.notifications"),
                                permission_text(settings.permissions[0]),
                                tr("ui.receive_alerts_when_a_task_needs"),
                                tr("ui.enable"),
                            )
                        } else {
                            (
                                tr("ui.file_access"),
                                permission_text(settings.permissions[1]),
                                if cfg!(windows) {
                                    tr("ui.preview_only_permissions_unchanged")
                                } else {
                                    tr("ui.full_disk_access_reduces_prompts_for")
                                },
                                if cfg!(windows) {
                                    tr("ui.enable")
                                } else {
                                    tr("ui.full_disk_access")
                                },
                            )
                        };
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .py(ui(13.))
                            .gap(ui(9.))
                            .when(!notifications, |v| v.border_t_1().border_color(colors.rule))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(ui(6.))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(ui(9.))
                                            .child(controls::line(
                                                name,
                                                12.,
                                                FontWeight::SEMIBOLD,
                                                colors.text,
                                            ))
                                            .child(controls::line(
                                                state,
                                                11.,
                                                FontWeight::NORMAL,
                                                if settings.permissions[usize::from(!notifications)]
                                                    == 1
                                                {
                                                    colors.ok.text
                                                } else {
                                                    colors.muted
                                                },
                                            )),
                                    )
                                    .child(controls::line(
                                        hint,
                                        11.5,
                                        FontWeight::NORMAL,
                                        colors.label,
                                    )),
                            )
                            .child(
                                controls::button(
                                    if notifications {
                                        "permission-notify"
                                    } else {
                                        "permission-disk"
                                    },
                                    action,
                                    controls::Emphasis::Normal,
                                    controls::face(28., 9., 12.),
                                    None,
                                    cx,
                                )
                                .cursor_pointer()
                                .on_click(cx.listener(
                                    move |s, _, _, c| {
                                        let i = usize::from(!notifications);
                                        if s.permissions[i] == 3 {
                                            s.feedback(tr("extra.openfail"), c)
                                        } else {
                                            s.permissions[i] = 1;
                                            s.feedback(tr("ui.preview_only_no_system_changes"), c)
                                        }
                                    },
                                )),
                            )
                            .child(super::accounts::action(
                                ("permission-state", usize::from(!notifications)),
                                &format!("{} ↻", tr("ui.sample")),
                                false,
                                cx,
                                move |s, _, c| {
                                    let state = &mut s.permissions[usize::from(!notifications)];
                                    *state = match *state {
                                        0 | 1 => 2,
                                        2 => 3,
                                        _ => 0,
                                    };
                                    let message = permission_text(*state);
                                    s.feedback(message, c)
                                },
                            ))
                    })),
            )
        })
        .child(controls::rule(cx).mt(ui(5.4)))
        .child(div().h(ui(13.3)))
        .child(buttons)
        .child(
            div()
                .mt(ui(15.5))
                .child(mono(DATA_DIR, 11., colors.faint, cx)),
        );
    controls::section(
        controls::Form {
            head: controls::Head::Line,
            width: None,
            after: 4.,
            bottom: 4.9,
        },
        controls::title_label(&t!("settings.permissions"), cx).into_any_element(),
        None,
        options.into_any_element(),
        cx,
    )
}

fn permission_text(n: u8) -> &'static str {
    match n {
        1 => tr("ui.allowed_in_preview"),
        2 => tr("extra.denied"),
        3 => tr("extra.openfail"),
        _ => tr("ui.not_requested"),
    }
}
