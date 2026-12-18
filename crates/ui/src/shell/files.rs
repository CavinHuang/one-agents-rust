//! Project explorer and working tree. The sample tree is opt-in on the empty project.
use super::{workbench::*, *};
use crate::shell::widgets::{icon, ui};
use gpui_kit::{
    Div, ElementId, FontWeight, ScrollHandle, Task,
    assets::IconName,
    canvas,
    component::input::{Editor, EditorState},
    point, rgba,
};
const AUTOSAVE_DELAY: std::time::Duration = std::time::Duration::from_millis(700);
const README: &str = "# OneRust\n\nA local workspace for agent sessions.\n\n## Getting started\n\nPick a tool, then type a task in the terminal.";
const FILES: [(&str, &str); 10] = [
    ("README.md", README),
    (
        "src/main.rs",
        "fn main() {\n    println!(\"Welcome to OneRust\");\n}",
    ),
    ("config.json", "{\"theme\":\"dark\",\"language\":\"en\"}"),
    (
        "usage.csv",
        "agent,tokens,note\nSample A,1432,\"alpha, beta\"\nSample B,2056,preview",
    ),
    ("index.html", "<h1>OneRust</h1>\n<p>Local workspace</p>"),
    ("mark.png", "mark.png"),
    (".gitignore", "target/\n.DS_Store"),
    ("sample.wav", "sample.wav"),
    ("preview.pdf", "Windows One - synthetic PDF sample"),
    ("motion.mp4", "motion.mp4"),
];
// One in-memory document per project across windows. Each editor retains
// its own base revision so a stale save never replaces a concurrent edit.
#[derive(Default)]
struct Documents(std::collections::HashMap<String, Revision>);

struct Revision {
    text: String,
    patch: std::sync::Arc<str>,
}

pub(super) fn patch(path: &str, c: &App) -> Option<std::sync::Arc<str>> {
    c.try_global::<Documents>()?
        .0
        .get(path)
        .map(|revision| revision.patch.clone())
}

fn unified_diff(before: &str, after: &str) -> String {
    similar::TextDiff::configure()
        .timeout(std::time::Duration::from_millis(40))
        .diff_lines(before, after)
        .unified_diff()
        .context_radius(3)
        .header("a/README.md", "b/README.md")
        .to_string()
}

pub(super) fn patch_line(line: &str, c: &App) -> Div {
    let (fg, bg) =
        if line.starts_with("@@") || line == "--- a/README.md" || line == "+++ b/README.md" {
            (0xb6c8ff, 0x7d8bda18)
        } else if line.starts_with('-') {
            (0xffacac, 0xe6575719)
        } else if line.starts_with('+') {
            (0x91efbd, 0x4de79d19)
        } else {
            (0xc3c6d2, 0)
        };
    let colors = shell_colors(c);
    let fg = if c.theme().is_dark() {
        color(fg)
    } else {
        match fg {
            0xb6c8ff => colors.quota_link,
            0xffacac => colors.lamp_stopped,
            0x91efbd => colors.lamp_ready,
            _ => c.theme().foreground,
        }
    };
    widgets::mono(line, 12., fg, c)
        .whitespace_normal()
        .w_full()
        .px(ui(7.))
        .py(ui(2.))
        .bg(rgba(bg))
}
impl gpui_kit::Global for Documents {}

pub(super) fn observe_revisions(c: &mut Ctx) -> Subscription {
    c.observe_global::<Documents>(|shell, c| {
        if shell.route == Route::Files {
            c.notify();
        }
    })
}

fn stored<'a>(path: &str, c: &'a App) -> &'a str {
    c.try_global::<Documents>()
        .and_then(|d| d.0.get(path))
        .map(|rev| rev.text.as_str())
        .unwrap_or(README)
}
pub(super) struct Draft {
    base: String,
    input: Entity<EditorState>,
    autosave: Option<Task<()>>,
    _events: Subscription,
}
#[derive(Default)]
pub(super) struct Files {
    project_path: Option<String>,
    reading: bool,
    outline: bool,
    section: Option<usize>,
    outline_scroll: ScrollHandle,
    last_outline: Cell<Option<usize>>,
    diff_split: bool,
    issue: usize,
    retry: Option<bool>,
    changes: bool,
    hidden: bool,
    folded: bool,
    src_folded: bool,
    collapsed: bool,
    drawer_open: bool,
    tree_width: Option<f32>,
    tree_drag: Option<(f32, f32)>,
    selected: Option<usize>,
    pub(super) zoom: i32,
    pub(super) raw: bool,
    pub(super) media: super::file_media::Media,
    line: Option<(usize, usize)>,
    pub(super) editing: bool,
    compare_conflict: bool,
    pub(super) search: Option<Field>,
    sample: bool,
    refresh: bool,
    document_scroll: ScrollHandle,
    outline_drawer: bool,
}
impl Files {
    fn select(&mut self, id: Option<usize>) {
        self.issue = 0;
        self.retry = None;
        self.section = None;
        self.last_outline.set(None);
        self.outline_scroll.set_offset(point(px(0.), px(0.)));
        self.outline = id == Some(0);
        self.outline_drawer = false;
        self.reading = false;
        self.selected = id;
        self.drawer_open = false;
        self.zoom = 0;
        self.editing = false;
        self.compare_conflict = false;
        self.search = None;
        self.raw = false;
        self.media = Default::default();
        self.line = None;
        self.document_scroll.set_offset(point(px(0.), px(0.)));
    }
}

/// Returning from the composer should restore the same project's view, not
/// require reopening the sample tree. A different project must never inherit
/// a selection, draft display, or Changes tab from the previous one.
pub(super) fn enter(s: &mut AppShell, path: &str, returning: bool) {
    if s.ui.files.project_path.as_deref() != Some(path) {
        s.ui.files = Files {
            project_path: Some(path.to_owned()),
            ..Default::default()
        };
    } else if returning {
        s.ui.files.tree_drag = None;
        // Preserve the file selection and any unsaved editor, but keep resuming
        // editing explicit rather than autosaving a draft just by navigating.
        s.ui.files.editing = false;
        s.ui.files.compare_conflict = false;
        s.ui.files.search = None;
    }
}

/// Reuse the visible sample tree in a detached window without sharing focus
/// or transferring uncommitted drafts across editor instances.
pub(super) fn copy_view(from: &AppShell, into: &mut AppShell) {
    let source = &from.ui.files;
    let target = &mut into.ui.files;
    target.select(source.selected);
    target.sample = source.sample;
    target.changes = source.changes;
    target.reading = source.reading;
    target.outline = source.outline;
    target.src_folded = source.src_folded;
    target.hidden = source.hidden;
    target.folded = source.folded;
    target.collapsed = source.collapsed;
    target.tree_width = source.tree_width;
    target.section = source.section;
    target
        .document_scroll
        .set_offset(source.document_scroll.offset());
    target.diff_split = source.diff_split;
}

pub(super) fn has_unsaved(s: &AppShell, c: &App) -> bool {
    s.ui.editors
        .values()
        .any(|draft| draft.input.read(c).value().as_ref() != draft.base)
}

pub(super) fn line_selected(s: &AppShell, index: usize) -> bool {
    s.ui.files
        .line
        .is_some_and(|(a, b)| (a.min(b)..=a.max(b)).contains(&index))
}

