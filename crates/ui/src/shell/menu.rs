//! A context menu: what can be done to the thing it was opened on, in groups
//! that stand apart. It opens where the pointer pressed and is kept inside
//! the window. The pointer or the arrow keys move over it, a click or Enter
//! chooses, and Escape or a press outside closes it. While it is up, nothing
//! behind it takes the keys.
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, Context, Corners, ElementId, EventEmitter, FontWeight,
    InteractiveElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, Render, Size,
    Styled, Subscription, TestSupportExt as _, Window, canvas, div, point, prelude::*, px, size,
};
use rust_i18n::t;

use super::widgets::{agent_mark, icon, label, paint_frame};
use crate::{placeholder::Agent, theme::shell_colors};

/// The menu's width and the radius of its corners. Its frame is drawn by
/// [`paint_frame`], a point wide.
const WIDTH: f32 = 217.;
const RADIUS: f32 = 8.;
/// What one line of the menu stands at, and the room over the first line and
/// under the last one.
const ROW: f32 = 34.;
const PAD_TOP: f32 = 4.;
const PAD_BOTTOM: f32 = 4.;
/// The rule between two groups: the room on either side of it, and how far
/// it stands from the frame at the sides.
const RULE_AROUND: f32 = 2.5;
const RULE_SIDE: f32 = 10.;
/// From the frame to the icon, the icon itself, and from it to the name; the
/// name's size.
const SIDE: f32 = 14.5;
const ICON: f32 = 14.;
const GAP: f32 = 8.2;
const LABEL: f32 = 13.;
/// The chevron at the end of a line that offers more beside the menu, and
/// how far it stands from the frame.
const CHEVRON: f32 = 10.5;
const END: f32 = 15.5;
/// The line under the pointer: how far it stands from the frame at the sides
/// and from the top of its line, the radius of its corners, and the lines
/// along its top and its bottom inside its frame, the lower one darker.
const BAR_SIDE: f32 = 5.;
const BAR_TOP: f32 = 2.5;
const BAR_RADIUS: f32 = 5.;
/// The menu the review offers beside the menu: the height of its title, and
/// the mark of an agent in it.
const TITLE: f32 = 28.;
const MARK: f32 = 14.;
/// The shadow the menu throws: how far it is moved down, how far it blurs
/// and how much of it shows at its darkest.
const SHADOW_X: f32 = 0.;
const SHADOW_Y: f32 = 5.;
const SHADOW_BLUR: f32 = 8.;

/// What a menu was opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The session at `session` in the project at `project`.
    Session { project: usize, session: usize },
    /// The project at `project`.
    Project { project: usize },
}

/// What choosing an entry of a menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    OpenInMatrix {
        project: usize,
        session: usize,
    },
    History {
        project: usize,
        session: usize,
    },
    Rename {
        project: usize,
        session: usize,
    },
    Parent {
        project: usize,
        session: usize,
        send: bool,
    },
    ShowDocument {
        project: usize,
        session: usize,
    },
    ReviewScope {
        project: usize,
        session: usize,
    },
    /// A review of a session by the agent at `reviewer`.
    Review {
        project: usize,
        session: usize,
        reviewer: usize,
    },
    HandOff {
        project: usize,
        session: usize,
    },
    Close {
        project: usize,
        session: usize,
    },
    CopyName {
        project: usize,
    },
    CopyPath {
        project: usize,
    },
    NewSession {
        project: usize,
    },
    Pin {
        project: usize,
    },
}

/// One thing a menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    OpenInMatrix,
    History,
    Rename,
    Document,
    Report,
    Parent,
    SendBack,
    Review,
    HandOff,
    Close,
    CopyName,
    CopyPath,
    NewSession,
    Pin,
}

