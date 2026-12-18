//! A window-local, in-memory terminal grid limited to the current project.
use super::{workbench::*, *};
use gpui_kit::{Div, FontWeight, assets::IconName};

const PAGE_LEN: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Layout {
    #[default]
    Auto,
    Grid,
    Lead,
    Side,
    Stack,
}

impl Layout {
    fn for_count(self, count: usize) -> Self {
        match (self, count) {
            (Self::Auto, 4..) => Self::Grid,
            (Self::Auto, 3) => Self::Lead,
            (Self::Auto, _) => Self::Side,
            (Self::Grid, 0..=3) | (Self::Lead, 0..=2) | (Self::Stack, 3..) => {
                Self::Auto.for_count(count)
            }
            _ => self,
        }
    }
}

#[derive(Default)]
pub(super) struct ProjectView {
    layout: Layout,
    font_size: Option<u8>,
    hidden: std::collections::HashSet<usize>,
}

pub(super) struct State;

impl AppShell {
    pub(super) fn toggle_project_matrix(&mut self, c: &mut Ctx) {
        if self.route == Route::ProjectMatrix {
            self.leave_project_matrix(c);
            return;
        }
        if self.data.focused_session().is_none() {
            // A project can briefly have a stale selected index after a move.
            // A missing project/session still stays empty; never create one.
            self.set_focused_session((self.data.focused.0, 0));
        }
        if let Some(id) = self.data.focused_session().map(|s| s.id)
            && let Some(view) = self.matrix_view_mut()
        {
            view.hidden.remove(&id);
        }
        self.ui.project_matrix = Some(State);
        self.ui.find = None;
        self.navigate(Route::ProjectMatrix, c);
    }

    pub(super) fn leave_project_matrix(&mut self, c: &mut Ctx) {
        self.preserve_matrix_draft(c);
        self.ui.project_matrix.take();
        self.ui.find = None;
        self.navigate(Route::Workspace, c);
    }

    fn matrix_view_mut(&mut self) -> Option<&mut ProjectView> {
        let path = self.data.focused_project()?.path.clone();
        Some(self.ui.matrix_views.entry(path).or_default())
    }

    pub(super) fn matrix_font_size(&self) -> u8 {
        self.data
            .focused_project()
            .and_then(|project| self.ui.matrix_views.get(&project.path))
            .and_then(|view| view.font_size)
            .unwrap_or(self.prefs.font_size)
    }

    pub(super) fn zoom_matrix(&mut self, step: i8) {
        let next = self
            .matrix_font_size()
            .saturating_add_signed(step)
            .clamp(10, 28);
        if let Some(view) = self.matrix_view_mut() {
            view.font_size = (step != 0).then_some(next);
        }
    }

    pub(super) fn open_in_matrix(&mut self, project: usize, session: usize, c: &mut Ctx) {
        let location = (project, session);
        if !self
            .data
            .projects
            .get(project)
            .is_some_and(|project| project.sessions.len() > 1 && session < project.sessions.len())
        {
            return;
        }
        if self.data.focused != location {
            self.preserve_matrix_draft(c);
            self.set_focused_session(location);
        }
        if self.route != Route::ProjectMatrix {
            self.toggle_project_matrix(c);
        } else {
            if let Some(id) = self.data.focused_session().map(|item| item.id)
                && let Some(view) = self.matrix_view_mut()
            {
                view.hidden.remove(&id);
            }
            self.ui.selection.clear();
            self.ui.handoff = None;
            self.close_quota(c);
            self.ui.refocus = true;
            c.notify();
        }
    }

