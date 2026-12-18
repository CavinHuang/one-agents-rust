mod support;

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui_kit::test::{TestEventExt as _, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ElementId, Entity, MouseButton, TestAppContext, Window,
    point, px,
};
use onerust_ui::shell::{AppShell, Preset, Route, SidebarMode, SidebarWidth};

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
        // space left between the side controls. Its width follows the agent's
        // name, and never is less than the reference's.
        let capsule = window.find("title-session-group").bounds();
        assert!(capsule.size.width.as_f32() >= 253.5);
        assert!(near(capsule.size.height.as_f32(), 28.));
        assert!(near(capsule.center().x.as_f32(), 913.));
        assert!(near(capsule.center().y.as_f32(), 20.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_title_bar_keeps_the_reference_measures(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        // Where the text is the same, the figures stand where they do in the
        // reference. Text is wider in a test window than on screen, so the
        // labels of the load are not measured here.
        let agent = window.find("title-agent").bounds();
        let quota = window.find("title-quota").bounds();
        assert!(agent.size.width.as_f32() >= 124.5);
        assert!(near(quota.size.width.as_f32(), 126.));
        // The quota begins one point after the agent: the line between them.
        assert!(near(
            quota.origin.x.as_f32(),
            (agent.origin.x + agent.size.width).as_f32() + 1.
        ));
        let ring = window.find("title-ring").bounds();
        assert!(near(ring.origin.x.as_f32(), quota.origin.x.as_f32() + 11.));
        assert!(near(ring.size.width.as_f32(), 15.));
        assert!(near(ring.size.height.as_f32(), 15.));
        // It sits half a point under the middle of the capsule, as in the reference.
        let capsule = window.find("title-session-group").bounds();
        assert!(near(ring.origin.y.as_f32(), capsule.origin.y.as_f32() + 7.));

        let sparkline = window.find("title-sparkline").bounds();
        assert!(near(sparkline.size.width.as_f32(), 22.));
        assert!(near(sparkline.size.height.as_f32(), 11.));

        let divider = window.find("title-divider").bounds();
        if cfg!(windows) {
            let controls = window.find("window-controls").bounds();
            assert!(divider.right() < controls.left());
            assert!(
                near(divider.origin.x.as_f32(), controls.left().as_f32() - 29.),
                "{divider:?} {controls:?}"
            );
        } else {
            assert!(near(divider.origin.x.as_f32(), 1779.));
        }
        assert!(near(divider.origin.y.as_f32(), 14.));
        assert!(near(divider.size.height.as_f32(), 13.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_session_that_waits_is_named_by_its_state_in_the_title_bar(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell_with(cx, DESKTOP, support::waiting_workspace());

    cx.update_window(window.into(), |_, window, cx| {
        onerust_ui::set_locale("en");
        window.render_frame(cx);
        assert_eq!(
            window.find("title-agent").label(),
            Some("Antigravity · Waiting for you")
        );
        // The quota steps aside for the state.
        assert!(window.try_find("title-quota").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_project_without_a_session_says_how_to_start(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) =
        support::open_shell_with(cx, DESKTOP, support::project_without_sessions());

    cx.update_window(window.into(), |_, window, cx| {
        onerust_ui::set_locale("en");
        window.render_frame(cx);
        assert!(window.try_find("terminal").is_none());
        assert!(window.find("ready-stage").visible());
        assert_eq!(
            window.find("change-folder").label(),
            Some("Change project folder…")
        );
        // With no session to describe, the capsule is gone too.
        assert!(window.try_find("title-session-group").is_none());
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
        assert!(window.find("terminal").visible());

        window.click("nav-dashboard", cx);
        assert_eq!(shell.read(cx).route(), Route::Dashboard);
        assert!(window.find("dashboard").visible());
        assert!(window.try_find("title-session-group").is_none());

        window.click("nav-mission-control", cx);
        assert_eq!(shell.read(cx).route(), Route::MissionControl);
        assert!(window.find("mission-control").visible());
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
        assert_eq!(
            window.find("nav-mission-control").label(),
            Some(if cfg!(windows) {
                "All ready"
            } else {
                "Overview"
            })
        );

        onerust_ui::set_locale("zh-CN");
        window.render_frame(cx);
        assert_eq!(window.find("nav-dashboard").label(), Some("统计看板"));
        assert_eq!(
            window.find("nav-mission-control").label(),
            Some(if cfg!(windows) {
                "全部就绪"
            } else {
                "总览"
            })
        );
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
        // The workspace names its project, shows the machine's load and
        // keeps the session's history within reach.
        assert_eq!(window.find("title-tab").label(), Some("[acme-api]"));
        assert!(window.find("title-system-load").visible());
        assert!(window.find("session-history").visible());
        assert!(window.try_find("dashboard-refresh").is_none());

        // The dashboard has neither a session nor a load to show.
        window.click("nav-dashboard", cx);
        window.render_frame(cx);
        assert_eq!(window.find("title-tab").label(), Some("Dashboard"));
        assert!(window.try_find("title-system-load").is_none());
        assert!(window.try_find("session-history").is_none());
        assert!(window.find("usage-refresh").visible());

        window.click("nav-mission-control", cx);
        window.render_frame(cx);
        assert_eq!(window.find("title-tab").label(), Some("[acme-api]"));
        assert!(window.find("title-system-load").visible());
    })
    .unwrap();
}

/// Where an element sits: top, height, left and width, in points.
fn frame_of(window: &mut Window, id: impl Into<ElementId>) -> (f32, f32, f32, f32) {
    let bounds = window.find(id).bounds();
    (
        bounds.origin.y.as_f32(),
        bounds.size.height.as_f32(),
        bounds.origin.x.as_f32(),
        bounds.size.width.as_f32(),
    )
}

#[gpui_kit::test]
fn a_narrow_sidebar_shows_only_the_new_button_icon(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        let wide = width_of(window, cx, "new-session");
        drag_divider(window, cx, SIDEBAR, 225.);
        let narrow = width_of(window, cx, "new-session");
        assert!(narrow < wide - 20., "narrow {narrow}, wide {wide}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn long_names_stay_inside_the_sidebar(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell_with(cx, DESKTOP, support::long_names());

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        let list = window.find("project-list").bounds();
        let sidebar = window.find("sidebar").bounds();
        let card = window
            .find(ElementId::NamedInteger("session-card".into(), 0))
            .bounds();
        let updated = window
            .find(ElementId::NamedInteger("session-updated".into(), 0))
            .bounds();
        // The card keeps the width of the list minus its own margins.
        assert!(near(
            card.size.width.as_f32(),
            (list.size.width - px(28.)).as_f32()
        ));
        assert!(card.right() <= sidebar.right());
        assert!(updated.right() <= card.right());
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_empty_workspace_shows_no_session(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell_with(cx, DESKTOP, support::empty_workspace());

    cx.update_window(window.into(), |_, window, cx| {
        onerust_ui::set_locale("en");
        window.render_frame(cx);
        assert!(window.find("sidebar").visible());
        assert!(window.try_find("title-tab").is_none());
        assert!(window.try_find("title-session-group").is_none());
        assert_eq!(
            window.find("dock").label(),
            Some(onerust_ui::text("sidebar.all_ready").as_str())
        );

        window.click("sidebar-divider", cx);
        assert!(near(width_of(window, cx, "sidebar"), 56.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_dock_names_the_most_urgent_state(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) = support::open_shell_with(cx, DESKTOP, support::waiting_workspace());

    cx.update_window(window.into(), |_, window, cx| {
        onerust_ui::set_locale("en");
        window.render_frame(cx);
        assert_ne!(
            window.find("dock").label(),
            Some(onerust_ui::text("sidebar.all_ready").as_str())
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_waiting_session_lights_up_the_shell(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell_with(cx, DESKTOP, support::waiting_workspace());

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        // The dock keeps its place and its height; its message becomes a
        // capsule with the key that leads to the waiting session. Its box is
        // the reference's, whatever the words in it weigh.
        let dock = window.find("dock").bounds();
        assert_eq!(frame_of(window, "dock"), (971., 38., 0., 364.));
        let pill = window.find("dock-pill").bounds();
        assert!(near(pill.size.height.as_f32(), 26.), "{pill:?}");
        assert!(near(pill.origin.x.as_f32(), 8.), "{pill:?}");
        assert!(near(pill.origin.y.as_f32() - dock.origin.y.as_f32(), 6.));
        let lamp = window.find("dock-lamp").bounds();
        assert!(near(lamp.size.width.as_f32(), 6.) && near(lamp.size.height.as_f32(), 6.));
        assert!(near(lamp.origin.x.as_f32() - pill.origin.x.as_f32(), 13.));
        assert!(near(lamp.center().y.as_f32(), pill.center().y.as_f32()));
        let key = window.find("dock-key").bounds();
        assert!(near(key.size.width.as_f32(), 23.), "{key:?}");
        assert!(near(key.size.height.as_f32(), 20.), "{key:?}");
        assert!(near(key.center().y.as_f32(), pill.center().y.as_f32()));
        assert!(
            near(key.right().as_f32() - pill.right().as_f32(), -9.),
            "{key:?} {pill:?}"
        );

        // The handle on the divider stays where it was, in the same box.
        let row = window
            .find(ElementId::NamedInteger("session-card".into(), 0))
            .bounds();
        let tab = window.find("session-tab").bounds();
        assert!(near(tab.size.height.as_f32(), 43.) && near(tab.size.width.as_f32(), 2.));
        assert!(near(tab.center().y.as_f32(), row.center().y.as_f32()));
        assert!(near(tab.origin.x.as_f32(), 364.));

        // A strip for the waiting agent hugs the window's right edge.
        let strip = window
            .find(ElementId::NamedInteger("edge-strip".into(), 0))
            .bounds();
        assert!(near(strip.size.width.as_f32(), 9.) && near(strip.size.height.as_f32(), 34.));
        assert!(near(strip.origin.y.as_f32(), 50.), "{strip:?}");
        assert!(near(strip.right().as_f32(), 1826.), "{strip:?}");

        // The rail keeps the strip and the lit handle.
        window.click("sidebar-divider", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let strip = window
            .find(ElementId::NamedInteger("edge-strip".into(), 0))
            .bounds();
        assert!(near(strip.right().as_f32(), 1826.) && near(strip.origin.y.as_f32(), 50.));
        let tab = window.find("session-tab").bounds();
        assert!(near(tab.origin.x.as_f32(), 56. - 1.2), "{tab:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn only_agents_with_a_waiting_session_get_a_strip(cx: &mut TestAppContext) {
    let (idle, _shell) = support::open_shell(cx, DESKTOP);
    cx.update_window(idle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("edge-strips").is_none());
        assert!(window.try_find("dock-pill").is_none());
        let lamp = window.find("dock-lamp").bounds();
        assert!(near(lamp.size.width.as_f32(), 7.) && near(lamp.origin.x.as_f32(), 13.));
        if cfg!(windows) {
            assert!(window.find("sidebar-prompt-search").visible());
        }
    })
    .unwrap();

    let (window, _shell) = support::open_shell_with(cx, DESKTOP, support::two_waiting_agents());
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        // One strip per agent that waits, one under the other with a gap.
        let first = window
            .find(ElementId::NamedInteger("edge-strip".into(), 0))
            .bounds();
        let second = window
            .find(ElementId::NamedInteger("edge-strip".into(), 1))
            .bounds();
        assert!(near(first.origin.y.as_f32(), 50.) && near(first.size.height.as_f32(), 34.));
        assert!(near(
            second.origin.y.as_f32() - first.origin.y.as_f32(),
            42.
        ));
        assert!(near(first.origin.x.as_f32(), second.origin.x.as_f32()));
        assert!(
            window
                .try_find(ElementId::NamedInteger("edge-strip".into(), 2))
                .is_none()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_sidebar_follows_the_measured_layout(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        // Where each part of the sidebar sits: top, height, left, width. The
        // numbers are read off the reference screenshot.
        assert_eq!(frame_of(window, "identity"), (40., 92., 0., 364.));
        // The mark and the name form one group, centred in the sidebar.
        let mark = window.find("identity-mark").bounds();
        let name = window.find("identity-name").bounds();
        assert!(near(mark.size.width.as_f32(), 21.));
        assert!(near(mark.size.height.as_f32(), 21.));
        assert!(near((mark.origin.x + name.right()).as_f32() / 2., 182.));
        assert!(near(mark.center().y.as_f32(), name.center().y.as_f32()));
        assert_eq!(frame_of(window, "navigation"), (132., 32., 0., 364.));
        assert_eq!(frame_of(window, "plugin-navigation"), (169., 26., 0., 364.));
        assert_eq!(frame_of(window, "section-header"), (212., 24., 0., 364.));
        // One card encloses the project's header, its files row and its sessions.
        assert_eq!(
            frame_of(window, ElementId::NamedInteger("project-group".into(), 0)),
            (238., 136., 8., 348.)
        );
        assert_eq!(
            frame_of(window, ElementId::NamedInteger("project-card".into(), 0)),
            (239., 68., 9., 346.)
        );
        assert_eq!(
            frame_of(window, ElementId::NamedInteger("session-card".into(), 0)),
            (308., 60., 14., 336.)
        );
        assert_eq!(frame_of(window, "checklist-capsule"), (940., 26., 8., 348.));
        assert_eq!(frame_of(window, "dock"), (971., 38., 0., 364.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_focused_session_is_marked_on_the_divider(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        // A 43-point handle on the divider, centred on the focused session's
        // row and starting just outside the session card.
        let row = window
            .find(ElementId::NamedInteger("session-card".into(), 0))
            .bounds();
        let tab = window.find("session-tab").bounds();
        assert!(near(tab.origin.y.as_f32(), 316.5), "{tab:?}");
        assert!(near(tab.size.height.as_f32(), 43.), "{tab:?}");
        assert!(near(tab.origin.x.as_f32(), 364.), "{tab:?}");
        assert!(near(tab.size.width.as_f32(), 2.), "{tab:?}");
        assert!(
            near(tab.center().y.as_f32(), row.center().y.as_f32()),
            "tab {tab:?}, row {row:?}"
        );
        assert!(tab.origin.x >= row.right());

        // The rail marks its session tile the same way, on its own edge.
        window.click("sidebar-divider", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let tab = window.find("session-tab").bounds();
        assert!(near(tab.origin.x.as_f32(), 56. - 1.2), "{tab:?}");
        assert!(near(tab.center().y.as_f32(), 253.), "{tab:?}");

        window.click("rail-expand", cx);
        window.render_frame(cx);
        assert!(near(
            window.find("session-tab").bounds().origin.y.as_f32(),
            316.5
        ));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_rail_follows_the_measured_layout(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        window.click("sidebar-divider", cx);
        // Where each part of the rail sits: top, height, left and width. The
        // numbers are read off the reference screenshot, which is at 70%. Every
        // tile is 40 points wide and centred in the rail, inside its border.
        let tile = |window: &mut Window, id: &'static str, top: f32, height: f32| {
            let frame = frame_of(window, id);
            assert_eq!((frame.0, frame.1, frame.3), (top, height, 40.), "{id}");
            assert!(near(frame.2, 8.), "{id}: {frame:?}");
        };
        let mark = frame_of(window, "rail-mark");
        assert_eq!((mark.0, mark.1, mark.3), (41., 56., 56.));
        assert!(near(mark.2, 0.));
        tile(window, "rail-dashboard", 100., 32.);
        tile(window, "rail-mission-control", 132., 40.);
        tile(window, "rail-new-session", 180., 34.);
        // A session's row is as wide as the rail; its tile sits centred in it.
        let row = frame_of(window, ElementId::NamedInteger("rail-session".into(), 0));
        assert_eq!((row.0, row.1, row.3), (233., 40., 56.));
        assert!(near(row.2, 0.));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_project_without_sessions_is_not_marked_on_the_divider(cx: &mut TestAppContext) {
    let (window, _shell) =
        support::open_shell_with(cx, DESKTOP, support::project_without_sessions());

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("session-tab").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_project_without_sessions_has_nothing_to_show_in_the_title_bar(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, _shell) =
        support::open_shell_with(cx, DESKTOP, support::project_without_sessions());

    cx.update_window(window.into(), |_, window, cx| {
        onerust_ui::set_locale("en");
        window.render_frame(cx);
        assert_eq!(window.find("title-tab").label(), Some("[acme-api]"));
        assert!(window.try_find("title-session-group").is_none());
        assert!(
            window
                .find(ElementId::NamedInteger("project-card".into(), 0))
                .visible()
        );
        assert!(
            window
                .try_find(ElementId::NamedInteger("session-card".into(), 0))
                .is_none()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_rail_grows_back_to_the_width_it_had(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        drag_divider(window, cx, SIDEBAR, 500.);
        window.click("sidebar-divider", cx);
        assert_eq!(shell.read(cx).sidebar().mode, SidebarMode::Rail);

        window.click("rail-expand", cx);
        assert_eq!(shell.read(cx).sidebar().mode, SidebarMode::Full);
        assert!(near(width_of(window, cx, "sidebar"), 500.));
    })
    .unwrap();
}

/// Draw a frame of the window, and deliver what drawing it asked for.
fn settle(cx: &mut TestAppContext, window: impl Into<AnyWindowHandle>) {
    cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
}

/// Make the window the active one, as when the user clicks on it.
fn activate(cx: &mut TestAppContext, window: impl Into<AnyWindowHandle>) {
    cx.update_window(window.into(), |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
}

/// Let `milliseconds` of the test clock pass, and run what they wake up.
fn pass(cx: &mut TestAppContext, milliseconds: u64) {
    cx.executor()
        .advance_clock(Duration::from_millis(milliseconds));
    cx.run_until_parked();
}

/// Counts the redraws the shell asks for from now on.
fn count_redraws(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> Rc<Cell<usize>> {
    let asked = Rc::new(Cell::new(0));
    let counting = asked.clone();
    cx.update(|cx| cx.observe(shell, move |_, _| counting.set(counting.get() + 1)))
        .detach();
    asked
}

#[gpui_kit::test]
fn the_backdrop_covers_the_window(cx: &mut TestAppContext) {
    let (window, _shell) = support::open_shell(cx, DESKTOP);

    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("backdrop").bounds(), window.bounds());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_moving_backdrop_asks_for_its_next_frame_when_it_is_due(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);
    let asked = count_redraws(cx, &shell);
    settle(cx, window);
    asked.set(0);

    // A window that is not the active one holds still: nobody is watching.
    pass(cx, 200);
    assert_eq!(asked.get(), 0);

    // Click into it, and the rain moves.
    activate(cx, window);
    settle(cx, window);
    asked.set(0);

    // Half a frame of the rain later, nothing has been asked for.
    pass(cx, 16);
    assert_eq!(asked.get(), 0);

    // A frame of the rain is a thirtieth of a second.
    pass(cx, 18);
    assert_eq!(asked.get(), 1);
    settle(cx, window);
    let elapsed = shell.read_with(cx, |shell, _| shell.backdrop().elapsed());
    assert!((elapsed - 0.034).abs() < 0.002, "{elapsed}");
    // Drawing that frame asked for nothing more until the next one is due.
    assert_eq!(asked.get(), 1);
}

#[gpui_kit::test]
fn a_frozen_or_still_backdrop_asks_for_no_frame(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);
    let asked = count_redraws(cx, &shell);
    activate(cx, window);
    let elapsed =
        |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.backdrop().elapsed());

    // Frozen: the scene keeps the frame it has.
    shell.update(cx, |shell, _| shell.backdrop_mut().set_eco(true));
    settle(cx, window);
    asked.set(0);
    let frozen = elapsed(cx);
    pass(cx, 2_000);
    assert_eq!(asked.get(), 0);
    settle(cx, window);
    assert_eq!(elapsed(cx), frozen);

    // Let go, it moves again.
    shell.update(cx, |shell, _| shell.backdrop_mut().set_eco(false));
    settle(cx, window);
    asked.set(0);
    pass(cx, 40);
    assert_eq!(asked.get(), 1);

    // A plain surface has nothing to move.
    shell.update(cx, |shell, _| shell.backdrop_mut().set_preset(Preset::Off));
    settle(cx, window);
    asked.set(0);
    cx.update_window(window.into(), |_, window, _| {
        assert!(window.try_find("backdrop").is_none());
    })
    .unwrap();
    pass(cx, 2_000);
    assert_eq!(asked.get(), 0);

    // Nor does anything move while the system asks for less motion.
    shell.update(cx, |shell, _| {
        shell.backdrop_mut().set_preset(Preset::Rainy)
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    settle(cx, window);
    asked.set(0);
    let still = elapsed(cx);
    pass(cx, 2_000);
    assert_eq!(asked.get(), 0);
    settle(cx, window);
    assert_eq!(elapsed(cx), still);

    // Another window comes to the front: this one holds still again.
    cx.update(|cx| cx.set_reduce_motion(false));
    let (other, _other) = support::open_shell(cx, MINIMUM);
    activate(cx, other);
    settle(cx, other);
    settle(cx, window);
    asked.set(0);
    pass(cx, 2_000);
    assert_eq!(asked.get(), 0);
}

#[gpui_kit::test]
fn the_star_field_moves_faster_while_a_meteor_is_in_it(cx: &mut TestAppContext) {
    let (window, shell) = support::open_shell(cx, DESKTOP);
    let asked = count_redraws(cx, &shell);
    activate(cx, window);
    shell.update(cx, |shell, _| {
        shell.backdrop_mut().set_preset(Preset::Starfall)
    });
    settle(cx, window);

    // Alone, the stars twinkle twelve times a second.
    asked.set(0);
    pass(cx, 40);
    assert_eq!(asked.get(), 0);

    // A finished agent sends meteors across, and the scene keeps up with them.
    shell.update(cx, |shell, _| shell.backdrop().celebrate());
    settle(cx, window);
    asked.set(0);
    pass(cx, 20);
    assert_eq!(asked.get(), 0);
    pass(cx, 20);
    assert_eq!(asked.get(), 1);
}

#[cfg(windows)]
#[gpui_kit::test]
fn custom_caption_keeps_native_controls_outside_the_client_actions(cx: &mut TestAppContext) {
    let (window, _) = support::open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.render_frame(c);
        let drag = w.find("title-drag-gap").bounds();
        let menu = w.find("app-menu").bounds();
        let tab = w.find("title-tab").bounds();
        let caption = w.find("window-controls").bounds();
        assert!(menu.right() < drag.left());
        assert!(tab.right() < drag.left());
        assert!(drag.right() < caption.left());
        w.click("app-menu", c);
        assert!(w.find("app-menu-commands").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn sidebar_brand_keeps_a_gutter_at_120_percent_in_a_narrow_window(cx: &mut TestAppContext) {
    let (window, _) = support::open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        use gpui_kit::ElementId;

        w.click("app-menu", c);
        w.click(ElementId::NamedInteger("app-scale".into(), 3), c);
        w.press("escape", c);
        w.render_frame(c);

        let frame = w.find("identity").bounds();
        let mark = w.find("identity-mark").bounds();
        let name = w.find("identity-name").bounds();
        assert!(mark.left().as_f32() >= frame.left().as_f32() + 8.);
        assert!(name.right().as_f32() <= frame.right().as_f32() - 8.);
    })
    .unwrap();
}

#[gpui_kit::test]
fn narrow_zoom_keeps_the_chinese_dashboard_label_and_navigation(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    onerust_ui::set_locale("zh-CN");
    let (window, shell) = support::open_shell(cx, MINIMUM);
    cx.update_window(window.into(), |_, w, c| {
        w.click("app-menu", c);
        w.click(ElementId::NamedInteger("app-scale".into(), 3), c);
        w.press("escape", c);
        w.render_frame(c);

        let sidebar = w.find("sidebar").bounds();
        assert!(near(
            sidebar.size.width.as_f32(),
            MINIMUM.width.as_f32() * 0.2
        ));
        let dash = w.find("nav-dashboard");
        let label = w.find("nav-dashboard-label");
        assert_eq!(dash.label(), Some("统计看板"));
        assert!(label.visible());
        // Measure allocated space, not the test renderer's fallback glyph width.
        // Four full-size ideographs at 120% need about 57.6 logical points.
        let content = w.find("nav-dashboard-content").bounds();
        let icon = w.find("nav-dashboard-icon").bounds();
        assert!(
            (content.size.width - icon.size.width).as_f32() >= 57.6,
            "{content:?} {icon:?}"
        );
        assert!(label.bounds().right() < dash.bounds().right());
        assert!(w.find("nav-overview-label").visible());
        w.click("nav-dashboard", c);
        assert_eq!(shell.read(c).route(), Route::Dashboard);
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn windows_sidebar_matches_ready_count_plugins_and_collapsed_project(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let (window, shell) = support::open_shell(cx, gpui_kit::size(px(1280.), px(720.)));
    cx.update_window(window.into(), |_, w, c| {
        onerust_ui::set_locale("zh-CN");
        w.render_frame(c);
        assert_eq!(w.find("nav-mission-control").label(), Some("全部就绪"));
        assert_eq!(w.find("sidebar-session-count").label(), Some("1 会话"));
        assert!(w.find("sidebar-wechat-indicator").visible());
        assert!(w.find("sidebar-ip-indicator").visible());
        w.click("project-header", c);
        assert_eq!(
            w.find(("collapsed-project-count", 0usize)).label(),
            Some("1")
        );
        assert_eq!(w.find("sidebar-session-count").label(), Some("1 会话"));
        assert!(
            w.try_find(ElementId::NamedInteger("session-card".into(), 0))
                .is_none()
        );
        w.click("project-header", c);
        assert!(
            w.find(ElementId::NamedInteger("session-card".into(), 0))
                .visible()
        );
        w.click("nav-mission-control", c);
        assert_eq!(shell.read(c).route(), Route::MissionControl);
        w.click("app-menu", c);
        w.click(ElementId::NamedInteger("app-scale".into(), 3), c);
        w.press("escape", c);
        w.render_frame(c);
        assert_eq!(w.find("sidebar-session-count").label(), Some("1 会话"));
    })
    .unwrap();
}

#[cfg(windows)]
#[gpui_kit::test]
fn windows_sidebar_uses_only_supplied_model_metadata(cx: &mut TestAppContext) {
    let _language = support::lock_language();
    let mut data = onerust_ui::placeholder::Snapshot::sample();
    let session = &mut data.projects[0].sessions[0];
    session.status = onerust_ui::placeholder::SessionStatus::Stopped;
    session.updated_hours_ago = 30;
    session.activity.phase = 10;
    session.activity.model = Some("fixture-model".into());
    let (window, _) = support::open_shell_with(cx, gpui_kit::size(px(1280.), px(720.)), data);
    cx.update_window(window.into(), |_, w, c| {
        onerust_ui::set_locale("zh-CN");
        w.render_frame(c);
        assert_eq!(w.find("nav-mission-control").label(), Some("全部就绪"));
        assert_eq!(
            w.find(("sidebar-session-model", 0usize)).label(),
            Some("fixture-model")
        );
        let updated = w.find(ElementId::NamedInteger("session-updated".into(), 0));
        assert!(updated.visible());
    })
    .unwrap();
}
