mod support;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ElementId, Entity, ScrollDelta, TestAppContext, Window,
    point, px,
};
use onerust_ui::{
    placeholder::{SHELL, SessionStatus},
    shell::{AppShell, CommandId, Preset, Route, SidebarMode, prefs::THEMES},
};

use support::DESKTOP;

// Launch, workspace, scenes, locales, connections, and application actions.
const EXTRA_WORKSPACE_COMMANDS: u64 = if cfg!(windows) { 11 } else { 8 };
const NON_THEME_COMMANDS: usize = 68 + EXTRA_WORKSPACE_COMMANDS as usize;
const COMMAND_COUNT: usize = NON_THEME_COMMANDS + THEMES.len();
const LAST_COMMAND: u64 = (COMMAND_COUNT - 1) as u64;

/// Whether a measurement in points lands on the expected value.
fn near(actual: f32, expected: f32) -> bool {
    // Layout snaps to device pixels, so a measurement is half a point off at most.
    (actual - expected).abs() < 0.6
}

/// The row of the command at `index` among them all.
fn item(index: u64) -> ElementId {
    ElementId::NamedInteger("palette-item".into(), index)
}

/// The name of the group at `index`, in the order the palette lists groups.
fn heading(index: u64) -> ElementId {
    ElementId::NamedInteger("palette-heading".into(), index)
}

/// Press keys in the window, as the user would.
fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(window, keys);
}

