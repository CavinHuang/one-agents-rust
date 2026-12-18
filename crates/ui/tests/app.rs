mod support;

use gpui_kit::{AssetSource as _, TestAppContext, WindowBounds, px, size};
use onerust_ui::{assets, run, theme};

#[gpui_kit::test]
fn the_main_window_starts_useful_and_never_shrinks_below_the_minimum(cx: &mut TestAppContext) {
    support::init(cx);
    let options = cx.update(|cx| run::main_window_options(cx));

    let Some(WindowBounds::Windowed(bounds)) = options.window_bounds else {
        panic!("the window starts windowed");
    };
    assert_eq!(bounds.size, size(px(1280.), px(720.)));
    assert_eq!(options.window_min_size, Some(size(px(960.), px(600.))));
}

#[gpui_kit::test]
fn the_dark_theme_is_active_after_init(cx: &mut TestAppContext) {
    support::init(cx);

    cx.update(|cx| {
        use gpui_kit::component::{ActiveTheme as _, ThemeMode};
        assert_eq!(cx.theme().mode, ThemeMode::Dark);
        assert_eq!(cx.theme().background, gpui_kit::rgb(0x282a36).into());
        assert_eq!(cx.theme().sidebar, gpui_kit::rgb(0x252732).into());
        assert_eq!(cx.theme().green, gpui_kit::rgb(0x50fa7b).into());
        assert_eq!(theme::shell_colors(cx).dock, gpui_kit::rgb(0x262833).into());
    });
}

#[test]
fn the_theme_file_is_valid() {
    let value: serde_json::Value = serde_json::from_str(theme::DARK_THEME).unwrap();
    assert_eq!(value["themes"][0]["name"], "OneRust Dark");
    assert_eq!(value["shell"]["lamp_ready"], "#50fa7b");
}

#[test]
fn every_icon_the_shell_uses_is_bundled() {
    for path in [
        "icons/panel-left.svg",
        "icons/grid-2x2.svg",
        "icons/layers.svg",
        "icons/chevron-down.svg",
        "icons/chevron-right.svg",
        "icons/folder.svg",
        "icons/external-link.svg",
        "icons/sparkles.svg",
        "icons/close.svg",
        "icons/command.svg",
        "icons/sliders-horizontal.svg",
        "icons/sliders-vertical.svg",
        "icons/rotate-ccw-clock.svg",
        "icons/refresh-cw.svg",
        "icons/radar.svg",
        "icons/radio.svg",
    ] {
        let bytes = assets::AppAssets
            .load(path)
            .expect("the asset source is readable")
            .unwrap_or_else(|| panic!("{path} is bundled"));
        assert!(bytes.len() > 100, "{path} has content");
    }
    assert!(assets::AppAssets.load("icons/not-an-icon.svg").is_err());
}

#[gpui_kit::test]
fn native_menus_exist_before_the_first_window_becomes_active(cx: &mut TestAppContext) {
    let _guard = support::lock_language();
    support::init(cx);
    cx.update(|cx| {
        assert!(cx.windows().is_empty());
        let menus = cx.get_menus().unwrap();
        assert_eq!(menus.len(), 5);
        assert_eq!(menus[0].name.as_ref(), "OneRust");
        assert_eq!(menus[3].items.len(), 6);
        assert_eq!(menus[4].items.len(), 22);
    });
}

#[gpui_kit::test]
fn about_dismisses_its_launch_menu_before_returning_to_the_workspace(cx: &mut TestAppContext) {
    use gpui_kit::{AppContext as _, test::TestWindowExt as _};
    let (main, _) = support::open_shell(cx, support::DESKTOP);
    cx.update_window(main.into(), |_, w, c| {
        w.click("app-menu", c);
        assert!(w.find("app-menu-about").visible());
        w.click("app-menu-about", c);
        assert!(w.try_find("workbench-panel").is_none());
    })
    .unwrap();
    cx.run_until_parked();
    let about = cx.update(|c| {
        c.windows()
            .into_iter()
            .find(|handle| *handle != main.into())
            .unwrap()
    });
    cx.simulate_keystrokes(about, "escape");
    cx.update(|c| assert_eq!(c.windows().len(), 1));
}

