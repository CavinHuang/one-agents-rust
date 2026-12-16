//! The quota of the focused session's agent, in a card under the title bar's
//! capsule. A press on the capsule brings it up. It names the agent and says
//! how ready it is, shows what is left of a window of its quota and when the
//! window resets, and ends with the way to the dashboard. Escape or a press
//! outside closes it; its own key aside, the shell goes on working under it.
use crate::shell::widgets::ui;
use gpui_kit::{
    AnyElement, Bounds, BoxShadow, Context, Corners, EventEmitter, FontWeight, Hsla,
    InteractiveElement, MouseButton, MouseDownEvent, PaintQuad, ParentElement, Pixels, Render,
    Styled, Subscription, TestSupportExt as _, Window, black, canvas, div, fill, linear_color_stop,
    linear_gradient, point, prelude::*, px, size, white,
};
use rust_i18n::t;

use super::title_bar::HEIGHT as TITLE_HEIGHT;
use super::widgets::{agent_mark, horizontal, label};
use crate::{
    placeholder::{Agent, Availability, Quota},
    theme::{ShellColors, shell_colors},
};

/// The card's size, and how far below the title bar it opens.
pub const WIDTH: f32 = 364.5;
pub const HEIGHT: f32 = 176.5;
pub const GAP: f32 = 7.;
/// The radius of its corners and the thickness of its frame.
const RADIUS: f32 = 12.;
const BORDER: f32 = 1.;
/// The band that names the agent ends in a rule, and the footer with the way
/// to the dashboard begins after the band with the quota.
const HEADER: f32 = 68.75;
const FOOTER: f32 = 129.;
/// How far what the card shows stands from its frame at the sides, and how
/// far the way to the dashboard ends before it.
const SIDE: f32 = 20.;
const LINK_END: f32 = 26.;
/// The agent's tile: where its top stands, the corner of it and the room
/// after it; how much of the agent's color there is in its frame (the muted
/// color of the capsule), in what it is filled with and in the line along
/// each side of it (the color at its strongest); and the shadow it throws
/// under itself, how tall that is and how dark it begins.
const TILE: f32 = 30.;
const TILE_TOP: f32 = 20.75;
const TILE_CORNER: f32 = 8.;
const AFTER_TILE: f32 = 12.;
/// How far the agent's mark stands in from the tile's frame.
const MARK_INSET: f32 = 4.;
const TILE_FRAME: f32 = 0.6;
const TILE_TINT: f32 = 0.18;
const TILE_SIDE: f32 = 0.25;
const TILE_SHADOW_HEIGHT: f32 = 2.;
const TILE_SHADOW: f32 = 0.25;
/// Where the lines of the band that names the agent begin; the lamp before
/// what it says of the agent, and the room after the lamp.
const NAME_TOP: f32 = 16.75;
const RUNNING_TOP: f32 = 39.35;
const READY_TOP: f32 = 18.85;
const READY_SIZE: f32 = 13.;
const LAMP: f32 = 6.;
const AFTER_LAMP: f32 = 7.;
/// The line with the quota: how tall it is and where it begins. Its figures
/// share the line's height, so each stands where its own size puts it.
const FIGURE_LINE: f32 = 24.;
const FIGURE_TOP: f32 = 81.45;
/// What the line keeps between its parts.
const AFTER_WINDOW: f32 = 8.;
const BEFORE_FIGURE: f32 = 7.;
/// The bar: where it stands below the top of the card, how thick it is and
/// how round its ends are; and the dot that marks how far the window has got.
const BAR_TOP: f32 = 110.;
const BAR_HEIGHT: f32 = 3.6;
const MARKER: f32 = 4.;
const ROUND: f32 = 2.;
/// From where the card darkens toward its footer; where the footer, sunk
/// into the card, is shadowed along its top and along its bottom, and the
/// lines it is edged by at its top and at its bottom.
const SHADE_TOP: f32 = 108.;
const FOOTER_SHADOW: f32 = 132.;
const FOOTER_END_SHADOW: f32 = 172.5;
const FOOTER_END: f32 = 174.;
/// The agent's color over the top of the card: how strongly it shows there
/// and where it has faded to, counted from the top of the card and as a share
/// of that strength; and, as a share of the same, how much of it goes over
/// what is inside the frame and how much over the frame itself.
const TINT: f32 = 0.26;
const TINT_FADE: [(f32, f32); 5] = [(0., 1.), (18., 0.95), (44., 0.54), (57., 0.38), (69., 0.21)];
const TINT_INSIDE: f32 = 0.62;
const TINT_ON_FRAME: f32 = 0.45;
/// The line along the top of the frame: how far its color reaches from the
/// middle on each side, and how much of white is mixed into the agent's
/// color to make it and into the ends of the line. The rule reaches as far
/// from the middle.
const SHEEN_REACH: f32 = 148.;
const SHEEN_WHITE: f32 = 0.58;
const END_WHITE: f32 = 0.04;
const RULE_REACH: f32 = 143.;
/// The light the line along the top throws under it, as far along the card
/// as the line is bright: its own color, how strong it is just under the
/// line and how far it reaches; and under that the agent's color at its
/// strongest, how strong it is and how far down the band that names the
/// agent it reaches, in bands that fade.
const GLOW: f32 = 0.25;
const GLOW_HEIGHT: f32 = 1.7;
const GLOW_AGENT: f32 = 0.11;
const GLOW_AGENT_HEIGHT: f32 = 10.;
const GLOW_BANDS: usize = 3;
/// The shadow the card throws: how far it is moved down and how far it blurs.
const SHADOW_Y: f32 = 3.;
const SHADOW_BLUR: f32 = 8.;