impl Item {
    /// The groups of the menu of a session.
    const SESSION: &'static [&'static [Self]] = &[
        &[Self::Rename, Self::History],
        &[Self::Review, Self::HandOff],
        &[Self::Close],
    ];

    /// The one group of the menu of a project.
    const PROJECT: &'static [&'static [Self]] =
        &[&[Self::CopyName, Self::CopyPath, Self::NewSession, Self::Pin]];

    /// What it is called, the icon before it, whether the icon stands in the
    /// color of what it does, and whether it offers more beside the menu.
    fn face(self) -> (&'static str, IconName, bool, bool) {
        match self {
            Self::OpenInMatrix => ("matrix.open_in_slot", IconName::Split, false, false),
            Self::History => ("menu.history", IconName::RotateCcwClock, false, false),
            Self::Rename => ("menu.rename", IconName::Pencil, false, false),
            Self::Document => ("flow.doc", IconName::Activity, false, false),
            Self::Report => ("flow.report", IconName::BadgeCheck, false, false),
            Self::Parent => ("ui.source_session", IconName::RotateCcwClock, false, false),
            Self::SendBack => ("ui.return_feedback", IconName::Split, false, false),
            Self::Review => ("menu.review", IconName::BadgeCheck, true, true),
            Self::HandOff => ("menu.hand_off", IconName::Split, false, false),
            Self::Close => ("menu.close", IconName::X, false, false),
            Self::CopyName => ("menu.copy_name", IconName::Copy, false, false),
            Self::CopyPath => ("menu.copy_path", IconName::Folder, false, false),
            Self::NewSession => ("menu.new_session", IconName::SquarePen, false, false),
            Self::Pin => ("menu.pin", IconName::Pin, false, false),
        }
    }

    /// What choosing it does to `target`. The review is chosen in its own
    /// menu, so it has nothing to do here.
    fn action(self, target: Target) -> MenuAction {
        match (self, target) {
            (Self::OpenInMatrix, Target::Session { project, session }) => {
                MenuAction::OpenInMatrix { project, session }
            }
            (Self::History, Target::Session { project, session }) => {
                MenuAction::History { project, session }
            }
            (Self::Rename, Target::Session { project, session })
            | (
                Self::Report | Self::Document | Self::Parent | Self::SendBack,
                Target::Session { project, session },
            )
            | (Self::HandOff, Target::Session { project, session })
            | (Self::Close, Target::Session { project, session }) => match self {
                Self::Rename => MenuAction::Rename { project, session },
                Self::Document | Self::Report => MenuAction::ShowDocument { project, session },
                Self::Parent | Self::SendBack => MenuAction::Parent {
                    project,
                    session,
                    send: self == Self::SendBack,
                },
                Self::HandOff => MenuAction::HandOff { project, session },
                _ => MenuAction::Close { project, session },
            },
            (Self::CopyName, Target::Project { project }) => MenuAction::CopyName { project },
            (Self::CopyPath, Target::Project { project }) => MenuAction::CopyPath { project },
            (Self::NewSession, Target::Project { project }) => MenuAction::NewSession { project },
            (Self::Pin, Target::Project { project }) => MenuAction::Pin { project },
            // An entry is offered only for what it is about.
            _ => unreachable!("an entry is offered only for what it is about"),
        }
    }
}

/// One line of a menu: a thing it offers, or the rule between two groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Item(Item),
    Rule,
}

impl Line {
    /// How tall it is.
    fn height(self) -> f32 {
        match self {
            Self::Item(_) => ROW,
            Self::Rule => RULE_AROUND * 2. + 1.,
        }
    }
}

/// What the menu asks the shell for.
pub enum MenuEvent {
    /// An entry was chosen.
    Run(MenuAction),
    /// The menu is done.
    Close,
}

/// Where the line that offers the review stood on a frame, and where the
/// review's menu stood beside it.
#[derive(Debug, Clone, Copy)]
struct Offer {
    line: Bounds<Pixels>,
    review: Bounds<Pixels>,
}