/// Open the palette with its key, in a window that speaks English. Hold the
/// language lock for as long as the palette is read.
fn open(cx: &mut TestAppContext, window: AnyWindowHandle) {
    {
        let _turn = support::lock_language();
        onerust_ui::set_locale("en");
    }
    press(cx, window, "cmd-k");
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

/// The command the palette highlights, and how many its query leaves.
fn highlighted(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> Option<CommandId> {
    cx.update(|cx| {
        shell
            .read(cx)
            .palette()
            .map(|palette| palette.read(cx).selected())
            .unwrap_or_default()
    })
}

fn matched(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> usize {
    cx.update(|cx| {
        shell
            .read(cx)
            .palette()
            .map(|palette| palette.read(cx).matched())
            .unwrap_or(0)
    })
}

#[gpui_kit::test]
fn command_k_brings_the_palette_up_and_takes_it_down(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));

    press(cx, window.into(), "cmd-k");
    assert!(shows(cx, &shell, |shell| shell.palette().is_some()));

    press(cx, window.into(), "cmd-k");
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
}

#[gpui_kit::test]
fn the_palette_keeps_the_reference_measures(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        // As wide and as far under the top of the window as in the reference,
        // and centred on the window.
        let panel = window.find("palette").bounds();
        assert!(near(panel.origin.x.as_f32(), (1826. - 596.) / 2.));
        assert!(near(panel.origin.y.as_f32(), 82.5));
        assert!(near(panel.size.width.as_f32(), 596.));
        // Its list stops at 369 points, with every command listed.
        assert!(near(panel.size.height.as_f32(), 447.));

        let search = window.find("palette-search").bounds();
        assert!(near(search.origin.y.as_f32(), panel.origin.y.as_f32() + 1.));
        assert!(near(search.size.height.as_f32(), 46.));
        let list = window.find("palette-list").bounds();
        assert!(near(list.origin.y.as_f32(), panel.origin.y.as_f32() + 48.));
        assert!(near(list.size.height.as_f32(), 369.));
        let footer = window.find("palette-footer").bounds();
        assert!(near(footer.size.height.as_f32(), 28.));
        assert!(near(
            footer.origin.y.as_f32() + 28.,
            panel.origin.y.as_f32() + panel.size.height.as_f32() - 1.
        ));

        // The first group's name sits 7 points under the field and is 22
        // tall; its first command follows, 39.25 tall, with a bar inside it
        // a point and a half under its top, 36.5 tall and 8 in from each side.
        let start = window.find(heading(0)).bounds();
        assert!(near(start.origin.y.as_f32(), list.origin.y.as_f32() + 7.));
        assert!(near(start.size.height.as_f32(), 22.));
        let first = window.find(item(0)).bounds();
        assert!(near(
            first.origin.y.as_f32(),
            list.origin.y.as_f32() + 7. + 22.
        ));
        assert!(near(first.size.height.as_f32(), 39.25));
        assert!(near(first.size.width.as_f32(), 594.));
        let bar = window.find("palette-bar").bounds();
        assert!(near(
            bar.origin.x.as_f32(),
            panel.origin.x.as_f32() + 1. + 8.
        ));
        assert!(near(bar.size.width.as_f32(), 578.));
        assert!(near(bar.origin.y.as_f32(), first.origin.y.as_f32() + 1.5));
        assert!(near(bar.size.height.as_f32(), 36.5));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_palette_lists_what_the_shell_can_do_group_by_group(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        // Launch, workspace, backdrop, languages, themes, connections and app actions.
        assert_eq!(
            window.find("palette-count").label(),
            Some(COMMAND_COUNT.to_string().as_str())
        );
        for (index, name) in ["Start", "Workspace", "Backdrop"].iter().enumerate() {
            assert_eq!(window.find(heading(index as u64)).label(), Some(*name));
        }
        assert_eq!(window.find(item(0)).label(), Some("Start Antigravity"));
        assert_eq!(window.find(item(5)).label(), Some("Start MiniMax Code"));
        assert_eq!(window.find(item(6)).label(), Some("Start ZCode"));
        assert_eq!(window.find(item(7)).label(), Some("Start Qoder"));
        assert_eq!(window.find(item(8)).label(), Some("Start TRAE"));
        assert_eq!(window.find(item(9)).label(), Some("Start Shell"));
        assert_eq!(window.find(item(12)).label(), Some("Open the dashboard"));
        assert_eq!(window.find(item(18)).label(), Some("Open the settings"));
        assert_eq!(
            window.find(item(37 + EXTRA_WORKSPACE_COMMANDS)).label(),
            Some("Freeze the scene")
        );
        assert!(window.try_find(item(COMMAND_COUNT as u64)).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn project_matrix_uses_its_own_palette_command_and_toggles_back(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    for expected in [Route::ProjectMatrix, Route::Workspace] {
        open(cx, window.into());
        cx.update_window(window.into(), |_, w, c| w.input("project live matrix", c))
            .unwrap();
        assert_eq!(highlighted(cx, &shell), Some(CommandId::ProjectMatrix));
        press(cx, window.into(), "enter");
        assert_eq!(shows(cx, &shell, |shell| shell.route()), expected);
    }
}

#[gpui_kit::test]
fn the_commands_follow_the_shell_as_it_is(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    // The sidebar is showing, so the command offers to hide it.
    open(cx, window.into());
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(window.find(item(15)).label(), Some("Hide the sidebar"));
        assert_eq!(window.find(item(18)).label(), Some("Open the settings"));
        assert_eq!(
            window.find(item(32 + EXTRA_WORKSPACE_COMMANDS)).label(),
            Some("Scene: Rain on the Glass")
        );
    })
    .unwrap();
    press(cx, window.into(), "escape");

    shows(cx, &shell, |shell| shell.palette().is_none());
    shell.update(cx, |shell, _| shell.backdrop_mut().set_preset(Preset::Off));
    press(cx, window.into(), "cmd-b");
    assert_eq!(
        shows(cx, &shell, |shell| shell.sidebar().mode),
        SidebarMode::Hidden
    );
    open(cx, window.into());
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(window.find(item(15)).label(), Some("Show the sidebar"));
        // A plain surface has no frame to keep, and nothing names it.
        assert_eq!(
            window.find("palette-count").label(),
            Some((COMMAND_COUNT - 1).to_string().as_str())
        );
        assert!(window.try_find(item(LAST_COMMAND)).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_is_typed_narrows_the_list_and_its_count(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    cx.simulate_input(window.into(), "START CODEX");
    assert_eq!(matched(cx, &shell), 1);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(window.find("palette-count").label(), Some("1"));
        assert_eq!(window.find(item(1)).label(), Some("Start Codex"));
        // The rest of the list is gone, group names included.
        assert!(window.try_find(item(0)).is_none());
        assert!(window.try_find(heading(1)).is_none());
        assert!(window.try_find(heading(0)).is_none());
    })
    .unwrap();

    // Every word of the query has to be found.
    cx.simulate_input(window.into(), "x");
    assert_eq!(matched(cx, &shell), 0);
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        assert_eq!(window.find("palette-count").label(), Some("0"));
        assert_eq!(
            window.find("palette-empty").label(),
            Some("No matching command")
        );
        assert!(window.try_find("palette-bar").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrows_move_the_highlight_around_the_list_and_after_it_the_list_scrolls(
    cx: &mut TestAppContext,
) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    // The highlight starts on the first command and wraps around both ends.
    assert_eq!(highlighted(cx, &shell), Some(CommandId::Agent(0)));
    press(cx, window.into(), "up");
    assert_eq!(highlighted(cx, &shell), Some(CommandId::About));
    // The last command sits far under the list's window: the list scrolls
    // down until its bottom is the list's.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        let list = window.find("palette-list").bounds();
        let last = window.find(item(LAST_COMMAND)).bounds();
        assert!(near(last.bottom().as_f32(), list.bottom().as_f32()));
    })
    .unwrap();
    press(cx, window.into(), "down");
    assert_eq!(highlighted(cx, &shell), Some(CommandId::Agent(0)));
    // The first is back inside, at the top of the list's window.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        let list = window.find("palette-list").bounds();
        assert!(near(
            window.find(item(0)).bounds().origin.y.as_f32(),
            list.origin.y.as_f32()
        ));
    })
    .unwrap();
    press(cx, window.into(), "down down down down down");
    assert_eq!(highlighted(cx, &shell), Some(CommandId::Agent(5)));
    // Commands inside the window leave the list where it is.
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        let list = window.find("palette-list").bounds();
        assert!(near(
            window.find(item(0)).bounds().origin.y.as_f32(),
            list.origin.y.as_f32()
        ));
    })
    .unwrap();

    // Seven more steps cross a group's name to the dashboard command, whose
    // bottom is under the window: the list moves down by the difference.
    press(cx, window.into(), "down down down down down down down");
    assert_eq!(highlighted(cx, &shell), Some(CommandId::Dashboard));
    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        let list = window.find("palette-list").bounds();
        let dashboard = window.find(item(12)).bounds();
        assert!(near(dashboard.bottom().as_f32(), list.bottom().as_f32()));
        assert!(near(dashboard.size.height.as_f32(), 39.25));
    })
    .unwrap();
}

