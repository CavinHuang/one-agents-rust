//! Project explorer and working tree. The sample tree is opt-in on the empty project.
use super::{workbench::*, *};
use crate::shell::widgets::ui;
use gpui_kit::{
    Div,
    component::input::{Textarea, TextareaState},
    rgba,
};
const README: &str = "# OneRust\n\nA local workspace for agent sessions.\n\n## Getting started\n\nPick a tool, then type a task in the terminal.";
const FILES: [(&str, &str); 7] = [
    ("README.md", README),
    (
        "src/main.rs",
        "fn main() {\n    println!(\"Welcome to OneRust\");\n}",
    ),
    ("config.json", "{\"theme\":\"dark\",\"language\":\"en\"}"),
    (
        "usage.csv",
        "agent,tokens,requests\nCodex,1432,7\nAntigravity,2056,9",
    ),
    ("index.html", "<h1>OneRust</h1>\n<p>Local workspace</p>"),
    ("mark.png", "mark.png"),
    (".gitignore", "target/\n.DS_Store"),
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
    widgets::mono(line, 12., color(fg), c)
        .whitespace_normal()
        .w_full()
        .px(ui(7.))
        .py(ui(2.))
        .bg(rgba(bg))
}
impl gpui_kit::Global for Documents {}
fn stored<'a>(path: &str, c: &'a App) -> &'a str {
    c.try_global::<Documents>()
        .and_then(|d| d.0.get(path))
        .map(|rev| rev.text.as_str())
        .unwrap_or(README)
}
pub(super) struct Draft {
    base: String,
    input: Entity<TextareaState>,
    _events: Subscription,
}
#[derive(Default)]
pub(super) struct Files {
    reading: bool,
    outline: bool,
    section: usize,
    issue: usize,
    retry: Option<bool>,
    changes: bool,
    hidden: bool,
    folded: bool,
    collapsed: bool,
    drawer_open: bool,
    selected: Option<usize>,
    zoom: i32,
    raw: bool,
    line: Option<(usize, usize)>,
    pub(super) editing: bool,
    pub(super) search: Option<Field>,
    sample: bool,
    refresh: bool,
}
impl Files {
    fn select(&mut self, id: Option<usize>) {
        self.issue = 0;
        self.retry = None;
        self.section = 0;
        self.outline = false;
        self.reading = false;
        self.selected = id;
        self.drawer_open = false;
        self.zoom = 0;
        self.editing = false;
        self.search = None;
        self.raw = false;
        self.line = None;
    }
}
pub(super) fn render(s: &AppShell, w: &mut Window, c: &mut Ctx) -> AnyElement {
    // At maximum sidebar width the old fixed tree left 148px for the document.
    // Use a temporary drawer instead, without changing the user's wide layout.
    let available = w.bounds().size.width.as_f32() - s.sidebar_width(w);
    let scale = s.prefs.scale.factor();
    let tree_width = 252. * scale.max(1.);
    let compact = available < tree_width + 310. * scale;
    let f = &s.ui.files;
    let Some(project) = s.data.focused_project() else {
        return div().into_any_element();
    };
    let doc = stored(&project.path, c);
    let changed = doc != README;
    let sample = f.sample || changed || s.ui.editors.contains_key(&project.path);
    let side = col()
        .w(px(tree_width))
        .flex_shrink_0()
        .h_full()
        .border_r_1()
        .border_color(rgba(0xffffff22))
        .child(
            toolbar()
                .gap(ui(4.))
                .child(button(
                    "files-tab",
                    tr("companion.files"),
                    !f.changes,
                    c,
                    |s, _, _| {
                        let f = &mut s.ui.files;
                        f.changes = false;
                        f.select(None)
                    },
                ))
                .child(button(
                    "changes-tab",
                    format!("{}   {}", tr("companion.changes"), usize::from(changed)),
                    f.changes,
                    c,
                    |s, _, _| {
                        let f = &mut s.ui.files;
                        f.changes = true;
                        f.select(None)
                    },
                ))
                .child(spacer())
                .when(!f.changes, |el| {
                    el.child(click(
                        muted(if f.hidden { "◉" } else { "◎" }).p(ui(5.)),
                        "files-hidden",
                        c,
                        |s, _, _| s.ui.files.hidden = !s.ui.files.hidden,
                    ))
                })
                .child(click(
                    muted(if f.refresh { "✓" } else { "↻" }).p(ui(5.)),
                    "files-refresh",
                    c,
                    |s, _, _| {
                        let f = &mut s.ui.files;
                        f.refresh = !f.refresh;
                        f.folded = false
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
                    .child(muted(if f.folded { "›" } else { "⌄" }))
                    .child(txt("▱", 16., 0x79e594))
                    .child(bold(&project.name, 13.).truncate()),
                "files-folder",
                c,
                |s, _, _| s.ui.files.folded = !s.ui.files.folded,
            ))
        })
        .when(f.changes, |v| {
            v.child(
                muted(if changed {
                    tr("editor.modified")
                } else {
                    tr("ui.working_tree_clean")
                })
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
                        txt("✓", 18., 0x4ef5a1)
                            .rounded(ui(9.))
                            .bg(rgba(0x32cd8a25))
                            .px(ui(11.))
                            .py(ui(5.)),
                    )
                    .child(bold(tr("ui.clean_working_tree"), 13.))
                    .child(muted(tr("ui.no_pending_changes")))
                    .child(button(
                        "browse-files",
                        tr("ui.browse_files"),
                        false,
                        c,
                        |s, _, _| s.ui.files.changes = false,
                    )),
            )
        })
        .when(!f.changes && !f.folded && !sample, |v| {
            v.child(muted(tr("ui.empty_folder")).mt(ui(15.)).ml(ui(26.)))
        })
        .when(
            if f.changes {
                changed
            } else {
                !f.folded && sample
            },
            |v| {
                v.children(
                    FILES
                        .iter()
                        .enumerate()
                        .take(if f.changes {
                            1
                        } else if f.hidden {
                            FILES.len()
                        } else {
                            FILES.len() - 1
                        })
                        .map(|(i, (name, _))| {
                            click(
                                row()
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        c.listener(move |s, event: &MouseDownEvent, w, c| {
                                            c.stop_propagation();
                                            s.ui.anchor = (
                                                event.position.x.as_f32(),
                                                event.position.y.as_f32(),
                                            );
                                            s.show(Panel::FileMenu(i), w, c)
                                        }),
                                    )
                                    .h(ui(32.))
                                    .mx(ui(8.))
                                    .pl(ui(25.))
                                    .rounded(ui(6.))
                                    .when(f.selected == Some(i), |v| v.bg(rgba(0xc9a7f839)))
                                    .child(txt(
                                        format!(
                                            "{}  {name}",
                                            if i == 0 && changed { "M" } else { "·" }
                                        ),
                                        13.,
                                        0xc9cadd,
                                    )),
                                ("file", i),
                                c,
                                move |s, _, _| s.ui.files.select(Some(i)),
                            )
                        }),
                )
            },
        );
    let mut right = col().flex_1().min_w_0().h_full().child(
        toolbar()
            .child(click(
                txt("◫", 17., 0xced0de).px(ui(8.)),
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
                    v.child(button(
                        "resume-draft",
                        tr("companion.restore"),
                        true,
                        c,
                        |s, w, c| {
                            if let Some(p) = s.data.focused_project()
                                && let Some(draft) = s.ui.editors.get(&p.path)
                            {
                                draft.input.update(c, |field, c| field.focus(w, c));
                                s.ui.files.changes = false;
                                s.ui.files.select(Some(0));
                                s.ui.files.editing = true;
                            }
                        },
                    ))
                },
            )
            .when_some(f.selected, |el, i| {
                el.child(bold(FILES[i].0, 13.).min_w_0().truncate())
                    .child(button("file-info", "•••", false, c, |s, w, c| {
                        s.show(Panel::FileInfo, w, c)
                    }))
            })
            .when(f.editing, |v| {
                v.when_some(s.ui.editors.get(&project.path), |v, draft| {
                    let status = if draft.base != doc {
                        tr("editor.conflict")
                    } else if draft.input.read(c).value().as_ref() != doc {
                        tr("editor.unsaved")
                    } else {
                        tr("editor.synced")
                    };
                    v.child(muted(status).truncate())
                })
            })
            .child(spacer())
            .child(click(
                muted("✕").p(ui(8.)),
                "close-files",
                c,
                |s, w, c| leave(s, true, w, c),
            )),
    );
    if let Some(i) = f.selected {
        let text = if i == 0 { doc } else { FILES[i].1 };
        right = right.child(preview(s, text, i, c));
    } else {
        right = right.child(
            col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(ui(12.))
                .child(txt("◫", 33., 0xaaaab5))
                .child(muted(tr("ui.choose_a_file_to_preview_or")))
                .when(!sample, |v| {
                    v.child(click(
                        txt(tr("ui.load_sample_files"), 11., 0xb29cd5),
                        "sample-files",
                        c,
                        move |s, _, _| {
                            let f = &mut s.ui.files;
                            f.sample = true;
                            f.folded = false;
                            f.changes = false;
                            f.collapsed = false;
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
            .into_any_element()
    }
}
fn toolbar() -> Div {
    row()
        .h(ui(48.))
        .flex_shrink_0()
        .px(ui(12.))
        .gap(ui(9.))
        .border_b_1()
        .border_color(rgba(0xffffff20))
}
fn preview(s: &AppShell, text: &str, i: usize, c: &Ctx) -> Div {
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
    let doc = text.to_string();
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
    let tools = toolbar()
        .child(button(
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
        .when(i == 0 && !f.changes && f.issue == 0, |v| {
            v.child(button(
                "markdown-edit",
                if edited.is_some() {
                    tr("ui.resume_edit")
                } else {
                    tr("ui.edit")
                },
                false,
                c,
                move |s, w, c| {
                    let draft = s.ui.editors.entry(path.clone()).or_insert_with(|| {
                        let input = c.new(|c| TextareaState::new(w, c).default_value(doc.clone()));
                        let events = c.subscribe(
                            &input,
                            |_, _, _: &gpui_kit::component::input::InputEvent, c| c.notify(),
                        );
                        Draft {
                            base: doc.clone(),
                            input,
                            _events: events,
                        }
                    });
                    draft.input.update(c, |state, c| state.focus(w, c));
                    s.ui.files.editing = true;
                },
            ))
        })
        .child(spacer())
        .child(button(
            "file-copy",
            tr("ui.copy"),
            false,
            c,
            move |s, _, c| {
                copy(selected.clone(), c);
                s.notice(tr("ui.copied"), c)
            },
        ))
        .child(button(
            "file-send",
            tr("ui.to_agent"),
            false,
            c,
            move |s, _, c| insert(s, &send, c),
        ));
    let mut body = col().flex_1().min_h_0();
    if f.issue != 0 {
        body = body.child(
            row()
                .gap(ui(6.))
                .p(ui(7.))
                .bg(rgba(0xffaa4415))
                .child(txt(issues()[f.issue], 12., 0xffc187).flex_1())
                .child(button(
                    "file-retry",
                    tr("guide.retry"),
                    true,
                    c,
                    |s, w, c| {
                        s.ui.files.issue = 0;
                        if let Some(exit) = s.ui.files.retry.take() {
                            commit(s, false, exit, w, c)
                        }
                    },
                )),
        );
        if !f.editing && matches!(f.issue, 2 | 3) {
            return body;
        }
    }
    if i == 5 {
        let factor = 1.25f32.powi(f.zoom);
        return body
            .child(
                toolbar()
                    .child(button("zoom-out", "−", false, c, |s, _, _| {
                        s.ui.files.zoom = (s.ui.files.zoom - 1).max(-4)
                    }))
                    .child(button(
                        "zoom-fit",
                        format!("{:.0}%", factor * 100.),
                        false,
                        c,
                        |s, _, _| s.ui.files.zoom = 0,
                    ))
                    .child(button("zoom-in", "+", false, c, |s, _, _| {
                        s.ui.files.zoom = (s.ui.files.zoom + 1).min(5)
                    })),
            )
            .child(
                row()
                    .id("image-preview")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .justify_center()
                    .overflow_hidden()
                    .child(super::main_pane::glyph(36. * factor)),
            );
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
        let mut field = body.child(
            toolbar()
                .gap(ui(4.))
                .children(
                    formats
                        .into_iter()
                        .enumerate()
                        .map(|(n, (label, left, right))| {
                            let editor = editor.clone();
                            button(("md-format", n), label, false, c, move |_, w, c| {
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
                .child(button("md-find", "⌕", f.search.is_some(), c, find))
                .child(spacer())
                .child(button(
                    "cancel-edit",
                    tr("ui.cancel"),
                    false,
                    c,
                    |s, w, c| leave(s, false, w, c),
                ))
                .child(button("save-edit", tr("ui.save"), true, c, save)),
        );
        if let Some(search) = &f.search {
            let query = search.text(c);
            let count = if query.is_empty() {
                0
            } else {
                editor.read(c).value().matches(&query).count()
            };
            field = field.child(
                toolbar()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(search.render().cleanable(true)),
                    )
                    .child(muted(count.to_string()))
                    .child(button("md-prev", "↑", false, c, |s, _, c| {
                        seek(s, false, c)
                    }))
                    .child(button("md-next", "↓", false, c, |s, _, c| {
                        seek(s, true, c)
                    }))
                    .child(button("md-hide", "✕", false, c, find)),
            );
        }
        return field.child(
            div()
                .flex_1()
                .min_h_0()
                .child(Textarea::new(editor).h(gpui_kit::relative(1.))),
        );
    }
    body = body.child(tools);
    let mut reading_text = text;
    if i == 0 && !diff && !f.raw {
        let mut in_word = false;
        let mut count = 0usize;
        for ch in text.chars() {
            let ideograph = matches!(ch,'一'..='鿿'|'ぁ'..='ヿ'|'가'..='힣');
            let word = ch.is_alphanumeric() && !ideograph;
            if ideograph || (word && !in_word) {
                count += 1
            }
            in_word = word;
        }
        let titles = text
            .match_indices('#')
            .filter(|(n, _)| *n == 0 || text.as_bytes()[n - 1] == 10)
            .filter_map(|(n, _)| {
                let line = text[n..].lines().next()?;
                let title = line.trim_start_matches('#').strip_prefix(' ')?;
                Some((n, title))
            })
            .collect::<Vec<_>>();
        body = body.child(
            row()
                .gap(ui(6.))
                .px(ui(10.))
                .child(button(
                    "reading",
                    tr("extra.reading"),
                    f.reading,
                    c,
                    |s, _, _| s.ui.files.reading ^= true,
                ))
                .child(button(
                    "outline",
                    tr("extra.outline"),
                    f.outline,
                    c,
                    |s, _, _| s.ui.files.outline ^= true,
                ))
                .child(muted(format!(
                    "{} {} · {} min",
                    count,
                    tr("extra.words"),
                    count.div_ceil(200).max(1)
                ))),
        );
        if f.outline {
            body = body.child(
                col()
                    .id("toc")
                    .max_h(ui(100.))
                    .overflow_y_scroll()
                    .children(titles.iter().enumerate().map(|(j, (_, title))| {
                        button(("heading", j), *title, f.section == j, c, move |s, _, _| {
                            s.ui.files.section = j
                        })
                    })),
            );
            if let Some((n, _)) = titles.get(f.section) {
                reading_text = &text[*n..];
            }
        }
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
    if !diff && !f.raw && matches!(i, 0 | 4) {
        use gpui_kit::component::text::TextView;
        let document = if i == 0 {
            TextView::markdown("markdown-document", reading_text.to_owned())
        } else {
            TextView::html("html-document", text.to_owned())
        };
        let shell = c.entity().downgrade();
        area = area
            .when(f.reading, |a| a.items_center().bg(rgba(0x16182288)))
            .child(
                div()
                    .w_full()
                    .when(f.reading, |v| {
                        v.max_w(px(630.)).px(ui(20.)).text_size(ui(16.))
                    })
                    .child(
                        document
                            .selectable(true)
                            .scrollable(false)
                            .image_source(|_| "icons/file-text.svg".into())
                            .on_link_click(move |url, _, w, c| {
                                let _ =
                                    shell.update(c, |s, c| s.preview_link(url.to_string(), w, c));
                            }),
                    ),
            );
    } else if i == 3 && !f.raw {
        area = area.children(text.lines().map(|l| {
            row()
                .border_b_1()
                .border_color(rgba(0xffffff22))
                .children(l.split(',').map(|cell| bold(cell, 13.).flex_1().p(ui(10.))))
        }));
    } else {
        area = area.children(text.lines().enumerate().map(|(n, l)| {
            let line = if diff {
                patch_line(l, c)
            } else {
                widgets::mono(&format!("{:3}    {l}", n + 1), 13., color(0xd5cdef), c).p(ui(3.))
            };
            click(
                line.flex_shrink_0()
                    .when(range.as_ref().is_some_and(|r| r.contains(&n)), |v| {
                        v.bg(rgba(0xc9a7f83a))
                    }),
                ("file-line", n),
                c,
                move |s, w, _| {
                    let f = &mut s.ui.files;
                    f.line = match f.line {
                        Some((anchor, _)) if w.modifiers().shift => Some((anchor, n)),
                        Some((a, b)) if a == n && b == n => None,
                        _ => Some((n, n)),
                    }
                },
            )
        }));
    }
    body.child(area)
}

pub(super) fn save(s: &mut AppShell, w: &mut Window, c: &mut Ctx) {
    commit(s, false, false, w, c)
}
fn commit(s: &mut AppShell, overwrite: bool, exit: bool, w: &mut Window, c: &mut Ctx) {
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
    if !overwrite
        && draft.base != latest
        && value.as_ref() != latest
        && value.as_ref() != draft.base
    {
        s.show(Panel::Conflict(exit), w, c);
        return;
    }
    if value.as_ref() != draft.base {
        let docs = c.default_global::<Documents>();
        if value.as_ref() == README {
            docs.0.remove(&path);
        } else {
            docs.0.insert(
                path,
                Revision {
                    text: value.to_string(),
                    patch: unified_diff(README, &value).into(),
                },
            );
        }
        c.refresh_windows();
    }
    finish(s, false, exit, w, c)
}

pub(super) fn conflict(s: &AppShell, body: Div, exit: bool, c: &Ctx) -> Div {
    let Some(p) = s.data.focused_project() else {
        return body;
    };
    let Some(draft) = s.ui.editors.get(&p.path) else {
        return body;
    };
    let latest = stored(&p.path, c);
    body.child(muted(tr("editor.conflict_hint")))
        .child(button(
            "compare-draft",
            tr("editor.compare"),
            s.ui.option == 1,
            c,
            |s, _, _| s.ui.option ^= 1,
        ))
        .when(s.ui.option == 1, |el| {
            el.child(
                col()
                    .id("revision-diff")
                    .test_support()
                    .max_h(px(220.))
                    .overflow_y_scroll()
                    .children(
                        unified_diff(latest, &draft.input.read(c).value())
                            .lines()
                            .map(|l| patch_line(l, c).flex_shrink_0()),
                    ),
            )
        })
        .child(
            row()
                .flex_wrap()
                .gap(ui(6.))
                .child(button(
                    "conflict-cancel",
                    tr("ui.keep_editing"),
                    false,
                    c,
                    AppShell::dismiss,
                ))
                .child(button(
                    "conflict-reload",
                    tr("editor.reload"),
                    false,
                    c,
                    move |s, w, c| finish(s, false, exit, w, c),
                ))
                .child(button(
                    "conflict-overwrite",
                    tr("editor.overwrite"),
                    true,
                    c,
                    move |s, w, c| commit(s, true, exit, w, c),
                )),
        )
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
        commit(s, false, exit, w, c);
        return;
    }
    if s.ui.files.editing {
        if let Some(p) = s.data.focused_project() {
            s.ui.editors.remove(&p.path);
        }
        s.ui.files.editing = false;
        s.ui.files.search = None;
    }
    if exit {
        s.navigate(Route::Workspace, c)
    }
}

fn insert(s: &mut AppShell, value: &str, c: &mut Ctx) {
    if s.data.focused_session().is_none() {
        s.launch(s.data.focused.0, 0, c)
    }
    let (p, i) = s.data.focused;
    let draft = &mut s.data.projects[p].sessions[i].draft;
    if !draft.is_empty() {
        draft.push('\n')
    }
    draft.push_str(value);
    s.ui.terminal = None;
    s.navigate(Route::Workspace, c);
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