pub(super) fn select_line(s: &mut AppShell, index: usize, w: &mut Window) {
    let f = &mut s.ui.files;
    f.line = match f.line {
        Some((anchor, _)) if w.modifiers().shift => Some((anchor, index)),
        Some((a, b)) if a == index && b == index => None,
        _ => Some((index, index)),
    };
}
pub(super) fn render(s: &AppShell, w: &mut Window, c: &mut Ctx) -> AnyElement {
    // At maximum sidebar width the old fixed tree left 148px for the document.
    // Use a temporary drawer instead, without changing the user's wide layout.
    let available = w.bounds().size.width.as_f32() - s.sidebar_width(w);
    let scale = s.prefs.scale.factor();
    let f = &s.ui.files;
    let tree_scale = scale.max(1.);
    let (tree_width, compact) = tree_layout(f.tree_width, available, scale);
    let Some(project) = s.data.focused_project() else {
        return div().into_any_element();
    };
    let doc = stored(&project.path, c);
    let changed = doc != README;
    let sample = f.sample || changed || s.ui.editors.contains_key(&project.path);
    let outline_docked = available
        - if compact || f.collapsed {
            0.
        } else {
            tree_width
        }
        >= 430. * scale;
    let side = col()
        .id("files-tree")
        .test_support()
        .w(px(tree_width))
        .flex_shrink_0()
        .h_full()
        .border_r_1()
        .border_color(shell_colors(c).menu_rule)
        .child(
            toolbar(c)
                .gap(ui(4.))
                .child(surface_button(
                    "files-tab",
                    tr("companion.files"),
                    !f.changes,
                    c,
                    move |s, _, _| {
                        let f = &mut s.ui.files;
                        f.changes = false;
                        f.select(sample.then_some(0))
                    },
                ))
                .child(surface_button(
                    "changes-tab",
                    format!("{}   {}", tr("companion.changes"), usize::from(changed)),
                    f.changes,
                    c,
                    move |s, _, _| {
                        let f = &mut s.ui.files;
                        f.changes = true;
                        f.select(changed.then_some(0))
                    },
                ))
                .child(spacer())
                .when(!f.changes, |el| {
                    el.child(click(
                        surface_caption(c, if f.hidden { "◉" } else { "◎" }).p(ui(5.)),
                        "files-hidden",
                        c,
                        |s, _, _| s.ui.files.hidden = !s.ui.files.hidden,
                    ))
                })
                .child(click(
                    surface_caption(c, if f.refresh { "✓" } else { "↻" }).p(ui(5.)),
                    "files-refresh",
                    c,
                    |s, _, _| {
                        let f = &mut s.ui.files;
                        f.refresh = !f.refresh;
                        f.folded = false;
                        f.src_folded = false;
                    },
                )),
        )
        .when(!f.changes, |v| {
            v.child(click(
                row()
                    .gap(ui(8.))
                    .m(px(8.))
                    .px(ui(9.))
                    .h(ui(32.))
                    .rounded(ui(6.))
                    .bg(rgba(0xffffff09))
                    .child(surface_caption(c, if f.folded { "›" } else { "⌄" }))
                    .child(surface_ink("▱", 16., shell_colors(c).menu_accent))
                    .child(surface_title(c, &project.name, 13.).truncate()),
                "files-folder",
                c,
                |s, _, _| s.ui.files.folded = !s.ui.files.folded,
            ))
        })
        .when(f.changes, |v| {
            v.child(
                surface_caption(
                    c,
                    if changed {
                        tr("editor.modified")
                    } else {
                        tr("ui.working_tree_clean")
                    },
                )
                .p(ui(11.))
                .border_b_1()
                .border_color(rgba(0xffffff11)),
            )
        })
        .when(f.changes && !changed, |v| {
            v.child(
                col()
                    .id("clean-tree")
                    .test_support()
                    .items_center()
                    .mt(ui(42.))
                    .gap(ui(14.))
                    .child(
                        surface_ink("✓", 18., shell_colors(c).lamp_ready)
                            .rounded(ui(9.))
                            .bg(rgba(0x32cd8a25))
                            .px(ui(11.))
                            .py(ui(5.)),
                    )
                    .child(surface_title(c, tr("ui.clean_working_tree"), 13.))
                    .child(surface_caption(c, tr("ui.no_pending_changes")))
                    .child(surface_button(
                        "browse-files",
                        tr("ui.browse_files"),
                        false,
                        c,
                        move |s, _, _| {
                            s.ui.files.changes = false;
                            s.ui.files.select(sample.then_some(0));
                        },
                    )),
            )
        })
        .when(!f.changes && !f.folded && !sample, |v| {
            v.child(
                surface_caption(c, tr("ui.empty_folder"))
                    .mt(ui(15.))
                    .ml(ui(26.)),
            )
        })
        .when(
            if f.changes {
                changed
            } else {
                !f.folded && sample
            },
            |v| {
                if f.changes {
                    return v.child(file_row(s, 0, true, false, c));
                }
                let mut entries = v.child(file_row(s, 0, changed, false, c));
                entries = entries.child(click(
                    row()
                        .mx(ui(8.))
                        .px(ui(9.))
                        .gap(ui(7.))
                        .h(ui(29.))
                        .rounded(ui(6.))
                        .child(icon(
                            if f.src_folded {
                                IconName::ChevronRight
                            } else {
                                IconName::ChevronDown
                            },
                            11.,
                            shell_colors(c).secondary_text,
                        ))
                        .child(icon(
                            if f.src_folded {
                                IconName::Folder
                            } else {
                                IconName::FolderOpen
                            },
                            14.,
                            shell_colors(c).menu_accent,
                        ))
                        .child(surface_title(c, "src", 12.)),
                    "files-src-folder",
                    c,
                    |s, _, _| s.ui.files.src_folded ^= true,
                ));
                entries
                    .when(!f.src_folded, |v| v.child(file_row(s, 1, false, true, c)))
                    .children(
                        FILES
                            .iter()
                            .enumerate()
                            .skip(2)
                            .filter(|(_, (path, _))| f.hidden || !path.starts_with('.'))
                            .map(|(i, _)| file_row(s, i, false, false, c)),
                    )
            },
        );
    let mut right = col().flex_1().min_w_0().h_full().child(
        toolbar(c)
            .child(click(
                surface_ink("◫", 17., shell_colors(c).menu_icon).px(ui(8.)),
                "toggle-tree",
                c,
                move |s, _, _| {
                    let files = &mut s.ui.files;
                    if compact {
                        files.drawer_open = !files.drawer_open;
                    } else {
                        files.collapsed = !files.collapsed;
                    }
                },
            ))
            .when(
                !f.editing && s.ui.editors.contains_key(&project.path),
                |v| {
                    v.child(surface_button(
                        "resume-draft",
                        tr("companion.restore"),
                        true,
                        c,
                        |s, w, c| {
                            s.ui.files.changes = false;
                            s.ui.files.select(Some(0));
                            start_markdown_edit(s, w, c);
                        },
                    ))
                },
            )
            .when_some(f.selected, |el, i| {
                el.child(
                    row()
                        .min_w_0()
                        .gap(ui(6.))
                        .child(file_icon(FILES[i].0, c))
                        .child(
                            surface_title(c, basename(FILES[i].0), 13.)
                                .min_w_0()
                                .truncate(),
                        ),
                )
            })
            .child(spacer())
            .when(f.selected == Some(0) && !f.changes, |el| {
                el.child(document_controls(s, doc, outline_docked, c))
            })
            .when(f.changes && f.selected.is_some(), |el| {
                el.child(diff_controls(f, c))
            })
            .when_some(f.selected, |el, i| {
                el.when_some(
                    super::file_media::controls(s, FILES[i].0, c),
                    |v, controls| v.child(controls),
                )
            })
            .when(f.selected.is_some(), |el| {
                el.child(surface_button(
                    "file-info",
                    "•••",
                    false,
                    c,
                    |s, w, c| s.show(Panel::FileInfo, w, c),
                ))
            })
            .when(s.file_window_owner.is_none() && sample, |el| {
                el.child(interactive(
                    surface_ink("↗", 15., shell_colors(c).menu_icon).px(ui(5.)),
                    "files-popout",
                    c,
                    Some(file_window_label().into()),
                    super::file_window::open,
                ))
            })
            .when(s.file_window_owner.is_none(), |el| {
                el.child(click(
                    surface_caption(c, "✕").p(ui(8.)),
                    "close-files",
                    c,
                    |s, w, c| leave(s, true, w, c),
                ))
            }),
    );
    if let Some(i) = f.selected {
        let text = if i == 0 { doc } else { FILES[i].1 };
        right = right.child(preview(s, text, i, outline_docked, c));
    } else {
        right = right.child(
            col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(ui(12.))
                .child(surface_ink("◫", 33., shell_colors(c).secondary_text))
                .child(surface_caption(c, tr("ui.choose_a_file_to_preview_or")))
                .when(!sample, |v| {
                    v.child(click(
                        surface_ink(tr("ui.load_sample_files"), 11., shell_colors(c).menu_accent),
                        "sample-files",
                        c,
                        move |s, _, _| {
                            let f = &mut s.ui.files;
                            f.sample = true;
                            f.folded = false;
                            f.changes = false;
                            f.collapsed = false;
                            f.select(Some(0));
                            f.drawer_open = compact;
                        },
                    ))
                }),
        );
    }
    let view = row().relative().id("files-view").test_support().size_full();
    if compact {
        view.child(right)
            .when(f.drawer_open, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x00000044))
                        .on_mouse_down(
                            MouseButton::Left,
                            c.listener(|s, _, _, c| {
                                s.ui.files.drawer_open = false;
                                c.stop_propagation();
                                c.notify();
                            }),
                        ),
                )
                .child(
                    side.absolute()
                        .top_0()
                        .left_0()
                        .bg(c.theme().sidebar)
                        .shadow_lg()
                        .occlude(),
                )
            })
            .into_any_element()
    } else {
        view.when(!f.collapsed, |el| el.child(side))
            .child(right)
            .when(!f.collapsed, |el| {
                el.child(
                    div()
                        .id("files-tree-divider")
                        .test_support()
                        .absolute()
                        .left(px(tree_width - 4.))
                        .top_0()
                        .bottom_0()
                        .w(px(8.))
                        .cursor_col_resize()
                        .on_mouse_down(
                            MouseButton::Left,
                            c.listener(move |s, e: &MouseDownEvent, _, c| {
                                s.ui.files.tree_drag = Some((e.position.x.as_f32(), tree_width));
                                c.stop_propagation();
                                c.notify();
                            }),
                        ),
                )
            })
            .when(f.tree_drag.is_some(), |el| {
                el.child(tree_drag_tracker(tree_scale, c))
            })
            .into_any_element()
    }
}
const TREE_DEFAULT: f32 = 252.;
const TREE_MIN: f32 = 186.;
const TREE_MAX: f32 = 440.;

