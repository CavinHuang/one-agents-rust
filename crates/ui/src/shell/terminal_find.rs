//! Non-modal terminal search. Match offsets refer to the UTF-8 bytes of
//! rendered lines. Navigation starts at the newest occurrence.
use super::{widgets::ui, workbench::*, *};
use gpui_kit::{Div, HighlightStyle, ScrollHandle, point, rgb, rgba};

pub(super) struct FindBar {
    pub field: Field,
    query: String,
    matches: Vec<(usize, usize)>,
    current: usize,
    dirty: bool,
    reveal: bool,
    scroll: ScrollHandle,
}

impl AppShell {
    pub(super) fn open_find(&mut self, w: &mut Window, c: &mut Ctx) {
        if self.data.focused_session().is_none() {
            return;
        }
        self.close_palette(w, c);
        self.close_quota(c);
        self.dismiss(w, c);
        if !matches!(self.route, Route::Workspace | Route::ProjectMatrix) {
            self.navigate(Route::Workspace, c)
        }
        self.ui.refocus = false;
        if let Some(bar) = &self.ui.find {
            bar.field.input.update(c, |input, c| {
                input.focus(w, c);
                input.select_all(w, c)
            });
        } else {
            let field = Field::new(
                "",
                tr("terminal.find_placeholder"),
                true,
                w,
                c,
                |s, _, c| s.find_next(false, c),
            );
            self.ui.find = Some(FindBar {
                field,
                query: String::new(),
                matches: Vec::new(),
                current: 0,
                dirty: true,
                reveal: false,
                scroll: self.ui.terminal_scroll.clone(),
            });
        }
        c.notify()
    }
    pub(super) fn close_find(&mut self, w: &mut Window, c: &mut Ctx) {
        self.ui.find = None;
        if let Some(f) = &self.ui.terminal {
            f.input.update(c, |i, c| i.focus(w, c))
        } else {
            self.focus.focus(w, c)
        }
        c.notify()
    }
    pub(super) fn find_next(&mut self, reverse: bool, c: &mut Ctx) {
        if let Some(bar) = &mut self.ui.find {
            let n = bar.matches.len();
            if n > 0 {
                bar.current = if reverse {
                    (bar.current + n - 1) % n
                } else {
                    (bar.current + 1) % n
                };
                bar.reveal = true;
                c.notify();
            }
        }
    }
}

impl FindBar {
    pub fn invalidate(&mut self) {
        self.dirty = true
    }
    pub fn update<'a>(&mut self, lines: impl Iterator<Item = &'a str>, c: &App) {
        let query = self.field.input.read(c).value();
        if !self.dirty && self.query == query.as_ref() {
            return;
        }
        self.dirty = false;
        self.query = query.to_string();
        self.matches.clear();
        self.current = 0;
        if query.is_empty() {
            return;
        }
        let needle = query.to_ascii_lowercase();
        for (row, text) in lines.enumerate() {
            self.matches.extend(
                text.to_ascii_lowercase()
                    .match_indices(&needle)
                    .map(|(start, _)| (row, start)),
            );
        }
        self.reveal = true;
    }
    fn active(&self) -> Option<(usize, usize)> {
        self.matches.iter().rev().nth(self.current).copied()
    }
    pub fn finish(&mut self) {
        self.reveal = false;
    }
    pub fn line(
        &self,
        row: usize,
        text: &str,
        base: Div,
        selection: &terminal_selection::Selection,
        c: &Ctx,
    ) -> Div {
        let start = self.matches.partition_point(|&(n, _)| n < row);
        let current = self.active();
        let spans = self.matches[start..]
            .iter()
            .take_while(|&&(n, _)| n == row)
            .map(|&(n, pos)| {
                let highlight = if current == Some((n, pos)) {
                    0xf6a376
                } else {
                    0xffe08a
                };
                (
                    pos..pos + self.query.len(),
                    HighlightStyle {
                        color: Some(color(0x171415)),
                        background_color: Some(color(highlight)),
                        ..Default::default()
                    },
                )
            });
        let base = selection.render(row, text, base, spans.collect(), c);
        if self.reveal && current.is_some_and(|(n, _)| n == row) {
            let scroll = self.scroll.clone();
            return base.relative().child(
                canvas(
                    move |bounds, w, _| {
                        let view = scroll.bounds();
                        let top = view.origin.y + px(48.);
                        let delta = if bounds.origin.y < top {
                            top - bounds.origin.y
                        } else if bounds.bottom() > view.bottom() {
                            view.bottom() - bounds.bottom()
                        } else {
                            return;
                        };
                        scroll.set_offset(scroll.offset() + point(px(0.), delta));
                        w.request_animation_frame();
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        }
        base
    }
    pub fn render(&self, c: &Ctx) -> AnyElement {
        let count = if self.query.is_empty() {
            String::new()
        } else {
            format!(
                "{}/{}",
                if self.matches.is_empty() {
                    0
                } else {
                    self.current + 1
                },
                self.matches.len()
            )
        };
        row()
            .id("terminal-find")
            .test_support()
            .absolute()
            .top(px(8.))
            .right(px(8.))
            .w(ui(350.))
            .h(ui(42.))
            .px(ui(8.))
            .gap(ui(6.))
            .rounded(ui(8.))
            .border_1()
            .border_color(rgb(0x454759))
            .bg(rgb(0x282a36))
            .shadow_md()
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .h(ui(26.))
                    .px(ui(5.))
                    .rounded(ui(4.))
                    .bg(rgb(0x434559))
                    .border_1()
                    .border_color(rgb(0xb394e8))
                    .child(self.field.render().text_size(ui(13.))),
            )
            .child(
                txt(&count, 13., 0xf5f5f7)
                    .id("find-count")
                    .test_support()
                    .aria_label(count),
            )
            .children(
                [("find-prev", "↑"), ("find-next", "↓"), ("find-close", "×")].map(|(id, icon)| {
                    row()
                        .id(id)
                        .test_support()
                        .cursor_pointer()
                        .justify_center()
                        .size(ui(21.))
                        .rounded(ui(4.))
                        .hover(|v| v.bg(rgba(0xffffff16)))
                        .child(bold(icon, 14.))
                        .on_click(c.listener(move |s, _, w, c| {
                            if id == "find-close" {
                                s.close_find(w, c)
                            } else {
                                s.find_next(id == "find-prev", c)
                            }
                        }))
                }),
            )
            .into_any_element()
    }
}