    fn matrix_indices(&self) -> Vec<usize> {
        let Some(project) = self.data.focused_project() else {
            return Vec::new();
        };
        let hidden = self
            .ui
            .matrix_views
            .get(&project.path)
            .map(|view| &view.hidden);
        project
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, item)| !hidden.is_some_and(|hidden| hidden.contains(&item.id)))
            .map(|(index, _)| index)
            .collect()
    }

    fn matrix_selection(&self, visible: &[usize]) -> usize {
        visible
            .iter()
            .position(|&index| index == self.data.focused.1)
            .unwrap_or(0)
    }

    fn remove_matrix_cell(&mut self, id: usize, c: &mut Ctx) {
        let visible = self.matrix_indices();
        if visible.len() <= 1 {
            self.leave_project_matrix(c);
            return;
        }
        let Some(project) = self.data.focused_project() else {
            return;
        };
        let remaining = visible
            .iter()
            .filter_map(|&i| project.sessions.get(i))
            .filter(|item| item.id != id)
            .map(|item| item.id)
            .collect::<Vec<_>>();
        let active = self
            .data
            .focused_session()
            .is_some_and(|item| item.id == id);
        let selection = self.matrix_selection(&visible);
        if let Some(view) = self.matrix_view_mut() {
            view.hidden.insert(id);
        }
        if active
            && let Some(&next) = remaining.get(selection.min(remaining.len().saturating_sub(1)))
        {
            self.focus_matrix_cell(next, c);
        }
    }

    /// A native input change can arrive on the same frame as a focus switch.
    /// Read the outgoing editor before dropping it and its event subscription.
    pub(super) fn preserve_matrix_draft(&mut self, c: &App) {
        if self.route != Route::ProjectMatrix {
            return;
        }
        let Some(value) = self.ui.terminal.as_ref().map(|editor| editor.text(c)) else {
            return;
        };
        let (p, i) = self.data.focused;
        if let Some(session) = self
            .data
            .projects
            .get_mut(p)
            .and_then(|p| p.sessions.get_mut(i))
        {
            session.draft = value;
        }
    }

    fn focus_matrix_cell(&mut self, id: usize, c: &mut Ctx) {
        if self.route != Route::ProjectMatrix {
            return;
        }
        let Some(index) = self
            .data
            .focused_project()
            .and_then(|project| project.sessions.iter().position(|item| item.id == id))
        else {
            return;
        };
        let old = self.data.focused.1;
        if index != old {
            self.preserve_matrix_draft(c);
            self.set_focused_session((self.data.focused.0, index));
            self.ui.selection.clear();
            self.ui.handoff = None;
            self.close_quota(c);
        }
        self.ui.refocus = true;
        c.notify();
    }

    #[cfg(windows)]
    pub(super) fn focus_matrix_slot(&mut self, slot: usize, c: &mut Ctx) {
        if self.route != Route::ProjectMatrix || slot >= PAGE_LEN {
            return;
        }
        let visible = self.matrix_indices();
        let slot = self.matrix_selection(&visible) / PAGE_LEN * PAGE_LEN + slot;
        self.focus_matrix_index(visible.get(slot).copied(), c);
    }

    pub(super) fn cycle_matrix_cell(&mut self, step: isize, c: &mut Ctx) {
        let visible = self.matrix_indices();
        if visible.is_empty() {
            return;
        }
        let target = (self.matrix_selection(&visible) as isize + step)
            .rem_euclid(visible.len() as isize) as usize;
        self.focus_matrix_index(visible.get(target).copied(), c);
    }

    fn matrix_page(&mut self, next: bool, c: &mut Ctx) {
        let visible = self.matrix_indices();
        let page = self.matrix_selection(&visible) / PAGE_LEN;
        let target = if next {
            page + 1
        } else {
            page.saturating_sub(1)
        } * PAGE_LEN;
        self.focus_matrix_index(visible.get(target).copied(), c);
    }

    fn focus_matrix_index(&mut self, index: Option<usize>, c: &mut Ctx) {
        if let Some(item) = self
            .data
            .focused_project()
            .and_then(|project| project.sessions.get(index?))
        {
            self.focus_matrix_cell(item.id, c);
        }
    }
}

