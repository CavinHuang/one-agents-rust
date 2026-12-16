mod support;

use gpui_kit::test::{ClickOptions, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ElementId, Entity, MouseButton, TestAppContext, point, px,
};
use onerust_ui::{
    placeholder::Snapshot,
    shell::{AppShell, Route},
};

use support::DESKTOP;

/// The height of the title bar, which the card stands under.
const TITLE: f32 = 40.;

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

/// Open a window the size of the reference showing a shell driven by `data`.
fn open(cx: &mut TestAppContext, data: Snapshot) -> (AnyWindowHandle, Entity<AppShell>) {
    let (window, shell) = support::open_shell_with(cx, DESKTOP, data);
    (window.into(), shell)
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

/// Whether the card with the quota is up.
fn up(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> bool {
    shows(cx, shell, |shell| shell.quota_card().is_some())
}

/// Bring the card up with the agent's half of the capsule.
fn bring_up(cx: &mut TestAppContext, window: AnyWindowHandle, shell: &Entity<AppShell>) {
    click(cx, window, "title-agent");
    assert!(up(cx, shell));
}

#[gpui_kit::test]
fn a_press_on_either_half_of_the_capsule_brings_the_card_up_under_it(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("en");
    let (window, shell) = open(cx, Snapshot::sample());
    assert!(!up(cx, &shell));

    bring_up(cx, window, &shell);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Centred on the window, as the capsule is, a little under the title
        // bar: as the reference, 364.5 by 176.5. Its layer covers everything.
        let card = window.find("quota").bounds();
        assert!(near(card.center().x.as_f32(), 913.));
        assert!(near(card.origin.y.as_f32(), TITLE + 7.));
        assert!(near(card.size.width.as_f32(), 364.5));
        assert!(near(card.size.height.as_f32(), 176.5));
        let layer = window.find("quota-layer").bounds();
        assert_eq!(layer.size.width, px(1826.));
        assert_eq!(layer.size.height, px(1009.));

        // Where its parts stand, from the corner of the card: the agent's
        // tile, its name, the bar of the window and the band of the way to
        // the dashboard.
        let (x, y) = (card.origin.x.as_f32(), card.origin.y.as_f32());
        let tile = window.find("quota-tile").bounds();
        assert!(near(tile.origin.x.as_f32(), x + 20.));
        assert!(near(tile.origin.y.as_f32(), y + 20.75));
        assert!(near(tile.size.width.as_f32(), 30.));
        assert!(near(tile.size.height.as_f32(), 30.));
        let name = window.find("quota-name").bounds();
        assert!(near(name.origin.x.as_f32(), x + 62.));
        assert!(near(name.origin.y.as_f32(), y + 16.75));
        let running = window.find("quota-running").bounds();
        assert!(near(running.origin.x.as_f32(), x + 62.));
        assert!(near(running.origin.y.as_f32(), y + 39.35));
        let ready = window.find("quota-availability").bounds();
        assert!(near(ready.right().as_f32(), x + 364.5 - 19.));
        assert!(near(
            window.find("quota-window").bounds().origin.y.as_f32(),
            y + 81.45
        ));
        let bar = window.find("quota-bar").bounds();
        assert!(near(bar.origin.x.as_f32(), x + 20.));
        assert!(near(bar.right().as_f32(), x + 364.5 - 20.));
        assert!(near(bar.origin.y.as_f32(), y + 110.));
        assert!(near(bar.size.height.as_f32(), 3.5));
        let way = window.find("quota-dashboard").bounds();
        assert!(near(way.origin.y.as_f32(), y + 129.));
        assert!(near(way.bottom().as_f32(), y + 176.5));
        assert!(near(way.left().as_f32(), x));
    })
    .unwrap();

    // What it says: the agent and its session, how ready it is, the window
    // and when it resets, what is left, and the way out.
    let said = |cx: &mut TestAppContext, id: &'static str| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find(id).label().map(str::to_string)
        })
        .unwrap()
    };
    for (id, text) in [
        ("quota-tile", "Antigravity"),
        ("quota-name", "Antigravity"),
        ("quota-running", "Running for 1d0h"),
        ("quota-availability", "Plenty"),
        ("quota-window", "7d"),
        ("quota-resets", "4d9h · 12/15 08:41"),
        ("quota-left-label", "Left"),
        ("quota-left", "62"),
        ("quota-dashboard", "Open dashboard →"),
    ] {
        assert_eq!(said(cx, id).as_deref(), Some(text), "{id}");
    }

    // The quota's half of the capsule brings up a card too, and never a
    // second one beside the first.
    press(cx, window, "escape");
    assert!(!up(cx, &shell));
    click(cx, window, "title-quota");
    assert!(up(cx, &shell));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("quota").len(), 1);
        // The card hangs under the capsule, not over it.
        let capsule = window.find("title-session-group").bounds();
        assert!(capsule.bottom().as_f32() < window.find("quota").bounds().origin.y.as_f32());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_speaks_the_language_of_the_interface(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("zh-CN");
    let (window, shell) = open(cx, Snapshot::sample());
    bring_up(cx, window, &shell);

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let said = |id: &'static str| {
            window
                .find(id)
                .label()
                .map(str::to_string)
                .unwrap_or_else(|| panic!("no label on {id}"))
        };
        assert_eq!(said("quota-name"), "Antigravity");
        assert_eq!(said("quota-running"), "运行了 1d0h");
        assert_eq!(said("quota-availability"), "充足");
        assert_eq!(said("quota-window"), "7d");
        assert_eq!(said("quota-resets"), "4d9h · 12/15 08:41");
        assert_eq!(said("quota-left-label"), "剩余");
        assert_eq!(said("quota-left"), "62");
        assert_eq!(said("quota-dashboard"), "打开看板 →");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_says_how_ready_the_agent_is_by_what_is_left(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("en");
    let said = |cx: &mut TestAppContext, left: Option<u8>| {
        let mut data = Snapshot::sample();
        data.quota.remaining_percent = left;
        let (window, shell) = open(cx, data);
        bring_up(cx, window, &shell);
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            (
                window
                    .find("quota-availability")
                    .label()
                    .map(str::to_string),
                window.find("quota-left").label().map(str::to_string),
            )
        })
        .unwrap()
    };
    assert_eq!(
        said(cx, Some(41)),
        (Some("Plenty".into()), Some("41".into()))
    );
    assert_eq!(
        said(cx, Some(40)),
        (Some("Tight".into()), Some("40".into()))
    );
    assert_eq!(said(cx, Some(20)), (Some("Low".into()), Some("20".into())));
    // Nothing known: it says so, and there is no figure to show.
    assert_eq!(said(cx, None), (Some("Unknown".into()), Some("—".into())));
}