/// What the card asks the shell for.
pub enum QuotaEvent {
    /// Show the dashboard. The card closes before it does.
    Dashboard,
    Close,
}

/// The card while it is open. The shell creates it with what to show and
/// drops it when it closes.
pub struct QuotaCard {
    agent: Agent,
    /// How long the session has been running.
    running_for: String,
    quota: Quota,
    /// Whether the pointer rests on the way to the dashboard.
    on_link: bool,
    /// Looks at every keystroke before anything else does.
    _interceptor: Subscription,
}

impl EventEmitter<QuotaEvent> for QuotaCard {}

impl QuotaCard {
    /// A card about `agent`, whose session has been running for `running_for`,
    /// with the quota `quota`.
    pub fn new(
        agent: Agent,
        running_for: String,
        quota: Quota,
        owner: gpui_kit::AnyWindowHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        // Escape is the card's. Every other key goes on to what has the
        // focus, as it would without the card.
        let card = cx.entity().downgrade();
        let interceptor = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != owner {
                return;
            }
            let Some(card) = card.upgrade() else {
                return;
            };
            if !event.keystroke.modifiers.modified() && event.keystroke.key == "escape" {
                card.update(cx, |card, cx| card.close(cx));
                cx.stop_propagation();
            }
        });
        Self {
            agent,
            running_for,
            quota,
            on_link: false,
            _interceptor: interceptor,
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(QuotaEvent::Close);
    }

    fn open_dashboard(&mut self, cx: &mut Context<Self>) {
        cx.emit(QuotaEvent::Dashboard);
    }

    /// The band that names the agent and says how ready it is.
    fn header(&self, cx: &Context<Self>) -> AnyElement {
        let colors = shell_colors(cx);
        let text = self.agent.name.clone();
        let running = t!("quota.running", time = self.running_for.as_str()).to_string();
        let (ready, lamp) = readiness(self.quota.availability(), colors);
        let text_left = SIDE + TILE + AFTER_TILE;
        // The tile is filled with the card under it and some of the agent's
        // color over that, all of it put on at once, so that nothing that is
        // painted under the tile shows through it.
        let strong = saturated(self.agent.strip);
        let card = |y: f32| {
            colors
                .quota_fill
                .blend(self.agent.glow.opacity(TINT * tint_at(y) * TINT_INSIDE))
                .blend(strong.opacity(TILE_TINT))
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(HEADER))
            .child(
                div()
                    .id("quota-tile")
                    .test_support()
                    .aria_label(text.clone())
                    .absolute()
                    .top(px(TILE_TOP))
                    .left(px(SIDE))
                    .size(px(TILE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(TILE_CORNER))
                    .border_1()
                    .border_color(self.agent.glow.opacity(TILE_FRAME))
                    .bg(vertical(
                        card(TILE_TOP + BORDER),
                        card(TILE_TOP + TILE - BORDER),
                    ))
                    .child(agent_mark(&self.agent, TILE - MARK_INSET)),
            )
            .child(
                label(&text, 15., FontWeight::BOLD, colors.quota_name)
                    .id("quota-name")
                    .test_support()
                    .aria_label(text)
                    .absolute()
                    .top(px(NAME_TOP))
                    .left(px(text_left)),
            )
            .child(
                label(&running, 11., FontWeight::NORMAL, colors.quota_muted)
                    .id("quota-running")
                    .test_support()
                    .aria_label(running)
                    .absolute()
                    .top(px(RUNNING_TOP))
                    .left(px(text_left)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(READY_TOP))
                    .right(px(SIDE - 1.))
                    .h(px(READY_SIZE * 1.35))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("quota-lamp")
                            .test_support()
                            .size(px(LAMP))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(lamp),
                    )
                    .child(div().w(px(AFTER_LAMP)).flex_shrink_0())
                    .child(
                        label(&ready, READY_SIZE, FontWeight::SEMIBOLD, lamp)
                            .id("quota-availability")
                            .test_support()
                            .aria_label(ready),
                    ),
            )
            .into_any_element()
    }

    /// What is left of the window and when it resets, and how much of it is
    /// left.
    fn figure(&self, cx: &Context<Self>) -> AnyElement {
        let colors = shell_colors(cx);
        let quota = &self.quota;
        let left = t!("quota.left").to_string();
        let window = quota.window.clone();
        let resets = format!("{} · {}", quota.resets_in, quota.resets_at);
        let figure = match quota.remaining_percent {
            Some(left) => left.to_string(),
            None => String::from("—"),
        };
        div()
            .absolute()
            .top(px(FIGURE_TOP))
            .left(px(SIDE))
            .right(px(SIDE))
            .h(px(FIGURE_LINE))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        label(&window, 13., FontWeight::SEMIBOLD, colors.quota_window)
                            .line_height(ui(FIGURE_LINE))
                            .id("quota-window")
                            .test_support()
                            .aria_label(window),
                    )
                    .child(div().w(px(AFTER_WINDOW)).flex_shrink_0())
                    .child(
                        label(&resets, 11., FontWeight::NORMAL, colors.quota_detail)
                            .line_height(ui(FIGURE_LINE))
                            .id("quota-resets")
                            .test_support()
                            .aria_label(resets),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        label(&left, 10., FontWeight::NORMAL, colors.quota_label)
                            .line_height(ui(FIGURE_LINE))
                            .id("quota-left-label")
                            .test_support()
                            .aria_label(left),
                    )
                    .child(div().w(px(BEFORE_FIGURE)).flex_shrink_0())
                    .child(
                        label(&figure, 17., FontWeight::BOLD, colors.quota_figure)
                            .line_height(ui(FIGURE_LINE))
                            .id("quota-left")
                            .test_support()
                            .aria_label(figure),
                    )
                    .child(
                        // The sign stands smaller than its figure, level with
                        // the middle of it.
                        div().h(px(FIGURE_LINE)).flex().items_center().child(label(
                            "%",
                            11.,
                            FontWeight::BOLD,
                            colors.quota_percent,
                        )),
                    ),
            )
            .into_any_element()
    }

    /// The bar of the window under the line. It stands on the card itself, so
    /// that it falls where it is put and not where the line's own place
    /// rounds to.
    fn bar(&self) -> AnyElement {
        let quota = &self.quota;
        let share = f32::from(quota.remaining_percent.unwrap_or(0)) / 100.;
        let elapsed = quota.elapsed_percent;
        div()
            .id("quota-bar")
            .test_support()
            .absolute()
            .top(px(BAR_TOP))
            .left(px(SIDE))
            .right(px(SIDE))
            .h(px(BAR_HEIGHT))
            .child(
                canvas(
                    move |_, _, _| (share, elapsed),
                    |bounds, (share, elapsed), window, cx| {
                        bar(bounds, share, elapsed, shell_colors(cx), window)
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }

    /// The footer: the way to the dashboard. The whole band takes the press.
    fn footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = shell_colors(cx);
        let link = t!("quota.dashboard").to_string();
        let color = if self.on_link {
            colors.quota_link_hover
        } else {
            colors.quota_link
        };
        div()
            .id("quota-dashboard")
            .test_support()
            .aria_label(link.clone())
            .absolute()
            .top(px(FOOTER))
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .items_center()
            .justify_end()
            .pr(px(LINK_END))
            .cursor_pointer()
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                this.on_link = *on;
                cx.notify();
            }))
            .on_click(cx.listener(|this, _, _, cx| this.open_dashboard(cx)))
            .child(label(&link, 12., FontWeight::MEDIUM, color))
            .into_any_element()
    }
}