/// The context menu while it is open. The shell creates it where the pointer
/// pressed and drops it when it closes.
pub struct Menu {
    pub(super) owner: Option<gpui_kit::AnyWindowHandle>,
    pub(super) pinned: bool,
    /// What it was opened on.
    target: Target,
    /// Its lines.
    lines: Vec<Line>,
    /// The agents that can review the session, when it is a session's.
    reviewers: Vec<Agent>,
    /// Where the pointer pressed: where the menu's corner was asked to stand.
    at: Point<Pixels>,
    /// The line under the pointer, or moved to by the keys, among the lines
    /// that offer something.
    highlighted: Option<usize>,
    /// Whether the review's own menu stands beside the menu, and the agent
    /// under the pointer in it.
    review_open: bool,
    reviewer: Option<usize>,
    /// Where the review was offered on the last frame, and where the menu
    /// stood on it.
    offered: Option<Offer>,
    stood: Option<Point<Pixels>>,
    /// Reads every keystroke before anything else does.
    _interceptor: Subscription,
}

impl EventEmitter<MenuEvent> for Menu {}

impl Menu {
    pub(super) fn for_shell(
        project: usize,
        session: usize,
        has_matrix: bool,
        at: Point<Pixels>,
        c: &mut Context<Self>,
    ) -> Self {
        Self::build(
            Target::Session { project, session },
            if has_matrix {
                &[
                    &[Item::Rename, Item::OpenInMatrix, Item::History],
                    &[Item::Close],
                ]
            } else {
                &[&[Item::Rename, Item::History], &[Item::Close]]
            },
            Vec::new(),
            at,
            c,
        )
    }
    /// The menu of the session at `session` in the project at `project`,
    /// opened with its corner at `at`, with the `reviewers` that can review
    /// the session.
    pub fn for_session(
        project: usize,
        session: usize,
        reviewers: Vec<Agent>,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::build(
            Target::Session { project, session },
            Item::SESSION,
            reviewers,
            at,
            cx,
        )
    }

    pub(super) fn with_source(mut self, kind: Option<crate::placeholder::Continuation>) -> Self {
        use crate::placeholder::Continuation;
        let items = match kind {
            Some(Continuation::Review) => &[Item::Report, Item::SendBack, Item::Parent][..],
            Some(_) => &[Item::Document, Item::Parent][..],
            None => return self,
        };
        let index = self.lines.len() - 2;
        self.lines.splice(
            index..index,
            std::iter::once(Line::Rule).chain(items.iter().copied().map(Line::Item)),
        );
        self
    }

    /// The menu of the project at `project`, opened with its corner at `at`.
    pub fn for_project(project: usize, at: Point<Pixels>, cx: &mut Context<Self>) -> Self {
        Self::build(
            Target::Project { project },
            Item::PROJECT,
            Vec::new(),
            at,
            cx,
        )
    }

    fn build(
        target: Target,
        groups: &[&[Item]],
        reviewers: Vec<Agent>,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut lines = Vec::new();
        for group in groups {
            if !lines.is_empty() {
                lines.push(Line::Rule);
            }
            lines.extend(group.iter().map(|item| Line::Item(*item)));
        }
        let menu = cx.entity().downgrade();
        let interceptor = cx.intercept_keystrokes(move |event, window, cx| {
            if let Some(menu) = menu.upgrade() {
                if menu
                    .read(cx)
                    .owner
                    .is_some_and(|owner| owner != window.window_handle())
                {
                    return;
                }
                let keystroke = &event.keystroke;
                if !keystroke.modifiers.modified() {
                    match keystroke.key.as_str() {
                        "escape" => menu.update(cx, |menu, cx| menu.close(cx)),
                        "down" => menu.update(cx, |menu, cx| menu.step(1, cx)),
                        "up" => menu.update(cx, |menu, cx| menu.step(-1, cx)),
                        "enter" => menu.update(cx, |menu, cx| menu.choose(cx)),
                        "right" => menu.update(cx, |menu, cx| menu.enter_review(cx)),
                        "left" => menu.update(cx, |menu, cx| menu.out_of_review(cx)),
                        _ => {}
                    }
                }
                // The keystroke is the menu's: nothing behind it runs on a
                // keystroke.
                cx.stop_propagation();
            }
        });
        Self {
            owner: None,
            pinned: false,
            target,
            lines,
            reviewers,
            at,
            highlighted: None,
            review_open: false,
            reviewer: None,
            offered: None,
            stood: None,
            _interceptor: interceptor,
        }
    }

    /// What it was opened on.
    pub fn target(&self) -> Target {
        self.target
    }