fn tree_layout(preferred: Option<f32>, available: f32, scale: f32) -> (f32, bool) {
    let tree_scale = scale.max(1.);
    let compact = available < TREE_DEFAULT * tree_scale + 310. * scale;
    let max = if compact {
        TREE_DEFAULT
    } else {
        ((available - 310. * scale) / tree_scale).clamp(TREE_MIN, TREE_MAX)
    };
    (
        if compact {
            TREE_DEFAULT * tree_scale
        } else {
            preferred.unwrap_or(TREE_DEFAULT).clamp(TREE_MIN, max) * tree_scale
        },
        compact,
    )
}

fn tree_drag_tracker(scale: f32, c: &Ctx) -> impl IntoElement {
    let track = c.listener(move |s, e: &MouseMoveEvent, _, c| {
        let f = &mut s.ui.files;
        if let Some((start, width)) = f.tree_drag {
            if e.pressed_button == Some(MouseButton::Left) {
                f.tree_width = Some(
                    ((width + e.position.x.as_f32() - start) / scale).clamp(TREE_MIN, TREE_MAX),
                );
            } else {
                f.tree_drag = None;
            }
            c.notify();
        }
    });
    let release = c.listener(move |s, e: &MouseUpEvent, _, c| {
        let f = &mut s.ui.files;
        if e.button == MouseButton::Left
            && let Some((start, width)) = f.tree_drag.take()
        {
            f.tree_width =
                Some(((width + e.position.x.as_f32() - start) / scale).clamp(TREE_MIN, TREE_MAX));
            c.notify();
        }
    });
    canvas(
        |_, _, _| {},
        move |_, _, w, _| {
            w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, c| {
                if phase == DispatchPhase::Capture {
                    track(e, w, c);
                }
            });
            w.on_mouse_event(move |e: &MouseUpEvent, phase, w, c| {
                if phase == DispatchPhase::Capture {
                    release(e, w, c);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tree_tests {
    use super::*;

    #[test]
    fn file_tree_reserves_document_space_without_losing_preferred_width() {
        assert_eq!(tree_layout(None, 900., 1.), (252., false));
        assert_eq!(tree_layout(Some(325.), 900., 1.), (325., false));
        assert_eq!(tree_layout(Some(325.), 575., 1.), (265., false));
        assert_eq!(tree_layout(Some(325.), 520., 1.), (252., true));
        let (width, compact) = tree_layout(Some(325.), 900., 1.2);
        assert!((width - 390.).abs() < 0.01 && !compact);
    }
}

fn toolbar(c: &Ctx) -> Div {
    row()
        .h(ui(48.))
        .flex_shrink_0()
        .px(ui(12.))
        .gap(ui(9.))
        .border_b_1()
        .border_color(shell_colors(c).menu_rule)
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn file_icon(path: &str, c: &Ctx) -> Div {
    let colors = shell_colors(c);
    let mark = match path.rsplit('.').next() {
        Some("rs" | "html") => Some(("<>", colors.menu_accent)),
        Some("json") => Some(("{}", colors.lamp_waiting)),
        Some("csv") => Some(("▦", colors.lamp_ready)),
        Some("png") => Some(("▧", colors.menu_accent)),
        Some("pdf") => Some(("PDF", colors.lamp_stopped)),
        Some("mp4") => Some(("▶", colors.menu_accent)),
        Some("wav") => Some(("♫", colors.menu_accent)),
        _ => None,
    };
    let slot = row().size(ui(17.)).flex_shrink_0().justify_center();
    match mark {
        Some((mark, tint)) => {
            slot.child(surface_ink(mark, 12., tint).font_weight(FontWeight::SEMIBOLD))
        }
        None => slot.child(icon(IconName::FileText, 14., colors.menu_icon)),
    }
}

fn file_row(s: &AppShell, index: usize, changed: bool, nested: bool, c: &Ctx) -> AnyElement {
    let path = FILES[index].0;
    let colors = shell_colors(c);
    let selected = s.ui.files.selected == Some(index);
    interactive(
        row()
            .on_mouse_down(
                MouseButton::Right,
                c.listener(move |s, event: &MouseDownEvent, w, c| {
                    c.stop_propagation();
                    s.ui.anchor = (event.position.x.as_f32(), event.position.y.as_f32());
                    s.show(Panel::FileMenu(index), w, c);
                }),
            )
            .h(ui(29.))
            .mx(ui(8.))
            .pl(ui(if nested { 38. } else { 23. }))
            .pr(ui(9.))
            .gap(ui(7.))
            .rounded(ui(6.))
            .when(selected, |v| v.bg(colors.menu_hover_fill))
            .child(file_icon(path, c))
            .child(
                surface_ink(basename(path), 12., c.theme().foreground)
                    .min_w_0()
                    .truncate(),
            )
            .when(changed, |el| {
                el.child(spacer())
                    .child(surface_ink("M", 10., colors.lamp_waiting))
            }),
        ("file", index),
        c,
        Some(path.into()),
        move |s, _, _| s.ui.files.select(Some(index)),
    )
}

fn mode_name(source: bool) -> &'static str {
    use super::prefs::Locale;
    match (Locale::current(), source) {
        (Locale::ZhCn, true) => "源码",
        (Locale::ZhCn, false) => "阅读",
        (Locale::ZhTw, true) => "原始碼",
        (Locale::ZhTw, false) => "閱讀",
        (Locale::Ja, true) => "ソース",
        (Locale::Ja, false) => "閲覧",
        (Locale::Ko, true) => "소스",
        (Locale::Ko, false) => "읽기",
        (Locale::Es, true) => "Código",
        (Locale::Es, false) => "Lectura",
        (_, true) => "Source",
        (_, false) => "Read",
    }
}

fn file_window_label() -> &'static str {
    use super::prefs::Locale;
    match Locale::current() {
        Locale::ZhCn => "独立窗口",
        Locale::ZhTw => "獨立視窗",
        Locale::Ja => "別ウィンドウ",
        Locale::Ko => "별도 창",
        Locale::Es => "Ventana independiente",
        Locale::En => "Open in separate window",
    }
}

fn diff_controls(f: &Files, c: &Ctx) -> Div {
    use super::prefs::Locale;
    let [single, split] = match Locale::current() {
        Locale::ZhCn => ["单栏", "并排"],
        Locale::ZhTw => ["單欄", "並排"],
        Locale::Ja => ["単一", "並べて表示"],
        Locale::Ko => ["단일", "나란히"],
        Locale::Es => ["En línea", "En paralelo"],
        Locale::En => ["Inline", "Side by side"],
    };
    row()
        .gap(ui(3.))
        .flex_shrink_0()
        .child(surface_button(
            "diff-inline",
            single,
            !f.diff_split,
            c,
            |s, _, _| s.ui.files.diff_split = false,
        ))
        .child(surface_button(
            "diff-split",
            split,
            f.diff_split,
            c,
            |s, _, _| s.ui.files.diff_split = true,
        ))
        .child(surface_button(
            "diff-edit",
            tr("ui.edit"),
            false,
            c,
            |s, w, c| {
                s.ui.files.changes = false;
                s.ui.files.select(Some(0));
                start_markdown_edit(s, w, c);
            },
        ))
}

pub(super) fn start_markdown_edit(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    let Some(path) = s.data.focused_project().map(|p| p.path.clone()) else {
        return;
    };
    let doc = stored(&path, c).to_owned();
    // Reopening a clean editor after docking or another save must not show
    // an older revision. An unsaved editor retains its own base for conflict detection.
    if s.ui.editors.get(&path).is_some_and(|draft| {
        draft.base != doc && draft.input.read(c).value().as_ref() == draft.base
    }) {
        s.ui.editors.remove(&path);
    }
    let draft = s.ui.editors.entry(path.clone()).or_insert_with(|| {
        let input = c.new(|c| EditorState::new(w, c).default_value(doc.clone()));
        let edited_path = path.clone();
        let events = c.subscribe(
            &input,
            move |s, _, event: &gpui_kit::component::input::InputEvent, c| {
                if matches!(event, gpui_kit::component::input::InputEvent::Change) {
                    schedule_autosave(s, &edited_path, c);
                }
                c.notify();
            },
        );
        Draft {
            base: doc,
            input,
            autosave: None,
            _events: events,
        }
    });
    draft.input.update(c, |state, c| state.focus(w, c));
    s.ui.refocus = false;
    s.ui.files.editing = true;
    s.ui.files.outline_drawer = false;
    schedule_autosave(s, &path, c);
}

fn schedule_autosave(s: &mut AppShell, path: &str, c: &mut Ctx) {
    let Some(draft) = s.ui.editors.get_mut(path) else {
        return;
    };
    // Replacing this handle debounces input. Discarding the editor drops it.
    draft.autosave = None;
    if draft.input.read(c).value().as_ref() == draft.base {
        return;
    }
    let pending = path.to_owned();
    draft.autosave = Some(c.spawn(async move |view, c| {
        c.background_executor().timer(AUTOSAVE_DELAY).await;
        let _ = view.update(c, move |s, c| {
            autosave(s, &pending, c);
        });
    }));
}

fn autosave(s: &mut AppShell, path: &str, c: &mut Ctx) {
    // Never jump out of an editor or decide an outstanding conflict on
    // the user's behalf. Leaving the source view keeps the draft intact.
    if s.route != Route::Files
        || s.ui.panel.is_some()
        || !s.ui.files.editing
        || s.ui.files.issue != 0
        || !s.data.focused_project().is_some_and(|p| p.path == path)
    {
        return;
    }
    let Some(draft) = s.ui.editors.get_mut(path) else {
        return;
    };
    let value = draft.input.read(c).value().to_string();
    let latest = stored(path, c);
    if value == draft.base || (draft.base != latest && value != latest) {
        return;
    }
    if value != latest {
        store_revision(path.to_owned(), &value, c);
    }
    draft.base = value;
    c.notify();
}

fn store_revision(path: String, value: &str, c: &mut Ctx) {
    let docs = c.default_global::<Documents>();
    if value == README {
        docs.0.remove(&path);
    } else {
        docs.0.insert(
            path,
            Revision {
                text: value.to_owned(),
                patch: unified_diff(README, value).into(),
            },
        );
    }
    c.refresh_windows();
}

fn document_controls(s: &AppShell, doc: &str, docked: bool, c: &Ctx) -> Div {
    let f = &s.ui.files;
    let colors = shell_colors(c);
    let top_copy = if f.editing {
        s.data
            .focused_project()
            .and_then(|p| s.ui.editors.get(&p.path))
            .map_or_else(
                || doc.to_owned(),
                |draft| draft.input.read(c).value().to_string(),
            )
    } else {
        doc.to_owned()
    };
    row()
        .gap(ui(7.))
        .flex_1()
        .min_w_0()
        .child(
            row()
                .id("markdown-mode")
                .test_support()
                .gap(ui(2.))
                .p(ui(2.))
                .rounded(ui(7.))
                .bg(colors.kbd_fill)
                .child(surface_button(
                    "markdown-read",
                    mode_name(false),
                    !f.editing,
                    c,
                    |s, w, c| {
                        if s.ui.files.editing {
                            leave(s, false, w, c);
                        }
                    },
                ))
                .when(f.issue == 0, |v| {
                    v.child(surface_button(
                        "markdown-edit",
                        mode_name(true),
                        f.editing,
                        c,
                        start_markdown_edit,
                    ))
                }),
        )
        .when(f.editing, |bar| {
            bar.when_some(
                s.data
                    .focused_project()
                    .and_then(|p| s.ui.editors.get(&p.path)),
                |bar, draft| {
                    let value = draft.input.read(c).value();
                    let dirty = value.as_ref() != draft.base;
                    let conflict = draft.base != doc && dirty && value.as_ref() != doc;
                    let (status, ink) = if conflict {
                        (tr("editor.conflict"), colors.lamp_waiting)
                    } else if dirty {
                        (tr("editor.unsaved"), colors.menu_accent)
                    } else {
                        (tr("editor.saved_preview"), colors.menu_icon)
                    };
                    bar.child(
                        row()
                            .id("markdown-save-state")
                            .test_support()
                            .aria_label(status)
                            .gap(ui(4.))
                            .px(ui(7.))
                            .h(ui(22.))
                            .max_w(ui(145.))
                            .rounded_full()
                            .bg(colors.kbd_fill)
                            .when(dirty, |v| {
                                v.child(div().size(ui(4.)).flex_shrink_0().rounded_full().bg(ink))
                            })
                            .child(surface_ink(status, 11., ink).truncate()),
                    )
                },
            )
        })
        .child(spacer())
        .when(!f.editing, |v| {
            v.child(interactive(
                surface_ink("≡", 17., colors.menu_icon).px(ui(5.)),
                "outline",
                c,
                Some(tr("extra.outline").into()),
                move |s, _, _| {
                    if docked {
                        s.ui.files.outline ^= true
                    } else {
                        s.ui.files.outline_drawer ^= true
                    }
                },
            ))
            .child(interactive(
                surface_ink("Aa", 13., colors.menu_icon).px(ui(5.)),
                "reading",
                c,
                Some(tr("extra.reading").into()),
                |s, _, _| s.ui.files.reading ^= true,
            ))
        })
        .child(interactive(
            row()
                .px(ui(5.))
                .child(icon(IconName::Copy, 14., colors.menu_icon)),
            "file-copy",
            c,
            Some(tr("ui.copy").into()),
            move |s, _, c| {
                copy(top_copy.clone(), c);
                s.notice(tr("ui.copied"), c);
            },
        ))
}

fn preview(s: &AppShell, text: &str, i: usize, outline_docked: bool, c: &Ctx) -> Div {
    let f = &s.ui.files;
    let path = s.data.focused_project().unwrap().path.clone();
    let diff = f.changes && !f.raw;
    let patch = if diff { patch(&path, c) } else { None };
    let formatted = if !f.raw && i == 2 {
        serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .and_then(|v| serde_json::to_string_pretty(&v).ok())
    } else {
        None
    };
    let text = patch.as_deref().or(formatted.as_deref()).unwrap_or(text);
    let truncated;
    let text = if f.issue == 4 {
        truncated = text.lines().take(3).collect::<Vec<_>>().join("\n");
        truncated.as_str()
    } else {
        text
    };
    let edited = s.ui.editors.get(&path).map(|d| &d.input);
    let range = f.line.map(|(a, b)| a.min(b)..=a.max(b));
    let selected = match &range {
        Some(r) => text
            .lines()
            .skip(*r.start())
            .take(r.clone().count())
            .collect::<Vec<_>>()
            .join("\n"),
        None => text.to_string(),
    };
    let reference = match &range {
        Some(range) => format!("{}:{}-{}", FILES[i].0, range.start() + 1, range.end() + 1),
        None => FILES[i].0.to_string(),
    };
    let send = format!("{reference}\n{selected}");
    let toolbar_reference = send.clone();
    let tools = toolbar(c)
        .child(surface_button(
            "raw",
            if f.raw && f.changes {
                "Diff"
            } else if f.raw {
                tr("ui.preview")
            } else {
                tr("ui.raw")
            },
            f.raw,
            c,
            |s, _, _| {
                s.ui.files.raw = !s.ui.files.raw;
                s.ui.files.line = None
            },
        ))
        .child(spacer())
        .child(surface_button(
            "file-copy",
            tr("ui.copy"),
            false,
            c,
            move |s, _, c| {
                copy(selected.clone(), c);
                s.notice(tr("ui.copied"), c)
            },
        ))
        .child(reference_button(s, toolbar_reference, c));
    let mut body = col().flex_1().min_h_0();
    if f.issue != 0 {
        body = body.child(
            row()
                .gap(ui(6.))
                .p(ui(7.))
                .bg(rgba(0xffaa4415))
                .child(surface_ink(issues()[f.issue], 12., shell_colors(c).lamp_waiting).flex_1())
                .child(surface_button(
                    "file-retry",
                    tr("guide.retry"),
                    true,
                    c,
                    |s, w, c| {
                        s.ui.files.issue = 0;
                        if let Some(exit) = s.ui.files.retry.take() {
                            commit(s, exit, w, c)
                        }
                    },
                )),
        );
        if !f.editing && matches!(f.issue, 2 | 3) {
            return body;
        }
    }
    if let Some(media) = super::file_media::preview(s, text, FILES[i].0, f.zoom, f.raw, c) {
        return body.child(media);
    }
    if f.editing
        && let Some(editor) = edited
    {
        let formats = [
            ("B", "**", "**"),
            ("I", "*", "*"),
            ("‹›", "`", "`"),
            ("↗", "[", "](https://)"),
        ];
        let draft = &s.ui.editors[&path];
        let latest = stored(&path, c);
        let value = draft.input.read(c).value();
        let conflicting = edit_conflicts(&draft.base, &value, latest);
        if conflicting && f.compare_conflict {
            return body
                .child(conflict_banner(true, c))
                .child(revision_diff(latest, &value, c));
        }
        let mut field = body.child(
            toolbar(c)
                .gap(ui(4.))
                .children(
                    formats
                        .into_iter()
                        .enumerate()
                        .map(|(n, (label, left, right))| {
                            let editor = editor.clone();
                            surface_button(("md-format", n), label, false, c, move |_, w, c| {
                                editor.update(c, |state, c| {
                                    let selection = state.selected_range();
                                    let value = state.selected_value();
                                    let pos = selection.start + left.len();
                                    state.replace(format!("{left}{value}{right}"), w, c);
                                    state.set_selections(vec![(pos..pos + value.len(), false)], c);
                                    state.focus(w, c);
                                });
                            })
                        }),
                )
                .child(surface_button("md-find", "⌕", f.search.is_some(), c, find))
                .child(spacer())
                .when(!conflicting, |bar| {
                    bar.child(surface_button(
                        "cancel-edit",
                        tr("ui.cancel"),
                        false,
                        c,
                        |s, w, c| leave(s, false, w, c),
                    ))
                    .child(surface_button(
                        "save-edit",
                        tr("ui.save"),
                        true,
                        c,
                        save,
                    ))
                }),
        );
        if conflicting {
            field = field.child(conflict_banner(false, c));
        }
        if let Some(search) = &f.search {
            let query = search.text(c);
            let count = if query.is_empty() {
                0
            } else {
                editor.read(c).value().matches(&query).count()
            };
            field = field.child(
                toolbar(c)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(search.render().cleanable(true)),
                    )
                    .child(surface_caption(c, count.to_string()))
                    .child(surface_button("md-prev", "↑", false, c, |s, _, c| {
                        seek(s, false, c)
                    }))
                    .child(surface_button("md-next", "↓", false, c, |s, _, c| {
                        seek(s, true, c)
                    }))
                    .child(surface_button("md-hide", "✕", false, c, find)),
            );
        }
        return field.child(
            div()
                .id("markdown-source")
                .test_support()
                .flex_1()
                .min_h_0()
                .child(Editor::new(editor).h(gpui_kit::relative(1.))),
        );
    }
    if i == 0 && !diff && !f.raw {
        return body.child(markdown_reader(s, text, outline_docked, send, c));
    }
    body = body.child(tools);
    if let Some(patch) = patch.as_deref() {
        return body.child(
            col()
                .id("preview")
                .test_support()
                .flex_1()
                .min_h_0()
                .child(super::file_diff::render(s, patch, f.diff_split, c)),
        );
    }
    let mut area = col()
        .id("preview")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(ui(24.))
        .gap(ui(6.));
    if diff {
        area = area.gap_0();
    }
    if !diff && !f.raw && i == 4 {
        area = area.child(document_block(c, "html-document", text, true));
    } else {
        area = area.children(text.lines().enumerate().map(|(n, l)| {
            let line = if diff {
                patch_line(l, c)
            } else {
                widgets::mono(&format!("{:3}    {l}", n + 1), 13., c.theme().foreground, c)
                    .p(ui(3.))
            };
            click(
                line.flex_shrink_0()
                    .when(line_selected(s, n), |v| v.bg(rgba(0xc9a7f83a))),
                ("file-line", n),
                c,
                move |s, w, _| select_line(s, n, w),
            )
        }));
    }
    body.child(area)
}

fn document_block(c: &Ctx, id: impl Into<ElementId>, text: &str, html: bool) -> AnyElement {
    use gpui_kit::component::text::TextView;
    let id = id.into();
    let view = if html {
        TextView::html(id, text.to_owned())
    } else {
        TextView::markdown(id, text.to_owned())
    };
    let shell = c.entity().downgrade();
    view.selectable(true)
        .scrollable(false)
        .image_source(|_| "icons/file-text.svg".into())
        .on_link_click(move |url, _, w, c| {
            let _ = shell.update(c, |s, c| s.preview_link(url.to_string(), w, c));
        })
        .into_any_element()
}

struct Chapter<'a> {
    title: Option<(&'a str, usize)>,
    body: &'a str,
}

/// Preserve blocks and all section text. Fenced code may itself contain a
/// line starting with '#', which is not a document navigation target.
fn chapters(text: &str) -> Vec<Chapter<'_>> {
    let mut chapters = Vec::new();
    let mut current_title = None;
    let mut cursor = 0;
    let mut body_at = 0;
    let mut fence = None;
    for line in text.split_inclusive('\n') {
        let end = cursor + line.len();
        let trimmed = line.trim_start_matches(' ');
        let indentation = line.len() - trimmed.len();
        let inspect = trimmed.trim_end_matches(['\r', '\n']);
        let mark = inspect.chars().next();
        let span = mark.map_or(0, |mark| {
            inspect.chars().take_while(|ch| *ch == mark).count()
        });
        if indentation <= 3 && matches!(mark, Some('\x60' | '~')) && span >= 3 {
            if let Some((current, needed)) = fence {
                if Some(current) == mark && span >= needed && inspect[span..].trim().is_empty() {
                    fence = None;
                }
            } else {
                fence = mark.map(|mark| (mark, span));
            }
        } else if fence.is_none()
            && indentation <= 3
            && mark == Some('#')
            && (1..=6).contains(&span)
            && let Some(label) = inspect[span..].strip_prefix([' ', '\t'])
        {
            let label = label.trim();
            let end_without_markers = label.trim_end_matches('#');
            let label = if end_without_markers.ends_with([' ', '\t']) {
                end_without_markers.trim_end()
            } else {
                label
            };
            if !label.is_empty() {
                if current_title.is_some() || !text[body_at..cursor].trim().is_empty() {
                    chapters.push(Chapter {
                        title: current_title,
                        body: &text[body_at..cursor],
                    });
                }
                current_title = Some((label, span));
                body_at = end;
            }
        }
        cursor = end;
    }
    if current_title.is_some() || chapters.is_empty() || body_at < text.len() {
        chapters.push(Chapter {
            title: current_title,
            body: &text[body_at..],
        });
    }
    chapters
}

fn reading_words(text: &str) -> usize {
    let mut in_word = false;
    let mut count = 0;
    for ch in text.chars() {
        let ideograph = matches!(ch, '一'..='鿿' | 'ぁ'..='ヿ' | '가'..='힣');
        let word = ch.is_alphanumeric() && !ideograph;
        count += usize::from(ideograph || (word && !in_word));
        in_word = word;
    }
    count
}

fn markdown_reader(s: &AppShell, text: &str, docked: bool, send: String, c: &Ctx) -> Div {
    let f = &s.ui.files;
    let colors = shell_colors(c);
    let chapters = chapters(text);
    let count = reading_words(text);
    let read_min = count.div_ceil(200).max(1);
    let scroll_depth = f.document_scroll.max_offset().y;
    let item = if scroll_depth > px(0.) && -f.document_scroll.offset().y + px(1.) >= scroll_depth {
        f.document_scroll.bottom_item()
    } else {
        f.document_scroll.top_item()
    };
    let active = f
        .section
        .or_else(|| {
            chapters
                .iter()
                .enumerate()
                .rfind(|(i, chapter)| *i <= item && chapter.title.is_some())
                .map(|(index, _)| index)
        })
        .or_else(|| chapters.iter().position(|chapter| chapter.title.is_some()));
    let outline_visible = (docked && f.outline) || (!docked && f.outline_drawer);
    let outline_position = active.map(|index| {
        chapters[..index]
            .iter()
            .filter(|chapter| chapter.title.is_some())
            .count()
    });
    // Let the user's scroll in the outline remain independent. Only move
    // it when the document reaches a new heading or the outline reopens.
    if outline_visible {
        if f.last_outline.replace(outline_position) != outline_position
            && let Some(position) = outline_position
        {
            f.outline_scroll.scroll_to_item(position);
        }
    } else {
        f.last_outline.set(None);
    }
    let mut ordinal = 0;
    let article = col()
        .id("preview")
        .test_support()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&f.document_scroll)
        .on_scroll(c.listener(|s, _, _, c| {
            // A click explicitly selects its heading even if the last
            // section is too short to reach the top. Wheel/trackpad input
            // resumes following the document's actual viewport instead.
            s.ui.files.section = None;
            c.notify();
        }))
        .px(ui(27.))
        .py(ui(23.))
        .when(f.reading, |v| v.items_center().bg(colors.kbd_fill))
        .children(chapters.iter().enumerate().map(|(index, chapter)| {
            let mut card = col()
                .id(("markdown-section", index))
                .test_support()
                .w_full()
                .flex_shrink_0()
                .gap(ui(10.))
                .mb(ui(24.));
            if let Some((title, level)) = chapter.title {
                let h2 = level == 2;
                if h2 {
                    ordinal += 1;
                }
                let size = match level {
                    1 => 34.,
                    2 => 23.,
                    3 => 18.,
                    _ => 15.,
                };
                card = card
                    .aria_label(title)
                    .child(
                        row()
                            .gap(ui(9.))
                            .min_w_0()
                            .when(h2, |v| {
                                v.child(surface_ink(
                                    format!("{ordinal:02}"),
                                    12.,
                                    colors.menu_accent,
                                ))
                            })
                            .child(surface_title(c, title, size).min_w_0()),
                    )
                    .when(level == 1, |v| {
                        v.child(
                            div()
                                .w(ui(36.))
                                .h(ui(2.))
                                .mb(ui(3.))
                                .rounded_full()
                                .bg(colors.menu_accent),
                        )
                    });
            }
            card.when(f.reading, |v| v.max_w(ui(630.)).text_size(ui(16.)))
                .when(!chapter.body.trim().is_empty(), |v| {
                    v.child(document_block(
                        c,
                        ("markdown-document", index),
                        chapter.body,
                        false,
                    ))
                })
        }));
    let headings = chapters.iter().enumerate().filter_map(|(index, chapter)| {
        let (title, level) = chapter.title?;
        let element = interactive(
            row()
                .min_w_0()
                .w_full()
                .px(ui(6. + (level.saturating_sub(1) as f32 * 7.)))
                .py(ui(5.))
                .rounded(ui(5.))
                .when(active == Some(index), |v| v.bg(colors.menu_hover_fill))
                .child(
                    surface_ink(title, 11.5, c.theme().foreground)
                        .min_w_0()
                        .truncate()
                        .id(if active == Some(index) {
                            "active-heading"
                        } else {
                            "outline-heading-label"
                        })
                        .aria_label(title.to_owned())
                        .test_support(),
                ),
            ("heading", index),
            c,
            Some(title.into()),
            move |s, _, _| {
                let f = &mut s.ui.files;
                f.section = Some(index);
                f.document_scroll.scroll_to_top_of_item(index);
                f.outline_drawer = false;
            },
        );
        Some(element)
    });
    let outline = col()
        .id("toc")
        .test_support()
        .w(ui(185.))
        .h_full()
        .flex_shrink_0()
        .border_l_1()
        .border_color(colors.menu_rule)
        .bg(c.theme().background)
        .p(ui(13.))
        .gap(ui(10.))
        .child(surface_title(c, tr("extra.outline"), 12.))
        .child(
            col()
                .id("toc-items")
                .track_scroll(&f.outline_scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .gap(ui(2.))
                .children(headings),
        )
        .child(surface_caption(
            c,
            format!("≈ {count} {}", tr("extra.words")),
        ))
        .child(surface_caption(c, format!("{read_min} min")));
    col()
        .flex_1()
        .min_h_0()
        .child(
            row()
                .relative()
                // The docked outline must not vertically center a short article.
                .items_stretch()
                .flex_1()
                .min_h_0()
                .child(article)
                .when(docked && f.outline, |el| el.child(outline))
                .when(!docked && f.outline_drawer, |el| {
                    // A compact window keeps the reading width when the outline is closed.
                    // The same anchors are exposed through the header's outline button.
                    el.child(markdown_outline_drawer(c, f, &chapters, active))
                }),
        )
        .child(markdown_footer(s, text, send, c))
}

fn markdown_outline_drawer(
    c: &Ctx,
    files: &Files,
    chapters: &[Chapter<'_>],
    active: Option<usize>,
) -> impl IntoElement {
    let colors = shell_colors(c);
    col()
        .id("toc")
        .test_support()
        .absolute()
        .right_0()
        .top_0()
        .bottom_0()
        .w(ui(185.))
        .p(ui(12.))
        .gap(ui(5.))
        .occlude()
        .bg(c.theme().background)
        .border_l_1()
        .border_color(colors.menu_rule)
        .shadow_lg()
        .child(surface_title(c, tr("extra.outline"), 12.))
        .child(
            col()
                .id("toc-items")
                .flex_1()
                .min_h_0()
                .gap(ui(2.))
                .overflow_y_scroll()
                .track_scroll(&files.outline_scroll)
                .children(chapters.iter().enumerate().filter_map(|(index, chapter)| {
                    let (title, _) = chapter.title?;
                    Some(
                        div()
                            .flex_shrink_0()
                            .id(if active == Some(index) {
                                "active-heading"
                            } else {
                                "outline-heading-label"
                            })
                            .aria_label(title.to_owned())
                            .test_support()
                            .child(surface_button(
                                ("heading", index),
                                title,
                                active == Some(index),
                                c,
                                move |s, _, _| {
                                    let f = &mut s.ui.files;
                                    f.section = Some(index);
                                    f.document_scroll.scroll_to_top_of_item(index);
                                    f.outline_drawer = false;
                                },
                            )),
                    )
                })),
        )
}

fn markdown_footer(s: &AppShell, text: &str, send: String, c: &Ctx) -> impl IntoElement {
    row()
        .id("markdown-footer")
        .test_support()
        .h(ui(30.))
        .flex_shrink_0()
        .px(ui(12.))
        .border_t_1()
        .border_color(shell_colors(c).menu_rule)
        .child(reference_button(s, send, c))
        .child(spacer())
        .child(surface_caption(
            c,
            format!("Markdown · {} {}", text.lines().count(), line_unit()),
        ))
}

fn line_unit() -> &'static str {
    use super::prefs::Locale;
    match Locale::current() {
        Locale::ZhCn | Locale::ZhTw | Locale::Ja => "行",
        Locale::Ko => "줄",
        Locale::Es => "líneas",
        Locale::En => "lines",
    }
}

pub(super) fn save(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    commit(s, false, w, c)
}
fn commit(s: &mut AppShell, exit: bool, w: &mut Window, c: &mut Ctx) {
    if !s.ui.files.editing {
        return;
    }
    let Some(p) = s.data.focused_project() else {
        return;
    };
    if s.ui.files.issue != 0 {
        s.ui.files.retry = Some(exit);
        if s.ui.panel.is_some() {
            s.dismiss(w, c)
        }
        c.notify();
        return;
    }
    let path = p.path.clone();
    let Some(draft) = s.ui.editors.get(&path) else {
        return;
    };
    let value = draft.input.read(c).value();
    let latest = stored(&path, c);
    if edit_conflicts(&draft.base, &value, latest) {
        if s.ui.panel.is_some() {
            s.dismiss(w, c);
        }
        c.notify();
        return;
    }
    if value.as_ref() != draft.base && value.as_ref() != latest {
        store_revision(path, &value, c);
    }
    finish(s, false, exit, w, c)
}

fn edit_conflicts(base: &str, value: &str, latest: &str) -> bool {
    base != latest && value != latest && value != base
}

fn conflict_banner(comparing: bool, c: &Ctx) -> impl IntoElement {
    let colors = shell_colors(c);
    row()
        .id("inline-file-conflict")
        .test_support()
        .flex_shrink_0()
        .flex_wrap()
        .gap(ui(5.))
        .px(ui(10.))
        .py(ui(6.))
        .bg(rgba(0xaa771b24))
        .border_b_1()
        .border_color(colors.menu_rule)
        .child(
            row()
                .flex_1()
                .min_w(ui(155.))
                .gap(ui(6.))
                .child(surface_ink("⚠", 13., colors.lamp_waiting))
                .child(surface_ink(
                    tr("editor.conflict_hint"),
                    11.,
                    colors.menu_text,
                )),
        )
        .when(comparing, |row| {
            row.child(surface_button(
                "conflict-cancel",
                tr("ui.edit"),
                true,
                c,
                |s, w, c| {
                    s.ui.files.compare_conflict = false;
                    start_markdown_edit(s, w, c);
                    c.notify();
                },
            ))
        })
        .when(!comparing, |row| {
            row.child(surface_button(
                "conflict-reload",
                tr("editor.reload"),
                false,
                c,
                |s, w, c| resolve_conflict(s, w, c, false),
            ))
            .child(surface_button(
                "conflict-overwrite",
                tr("editor.overwrite"),
                true,
                c,
                |s, w, c| resolve_conflict(s, w, c, true),
            ))
            .child(surface_button(
                "compare-draft",
                tr("editor.compare"),
                false,
                c,
                |s, _, c| {
                    s.ui.files.compare_conflict = true;
                    c.notify();
                },
            ))
        })
}

fn revision_diff(latest: &str, draft: &str, c: &Ctx) -> impl IntoElement {
    col()
        .id("revision-diff")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .children(
            unified_diff(latest, draft)
                .lines()
                .enumerate()
                .map(|(i, line)| {
                    patch_line(line, c)
                        .id(("conflict-diff-line", i))
                        .aria_label(line.to_owned())
                        .test_support()
                        .flex_shrink_0()
                }),
        )
}

fn resolve_conflict(s: &mut AppShell, w: &mut Window, c: &mut Ctx, overwrite: bool) {
    let Some(path) = s.data.focused_project().map(|p| p.path.clone()) else {
        return;
    };
    let Some(draft) = s.ui.editors.get_mut(&path) else {
        return;
    };
    let value = draft.input.read(c).value();
    if !edit_conflicts(&draft.base, &value, stored(&path, c)) {
        return;
    }
    if overwrite {
        store_revision(path, &value, c);
        draft.base = value.to_string();
        draft.autosave = None;
    } else {
        s.ui.editors.remove(&path);
    }
    s.ui.files.compare_conflict = false;
    start_markdown_edit(s, w, c);
    c.notify();
}
pub(super) fn find(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    let path = &s.data.focused_project().unwrap().path;
    if s.ui.files.search.take().is_some() {
        if let Some(editor) = s.ui.editors.get(path) {
            editor.input.update(c, |i, c| i.focus(w, c));
        }
    } else {
        s.ui.files.search = Some(Field::new(
            "",
            tr("ui.find_in_document"),
            true,
            w,
            c,
            |s, _, c| seek(s, true, c),
        ));
    }
    c.notify()
}
fn seek(s: &mut AppShell, forward: bool, c: &mut Ctx) {
    let Some(query) =
        s.ui.files
            .search
            .as_ref()
            .map(|f| f.text(c))
            .filter(|v| !v.is_empty())
    else {
        return;
    };
    let Some(editor) = s
        .data
        .focused_project()
        .and_then(|p| s.ui.editors.get(&p.path))
    else {
        return;
    };
    editor.input.update(c, |i, c| {
        let range = i.selected_range();
        let value = i.value();
        let start = if forward {
            value[range.end..]
                .find(&query)
                .map(|pos| pos + range.end)
                .or_else(|| value.find(&query))
        } else {
            value[..range.start]
                .rfind(&query)
                .or_else(|| value.rfind(&query))
        };
        if let Some(start) = start {
            i.set_selections(vec![(start..start + query.len(), false)], c);
        }
    });
}
pub(super) fn leave(s: &mut AppShell, exit: bool, w: &mut Window, c: &mut Ctx) {
    if s.ui.files.editing
        && let Some(project) = s.data.focused_project()
        && let Some(editor) = s.ui.editors.get(&project.path)
        && editor.input.read(c).value().as_ref() != editor.base
    {
        s.show(Panel::DiscardEdit(exit), w, c);
        return;
    }
    finish(s, false, exit, w, c)
}
pub(super) fn finish(s: &mut AppShell, keep: bool, exit: bool, w: &mut Window, c: &mut Ctx) {
    s.dismiss(w, c);
    if keep {
        commit(s, exit, w, c);
        return;
    }
    if s.ui.files.editing {
        if let Some(p) = s.data.focused_project() {
            s.ui.editors.remove(&p.path);
        }
        s.ui.files.editing = false;
        s.ui.files.compare_conflict = false;
        s.ui.files.search = None;
    }
    if exit {
        s.navigate(Route::Workspace, c)
    }
}

fn can_reference(s: &AppShell, c: &App) -> bool {
    if s.file_window_owner.is_some() {
        super::file_window::can_reference(s, c)
    } else {
        s.data.focused_session().is_some()
    }
}

fn reference_button(s: &AppShell, value: String, c: &Ctx) -> AnyElement {
    if can_reference(s, c) {
        surface_button("file-send", tr("ui.to_agent"), false, c, move |s, _, c| {
            insert(s, &value, c);
        })
    } else {
        surface_caption(c, tr("editor.reference_no_target"))
            .id("file-send-unavailable")
            .test_support()
            .opacity(0.72)
            .truncate()
            .into_any_element()
    }
}

pub(super) fn append_reference(s: &mut AppShell, value: &str, c: &mut Ctx) -> bool {
    let (p, i) = s.data.focused;
    let Some(session) = s
        .data
        .projects
        .get_mut(p)
        .and_then(|p| p.sessions.get_mut(i))
    else {
        return false;
    };
    // Keep the existing input (including any image attachments). This is
    // draft composition only, not submission or a change to a file.
    if !session.draft.is_empty() && !session.draft.ends_with('\n') {
        session.draft.push('\n');
    }
    session.draft.push_str(value);
    s.ui.terminal = None;
    c.notify();
    true
}

fn insert(s: &mut AppShell, value: &str, c: &mut Ctx) {
    if s.file_window_owner.is_some() {
        let sent = super::file_window::append_reference(s, value, c);
        s.notice(
            tr(if sent {
                "editor.reference_added"
            } else {
                "editor.reference_no_target"
            }),
            c,
        );
    } else if append_reference(s, value, c) {
        s.navigate(Route::Workspace, c);
    } else {
        s.notice(tr("editor.reference_no_target"), c);
    }
}
pub(super) fn menu(s: &AppShell, body: Div, index: usize, width: f32, height: f32, c: &Ctx) -> Div {
    let path = FILES[index].0;
    let root = &s.data.focused_project().unwrap().path;
    let absolute = if root.contains('\\') {
        format!(r"{root}\{}", path.replace('/', r"\"))
    } else {
        format!("{root}/{path}")
    };
    let (x, y) = s.ui.anchor;
    let scale = s.prefs.scale.factor();
    body.left(px(x.min(width - 230. * scale)))
        .top(px(y.min(height - 182. * scale)))
        .w(ui(230.))
        .p(ui(5.))
        .gap_0()
        .rounded(ui(8.))
        .children(
            [
                tr("ui.preview"),
                tr("editor.name"),
                tr("editor.copy_path"),
                tr("menu.copy_path"),
                tr("editor.insert_path"),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                if i == 4 && !can_reference(s, c) {
                    return row()
                        .id("file-menu-send-unavailable")
                        .test_support()
                        .h(ui(34.))
                        .px(ui(10.))
                        .child(muted(tr("editor.reference_no_target")).truncate())
                        .into_any_element();
                }
                let full = absolute.clone();
                click(
                    row()
                        .h(ui(34.))
                        .px(ui(10.))
                        .rounded(ui(5.))
                        .child(txt(label, 13., 0xf2f2f8)),
                    ("file-menu", i),
                    c,
                    move |s, w, c| {
                        s.dismiss(w, c);
                        match i {
                            0 => s.ui.files.select(Some(index)),
                            4 => insert(s, path, c),
                            _ => {
                                copy(
                                    match i {
                                        1 => path.rsplit('/').next().unwrap_or(path).into(),
                                        2 => path.into(),
                                        _ => full.clone(),
                                    },
                                    c,
                                );
                                s.notice(tr("ui.copied"), c);
                            }
                        }
                    },
                )
            }),
        )
}
fn issues() -> [&'static str; 6] {
    [
        tr("editor.synced"),
        tr("extra.readonly"),
        tr("extra.encoding"),
        tr("extra.deleted"),
        tr("extra.truncated"),
        tr("extra.savefail"),
    ]
}
pub(super) fn info(s: &AppShell, body: Div, c: &Ctx) -> Div {
    let f = &s.ui.files;
    let Some(i) = f.selected else { return body };
    let name = FILES[i].0;
    body.child(bold(name, 14.))
        .child(
            row().flex_wrap().gap(ui(8.)).children(
                [
                    if cfg!(windows) { "Explorer" } else { "Finder" },
                    tr("extra.defaultapp"),
                    tr("extra.browser"),
                ]
                .into_iter()
                .enumerate()
                .filter(|(k, _)| *k != 2 || i == 4)
                .map(|(k, label)| {
                    button(("external", k), label, false, c, move |s, w, c| {
                        s.dismiss(w, c);
                        s.notice(format!("{}  ·  {name}  ·  {label}", tr("ui.sample")), c)
                    })
                }),
            ),
        )
        .when(i == 0 && !f.changes && f.issue == 0, |el| {
            el.child(muted(tr("extra.samples"))).child(
                row().gap(ui(6.)).flex_wrap().children(
                    issues()
                        .into_iter()
                        .enumerate()
                        .filter(|(k, _)| *k != 5 || f.editing)
                        .map(|(k, label)| {
                            button(("issue", k), label, k == f.issue, c, move |s, w, c| {
                                s.ui.files.issue = k;
                                s.ui.files.retry = None;
                                s.dismiss(w, c)
                            })
                        }),
                ),
            )
        })
}

#[cfg(test)]
mod reader_tests {
    use super::*;

    #[test]
    fn outline_keeps_preamble_and_fenced_headings_in_their_own_blocks() {
        let text =
            "Intro\n\n# One\nbody\n\x60\x60\x60md\n## Example\n\x60\x60\x60\n\n## 二 ##\nlast";
        let parts = chapters(text);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].body, "Intro\n\n");
        assert_eq!(parts[1].title, Some(("One", 1)));
        assert!(parts[1].body.contains("## Example"));
        assert_eq!(parts[2].title, Some(("二", 2)));
        assert_eq!(parts[2].body, "last");
    }
}