#[gpui_kit::test]
fn enter_runs_what_the_highlight_is_on_and_closes_the_palette(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    cx.simulate_input(window.into(), "freeze");
    press(cx, window.into(), "enter");

    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
    assert!(shows(cx, &shell, |shell| shell.backdrop().eco()));
}

#[gpui_kit::test]
fn escape_closes_the_palette_and_the_shell_takes_the_keys_back(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    cx.simulate_input(window.into(), "dash");
    assert_eq!(matched(cx, &shell), 1);

    // Escape closes the palette, whether or not something was typed.
    press(cx, window.into(), "escape");
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));

    // The shell has the focus again: its key works at once, and the palette
    // opens empty.
    press(cx, window.into(), "cmd-k");
    assert_eq!(matched(cx, &shell), COMMAND_COUNT);
}

#[gpui_kit::test]
fn a_click_outside_closes_the_palette_and_a_click_on_a_command_runs_it(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());
    // In the sidebar, far from the panel.
    cx.update_window(window.into(), |_, window, cx| {
        window.click_at("palette-layer", point(px(100.), px(700.)), cx)
    })
    .unwrap();
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));

    open(cx, window.into());
    cx.simulate_input(window.into(), "dashboard");
    cx.update_window(window.into(), |_, window, cx| window.click(item(12), cx))
        .unwrap();
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
    assert_eq!(shows(cx, &shell, |shell| shell.route()), Route::Dashboard);
}