#[gpui_kit::test]
fn escape_and_a_press_outside_take_the_card_down_and_a_press_inside_keeps_it(
    cx: &mut TestAppContext,
) {
    let (window, shell) = open(cx, Snapshot::sample());
    let (inside, outside) = (point(px(180.), px(60.)), point(px(4.), px(600.)));
    let press_on = |cx: &mut TestAppContext, id: &'static str, at, button| {
        cx.update_window(window, |_, window, cx| {
            window.click_with_options(
                id,
                ClickOptions::new().with_button(button).with_offset(at),
                cx,
            )
        })
        .unwrap()
    };
    use MouseButton::{Left, Right};

    bring_up(cx, window, &shell);
    // On the card itself, where nothing is offered: with either button.
    press_on(cx, "quota", inside, Left);
    assert!(up(cx, &shell));
    press_on(cx, "quota", inside, Right);
    assert!(up(cx, &shell));

    press(cx, window, "escape");
    assert!(!up(cx, &shell));

    bring_up(cx, window, &shell);
    press_on(cx, "quota-layer", outside, Left);
    assert!(!up(cx, &shell));

    bring_up(cx, window, &shell);
    press_on(cx, "quota-layer", outside, Right);
    assert!(!up(cx, &shell));
}

#[gpui_kit::test]
fn a_press_outside_the_card_is_not_a_press_on_what_is_under_it(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, Snapshot::sample());

    // On the capsule again: that press takes the card down, and does not
    // bring it back up with it.
    bring_up(cx, window, &shell);
    click(cx, window, "title-agent");
    assert!(!up(cx, &shell));
    bring_up(cx, window, &shell);
    click(cx, window, "title-quota");
    assert!(!up(cx, &shell));

    // The right button on the card of a session: no menu comes up.
    bring_up(cx, window, &shell);
    cx.update_window(window, |_, window, cx| {
        window.right_click(numbered("session-card", 0), cx)
    })
    .unwrap();
    assert!(!up(cx, &shell));
    assert!(shows(cx, &shell, |shell| shell.menu().is_none()));
}

