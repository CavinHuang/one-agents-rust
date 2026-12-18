//! Small pieces of drawing shared by the shell's parts.
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon};
use rust_i18n::t;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, Div, FontWeight, Hsla, PaintQuad, Path, PathBuilder, Pixels, Point, Styled,
    Window, canvas, div, fill, point, prelude::*, px, size, white,
};

use crate::{
    placeholder::{Agent, SessionStatus},
    theme::shell_colors,
};

/// Measurements are specified at the default 13-point interface size.
pub(crate) fn ui(points: f32) -> gpui_kit::Rems {
    gpui_kit::rems(points / 13.)
}

/// One line of text in the interface font.
pub(super) fn label(text: &str, size: f32, weight: FontWeight, color: Hsla) -> Div {
    div()
        .text_size(ui(size))
        .line_height(ui(size * 1.35))
        .font_weight(weight)
        .text_color(color)
        .child(text.to_string())
}

/// One line of text in the monospace font.
pub(super) fn mono(text: &str, size: f32, color: Hsla, cx: &App) -> Div {
    mono_weight(text, size, FontWeight::NORMAL, color, cx)
}

/// One line of text in the monospace font, in the given weight.
pub(super) fn mono_weight(text: &str, size: f32, weight: FontWeight, color: Hsla, cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(ui(size))
        .line_height(ui(size * 1.35))
        .font_weight(weight)
        .text_color(color)
        .child(text.to_string())
}

/// How much of the shell shows through the veil a popover lays over it.
pub(super) fn modal_veil(c: &App) -> Hsla {
    gpui_kit::black().opacity(if c.theme().is_dark() { 0.44 } else { 0.28 })
}

/// A fill that runs from `from` at the left edge to `to` at the right.
pub(super) fn horizontal(from: Hsla, to: Hsla) -> gpui_kit::Background {
    gpui_kit::linear_gradient(
        90.,
        gpui_kit::linear_color_stop(from, 0.),
        gpui_kit::linear_color_stop(to, 1.),
    )
}

/// A named icon at `size` points.
pub(super) fn icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::new(name).size(px(size)).text_color(color)
}

/// The name of a session's status, in the interface language.
pub(super) fn status_text(status: SessionStatus) -> String {
    match status {
        SessionStatus::Ready => t!("status.ready"),
        SessionStatus::Running => t!("status.running"),
        SessionStatus::Waiting => t!("status.waiting"),
        SessionStatus::Stopped => t!("status.stopped"),
    }
    .to_string()
}

/// The color of a session's status lamp.
pub(super) fn lamp_color(status: SessionStatus, cx: &App) -> Hsla {
    let colors = shell_colors(cx);
    match status {
        SessionStatus::Ready => colors.lamp_ready,
        SessionStatus::Running => colors.lamp_running,
        SessionStatus::Waiting => colors.lamp_waiting,
        SessionStatus::Stopped => colors.lamp_stopped,
    }
}

/// The round status lamp shown next to a session.
pub(super) fn lamp(status: SessionStatus, size: f32, cx: &App) -> Div {
    div()
        .size(px(size))
        .flex_shrink_0()
        .rounded_full()
        .bg(lamp_color(status, cx))
}

/// The first letter of a name, as an agent's mark shows it.
pub(super) fn initial(letter: &str, size: f32) -> Div {
    div()
        .text_size(ui(size))
        .line_height(ui(size * 1.2))
        .child(letter.to_string())
}

pub(super) fn agent_short_name(agent: &Agent) -> &str {
    match agent.name.as_str() {
        "Antigravity" => "Agy",
        "Claude Code" => "Claude",
        "Kimi Code" => "Kimi",
        "MiniMax Code" => "MiniMax",
        name => name,
    }
}