#[gpui_kit::test]
fn the_pointer_moves_the_highlight_and_the_wheel_scrolls_the_list(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    cx.update_window(window.into(), |_, window, cx| {
        draw(window, cx);
        // The pointer takes the highlight to the row it rests on, and leaves
        // the list where it is.
        window.hover(item(4), cx);
        let list = window.find("palette-list").bounds();
        assert!(near(
            window.find(heading(0)).bounds().origin.y.as_f32(),
            list.origin.y.as_f32() + 7.
        ));
    })
    .unwrap();
    assert_eq!(highlighted(cx, &shell), Some(CommandId::Agent(4)));

    // The wheel scrolls the list down by what it is turned, and no further
    // than its last row.
    cx.update_window(window.into(), |_, window, cx| {
        let list = window.find("palette-list").bounds();
        window.scroll(
            "palette-list",
            ScrollDelta::Pixels(point(px(0.), px(100.))),
            cx,
        );
        assert!(near(
            window.find(heading(0)).bounds().origin.y.as_f32(),
            list.origin.y.as_f32() + 7. - 100.
        ));
        window.scroll(
            "palette-list",
            ScrollDelta::Pixels(point(px(0.), px(5000.))),
            cx,
        );
        let last = window.find(item(LAST_COMMAND)).bounds();
        assert!(near(last.bottom().as_f32(), list.bottom().as_f32()));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_command_of_the_palette_does_what_its_key_does(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, DESKTOP);
    open(cx, window.into());

    // A scene is typed, Enter shows it.
    cx.simulate_input(window.into(), "meteor");
    assert_eq!(
        highlighted(cx, &shell),
        Some(CommandId::Scene(Preset::Starfall))
    );
    press(cx, window.into(), "enter");
    assert_eq!(
        shows(cx, &shell, |shell| shell.backdrop().preset()),
        Preset::Starfall
    );

    // An unavailable tool opens the installer without starting a session.
    open(cx, window.into());
    cx.simulate_input(window.into(), "start grok");
    press(cx, window.into(), "enter");
    cx.update_window(window.into(), |_, w, c| {
        draw(w, c);
        assert!(w.find("install-confirm").visible());
        assert_eq!(shell.read(c).data().sessions().count(), 1);
        w.click("install-back", c);
        w.click("skip-guide", c);
    })
    .unwrap();
    // Installed tools launch directly.
    open(cx, window.into());
    cx.simulate_input(window.into(), "start codex");
    press(cx, window.into(), "enter");
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
    assert!(shows(cx, &shell, |shell| {
        let data = shell.data();
        data.projects[0].sessions.len() == 2
            && data.focused == (0, 1)
            && data.projects[0].sessions[1].agent.name == "Codex"
            && data.projects[0].sessions[1].status == SessionStatus::Ready
    }));
}

#[gpui_kit::test]
fn command_n_starts_a_shell_session_and_focuses_it(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);
    press(cx, window.into(), "cmd-n");

    assert!(shows(cx, &shell, |shell| {
        let data = shell.data();
        data.focused == (0, 1)
            && data.projects[0].sessions.len() == 2
            && data.projects[0].sessions[1].agent.name == data.agents[SHELL].name
    }));
    // No project, no session.
    assert!(shows(cx, &shell, |shell| shell.palette().is_none()));
}

#[gpui_kit::test]
fn command_period_goes_to_the_next_session_that_waits(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell_with(cx, DESKTOP, support::two_waiting_agents());
    // The first session waits, and so does the third; the second and the
    // fourth do not.
    assert_eq!(shows(cx, &shell, |shell| shell.data().focused), (0, 0));

    press(cx, window.into(), "cmd-.");
    assert_eq!(shows(cx, &shell, |shell| shell.data().focused), (0, 2));
    press(cx, window.into(), "cmd-.");
    assert_eq!(shows(cx, &shell, |shell| shell.data().focused), (0, 0));

    // A session that is sent to is shown, even when the sidebar was hidden.
    press(cx, window.into(), "cmd-b");
    assert_eq!(
        shows(cx, &shell, |shell| shell.sidebar().mode),
        SidebarMode::Hidden
    );
    press(cx, window.into(), "cmd-.");
    assert_eq!(shows(cx, &shell, |shell| shell.data().focused), (0, 2));
    assert_eq!(
        shows(cx, &shell, |shell| shell.sidebar().mode),
        SidebarMode::Full
    );
}

#[gpui_kit::test]
fn the_keys_switch_the_sidebar_and_the_views(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);
    assert_eq!(shows(cx, &shell, |shell| shell.route()), Route::Workspace);

    press(cx, window.into(), "cmd-b");
    assert_eq!(
        shows(cx, &shell, |shell| shell.sidebar().mode),
        SidebarMode::Hidden
    );
    press(cx, window.into(), "cmd-b");
    assert_eq!(
        shows(cx, &shell, |shell| shell.sidebar().mode),
        SidebarMode::Full
    );
    press(cx, window.into(), "cmd-shift-d");
    assert_eq!(shows(cx, &shell, |shell| shell.route()), Route::Dashboard);
    press(cx, window.into(), "cmd-shift-m");
    assert_eq!(
        shows(cx, &shell, |shell| shell.route()),
        Route::ProjectMatrix
    );

    // They work with the palette up too.
    press(cx, window.into(), "cmd-k cmd-shift-d");
    assert_eq!(shows(cx, &shell, |shell| shell.route()), Route::Dashboard);
    assert!(shows(cx, &shell, |shell| shell.palette().is_some()));
}