    /// How tall the menu is, frame included.
    fn height(&self) -> f32 {
        self.lines
            .iter()
            .fold(PAD_TOP + PAD_BOTTOM, |sum, line| sum + line.height())
    }

    /// How far down the menu the line at `index` stands, frame included.
    fn top_of(&self, index: usize) -> f32 {
        self.lines[..index]
            .iter()
            .fold(PAD_TOP, |sum, line| sum + line.height())
    }

    /// Where the line at `index` reached on the last frame: as wide as the
    /// menu leaves on either side of its frame.
    fn line_at(&self, index: usize) -> Option<Bounds<Pixels>> {
        let origin = self.stood?;
        Some(Bounds::new(
            point(origin.x + px(BAR_SIDE), origin.y + px(self.top_of(index))),
            size(px(WIDTH - BAR_SIDE * 2.), px(ROW)),
        ))
    }

    /// Where the menu stands with its corner asked to stand at `at`: moved
    /// back inside the window when it would run past its edge.
    fn origin(&self, room: Size<Pixels>) -> Point<Pixels> {
        point(
            self.at.x.min(room.width - px(WIDTH)).max(px(0.)),
            self.at.y.min(room.height - px(self.height())).max(px(0.)),
        )
    }

    /// How tall the review's menu is, frame included.
    fn review_height(&self) -> f32 {
        let title = if self.reviewers.is_empty() {
            TITLE + ROW
        } else {
            TITLE + (RULE_AROUND * 2. + 1.) + (self.reviewers.len() + 1) as f32 * ROW
        };
        PAD_TOP + title + PAD_BOTTOM
    }

    /// Where the line that offers the review stands, and where the review's
    /// menu stands from that line: beside the menu when the window has room
    /// for it there, and on the menu's other side otherwise.
    fn offer(&self, origin: Point<Pixels>, room: Size<Pixels>) -> Option<Offer> {
        let index = self
            .lines
            .iter()
            .position(|line| *line == Line::Item(Item::Review))?;
        let top = origin.y + px(self.top_of(index));
        let beside = origin.x + px(WIDTH);
        let left = if beside + px(WIDTH) <= room.width {
            beside
        } else {
            origin.x - px(WIDTH)
        };
        let height = px(self.review_height());
        Some(Offer {
            line: Bounds::new(point(origin.x, top), size(px(WIDTH), px(ROW))),
            review: Bounds::new(
                point(left, top.min(room.height - height).max(px(0.))),
                size(px(WIDTH), height),
            ),
        })
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(MenuEvent::Close);
    }

    /// The pointer came to stand on the line at `index`, or left it.
    fn point(&mut self, index: usize, on: bool, window: &Window, cx: &mut Context<Self>) {
        if on {
            self.highlighted = Some(index);
            self.review_open = self.lines[index] == Line::Item(Item::Review);
            self.reviewer = None;
        } else if self.highlighted == Some(index) {
            // After a key is pressed nothing counts as under the pointer
            // until it moves again, so a line the pointer is still on is not
            // left.
            if self
                .line_at(index)
                .is_some_and(|line| line.contains(&window.mouse_position()))
            {
                return;
            }
            // Leaving the line that offers the review for the review's own
            // menu keeps both as they are.
            let into_review = self.review_open
                && self
                    .offered
                    .is_some_and(|offered| offered.review.contains(&window.mouse_position()));
            if !into_review {
                self.highlighted = None;
                self.review_open = false;
            }
        }
        cx.notify();
    }

    /// The pointer left the review's menu, not for the line that offers it.
    fn left_review(&mut self, window: &Window, cx: &mut Context<Self>) {
        // As with a line of the menu: a key pressed while the pointer is
        // still on it does not take the pointer off it.
        if self
            .offered
            .is_some_and(|offered| offered.review.contains(&window.mouse_position()))
        {
            return;
        }
        let back = self
            .offered
            .is_some_and(|offered| offered.line.contains(&window.mouse_position()));
        if !back {
            self.highlighted = None;
            self.review_open = false;
        }
        self.reviewer = None;
        cx.notify();
    }

