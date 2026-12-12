//! The General tab: the language of the interface, the workspace and the
//! terminal, the network proxy, and the permissions of the system.
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, ParentElement, Stateful, Styled,
    TestSupportExt as _, div, prelude::*, px,
};
use rust_i18n::t;

use super::{SECTION_GAP, Settings, controls};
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
        .gap(px(SECTION_GAP))
        .child(language(settings, cx))
        .child(workspace(settings, cx))
        .child(controls::lower(proxy(settings, cx)))
        .child(controls::lower(permissions(cx)))
}

/// The languages the interface speaks, each named in itself.
fn language(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let current = settings.prefs().locale;
    let chips = div()
        .flex()
        .gap(px(CHIP_GAP))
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
            .gap(px(SEGMENT_GAP))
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
fn proxy(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let colors = settings_colors(cx);
    let modes = div().flex().mt(px(PROXY_OVER)).gap(px(PROXY_GAP)).children(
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
                .gap(px(8.))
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
                .gap(px(8.))
                .child(controls::dot(colors.neutral))
                .child(controls::line(&off, 13., FontWeight::NORMAL, colors.label))
                .into_any_element()
        }
    };
    let options = div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .id("settings-proxy-state")
                .test_support()
                .w_full()
                .h(px(STATE))
                .pl(px(10.))
                .pr(px(7.9))
                .rounded(px(8.))
                .border_1()
                .border_color(colors.card)
                .bg(colors.field_fill)
                .flex()
                .items_center()
                .justify_between()
                .child(state)
                .child(controls::button(
                    "settings-proxy-refresh",
                    &t!("settings.proxy_refresh"),
                    controls::Emphasis::Normal,
                    controls::face(REFRESH, 6., 12.),
                    Some(IconName::RotateCw),
                    cx,
                )),
        )
        .child(
            div()
                .w_full()
                .mt(px(16.3))
                .h(px(12.))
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
        .child(div().h(px(7.)))
        .child(field(&settings.bypass, "settings-proxy-bypass", cx))
        .child(div().h(px(12.8)))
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
            .pb(px(11.2)),
        )
        .child(div().h(px(2.)))
        .child(controls::button(
            "settings-proxy-test",
            &t!("settings.proxy_test"),
            controls::Emphasis::Normal,
            controls::face(ROW_BUTTON, 10., 12.),
            Some(IconName::Zap),
            cx,
        ))
        .child(div().mt(px(15.2)).child(controls::line(
            &t!("settings.proxy_footnote"),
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
        .h(px(FIELD))
        .pl(px(13.))
        .pr(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(colors.field_border)
        .bg(colors.field_fill)
        .flex()
        .items_center()
        .child(
            Input::new(input)
                .appearance(false)
                .p_0()
                .text_size(px(11.5))
                .line_height(px(FIELD)),
        )
}

/// What the system lets the application do, and the ways to look after it.
fn permissions(cx: &mut Context<Settings>) -> Div {
    let colors = settings_colors(cx);
    let status = div()
        .w_full()
        .py(px(7.))
        .flex()
        .items_center()
        .justify_between()
        .child(controls::status(
            colors.ok,
            &t!("settings.permissions_ready"),
            cx,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(controls::button(
                    "settings-permissions-check",
                    &t!("settings.permissions_check"),
                    controls::Emphasis::Normal,
                    controls::face(SMALL_BUTTON, 10., 12.),
                    None,
                    cx,
                ))
                .child(controls::button(
                    "settings-permissions-details",
                    &t!("settings.permissions_details"),
                    controls::Emphasis::Quiet,
                    controls::face(SMALL_BUTTON, 10., 12.),
                    None,
                    cx,
                )),
        );
    let buttons = div().flex().gap(px(8.)).children([
        controls::button(
            "settings-diagnostics",
            &t!("settings.diagnostics", count = DIAGNOSTIC_REPORTS),
            controls::Emphasis::Normal,
            controls::face(CARD_BUTTON, 10., 12.),
            Some(IconName::FileText),
            cx,
        ),
        controls::button(
            "settings-data-dir",
            &t!("settings.open_data_dir"),
            controls::Emphasis::Normal,
            controls::face(CARD_BUTTON, 10., 12.),
            Some(IconName::FolderOpen),
            cx,
        ),
        controls::button(
            "settings-onboarding",
            &t!("settings.restart_onboarding"),
            controls::Emphasis::Normal,
            controls::face(CARD_BUTTON, 10., 12.),
            Some(IconName::Sparkles),
            cx,
        ),
    ]);
    let options = div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .child(status)
        .child(controls::rule(cx).mt(px(5.4)))
        .child(div().h(px(13.3)))
        .child(buttons)
        .child(
            div()
                .mt(px(15.5))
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
