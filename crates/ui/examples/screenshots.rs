//! Renders the shell offscreen and writes each screen as a PNG, for comparison
//! with the reference screenshots in `docs/reference/screenshots`.
//!
//! Nothing appears on screen: the window is opened offscreen and read back from
//! the graphics device. Run from the workspace root:
//!
//! cargo run -p onerust-ui --example screenshots -- <output directory> [prefix] [zh-CN|en|zh-TW|ja|ko|es]

use std::{cell::RefCell, path::Path, rc::Rc, sync::Arc};

use gpui_kit::test::{TestEventExt as _, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, ElementId, Entity, HeadlessAppContext,
    Pixels, ScrollDelta, Size, WindowBounds, WindowOptions, point, px, size,
};

use onerust_ui::{
    assets,
    placeholder::{SessionStatus, Snapshot},
    shell::{AppShell, Preset, settings::Tab},
    theme,
};

// These repeat the same-named constants in `crates/ui/tests/support/mod.rs`; an example cannot import the test support module, so they must change together.
// The shots to take: those whose name begins with the given text, or all.
thread_local! {
    static ONLY: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The window the reference screenshots were taken in.
const DESKTOP: Size<Pixels> = size(px(1826.), px(1009.));
/// The smallest window the application allows.
const MINIMUM: Size<Pixels> = size(px(960.), px(600.));
/// A laptop's screen, where the sidebar is narrower.
const LAPTOP: Size<Pixels> = size(px(1512.), px(893.));

fn main() {
    let dir = std::env::args().nth(1).expect("an output directory");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the output directory can be created");
    // Only the shots whose name begins with this, when it is given.
    ONLY.with(|only| *only.borrow_mut() = std::env::args().nth(2));

    for locale in onerust_ui::shell::prefs::Locale::ALL.map(|l| l.code()) {
        if std::env::args()
            .nth(3)
            .is_some_and(|language| language != locale)
        {
            continue;
        }
        onerust_ui::set_locale(locale);
        let prefix = ONLY.with(|only| only.borrow().clone().unwrap_or_default());
        if prefix.is_empty() || prefix.starts_with("about") {
            capture_about(dir, locale, &prefix);
            if !prefix.is_empty() {
                continue;
            }
        }
        if ONLY.with(|only| {
            only.borrow()
                .as_deref()
                .is_none_or(|p| p.is_empty() || p.starts_with("states-"))
        }) {
            states(dir, locale);
            if ONLY.with(|only| {
                only.borrow()
                    .as_deref()
                    .is_some_and(|p| p.starts_with("states-"))
            }) {
                continue;
            }
        }
        if ONLY.with(|only| {
            only.borrow().as_deref().is_none_or(|prefix| {
                "selection-columns".starts_with(prefix) || "selection-links".starts_with(prefix)
            })
        }) {
            let mut cx = context();
            let mut data = Snapshot::sample();
            data.projects[0].sessions[0].prompts = [
                "01   README.md     Markdown",
                "02   main.rs       Rust",
                "03   config.json   JSON",
                "04   usage.csv     CSV",
            ]
            .map(String::from)
            .to_vec();
            let (win, _) = open(&mut cx, MINIMUM, data);
            cx.update_window(win, |_, w, c| {
                w.render_frame(c);
                let bounds = |n| {
                    w.find(ElementId::NamedInteger("terminal-line".into(), n))
                        .bounds()
                };
                let a = bounds(0);
                let b = bounds(3);
                w.change_modifiers(
                    gpui_kit::Modifiers {
                        alt: true,
                        ..Default::default()
                    },
                    c,
                );
                w.drag(
                    point(a.left() + px(78.), a.center().y),
                    point(b.left() + px(201.), b.center().y),
                    c,
                );
                w.change_modifiers(Default::default(), c);
            })
            .unwrap();
            shot(&mut cx, win, dir, &format!("selection-columns-{locale}"));
            click(&mut cx, win, "terminal-entry");
            type_text(
                &mut cx,
                win,
                "https://example.test/docs，https://example.test/help?lang=zh-CN。",
            );
            press(&mut cx, win, "enter");
            draw(&mut cx, win);
            click(
                &mut cx,
                win,
                ElementId::NamedInteger("terminal-link".into(), 4),
            );
            click(
                &mut cx,
                win,
                ElementId::NamedInteger("link-choice".into(), 1),
            );
            shot(&mut cx, win, dir, &format!("selection-links-{locale}"));
            if ONLY.with(|only| {
                only.borrow()
                    .as_deref()
                    .is_some_and(|v| v.starts_with("selection-"))
            }) {
                continue;
            }
        }
        let mut cx = context();
        let (win, _) = open(&mut cx, MINIMUM, Snapshot::sample());
        press(&mut cx, win, "cmd-,");
        click(&mut cx, win, tab(Tab::General));
        shot(&mut cx, win, dir, &format!("audit-language-{locale}"));
        click(&mut cx, win, tab(Tab::Agents));
        shot(&mut cx, win, dir, &format!("audit-agents-{locale}"));
        click(
            &mut cx,
            win,
            ElementId::NamedInteger("settings-agents-account".into(), 1),
        );
        shot(&mut cx, win, dir, &format!("audit-account-{locale}"));
        click(&mut cx, win, "cancel-account");
        press(&mut cx, win, "escape");
        click(&mut cx, win, "new-session");
        shot(&mut cx, win, dir, &format!("audit-project-{locale}"));
        press(&mut cx, win, "escape");
        press(&mut cx, win, "cmd-n");
        click(&mut cx, win, "terminal-entry");
        type_text(&mut cx, win, "echo preview PREVIEW preview");
        press(&mut cx, win, "enter");
        draw(&mut cx, win);
        press(&mut cx, win, "cmd-f");
        type_text(&mut cx, win, "preview");
        shot(&mut cx, win, dir, &format!("audit-search-{locale}"));
        right_click(&mut cx, win, session(1));
        shot(&mut cx, win, dir, &format!("audit-shell-menu-{locale}"));
        click(&mut cx, win, entry(0));
        shot(&mut cx, win, dir, &format!("audit-rename-{locale}"));
        let mut empty = Snapshot::sample();
        empty.projects.clear();
        empty.checklist_done = 0;
        let mut cx = context();
        let (win, _) = open(&mut cx, MINIMUM, empty);
        shot(&mut cx, win, dir, &format!("audit-empty-{locale}"));
        click(&mut cx, win, "reopen");
        click(&mut cx, win, "panel-confirm");
        click(&mut cx, win, "panel-confirm");
        shot(&mut cx, win, dir, &format!("audit-starters-{locale}"));
        click(&mut cx, win, ElementId::NamedInteger("starter".into(), 0));
        shot(&mut cx, win, dir, &format!("audit-draft-{locale}"));
        press(&mut cx, win, "enter");
        type_text(&mut cx, win, "README.md · src/main.rs · Cargo.toml");
        press(&mut cx, win, "enter");
        press(&mut cx, win, "cmd-f");
        type_text(&mut cx, win, "src");
        cx.update_window(win, |_, w, c| {
            w.render_frame(c);
            let bounds = |i| {
                w.find(ElementId::NamedInteger("terminal-line".into(), i))
                    .bounds()
            };
            let first = bounds(0);
            let last = bounds(1);
            w.drag(
                point(first.left() + px(96.), first.top() + px(9.)),
                point(last.left() + px(124.), last.top() + px(9.)),
                c,
            );
        })
        .unwrap();
        shot(&mut cx, win, dir, &format!("audit-selection-{locale}"));
        if ONLY.with(|only| {
            only.borrow()
                .as_deref()
                .is_some_and(|v| v.starts_with("audit-"))
        }) {
            continue;
        }

        let mut cx = context();
        // A synthetic chart keeps the screenshot independent of the system clipboard.
        let mut sample = Snapshot::sample();
        let chart = br##"<svg xmlns="http://www.w3.org/2000/svg" width="560" height="280">
            <rect width="560" height="280" rx="12" fill="#161925"/>
            <path d="M32 60H528M32 110H528M32 160H528M32 210H528" stroke="#393d52"/>
            <path d="M32 210L114 183L196 142L278 162L360 81L442 96L528 38V245H32Z" fill="#323455"/>
            <path d="M32 210L114 183L196 142L278 162L360 81L442 96L528 38" fill="none" stroke="#bdadff" stroke-width="5" stroke-linejoin="round"/>
            <circle cx="528" cy="38" r="8" fill="#bdadff"/>
        </svg>"##;
        sample.projects[0].sessions[0]
            .attachments
            .pending
            .push(Arc::new(gpui_kit::Image::from_bytes(
                gpui_kit::ImageFormat::Svg,
                chart.to_vec(),
            )));
        let (win, _) = open(&mut cx, MINIMUM, sample);
        draw(&mut cx, win);
        cx.run_until_parked();
        shot(&mut cx, win, dir, &format!("attachment-draft-{locale}"));
        click(
            &mut cx,
            win,
            ElementId::NamedInteger("image-preview".into(), 0),
        );
        shot(&mut cx, win, dir, &format!("attachment-preview-{locale}"));
        let mut cx = context();
        let (a, _) = open(&mut cx, MINIMUM, Snapshot::sample());
        let (b, _) = open(&mut cx, MINIMUM, Snapshot::sample());
        for (view, draft) in [(a, "# OneRust · A"), (b, "# OneRust · B")] {
            click(&mut cx, view, "project-files");
            click(&mut cx, view, "sample-files");
            click(&mut cx, view, ElementId::NamedInteger("file".into(), 0));
            click(&mut cx, view, "markdown-edit");
            press(&mut cx, view, "cmd-a");
            type_text(&mut cx, view, draft);
        }
        press(&mut cx, a, "cmd-s");
        press(&mut cx, b, "cmd-s");
        click(&mut cx, b, "compare-draft");
        shot(&mut cx, b, dir, &format!("conflict-{locale}"));
        let mut cx = context();
        let (window, _view) = open(&mut cx, DESKTOP, Snapshot::sample());
        shot(&mut cx, window, dir, &format!("workspace-{locale}"));
        // The same frame without the backdrop, for measuring colors on.
        edit(&mut cx, &_view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        shot(&mut cx, window, dir, &format!("workspace-still-{locale}"));
        edit(&mut cx, &_view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Rainy)
        });
        for (id, name) in [
            ("new-session", "new-project"),
            ("wheel-launch", "wheel"),
            ("checklist-capsule", "checklist"),
            ("session-history", "prompts"),
            ("title-system-load", "resources"),
        ] {
            click(&mut cx, window, id);
            shot(&mut cx, window, dir, &format!("{name}-{locale}"));
            press(&mut cx, window, "escape");
        }
        click(&mut cx, window, "project-files");
        shot(&mut cx, window, dir, &format!("files-{locale}"));
        click(&mut cx, window, "changes-tab");
        shot(&mut cx, window, dir, &format!("files-changes-{locale}"));
        click(&mut cx, window, "browse-files");
        click(&mut cx, window, "sample-files");
        right_click(&mut cx, window, ElementId::NamedInteger("file".into(), 1));
        shot(&mut cx, window, dir, &format!("files-menu-{locale}"));
        press(&mut cx, window, "escape");
        click(&mut cx, window, ElementId::NamedInteger("file".into(), 0));
        shot(&mut cx, window, dir, &format!("markdown-{locale}"));
        click(&mut cx, window, "markdown-edit");
        shot(&mut cx, window, dir, &format!("editor-{locale}"));
        type_text(&mut cx, window, "Notes");
        click(&mut cx, window, "cancel-edit");
        shot(&mut cx, window, dir, &format!("discard-{locale}"));
        click(&mut cx, window, "discard-edit");
        click(&mut cx, window, "close-files");
        click(&mut cx, window, "nav-dashboard");
        shot(&mut cx, window, dir, &format!("dashboard-{locale}"));
        for i in 1..=2 {
            click(&mut cx, window, ElementId::NamedInteger("group".into(), i));
            shot(&mut cx, window, dir, &format!("breakdown-{i}-{locale}"));
        }
        click(&mut cx, window, "composition-link");
        shot(&mut cx, window, dir, &format!("usage-end-{locale}"));
        click(&mut cx, window, "nav-mission-control");
        shot(&mut cx, window, dir, &format!("mission-control-{locale}"));
        click(&mut cx, window, "sidebar-divider");
        shot(&mut cx, window, dir, &format!("rail-{locale}"));

        let mut cx = context();
        let (window, _view) = open(&mut cx, MINIMUM, Snapshot::sample());
        shot(&mut cx, window, dir, &format!("minimum-{locale}"));
        click(&mut cx, window, "nav-dashboard");
        shot(&mut cx, window, dir, &format!("minimum-dashboard-{locale}"));
        click(&mut cx, window, "nav-mission-control");
        shot(&mut cx, window, dir, &format!("minimum-matrix-{locale}"));

        let mut cx = context();
        let (window, _view) = open(&mut cx, DESKTOP, Snapshot::sample());
        click(&mut cx, window, "nav-dashboard");
        click(&mut cx, window, "usage-refresh");
        shot(&mut cx, window, dir, &format!("syncing-{locale}"));
        let mut cx = context();
        let (window, _) = open(&mut cx, DESKTOP, Snapshot::sample());
        for width in [240, 257, 274, 290, 307, 325] {
            cx.update_window(window, |_, w, c| {
                let start = w.find("sidebar-divider").bounds().center();
                let end = point(px(width as f32), start.y);
                w.pointer_down(start, gpui_kit::MouseButton::Left, c);
                w.pointer_move(end, Some(gpui_kit::MouseButton::Left), c);
                w.pointer_up(end, gpui_kit::MouseButton::Left, c);
            })
            .unwrap();
            shot(&mut cx, window, dir, &format!("sidebar-{width}-{locale}"));
        }
        // A session that waits for the user lights the shell up in the color
        // of that state and puts a strip at the window's edge. The scene is
        // left on for the first shot and switched off for measuring on.
        let mut cx = context();
        let (window, _view) = open(&mut cx, DESKTOP, waiting());
        shot(&mut cx, window, dir, &format!("workspace-waiting-{locale}"));
        edit(&mut cx, &_view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        shot(
            &mut cx,
            window,
            dir,
            &format!("workspace-waiting-still-{locale}"),
        );

        // The same on a laptop's screen, where the sidebar is narrower.
        let mut cx = context();
        let (window, _view) = open(&mut cx, LAPTOP, waiting());
        edit(&mut cx, &_view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        shot(
            &mut cx,
            window,
            dir,
            &format!("laptop-waiting-still-{locale}"),
        );
        click(&mut cx, window, "sidebar-divider");
        shot(
            &mut cx,
            window,
            dir,
            &format!("rail-waiting-still-{locale}"),
        );

        // The command palette, brought up by its key, with nothing and then
        // with something typed. The scene is off, so its colors can be
        // measured on it.
        let mut cx = context();
        let (window, view) = open(&mut cx, DESKTOP, Snapshot::sample());
        edit(&mut cx, &view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        press(&mut cx, window, "cmd-k");
        shot(&mut cx, window, dir, &format!("palette-still-{locale}"));
        type_text(&mut cx, window, "start");
        shot(
            &mut cx,
            window,
            dir,
            &format!("palette-query-still-{locale}"),
        );

        // The settings, brought up by their key: each tab from the top, and
        // the two tabs that are taller than their window as far down as they
        // go.
        let mut cx = context();
        let (window, _view) = open(&mut cx, DESKTOP, Snapshot::sample());
        press(&mut cx, window, "cmd-,");
        shot(
            &mut cx,
            window,
            dir,
            &format!("settings-appearance-{locale}"),
        );
        scroll(&mut cx, window);
        shot(
            &mut cx,
            window,
            dir,
            &format!("settings-appearance-end-{locale}"),
        );
        click(&mut cx, window, "settings-font");
        shot(&mut cx, window, dir, &format!("font-menu-{locale}"));
        press(&mut cx, window, "escape");
        click(&mut cx, window, tab(Tab::General));
        shot(&mut cx, window, dir, &format!("settings-general-{locale}"));
        scroll(&mut cx, window);
        shot(
            &mut cx,
            window,
            dir,
            &format!("settings-general-end-{locale}"),
        );
        for (pane, name) in [
            (Tab::Proxy, "proxy"),
            (Tab::System, "system"),
            (Tab::Plugins, "plugins"),
        ] {
            click(&mut cx, window, tab(pane));
            shot(&mut cx, window, dir, &format!("settings-{name}-{locale}"));
        }
        click(&mut cx, window, tab(Tab::Agents));
        shot(&mut cx, window, dir, &format!("settings-agents-{locale}"));
        click(&mut cx, window, "settings-agents-connect");
        shot(&mut cx, window, dir, &format!("guide-theme-{locale}"));
        click(&mut cx, window, "guide-theme-next");
        shot(&mut cx, window, dir, &format!("guide-{locale}"));
        click(&mut cx, window, "panel-confirm");
        shot(&mut cx, window, dir, &format!("guide-next-{locale}"));
        press(
            &mut cx,
            window,
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
        );
        type_text(&mut cx, window, "~/Desktop");
        shot(&mut cx, window, dir, &format!("guide-warning-{locale}"));
        click(
            &mut cx,
            window,
            ElementId::NamedInteger("guide-install".into(), 3),
        );
        shot(&mut cx, window, dir, &format!("guide-confirm-{locale}"));
        click(&mut cx, window, "install-confirm");
        cx.run_until_parked();
        cx.advance_clock(std::time::Duration::from_millis(500));
        cx.run_until_parked();
        shot(&mut cx, window, dir, &format!("guide-progress-{locale}"));
        click(&mut cx, window, "cancel-install");
        shot(&mut cx, window, dir, &format!("guide-stop-{locale}"));
        click(&mut cx, window, "continue-install");
        cx.run_until_parked();
        cx.advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        shot(&mut cx, window, dir, &format!("guide-ready-{locale}"));
        click(
            &mut cx,
            window,
            ElementId::NamedInteger("guide-status".into(), 3),
        );
        click(&mut cx, window, "status-toggle");
        shot(&mut cx, window, dir, &format!("guide-lamp-{locale}"));

        for (tab_name, button, name) in [
            (
                Tab::System,
                ElementId::from("settings-permissions-details"),
                "extra-permissions",
            ),
            (
                Tab::System,
                ElementId::from("settings-diagnostics"),
                "extra-diagnostics",
            ),
            (
                Tab::Agents,
                ElementId::NamedInteger("settings-agents-account".into(), 1),
                "extra-account",
            ),
            (
                Tab::Agents,
                ElementId::NamedInteger("settings-agents-repair".into(), 1),
                "extra-connection",
            ),
        ] {
            let mut cx = context();
            let (window, _) = open(&mut cx, MINIMUM, Snapshot::sample());
            press(&mut cx, window, "cmd-,");
            click(&mut cx, window, tab(tab_name));
            click(&mut cx, window, button);
            if name == "extra-permissions" {
                scroll(&mut cx, window);
            }
            shot(&mut cx, window, dir, &format!("{name}-{locale}"));
        }
        let mut cx = context();
        let (window, _) = open(&mut cx, DESKTOP, Snapshot::sample());
        press(&mut cx, window, "cmd-k");
        type_text(&mut cx, window, "Nord");
        draw(&mut cx, window);
        shot(&mut cx, window, dir, &format!("theme-preview-{locale}"));
        press(&mut cx, window, "escape");
        press(&mut cx, window, "cmd-n");
        click(&mut cx, window, "title-system-load");
        shot(&mut cx, window, dir, &format!("processes-{locale}"));
        let mut cx = context();
        let (window, _) = open(&mut cx, DESKTOP, Snapshot::sample());
        click(&mut cx, window, "terminal-entry");
        type_text(&mut cx, window, "Review https://example.test/preview");
        press(&mut cx, window, "enter");
        draw(&mut cx, window);
        click(
            &mut cx,
            window,
            ElementId::NamedInteger("terminal-link".into(), 0),
        );
        shot(&mut cx, window, dir, &format!("flow-link-{locale}"));
        click(&mut cx, window, "link-cancel");
        press(&mut cx, window, "cmd-d");
        click(&mut cx, window, ElementId::NamedInteger("prompt".into(), 0));
        shot(&mut cx, window, dir, &format!("flow-prompts-{locale}"));
        press(&mut cx, window, "cmd-d");
        press(&mut cx, window, "cmd-n");
        press(&mut cx, window, "cmd-shift-m");
        shot(&mut cx, window, dir, &format!("flow-matrix-{locale}"));
        let mut empty = Snapshot::sample();
        empty.projects[0].sessions.clear();
        let (second, _) = open(&mut cx, MINIMUM, empty);
        shot(&mut cx, second, dir, &format!("flow-windows-{locale}"));
        // The menu of a session and the menu of a project, each opened by a
        // press of the right button, and the menu of a session with the
        // pointer on the line that offers a review. The scene is off, so the
        // menus can be measured on them.
        let mut cx = context();
        let (window, view) = open(&mut cx, DESKTOP, Snapshot::sample());
        edit(&mut cx, &view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        right_click(&mut cx, window, session(0));
        shot(&mut cx, window, dir, &format!("menu-session-{locale}"));
        hover(&mut cx, window, entry(3));
        shot(&mut cx, window, dir, &format!("menu-review-{locale}"));
        click(&mut cx, window, "review-scope");
        shot(&mut cx, window, dir, &format!("review-{locale}"));
        press(&mut cx, window, "escape");
        right_click(&mut cx, window, session(0));
        click(&mut cx, window, entry(4));
        shot(&mut cx, window, dir, &format!("handoff-{locale}"));
        press(&mut cx, window, "escape");
        right_click(&mut cx, window, project(0));
        shot(&mut cx, window, dir, &format!("menu-project-{locale}"));

        let mut cx = context();
        let mut sample = Snapshot::sample();
        sample.projects[0].sessions[0].title = Some("acme-api".into());
        sample.projects[0].sessions[0].prompts =
            vec!["README.md · CLI".into(), "src/main.rs · --help".into()];
        let (win, _) = open(&mut cx, MINIMUM, sample);
        click(&mut cx, win, "project-files");
        click(&mut cx, win, "sample-files");
        click(&mut cx, win, ElementId::NamedInteger("file".into(), 0));
        click(&mut cx, win, "markdown-edit");
        press(&mut cx, win, "cmd-a");
        type_text(
            &mut cx,
            win,
            "# OneRust CLI\n\nA local workspace for agent sessions.\n\n## Getting started\n\nRun onerust --help.",
        );
        press(&mut cx, win, "cmd-s");
        click(&mut cx, win, "changes-tab");
        click(&mut cx, win, ElementId::NamedInteger("file".into(), 0));
        shot(&mut cx, win, dir, &format!("linked-changes-{locale}"));
        click(&mut cx, win, "close-files");
        right_click(&mut cx, win, session(0));
        click(&mut cx, win, entry(4));
        type_text(&mut cx, win, "CLI · --version");
        click(&mut cx, win, "panel-confirm");
        shot(&mut cx, win, dir, &format!("linked-preparing-{locale}"));
        click(&mut cx, win, "skip-handoff");
        shot(&mut cx, win, dir, &format!("linked-child-{locale}"));
        click(&mut cx, win, "view-brief");
        shot(&mut cx, win, dir, &format!("linked-doc-{locale}"));
        press(&mut cx, win, "escape");
        click(&mut cx, win, "source-session");
        shot(&mut cx, win, dir, &format!("linked-parent-{locale}"));
        right_click(&mut cx, win, session(0));
        click(&mut cx, win, entry(3));
        click(
            &mut cx,
            win,
            ElementId::NamedInteger("menu-reviewer".into(), 0),
        );
        click(&mut cx, win, "view-brief");
        shot(&mut cx, win, dir, &format!("linked-pending-{locale}"));
        cx.run_until_parked();
        cx.advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        shot(&mut cx, win, dir, &format!("linked-plan-{locale}"));
        press(&mut cx, win, "escape");
        click(&mut cx, win, "lineage");
        shot(&mut cx, win, dir, &format!("linked-tree-{locale}"));

        // The card with the focused session's quota, brought up by a press on
        // the capsule in the title bar, with the pointer off its way to the
        // dashboard and then on it. The session waits for the user, as in the
        // reference, and the scene is off, so the card can be measured on it.
        let mut cx = context();
        let (window, view) = open(&mut cx, DESKTOP, waiting());
        edit(&mut cx, &view, |shell, _| {
            shell.backdrop_mut().set_preset(Preset::Off)
        });
        click(&mut cx, window, "title-agent");
        shot(&mut cx, window, dir, &format!("quota-still-{locale}"));
        hover(&mut cx, window, ElementId::from("quota-dashboard"));
        shot(&mut cx, window, dir, &format!("quota-link-still-{locale}"));

        // Offscreen nothing watches the window, so the scenes hold still. Each
        // one is moved forward by hand before it is photographed.
        for (preset, name, seconds) in [
            (Preset::Fireflies, "fireflies", 3.),
            (Preset::Bokeh, "bokeh", 3.),
        ] {
            let mut cx = context();
            let (window, view) = open(&mut cx, DESKTOP, Snapshot::sample());
            edit(&mut cx, &view, |shell, _| {
                shell.backdrop_mut().set_preset(preset)
            });
            draw(&mut cx, window);
            edit(&mut cx, &view, |shell, _| {
                shell.backdrop_mut().step(seconds)
            });
            shot(&mut cx, window, dir, &format!("backdrop-{name}-{locale}"));
        }
        // Meteors come when an agent finishes; lightning and the sweep of light
        // come at random, so the first one is waited for.
        for (name, preset, ahead, waiting) in [
            ("starfall", Preset::Starfall, 0.35, None),
            (
                "lightning",
                Preset::Rainy,
                0.12,
                Some(striking as fn(&AppShell) -> bool),
            ),
            ("sweep", Preset::Bokeh, 0.9, Some(sweeping)),
        ] {
            let mut cx = context();
            let (window, view) = open(&mut cx, DESKTOP, Snapshot::sample());
            edit(&mut cx, &view, |shell, _| {
                shell.backdrop_mut().set_preset(preset)
            });
            draw(&mut cx, window);
            match waiting {
                None => edit(&mut cx, &view, |shell, _| shell.backdrop().celebrate()),
                Some(waiting) => {
                    for _ in 0..600 {
                        edit(&mut cx, &view, |shell, _| shell.backdrop_mut().step(0.1));
                        if with(&cx, &view, waiting) {
                            break;
                        }
                    }
                }
            }
            edit(&mut cx, &view, |shell, _| shell.backdrop_mut().step(ahead));
            shot(&mut cx, window, dir, &format!("backdrop-{name}-{locale}"));
        }
    }
}

/// The sample workspace, with its session waiting for the user.
fn waiting() -> Snapshot {
    let mut snapshot = Snapshot::sample();
    snapshot.projects[0].sessions[0].status = SessionStatus::Waiting;
    snapshot
}

fn striking(shell: &AppShell) -> bool {
    shell.backdrop().striking()
}

fn sweeping(shell: &AppShell) -> bool {
    shell.backdrop().sweeping()
}

/// Change the shell through its view.
fn edit(
    cx: &mut HeadlessAppContext,
    view: &Entity<AppShell>,
    change: impl FnOnce(&mut AppShell, &mut Context<AppShell>),
) {
    cx.update(|cx| view.update(cx, change));
}

/// Read the shell through its view.
fn with(cx: &HeadlessAppContext, view: &Entity<AppShell>, read: fn(&AppShell) -> bool) -> bool {
    view.read_with(cx, |shell, _| read(shell))
}

/// Draw one frame of the window.
fn draw(cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .expect("the window is open");
}

/// An application set up the way [`onerust_ui::run`] sets it up, with a
/// renderer that can be read back.
fn context() -> HeadlessAppContext {
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(assets::AppAssets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::init(cx);
        onerust_ui::shell::init(cx);
    });
    cx
}

/// Open an invisible window of the given size showing a shell driven by
/// `data`.
fn open(
    cx: &mut HeadlessAppContext,
    window_size: Size<Pixels>,
    data: Snapshot,
) -> (AnyWindowHandle, Entity<AppShell>) {
    let view = Rc::new(RefCell::new(None));
    let opening = cx.update(|cx| {
        let view = view.clone();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(-10000.), px(-10000.)),
                    size: window_size,
                })),
                focus: false,
                show: false,
                ..Default::default()
            },
            cx,
            move |_, cx| {
                let shell = cx.new(|cx| AppShell::with_data(data, cx));
                *view.borrow_mut() = Some(shell.clone());
                shell
            },
        )
    });
    cx.run_until_parked();
    (
        ready(opening).expect("the window opens").0,
        view.borrow_mut()
            .take()
            .expect("the window ran its builder"),
    )
}

