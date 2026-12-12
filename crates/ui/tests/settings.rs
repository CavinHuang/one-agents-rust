mod support;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ElementId, Entity, ScrollDelta, TestAppContext, Window,
    point, px,
};
use onerust_ui::{
    placeholder::{Detection, SHELL},
    shell::{
        AppShell, Preset, Route, SidebarMode,
        prefs::{EdgeStrips, Locale, Prefs, Proxy},
        settings::{HEIGHT, Tab, WIDTH},
    },
};

use support::{DESKTOP, MINIMUM};

/// Whether a measurement in points lands on the expected value.
fn near(actual: f32, expected: f32) -> bool {
    // Layout snaps to device pixels, so a measurement is half a point off at most.
    (actual - expected).abs() < 0.6
}

/// The tab of the column at `index`, and the `n`th of a kind of control.
fn tab(index: u64) -> ElementId {
    ElementId::NamedInteger("settings-tab".into(), index)
}

fn numbered(kind: &str, index: usize) -> ElementId {
    ElementId::NamedInteger(kind.into(), index as u64)
}

/// Press keys in the window, as the user would.
fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(window, keys);
}

/// Bring the settings up with their key, in English. The language is one for
/// the whole process and everything in the settings moves with it, so a test
/// holds [`support::lock_language`] for its whole run before this is called.
fn open(cx: &mut TestAppContext, window: AnyWindowHandle) {
    assert!(
        support::language_locked(),
        "hold the language lock for the whole test"
    );
    onerust_ui::set_locale("en");
    press(cx, window, "cmd-,");
}

/// Draw a frame of the window.
fn draw(window: &mut Window, cx: &mut App) {
    window.render_frame(cx);
}

/// What the shell shows, read through its view.
fn shows<R>(
    cx: &mut TestAppContext,
    shell: &Entity<AppShell>,
    read: impl FnOnce(&AppShell) -> R,
) -> R {
    cx.update(|cx| read(shell.read(cx)))
}

