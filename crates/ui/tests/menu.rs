mod support;

use gpui_kit::base::Root;
use gpui_kit::test::{ClickOptions, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementId, Entity, MouseButton, TestAppContext, point, px,
};
use onerust_ui::{
    placeholder::{self, Detection, Snapshot},
    shell::{
        AppShell,
        menu::{Menu, MenuAction, Target},
    },
};

use support::{DESKTOP, MINIMUM};

/// Whether a measurement in points lands on the expected value.
fn near(actual: f32, expected: f32) -> bool {
    // Layout snaps to device pixels, so a measurement is half a point off at
    // most.
    (actual - expected).abs() < 0.6
}

/// The `n`th of a kind of element in the interface.
fn numbered(kind: &str, index: usize) -> ElementId {
    ElementId::NamedInteger(kind.into(), index as u64)
}

fn entry(index: usize) -> ElementId {
    numbered("menu-entry", index)
}

/// Open a window the size of the reference showing a shell driven by `data`.
fn open(cx: &mut TestAppContext, data: Snapshot) -> (AnyWindowHandle, Entity<AppShell>) {
    let (window, shell) = support::open_shell_with(cx, DESKTOP, data);
    (window.into(), shell)
}

/// Press the right button on something in the window, as the user would.
fn right_press(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    cx.update_window(window, |_, window, cx| window.right_click(id, cx))
        .unwrap();
}

/// Click something in the window, as the user would.
fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    cx.update_window(window, |_, window, cx| window.click(id, cx))
        .unwrap();
}

/// Read the shell through its view.
fn shows<R>(
    cx: &mut TestAppContext,
    shell: &Entity<AppShell>,
    read: impl FnOnce(&AppShell) -> R,
) -> R {
    cx.update(|cx| read(shell.read(cx)))
}

/// Press keys in the window, as the user would.
fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(window, keys);
}

/// Rest the pointer on something, in a frame that was just drawn.
fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.hover(id, cx);
    })
    .unwrap();
}

