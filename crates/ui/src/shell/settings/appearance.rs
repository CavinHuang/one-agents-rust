//! The Appearance tab: the themes, the scenes of the backdrop, and the
//! terminal's font with the size of the interface.
use crate::shell::widgets::ui;
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    App, Context, Div, FontWeight, Hsla, ParentElement, Stateful, Styled, TestSupportExt as _, div,
    prelude::*, px, white,
};
use rust_i18n::t;

use super::{SECTION_GAP, Settings, controls, local};
use crate::{
    shell::{
        backdrop::Preset,
        prefs::{FIRST_LIGHT, FONTS, Scale, THEMES, apply_theme},
        widgets::{icon, label},
    },
    theme::settings_colors,
};

/// A card of a theme, and the room between two.
const THEME_CARD: f32 = 138.;
const THEME_HEIGHT: f32 = 84.;
const THEME_GAP: f32 = 10.;
/// The little picture of the theme on its card, and the room around it.
const PICTURE: f32 = 122.;
const PICTURE_HEIGHT: f32 = 43.;

/// A card of a scene: two side by side, with the room between two, across
/// and down.
const TILE: f32 = 172.;
const TILE_HEIGHT: f32 = 72.8;
const TILE_ACROSS: f32 = 9.;
const TILE_DOWN: f32 = 8.5;
/// Where the icon, the name and the description stand in a card, from its
/// top left corner, and the room between them. On the card that is chosen
/// the icon stands a little lower and the name a little lower still.
const TILE_TOP: f32 = 12.4;
const TILE_SIDE: f32 = 14.7;
const TILE_ICON: f32 = 11.;
const TILE_OVER_NAME: f32 = 1.5;
const TILE_NAME: f32 = 21.3;
const TILE_NAME_LINE: f32 = 20.;
const TILE_TEXT: f32 = 11.9;
const TILE_UNDER_NAME: f32 = 6.7;
/// What the chosen card adds above its icon and over its name, and the mark
/// that says it is chosen.
const CHOSEN_TOP: f32 = 1.4;
const CHOSEN_OVER_NAME: f32 = 2.9;
const ON_TOP: f32 = 12.;
const ON_END: f32 = 12.3;
/// The chip for no scene at all.
const PLAIN: f32 = 27.2;
/// The switch that keeps the frame still: the room from the cards above it
/// to the rule over it, and around its lines.
const OVER_STILL: f32 = 11.6;
const STILL_TOP: f32 = 15.5;
const STILL_UNDER: f32 = 17.8;
/// The scenes of the backdrop, in the order the cards show them.
const SCENES: [Preset; 4] = [
    Preset::Rainy,
    Preset::Fireflies,
    Preset::Starfall,
    Preset::Bokeh,
];

/// How small and how large the terminal's font can be made.
const SMALLEST_FONT: u8 = 10;
const LARGEST_FONT: u8 = 28;
/// The width of the field the font is named in, and the room to the stepper.
const FONT_FIELD: f32 = 315.;
const FONT_GAP: f32 = 8.;

/// The steps of the interface's size touch each other, as the segments of
/// one control.
const SCALE_GAP: f32 = 0.;

/// The tab's sections, one under another.
pub(super) fn render(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .gap(ui(SECTION_GAP))
        .child(themes(settings, cx))
        .child(controls::lower(scenes(settings, cx)))
        .child(controls::lower(previews(settings, cx)))
        .child(controls::lower(font(settings, cx)))
}

/// The themes, each on a card with a little picture of it and its name. The
/// chosen one has the brighter frame and a check mark.
fn themes(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let light = prefs.theme >= FIRST_LIGHT;
    let modes = super::theme_modes();
    let selector = div()
        .flex()
        .gap(ui(5.))
        .children(modes.into_iter().enumerate().map(|(i, (mode, name))| {
            let selected = prefs.theme_mode == mode;
            let chip = controls::choice(
                controls::numbered("settings-mode", i),
                name,
                selected,
                27.,
                10.,
                12.,
                cx,
            );
            controls::action(
                controls::segment_border(chip, selected, cx),
                cx.listener(move |s, _, w, c| {
                    use gpui_kit::WindowAppearance::{Light, VibrantLight};
                    s.update(
                        |p| {
                            p.select_theme_mode(
                                mode,
                                matches!(w.appearance(), Light | VibrantLight),
                            )
                        },
                        c,
                    );
                }),
            )
        }));
    let cards = div().flex().flex_wrap().gap(ui(THEME_GAP)).children(
        THEMES
            .iter()
            .enumerate()
            .filter(|(index, _)| (*index >= FIRST_LIGHT) == light)
            .map(|(index, name)| theme_card(index, name.0, index == prefs.theme, cx)),
    );
    controls::section(
        controls::Form {
            head: controls::Head::WithControl,
            width: None,
            after: 11.,
            bottom: controls::UNDER,
        },
        controls::title_label(&t!("ui.themes"), cx).into_any_element(),
        Some(selector.into_any_element()),
        cards.into_any_element(),
        cx,
    )
}