/// Whether the settings are up.
fn up(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> bool {
    shows(cx, shell, |shell| shell.settings().is_some())
}

/// The choices the shell keeps.
fn prefs(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> Prefs {
    shows(cx, shell, |shell| shell.prefs())
}

/// The settings while they are up, read through their view.
fn in_settings<R>(
    cx: &mut TestAppContext,
    shell: &Entity<AppShell>,
    read: impl FnOnce(&onerust_ui::shell::settings::Settings) -> R,
) -> R {
    cx.update(|cx| {
        read(
            shell
                .read(cx)
                .settings()
                .expect("the settings are up")
                .read(cx),
        )
    })
}

/// Click a control of the settings, in a frame that was just drawn.
fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    cx.update_window(window, |_, window, cx| {
        draw(window, cx);
        window.click(id, cx);
    })
    .unwrap();
}

/// Show `tab` of the settings.
fn show(cx: &mut TestAppContext, window: AnyWindowHandle, tab: Tab) {
    click(cx, window, self::tab(tab as u64));
}

/// Turn the wheel over the sections, down by `down` points, in a frame that
/// was just drawn.
fn scroll(cx: &mut TestAppContext, window: AnyWindowHandle, down: f32) {
    cx.update_window(window, |_, window, cx| {
        draw(window, cx);
        window.scroll(
            "settings-sections",
            ScrollDelta::Pixels(point(px(0.), px(down))),
            cx,
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn command_comma_brings_the_settings_up_and_takes_them_down(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    assert!(!up(cx, &shell));

    open(cx, window.into());
    assert!(up(cx, &shell));

    // While they are up, the shell behind them does not take its keys.
    press(cx, window.into(), "cmd-k");
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
    press(cx, window.into(), "cmd-b");
    assert_eq!(
        shows(cx, &shell, |shell| shell.sidebar().mode),
        SidebarMode::Full
    );

    // The same key takes them down.
    press(cx, window.into(), "cmd-,");
    assert!(!up(cx, &shell));

    // The shell has the focus again: its key works at once.
    press(cx, window.into(), "cmd-k");
    assert!(shows(cx, &shell, |shell| shell.palette().is_some()));
}

#[gpui_kit::test]
fn escape_and_the_close_control_take_the_settings_down(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);

    open(cx, window.into());
    press(cx, window.into(), "escape");
    assert!(!up(cx, &shell));

    open(cx, window.into());
    click(cx, window.into(), "settings-close");
    assert!(!up(cx, &shell));
}

#[gpui_kit::test]
fn a_click_outside_closes_the_settings_and_a_press_inside_keeps_them(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    // A press on the dialog is not a press outside it, wherever on it falls.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        window.click_at("settings", point(px(30.), px(30.)), cx);
        window.click_at("settings", point(px(500.), px(400.)), cx);
    })
    .unwrap();
    assert!(up(cx, &shell));

    // A press on what is behind the dialog closes it.
    cx.update_window(window.into(), |_, window, cx| {
        window.click_at("settings-layer", point(px(20.), px(20.)), cx)
    })
    .unwrap();
    assert!(!up(cx, &shell));
}

#[gpui_kit::test]
fn the_dialog_keeps_the_reference_measures(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        // As large as in the reference, and centred on the window.
        let dialog = window.find("settings").bounds();
        assert!(near(dialog.origin.x.as_f32(), (1826. - WIDTH) / 2.));
        assert!(near(dialog.origin.y.as_f32(), (1009. - HEIGHT) / 2.));
        assert!(near(dialog.size.width.as_f32(), WIDTH));
        assert!(near(dialog.size.height.as_f32(), HEIGHT));

        // The column of tabs, the band over the sections and their window.
        let column = window.find("settings-column").bounds();
        assert!(near(
            column.origin.x.as_f32(),
            dialog.origin.x.as_f32() + 1.
        ));
        assert!(near(column.size.width.as_f32(), 191.));
        assert!(near(column.size.height.as_f32(), HEIGHT - 2.));
        let header = window.find("settings-header").bounds();
        assert!(near(
            header.origin.y.as_f32(),
            dialog.origin.y.as_f32() + 1.
        ));
        assert!(near(header.size.height.as_f32(), 79.));
        let sections = window.find("settings-sections").bounds();
        assert!(near(
            sections.origin.x.as_f32(),
            dialog.origin.x.as_f32() + 1. + 191. + 1.
        ));
        assert!(near(sections.size.width.as_f32(), WIDTH - 2. - 191. - 1.));
        assert!(near(
            sections.origin.y.as_f32(),
            dialog.origin.y.as_f32() + 1. + 79. + 1.43 + 1.
        ));
        assert!(near(
            sections.bottom().as_f32(),
            dialog.bottom().as_f32() - 1.
        ));
    })
    .unwrap();
}