/// The output of a task the executor has already run to completion.
fn ready<T: 'static>(task: gpui_kit::Task<T>) -> T {
    use std::future::Future as _;
    let mut task = std::pin::pin!(task);
    match task
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("the window has not opened; run the executor first"),
    }
}

fn click(cx: &mut HeadlessAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    let id = id.into();
    cx.update_window(window, |_, window, cx| window.click(id, cx))
        .unwrap();
}

/// A tab of the settings, in the window.
fn tab(tab: Tab) -> ElementId {
    ElementId::NamedInteger("settings-tab".into(), tab as u64)
}

/// The card of a session, and of a project, in the window.
fn session(session: u64) -> ElementId {
    ElementId::NamedInteger("session-card".into(), session)
}

fn project(project: u64) -> ElementId {
    ElementId::NamedInteger("project-card".into(), project)
}

/// A line of the menu that offers something, counted from the top.
fn entry(entry: u64) -> ElementId {
    ElementId::NamedInteger("menu-entry".into(), entry)
}

/// Press the right button on something in the window.
fn right_click(cx: &mut HeadlessAppContext, window: AnyWindowHandle, id: ElementId) {
    cx.update_window(window, |_, window, cx| window.right_click(id, cx))
        .unwrap();
}

/// Rest the pointer on something in the window.
fn hover(cx: &mut HeadlessAppContext, window: AnyWindowHandle, id: ElementId) {
    cx.update_window(window, |_, window, cx| window.hover(id, cx))
        .unwrap();
}