    /// An entry was clicked, or Enter was pressed on it: the review opens
    /// its own menu, and anything else runs.
    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        match self.lines[index] {
            // The review is chosen in its own menu; a click only opens it.
            Line::Item(Item::Review) => {
                self.highlighted = Some(index);
                self.review_open = true;
                self.reviewer = (!self.reviewers.is_empty()).then_some(0);
                cx.notify();
            }
            Line::Item(item) => cx.emit(MenuEvent::Run(item.action(self.target))),
            Line::Rule => {}
        }
    }

    /// Enter was pressed: in the review's menu while the keys are in it, and
    /// on the line the keys moved to otherwise.
    fn choose(&mut self, cx: &mut Context<Self>) {
        if let Some(reviewer) = self.reviewer {
            self.review_with(reviewer, cx);
        } else if let Some(index) = self.highlighted {
            // As a click on it: the review opens, anything else runs.
            self.pick(index, cx);
        }
    }

    /// A review by the agent at `reviewer` was chosen.
    fn review_with(&mut self, reviewer: usize, cx: &mut Context<Self>) {
        let Target::Session { project, session } = self.target else {
            unreachable!("only a session's menu offers a review");
        };
        if reviewer == self.reviewers.len() {
            cx.emit(MenuEvent::Run(MenuAction::ReviewScope { project, session }));
            return;
        }
        cx.emit(MenuEvent::Run(MenuAction::Review {
            project,
            session,
            reviewer,
        }));
    }

    /// Move `by` lines with the keys: among the agents of the review's menu
    /// while one of them is lit, and over the menu's lines otherwise.
    fn step(&mut self, by: i32, cx: &mut Context<Self>) {
        if let Some(current) = self.reviewer {
            let count = self.reviewers.len() as i32 + 1;
            self.reviewer = Some((current as i32 + by).rem_euclid(count) as usize);
        } else {
            let items: Vec<usize> = self
                .lines
                .iter()
                .enumerate()
                .filter(|(_, line)| matches!(line, Line::Item(_)))
                .map(|(index, _)| index)
                .collect();
            let Some(last) = items.len().checked_sub(1) else {
                return;
            };
            let at = self
                .highlighted
                .and_then(|current| items.iter().position(|index| *index == current));
            let next = match at {
                None if by > 0 => 0,
                None => last,
                Some(at) => (at as i32 + by).rem_euclid(items.len() as i32) as usize,
            };
            self.highlighted = items.get(next).copied();
            self.review_open = self
                .highlighted
                .is_some_and(|index| self.lines[index] == Line::Item(Item::Review));
            self.reviewer = None;
        }
        cx.notify();
    }

    /// The keys went into the review's menu.
    fn enter_review(&mut self, cx: &mut Context<Self>) {
        if self.review_open {
            self.reviewer = (!self.reviewers.is_empty()).then_some(0);
            cx.notify();
        }
    }

    /// The keys came back out of the review's menu, to the line that offers
    /// it.
    fn out_of_review(&mut self, cx: &mut Context<Self>) {
        if self.reviewer.take().is_some() {
            cx.notify();
        }
    }

    /// The menu, standing with its corner at `origin`.
    fn panel(&self, origin: Point<Pixels>, cx: &Context<Self>) -> AnyElement {
        div()
            .id("menu")
            .test_support()
            .absolute()
            .left(origin.x)
            .top(origin.y)
            .w(px(WIDTH))
            // A press inside the menu is not a press outside it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(surface(cx))
            .child(
                div()
                    .relative()
                    .pt(px(PAD_TOP))
                    .pb(px(PAD_BOTTOM))
                    .flex()
                    .flex_col()
                    .children(
                        self.lines
                            .iter()
                            .enumerate()
                            .map(|(index, line)| match line {
                                Line::Item(item) => self.line(index, *item, cx),
                                Line::Rule => rule(cx),
                            }),
                    ),
            )
            .into_any_element()
    }

    /// One line of the menu, which offers `item`.
    fn line(&self, index: usize, item: Item, cx: &Context<Self>) -> AnyElement {
        let colors = shell_colors(cx);
        let chosen = self.highlighted == Some(index);
        let (key, glyph, accent, more) = item.face();
        let name = if self.pinned && item == Item::Pin {
            super::workbench::tr("ui.unpin_project").into()
        } else {
            t!(key).to_string()
        };
        div()
            .id(numbered("menu-entry", index))
            .test_support()
            .aria_label(name.clone())
            .relative()
            .mx(px(BAR_SIDE))
            .h(px(ROW))
            .flex_shrink_0()
            .flex()
            .items_center()
            .pl(px(SIDE - BAR_SIDE))
            .pr(px(END - BAR_SIDE))
            .cursor_pointer()
            .when(chosen, |line| line.child(bar(cx)))
            .child(icon(
                glyph,
                ICON,
                if accent {
                    colors.menu_accent
                } else {
                    colors.menu_icon
                },
            ))
            .child(div().w(px(GAP)))
            .child(label(
                &name,
                LABEL,
                FontWeight::NORMAL,
                if chosen {
                    colors.menu_hover_text
                } else {
                    colors.menu_text
                },
            ))
            .child(div().flex_1())
            .when(more, |line| {
                line.child(icon(IconName::ChevronRight, CHEVRON, colors.menu_icon))
            })
            .on_hover(cx.listener(move |this, on, window, cx| this.point(index, *on, window, cx)))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(index, cx)))
            .into_any_element()
    }

    /// The review's menu, standing in `at`.
    fn review_menu(&self, at: Offer, cx: &Context<Self>) -> AnyElement {
        let colors = shell_colors(cx);
        let title = t!("menu.reviewers").to_string();
        let none = t!("menu.review_none").to_string();
        div()
            .id("menu-review")
            .test_support()
            .absolute()
            .left(at.review.origin.x)
            .top(at.review.origin.y)
            .w(at.review.size.width)
            .h(at.review.size.height)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_hover(cx.listener(|this, on: &bool, window, cx| {
                if !*on {
                    this.left_review(window, cx)
                }
            }))
            .child(surface(cx))
            .child(
                div()
                    .relative()
                    .pt(px(PAD_TOP))
                    .pb(px(PAD_BOTTOM))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(TITLE))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .pl(px(SIDE))
                            .pr(px(END))
                            .child(label(&title, 12., FontWeight::SEMIBOLD, colors.menu_icon)),
                    )
                    .when(self.reviewers.is_empty(), |menu| {
                        menu.child(
                            div()
                                .id("menu-review-none")
                                .test_support()
                                .aria_label(none.clone())
                                .h(px(ROW))
                                .flex()
                                .items_center()
                                .pl(px(SIDE))
                                .child(label(&none, LABEL, FontWeight::NORMAL, colors.menu_icon)),
                        )
                    })
                    .when(!self.reviewers.is_empty(), |menu| {
                        menu.child(rule(cx))
                            .children(
                                self.reviewers
                                    .iter()
                                    .enumerate()
                                    .map(|(index, agent)| self.reviewer(agent, index, cx)),
                            )
                            .child(
                                div()
                                    .id("review-scope")
                                    .test_support()
                                    .relative()
                                    .mx(px(BAR_SIDE))
                                    .h(px(ROW))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .pl(px(SIDE - BAR_SIDE))
                                    .cursor_pointer()
                                    .when(self.reviewer == Some(self.reviewers.len()), |line| {
                                        line.child(bar(cx))
                                    })
                                    .child(label(
                                        super::workbench::tr("ui.custom_scope"),
                                        12.,
                                        FontWeight::NORMAL,
                                        colors.menu_text,
                                    ))
                                    .on_hover(cx.listener(|s, on: &bool, _, c| {
                                        s.reviewer = on.then_some(s.reviewers.len());
                                        c.notify()
                                    }))
                                    .on_click(cx.listener(|s, _, _, c| {
                                        s.review_with(s.reviewers.len(), c)
                                    })),
                            )
                    }),
            )
            .into_any_element()
    }

    /// One agent that can review, in the review's menu.
    fn reviewer(&self, agent: &Agent, index: usize, cx: &Context<Self>) -> AnyElement {
        let colors = shell_colors(cx);
        let chosen = self.reviewer == Some(index);
        div()
            .id(numbered("menu-reviewer", index))
            .test_support()
            .aria_label(agent.name.clone())
            .relative()
            .mx(px(BAR_SIDE))
            .h(px(ROW))
            .flex_shrink_0()
            .flex()
            .items_center()
            .pl(px(SIDE - BAR_SIDE))
            .pr(px(END - BAR_SIDE))
            .cursor_pointer()
            .when(chosen, |line| line.child(bar(cx)))
            .child(agent_mark(agent, MARK))
            .child(div().w(px(GAP)))
            .child(label(
                &agent.name,
                LABEL,
                FontWeight::NORMAL,
                if chosen {
                    colors.menu_hover_text
                } else {
                    colors.menu_text
                },
            ))
            .child(div().flex_1())
            .child(label(
                super::workbench::tr("ui.plan_first"),
                10.,
                FontWeight::NORMAL,
                colors.menu_icon,
            ))
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                this.reviewer = on.then_some(index);
                cx.notify();
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.review_with(index, cx)))
            .into_any_element()
    }
}