#[gpui_kit::test]
fn in_a_small_window_the_dialog_keeps_its_width_and_leaves_a_margin(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell(cx, MINIMUM);
    open(cx, window.into());

    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        // 880 of the 928 it may take, so centred; as tall as the window
        // leaves it, a margin over and under.
        let dialog = window.find("settings").bounds();
        assert!(near(dialog.origin.x.as_f32(), (960. - WIDTH) / 2.));
        assert!(near(dialog.origin.y.as_f32(), 16.));
        assert!(near(dialog.size.width.as_f32(), WIDTH));
        assert!(near(dialog.size.height.as_f32(), 600. - 32.));
        // The column and the band keep their measures.
        assert!(near(
            window.find("settings-column").bounds().size.width.as_f32(),
            191.
        ));
        assert!(near(
            window.find("settings-header").bounds().size.height.as_f32(),
            79.
        ));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_tabs_switch_what_is_shown_and_start_the_sections_from_the_top(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    assert_eq!(
        in_settings(cx, &shell, |settings| settings.tab()),
        Tab::Appearance
    );
    // Only the tab about looks has the way back to the defaults.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.find("settings-reset").visible());
        assert_eq!(window.find(tab(0)).label(), Some("Appearance"));
        assert_eq!(window.find(tab(1)).label(), Some("General"));
        assert_eq!(window.find(tab(2)).label(), Some("Agents"));
    })
    .unwrap();

    // The sections scroll, and stop where their end comes into view.
    scroll(cx, window.into(), 5000.);
    let scrolled = in_settings(cx, &shell, |settings| settings.offset());
    assert!(scrolled > 0.);

    // Another tab is shown from its top, with what is its own.
    show(cx, window.into(), Tab::General);
    assert_eq!(
        in_settings(cx, &shell, |settings| settings.tab()),
        Tab::General
    );
    assert_eq!(in_settings(cx, &shell, |settings| settings.offset()), 0.);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.try_find("settings-reset").is_none());
        assert!(window.find("settings-restore").visible());
    })
    .unwrap();

    show(cx, window.into(), Tab::Agents);
    assert_eq!(
        in_settings(cx, &shell, |settings| settings.tab()),
        Tab::Agents
    );
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.try_find("settings-reset").is_none());
        assert!(window.find("settings-agents-footer").visible());
    })
    .unwrap();

    // The first tab again, from its top too.
    show(cx, window.into(), Tab::Appearance);
    assert_eq!(
        in_settings(cx, &shell, |settings| settings.tab()),
        Tab::Appearance
    );
    assert_eq!(in_settings(cx, &shell, |settings| settings.offset()), 0.);
}

#[gpui_kit::test]
fn the_sections_scroll_no_further_than_their_end_and_leave_the_scene_alone(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    show(cx, window.into(), Tab::General);
    let scene = shows(cx, &shell, |shell| shell.backdrop().preset());

    // Up is no further than the top.
    scroll(cx, window.into(), -5000.);
    assert_eq!(in_settings(cx, &shell, |settings| settings.offset()), 0.);

    // Down stops where the end of the last section comes into view, however
    // far the wheel is turned.
    scroll(cx, window.into(), 2000.);
    let end = in_settings(cx, &shell, |settings| settings.offset());
    assert!(end > 0.);
    scroll(cx, window.into(), 2000.);
    assert_eq!(in_settings(cx, &shell, |settings| settings.offset()), end);

    // What is under the last of the buttons about the system: the line of
    // the data folder, the end of its card and the room under it.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        let last = window.find("settings-onboarding").bounds();
        let sections = window.find("settings-sections").bounds();
        let under = sections.bottom().as_f32() - last.bottom().as_f32();
        assert!(
            (36.5..=47.5).contains(&under),
            "under the last button: {under}"
        );
    })
    .unwrap();

    // Scrolling changes nothing about what is chosen.
    assert_eq!(shows(cx, &shell, |shell| shell.backdrop().preset()), scene);
}

