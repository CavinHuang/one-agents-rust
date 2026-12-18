//! Search the workspace snapshot, not the filesystem or any installed agent's logs.
use super::{
    widgets::{icon, key_cap, label, ui},
    workbench::*,
    *,
};
use gpui_kit::{Div, FontWeight, ScrollHandle, assets::IconName};

#[derive(Clone, Copy)]
struct Hit {
    seat: Location,
    prompt: Option<usize>,
}

pub(super) struct Search {
    field: Field,
    selected: usize,
    only_project: bool,
    return_to_history: Option<Option<usize>>,
    scroll: ScrollHandle,
    _keys: Subscription,
    _changes: Subscription,
}

fn hits(s: &AppShell, c: &App) -> Vec<Hit> {
    let Some(search) = s.ui.prompt_search.as_ref() else {
        return vec![];
    };
    let query = search.field.text(c).to_lowercase();
    let tokens = query.split_whitespace().collect::<Vec<_>>();
    let mut result = Vec::new();
    for (pi, project) in s.data.projects.iter().enumerate() {
        if search.only_project && pi != s.data.focused.0 {
            continue;
        }
        for (si, session) in project.sessions.iter().enumerate() {
            let tags = format!(
                "{} {} {}",
                project.name,
                title(project, session),
                session.agent.name
            )
            .to_lowercase();
            for (prompt, text) in session.prompts.iter().enumerate().rev() {
                let text = text.to_lowercase();
                if tokens
                    .iter()
                    .all(|token| tags.contains(token) || text.contains(token))
                {
                    result.push(Hit {
                        seat: (pi, si),
                        prompt: Some(prompt),
                    });
                }
            }
            // A query for a named session/project can still jump to it before
            // it has a first prompt. An empty query shows traces only.
            if !tokens.is_empty()
                && session.prompts.is_empty()
                && tokens.iter().all(|token| tags.contains(token))
            {
                result.push(Hit {
                    seat: (pi, si),
                    prompt: None,
                });
            }
        }
    }
    result
}

fn title<'a>(project: &'a placeholder::Project, session: &'a Session) -> &'a str {
    session
        .title
        .as_deref()
        .or(session.automatic_title.as_deref())
        .unwrap_or(&project.name)
}

impl AppShell {
    pub(super) fn toggle_prompt_search(&mut self, w: &mut Window, c: &mut Ctx) {
        if self.ui.panel == Some(Panel::PromptSearch) {
            self.close_prompt_search(w, c);
            return;
        }
        let return_to_history = (self.ui.panel == Some(Panel::Prompts)).then_some(self.ui.expanded);
        self.close_palette(w, c);
        self.show(Panel::PromptSearch, w, c);
        let field = Field::new(
            "",
            tr("prompt_search.placeholder"),
            true,
            w,
            c,
            Self::jump_to_prompt_match,
        );
        let focused = field.input.read(c).focus_handle(c);
        let entity = c.entity().downgrade();
        let keys = c.intercept_keystrokes(move |event, w, c| {
            let key = event.keystroke.key.as_str();
            if !focused.is_focused(w)
                || event.keystroke.modifiers.modified()
                || !matches!(key, "up" | "down")
            {
                return;
            }
            let _ = entity.update(c, |s, c| {
                let count = hits(s, c).len();
                if let Some(search) = s.ui.prompt_search.as_mut()
                    && count > 0
                {
                    let step = if key == "up" { -1 } else { 1 };
                    search.selected =
                        (search.selected as isize + step).rem_euclid(count as isize) as usize;
                    search.scroll.scroll_to_item(search.selected);
                    c.notify();
                }
            });
        });
        let changes = c.subscribe_in(&field.input, w, |s, _, event, _, c| {
            if matches!(event, gpui_kit::component::input::InputEvent::Change)
                && let Some(search) = s.ui.prompt_search.as_mut()
            {
                search.selected = 0;
                search.scroll.set_offset(gpui_kit::Point::default());
                c.notify();
            }
        });
        self.ui.prompt_search = Some(Search {
            field,
            selected: 0,
            only_project: false,
            return_to_history,
            scroll: ScrollHandle::new(),
            _keys: keys,
            _changes: changes,
        });
        c.notify();
    }
    pub(super) fn close_prompt_search(&mut self, w: &mut Window, c: &mut Ctx) {
        if let Some(expanded) = self
            .ui
            .prompt_search
            .as_ref()
            .and_then(|search| search.return_to_history)
        {
            self.show(Panel::Prompts, w, c);
            self.ui.expanded = expanded;
        } else {
            self.dismiss(w, c);
        }
    }
    fn jump_to_prompt_match(&mut self, w: &mut Window, c: &mut Ctx) {
        let index = self
            .ui
            .prompt_search
            .as_ref()
            .map_or(0, |search| search.selected);
        if let Some(hit) = hits(self, c).get(index).copied() {
            self.dismiss(w, c);
            self.select(hit.seat, c);
        }
    }
}