/// Turn the wheel over whatever is under the pointer until it can scroll no
/// further.
fn scroll(cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, window, cx| {
        for _ in 0..40 {
            window.scroll(
                "settings-sections",
                ScrollDelta::Pixels(point(px(0.), px(100.))),
                cx,
            );
        }
    })
    .unwrap();
}

/// Press a key combination in the window, as `cmd-k` writes it.
fn press(cx: &mut HeadlessAppContext, window: AnyWindowHandle, key: &str) {
    cx.update_window(window, |_, window, cx| window.press(key, cx))
        .unwrap();
}

/// Type text into whatever has the focus.
fn type_text(cx: &mut HeadlessAppContext, window: AnyWindowHandle, text: &str) {
    cx.update_window(window, |_, window, cx| window.input(text, cx))
        .unwrap();
}

/// Draw the window and save it as `<dir>/<name>.png`.
fn shot(cx: &mut HeadlessAppContext, window: AnyWindowHandle, dir: &Path, name: &str) {
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    if ONLY.with(|only| {
        only.borrow()
            .as_deref()
            .is_some_and(|only| !name.starts_with(only))
    }) {
        return;
    }
    let image = cx.capture_screenshot(window).expect("offscreen rendering");
    let path = dir.join(format!("{name}.png"));
    image.save(&path).expect("the screenshot can be written");
    println!("{} {}x{}", path.display(), image.width(), image.height());
}