/// Compact marks for the built-in tools.
pub(super) fn agent_initial(agent: &Agent, size: f32) -> Div {
    match agent.name.as_str() {
        "Antigravity" => div()
            .flex()
            .items_center()
            .justify_center()
            .child(super::main_pane::glyph(size / 7.7)),
        "Codex" => initial("⬡", size),
        "Claude Code" => initial("✳", size),
        "Shell" => initial("›_", size * 0.75),
        "Grok" => initial("∅", size),
        _ => initial(&agent.name.chars().next().unwrap_or('?').to_string(), size),
    }
}

/// An agent's mark, filling a square of `size`
/// points.
pub(super) fn agent_mark(agent: &Agent, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .font_weight(FontWeight::BOLD)
        .text_color(agent.tint)
        .child(agent_initial(agent, size * 1.05))
}

/// Whether a session needs the user: it waits for them to confirm something,
/// or it stopped and says so. Such a session is named by its state, in the
/// color of that state.
pub(super) fn needs_user(status: SessionStatus) -> bool {
    matches!(status, SessionStatus::Waiting | SessionStatus::Stopped)
}

/// The agent's tile: a framed square with the agent's mark, standing a little
/// lighter than the card it sits on, in a frame of the given color.
pub(super) fn agent_tile(agent: &Agent, size: f32, frame: Hsla) -> Div {
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(frame)
        .bg(white().opacity(0.04))
        .child(agent_mark(agent, size - 10.))
}

/// The switch that shows or hides the sidebar: a panel divided into a narrow
/// left pane and a wide right one.
pub(super) fn panel_icon(color: Hsla) -> impl IntoElement {
    div()
        .w(px(14.))
        .h(px(12.))
        .flex_shrink_0()
        .relative()
        .rounded(px(3.))
        .border_2()
        .border_color(color)
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(3.))
                .w(px(2.))
                .bg(color),
        )
}

/// A plus sign drawn as two hairlines: too fine for an icon at this size.
pub(super) fn plus(size: f32, color: Hsla) -> Div {
    let middle = px(size / 2. - 0.5);
    div()
        .size(px(size))
        .flex_shrink_0()
        .relative()
        .child(
            div()
                .absolute()
                .top(middle)
                .left_0()
                .w_full()
                .h(px(1.))
                .bg(color),
        )
        .child(
            div()
                .absolute()
                .left(middle)
                .top_0()
                .h_full()
                .w(px(1.))
                .bg(color),
        )
}