fn theme_card(
    index: usize,
    name: &str,
    chosen: bool,
    cx: &mut Context<Settings>,
) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    div()
        .id(controls::numbered("settings-theme", index))
        .test_support()
        .aria_label(name.to_string())
        .w(px(THEME_CARD))
        .h(ui(THEME_HEIGHT))
        .flex_shrink_0()
        .pt(ui(4.))
        .px(ui(7.))
        .pb(ui(7.))
        .rounded(ui(9.))
        .border_1()
        .border_color(if chosen {
            colors.selected_border
        } else {
            colors.card
        })
        .bg(gpui_kit::rgb(THEMES[index].1))
        .flex()
        .flex_col()
        .items_center()
        .child(picture(index, cx))
        .child(div().h(ui(8.)))
        .child(
            div()
                .w_full()
                .h(ui(20.))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    label(name, 12., FontWeight::MEDIUM, colors.label)
                        .min_w_0()
                        .truncate(),
                )
                .when(chosen, |row| {
                    row.child(icon(IconName::Check, 12., colors.muted))
                }),
        )
        .cursor_pointer()
        .on_hover(cx.listener(move |this, over: &bool, _, cx| {
            apply_theme(if *over { index } else { this.prefs.theme }, cx)
        }))
        .on_click(cx.listener(move |this, _, _, cx| this.update(|prefs| prefs.theme = index, cx)))
}

