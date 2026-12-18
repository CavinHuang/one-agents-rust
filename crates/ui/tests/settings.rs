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
    press(cx, window, if cfg!(windows) { "ctrl-," } else { "cmd-," });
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

// A setting can move below the fold when earlier sections change height.
// Scroll the normal pane by the measured distance, rather than clicking
// a clipped element (which can dismiss the dialog by landing outside).
fn click_in_sections(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    let id = id.into();
    let distance = cx
        .update_window(window, |_, w, c| {
            draw(w, c);
            let pane = w.find("settings-sections").bounds();
            let control = w.find(id.clone()).bounds();
            if control.top() < pane.top() || control.bottom() > pane.bottom() {
                (control.center().y - pane.center().y).as_f32()
            } else {
                0.
            }
        })
        .unwrap();
    if distance != 0. {
        scroll(cx, window, distance);
    }
    click(cx, window, id);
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
        assert_eq!(window.find(tab(3)).label(), Some("Network proxy"));
        assert_eq!(window.find(tab(4)).label(), Some("System & access"));
        assert_eq!(window.find(tab(5)).label(), Some("Plugins"));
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
        assert!(window.try_find("settings-proxy-state").is_none());
        assert!(window.try_find("settings-permissions-check").is_none());
    })
    .unwrap();

    show(cx, window.into(), Tab::Agents);
    assert_eq!(
        in_settings(cx, &shell, |settings| settings.tab()),
        Tab::Agents
    );
    assert_eq!(in_settings(cx, &shell, |settings| settings.offset()), 0.);
    scroll(cx, window.into(), 5000.);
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
    show(cx, window.into(), Tab::Appearance);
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

    // The last control on Appearance sits above the card's lower inset
    // and the bottom margin of the scrollable body.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        let last = window.find(numbered("settings-scale", 3)).bounds();
        let sections = window.find("settings-sections").bounds();
        let under = sections.bottom().as_f32() - last.bottom().as_f32();
        assert!(
            (10.0..=20.0).contains(&under),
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

    click_in_sections(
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
    click_in_sections(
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
    click_in_sections(cx, window.into(), "settings-still");
    assert_eq!(shows(cx, &shell, |shell| shell.backdrop().eco()), !still);
    click_in_sections(cx, window.into(), "settings-still");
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
    show(cx, window.into(), Tab::Proxy);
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
    show(cx, window.into(), Tab::Proxy);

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
    click_in_sections(
        cx,
        window.into(),
        numbered("settings-scene", Preset::Bokeh as usize),
    );
    click_in_sections(cx, window.into(), "settings-still");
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
fn appearance_and_connection_previews_respond_without_leaving_the_workspace(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    click(cx, window.into(), numbered("settings-theme", 1));
    assert_eq!(prefs(cx, &shell).theme, 1);
    scroll(cx, window.into(), 5000.);
    click(cx, window.into(), "settings-font");
    click(cx, window.into(), numbered("font-option", 1));
    click(cx, window.into(), numbered("settings-scale", 0));
    assert_eq!(prefs(cx, &shell).font, 1);
    assert_eq!(
        prefs(cx, &shell).scale,
        onerust_ui::shell::prefs::Scale::Compact
    );
    show(cx, window.into(), Tab::Proxy);
    for id in ["settings-proxy-refresh", "settings-proxy-test"] {
        click(cx, window.into(), id);
        click(cx, window.into(), "settings-feedback");
    }
    show(cx, window.into(), Tab::System);
    for id in ["settings-permissions-check", "settings-data-dir"] {
        click(cx, window.into(), id);
        click(cx, window.into(), "settings-feedback");
    }
    click(cx, window.into(), "permission-notify");
    click(cx, window.into(), "settings-feedback");
    for id in ["settings-diagnostics", "settings-onboarding"] {
        click(cx, window.into(), id);
        assert!(!up(cx, &shell));
        if id == "settings-diagnostics" {
            click(cx, window.into(), "panel-close");
            assert_eq!(in_settings(cx, &shell, |s| s.tab()), Tab::System);
        } else {
            click(cx, window.into(), "skip-guide");
            open(cx, window.into());
            show(cx, window.into(), Tab::System);
        }
    }
    show(cx, window.into(), Tab::Agents);
    click(cx, window.into(), numbered("settings-agents-repair", 0));
    click(cx, window.into(), "setup-repair");
    click(cx, window.into(), numbered("connection", 2));
    click(cx, window.into(), "setup-done");
    open(cx, window.into());
    show(cx, window.into(), Tab::Agents);
    click(cx, window.into(), "settings-agents-recheck");
    click(cx, window.into(), "settings-feedback");
    click(cx, window.into(), numbered("settings-agents-account", 1));
    assert!(up(cx, &shell));
    // A previously configured, but missing, tool may be selected in the
    // existing account workflow without advertising an action in its status row.
    click(cx, window.into(), numbered("account-tool", 3));
    click(cx, window.into(), "cancel-account");
    show(cx, window.into(), Tab::System);
    click(cx, window.into(), "settings-onboarding");
    assert!(!up(cx, &shell));
    click(cx, window.into(), "skip-guide");
    assert_eq!(shows(cx, &shell, |s| s.route()), Route::Workspace);
}

#[gpui_kit::test]
fn the_agents_tab_lists_what_was_found_of_each_agent(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    // The sidebar and toolbar distinguish installed from synced.
    let installed = onerust_ui::placeholder::detections()
        .iter()
        .filter(|found| matches!(found, Detection::Installed { .. }))
        .count();
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(
            window.find("settings-tally").label(),
            Some(format!("{}/{installed} agents ready", installed - 1).as_str())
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
        let toolbar = window.find("settings-agents-recheck").bounds();
        assert_eq!(
            window.find("settings-agents-status").label(),
            Some("2 synced · 1 pending")
        );
        assert_eq!(
            window.find(numbered("settings-agent-status", 1)).label(),
            Some("Pending")
        );
        let footer = window.find("settings-agents-footer").bounds();
        let sections = window.find("settings-sections").bounds();
        let mut previous = toolbar.bottom().as_f32();
        for (index, name) in agents.iter().enumerate() {
            let row = window.find(numbered("settings-agent", index));
            assert_eq!(row.label(), Some(name.as_str()));
            let bounds = row.bounds();
            assert!(bounds.origin.y.as_f32() > previous);
            assert!(near(
                bounds.size.height.as_f32(),
                if index < installed { 46. } else { 36. }
            ));
            if index >= installed {
                assert_eq!(
                    window
                        .find(numbered("settings-agent-status", index))
                        .label(),
                    Some("Not installed")
                );
                assert!(
                    window
                        .try_find(numbered("settings-agents-account", index))
                        .is_none()
                );
                assert!(
                    window
                        .try_find(numbered("settings-agents-repair", index))
                        .is_none()
                );
                assert!(
                    window
                        .try_find(numbered("settings-agents-import", index))
                        .is_none()
                );
            }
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
            footer.bottom() <= sections.bottom(),
            "the nine rows and backup link fit without scrolling at standard scale"
        );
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

#[gpui_kit::test]
fn inline_profiles_edit_choose_and_remove_in_the_small_window(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, MINIMUM);
    let w = window.into();
    open(cx, w);
    show(cx, w, Tab::Agents);
    click(cx, w, numbered("settings-agents-account", 1));
    assert!(up(cx, &shell));
    click(cx, w, "profile-expose");
    click(cx, w, "profile-save");
    click(cx, w, "settings-feedback");
    click(cx, w, numbered("edit-profile", 0));
    click(cx, w, "profile-login");
    click(cx, w, "settings-feedback");
    click(cx, w, "auth-deny");
    click(cx, w, "auth-accept");
    click(cx, w, "auth-accept");
    click(cx, w, numbered("reauth", 0));
    click(cx, w, "auth-cancel");
    press(cx, w, "escape");
    click(cx, w, "wheel-launch");
    click(cx, w, numbered("wheel-agent", 1));
    click(cx, w, numbered("account", 0));
    assert_eq!(
        shows(cx, &shell, |s| s
            .data()
            .focused_session()
            .unwrap()
            .account
            .clone())
        .as_deref(),
        Some("Account 2")
    );
    open(cx, w);
    show(cx, w, Tab::Agents);
    click(cx, w, numbered("remove-profile", 0));
    click(cx, w, numbered("remove-profile", 0));
    cx.update_window(w, |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find(numbered("edit-profile", 0)).is_none());
        w.click("restore-profile", c);
        assert!(w.find(numbered("edit-profile", 0)).visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn plugin_panels_return_to_the_source_tab_without_changing_the_proxy(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, MINIMUM);
    let w = window.into();
    open(cx, w);
    show(cx, w, Tab::Proxy);
    click(cx, w, numbered("settings-proxy", Proxy::Off as usize));
    show(cx, w, Tab::Plugins);
    click(cx, w, "settings-wechat-preview");
    for (origin, id) in [
        (Tab::Proxy, "settings-proxy-ip"),
        (Tab::Plugins, "settings-wechat"),
        (Tab::Plugins, "settings-plugin-ip"),
    ] {
        show(cx, w, origin);
        click(cx, w, id);
        assert!(!up(cx, &shell));
        press(cx, w, "escape");
        assert_eq!(in_settings(cx, &shell, |s| s.tab()), origin);
        assert_eq!(prefs(cx, &shell).proxy, Proxy::Off);
    }
}

#[gpui_kit::test]
fn appearance_preview_switches_family_and_resets_only_its_own_controls(cx: &mut TestAppContext) {
    use onerust_ui::shell::prefs::{FIRST_LIGHT, THEMES, ThemeModeChoice};
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    let w = window.into();
    open(cx, w);
    click(cx, w, numbered("settings-mode", 1));
    assert_eq!(prefs(cx, &shell).theme_mode, ThemeModeChoice::Light);
    cx.update_window(w, |_, win, c| {
        draw(win, c);
        assert!(win.try_find(numbered("settings-theme", 0)).is_none());
        assert_eq!(THEMES.len() - FIRST_LIGHT, 8);
        for i in FIRST_LIGHT..THEMES.len() {
            assert!(win.find(numbered("settings-theme", i)).visible());
        }
    })
    .unwrap();
    click(cx, w, numbered("settings-theme", FIRST_LIGHT));
    assert_eq!(prefs(cx, &shell).theme, FIRST_LIGHT);
    click(cx, w, numbered("settings-mode", 2));
    assert!(prefs(cx, &shell).theme < FIRST_LIGHT);
    click_in_sections(cx, w, numbered("settings-scene", Preset::Rainy as usize));
    click_in_sections(cx, w, numbered("settings-rain", 4));
    click_in_sections(cx, w, numbered("settings-lightning", 0));
    click_in_sections(cx, w, "settings-ansi");
    click_in_sections(cx, w, "settings-terminal-contrast");
    click_in_sections(cx, w, "settings-per-screen");
    let sample = prefs(cx, &shell).preview;
    assert_eq!((sample.rain, sample.lightning), (4, 0));
    assert!(sample.per_screen && sample.ansi && !sample.terminal_contrast);
    show(cx, w, Tab::General);
    click(cx, w, "settings-external-images");
    show(cx, w, Tab::Appearance);
    click(cx, w, "settings-reset");
    let after = prefs(cx, &shell).preview;
    assert!(after.external_images && !after.ansi && after.terminal_contrast && !after.per_screen);
    assert_eq!((after.rain, after.lightning), (2, 1));
}

#[gpui_kit::test]
fn six_tabs_and_plugin_actions_are_reachable_at_the_largest_scale(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, MINIMUM);
    let w = window.into();
    open(cx, w);
    scroll(cx, w, 5000.);
    click(cx, w, numbered("settings-scale", 3));
    assert_eq!(prefs(cx, &shell).scale.factor(), 1.2);
    for (pane, id) in [
        (Tab::Proxy, "settings-proxy-ip"),
        (Tab::System, "permission-notify"),
        (Tab::Plugins, "settings-wechat-preview"),
        (Tab::Plugins, "settings-plugin-ip"),
    ] {
        show(cx, w, pane);
        assert_eq!(in_settings(cx, &shell, |s| s.tab()), pane);
        cx.update_window(w, |_, window, c| {
            draw(window, c);
            let frame = window.find("settings").bounds();
            for t in Tab::ALL {
                let button = window.find(tab(t as u64));
                assert!(button.visible() && button.bounds().bottom() <= frame.bottom());
            }
            let action = window.find(id);
            assert!(action.visible() && action.bounds().right() <= frame.right());
            assert!(action.bounds().bottom() <= frame.bottom());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn escape_cancels_only_the_current_profile_interaction(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, MINIMUM);
    let w = window.into();
    open(cx, w);
    show(cx, w, Tab::Agents);
    click(cx, w, numbered("settings-agents-account", 1));
    click(cx, w, "account-browse");
    press(cx, w, "escape");
    cx.update_window(w, |_, window, c| {
        draw(window, c);
        assert!(window.find("account-form").visible());
        assert!(window.try_find(numbered("account-folder", 0)).is_none());
    })
    .unwrap();
    click(cx, w, "profile-login");
    click(cx, w, "settings-feedback");
    press(cx, w, "escape");
    assert_eq!(in_settings(cx, &shell, |s| s.tab()), Tab::Agents);
    click(cx, w, numbered("remove-profile", 0));
    press(cx, w, "escape");
    // The next click must ask again, not delete the profile.
    click(cx, w, numbered("remove-profile", 0));
    cx.update_window(w, |_, window, c| {
        draw(window, c);
        assert!(window.find(numbered("edit-profile", 0)).visible());
        assert!(window.try_find("auth-accept").is_none());
    })
    .unwrap();
    press(cx, w, "escape");
    assert!(up(cx, &shell));
    press(cx, w, "escape");
    assert!(!up(cx, &shell));
}

#[gpui_kit::test]
fn all_six_languages_can_be_selected_without_closing_settings(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, MINIMUM);
    open(cx, window.into());
    show(cx, window.into(), Tab::General);
    for (locale, title) in Locale::ALL
        .into_iter()
        .zip(["通用", "General", "一般", "一般", "일반", "General"])
    {
        click(cx, window.into(), locale.key());
        assert_eq!(prefs(cx, &shell).locale, locale);
        cx.update_window(window.into(), |_, w, c| {
            draw(w, c);
            assert_eq!(w.find(tab(1)).label(), Some(title));
            for lang in Locale::ALL {
                assert!(w.find(lang.key()).visible());
            }
        })
        .unwrap();
    }
    onerust_ui::set_locale("en");
}

#[gpui_kit::test]
fn setup_failure_proxy_retry_and_cancel_do_not_install_software(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    let w = window.into();
    open(cx, w);
    show(cx, w, Tab::Proxy);
    click(cx, w, numbered("settings-proxy", Proxy::Custom as usize));
    show(cx, w, Tab::System);
    click(cx, w, "settings-onboarding");
    click(cx, w, "guide-theme-next");
    click(cx, w, numbered("install", 3));
    click(cx, w, "install-confirm");
    click(cx, w, "cancel-install");
    click(cx, w, "continue-install");
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    click(cx, w, "install-proxy");
    assert_eq!(in_settings(cx, &shell, |s| s.tab()), Tab::Proxy);
    click(cx, w, numbered("settings-proxy", Proxy::System as usize));
    press(cx, w, "escape");
    click(cx, w, "install-retry");
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    click(cx, w, numbered("guide-status", 3));
    click(cx, w, "status-toggle");
    click(cx, w, "status-back");
    click(cx, w, "panel-confirm");
    click(cx, w, numbered("guide-path", 0));
    click(cx, w, numbered("choose-agent", 3));
    click(cx, w, "panel-confirm");
    assert_eq!(shows(cx, &shell, |s| s.data().projects.len()), 1);
    assert_eq!(
        shows(cx, &shell, |s| s
            .data()
            .focused_session()
            .unwrap()
            .agent
            .name
            .clone()),
        "Kimi Code"
    );
}

#[gpui_kit::test]
fn guide_shell_recent_directory_and_install_back_preserve_workspace(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, MINIMUM);
    let w = window.into();
    open(cx, w);
    show(cx, w, Tab::System);
    click(cx, w, "settings-onboarding");
    click(cx, w, "guide-theme-next");
    click(cx, w, "guide-shell");
    click(cx, w, numbered("guide-path", 0));
    cx.update_window(w, |_, window, c| {
        draw(window, c);
        assert!(window.find(numbered("choose-agent", SHELL)).visible());
        assert!(window.try_find(numbered("choose-agent", 4)).is_none());
    })
    .unwrap();
    click(cx, w, "guide-back");
    click(cx, w, numbered("install", 4));
    click(cx, w, "install-back");
    click(cx, w, "guide-shell");
    click(cx, w, "panel-confirm");
    cx.update(|c| {
        let data = shell.read(c).data();
        assert_eq!(data.projects.len(), 1);
        assert_eq!(data.focused_session().unwrap().agent.name, "Shell");
        assert_eq!(data.sessions().count(), 2);
    });
}

#[gpui_kit::test]
fn disabling_copy_on_select_still_allows_manual_history_copy(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _) = support::open_shell(cx, DESKTOP);
    let w = window.into();
    cx.simulate_input(w, "history");
    cx.simulate_keystrokes(w, "enter");
    open(cx, w);
    show(cx, w, Tab::General);
    click(cx, w, "settings-copy");
    press(cx, w, "escape");
    cx.update_window(w, |_, window, c| {
        c.write_to_clipboard(gpui_kit::ClipboardItem::new_string("unchanged".into()));
        window.click(numbered("terminal-line", 0), c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().unwrap(),
            "unchanged"
        );
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-c"
            } else {
                "ctrl-c"
            },
            c,
        );
        assert_eq!(c.read_from_clipboard().unwrap().text().unwrap(), "history");
    })
    .unwrap();
}

#[gpui_kit::test]
fn diagnostics_preview_update_drop_and_clean_install(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _) = support::open_shell(cx, DESKTOP);
    let w = window.into();
    let scenarios = |cx: &mut TestAppContext| {
        open(cx, w);
        show(cx, w, Tab::System);
        click(cx, w, "settings-diagnostics");
        click(cx, w, "samples");
    };
    scenarios(cx);
    click(cx, w, numbered("source", 2));
    click(cx, w, "drop-cancel");
    scenarios(cx);
    click(cx, w, "sample-update");
    click(cx, w, "check-update");
    click(cx, w, "stop-update");
    click(cx, w, "check-update");
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(4));
    cx.run_until_parked();
    click(cx, w, "restart-preview");
    scenarios(cx);
    click(cx, w, "zero-tools");
    click(cx, w, numbered("first-tool", 3));
    click(cx, w, "install-confirm");
    click(cx, w, numbered("switch-target", 4));
    click(cx, w, "switch-install");
    click(cx, w, "install-background");
    click(cx, w, "background-install");
    click(cx, w, "cancel-install");
    click(cx, w, "stop-install");
}