fn states(dir: &Path, locale: &str) {
    let mut cx = context();
    let (win, _) = open(&mut cx, MINIMUM, Snapshot::sample());
    let id = |name: &'static str, i| ElementId::NamedInteger(name.into(), i);
    let snap = |c: &mut HeadlessAppContext, name: &str| {
        shot(c, win, dir, &format!("states-{name}-{locale}"))
    };
    let tap = |c: &mut HeadlessAppContext, name: &'static str| click(c, win, name);
    let settings = |c: &mut HeadlessAppContext, t| {
        press(c, win, "cmd-,");
        click(c, win, tab(t));
    };
    let scenarios = |c: &mut HeadlessAppContext| {
        settings(c, Tab::System);
        tap(c, "settings-diagnostics");
        tap(c, "samples")
    };
    click(&mut cx, win, "terminal-entry");
    type_text(&mut cx, win, "README.md");
    press(&mut cx, win, "enter");
    tap(&mut cx, "telemetry");
    snap(&mut cx, "metrics");
    click(&mut cx, win, id("context", 90));
    snap(&mut cx, "warning");
    tap(&mut cx, "snooze");
    press(&mut cx, win, "cmd-n");
    press(&mut cx, win, "cmd-w");
    press(&mut cx, win, "cmd-d");
    tap(&mut cx, "history-list");
    snap(&mut cx, "history");
    press(&mut cx, win, "escape");
    tap(&mut cx, "project-files");
    tap(&mut cx, "sample-files");
    click(&mut cx, win, id("file", 0));
    tap(&mut cx, "reading");
    tap(&mut cx, "outline");
    snap(&mut cx, "outline");
    tap(&mut cx, "markdown-edit");
    type_text(&mut cx, win, " CLI");
    tap(&mut cx, "file-info");
    click(&mut cx, win, id("issue", 5));
    press(&mut cx, win, "cmd-s");
    snap(&mut cx, "error");
    tap(&mut cx, "file-retry");
    tap(&mut cx, "close-files");
    tap(&mut cx, "nav-dashboard");
    tap(&mut cx, "coverage");
    snap(&mut cx, "pricing");
    press(&mut cx, win, "escape");
    press(&mut cx, win, "escape");
    settings(&mut cx, Tab::Agents);
    click(&mut cx, win, id("settings-agents-account", 1));
    tap(&mut cx, "profile-login");
    draw(&mut cx, win);
    tap(&mut cx, "auth-deny");
    tap(&mut cx, "settings-feedback");
    snap(&mut cx, "auth");
    press(&mut cx, win, "escape"); // Cancel the authorization preview.
    press(&mut cx, win, "escape");
    settings(&mut cx, Tab::System);
    tap(&mut cx, "settings-permissions-details");
    scroll(&mut cx, win);
    click(&mut cx, win, id("permission-state", 1));
    tap(&mut cx, "settings-feedback");
    snap(&mut cx, "denied");
    press(&mut cx, win, "escape");
    scenarios(&mut cx);
    click(&mut cx, win, id("source", 2));
    snap(&mut cx, "drop");
    press(&mut cx, win, "escape");
    scenarios(&mut cx);
    tap(&mut cx, "zero-tools");
    snap(&mut cx, "zero");
    click(&mut cx, win, id("first-tool", 3));
    tap(&mut cx, "install-confirm");
    click(&mut cx, win, id("switch-target", 4));
    snap(&mut cx, "switch");
    tap(&mut cx, "resume-install");
    tap(&mut cx, "cancel-install");
    tap(&mut cx, "stop-install");
    scenarios(&mut cx);
    tap(&mut cx, "sample-update");
    tap(&mut cx, "check-update");
    cx.run_until_parked();
    cx.advance_clock(std::time::Duration::from_millis(1400));
    cx.run_until_parked();
    snap(&mut cx, "download");
    cx.advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    snap(&mut cx, "restart");
}

