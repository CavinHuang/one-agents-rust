//! The pieces the settings are built from: a section with its title and its
//! rows, switches, choices, badges, buttons and fields.
use crate::shell::widgets::ui;
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla, ParentElement, Stateful, Styled,
    TestSupportExt as _, Window, div, prelude::*, px,
};

use crate::{
    shell::widgets::{horizontal, icon, mono},
    theme::{Tone, settings_colors},
};

/// The padding inside a section.
pub(super) const PAD: f32 = 16.;
/// What a section keeps under its last option when it holds one thing.
pub(super) const UNDER: f32 = 16.;
/// What a switch is, and its knob with the ring that sets it off from the
/// track. The switch on the still footer of the scenes is lower than the rest.
const SWITCH: f32 = 34.;
const SWITCH_HEIGHT: f32 = 19.;
const KNOB: f32 = 14.;
const LOW_HEIGHT: f32 = 17.;
const LOW_KNOB: f32 = 12.;
/// What a select and the steps of a stepper stand at.
pub(super) const FIELD_HEIGHT: f32 = 28.;

/// How the title of a section stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Head {
    /// A line of 22 points, 16 under the top of the card.
    Line,
    /// A line of 28 points for a control beside the title, 16 under the top.
    WithControl,
    /// A row of 28 points, 15 under the top, as a section with a toolbar has.
    Toolbar,
}

impl Head {
    /// The room above the title, and how tall its line is.
    fn room(self) -> (f32, f32) {
        match self {
            Self::Line => (16., 22.),
            Self::WithControl => (16., 28.),
            Self::Toolbar => (15., 28.),
        }
    }
}

/// A card that follows the second one on its tab. The reference leaves a
/// point less under the first card of a tab than under the others.
pub(super) fn lower(card: Div) -> Div {
    card.mt(ui(1.))
}

/// How a section is laid out: how its title stands, how wide its card is
/// when it is not as wide as the tab, what follows its title, and what it
/// keeps under its last option.
pub(super) struct Form {
    pub head: Head,
    pub width: Option<f32>,
    pub after: f32,
    pub bottom: f32,
}

/// A section of a tab: a card laid out by `form`, with its `title`, with the
/// optional `aside` at the right end of the title, and with its `options`
/// under them.
pub(super) fn section(
    form: Form,
    title: AnyElement,
    aside: Option<AnyElement>,
    options: AnyElement,
    cx: &App,
) -> Div {
    let colors = settings_colors(cx);
    let (above, line) = form.head.room();
    div()
        .flex_shrink_0()
        .when_some(form.width, |card, width| card.w(px(width)))
        .when(form.width.is_none(), |card| card.w_full())
        .rounded(ui(12.))
        .border_1()
        .border_color(colors.card)
        .bg(colors.fill)
        .pt(px(above))
        .px(ui(PAD))
        .pb(px(form.bottom))
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(line))
                .flex_shrink_0()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .child(title)
                .children(aside),
        )
        .child(
            div()
                .mt(px(form.after))
                .w_full()
                .flex()
                .flex_col()
                .items_start()
                .child(options),
        )
}

/// The name of a section.
pub(super) fn title_label(text: &str, cx: &App) -> Div {
    line(text, 13.5, FontWeight::SEMIBOLD, settings_colors(cx).text)
}

/// The name of a section with an icon before it.
pub(super) fn titled(name: IconName, text: &str, cx: &App) -> Div {
    let colors = settings_colors(cx);
    div()
        .flex()
        .items_center()
        .gap(ui(11.))
        .child(icon(name, 13., colors.accent_text))
        .child(title_label(text, cx))
}

/// One line of text, as tall as its font.
pub(super) fn line(text: &str, size: f32, weight: FontWeight, color: Hsla) -> Div {
    div()
        .text_size(ui(size))
        .line_height(ui(size))
        .font_weight(weight)
        .text_color(color)
        .child(text.to_string())
}

/// A row of a section: what an option is called and what it does under that,
/// with its control at the right end.
pub(super) fn row(name: &str, description: &str, control: AnyElement, cx: &App) -> Div {
    let colors = settings_colors(cx);
    div()
        .w_full()
        .pt(ui(16.))
        .pb(ui(15.3))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(line(name, 12.5, FontWeight::SEMIBOLD, colors.text))
                .child(div().h(ui(8.5)))
                .child(line(description, 11.5, FontWeight::NORMAL, colors.faint)),
        )
        .child(control)
}

/// The line between two rows of a section, or between two parts of one.
pub(super) fn rule(cx: &App) -> Div {
    div()
        .h(ui(1.))
        .w_full()
        .flex_shrink_0()
        .bg(settings_colors(cx).rule)
}

/// A switch: on, the accent color with a dark knob inside a light ring at
/// the right end; off, a dark track with a dim knob at the left end.
pub(super) fn switch(on: bool, cx: &App) -> Div {
    track(on, SWITCH_HEIGHT, KNOB, cx)
}