/// What it says that the agent is ready, and the color it says it in.
fn readiness(availability: Availability, colors: &ShellColors) -> (String, Hsla) {
    match availability {
        Availability::Plenty => (t!("quota.plenty").to_string(), colors.quota_plenty),
        Availability::Tight => (t!("quota.tight").to_string(), colors.quota_tight),
        Availability::Low => (t!("quota.low").to_string(), colors.quota_low),
        Availability::Unknown => (t!("quota.unknown").to_string(), colors.quota_unknown),
    }
}

/// The bar of the window: its track; what is left of the quota from the left
/// end, in the color it ends in; and a dot where the window has got to.
fn bar(
    bounds: Bounds<Pixels>,
    left: f32,
    elapsed: Option<u8>,
    colors: &ShellColors,
    window: &mut Window,
) {
    let round = Corners::all(px(ROUND));
    window.paint_quad(fill(bounds, colors.quota_track).corner_radii(round));
    if left > 0. {
        let width = bounds.size.width * left;
        window.paint_quad(
            fill(
                Bounds::new(bounds.origin, size(width, bounds.size.height)),
                horizontal(colors.quota_bar_from, colors.quota_bar_to),
            )
            .corner_radii(round),
        );
    }
    if let Some(elapsed) = elapsed {
        let center = point(
            bounds.origin.x + bounds.size.width * f32::from(elapsed) / 100.,
            bounds.center().y,
        );
        window.paint_quad(
            fill(
                Bounds::new(
                    center - point(px(MARKER / 2.), px(MARKER / 2.)),
                    size(px(MARKER), px(MARKER)),
                ),
                colors.quota_marker,
            )
            .corner_radii(px(MARKER / 2.)),
        );
    }
}