/// Whether the menu is up.
fn up(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> bool {
    cx.update(|cx| shell.read(cx).menu().is_some())
}

/// The lines that are lit: where their bars stand, in a freshly drawn frame.
fn bars(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<(f32, f32, f32, f32)> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .find_all("menu-bar")
            .into_iter()
            .map(|bar| {
                let bounds = bar.bounds();
                (
                    bounds.origin.x.as_f32(),
                    bounds.origin.y.as_f32(),
                    bounds.size.width.as_f32(),
                    bounds.size.height.as_f32(),
                )
            })
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_right_button_on_a_session_opens_its_menu_where_the_pointer_pressed(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("en");
    let (window, shell) = open(cx, Snapshot::sample());
    right_press(cx, window, numbered("session-card", 0));
    assert!(up(cx, &shell));
    assert_eq!(
        cx.update(|cx| shell.read(cx).menu().unwrap().read(cx).target()),
        Target::Session {
            project: 0,
            session: 0
        }
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // With its corner where the pointer pressed: the middle of the card.
        let card = window.find(numbered("session-card", 0)).bounds();
        let menu = window.find("menu").bounds();
        assert!(near(
            menu.origin.x.as_f32(),
            card.origin.x.as_f32() + card.size.width.as_f32() / 2.
        ));
        assert!(near(
            menu.origin.y.as_f32(),
            card.origin.y.as_f32() + card.size.height.as_f32() / 2.
        ));
        // As the reference: 217 wide, five lines of 34 with a rule between
        // the second and the third and between the fourth and the fifth.
        assert!(near(menu.size.width.as_f32(), 217.));
        assert!(near(
            menu.size.height.as_f32(),
            4. + 5. * 34. + 2. * 6. + 4.
        ));
        let labels =
            [0, 1, 3, 4, 6].map(|index| window.find(entry(index)).label().map(str::to_string));
        assert_eq!(
            labels,
            [
                "Rename",
                "Prompt history",
                "Start a review",
                "Hand off to a new session…",
                "Close terminal",
            ]
            .map(|label| Some(label.to_string()))
        );
        // Nothing stands on the rules, and no line is lit until the pointer
        // comes to it.
        for rule in [2, 5] {
            assert!(window.try_find(entry(rule)).is_none());
        }
        assert!(window.find_all("menu-bar").is_empty());
        assert!(window.try_find("menu-review").is_none());
        // The first line stands a little under the top of the menu, as wide
        // as the menu leaves on either side of its frame.
        let first = window.find(entry(0)).bounds();
        assert!(near(first.origin.y.as_f32(), menu.origin.y.as_f32() + 4.));
        assert!(near(first.size.height.as_f32(), 34.));
        assert!(near(first.origin.x.as_f32(), menu.origin.x.as_f32() + 5.));
        assert!(near(first.right().as_f32(), menu.right().as_f32() - 5.));
        let third = window.find(entry(3)).bounds();
        assert!(near(third.origin.y.as_f32(), menu.origin.y.as_f32() + 78.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_right_button_on_a_project_opens_its_menu(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("en");
    let (window, shell) = open(cx, Snapshot::sample());
    right_press(cx, window, numbered("project-card", 0));
    assert!(up(cx, &shell));
    assert_eq!(
        cx.update(|cx| shell.read(cx).menu().unwrap().read(cx).target()),
        Target::Project { project: 0 }
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let menu = window.find("menu").bounds();
        // One group of four lines: no rule, and so no room for one.
        assert!(near(menu.size.width.as_f32(), 217.));
        assert!(near(menu.size.height.as_f32(), 4. + 4. * 34. + 4.));
        let labels =
            [0, 1, 2, 3].map(|index| window.find(entry(index)).label().map(str::to_string));
        assert_eq!(
            labels,
            [
                "Copy project name",
                "Copy path",
                "New session",
                "Pin project"
            ]
            .map(|label| Some(label.to_string()))
        );
        assert!(window.try_find(entry(4)).is_none());
        assert!(window.try_find("menu-review").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_menu_is_kept_inside_the_window(cx: &mut TestAppContext) {
    support::init(cx);
    let (far, near_edge) = (point(px(1900.), px(1000.)), point(px(12.), px(9.)));
    let opened = cx.update(|cx| {
        (
            cx.new(|cx| Menu::for_project(0, far, cx)),
            cx.new(|cx| Menu::for_project(0, near_edge, cx)),
        )
    });
    let show = |cx: &mut TestAppContext, menu: Entity<Menu>| {
        cx.open_window(MINIMUM, |window, cx| Root::new(menu, window, cx))
            .into()
    };
    let first = show(cx, opened.0.clone());
    cx.update_window(first, |_, window, cx| {
        window.render_frame(cx);
        // Asked to stand past the right and the bottom of the window, it is
        // moved back until it fits.
        let bounds = window.find("menu").bounds();
        assert!(near(bounds.right().as_f32(), 960.));
        assert!(near(bounds.bottom().as_f32(), 600.));
    })
    .unwrap();
    let second = show(cx, opened.1);
    cx.update_window(second, |_, window, cx| {
        window.render_frame(cx);
        // Where it fits, it stands where it was asked to.
        let bounds = window.find("menu").bounds();
        assert!(near(bounds.origin.x.as_f32(), 12.));
        assert!(near(bounds.origin.y.as_f32(), 9.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_and_a_press_outside_take_the_menu_down_and_a_press_inside_keeps_it(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let (window, shell) = open(cx, Snapshot::sample());
    right_press(cx, window, numbered("session-card", 0));

    // A press on the menu, on a rule where nothing is offered, is not a press
    // outside it.
    cx.update_window(window, |_, window, cx| {
        window.click_at("menu", point(px(100.), px(75.)), cx)
    })
    .unwrap();
    assert!(up(cx, &shell));

    press(cx, window, "escape");
    assert!(!up(cx, &shell));

    cx.update_window(window, |_, window, cx| {
        window.right_click(numbered("session-card", 0), cx)
    })
    .unwrap();
    assert!(up(cx, &shell));
    cx.update_window(window, |_, window, cx| {
        window.click_at("menu-layer", point(px(4.), px(4.)), cx)
    })
    .unwrap();
    assert!(!up(cx, &shell));

    cx.update_window(window, |_, window, cx| {
        window.right_click(numbered("session-card", 0), cx)
    })
    .unwrap();
    assert!(up(cx, &shell));
    cx.update_window(window, |_, window, cx| {
        window.click_with_options(
            "menu-layer",
            ClickOptions::new()
                .with_button(MouseButton::Right)
                .with_offset(point(px(4.), px(4.))),
            cx,
        )
    })
    .unwrap();
    assert!(!up(cx, &shell));

    // The right button on something else is a press outside too: it takes
    // the menu down and opens nothing.
    cx.update_window(window, |_, window, cx| {
        window.right_click(numbered("session-card", 0), cx)
    })
    .unwrap();
    cx.update_window(window, |_, window, cx| {
        window.right_click(numbered("project-card", 0), cx)
    })
    .unwrap();
    assert!(!up(cx, &shell));
}

#[gpui_kit::test]
fn the_pointer_lights_the_line_it_is_on(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, Snapshot::sample());
    right_press(cx, window, numbered("session-card", 0));

    // Nothing is lit, then the line under the pointer and nothing else.
    assert!(bars(cx, window).is_empty());
    hover(cx, window, entry(1));
    let lit = bars(cx, window);
    assert_eq!(lit.len(), 1);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let line = window.find(entry(1)).bounds();
        let menu = window.find("menu").bounds();
        // The lit line reaches as far as its line at the sides, a little
        // under its top and to its bottom.
        assert!(near(lit[0].0, line.origin.x.as_f32()));
        assert!(near(lit[0].1, line.origin.y.as_f32() + 2.5));
        assert!(near(lit[0].2, line.size.width.as_f32()));
        assert!(near(lit[0].3, 34. - 2.5));
        assert!(window.find(entry(1)).visible());
        assert!(near(menu.size.height.as_f32(), 190.));
    })
    .unwrap();

    hover(cx, window, entry(4));
    let lit = bars(cx, window);
    assert_eq!(lit.len(), 1);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(near(
            lit[0].1,
            window.find(entry(4)).bounds().origin.y.as_f32() + 2.5
        ));
    })
    .unwrap();

    // A line that offers nothing more does not open the review.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("menu-review").is_none());
    })
    .unwrap();
    assert!(up(cx, &shell));
}

#[gpui_kit::test]
fn the_review_offers_the_agents_that_can_review_beside_the_menu(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, Snapshot::sample());
    right_press(cx, window, numbered("session-card", 0));

    // The pointer on the line that offers the review opens its own menu,
    // beside the menu and from that line.
    hover(cx, window, entry(3));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let menu = window.find("menu").bounds();
        let line = window.find(entry(3)).bounds();
        let review = window.find("menu-review").bounds();
        assert!(near(review.origin.x.as_f32(), menu.right().as_f32()));
        assert!(near(review.origin.y.as_f32(), line.origin.y.as_f32()));
        assert!(near(review.size.width.as_f32(), 217.));
        assert!(review.right().as_f32() < 1826.);
    })
    .unwrap();

    // Every agent that is installed, other than the one the session runs.
    let own = shows(cx, &shell, |shell| {
        shell.data().projects[0].sessions[0].agent.name.clone()
    });
    let expected: Vec<String> = shows(cx, &shell, |shell| {
        shell
            .data()
            .agents
            .iter()
            .zip(placeholder::detections())
            .filter(|(agent, found)| {
                agent.name != own && matches!(found, Detection::Installed { .. })
            })
            .map(|(agent, _)| agent.name.clone())
            .collect()
    });
    assert!(expected.len() >= 2);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for (index, name) in expected.iter().enumerate() {
            assert_eq!(
                window.find(numbered("menu-reviewer", index)).label(),
                Some(name.as_str())
            );
        }
        assert!(
            window
                .try_find(numbered("menu-reviewer", expected.len()))
                .is_none()
        );
        assert!(window.try_find("menu-review-none").is_none());
    })
    .unwrap();
    assert_eq!(bars(cx, window).len(), 1);

    // The pointer goes into the review's menu: the line that offers it stays
    // lit, and the agent under the pointer is lit too.
    let last = expected.len() - 1;
    hover(cx, window, numbered("menu-reviewer", last));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("menu-review").visible());
    })
    .unwrap();
    let lit = bars(cx, window);
    assert_eq!(lit.len(), 2);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let line = window.find(entry(3)).bounds();
        let agent = window.find(numbered("menu-reviewer", last)).bounds();
        assert!(
            lit.iter()
                .any(|bar| near(bar.1, line.origin.y.as_f32() + 2.5))
        );
        assert!(
            lit.iter()
                .any(|bar| near(bar.1, agent.origin.y.as_f32() + 2.5))
        );
    })
    .unwrap();

    // Choosing one tells the shell which agent reviews which session, and
    // the menu is out of the way.
    cx.update_window(window, |_, window, cx| {
        window.click(numbered("menu-reviewer", last), cx)
    })
    .unwrap();
    assert!(!up(cx, &shell));
    assert_eq!(
        shows(cx, &shell, |shell| shell.last_menu_action()),
        Some(MenuAction::Review {
            project: 0,
            session: 0,
            reviewer: last,
        })
    );
}