#[gpui_kit::test]
fn about_window_copies_version_and_reopens(cx: &mut TestAppContext) {
    use gpui_kit::{AppContext as _, test::TestWindowExt};
    use onerust_ui::shell::about::{HEIGHT, VERSION, WIDTH};
    let (main, _) = support::open_shell(cx, support::DESKTOP);
    cx.simulate_keystrokes(main.into(), "cmd-,");
    let open = |cx: &mut TestAppContext| {
        cx.update_window(main.into(), |_, w, c| {
            w.render_frame(c);
            w.click("settings-about", c);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|c| {
            let windows = c.windows();
            assert_eq!(windows.len(), 2);
            windows
                .into_iter()
                .find(|handle| *handle != main.into())
                .unwrap()
        })
    };
    let about = open(cx);
    assert_eq!(open(cx), about);
    cx.update_window(about, |_, w, c| {
        w.render_frame(c);
        assert_eq!(
            w.find("about-window").bounds().size,
            size(px(WIDTH), px(HEIGHT))
        );
        let frame = w.find("about-window").bounds();
        let footer = w.find("about-footer").bounds();
        assert!(w.find("about-footer").visible());
        assert_eq!(
            (frame.bottom() - footer.bottom()).as_f32(),
            if cfg!(windows) { 23. } else { 19. }
        );
        w.click("about-version", c);
        assert_eq!(
            c.read_from_clipboard().unwrap().text().unwrap(),
            format!("OneRust {VERSION}")
        );
    })
    .unwrap();
    cx.simulate_keystrokes(about, "escape");
    cx.update(|c| assert_eq!(c.windows().len(), 1));
    let reopened = open(cx);
    if cfg!(windows) {
        cx.update_window(reopened, |_, w, c| {
            w.render_frame(c);
            c.write_to_clipboard(gpui_kit::ClipboardItem::new_string("".into()));
        })
        .unwrap();
        cx.simulate_keystrokes(reopened, "ctrl-c");
        cx.update(|c| {
            assert_eq!(
                c.read_from_clipboard().unwrap().text().unwrap(),
                format!("OneRust {VERSION}")
            )
        });
    }
    cx.simulate_keystrokes(reopened, if cfg!(windows) { "ctrl-w" } else { "cmd-w" });
    cx.update(|c| assert_eq!(c.windows().len(), 1));
}

#[cfg(windows)]
#[gpui_kit::test]
fn display_commands_use_explicit_targets_and_do_not_lose_the_original_draft(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{AppContext as _, DisplayId, ElementId, test::TestWindowExt as _};
    use onerust_ui::shell::CommandId;
    let _language = support::lock_language();
    let (main, shell) = support::open_shell(cx, support::DESKTOP);
    let other = DisplayId::new(702);
    let target = || ElementId::NamedInteger("display-target".into(), 0);
    let launch = |cx: &mut TestAppContext, command| {
        let title = cx.update(|c| {
            onerust_ui::shell::palette::commands(shell.read(c))
                .into_iter()
                .find(|entry| entry.id == command)
                .unwrap()
                .title
        });
        cx.update_window(main.into(), |_, w, c| {
            w.press("ctrl-k", c);
            w.input(&title, c);
            w.press("enter", c);
            w.render_frame(c);
        })
        .unwrap();
    };
    cx.update_window(main.into(), |_, w, c| {
        w.click("terminal-entry", c);
        w.input("preserve draft without submitting", c);
    })
    .unwrap();

    launch(cx, CommandId::MoveToDisplay);
    cx.update_window(main.into(), |_, w, c| {
        assert!(w.find("display-empty").visible());
        assert!(w.try_find(target()).is_none());
        w.click("display-cancel", c);
    })
    .unwrap();

    cx.simulate_display_added(other, None);
    launch(cx, CommandId::MoveToDisplay);
    cx.update_window(main.into(), |_, w, _| assert!(w.find(target()).visible()))
        .unwrap();
    cx.simulate_display_removed(other);
    cx.update_window(main.into(), |_, w, c| {
        w.render_frame(c);
        assert!(w.try_find(target()).is_none());
        assert!(w.find("display-empty").visible());
        w.press("escape", c);
    })
    .unwrap();

    cx.simulate_display_added(other, None);
    launch(cx, CommandId::OpenOnDisplay);
    cx.update_window(main.into(), |_, w, c| w.click(target(), c))
        .unwrap();
    cx.run_until_parked();
    cx.update(|c| {
        assert_eq!(c.windows().len(), 2);
        let item = shell.read(c).data().focused_session().unwrap();
        assert_eq!(&item.draft, "preserve draft without submitting");
        assert!(item.prompts.is_empty());
    });
}