impl Render for QuotaCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.bounds().size.width.as_f32();
        let agent = self.agent.clone();
        let close =
            |this: &mut Self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                this.close(cx);
                cx.stop_propagation();
            };
        div()
            .id("quota-layer")
            .test_support()
            .absolute()
            .inset_0()
            // A press anywhere outside the card closes it, and is not a press
            // on what is under the card.
            .on_mouse_down(MouseButton::Left, cx.listener(close))
            .on_mouse_down(MouseButton::Right, cx.listener(close))
            .child(
                div()
                    .id("quota")
                    .test_support()
                    .absolute()
                    .left(px((width - WIDTH) / 2.))
                    .top(px(TITLE_HEIGHT + GAP))
                    .w(px(WIDTH))
                    .h(px(HEIGHT))
                    // A press inside the card is not a press outside it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                    .child(
                        canvas(
                            |_, _, cx| (*shell_colors(cx), agent),
                            |bounds, (colors, agent), window, _| {
                                surface(bounds, &agent, &colors, window)
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(self.header(cx))
                    .child(self.figure(cx))
                    .child(self.bar())
                    .child(self.footer(cx)),
            )
    }
}

/// The card's surface: its shadow and its frame, what it is painted on with
/// the agent's color over the top of it, what stands by the agent's tile,
/// the rule, and the footer sunk into the card between lines of its own;
/// over all that the line along the top with the light it throws under it.
fn surface(bounds: Bounds<Pixels>, agent: &Agent, colors: &ShellColors, window: &mut Window) {
    let corners = Corners::all(px(RADIUS));
    window.paint_drop_shadows(
        bounds,
        corners,
        &[BoxShadow::new(px(0.), px(SHADOW_Y), colors.quota_shadow).blur_radius(px(SHADOW_BLUR))],
    );
    let inside = bounds.dilate(-px(BORDER));
    // A part of the card, counted from its top-left corner.
    let part = |x: f32, y: f32, width: f32, height: f32| {
        Bounds::new(
            point(bounds.origin.x + px(x), bounds.origin.y + px(y)),
            size(px(width), px(height)),
        )
    };
    // A part of the card filled with a gradient rather than a color.
    let band = |x: f32,
                y: f32,
                width: f32,
                height: f32,
                background: gpui_kit::Background,
                window: &mut Window| {
        let quad: PaintQuad = fill(part(x, y, width, height), white());
        window.paint_quad(PaintQuad { background, ..quad });
    };
    let square = Corners::all(px(0.));
    window.paint_quad(fill(bounds, colors.quota_border).corner_radii(corners));
    window.paint_quad(
        fill(inside, colors.quota_fill).corner_radii(Corners::all(px(RADIUS - BORDER))),
    );
    // Toward the footer the card is darker.
    band(
        BORDER,
        SHADE_TOP,
        WIDTH - BORDER * 2.,
        FOOTER - SHADE_TOP,
        vertical(colors.quota_fill, colors.quota_fill_bottom),
        window,
    );
    // The agent's color: as strong at the top as `TINT` says, fading from
    // there as `TINT_FADE` says. Some of it lies over the frame itself.
    for (room, share, radius) in [
        (inside, TINT_INSIDE, RADIUS - BORDER),
        (bounds, TINT_ON_FRAME, RADIUS),
    ] {
        for step in 0..TINT_FADE.len() - 1 {
            let (from_y, from) = TINT_FADE[step];
            let (to_y, to) = TINT_FADE[step + 1];
            let mut quad = fill(
                Bounds::new(
                    point(room.origin.x, bounds.origin.y + px(from_y)),
                    size(room.size.width, px(to_y - from_y)),
                ),
                vertical(
                    agent.glow.opacity(TINT * from * share),
                    agent.glow.opacity(TINT * to * share),
                ),
            );
            if from_y == 0. {
                quad.corner_radii = Corners {
                    top_left: px(radius),
                    top_right: px(radius),
                    ..square
                };
            }
            window.paint_quad(quad);
        }
    }
    // The agent's tile, drawn over this, has the agent's color at its
    // strongest in a line along each side of it, and throws a short shadow
    // under itself.
    let strong = saturated(agent.strip);
    for x in [SIDE - BORDER, SIDE + TILE] {
        window.paint_quad(fill(
            part(x, TILE_TOP, BORDER, TILE),
            strong.opacity(TILE_SIDE),
        ));
    }
    band(
        SIDE + BORDER,
        TILE_TOP + TILE,
        TILE - BORDER * 2.,
        TILE_SHADOW_HEIGHT,
        vertical(black().opacity(TILE_SHADOW), black().opacity(0.)),
        window,
    );
    // The rule under the agent's name, like the line along the top: bright
    // over the middle and gone before the sides.
    let half = WIDTH / 2.;
    let clear = colors.quota_rule.opacity(0.);
    band(
        half - RULE_REACH,
        HEADER,
        RULE_REACH,
        1.,
        horizontal(clear, colors.quota_rule),
        window,
    );
    band(
        half,
        HEADER,
        RULE_REACH,
        1.,
        horizontal(colors.quota_rule, clear),
        window,
    );
    // The footer runs to the frame, so its corners are the frame's.
    let mut footer = fill(
        part(
            BORDER,
            FOOTER + 1.,
            WIDTH - BORDER * 2.,
            HEIGHT - BORDER - FOOTER - 1.,
        ),
        colors.quota_footer,
    );
    footer.corner_radii = Corners {
        bottom_left: px(RADIUS - BORDER),
        bottom_right: px(RADIUS - BORDER),
        ..square
    };
    window.paint_quad(footer);
    // Where the footer ends, the frame's corners have turned this far in
    // from its sides.
    let turned =
        |at: f32| RADIUS - (RADIUS * RADIUS - (at - (HEIGHT - RADIUS)).powi(2)).sqrt() - BORDER;
    let sunk = |at: f32, color: Hsla, inset: f32, window: &mut Window| {
        window.paint_quad(fill(
            part(BORDER + inset, at, WIDTH - BORDER * 2. - inset * 2., 1.),
            color,
        ))
    };
    // Sunk into the card, the footer is edged by a light line and a shadow
    // at its top, and by a shadow and a light line at its bottom.
    sunk(FOOTER, colors.quota_footer_line, 0., window);
    sunk(FOOTER_SHADOW, colors.quota_footer_shadow, 0., window);
    sunk(
        FOOTER_END_SHADOW,
        colors.quota_footer_shadow,
        turned(FOOTER_END_SHADOW + 1.),
        window,
    );
    sunk(
        FOOTER_END,
        colors.quota_footer_line,
        turned(FOOTER_END + 1.),
        window,
    );
    // Past the line at its bottom the card shows again, down to the frame.
    let mut under = fill(
        part(
            BORDER,
            FOOTER_END + 1.,
            WIDTH - BORDER * 2.,
            HEIGHT - BORDER - FOOTER_END - 1.,
        ),
        colors.quota_fill_bottom,
    );
    under.corner_radii = Corners {
        bottom_left: px(RADIUS - BORDER),
        bottom_right: px(RADIUS - BORDER),
        ..square
    };
    window.paint_quad(under);
    // The line along the top: the agent's color over the middle, fading to
    // the color of the card's top at both ends.
    let sheen = white().blend(agent.strip.opacity(1. - SHEEN_WHITE));
    let ends = colors
        .quota_fill
        .blend(agent.glow.opacity(TINT))
        .blend(white().opacity(END_WHITE));
    let from = half - SHEEN_REACH;
    let to = half + SHEEN_REACH;
    // Within the first point of the frame a rounded corner has already
    // turned, this far in from the side.
    let corner = RADIUS - (RADIUS * RADIUS - (RADIUS - BORDER) * (RADIUS - BORDER)).sqrt();
    band(corner, 0., from - corner, 1., ends.into(), window);
    band(from, 0., SHEEN_REACH, 1., horizontal(ends, sheen), window);
    band(half, 0., SHEEN_REACH, 1., horizontal(sheen, ends), window);
    band(to, 0., WIDTH - corner - to, 1., ends.into(), window);
    // The light the line throws under it: its own color for a point or two,
    // and under that the agent's color at its strongest.
    let near = ends.opacity(GLOW);
    let bright = sheen.opacity(GLOW);
    let mut first: PaintQuad = fill(
        part(BORDER, BORDER, half - BORDER, GLOW_HEIGHT),
        horizontal(near, bright),
    );
    let mut second: PaintQuad = fill(
        part(half, BORDER, half - BORDER, GLOW_HEIGHT),
        horizontal(bright, near),
    );
    first.corner_radii = Corners {
        top_left: px(RADIUS - BORDER),
        ..square
    };
    second.corner_radii = Corners {
        top_right: px(RADIUS - BORDER),
        ..square
    };
    window.paint_quad(first);
    window.paint_quad(second);
    // The agent's color at its strongest reaches further down, and as far
    // along the card as the line is bright.
    let band_height = GLOW_AGENT_HEIGHT / GLOW_BANDS as f32;
    for band in 0..GLOW_BANDS {
        let strength = GLOW_AGENT * (1. - (band as f32 + 0.5) / GLOW_BANDS as f32);
        let at = BORDER + GLOW_HEIGHT + band as f32 * band_height;
        let none = strong.opacity(0.);
        let some = strong.opacity(strength);
        let mut left = fill(
            part(BORDER, at, half - BORDER, band_height),
            horizontal(none, some),
        );
        let mut right = fill(
            part(half, at, half - BORDER, band_height),
            horizontal(some, none),
        );
        if band == 0 {
            left.corner_radii = Corners {
                top_left: px(RADIUS - BORDER),
                ..square
            };
            right.corner_radii = Corners {
                top_right: px(RADIUS - BORDER),
                ..square
            };
        }
        window.paint_quad(left);
        window.paint_quad(right);
    }
}

/// The agent's color at its strongest: the color of its strip with twice
/// the saturation, as far as that goes. It is what the line along the top of
/// the card, the light under it and the tile of the agent's mark are made
/// of.
fn saturated(color: Hsla) -> Hsla {
    Hsla {
        s: (color.s * 2.).min(1.),
        ..color
    }
}

/// How much of the agent's color is left over the card this far below its
/// top.
fn tint_at(y: f32) -> f32 {
    for step in 0..TINT_FADE.len() - 1 {
        let (from_y, from) = TINT_FADE[step];
        let (to_y, to) = TINT_FADE[step + 1];
        if y <= to_y {
            return from + (to - from) * ((y - from_y) / (to_y - from_y)).clamp(0., 1.);
        }
    }
    0.
}

/// A fill that runs from `from` at the top to `to` at the bottom.
fn vertical(from: Hsla, to: Hsla) -> gpui_kit::Background {
    linear_gradient(180., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
}
