//! Small pieces of drawing shared by the shell's parts.
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon};
use rust_i18n::t;
use std::rc::Rc;

use gpui_kit::{
    App, Div, FontWeight, Hsla, Path, PathBuilder, Pixels, Point, Styled, canvas, div, point,
    prelude::*, px, white,
};

use crate::{
    placeholder::{Agent, SessionStatus},
    theme::shell_colors,
};

/// One line of text in the interface font.
pub(super) fn label(text: &str, size: f32, weight: FontWeight, color: Hsla) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.35))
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
        .text_size(px(size))
        .line_height(px(size * 1.35))
        .font_weight(weight)
        .text_color(color)
        .child(text.to_string())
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

/// The agent's initial, in the agent's color.
pub(super) fn agent_initial(agent: &Agent, size: f32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.2))
        .child(agent.name.chars().next().unwrap_or('?').to_string())
}

/// The agent's tile: a framed square with the agent's initial, standing a
/// little lighter than the card it sits on.
pub(super) fn agent_tile(agent: &Agent, size: f32, cx: &App) -> Div {
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.29))
        .border_1()
        .border_color(shell_colors(cx).agent_tile_border)
        .bg(white().opacity(0.04))
        .font_weight(FontWeight::BOLD)
        .text_color(agent.tint)
        .child(agent_initial(agent, size * 0.5))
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

/// A ring filled to `progress`, stroked as a polyline so it needs no image.
pub(super) fn ring(progress: f32, color: Hsla, size: f32, width: f32) -> impl IntoElement {
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            let radius = bounds.size.width / 2. - px(width / 2.);
            let center = bounds.center();
            window.paint_path(arc(center, radius, 0., 360., width), color.opacity(0.25));
            let swept = 360. * progress.clamp(0., 1.);
            window.paint_path(arc(center, radius, -90., -90. + swept, width), color);
        },
    )
    .size(px(size))
}

/// A sparkline of samples between 0 and 1, scaled to its tallest sample,
/// with the area under the line shaded.
pub(super) fn sparkline(history: Rc<[f32]>, color: Hsla) -> impl IntoElement {
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            // With fewer than two samples there is no line to draw, and the
            // spacing below would divide by zero.
            if history.len() < 2 {
                return;
            }
            let peak = history.iter().copied().fold(0.01, f32::max);
            let step = bounds.size.width / (history.len() - 1) as f32;
            let at = |index: usize| {
                point(
                    bounds.origin.x + step * index as f32,
                    bounds.bottom() - bounds.size.height * (history[index] / peak) * 0.8,
                )
            };
            let last = history.len() - 1;
            let mut area = PathBuilder::fill();
            area.move_to(at(0));
            for index in 1..=last {
                area.line_to(at(index));
            }
            area.line_to(point(at(last).x, bounds.bottom()));
            area.line_to(point(at(0).x, bounds.bottom()));
            area.close();
            window.paint_path(
                area.build().expect("a closed polyline is a valid path"),
                color.opacity(0.25),
            );
            let mut line = PathBuilder::stroke(px(1.5));
            for index in 0..=last {
                if index == 0 {
                    line.move_to(at(0));
                } else {
                    line.line_to(at(index));
                }
            }
            window.paint_path(line.build().expect("a polyline is a valid path"), color);
        },
    )
    .w(px(22.))
    .h(px(14.))
}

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