#[gpui_kit::test]
fn failed_update_can_return_from_proxy_and_retry(cx: &mut TestAppContext) {
    let _lang = support::lock_language();
    let (win, shell) = support::open_shell(cx, DESKTOP);
    let w = win.into();
    open(cx, w);
    show(cx, w, Tab::Proxy);
    click(cx, w, numbered("settings-proxy", Proxy::Custom as usize));
    show(cx, w, Tab::System);
    click(cx, w, "settings-diagnostics");
    click(cx, w, "samples");
    click(cx, w, "sample-update");
    click(cx, w, "check-update");
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    click(cx, w, "update-proxy");
    assert_eq!(in_settings(cx, &shell, |s| s.tab()), Tab::Proxy);
    click(cx, w, numbered("settings-proxy", Proxy::System as usize));
    press(cx, w, "escape");
    click(cx, w, "check-update");
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(4));
    cx.run_until_parked();
    click(cx, w, "restart-preview");
}

#[gpui_kit::test]
fn plugin_preview_switches_do_not_enable_network_and_survive_appearance_reset(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, MINIMUM);
    let w = window.into();
    open(cx, w);
    show(cx, w, Tab::Plugins);
    cx.update_window(w, |_, w, c| {
        draw(w, c);
        assert!(w.find("settings-wechat-preview").visible());
        assert!(w.try_find("settings-wechat").is_none());
        assert!(w.find("settings-plugin-ip").visible());
    })
    .unwrap();
    click(cx, w, "settings-wechat-preview");
    click(cx, w, "settings-ip-preview");
    cx.update_window(w, |_, w, c| {
        draw(w, c);
        assert!(w.find("settings-wechat").visible());
        assert!(w.find("settings-ip-preview").visible());
        assert!(w.try_find("settings-plugin-ip").is_none());
    })
    .unwrap();
    assert!(up(cx, &shell));
    assert!(prefs(cx, &shell).preview.wechat && !prefs(cx, &shell).preview.ip);
    show(cx, w, Tab::Appearance);
    click(cx, w, "settings-reset");
    assert!(prefs(cx, &shell).preview.wechat && !prefs(cx, &shell).preview.ip);
}