/// The lower switch of the still footer.
pub(super) fn low_switch(on: bool, cx: &App) -> Div {
    track(on, LOW_HEIGHT, LOW_KNOB, cx)
}

/// A switch `height` tall with a knob `knob` wide: on, the accent color with
/// a dark knob inside a light ring at the right end; off, a dark track with a
/// dim knob at the left end.
fn track(on: bool, height: f32, knob: f32, cx: &App) -> Div {
    let colors = settings_colors(cx);
    let (ring, center) = if on {
        (colors.knob_ring, colors.knob)
    } else {
        (colors.track_border, colors.knob)
    };
    div()
        .w(px(SWITCH))
        .h(px(height))
        .flex_shrink_0()
        .relative()
        .rounded_full()
        .border_1()
        .border_color(if on {
            colors.accent
        } else {
            colors.track_border
        })
        .bg(if on { colors.accent } else { colors.track })
        .child(
            div()
                .absolute()
                .top(px((height - knob) / 2.))
                .left(px(if on { SWITCH - 3.5 - knob } else { 2.5 }))
                .size(px(knob))
                .rounded_full()
                .bg(ring)
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(knob - 4.)).rounded_full().bg(center)),
        )
}

/// What a click does.
type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A control is inert, and does not look clickable, until [`action`] gives
/// it what to do. A control whose work is not built yet stays as it is.
pub(super) fn action(
    control: ObservedElement<Stateful<Div>>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> ObservedElement<Stateful<Div>> {
    control.cursor_pointer().on_click(Box::new(on_click))
}

/// A switch on a row, found by `key` and named `name`. The switch of the
/// still footer is lower than the others.
pub(super) fn switch_on(
    key: &'static str,
    name: &str,
    on: bool,
    low: bool,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    div()
        .id(key)
        .test_support()
        .aria_label(name.to_string())
        .child(if low {
            low_switch(on, cx)
        } else {
            switch(on, cx)
        })
}

/// One of a few choices shown side by side: a chip or a segment. The chosen
/// one stands on the selected fill inside its frame; the others have a faint
/// frame and nothing behind it. `size` is the font of what it says.
pub(super) fn choice(
    key: impl Into<ElementId>,
    text: &str,
    chosen: bool,
    height: f32,
    padding: f32,
    size: f32,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    div()
        .id(key.into())
        .test_support()
        .aria_label(text.to_string())
        .h(px(height))
        .px(px(padding))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(ui(8.))
        .border_1()
        .border_color(if chosen {
            colors.selected_border
        } else {
            colors.choice_border
        })
        .when(chosen, |choice| choice.bg(colors.selected_fill))
        .child(line(
            text,
            size,
            if chosen {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            },
            if chosen { colors.text } else { colors.muted },
        ))
}

/// The frame of the choice that is chosen among a row of segments, brighter
/// than the frame of a tab or a chip.
pub(super) fn segment_border(
    choice: ObservedElement<Stateful<Div>>,
    chosen: bool,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let border = settings_colors(cx).segment_border;
    choice.when(chosen, |choice| choice.border_color(border))
}

/// What a segment of a row says: the chosen one larger than the others.
pub(super) const SEGMENT: f32 = 12.;
pub(super) const SEGMENT_REST: f32 = 11.;

/// How a button stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Emphasis {
    /// The main thing to do on a tab, in the accent color.
    Primary,
    /// A button on a framed fill.
    Normal,
    /// A button with a frame and nothing behind it.
    Quiet,
    /// A button on a fill a little lighter than the card's, in a frame that
    /// stands out more than a quiet one's.
    Outline,
    /// A button in the colors of what it says, as the banner around it does.
    Tone(Tone),
}

impl Emphasis {
    /// What the button is painted on when anything is behind it, the frame
    /// around that, and its label.
    fn colors(self, cx: &App) -> (Option<Hsla>, Option<Hsla>, Hsla) {
        let colors = settings_colors(cx);
        match self {
            Self::Primary => (Some(colors.accent), None, colors.on_accent),
            Self::Normal => (
                Some(colors.button_fill),
                Some(colors.button_border),
                colors.button_text,
            ),
            Self::Quiet => (None, Some(colors.card), colors.label),
            Self::Outline => (
                Some(colors.outline_fill),
                Some(colors.outline_border),
                colors.label,
            ),
            Self::Tone(tone) => (Some(tone.fill), Some(tone.border), tone.text),
        }
    }
}

/// How tall a button is, the room on either side of its label, and how large
/// the label is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Face {
    pub height: f32,
    pub pad: f32,
    pub size: f32,
}

/// A button `height` tall, with `pad` on either side of a label of `size`.
pub(super) fn face(height: f32, pad: f32, size: f32) -> Face {
    Face { height, pad, size }
}