pub(super) fn entry(c: &Ctx, lamp: Hsla) -> AnyElement {
    let colors = shell_colors(c);
    click(
        row()
            .min_w_0()
            .flex_1()
            .h(ui(25.))
            .gap(ui(6.))
            .mx(ui(6.))
            .pl(px(6.))
            .pr(ui(6.))
            .rounded(ui(6.))
            .border_1()
            .border_color(colors.menu_border)
            .bg(colors.kbd_fill)
            .child(
                div()
                    .id("dock-lamp")
                    .test_support()
                    .flex_shrink_0()
                    .size(px(7.))
                    .rounded_full()
                    .bg(lamp),
            )
            .child(icon(IconName::Search, 12., colors.menu_icon))
            .child(
                label(
                    tr("prompt_search.title"),
                    11.,
                    FontWeight::NORMAL,
                    colors.menu_text,
                )
                .truncate(),
            ),
        "sidebar-prompt-search",
        c,
        AppShell::toggle_prompt_search,
    )
}

pub(super) fn render(s: &AppShell, width: f32, height: f32, c: &Ctx) -> Div {
    let Some(search) = s.ui.prompt_search.as_ref() else {
        return col();
    };
    let colors = shell_colors(c);
    let matches = hits(s, c);
    let count = matches.len();
    let sessions = matches
        .iter()
        .map(|hit| hit.seat)
        .collect::<std::collections::HashSet<_>>()
        .len();
    let count_label = t!("prompt_search.count", sessions = sessions, count = count).to_string();
    let query = search.field.text(c);
    let row_height = 62.;
    let scale = s.prefs.scale.factor();
    let list_height = (row_height * count as f32 + 14.)
        .max(72.)
        .min((height / scale - 178.).max(110.));
    let width_cap = (644. * s.prefs.scale.factor()).min(width - 32.);
    let list = div()
        .id("prompt-search-results")
        .test_support()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&search.scroll)
        .h(ui(list_height))
        .p(ui(7.))
        .gap(ui(4.))
        .when(count == 0, |v| {
            v.child(
                surface_caption(
                    c,
                    tr(if query.trim().is_empty() {
                        "prompt_search.no_traces"
                    } else {
                        "prompt_search.empty"
                    }),
                )
                .p(ui(12.)),
            )
        })
        .children(matches.into_iter().enumerate().map(|(row_index, hit)| {
            let project = &s.data.projects[hit.seat.0];
            let session = &project.sessions[hit.seat.1];
            let text = hit.prompt.map(|i| &session.prompts[i]);
            let title = title(project, session);
            let selected = row_index == search.selected;
            let copy_text = text.cloned();
            let body = col()
                .flex_1()
                .min_w_0()
                .gap(ui(5.))
                .child(
                    row()
                        .min_w_0()
                        .gap(ui(6.))
                        .child(widgets::agent_mark(&session.agent, 14.))
                        .child(surface_title(c, title, 12.).truncate())
                        .child(surface_caption(c, &project.name).truncate())
                        .child(
                            surface_ink(
                                details::phase(session),
                                11.,
                                widgets::lamp_color(session.status, c),
                            )
                            .truncate(),
                        ),
                )
                .when_some(text, |v, text| {
                    v.child(surface_caption(c, text.trim()).truncate())
                });
            row()
                .h(ui(row_height - 4.))
                .min_w_0()
                .flex_shrink_0()
                .gap(ui(5.))
                .px(ui(6.))
                .rounded(ui(7.))
                .border_1()
                .border_color(if selected {
                    colors.menu_hover_border
                } else {
                    colors.menu_rule
                })
                .when(selected, |v| v.bg(colors.menu_hover_fill))
                .child(click(
                    body,
                    ("prompt-search-match", row_index),
                    c,
                    move |s, w, c| {
                        s.dismiss(w, c);
                        s.select(hit.seat, c);
                    },
                ))
                .when_some(copy_text, |v, text| {
                    v.child(interactive(
                        div()
                            .p(ui(5.))
                            .child(icon(IconName::Copy, 13., colors.menu_icon)),
                        ("prompt-search-copy", row_index),
                        c,
                        Some(tr("ui.copy").into()),
                        move |s, w, c| {
                            copy(text.clone(), c);
                            if let Some(search) = s.ui.prompt_search.as_ref() {
                                search.field.input.update(c, |field, c| field.focus(w, c));
                            }
                        },
                    ))
                })
        }));
    col()
        .absolute()
        .top(ui(76.))
        .left(px((width - width_cap) * 0.5))
        .w(px(width_cap))
        .rounded(ui(13.))
        .border_1()
        .border_color(colors.menu_border)
        .bg(if c.theme().is_dark() {
            colors.palette_fill
        } else {
            gpui_kit::white()
        })
        .shadow_lg()
        .overflow_hidden()
        .child(
            row()
                .gap(ui(6.))
                .px(ui(14.))
                .h(ui(47.))
                .border_b_1()
                .border_color(colors.menu_rule)
                .child(icon(IconName::Search, 15., colors.menu_icon))
                .child(
                    div()
                        .id("prompt-search-input")
                        .test_support()
                        .min_w_0()
                        .flex_1()
                        .child(search.field.render()),
                )
                .when(!query.is_empty(), |v| {
                    v.child(click(
                        surface_caption(c, "×").p(ui(4.)),
                        "prompt-search-clear",
                        c,
                        |s, w, c| {
                            if let Some(search) = s.ui.prompt_search.as_ref() {
                                search.field.input.update(c, |i, c| {
                                    i.set_value("", w, c);
                                    i.focus(w, c);
                                })
                            }
                        },
                    ))
                })
                .children([false, true].map(|mine| {
                    surface_button(
                        ("prompt-search-scope", usize::from(mine)),
                        tr(if mine {
                            "prompt_search.project"
                        } else {
                            "prompt_search.all"
                        }),
                        search.only_project == mine,
                        c,
                        move |s, w, c| {
                            if let Some(search) = s.ui.prompt_search.as_mut() {
                                search.only_project = mine;
                                search.selected = 0;
                                search.scroll.set_offset(gpui_kit::Point::default());
                                search.field.input.update(c, |field, c| field.focus(w, c));
                            }
                        },
                    )
                }))
                .child(key_cap(&count.to_string(), c)),
        )
        .child(list)
        .child(
            row()
                .gap(ui(6.))
                .px(ui(12.))
                .h(ui(30.))
                .border_t_1()
                .border_color(colors.menu_rule)
                .child(
                    surface_caption(c, tr("prompt_search.keys"))
                        .min_w_0()
                        .truncate(),
                )
                .child(spacer())
                .child(surface_caption(c, count_label).min_w_0().truncate())
                .child(key_cap(shortcuts::PROMPT_SEARCH_KEY, c)),
        )
}