pub(super) fn render(
    s: &mut AppShell,
    width: f32,
    height: f32,
    w: &mut Window,
    c: &mut Ctx,
) -> AnyElement {
    let (project, preferred) = s.data.focused_project().map_or(
        (tr("starter.workspace").to_owned(), Layout::Auto),
        |project| {
            (
                project.name.clone(),
                s.ui.matrix_views
                    .get(&project.path)
                    .map_or(Layout::Auto, |view| view.layout),
            )
        },
    );
    let indices = s.matrix_indices();
    let count = indices.len();
    let page = s.matrix_selection(&indices) / PAGE_LEN;
    let start = page * PAGE_LEN;
    let end = (start + PAGE_LEN).min(count);
    let cells = &indices[start..end];
    let show_empty_slot = cells.len() == 1
        && s.data
            .focused_project()
            .is_some_and(|p| p.sessions.len() > 1);
    let layout = if show_empty_slot {
        Layout::Side
    } else {
        preferred.for_count(cells.len())
    };
    let scale = s.prefs.scale.factor();
    let gap = 6. * scale;
    let padding = 7. * scale;
    let toolbar_height = 28. * scale;
    let available = (width - padding * 2.).max(40.);
    let body = (height - toolbar_height - gap - padding * 2.).max(40.);
    let colors = shell_colors(c);
    let mut toolbar = row()
        .w_full()
        .h(px(toolbar_height))
        .flex_shrink_0()
        .px(px(8. * scale))
        .gap(px(3. * scale))
        .rounded(px(7. * scale))
        .border_1()
        .border_color(colors.menu_border)
        .bg(colors.kbd_fill)
        .child(widgets::icon(IconName::Folder, 11., colors.menu_accent))
        .child(
            surface_title(c, project.clone(), 12. * scale)
                .flex_1()
                .min_w_0()
                .truncate(),
        );

    if !cells.is_empty() {
        let font_label = s.matrix_font_size().to_string();
        for (id, glyph, hint, step) in [
            ("project-matrix-font-smaller", "A−", "ui.zoom_out", -1),
            (
                "project-matrix-font-reset",
                font_label.as_str(),
                "ui.reset_zoom",
                0,
            ),
            ("project-matrix-font-larger", "A+", "ui.zoom_in", 1),
        ] {
            toolbar = toolbar.child(controls(id, glyph, tr(hint), c, move |s, _, _| {
                s.zoom_matrix(step);
            }));
        }
    }

    let options: &[(Layout, &str, &str)] = match cells.len() {
        4 => &[
            (Layout::Grid, "matrix.layout_grid", "▦"),
            (Layout::Lead, "matrix.layout_lead", "◧"),
            (Layout::Side, "matrix.layout_side", "▥"),
        ],
        3 => &[
            (Layout::Lead, "matrix.layout_lead", "◧"),
            (Layout::Side, "matrix.layout_side", "▥"),
        ],
        2 => &[
            (Layout::Side, "matrix.layout_side", "▥"),
            (Layout::Stack, "matrix.layout_stack", "▤"),
        ],
        _ => &[],
    };
    for &(mode, label, glyph) in options {
        toolbar = toolbar.child(interactive(
            row()
                .size(px(21. * scale))
                .justify_center()
                .rounded(px(4. * scale))
                .when(layout == mode, |el| el.bg(colors.menu_hover_fill))
                .child(surface_ink(glyph, 13. * scale, colors.menu_text)),
            ("project-matrix-layout", mode as usize),
            c,
            Some(tr(label).to_owned()),
            move |s, _, _| {
                if let Some(view) = s.matrix_view_mut() {
                    view.layout = mode;
                }
            },
        ));
    }
    if count > PAGE_LEN {
        toolbar = toolbar
            .when(page > 0, |row| {
                row.child(controls(
                    "project-matrix-previous",
                    "‹",
                    tr("matrix.previous"),
                    c,
                    |s, _, c| s.matrix_page(false, c),
                ))
            })
            .when(end < count, |row| {
                row.child(controls(
                    "project-matrix-next",
                    "›",
                    tr("matrix.next"),
                    c,
                    |s, _, c| s.matrix_page(true, c),
                ))
            });
    }
    toolbar = toolbar.child(click(
        row()
            .h(px(21. * scale))
            .px(px(6. * scale))
            .rounded(px(4. * scale))
            .child(surface_ink(
                tr("matrix.exit"),
                11. * scale,
                colors.menu_text,
            ))
            .child(
                surface_ink(shortcuts::OVERVIEW_KEY, 9. * scale, colors.secondary_text)
                    .ml(px(4. * scale)),
            ),
        "project-matrix-return",
        c,
        |s, _, c| s.leave_project_matrix(c),
    ));

    let mut content = col()
        .id("project-matrix-grid")
        .test_support()
        .size_full()
        .min_h_0()
        .gap(px(gap))
        .overflow_hidden();
    if cells.is_empty() {
        content = content.child(
            col()
                .id("project-matrix-empty")
                .test_support()
                .size_full()
                .items_center()
                .justify_center()
                .child(surface_title(c, tr("matrix.empty"), 15.))
                .child(surface_caption(c, tr("matrix.empty_hint"))),
        );
    } else if layout == Layout::Lead && cells.len() >= 3 {
        let lead_w = (available - gap) * 0.55;
        let side_w = available - gap - lead_w;
        let side_h = (body - gap * (cells.len() - 2) as f32) / (cells.len() - 1) as f32;
        let mut side = col().gap(px(gap)).w(px(side_w)).h(px(body));
        for (slot, &index) in cells.iter().enumerate().skip(1) {
            side = side.child(cell(s, index, slot, &project, (side_w, side_h), w, c));
        }
        content = content.child(
            row()
                .gap(px(gap))
                .child(cell(s, cells[0], 0, &project, (lead_w, body), w, c))
                .child(side),
        );
    } else {
        let columns = match layout {
            Layout::Grid => 2,
            Layout::Side if show_empty_slot => 2,
            Layout::Side => cells.len(),
            _ => 1,
        };
        let rows = cells.len().div_ceil(columns);
        let card_w = (available - gap * (columns - 1) as f32) / columns as f32;
        let card_h = (body - gap * (rows - 1) as f32) / rows as f32;
        for (band_index, band) in cells.chunks(columns).enumerate() {
            let mut line = row().w_full().gap(px(gap)).flex_shrink_0();
            for (column, &index) in band.iter().enumerate() {
                line = line.child(cell(
                    s,
                    index,
                    band_index * columns + column,
                    &project,
                    (card_w, card_h),
                    w,
                    c,
                ));
            }
            if show_empty_slot {
                line = line.child(empty_slot(s.data.focused.0, card_w, card_h, c));
            }
            content = content.child(line);
        }
    }
    col()
        .id("project-matrix")
        .test_support()
        .size_full()
        .min_w_0()
        .p(px(padding))
        .gap(px(gap))
        .child(toolbar)
        .child(content)
        .into_any_element()
}