/// A button `face` says how to draw, with a label and an icon before it when
/// it has one.
pub(super) fn button(
    key: impl Into<ElementId>,
    text: &str,
    emphasis: Emphasis,
    face: Face,
    leading: Option<IconName>,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let (background, border, ink) = emphasis.colors(cx);
    div()
        .id(key.into())
        .test_support()
        .aria_label(text.to_string())
        .h(px(face.height))
        .px(px(face.pad))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .gap(ui(6.))
        .rounded(ui(8.))
        .when_some(background, |button, background| button.bg(background))
        .when_some(border, |button, border| {
            button.border_1().border_color(border)
        })
        .children(leading.map(|name| icon(name, face.size - 1., ink)))
        .child(line(text, face.size, FontWeight::SEMIBOLD, ink))
}

/// A button with nothing but an icon in it. `size` is the box it can be
/// clicked in, and `glyph` the icon inside it.
pub(super) fn icon_button(
    key: &'static str,
    name: IconName,
    size: f32,
    glyph: f32,
    text: &str,
    color: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> ObservedElement<Stateful<Div>> {
    div()
        .id(key)
        .test_support()
        .aria_label(text.to_string())
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(icon(name, glyph, color))
        .on_click(on_click)
}

/// A small label that says what state something is in. A dot before the text
/// says it is live; a monospace one names a version.
pub(super) fn badge(tone: Tone, text: &str, dot: bool, monospace: bool, cx: &App) -> Div {
    div()
        .h(ui(17.5))
        .px(ui(5.5))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(ui(3.5))
        .rounded(ui(4.5))
        .border_1()
        .border_color(tone.border)
        .bg(tone.fill)
        .when(dot, |badge| {
            badge.child(
                div()
                    .size(ui(4.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(tone.text),
            )
        })
        .child(if monospace {
            mono(text, 10.5, tone.text, cx)
        } else {
            line(text, 10.5, FontWeight::MEDIUM, tone.text)
        })
}

/// A dot in the color of `tone`, before what says the state something is in.
pub(super) fn dot(tone: Tone) -> Div {
    div()
        .size(ui(8.))
        .flex_shrink_0()
        .rounded_full()
        .bg(tone.text)
}

/// What state something is in, said plainly and plainly held: a dot in the
/// color of the tone and a bold line after it, with nothing around them.
pub(super) fn status(tone: Tone, text: &str, cx: &App) -> Div {
    let colors = settings_colors(cx);
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(ui(8.))
        .child(dot(tone))
        .child(line(text, 13., FontWeight::SEMIBOLD, colors.text))
}

/// A field to choose from: its current value and a chevron.
pub(super) fn select(
    key: &'static str,
    text: &str,
    width: f32,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    div()
        .id(key)
        .test_support()
        .aria_label(text.to_string())
        .w(px(width))
        .h(ui(FIELD_HEIGHT))
        .flex_shrink_0()
        .px(ui(12.))
        .flex()
        .items_center()
        .justify_between()
        .rounded(ui(8.))
        .border_1()
        .border_color(colors.field_border)
        .bg(colors.field_fill)
        .child(line(text, 12., FontWeight::NORMAL, colors.text))
        .child(icon(IconName::ChevronDown, 12., colors.muted))
}

/// A number that changes by a step at a time: a button for less, the number,
/// and a button for more, with a point of air between them.
pub(super) fn stepper(
    key: &'static str,
    value: &str,
    less: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    more: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let colors = settings_colors(cx);
    let side = |key: &'static str, name: IconName, step: Click| {
        div()
            .id(key)
            .test_support()
            .w(px(STEP))
            .h(ui(FIELD_HEIGHT))
            .bg(colors.step_fill)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .child(icon(name, 12., colors.step_text))
            .on_click(step)
    };
    div()
        .id(key)
        .test_support()
        .aria_label(value.to_string())
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(ui(4.))
        .child(side("settings-step-less", IconName::Minus, Box::new(less)))
        .child(
            div()
                .w(px(STEP_VALUE))
                .h(ui(FIELD_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(ui(6.))
                .border_1()
                .border_color(colors.field_border)
                .bg(colors.field_fill)
                .child(line(value, 12., FontWeight::NORMAL, colors.step_text)),
        )
        .child(side("settings-step-more", IconName::Plus, Box::new(more)))
}

/// What a button of a stepper is, and the box between the two.
const STEP: f32 = 31.;
const STEP_VALUE: f32 = 58.5;
/// What the whole stepper is.
pub(super) const STEPPER: f32 = STEP * 2. + STEP_VALUE + 8.;

/// A fill that runs from `from` at the left edge to `to` at the right.
pub(super) fn across(from: Hsla, to: Hsla) -> gpui_kit::Background {
    horizontal(from, to)
}

/// A fill that runs from `from` at the left edge to `to` at the right one,
/// a little from the top on the way.
pub(super) fn slope(from: Hsla, to: Hsla) -> gpui_kit::Background {
    gpui_kit::linear_gradient(
        108.,
        gpui_kit::linear_color_stop(from, 0.),
        gpui_kit::linear_color_stop(to, 1.),
    )
}

/// The id of the `n`th of a kind of element in the interface.
pub(super) fn numbered(kind: &'static str, n: usize) -> ElementId {
    ElementId::NamedInteger(kind.into(), n as u64)
}
