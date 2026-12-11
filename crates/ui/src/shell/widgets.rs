//! Small pieces of drawing shared by the shell's parts.
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon};
use rust_i18n::t;
use std::rc::Rc;

use gpui_kit::{
    App, Div, FontWeight, Hsla, Path, PathBuilder, Pixels, Point, Styled, canvas, div, point,
    prelude::*, px,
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
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(size))
        .line_height(px(size * 1.35))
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

/// The agent's tile: its initial on a tinted square.
pub(super) fn agent_tile(agent: &Agent, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.28))
        .bg(agent.tint.opacity(0.22))
        .text_size(px(size * 0.56))
        .line_height(px(size * 0.6))
        .font_weight(FontWeight::BOLD)
        .text_color(agent.tint)
        .child(agent.name.chars().next().unwrap_or('?').to_string())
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