#[gpui_kit::test]
fn the_pointer_on_another_line_closes_the_review_and_a_line_tells_the_shell_what_was_chosen(
    cx: &mut TestAppContext,
) {
    let data = support::two_waiting_agents();
    let sessions = data.projects[0].sessions.len();
    let (window, shell) = open(cx, data);
    right_press(cx, window, numbered("session-card", sessions - 1));
    hover(cx, window, entry(3));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("menu-review").visible());
    })
    .unwrap();

    // The pointer on the line under it: the review's menu is gone.
    hover(cx, window, entry(4));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("menu-review").is_none());
    })
    .unwrap();

    // The line is chosen: the menu closes and the shell is told what, and of
    // which session.
    cx.update_window(window, |_, window, cx| window.click(entry(4), cx))
        .unwrap();
    assert!(!up(cx, &shell));
    assert_eq!(
        shows(cx, &shell, |shell| shell.last_menu_action()),
        Some(MenuAction::HandOff {
            project: 0,
            session: sessions - 1,
        })
    );

    click(cx, window, "panel-close");
    right_press(cx, window, numbered("session-card", 1));
    click(cx, window, entry(6));
    assert!(!up(cx, &shell));
    assert_eq!(
        shows(cx, &shell, |shell| shell.last_menu_action()),
        Some(MenuAction::Close {
            project: 0,
            session: 1,
        })
    );

    // And from a project's menu.
    right_press(cx, window, numbered("project-card", 0));
    click(cx, window, entry(3));
    assert_eq!(
        shows(cx, &shell, |shell| shell.last_menu_action()),
        Some(MenuAction::Pin { project: 0 })
    );
    assert!(!up(cx, &shell));
}