/// The button that marks a project as the current one: a ring with a dot.
pub(super) fn target_button(cx: &App) -> Div {
    let colors = shell_colors(cx);
    div()
        .size(px(22.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .border_1()
        .border_color(colors.target_border)
        .bg(colors.target_fill)
        .child(
            div()
                .size(px(9.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(colors.target_ring)
                .child(div().size(px(4.)).rounded_full().bg(colors.target_dot)),
        )
}

/// A key cap, as in the shortcut hint beside a project's files.
pub(super) fn key_cap(text: &str, cx: &App) -> Div {
    let colors = shell_colors(cx);
    div()
        .h(px(18.))
        .px(px(6.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .rounded(px(2.))
        .border_1()
        .border_color(colors.kbd_border)
        .bg(colors.kbd_fill)
        .child(mono(text, 11., colors.kbd_text, cx))
}

/// A ring filled to `progress`, clockwise from the top over its track. It is
/// stroked as a polyline so it needs no image.
pub(super) fn ring(
    progress: f32,
    color: Hsla,
    track: Hsla,
    size: f32,
    width: f32,
) -> impl IntoElement {
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            let radius = bounds.size.width / 2. - px(width / 2.);
            let center = bounds.center();
            window.paint_path(arc(center, radius, 0., 360., width), track);
            let swept = 360. * progress.clamp(0., 1.);
            window.paint_path(arc(center, radius, -90., -90. + swept, width), color);
        },
    )
    .size(px(size))
}

/// The processor's history as One draws it: one column per sample, a step
/// high or low with a hairline on top, over a flat fill. The columns are a
/// point wide, so the steps stay sharp on every display.
pub(super) fn sparkline(history: Rc<[f32]>, area: Hsla, line: Hsla) -> impl IntoElement {
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            // With fewer than two samples there is no step to draw.
            if history.len() < 2 {
                return;
            }
            let columns = history.len().min(SPARK_COLUMNS);
            let samples = &history[history.len() - columns..];
            let peak = samples.iter().copied().fold(0.01, f32::max);
            let row = |sample: f32| (SPARK_ROWS as f32 * (1. - sample / peak)).round();
            // The columns are whole points, so the grid starts on one.
            let origin = point(
                px(bounds.origin.x.as_f32().round()),
                px(bounds.origin.y.as_f32().round()),
            );
            for (index, &sample) in samples.iter().enumerate() {
                let x = origin.x + px(index as f32);
                let high = row(sample);
                // A step down from the column before it is drawn inside this
                // column too, as a hairline joining the two.
                let above = if index > 0 {
                    row(samples[index - 1]).min(high)
                } else {
                    high
                };
                // The part of this column between two rows, counted from the top.
                let part = |from: f32, to: f32, color: Hsla| {
                    fill(
                        Bounds::new(point(x, origin.y + px(from)), size(px(1.), px(to - from))),
                        color,
                    )
                };
                window.paint_quad(part(high + 1., SPARK_ROWS as f32, area));
                window.paint_quad(part(above, high + 1., line));
            }
        },
    )
    .w(px(SPARK_COLUMNS as f32))
    .h(px(SPARK_ROWS as f32))
}

/// The sparkline's size in points, which is also its grid of samples by rows.
const SPARK_COLUMNS: usize = 22;
const SPARK_ROWS: usize = 11;

/// A circular arc as a stroked polyline, from `start` to `end` degrees.
fn arc(center: Point<Pixels>, radius: Pixels, start: f32, end: f32, width: f32) -> Path {
    let steps = ((end - start).abs() / 8.).ceil().max(1.) as usize;
    let mut path = PathBuilder::stroke(px(width));
    for step in 0..=steps {
        let angle = (start + (end - start) * step as f32 / steps as f32).to_radians();
        let point = center + point(radius * angle.cos(), radius * angle.sin());
        if step == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    path.build().expect("a polyline is a valid path")
}

/// The frame of a panel with corners of `radius`: a rounded border around its
/// fill, with the line along the top at its brightest over the middle of the
/// panel and fading from there to both ends. What goes inside the panel is
/// painted after it.
pub(super) fn paint_frame(
    bounds: Bounds<Pixels>,
    frame: [Hsla; 3],
    radius: f32,
    window: &mut Window,
) {
    let [fill_color, border, sheen] = frame;
    window.paint_quad(fill(bounds, border).corner_radii(px(radius)));
    window.paint_quad(
        fill(bounds.dilate(-px(FRAME_BORDER)), fill_color).corner_radii(px(radius - FRAME_BORDER)),
    );
    // Within the first point of the frame a rounded corner has already
    // turned, this far in from the side.
    let corner =
        radius - (radius * radius - (radius - FRAME_BORDER) * (radius - FRAME_BORDER)).sqrt();
    let middle = bounds.origin.x + bounds.size.width / 2.;
    let from = middle - px(SHEEN_PLATEAU);
    let to = middle + px(SHEEN_PLATEAU);
    let mut strip = |from: Pixels, to: Pixels, background: gpui_kit::Background| {
        let quad: PaintQuad = fill(
            Bounds::new(
                point(from, bounds.origin.y),
                size(to - from, px(FRAME_BORDER)),
            ),
            white(),
        );
        window.paint_quad(PaintQuad { background, ..quad });
    };
    strip(
        bounds.origin.x + px(corner),
        from,
        horizontal(border, sheen),
    );
    strip(from, to, sheen.into());
    strip(to, bounds.right() - px(corner), horizontal(sheen, border));
}

/// The thickness of a panel's frame.
const FRAME_BORDER: f32 = 1.;
/// How far on each side of the middle the line along the top keeps its color.
const SHEEN_PLATEAU: f32 = 22.;
