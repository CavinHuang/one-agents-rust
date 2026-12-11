mod support;

use gpui_kit::test::{TestEventExt as _, TestWindowExt};
use gpui_kit::{App, AppContext as _, MouseButton, TestAppContext, Window, point, px};
use onerust_ui::shell::{Route, SidebarMode, SidebarWidth};

use support::{DESKTOP, MINIMUM};

/// The sidebar's default width in a window of the reference size: one fifth.
const SIDEBAR: f32 = 1826. * 0.2;

/// Whether a measurement in points lands on the expected value.
fn near(actual: f32, expected: f32) -> bool {
    // Layout snaps to device pixels, so a measurement is half a point off at most.
    (actual - expected).abs() < 0.6
}

/// Draw a frame and return the element's width.
fn width_of(window: &mut Window, cx: &mut App, id: &'static str) -> f32 {
    window.render_frame(cx);
    window.find(id).bounds().size.width.as_f32()
}

/// Hold the divider and move the pointer to `to` points from the left edge.
fn drag_divider(window: &mut Window, cx: &mut App, from: f32, to: f32) {
    window.drag(point(px(from), px(500.)), point(px(to), px(500.)), cx);
}

#[gpui_kit::test]
fn the_shell_fills_the_window(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, _cx| {
        let shell = window.find("shell").bounds();
        assert!(near(shell.origin.x.as_f32(), 0.));
        assert!(near(shell.origin.y.as_f32(), 0.));
        assert!(near(shell.size.width.as_f32(), 1826.));
        assert!(near(shell.size.height.as_f32(), 1009.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn shell_places_the_title_bar_sidebar_and_main_pane(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let title = window.find("title-bar").bounds();
        assert_eq!(title.origin.y, px(0.));
        assert_eq!(title.size.height, px(40.));
        assert_eq!(title.size.width, px(1826.));

        let sidebar = window.find("sidebar").bounds();
        assert!(near(sidebar.origin.x.as_f32(), 0.));
        assert!(near(sidebar.origin.y.as_f32(), 40.));
        assert!(near(sidebar.size.width.as_f32(), SIDEBAR));
        assert!(near(sidebar.size.height.as_f32(), 1009. - 40.));

        let main = window.find("main-pane").bounds();
        assert!(near(main.origin.x.as_f32(), SIDEBAR));
        assert!(near(main.size.width.as_f32(), 1826. - SIDEBAR));

        let divider = window.find("sidebar-divider").bounds();
        assert!(near(divider.origin.x.as_f32(), SIDEBAR - 3.));
        assert!(near(divider.size.width.as_f32(), 6.));

        // The agent and quota capsule is centred on the window, not on the
        // space left between the side controls.
        let capsule = window.find("title-session-group").bounds();
        assert!(near(capsule.size.width.as_f32(), 254.));
        assert!(near(capsule.size.height.as_f32(), 28.));
        assert!(near(capsule.center().x.as_f32(), 913.));
        assert!(near(capsule.center().y.as_f32(), 20.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_minimum_size_window_keeps_both_panes(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, MINIMUM);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let sidebar = window.find("sidebar").bounds();
        let main = window.find("main-pane").bounds();
        assert!(near(sidebar.size.width.as_f32(), 960. * 0.2));
        assert!(near(main.origin.x.as_f32(), 960. * 0.2));
        assert!(near(main.size.width.as_f32(), 960. * 0.8));
        assert!(near(main.size.height.as_f32(), 600. - 40.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_title_bar_button_hides_and_shows_the_sidebar(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        window.click("sidebar-toggle", cx);
        assert!(near(
            window.find("main-pane").bounds().origin.x.as_f32(),
            0.
        ));
        assert_eq!(shell.read(cx).sidebar().mode, SidebarMode::Hidden);

        window.click("sidebar-toggle", cx);
        assert!(near(width_of(window, cx, "sidebar"), SIDEBAR));
        assert_eq!(shell.read(cx).sidebar().mode, SidebarMode::Full);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_click_on_the_divider_switches_between_the_full_sidebar_and_the_rail(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        window.click("sidebar-divider", cx);
        assert!(near(width_of(window, cx, "sidebar"), 56.));
        assert_eq!(shell.read(cx).sidebar().mode, SidebarMode::Rail);
        assert!(window.find("rail-dashboard").visible());
        assert!(window.try_find("sidebar-divider").is_none());

        window.click("rail-expand", cx);
        assert!(near(width_of(window, cx, "sidebar"), SIDEBAR));
        assert_eq!(shell.read(cx).sidebar().mode, SidebarMode::Full);
    })
    .unwrap();
}

#[gpui_kit::test]
fn dragging_the_divider_resizes_the_sidebar(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        drag_divider(window, cx, SIDEBAR, 500.);
        assert!(near(width_of(window, cx, "sidebar"), 500.));
        assert_eq!(shell.read(cx).sidebar().width, SidebarWidth::Custom(500.));
        assert!(near(
            window.find("sidebar-divider").bounds().origin.x.as_f32(),
            500. - 3.
        ));

        drag_divider(window, cx, 500., 900.);
        assert_eq!(shell.read(cx).sidebar().width, SidebarWidth::Custom(560.));
        assert!(near(width_of(window, cx, "sidebar"), 560.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn releasing_far_left_collapses_into_the_rail(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        drag_divider(window, cx, SIDEBAR, 120.);
        assert_eq!(shell.read(cx).sidebar().mode, SidebarMode::Rail);
        assert!(near(width_of(window, cx, "sidebar"), 56.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn releasing_near_the_default_width_restores_the_default(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        drag_divider(window, cx, SIDEBAR, 460.);
        assert_eq!(shell.read(cx).sidebar().width, SidebarWidth::Custom(460.));

        drag_divider(window, cx, 460., SIDEBAR + 5.);
        assert_eq!(shell.read(cx).sidebar().width, SidebarWidth::Default);
        assert!(near(width_of(window, cx, "sidebar"), SIDEBAR));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_drag_that_returns_to_its_start_is_not_a_click(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        let start = window.find("sidebar-divider").bounds().center();
        window.pointer_down(start, MouseButton::Left, cx);
        window.pointer_move(point(px(500.), px(500.)), Some(MouseButton::Left), cx);
        assert!(near(width_of(window, cx, "sidebar"), 500.));

        let back = point(px(SIDEBAR + 1.), start.y);
        window.pointer_move(back, Some(MouseButton::Left), cx);
        window.pointer_up(back, MouseButton::Left, cx);

        let sidebar = shell.read(cx).sidebar();
        assert_eq!(sidebar.mode, SidebarMode::Full);
        assert_eq!(sidebar.width, SidebarWidth::Default);
    })
    .unwrap();
}

#[gpui_kit::test]
fn hiding_the_sidebar_during_a_drag_does_not_stick(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        // Press the divider and move the pointer without releasing it.
        let start = window.find("sidebar-divider").bounds().center();
        window.pointer_down(start, MouseButton::Left, cx);
        window.pointer_move(point(px(500.), px(500.)), Some(MouseButton::Left), cx);
        assert!(near(width_of(window, cx, "sidebar"), 500.));

        window.click("sidebar-toggle", cx);
        assert_eq!(shell.read(cx).sidebar().mode, SidebarMode::Hidden);

        window.click("sidebar-toggle", cx);
        let shown = shell.read(cx).sidebar();
        assert_eq!(shown.mode, SidebarMode::Full);
        assert!(near(width_of(window, cx, "sidebar"), shown.resolve(1826.)));
    })
    .unwrap();
}

#[gpui_kit::test]
fn navigation_buttons_switch_the_main_pane(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        assert!(window.find("workspace-placeholder").visible());

        window.click("nav-dashboard", cx);
        assert_eq!(shell.read(cx).route(), Route::Dashboard);
        assert!(window.find("dashboard-placeholder").visible());
        assert!(window.try_find("title-session-group").is_none());

        window.click("nav-mission-control", cx);
        assert_eq!(shell.read(cx).route(), Route::MissionControl);
        assert!(window.find("mission-control-placeholder").visible());
        assert!(window.find("title-status-pill").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn labels_follow_the_interface_language(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        onerust_ui::set_locale("en");
        window.render_frame(cx);
        assert_eq!(window.find("nav-dashboard").label(), Some("Dashboard"));
        assert_eq!(window.find("nav-mission-control").label(), Some("Overview"));

        onerust_ui::set_locale("zh-CN");
        window.render_frame(cx);
        assert_eq!(window.find("nav-dashboard").label(), Some("看板"));
        assert_eq!(window.find("nav-mission-control").label(), Some("总览"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_title_bar_follows_the_route(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        onerust_ui::set_locale("en");
        window.render_frame(cx);
        // The workspace names its project and shows the machine's load.
        assert_eq!(window.find("title-tab").label(), Some("[acme-api]"));
        assert!(window.find("title-system-load").visible());
        assert!(window.try_find("dashboard-refresh").is_none());

        // The dashboard has neither a session nor a load to show.
        window.click("nav-dashboard", cx);
        window.render_frame(cx);
        assert_eq!(window.find("title-tab").label(), Some("Dashboard"));
        assert!(window.try_find("title-system-load").is_none());
        assert!(window.find("dashboard-refresh").visible());

        window.click("nav-mission-control", cx);
        window.render_frame(cx);
        assert_eq!(window.find("title-tab").label(), Some("[acme-api]"));
        assert!(window.find("title-system-load").visible());
    })
    .unwrap();
}
