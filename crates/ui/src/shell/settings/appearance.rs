//! The Appearance tab: the themes, the scenes of the backdrop, and the
//! terminal's font with the size of the interface.
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    App, Context, Div, FontWeight, Hsla, ParentElement, Stateful, Styled, TestSupportExt as _, div,
    prelude::*, px, white,
};
use rust_i18n::t;

use super::{SECTION_GAP, Settings, controls};
use crate::{
    shell::{
        backdrop::Preset,
        prefs::Scale,
        widgets::{icon, label},
    },
    theme::settings_colors,
};

/// The dark themes there are, by name.
const THEMES: &[&str] = &[crate::theme::DARK_THEME_NAME];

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
        .gap(px(SECTION_GAP))
        .child(themes(settings, cx))
        .child(controls::lower(scenes(settings, cx)))
        .child(controls::lower(font(settings, cx)))
}

/// The themes, each on a card with a little picture of it and its name. The
/// chosen one has the brighter frame and a check mark.
fn themes(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let cards = div().flex().flex_wrap().gap(px(THEME_GAP)).children(
        THEMES
            .iter()
            .enumerate()
            .map(|(index, name)| theme_card(index, name, index == settings.prefs().theme, cx)),
    );
    controls::section(
        controls::Form {
            head: controls::Head::Line,
            width: None,
            after: 11.,
            bottom: controls::UNDER,
        },
        controls::title_label(&t!("settings.themes"), cx).into_any_element(),
        None,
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
        .h(px(THEME_HEIGHT))
        .flex_shrink_0()
        .pt(px(4.))
        .px(px(7.))
        .pb(px(7.))
        .rounded(px(9.))
        .border_1()
        .border_color(if chosen {
            colors.selected_border
        } else {
            colors.card
        })
        .bg(colors.theme_card)
        .flex()
        .flex_col()
        .items_center()
        .child(picture(cx))
        .child(div().h(px(8.)))
        .child(
            div()
                .w_full()
                .h(px(20.))
                .flex()
                .items_center()
                .justify_between()
                .child(label(name, 12., FontWeight::MEDIUM, colors.label))
                .when(chosen, |row| {
                    row.child(icon(IconName::Check, 12., colors.muted))
                }),
        )
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.update(|prefs| prefs.theme = index, cx)))
}

/// A little picture of the theme: a window in miniature, with its title bar,
/// its sidebar of sessions and the lines of the session it shows, in the
/// theme's colors.
fn picture(cx: &App) -> Div {
    let theme = cx.theme();
    let colors = settings_colors(cx);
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
            .gap(px(3.))
            .child(dot(agent))
            .child(bar(14., 2., name, 1.))
    };
    div()
        .w(px(PICTURE))
        .h(px(PICTURE_HEIGHT))
        .flex_shrink_0()
        .rounded(px(3.))
        .border_1()
        .border_color(white().opacity(0.06))
        .bg(colors.preview)
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(7.))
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
                .p(px(4.))
                .flex()
                .gap(px(5.))
                .child(
                    div()
                        .w(px(25.))
                        .flex_shrink_0()
                        .p(px(3.))
                        .rounded(px(2.))
                        .bg(white().opacity(0.03))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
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
                        .gap(px(4.5))
                        .child(
                            div()
                                .flex()
                                .gap(px(3.))
                                .child(bar(13., 4., theme.success, 2.))
                                .child(bar(19., 4., theme.link, 2.)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(3.))
                                .child(dot(theme.accent))
                                .child(bar(28., 2.5, theme.muted_foreground.opacity(0.7), 1.25)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(3.))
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
        .mt(px(OVER_STILL))
        .child(controls::rule(cx))
        .child(
            div()
                .pt(px(STILL_TOP))
                .pb(px(STILL_UNDER))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.9))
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
            .mt(px(1.4))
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
        .h(px(TILE_HEIGHT))
        .flex_shrink_0()
        .relative()
        .rounded(px(10.))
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
                .h(px(TILE_ICON))
                .pl(px(TILE_SIDE))
                .flex()
                .items_center()
                .child(icon(scene_icon(preset), TILE_ICON, ink)),
        )
        .child(div().h(px(over_icon)))
        .child(
            div()
                .pl(px(TILE_NAME))
                .h(px(TILE_NAME_LINE))
                .flex()
                .items_center()
                .child(label(&name, 12.5, FontWeight::SEMIBOLD, colors.text)),
        )
        .child(div().h(px(TILE_UNDER_NAME)))
        .child(
            div()
                .pl(px(TILE_TEXT))
                .pr(px(6.))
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
                    .h(px(17.))
                    .px(px(6.))
                    .rounded(px(5.))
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

/// The terminal's font and its size, and the steps the interface can be
/// drawn at. The font is the default one; the terminal is not there yet to
/// show either, so the choices are kept for it.
fn font(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let prefs = settings.prefs();
    let colors = settings_colors(cx);
    let size = t!("settings.font_size", size = prefs.font_size).to_string();
    let scale = div()
        .w_full()
        .mt(px(15.))
        .child(controls::rule(cx))
        .child(
            div()
                .pt(px(17.))
                .h(px(30.))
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
                    "100%",
                    11.,
                    FontWeight::SEMIBOLD,
                    colors.accent_text,
                )),
        )
        .child(
            div()
                .mt(px(11.4))
                .w_full()
                .flex()
                .gap(px(SCALE_GAP))
                .children(
                    Scale::ALL
                        .iter()
                        .enumerate()
                        .map(|(index, step)| scale_step(index, *step, cx)),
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
                    .child(controls::select(
                        "settings-font",
                        &t!("settings.font_default"),
                        FONT_FIELD,
                        cx,
                    ))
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

/// One step of the interface's size. They are shown as the reference shows
/// them; drawing the interface at another size than the standard is left for
/// the milestone that brings themes.
fn scale_step(index: usize, step: Scale, cx: &App) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    let chosen = step == Scale::Standard;
    let name = step.name();
    div()
        .id(controls::numbered("settings-scale", index))
        .test_support()
        .aria_label(name.clone())
        .flex_1()
        .min_w_0()
        .h(px(controls::FIELD_HEIGHT))
        .rounded(px(8.))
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