fn empty_slot(project: usize, width: f32, height: f32, c: &Ctx) -> impl IntoElement {
    let colors = shell_colors(c);
    col()
        .id("project-matrix-empty-slot")
        .test_support()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .rounded(px(7.))
        .border_1()
        .border_color(colors.menu_border)
        .child(surface_title(c, tr("matrix.empty_slot"), 13.))
        .child(click(
            row()
                .p(px(5.))
                .rounded(px(4.))
                .bg(colors.menu_hover_fill)
                .child(surface_ink(tr("menu.new_session"), 11., colors.menu_text)),
            "project-matrix-new-session",
            c,
            move |s, w, c| s.menu_action(MenuAction::NewSession { project }, w, c),
        ))
}

fn controls(
    id: impl Into<gpui_kit::ElementId>,
    glyph: &str,
    hint: &str,
    c: &Ctx,
    action: impl Fn(&mut AppShell, &mut Window, &mut Ctx) + 'static,
) -> AnyElement {
    interactive(
        row()
            .size(px(19.))
            .justify_center()
            .rounded(px(4.))
            .child(surface_ink(glyph, 13., shell_colors(c).menu_text)),
        id,
        c,
        Some(hint.to_owned()),
        action,
    )
}

fn cell(
    s: &mut AppShell,
    index: usize,
    slot: usize,
    project: &str,
    (width, height): (f32, f32),
    w: &mut Window,
    c: &mut Ctx,
) -> impl IntoElement {
    let item = &s.data.focused_project().expect("visible project").sessions[index];
    let id = item.id;
    let active = s.data.focused.1 == index;
    let colors = shell_colors(c);
    let title = format!(
        "{} · {}",
        item.agent.name,
        if item.agent.name == "Shell" {
            project
        } else {
            item.title.as_deref().unwrap_or(tr("session.untitled"))
        }
    );
    let ink = if active {
        colors.menu_text
    } else {
        colors.secondary_text
    };
    let scale = s.prefs.scale.factor();
    let visual = row()
        .w_full()
        .flex_shrink_0()
        .h(px(23. * scale))
        .px(px(5. * scale))
        .gap(px(5. * scale))
        .border_b_1()
        .border_color(colors.menu_rule)
        .bg(if active {
            colors.menu_hover_fill
        } else {
            colors.kbd_fill
        })
        .child(
            row()
                .size(px(14. * scale))
                .justify_center()
                .rounded(px(3. * scale))
                .bg(if active {
                    colors.menu_hover_border
                } else {
                    colors.menu_border
                })
                .child(surface_ink((slot + 1).to_string(), 10. * scale, ink)),
        )
        .child(widgets::agent_mark(&item.agent, 11. * scale))
        .child(
            surface_ink(title, 11. * scale, ink)
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .flex_1()
                .min_w_0()
                .truncate(),
        );
    let header = row()
        .w_full()
        .h(px(23. * scale))
        .flex_shrink_0()
        .bg(if active {
            colors.menu_hover_fill
        } else {
            colors.kbd_fill
        })
        .child(div().flex_1().min_w_0().child(click(
            visual,
            ("project-matrix-focus", id),
            c,
            move |s, _, c| s.focus_matrix_cell(id, c),
        )))
        .child(controls(
            ("project-matrix-open", id),
            "⛶",
            tr("matrix.open_active"),
            c,
            move |s, _, c| {
                s.focus_matrix_cell(id, c);
                s.leave_project_matrix(c);
            },
        ))
        .child(controls(
            ("project-matrix-remove", id),
            "×",
            tr("matrix.remove"),
            c,
            move |s, _, c| s.remove_matrix_cell(id, c),
        ));
    let pane = if active {
        div()
            .id("project-matrix-active")
            .test_support()
            .min_h_0()
            .size_full()
            .child(main_pane::render_session(s, w, c, Some(width)))
            .into_any_element()
    } else {
        click(
            snapshot(item, project, &s.prefs, s.matrix_font_size(), c),
            ("project-matrix-activate", id),
            c,
            move |s, _, c| {
                s.focus_matrix_cell(id, c);
            },
        )
    };
    col()
        .id(("project-matrix-cell", id))
        .test_support()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .rounded(px(7. * scale))
        .border_1()
        .border_color(if active {
            c.theme().primary
        } else {
            colors.menu_border
        })
        .when(!active, |cell| cell.bg(colors.kbd_fill))
        .overflow_hidden()
        .child(header)
        .child(div().flex_1().min_h_0().w_full().child(pane))
}