#[gpui_kit::test]
fn system_permission_rows_and_maintenance_are_separate_without_expanding(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, MINIMUM);
    let w = window.into();
    open(cx, w);
    show(cx, w, Tab::System);
    cx.update_window(w, |_, w, c| {
        draw(w, c);
        let permissions = w.find("permission-rows").bounds();
        let maintenance = w.find("settings-maintenance").bounds();
        assert!(permissions.bottom() < maintenance.origin.y);
        for id in ["permission-notify", "permission-disk"] {
            let action = w.find(id);
            assert!(action.visible());
            assert!(action.bounds().bottom() < permissions.bottom());
        }
        for id in [
            "settings-diagnostics",
            "settings-data-dir",
            "settings-onboarding",
        ] {
            let action = w.find(id);
            assert!(action.visible());
            assert!(action.bounds().origin.y > maintenance.origin.y);
            assert!(action.bounds().bottom() < maintenance.bottom());
        }
        assert!(w.try_find("settings-permissions-details").is_none());
    })
    .unwrap();
    click(cx, w, "permission-disk");
    assert!(up(cx, &shell));
    click(cx, w, "settings-feedback");
    click(cx, w, "settings-diagnostics-dir");
    assert!(up(cx, &shell));
    click(cx, w, "settings-feedback");
}