#[gpui_kit::test]
fn the_language_chips_switch_the_language_of_the_whole_interface(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    show(cx, window.into(), Tab::General);
    assert_eq!(prefs(cx, &shell).locale, Locale::En);

    click(cx, window.into(), "settings-locale-zh-cn");
    assert_eq!(prefs(cx, &shell).locale, Locale::ZhCn);
    assert_eq!(Locale::current(), Locale::ZhCn);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        // The column says it in the language chosen.
        assert_eq!(window.find(tab(0)).label(), Some("外观"));
        assert_eq!(window.find(tab(1)).label(), Some("通用"));
    })
    .unwrap();

    // And back.
    click(cx, window.into(), "settings-locale-en");
    assert_eq!(prefs(cx, &shell).locale, Locale::En);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(window.find(tab(0)).label(), Some("Appearance"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_scenes_change_the_backdrop_and_the_still_switch_freezes_it(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    let first = shows(cx, &shell, |shell| shell.backdrop().preset());
    assert_ne!(first, Preset::Starfall);

    click(
        cx,
        window.into(),
        numbered("settings-scene", Preset::Starfall as usize),
    );
    assert_eq!(
        shows(cx, &shell, |shell| shell.backdrop().preset()),
        Preset::Starfall
    );
    assert_eq!(prefs(cx, &shell).scene, Preset::Starfall);

    // The chip for no scene at all is one of them.
    click(
        cx,
        window.into(),
        numbered("settings-scene", Preset::Off as usize),
    );
    assert_eq!(
        shows(cx, &shell, |shell| shell.backdrop().preset()),
        Preset::Off
    );

    // The switch keeps the frame that is showing, and lets it go again.
    let still = shows(cx, &shell, |shell| shell.backdrop().eco());
    click(cx, window.into(), "settings-still");
    assert_eq!(shows(cx, &shell, |shell| shell.backdrop().eco()), !still);
    click(cx, window.into(), "settings-still");
    assert_eq!(shows(cx, &shell, |shell| shell.backdrop().eco()), still);
}

#[gpui_kit::test]
fn the_strips_at_the_edge_follow_their_segments(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    // Two agents with sessions, and one of each of them waiting for the user.
    let (window, shell) = support::open_shell_with(cx, DESKTOP, support::two_waiting_agents());
    open(cx, window.into());
    show(cx, window.into(), Tab::General);
    assert_eq!(prefs(cx, &shell).edge_strips, EdgeStrips::Waiting);

    // Where the choice begins, only the sessions that wait have a strip: one
    // for each of the two agents.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.find("edge-strips").visible());
        assert!(window.find(numbered("edge-strip", 0)).visible());
        assert!(window.find(numbered("edge-strip", 1)).visible());
        assert!(window.try_find(numbered("edge-strip", 2)).is_none());
    })
    .unwrap();

    // Every session has one.
    click(
        cx,
        window.into(),
        numbered("settings-strips", EdgeStrips::All as usize),
    );
    assert_eq!(prefs(cx, &shell).edge_strips, EdgeStrips::All);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.find("edge-strips").visible());
        assert!(window.find(numbered("edge-strip", 1)).visible());
    })
    .unwrap();

    // None at all.
    click(
        cx,
        window.into(),
        numbered("settings-strips", EdgeStrips::None as usize),
    );
    assert_eq!(prefs(cx, &shell).edge_strips, EdgeStrips::None);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.try_find("edge-strips").is_none());
    })
    .unwrap();

    // And back.
    click(
        cx,
        window.into(),
        numbered("settings-strips", EdgeStrips::Waiting as usize),
    );
    assert_eq!(prefs(cx, &shell).edge_strips, EdgeStrips::Waiting);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.find("edge-strips").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switches_turn_what_they_stand_for(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    show(cx, window.into(), Tab::General);
    let before = prefs(cx, &shell);
    assert!(before.restore_workspace && before.copy_on_select && before.enhanced_shell);
    assert!(!before.proxy_for_shell);

    click(cx, window.into(), "settings-restore");
    click(cx, window.into(), "settings-copy");
    click(cx, window.into(), "settings-shell");
    scroll(cx, window.into(), 5000.);
    click(cx, window.into(), "settings-proxy-shell");
    let after = prefs(cx, &shell);
    assert!(!after.restore_workspace);
    assert!(!after.copy_on_select);
    assert!(!after.enhanced_shell);
    assert!(after.proxy_for_shell);
    // Nothing else moved.
    assert_eq!(
        (
            after.locale,
            after.scene,
            after.edge_strips,
            after.proxy,
            after.font_size
        ),
        (
            before.locale,
            before.scene,
            before.edge_strips,
            before.proxy,
            before.font_size
        )
    );
}