/// A little picture of the theme: a window in miniature, with its title bar,
/// its sidebar of sessions and the lines of the session it shows, in the
/// theme's colors.
fn picture(index: usize, cx: &App) -> Div {
    let theme = cx.theme();
    let sample = gpui_kit::Hsla::from(gpui_kit::rgb(THEMES[index].2));
    let bar = |width: f32, height: f32, color: Hsla, radius: f32| {
        div()
            .w(px(width))
            .h(px(height))
            .rounded(px(radius))
            .bg(color)
    };
    let dot = |color: Hsla| bar(3., 3., color, 1.5);
    // A session in the sidebar: the color of its agent, and its name.
    let session = |agent: Hsla, name: Hsla| {
        div()
            .flex()
            .items_center()
            .gap(ui(3.))
            .child(dot(agent))
            .child(bar(14., 2., name, 1.))
    };
    div()
        .w(px(PICTURE))
        .h(ui(PICTURE_HEIGHT))
        .flex_shrink_0()
        .rounded(ui(3.))
        .border_1()
        .border_color(white().opacity(0.06))
        .bg(gpui_kit::rgb(if index >= FIRST_LIGHT {
            THEMES[index].1 - 0x040404
        } else {
            THEMES[index].1 + 0x040404
        }))
        .flex()
        .flex_col()
        .child(
            div()
                .h(ui(7.))
                .w_full()
                .flex_shrink_0()
                .border_b_1()
                .border_color(white().opacity(0.05))
                .flex()
                .items_center()
                .justify_center()
                .child(bar(14., 2.5, theme.muted_foreground.opacity(0.4), 1.25)),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .p(ui(4.))
                .flex()
                .gap(ui(5.))
                .child(
                    div()
                        .w(px(25.))
                        .flex_shrink_0()
                        .p(ui(3.))
                        .rounded(ui(2.))
                        .bg(white().opacity(0.03))
                        .flex()
                        .flex_col()
                        .gap(ui(4.))
                        .child(session(theme.accent, theme.foreground.opacity(0.75)))
                        .child(session(theme.success, theme.muted_foreground.opacity(0.6)))
                        .child(session(theme.link, theme.muted_foreground.opacity(0.6))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(ui(4.5))
                        .child(
                            div()
                                .flex()
                                .gap(ui(3.))
                                .child(bar(13., 4., theme.success, 2.))
                                .child(bar(19., 4., theme.link, 2.)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(ui(3.))
                                .child(dot(sample))
                                .child(bar(28., 2.5, theme.muted_foreground.opacity(0.7), 1.25)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(ui(3.))
                                .child(dot(theme.link))
                                .child(bar(20., 2.5, theme.muted_foreground.opacity(0.5), 1.25)),
                        ),
                ),
        )
}

/// The scenes: four cards, the chosen one with a badge that says so, and a
/// chip for no scene at all. Under them a switch that keeps the frame still.
fn scenes(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let colors = settings_colors(cx);
    let width = TILE * 2. + TILE_ACROSS + (controls::PAD + 1.) * 2.;
    let plain = controls::action(
        controls::choice(
            controls::numbered("settings-scene", Preset::Off as usize),
            &t!("settings.scene_plain"),
            prefs.scene == Preset::Off,
            PLAIN,
            11.,
            12.,
            cx,
        ),
        cx.listener(|this, _, _, cx| this.choose_scene(Preset::Off, cx)),
    );
    let tiles = div()
        .flex()
        .flex_wrap()
        .gap_x(px(TILE_ACROSS))
        .gap_y(px(TILE_DOWN))
        .children(
            SCENES
                .iter()
                .map(|preset| scene_tile(*preset, *preset == prefs.scene, cx)),
        );
    let still = div()
        .w_full()
        .mt(ui(OVER_STILL))
        .child(controls::rule(cx))
        .child(
            div()
                .pt(ui(STILL_TOP))
                .pb(ui(STILL_UNDER))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(ui(8.9))
                        .child(controls::line(
                            &t!("settings.still_title"),
                            13.,
                            FontWeight::SEMIBOLD,
                            colors.text,
                        ))
                        .child(controls::line(
                            &t!("settings.still_sub"),
                            12.,
                            FontWeight::NORMAL,
                            colors.faint,
                        )),
                )
                .child(controls::action(
                    controls::switch_on(
                        "settings-still",
                        &t!("settings.still_title"),
                        prefs.still,
                        true,
                        cx,
                    ),
                    cx.listener(|this, _, _, cx| {
                        this.update(|prefs| prefs.still = !prefs.still, cx)
                    }),
                )),
        );
    controls::section(
        controls::Form {
            head: controls::Head::WithControl,
            width: Some(width),
            after: 12.,
            bottom: 0.,
        },
        // The name of the section stands a little lower than the chip beside
        // it.
        div()
            .mt(ui(1.4))
            .child(controls::title_label(&t!("settings.scenes"), cx))
            .into_any_element(),
        Some(plain.into_any_element()),
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(tiles)
            .child(still)
            .into_any_element(),
        cx,
    )
}

/// The icon that stands for a scene on its card, and wherever else it is named.
pub(super) fn scene_icon(preset: Preset) -> IconName {
    match preset {
        Preset::Off => IconName::Square,
        Preset::Rainy => IconName::CloudRain,
        Preset::Fireflies => IconName::Sparkles,
        Preset::Starfall => IconName::Star,
        Preset::Bokeh => IconName::Aperture,
    }
}

/// What a scene shows, in a few words under its name.
fn blurb(preset: Preset) -> String {
    match preset {
        Preset::Off => t!("scene.off_sub"),
        Preset::Rainy => t!("scene.rainy_sub"),
        Preset::Fireflies => t!("scene.fireflies_sub"),
        Preset::Starfall => t!("scene.starfall_sub"),
        Preset::Bokeh => t!("scene.bokeh_sub"),
    }
    .to_string()
}

fn scene_tile(
    preset: Preset,
    chosen: bool,
    cx: &mut Context<Settings>,
) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    let [from, to, ink] = colors.scenes.get(preset, colors.fill);
    let name = preset.title();
    // The chosen card holds its icon and its name a little lower.
    let over_icon = TILE_OVER_NAME + if chosen { CHOSEN_OVER_NAME } else { 0. };
    div()
        .id(controls::numbered("settings-scene", preset as usize))
        .test_support()
        .aria_label(name.clone())
        .w(px(TILE))
        .h(ui(TILE_HEIGHT))
        .flex_shrink_0()
        .relative()
        .rounded(ui(10.))
        .border_1()
        .border_color(if chosen {
            colors.selected_border
        } else {
            colors.tile
        })
        .bg(controls::across(from, to))
        .pt(px(TILE_TOP + if chosen { CHOSEN_TOP } else { 0. }))
        .flex()
        .flex_col()
        .child(
            div()
                .h(ui(TILE_ICON))
                .pl(ui(TILE_SIDE))
                .flex()
                .items_center()
                .child(icon(scene_icon(preset), TILE_ICON, ink)),
        )
        .child(div().h(px(over_icon)))
        .child(
            div()
                .pl(ui(TILE_NAME))
                .h(ui(TILE_NAME_LINE))
                .flex()
                .items_center()
                .child(label(&name, 12.5, FontWeight::SEMIBOLD, colors.text)),
        )
        .child(div().h(ui(TILE_UNDER_NAME)))
        .child(
            div()
                .pl(ui(TILE_TEXT))
                .pr(ui(6.))
                .flex()
                .items_center()
                .child(controls::line(
                    &blurb(preset),
                    10.,
                    FontWeight::NORMAL,
                    colors.label,
                )),
        )
        .when(chosen, |tile| {
            tile.child(
                div()
                    .absolute()
                    .top(px(ON_TOP))
                    .right(px(ON_END))
                    .h(ui(17.))
                    .px(ui(6.))
                    .rounded(ui(5.))
                    .bg(colors.accent.opacity(0.3))
                    .flex()
                    .items_center()
                    .child(controls::line(
                        &t!("settings.scene_on"),
                        9.5,
                        FontWeight::MEDIUM,
                        colors.accent_text,
                    )),
            )
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.choose_scene(preset, cx)))
}

/// Explicit previews: no background renderer, OS display or real terminal
/// is needed to exercise the setting, reset it, and see the sample update.
fn previews(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let p = settings.prefs().preview;
    let colors = settings_colors(cx);
    let level = |id: &'static str, name: &str, current: u8, set: fn(&mut super::Preview, u8)| {
        let steps = div().flex().gap(ui(4.)).children((0..=4u8).map(|n| {
            let active = n == current;
            let chip = controls::choice(
                controls::numbered(id, n as usize),
                &format!("{}%", n * 25),
                active,
                25.,
                8.,
                11.,
                cx,
            );
            controls::action(
                controls::segment_border(chip, active, cx),
                cx.listener(move |s, _, _, c| {
                    s.update(|prefs| set(&mut prefs.preview, n), c);
                }),
            )
        }));
        div()
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .py(ui(9.))
            .child(controls::line(name, 12.5, FontWeight::MEDIUM, colors.text))
            .child(steps)
    };
    let toggle = |id: &'static str, name: &str, active: bool, flip: fn(&mut super::Preview)| {
        let switch = controls::switch_on(id, name, active, false, cx);
        div()
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .py(ui(11.))
            .child(controls::line(name, 12.5, FontWeight::MEDIUM, colors.text))
            .when(id == "settings-ansi", |r| {
                r.child(
                    div().flex().gap(ui(6.)).children(
                        [
                            colors.ok.text,
                            colors.accent_text,
                            colors.info.text,
                            colors.muted,
                        ]
                        .map(|tone| {
                            div().size(ui(12.)).rounded(ui(3.)).bg(if active {
                                tone
                            } else {
                                colors.faint
                            })
                        }),
                    ),
                )
            })
            .child(controls::action(
                switch,
                cx.listener(move |s, _, _, c| s.update(|prefs| flip(&mut prefs.preview), c)),
            ))
    };
    let body = div()
        .flex()
        .flex_col()
        .w_full()
        .when(settings.prefs().scene == Preset::Rainy, |v| {
            v.child(level(
                "settings-rain",
                local(["雨量", "Rain", "雨量", "雨量", "강우량", "Lluvia"]),
                p.rain,
                |s, n| s.rain = n,
            ))
            .child(controls::rule(cx))
            .child(level(
                "settings-lightning",
                local([
                    "闪电强度",
                    "Lightning",
                    "閃電強度",
                    "稲妻",
                    "번개",
                    "Relámpagos",
                ]),
                p.lightning,
                |s, n| s.lightning = n,
            ))
            .child(controls::rule(cx))
        })
        .child(toggle(
            "settings-ansi",
            local([
                "ANSI 颜色",
                "ANSI colors",
                "ANSI 色彩",
                "ANSI カラー",
                "ANSI 색상",
                "Colores ANSI",
            ]),
            p.ansi,
            |s| s.ansi = !s.ansi,
        ))
        .child(controls::rule(cx))
        .child(toggle(
            "settings-per-screen",
            local([
                "按屏幕设置外观",
                "Per-display appearance",
                "依螢幕設定外觀",
                "画面別の外観",
                "화면별 모양",
                "Apariencia por monitor",
            ]),
            p.per_screen,
            |s| s.per_screen = !s.per_screen,
        ));
    controls::section(
        controls::Form {
            head: controls::Head::Line,
            width: None,
            after: 3.,
            bottom: 6.,
        },
        controls::title_label(&t!("settings.tab.appearance"), cx).into_any_element(),
        Some(
            controls::line(&t!("ui.preview"), 11., FontWeight::MEDIUM, colors.muted)
                .into_any_element(),
        ),
        body.into_any_element(),
        cx,
    )
}

