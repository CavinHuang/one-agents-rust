//! The Agents tab: what was found of each agent's command line on this
//! machine, and what can be done about it.
use super::SettingsEvent;
use crate::shell::widgets::ui;
use crate::shell::workbench::tr;
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, Bounds, Context, Corners, Div, FontWeight, Hsla, PaintQuad, ParentElement, Pixels,
    Stateful, Styled, TestSupportExt as _, Window, canvas, div, fill, point, prelude::*, px, size,
    white,
};
use rust_i18n::t;

use super::{Settings, controls};
use crate::shell::widgets::{agent_mark, icon, label};
use crate::{
    placeholder::{Agent, DETECTED_AT, Detection},
    theme::{SettingsColors, settings_colors},
};

/// What the toolbar stands at, and the room under it.
const TOOLBAR: f32 = 28.;
const UNDER_TOOLBAR: f32 = 12.;
/// What an agent's row keeps to its top, between its lines and to its
/// bottom, and the room between two rows.
const ROW_TOP: f32 = 14.5;
const FIRST_LINE: f32 = 20.;
const BETWEEN_LINES: f32 = 14.1;
const ROW_BOTTOM: f32 = 12.1;
const ROW_GAP: f32 = 9.3;
const ROW_SIDE: f32 = 15.25;
const ROW_END: f32 = 12.1;
/// The corners of a row, the agent's color along its left edge in place of
/// the line there, and that line.
const ROW_RADIUS: f32 = 8.;
const BAR: f32 = 3.;
const LINE: f32 = 1.;
/// The mark of an agent at the start of its row, and what its buttons stand
/// at.
const MARK: f32 = 17.;
const ROW_BUTTON: f32 = 23.;
/// The banner in a row for a folder that waits to be taken over: the room
/// over its rule and under it, and the button in it.
const OVER_BANNER: f32 = 9.7;
const UNDER_RULE: f32 = 6.2;
const BANNER: f32 = 34.;
const BANNER_BUTTON: f32 = 21.;
/// The room between the last row and the line under the rows.
const UNDER_ROWS: f32 = 10.;

/// How many of the agents that are installed are connected, over how many
/// are installed, as the tab's name in the column says it.
pub(super) fn tally(agents: &[(Agent, Detection)], synced: &[bool; 6]) -> String {
    let installed = agents
        .iter()
        .filter(|(_, found)| matches!(found, Detection::Installed { .. }))
        .count();
    let connected = agents
        .iter()
        .zip(synced)
        .filter(|((_, d), on)| **on && matches!(d, Detection::Installed { .. }))
        .count();
    format!("{connected}/{installed}")
}

/// The tab: a toolbar, a row for each agent, and under them when they were
/// last detected.
pub(super) fn render(settings: &Settings, cx: &mut Context<Settings>) -> Div {
    let colors = settings_colors(cx);
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .w_full()
                .h(ui(TOOLBAR))
                .flex()
                .items_center()
                .justify_between()
                // What the toolbar says gives way to its buttons.
                .child(
                    controls::line(
                        &t!("settings.agents_hint"),
                        11.5,
                        FontWeight::SEMIBOLD,
                        colors.muted,
                    )
                    .min_w_0()
                    .flex_1()
                    .pr(ui(12.))
                    .truncate(),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(ui(7.))
                        .child(
                            controls::button(
                                "settings-agents-recheck",
                                &t!("settings.agents_recheck"),
                                controls::Emphasis::Normal,
                                controls::face(TOOLBAR, 11., 12.),
                                Some(IconName::RotateCw),
                                cx,
                            )
                            .cursor_pointer()
                            .on_click(cx.listener(
                                move |s, _, _, c| {
                                    s.feedback(tr("ui.sample_detection_refreshed"), c)
                                },
                            )),
                        )
                        .child(
                            controls::button(
                                "settings-agents-connect",
                                &t!("settings.agents_connect"),
                                controls::Emphasis::Primary,
                                controls::face(TOOLBAR, 11., 12.),
                                None,
                                cx,
                            )
                            .cursor_pointer()
                            .on_click(cx.listener(move |_, _, _, c| c.emit(SettingsEvent::Guide))),
                        ),
                ),
        )
        .child(div().h(ui(UNDER_TOOLBAR)))
        .children(super::accounts::render(settings, cx))
        .child(super::accounts::profiles(settings, cx))
        .child(
            div().w_full().flex().flex_col().gap(ui(ROW_GAP)).children(
                settings
                    .agents
                    .iter()
                    .enumerate()
                    .map(|(index, (agent, found))| {
                        row(index, agent, found, settings.synced[index], cx)
                    }),
            ),
        )
        .child(div().h(ui(UNDER_ROWS)))
        .child(
            div()
                .id("settings-agents-footer")
                .cursor_pointer()
                .on_click(cx.listener(|_, _, _, c| c.emit(SettingsEvent::Connection(0, 2))))
                .test_support()
                .w_full()
                .h(ui(16.))
                .flex()
                .items_center()
                .justify_between()
                .child(controls::line(
                    &t!("settings.agents_checked_at", time = DETECTED_AT),
                    12.,
                    FontWeight::NORMAL,
                    colors.faint,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(ui(3.5))
                        .child(icon(IconName::ChevronRight, 10., colors.accent_text))
                        .child(controls::line(
                            &t!("settings.agents_backups"),
                            12.,
                            FontWeight::NORMAL,
                            colors.accent_text,
                        )),
                ),
        )
}