#[gpui_kit::test]
fn the_way_to_the_dashboard_opens_it_with_the_card_out_of_the_way(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, Snapshot::sample());
    bring_up(cx, window, &shell);

    click(cx, window, "quota-dashboard");
    assert!(!up(cx, &shell));
    assert_eq!(shows(cx, &shell, |shell| shell.route()), Route::Dashboard);
    // The capsule the card hangs under is not on that screen.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("title-agent").is_none());
        assert!(window.try_find("title-quota").is_none());
        assert!(window.try_find("quota-layer").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn other_keys_go_on_to_the_shell_and_what_they_open_takes_the_card_down(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = open(cx, Snapshot::sample());

    // A key that changes nothing the card shows still reaches the shell,
    // and the card stays up.
    let side = shows(cx, &shell, |shell| shell.sidebar().mode);
    bring_up(cx, window, &shell);
    press(cx, window, "cmd-b");
    assert_ne!(shows(cx, &shell, |shell| shell.sidebar().mode), side);
    assert!(up(cx, &shell));

    // The palette and the settings come up over the shell in its place.
    press(cx, window, "cmd-k");
    assert!(shows(cx, &shell, |shell| shell.palette().is_some()));
    assert!(!up(cx, &shell));
    press(cx, window, "cmd-k");
    press(cx, window, "cmd-,");
    assert!(shows(cx, &shell, |shell| shell.settings().is_some()));
    assert!(!up(cx, &shell));
    press(cx, window, "cmd-,");

    // So does the next screen.
    bring_up(cx, window, &shell);
    press(cx, window, "cmd-shift-m");
    assert_eq!(
        shows(cx, &shell, |shell| shell.route()),
        Route::MissionControl
    );
    assert!(!up(cx, &shell));
}

#[gpui_kit::test]
fn the_card_shows_the_session_that_has_the_focus_and_goes_down_when_another_one_gets_it(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let (window, shell) = open(cx, support::two_waiting_agents());
    let name = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find("quota-name").label().map(str::to_string)
        })
        .unwrap()
    };

    bring_up(cx, window, &shell);
    assert_eq!(name(cx).as_deref(), Some("Antigravity"));

    // To the next session that waits: the card showed the session that had
    // the focus, so it goes down with the change. Brought up again, it shows
    // the session that has the focus now.
    press(cx, window, "cmd-.");
    assert_eq!(shows(cx, &shell, |shell| shell.data().focused), (0, 2));
    assert!(!up(cx, &shell));
    bring_up(cx, window, &shell);
    assert_eq!(name(cx).as_deref(), Some("Builder"));

    // A session that has just been started has the focus.
    press(cx, window, "cmd-n");
    assert!(!up(cx, &shell));
}

#[gpui_kit::test]
fn while_the_session_waits_the_whole_capsule_brings_the_card_up(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, support::waiting_workspace());
    // The session's state has taken the quota's place in the capsule, so the
    // agent's half is all of it that is left.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("title-quota").is_none());
        let capsule = window.find("title-session-group").bounds();
        let agent = window.find("title-agent").bounds();
        assert!(near(agent.left().as_f32(), capsule.left().as_f32() + 1.));
        assert!(near(agent.right().as_f32(), capsule.right().as_f32() - 1.));
    })
    .unwrap();

    bring_up(cx, window, &shell);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // As in the reference: under the capsule, as wide as there.
        let card = window.find("quota").bounds();
        assert!(near(card.center().x.as_f32(), 913.));
        assert!(near(card.origin.y.as_f32(), TITLE + 7.));
    })
    .unwrap();
}