fn snapshot(item: &Session, project: &str, prefs: &Prefs, font: u8, c: &Ctx) -> Div {
    let colors = shell_colors(c);
    let shell = item.agent.name == "Shell";
    let size = font as f32 * prefs.scale.factor();
    col()
        .size_full()
        .p(px(if shell { 4. * size / 18. } else { 10. }))
        .pt(px(if shell { 4. } else { 10. }))
        .gap(px(6.))
        .overflow_hidden()
        .children(
            item.prompts
                .iter()
                .skip(item.prompts.len().saturating_sub(4))
                .map(|text| {
                    widgets::mono(&format!("› {text}"), size, c.theme().foreground, c).truncate()
                }),
        )
        .when(item.prompts.is_empty(), |el| {
            if shell {
                el.child(
                    div()
                        .id(("project-matrix-shell-prompt", item.id))
                        .test_support()
                        .font_family(prefs::FONTS[prefs.font])
                        .text_size(px(size))
                        .line_height(px(size * 1.28))
                        .text_color(colors.secondary_text)
                        .whitespace_nowrap()
                        .child(main_pane::matrix_shell_prompt(project)),
                )
            } else {
                el.child(surface_caption(c, tr("matrix.placeholder")))
            }
        })
        .when(
            !item.draft.is_empty() || !item.attachments.pending.is_empty(),
            |el| {
                el.child(widgets::label(
                    tr("matrix.draft"),
                    11.,
                    FontWeight::MEDIUM,
                    colors.menu_accent,
                ))
            },
        )
}