/// Take the menu down on a press outside it, and keep the press from what is
/// under the menu.
fn leave(_: &mut Menu, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Menu>) {
    cx.emit(MenuEvent::Close);
    cx.stop_propagation();
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = window.bounds().size;
        let origin = self.origin(room);
        self.offered = self.offer(origin, room);
        self.stood = Some(origin);

        div()
            .id("menu-layer")
            .test_support()
            .absolute()
            .inset_0()
            // A press outside the menu closes it, and is the menu's: nothing
            // under the menu is pressed by it.
            .on_mouse_down(MouseButton::Left, cx.listener(leave))
            .on_mouse_down(MouseButton::Right, cx.listener(leave))
            .child(self.panel(origin, cx))
            .children(self.review_open.then(|| {
                let offered = self.offered.expect("only a session's menu offers a review");
                self.review_menu(offered, cx)
            }))
    }
}

/// The surface both menus are drawn on: the shadow they throw, then a frame
/// around their fill. What stands on them is painted after.
fn surface(cx: &App) -> AnyElement {
    let colors = shell_colors(cx);
    let frame = [colors.menu_fill, colors.menu_border, colors.menu_border];
    let shadow =
        BoxShadow::new(px(SHADOW_X), px(SHADOW_Y), colors.menu_shadow).blur_radius(px(SHADOW_BLUR));
    canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            window.paint_drop_shadows(
                bounds,
                Corners::all(px(RADIUS)),
                std::slice::from_ref(&shadow),
            );
            paint_frame(bounds, frame, RADIUS, window);
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// The line under the pointer: a fill in a frame, with a line along the top
/// inside the frame and a darker one along the bottom.
fn bar(cx: &App) -> AnyElement {
    let colors = shell_colors(cx);
    div()
        .id("menu-bar")
        .test_support()
        .absolute()
        .top(px(BAR_TOP))
        .bottom_0()
        .left_0()
        .right_0()
        .rounded(px(BAR_RADIUS))
        .border_1()
        .border_color(colors.menu_hover_border)
        .bg(colors.menu_hover_fill)
        .child(
            div()
                .absolute()
                .top(px(1.))
                .left(px(BAR_RADIUS))
                .right(px(BAR_RADIUS))
                .h(px(1.))
                .bg(colors.menu_hover_edge),
        )
        .child(
            div()
                .absolute()
                .bottom(px(1.))
                .left(px(BAR_RADIUS))
                .right(px(BAR_RADIUS))
                .h(px(1.))
                .bg(colors.menu_hover_under),
        )
        .into_any_element()
}

/// The rule between two groups.
fn rule(cx: &App) -> AnyElement {
    div()
        .mx(px(RULE_SIDE))
        .my(px(RULE_AROUND))
        .h(px(1.))
        .flex_shrink_0()
        .bg(shell_colors(cx).menu_rule)
        .into_any_element()
}

/// The id of the `n`th of a kind of element in the interface.
fn numbered(kind: &'static str, n: usize) -> ElementId {
    ElementId::NamedInteger(kind.into(), n as u64)
}
