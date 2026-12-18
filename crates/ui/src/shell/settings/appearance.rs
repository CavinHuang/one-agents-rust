//! The Appearance tab: the themes, the scenes of the backdrop, and the
//! terminal's font with the size of the interface.
use crate::shell::widgets::ui;
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    App, Context, Div, FontWeight, Hsla, ParentElement, Stateful, Styled, TestSupportExt as _,
    Window, div, prelude::*, px, white,
};
use rust_i18n::t;

use super::{SECTION_GAP, Settings, controls, local};
use crate::{
    shell::{
        backdrop::Preset,
        prefs::{DARK_PREVIEW_THEME, FIRST_LIGHT, FONTS, PAPER_THEME, Scale, THEMES, apply_theme},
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

/// Height of a scene card; two cards sit side by side.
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
pub(super) fn render(settings: &Settings, window: &Window, cx: &mut Context<Settings>) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .gap(ui(SECTION_GAP))
        .child(display_scope(settings, window, cx))
        .child(themes(settings, cx))
        .child(controls::lower(scenes(settings, cx)))
        .child(controls::lower(previews(settings, cx)))
        .child(controls::lower(font(settings, cx)))
}

fn display_scope(settings: &Settings, window: &Window, cx: &mut Context<Settings>) -> Div {
    use crate::shell::screens;
    let displays = screens::catalog(window, cx);
    let default_name = local([
        "当前屏幕",
        "Current display",
        "目前螢幕",
        "現在の画面",
        "현재 화면",
        "Pantalla actual",
    ]);
    let actual = displays.iter().find(|d| d.current);
    let selected = settings
        .preview_display
        .and_then(|id| displays.iter().find(|d| d.id == id))
        .or(actual)
        .or_else(|| displays.first());
    let screen = selected.map(|d| d.id);
    let expanded = settings.prefs.preview.per_screen;
    let colors = settings_colors(cx);
    let title = local([
        "按屏幕预览外观",
        "Appearance preview by display",
        "依螢幕預覽外觀",
        "画面別の外観プレビュー",
        "디스플레이별 모양 미리 보기",
        "Vista previa por pantalla",
    ]);
    let hint = local([
        "每块屏幕分别预览，不切换工作台主题，也不修改系统设置。",
        "Each display has its own sample. It does not change the workspace theme or system settings.",
        "每個螢幕獨立預覽，不切換工作台主題，也不修改系統設定。",
        "画面ごとにプレビューします。作業領域やシステム設定は変更しません。",
        "화면별로 미리 봅니다. 작업 공간 테마 또는 시스템 설정은 바뀌지 않습니다.",
        "Cada pantalla tiene su muestra. No cambia el tema de trabajo ni los ajustes del sistema.",
    ]);
    let names = || div().flex().gap(ui(5.)).flex_wrap().min_w_0();
    let item = |key, text: &str, chosen| {
        controls::segment_border(
            controls::choice(key, text, chosen, 26., 8., 11., cx),
            chosen,
            cx,
        )
    };
    let header = div().w_full().flex().items_center().child(controls::action(
        controls::button(
            "settings-per-screen",
            actual.map_or(default_name, |d| d.name.as_str()),
            controls::Emphasis::Normal,
            controls::face(26., 9., 11.),
            Some(IconName::Monitor),
            cx,
        )
        .aria_label(title),
        cx.listener(|s, _, _, c| s.update(|p| p.preview.per_screen = !p.preview.per_screen, c)),
    ));
    let look = screens::look(screen, settings.prefs, cx);
    let palette = |index: usize| {
        let tag = controls::numbered("settings-display-theme", index);
        controls::action(
            item(tag, THEMES[index].0, look.theme == index),
            cx.listener(move |s, _, _, c| {
                if screen.is_none_or(|id| c.find_display(id).is_some()) {
                    let previous = screens::look(screen, s.prefs, c);
                    screens::set_look(
                        screen,
                        screens::Look {
                            theme: index,
                            ..previous
                        },
                        c,
                    );
                }
                c.notify();
            }),
        )
    };
    let selected_theme = THEMES[look.theme];
    let sample = div()
        .id("settings-display-sample")
        .test_support()
        .aria_label(format!(
            "{} · {:.0}%",
            selected_theme.0,
            look.scale.factor() * 100.
        ))
        .flex()
        .items_center()
        .gap(ui(9.))
        .child(picture(look.theme, cx))
        .child(controls::line(
            selected_theme.0,
            12.,
            FontWeight::MEDIUM,
            colors.text,
        ))
        .child(controls::line(
            &format!("{:.0}%", look.scale.factor() * 100.),
            11.,
            FontWeight::NORMAL,
            colors.muted,
        ));
    div()
        .w_full()
        .px(ui(9.))
        .py(ui(4.))
        .rounded(ui(6.))
        .border_1()
        .border_color(colors.choice_border)
        .bg(colors.outline_fill)
        .flex()
        .flex_col()
        .gap(ui(6.))
        .child(header)
        .when(expanded, |body| {
            body.child(controls::line(
                title,
                12.,
                FontWeight::SEMIBOLD,
                colors.text,
            ))
            .child(controls::line(hint, 11., FontWeight::NORMAL, colors.muted))
            .child(names().children(displays.iter().enumerate().map(|(i, d)| {
                let id = d.id;
                controls::action(
                    item(
                        controls::numbered("settings-display", i),
                        &d.name,
                        screen == Some(id),
                    ),
                    cx.listener(move |s, _, _, c| {
                        s.preview_display = c.find_display(id).map(|d| d.id());
                        c.notify();
                    }),
                )
            })))
            .child(
                names()
                    .child(palette(DARK_PREVIEW_THEME))
                    .child(palette(PAPER_THEME)),
            )
            .child(
                names().children(Scale::ALL.into_iter().enumerate().map(|(i, scale)| {
                    controls::action(
                        item(
                            controls::numbered("settings-display-scale", i),
                            &format!("{:.0}%", scale.factor() * 100.),
                            look.scale == scale,
                        ),
                        cx.listener(move |s, _, _, c| {
                            if screen.is_none_or(|id| c.find_display(id).is_some()) {
                                let previous = screens::look(screen, s.prefs, c);
                                screens::set_look(screen, screens::Look { scale, ..previous }, c);
                            }
                            c.notify();
                        }),
                    )
                })),
            )
            .child(sample)
        })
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
        controls::title_label(
            if light {
                local([
                    "浅色主题",
                    "Light themes",
                    "淺色主題",
                    "ライトテーマ",
                    "라이트 테마",
                    "Temas claros",
                ])
            } else {
                crate::shell::workbench::tr("settings.themes")
            },
            cx,
        )
        .into_any_element(),
        Some(selector.into_any_element()),
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(ui(9.))
            .child(controls::line(
                local([
                    "随系统切换时会保留上次选定的深色和浅色主题。",
                    "System mode remembers the last light and dark themes.",
                    "隨系統切換時會保留上次選定的深色和淺色主題。",
                    "システムに従うモードは各配色を記憶します。",
                    "시스템 모드는 직전 밝은 테마와 어두운 테마를 기억합니다.",
                    "El modo del sistema recuerda cada tema claro y oscuro.",
                ]),
                11.,
                FontWeight::NORMAL,
                settings_colors(cx).muted,
            ))
            .child(cards)
            .child(controls::rule(cx))
            .child(terminal_colors(settings, cx))
            .into_any_element(),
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
        .w_full()
        .flex()
        .flex_col()
        .gap(px(TILE_DOWN))
        .children(SCENES.chunks(2).map(|pair| {
            div().w_full().flex().gap(px(TILE_ACROSS)).children(
                pair.iter()
                    .map(|preset| scene_tile(*preset, *preset == prefs.scene, cx)),
            )
        }));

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
            width: None,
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
        .min_w_0()
        .flex_1()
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

fn terminal_colors(settings: &Settings, cx: &Context<Settings>) -> Div {
    let prefs = settings.prefs().preview;
    let heading = local([
        "终端可读性",
        "Terminal readability",
        "終端可讀性",
        "端末の読みやすさ",
        "터미널 가독성",
        "Legibilidad del terminal",
    ]);
    let contrast = local([
        "自动修整终端文字对比度",
        "Adjust terminal text contrast",
        "自動調整終端文字對比",
        "端末のコントラストを調整",
        "터미널 글자 대비 조정",
        "Ajustar el contraste del terminal",
    ]);
    let ansi = local([
        "将终端颜色限制到主题色板",
        "Use theme colors in the terminal",
        "讓終端使用主題色板",
        "端末にテーマ色を使う",
        "터미널에 테마 색상 적용",
        "Usar los colores del tema",
    ]);
    let pick = |id, title: &str, blurb: &str, active, flip: fn(&mut super::Preview)| {
        controls::row(
            title,
            blurb,
            controls::action(
                controls::switch_on(id, title, active, false, cx),
                cx.listener(move |s, _, _, c| s.update(|p| flip(&mut p.preview), c)),
            )
            .into_any_element(),
            cx,
        )
        .py(ui(7.))
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(controls::title_label(heading, cx))
        .child(pick(
            "settings-terminal-contrast",
            contrast,
            local([
                "根据背景提高示例终端文字对比度。",
                "Improve contrast against the preview backdrop.",
                "依背景提高示例文字對比。",
                "背景に合わせて端末の文字の差を強めます。",
                "배경에 맞춰 미리 보기 글자의 대비를 높입니다.",
                "Mejorar el contraste con el fondo de vista previa.",
            ]),
            prefs.terminal_contrast,
            |p| p.terminal_contrast = !p.terminal_contrast,
        ))
        .child(pick(
            "settings-ansi",
            ansi,
            local([
                "使用选定主题的提示符和状态颜色。",
                "Use the active theme's prompt and status colors.",
                "使用主題的提示符和狀態色。",
                "テーマのプロンプトと状態色を使います。",
                "선택한 테마의 프롬프트 및 상태 색상을 사용합니다.",
                "Mostrar indicadores y estados con la paleta actual.",
            ]),
            prefs.ansi,
            |p| p.ansi = !p.ansi,
        ))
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
    let body =
        div()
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
            });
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