#[gpui_kit::test]
fn connected_display_samples_are_independent_and_never_change_workspace_prefs(
    cx: &mut TestAppContext,
) {
    use gpui_kit::DisplayId;
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    let other = DisplayId::new(402);
    cx.simulate_display_added(other, None);
    open(cx, window.into());
    cx.update_window(window.into(), |_, w, c| {
        let original = shell.read(c).prefs();
        w.click("settings-per-screen", c);
        assert!(w.find(numbered("settings-display", 0)).visible());
        assert!(w.find(numbered("settings-display", 1)).visible());
        w.click(numbered("settings-display", 1), c);
        w.click(numbered("settings-display-theme", 14), c);
        w.click(numbered("settings-display-scale", 3), c);
        assert_eq!(
            w.find("settings-display-sample").label(),
            Some("Paper · 120%")
        );
        assert_eq!(shell.read(c).prefs().theme, original.theme);
        assert_eq!(shell.read(c).prefs().scale, original.scale);
        w.click(numbered("settings-display", 0), c);
        assert_ne!(
            w.find("settings-display-sample").label(),
            Some("Paper · 120%")
        );
        w.click(numbered("settings-display", 1), c);
        assert_eq!(
            w.find("settings-display-sample").label(),
            Some("Paper · 120%")
        );
    })
    .unwrap();
    cx.simulate_display_removed(other);
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find(numbered("settings-display", 1)).is_none());
        assert_ne!(
            w.find("settings-display-sample").label(),
            Some("Paper · 120%")
        );
    })
    .unwrap();
}