#[gpui_kit::test]
fn the_keys_move_over_the_menu_and_nothing_behind_it_takes_them(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("en");
    let (window, shell) = open(cx, Snapshot::sample());
    let side = shows(cx, &shell, |shell| shell.sidebar().mode);
    cx.update_window(window, |_, window, cx| {
        window.right_click(numbered("session-card", 0), cx)
    })
    .unwrap();

    // While the menu is up the shell's shortcuts do not run.
    press(cx, window, "cmd-k");
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
    press(cx, window, "cmd-b");
    assert_eq!(shows(cx, &shell, |shell| shell.sidebar().mode), side);

    // Down moves over the lines, skipping the rules, and opens the review on
    // the line that offers it.
    let top_of = |cx: &mut TestAppContext, index: usize| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find(entry(index)).bounds().origin.y.as_f32()
        })
        .unwrap()
    };
    let lit_at = |cx: &mut TestAppContext, index: usize| {
        let top = top_of(cx, index);
        bars(cx, window).iter().any(|bar| near(bar.1, top + 2.5))
    };
    press(cx, window, "down");
    assert!(lit_at(cx, 0));
    press(cx, window, "down");
    assert!(lit_at(cx, 1) && !lit_at(cx, 0));
    press(cx, window, "down");
    assert!(lit_at(cx, 3) && !lit_at(cx, 1));
    // The review's menu stands open from its line, with nothing lit in it.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("menu-review").visible());
    })
    .unwrap();
    assert_eq!(bars(cx, window).len(), 1);
    // On down the menu: the review's menu goes with it.
    press(cx, window, "down");
    assert!(lit_at(cx, 4));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("menu-review").is_none());
    })
    .unwrap();
    press(cx, window, "down");
    assert!(lit_at(cx, 6));
    // Round the end, back to the first.
    press(cx, window, "down");
    assert!(lit_at(cx, 0));
    press(cx, window, "up");
    assert!(lit_at(cx, 6));

    // The keys go into the review's menu and come back out of it.
    press(cx, window, "up");
    press(cx, window, "up");
    assert!(lit_at(cx, 3));
    let agents = cx.update(|cx| shell.read(cx).data().agents.len());
    assert!(agents >= 2);
    press(cx, window, "right");
    assert_eq!(bars(cx, window).len(), 2);
    press(cx, window, "down");
    assert_eq!(bars(cx, window).len(), 2);
    press(cx, window, "left");
    assert_eq!(bars(cx, window).len(), 1);
    assert!(lit_at(cx, 3));

    // Enter on a line chooses it.
    press(cx, window, "down");
    assert!(lit_at(cx, 4));
    press(cx, window, "enter");
    assert!(!up(cx, &shell));
    assert_eq!(
        shows(cx, &shell, |shell| shell.last_menu_action()),
        Some(MenuAction::HandOff {
            project: 0,
            session: 0,
        })
    );
    // Dismiss the handoff form before returning to the shell.
    press(cx, window, "escape");
    press(cx, window, "cmd-k");
    assert!(shows(cx, &shell, |shell| shell.palette().is_some()));
}