#[gpui_kit::test]
fn the_proxy_segments_change_what_the_box_under_them_shows(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    show(cx, window.into(), Tab::General);
    // The proxy is under the fold: turn the wheel to the end of the tab.
    scroll(cx, window.into(), 5000.);

    // What the system has, with the way to look again.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.find("settings-proxy-state").visible());
        assert!(window.find("settings-proxy-refresh").visible());
        assert!(window.try_find("settings-proxy-address").is_none());
    })
    .unwrap();

    // A field for an address of the user's own, in the same box.
    click(
        cx,
        window.into(),
        numbered("settings-proxy", Proxy::Custom as usize),
    );
    assert_eq!(prefs(cx, &shell).proxy, Proxy::Custom);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.find("settings-proxy-address").visible());
        assert!(window.find("settings-proxy-refresh").visible());
    })
    .unwrap();

    click(
        cx,
        window.into(),
        numbered("settings-proxy", Proxy::Off as usize),
    );
    assert_eq!(prefs(cx, &shell).proxy, Proxy::Off);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert!(window.find("settings-proxy-state").visible());
        assert!(window.try_find("settings-proxy-address").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_steps_of_the_font_size_stop_at_its_bounds(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    scroll(cx, window.into(), 5000.);
    assert_eq!(prefs(cx, &shell).font_size, 18);

    for _ in 0..20 {
        click(cx, window.into(), "settings-step-less");
    }
    assert_eq!(prefs(cx, &shell).font_size, 10);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(window.find("settings-font-size").label(), Some("10 pt"));
    })
    .unwrap();

    for _ in 0..30 {
        click(cx, window.into(), "settings-step-more");
    }
    assert_eq!(prefs(cx, &shell).font_size, 28);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(window.find("settings-font-size").label(), Some("28 pt"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_way_back_to_the_defaults_touches_the_looks_and_nothing_else(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    let defaults = Prefs::default();

    scroll(cx, window.into(), 5000.);
    click(cx, window.into(), "settings-step-more");
    click(cx, window.into(), "settings-step-more");
    show(cx, window.into(), Tab::Appearance);
    click(
        cx,
        window.into(),
        numbered("settings-scene", Preset::Bokeh as usize),
    );
    click(cx, window.into(), "settings-still");
    assert_eq!(prefs(cx, &shell).font_size, 20);
    assert_eq!(prefs(cx, &shell).scene, Preset::Bokeh);

    // A choice that is not about looks stands on another tab, and stays.
    show(cx, window.into(), Tab::General);
    scroll(cx, window.into(), 200.);
    click(
        cx,
        window.into(),
        numbered("settings-strips", EdgeStrips::All as usize),
    );
    show(cx, window.into(), Tab::Appearance);
    click(cx, window.into(), "settings-reset");

    let after = prefs(cx, &shell);
    assert_eq!(
        (
            after.font_size,
            after.scene,
            after.still,
            after.scale,
            after.theme
        ),
        (
            defaults.font_size,
            defaults.scene,
            defaults.still,
            defaults.scale,
            defaults.theme
        )
    );
    assert_eq!(after.edge_strips, EdgeStrips::All);
    assert_eq!(
        shows(cx, &shell, |shell| shell.backdrop().preset()),
        defaults.scene
    );
    assert!(up(cx, &shell));
}

#[gpui_kit::test]
fn what_is_not_built_yet_does_nothing(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    let route = shows(cx, &shell, |shell| shell.route());
    let before = prefs(cx, &shell);

    // The font and the steps of the interface's size are shown, and choose
    // nothing yet.
    scroll(cx, window.into(), 5000.);
    click(cx, window.into(), "settings-font");
    click(cx, window.into(), numbered("settings-scale", 0));

    // The proxy's ways to look again and to try the connection, and all that
    // is about the system's permissions. Both are under the fold.
    show(cx, window.into(), Tab::General);
    scroll(cx, window.into(), 5000.);
    for id in [
        "settings-proxy-refresh",
        "settings-proxy-test",
        "settings-permissions-check",
        "settings-permissions-details",
        "settings-diagnostics",
        "settings-data-dir",
        "settings-onboarding",
    ] {
        click(cx, window.into(), id);
    }

    // The agents' ways to look again, to connect, to repair, to add an
    // account and to take a folder over.
    show(cx, window.into(), Tab::Agents);
    for (kind, index) in [
        ("settings-agents-repair", 0),
        ("settings-agents-account", 1),
        ("settings-agents-account", 3),
        ("settings-agents-import", 3),
    ] {
        click(cx, window.into(), numbered(kind, index));
    }
    for id in ["settings-agents-recheck", "settings-agents-connect"] {
        click(cx, window.into(), id);
    }

    // Nothing was chosen, nothing was left and nothing else was opened.
    assert_eq!(prefs(cx, &shell), before);
    assert_eq!(shows(cx, &shell, |shell| shell.route()), route);
    assert!(up(cx, &shell));
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
}

#[gpui_kit::test]
fn the_agents_tab_lists_what_was_found_of_each_agent(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    // The column counts the agents that are installed, over all of them.
    let installed = onerust_ui::placeholder::detections()
        .iter()
        .filter(|found| matches!(found, Detection::Installed { .. }))
        .count();
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(
            window.find("settings-tally").label(),
            Some(format!("{installed}/{installed} agents ready").as_str())
        );
    })
    .unwrap();

    show(cx, window.into(), Tab::Agents);
    let agents = shows(cx, &shell, |shell| {
        shell.data().agents[..SHELL]
            .iter()
            .map(|agent| agent.name.clone())
            .collect::<Vec<_>>()
    });
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        // A row for each agent, named for it, as wide as the sections, under
        // the toolbar and over the line that says when they were last looked
        // for.
        let toolbar = window.find("settings-agents-connect").bounds();
        let footer = window.find("settings-agents-footer").bounds();
        let sections = window.find("settings-sections").bounds();
        let mut previous = toolbar.bottom().as_f32();
        for (index, name) in agents.iter().enumerate() {
            let row = window.find(numbered("settings-agent", index));
            assert_eq!(row.label(), Some(name.as_str()));
            let bounds = row.bounds();
            assert!(bounds.origin.y.as_f32() > previous);
            assert!(near(
                bounds.right().as_f32(),
                sections.right().as_f32() - 23.4
            ));
            assert!(near(
                bounds.origin.x.as_f32(),
                sections.origin.x.as_f32() + 25.15
            ));
            previous = bounds.bottom().as_f32();
        }
        assert!(footer.origin.y.as_f32() > previous);
        assert!(
            window
                .try_find(numbered("settings-agent", agents.len()))
                .is_none()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_dock_and_the_rail_bring_the_settings_up(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        window.click("dock-settings", cx);
    })
    .unwrap();
    assert!(up(cx, &shell));
    press(cx, window.into(), "escape");
    assert!(!up(cx, &shell));

    cx.update_window(window.into(), |_, window, cx| {
        window.click("sidebar-divider", cx);
        draw(window, cx);
        window.click("rail-settings", cx);
    })
    .unwrap();
    assert!(up(cx, &shell));
}

#[gpui_kit::test]
fn the_palette_opens_the_settings(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    onerust_ui::set_locale("en");

    press(cx, window.into(), "cmd-k");
    cx.simulate_input(window.into(), "settings");
    press(cx, window.into(), "enter");

    // The palette is out of the way and the settings are up.
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
    assert!(up(cx, &shell));
}

#[gpui_kit::test]
fn the_settings_stand_over_the_shell_without_moving_it(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    let route = shows(cx, &shell, |shell| shell.route());
    assert_eq!(route, Route::Workspace);
    open(cx, window.into());
    assert_eq!(shows(cx, &shell, |shell| shell.route()), route);
}