fn capture_about(dir: &Path, locale: &str, prefix: &str) {
    use onerust_ui::shell::about::{About, HEIGHT, WIDTH};
    let mut cx = context();
    let task = cx.update(|c| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(-10000.), px(-10000.)),
                    size: size(px(WIDTH), px(HEIGHT)),
                })),
                focus: false,
                show: false,
                ..Default::default()
            },
            c,
            |w, c| c.new(|c| About::new(w, c)),
        )
    });
    cx.run_until_parked();
    let (win, view) = ready(task).unwrap();
    if prefix == "about-hover" {
        // Drive the real window listeners with native mouse events.
        for i in 0..125 {
            let u = i as f32 / 100.;
            let (x, y) = if i < 100 {
                (
                    10. + u * 635.,
                    222. - (u * std::f32::consts::TAU).sin() * 119.,
                )
            } else {
                (WIDTH + 4., 218.)
            };
            cx.update_window(win, |_, w, c| w.pointer_move(point(px(x), px(y)), None, c))
                .unwrap();
            cx.advance_clock(std::time::Duration::from_millis(40));
            view.update(&mut cx, |_, c| c.notify());
            shot(&mut cx, win, dir, &format!("about-hover-{i:03}"));
        }
    } else if prefix == "about-loop" {
        for i in 0..=246 {
            view.update(&mut cx, |_, c| c.notify());
            shot(&mut cx, win, dir, &format!("about-loop-{i:03}"));
            cx.advance_clock(std::time::Duration::from_millis(40));
        }
    } else {
        shot(&mut cx, win, dir, &format!("about-{locale}"));
        click(&mut cx, win, "about-version");
        shot(&mut cx, win, dir, &format!("about-copied-{locale}"));
    }
}