/// The terminal's font and its size, and the steps the interface can be
/// drawn at. The font is the default one; the terminal is not there yet to
/// show either, so the choices are kept for it.
fn font(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let colors = settings_colors(cx);
    let size = t!("settings.font_size", size = prefs.font_size).to_string();
    let scale = div()
        .w_full()
        .mt(ui(15.))
        .child(controls::rule(cx))
        .child(
            div()
                .pt(ui(17.))
                .h(ui(30.))
                .flex()
                .items_start()
                .justify_between()
                .child(controls::line(
                    &t!("settings.scale"),
                    13.,
                    FontWeight::SEMIBOLD,
                    colors.text,
                ))
                .child(controls::line(
                    &format!("{}%", (prefs.scale.factor() * 100.).round() as u32),
                    11.,
                    FontWeight::SEMIBOLD,
                    colors.accent_text,
                )),
        )
        .child(
            div()
                .mt(ui(11.4))
                .w_full()
                .flex()
                .gap(ui(SCALE_GAP))
                .children(
                    Scale::ALL
                        .iter()
                        .enumerate()
                        .map(|(index, step)| scale_step(index, *step, prefs.scale, cx)),
                ),
        );
    // The card is as wide as its font row: the field, the stepper and the
    // padding on either side.
    let width = (controls::PAD + 1.) * 2. + FONT_FIELD + FONT_GAP + controls::STEPPER;
    controls::section(
        controls::Form {
            head: controls::Head::Line,
            width: Some(width),
            after: 12.4,
            bottom: 3.3,
        },
        controls::title_label(&t!("settings.font_and_scale"), cx).into_any_element(),
        None,
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .relative()
                            .w(px(FONT_FIELD))
                            .child(
                                controls::select(
                                    "settings-font",
                                    FONTS[prefs.font],
                                    FONT_FIELD,
                                    cx,
                                )
                                .cursor_pointer()
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.font_open = !this.font_open;
                                        cx.notify()
                                    },
                                )),
                            )
                            .when(settings.font_open, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .bottom_full()
                                        .mb(ui(5.))
                                        .shadow_lg()
                                        .w(px(FONT_FIELD))
                                        .p(ui(4.))
                                        .rounded(ui(8.))
                                        .border_1()
                                        .border_color(colors.card)
                                        .bg(colors.field_fill)
                                        .children(FONTS.iter().enumerate().map(|(i, font)| {
                                            div()
                                                .id(controls::numbered("font-option", i))
                                                .test_support()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .h(ui(26.))
                                                .px(ui(8.))
                                                .rounded(ui(5.))
                                                .cursor_pointer()
                                                .hover(|v| v.bg(colors.selected_fill))
                                                .font_family(*font)
                                                .text_size(ui(12.))
                                                .child(*font)
                                                .when(i == prefs.font, |v| v.child("✓"))
                                                .on_click(cx.listener(move |this, _, _, c| {
                                                    this.font_open = false;
                                                    this.update(|prefs| prefs.font = i, c)
                                                }))
                                        })),
                                )
                            }),
                    )
                    .child(controls::stepper(
                        "settings-font-size",
                        &size,
                        cx.listener(|this, _, _, cx| {
                            this.update(
                                |prefs| {
                                    prefs.font_size =
                                        prefs.font_size.saturating_sub(1).max(SMALLEST_FONT)
                                },
                                cx,
                            )
                        }),
                        cx.listener(|this, _, _, cx| {
                            this.update(
                                |prefs| {
                                    prefs.font_size =
                                        prefs.font_size.saturating_add(1).min(LARGEST_FONT)
                                },
                                cx,
                            )
                        }),
                        cx,
                    )),
            )
            .child(scale)
            .into_any_element(),
        cx,
    )
}

/// One scale choice.
fn scale_step(
    index: usize,
    step: Scale,
    current: Scale,
    cx: &Context<Settings>,
) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    let chosen = step == current;
    let name = step.name();
    div()
        .id(controls::numbered("settings-scale", index))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.update(|prefs| prefs.scale = step, cx)))
        .test_support()
        .aria_label(name.clone())
        .flex_1()
        .min_w_0()
        .h(px(controls::FIELD_HEIGHT))
        .rounded(ui(8.))
        .border_1()
        .border_color(if chosen {
            colors.segment_border
        } else {
            colors.choice_border
        })
        .when(chosen, |step| step.bg(colors.selected_fill))
        .flex()
        .items_center()
        .justify_center()
        .child(label(
            &name,
            12.,
            if chosen {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            },
            if chosen { colors.text } else { colors.label },
        ))
}