/// An agent's row: its mark and name, badges for what was found of it, the
/// buttons for what can be done, a note where there is one, and a banner
/// where a folder of it is waiting to be taken over.
fn row(
    index: usize,
    agent: &Agent,
    found: &Detection,
    synced: bool,
    cx: &Context<Settings>,
) -> AnyElement {
    let colors = settings_colors(cx);
    let mut badges = Vec::new();
    let mut buttons = Vec::new();
    let mut note = None;
    let mut takeover = false;
    match found {
        Detection::Installed {
            version,
            live,
            accounts,
            note_key,
        } => {
            badges.push(controls::badge(
                if synced { colors.ok } else { colors.neutral },
                if synced {
                    tr("settings.agents_synced")
                } else {
                    tr("guide.unlinked")
                },
                synced,
                false,
                cx,
            ));
            badges.push(controls::badge(colors.neutral, version, false, true, cx));
            if *live > 0 {
                let running = match live {
                    1 => t!("settings.agents_live_one", count = live),
                    _ => t!("settings.agents_live_other", count = live),
                };
                badges.push(controls::badge(colors.info, &running, false, false, cx));
            }
            // A command line that keeps to one account has no second one to add.
            if *accounts {
                buttons.push(account(index, cx));
            }
            buttons.push(
                controls::button(
                    controls::numbered("settings-agents-repair", index),
                    &t!("settings.agents_repair"),
                    controls::Emphasis::Normal,
                    controls::face(ROW_BUTTON, 9.5, 12.),
                    None,
                    cx,
                )
                .cursor_pointer()
                .on_click(
                    cx.listener(move |_, _, _, c| c.emit(SettingsEvent::Connection(index, 0))),
                ),
            );
            note = note_key.map(|key| t!(key).to_string());
        }
        Detection::Missing { configured } => {
            badges.push(controls::badge(
                colors.missing,
                &t!("settings.agents_not_found"),
                true,
                false,
                cx,
            ));
            buttons.push(account(index, cx));
            takeover = *configured;
        }
    }
    let color = agent.strip;
    div()
        .id(controls::numbered("settings-agent", index))
        .test_support()
        .aria_label(agent.name.clone())
        .w_full()
        .relative()
        .pl(ui(ROW_SIDE))
        .pr(ui(ROW_END))
        .pt(ui(ROW_TOP))
        .pb(ui(ROW_BOTTOM))
        .flex()
        .flex_col()
        // The ground of the row, under everything on it.
        .child(
            canvas(
                |bounds, _, _| bounds,
                move |bounds, _, window, _| paint_row(bounds, color, colors, window),
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .h(ui(FIRST_LINE))
                .w_full()
                .flex()
                .items_center()
                .child(agent_mark(agent, MARK))
                .child(div().w(px(5.)))
                .child(label(&agent.name, 13., FontWeight::BOLD, colors.text))
                .child(div().w(px(11.5)))
                .children(
                    badges
                        .into_iter()
                        .map(|badge| div().flex_shrink_0().mr(ui(9.)).child(badge)),
                )
                .child(div().flex_1())
                .children(
                    buttons
                        .into_iter()
                        .map(|button| div().flex_shrink_0().ml(ui(6.)).child(button)),
                ),
        )
        .when_some(note, |row, note| {
            row.child(div().h(ui(BETWEEN_LINES))).child(controls::line(
                &note,
                11.5,
                FontWeight::NORMAL,
                colors.faint,
            ))
        })
        .when(takeover, |row| {
            row.child(div().h(ui(OVER_BANNER)))
                .child(controls::rule(cx))
                .child(div().h(ui(UNDER_RULE)))
                .child(banner(index, cx))
        })
        .into_any_element()
}

/// The ground of an agent's row, in `bounds`: the agent's color along the
/// left edge, three points wide and taking the place of the line there, the
/// line of the row everywhere else, and the fill. The corners turn as the
/// row does: each is a rounded square of the line with the inside drawn over
/// it.
fn paint_row(bounds: Bounds<Pixels>, agent: Hsla, colors: &SettingsColors, window: &mut Window) {
    let radius = px(ROW_RADIUS);
    let line = px(LINE);
    let bar = px(BAR);
    let left = bounds.origin.x;
    let top = bounds.origin.y;
    let right = bounds.origin.x + bounds.size.width;
    let bottom = bounds.origin.y + bounds.size.height;
    let (far, low) = (right - radius, bottom - radius);
    // The agent's color, rounded as the row is, is what shows along the left.
    window.paint_quad(fill(bounds, agent).corner_radii(radius));
    // The fill begins where that color ends, a line inside the other edges.
    window.paint_quad(fill(
        Bounds::new(
            point(left + bar, top + line),
            size(right - left - bar - line, bottom - top - line * 2.),
        ),
        colors.fill,
    ));
    // The line along the top, the bottom and the right, as far as the corners.
    let width = far - left - bar;
    window.paint_quad(fill(
        Bounds::new(point(left + bar, top), size(width, line)),
        colors.divider,
    ));
    window.paint_quad(fill(
        Bounds::new(point(left + bar, bottom - line), size(width, line)),
        colors.divider,
    ));
    window.paint_quad(fill(
        Bounds::new(
            point(right - line, top + radius),
            size(line, low - top - radius),
        ),
        colors.divider,
    ));
    // The corners on the right: the line outside, the fill inside it.
    let inside = radius - line;
    corner_of(
        window,
        far,
        top,
        radius,
        [0., ROW_RADIUS, 0., 0.],
        colors.divider,
    );
    corner_of(
        window,
        right - inside,
        top + line,
        inside,
        [0., ROW_RADIUS - LINE, 0., 0.],
        colors.fill,
    );
    corner_of(
        window,
        far,
        low,
        radius,
        [0., 0., ROW_RADIUS, 0.],
        colors.divider,
    );
    corner_of(
        window,
        right - inside,
        bottom - inside,
        inside,
        [0., 0., ROW_RADIUS - LINE, 0.],
        colors.fill,
    );
    // The corners on the left: the line outside, the agent's color inside it
    // up to where its three points end, and the fill from there.
    corner_of(
        window,
        left,
        top,
        radius,
        [ROW_RADIUS, 0., 0., 0.],
        colors.divider,
    );
    corner_of(
        window,
        left,
        top + line,
        inside,
        [ROW_RADIUS - LINE, 0., 0., 0.],
        agent,
    );
    window.paint_quad(fill(
        Bounds::new(point(left + bar, top + line), size(radius - bar, radius)),
        colors.fill,
    ));
    corner_of(
        window,
        left,
        low,
        radius,
        [0., 0., 0., ROW_RADIUS],
        colors.divider,
    );
    corner_of(
        window,
        left,
        low,
        inside,
        [0., 0., 0., ROW_RADIUS - LINE],
        agent,
    );
    window.paint_quad(fill(
        Bounds::new(point(left + bar, low), size(radius - bar, radius)),
        colors.fill,
    ));
}

/// A square of `side` points at (`x`, `y`) in `color`, its corners turned by
/// `radii`: the top left, the top right, the bottom right and the bottom left.
fn corner_of(
    window: &mut Window,
    x: Pixels,
    y: Pixels,
    side: Pixels,
    radii: [f32; 4],
    color: Hsla,
) {
    let quad: PaintQuad = fill(Bounds::new(point(x, y), size(side, side)), white());
    let [top_left, top_right, bottom_right, bottom_left] = radii.map(px);
    window.paint_quad(PaintQuad {
        corner_radii: Corners {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        },
        background: color.into(),
        ..quad
    });
}

/// The way to add an account to an agent.
fn account(index: usize, cx: &Context<Settings>) -> ObservedElement<Stateful<Div>> {
    controls::button(
        controls::numbered("settings-agents-account", index),
        &t!("settings.agents_add_account"),
        controls::Emphasis::Outline,
        controls::face(ROW_BUTTON, 9., 12.),
        Some(IconName::Plus),
        cx,
    )
    .cursor_pointer()
    .on_click(cx.listener(move |s, _, w, c| s.open_account(index, None, w, c)))
}

/// The banner in an agent's row for a folder of it that was found: it can be
/// taken over with one click.
fn banner(index: usize, cx: &Context<Settings>) -> Div {
    let colors = settings_colors(cx);
    div()
        .w_full()
        .h(ui(BANNER))
        .pl(ui(10.))
        .pr(ui(7.))
        .rounded(ui(8.))
        .border_1()
        .border_color(colors.banner.border)
        .bg(colors.banner.fill)
        .flex()
        .items_center()
        .justify_between()
        .child(controls::line(
            &t!("settings.agents_found_folder"),
            12.,
            FontWeight::SEMIBOLD,
            colors.banner.text,
        ))
        .child(
            controls::button(
                controls::numbered("settings-agents-import", index),
                &t!("settings.agents_import"),
                controls::Emphasis::Tone(colors.banner_button),
                controls::face(BANNER_BUTTON, 9., 11.),
                None,
                cx,
            )
            .cursor_pointer()
            .on_click(cx.listener(move |s, _, w, c| s.open_account(index, None, w, c))),
        )
}