#[gpui_kit::test]
fn enter_in_the_review_menu_chooses_the_agent_under_the_keys(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, Snapshot::sample());
    right_press(cx, window, numbered("session-card", 0));
    for _ in 0..3 {
        press(cx, window, "down");
    }
    press(cx, window, "right");
    assert_eq!(bars(cx, window).len(), 2);
    press(cx, window, "enter");
    assert!(!up(cx, &shell));
    assert_eq!(
        shows(cx, &shell, |shell| shell.last_menu_action()),
        Some(MenuAction::Review {
            project: 0,
            session: 0,
            reviewer: 0,
        })
    );
}

#[gpui_kit::test]
fn without_an_agent_to_review_the_review_says_so(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("en");
    // A machine where the only agent known is the one the session runs: what
    // the sample says is installed of it stays with it, as it is found first.
    let mut data = Snapshot::sample();
    data.agents.truncate(1);
    let (window, shell) = open(cx, data);
    right_press(cx, window, numbered("session-card", 0));

    hover(cx, window, entry(3));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("menu-review").visible());
        assert_eq!(
            window.find("menu-review-none").label(),
            Some("No agent can review yet")
        );
        assert!(window.try_find(numbered("menu-reviewer", 0)).is_none());
    })
    .unwrap();

    // The keys find no agent in it, and Enter there chooses nothing.
    assert_eq!(bars(cx, window).len(), 1);
    press(cx, window, "enter");
    assert!(up(cx, &shell));
    assert_eq!(shows(cx, &shell, |shell| shell.last_menu_action()), None);
}

#[gpui_kit::test]
fn a_key_pressed_while_the_pointer_rests_on_a_line_keeps_it_lit(cx: &mut TestAppContext) {
    let (window, _shell) = open(cx, Snapshot::sample());
    right_press(cx, window, numbered("session-card", 0));

    // The pointer on the line that offers the review, then a key: the line
    // stays lit, the review's menu stays open, and the key goes into it.
    hover(cx, window, entry(3));
    press(cx, window, "right");
    assert_eq!(bars(cx, window).len(), 2);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("menu-review").visible());
    })
    .unwrap();
    press(cx, window, "left");
    assert_eq!(bars(cx, window).len(), 1);

    // The same on a line that offers nothing more.
    hover(cx, window, entry(4));
    press(cx, window, "right");
    let lit = bars(cx, window);
    assert_eq!(lit.len(), 1);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(near(
            lit[0].1,
            window.find(entry(4)).bounds().origin.y.as_f32() + 2.5
        ));
    })
    .unwrap();
}
