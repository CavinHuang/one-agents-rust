//! Selection uses GPUI's measured UTF-8 byte offsets, including soft wraps.
use super::{workbench::*, *};
use gpui_kit::{Div, HighlightStyle, ScrollHandle, StyledText, Task, TextLayout, point, rgba};
use std::{cell::RefCell, ops::Range};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Cursor {
    row: usize,
    byte: usize,
}

struct Block {
    // Relative to the anchor layout so scrolling does not move the anchor.
    origin: Point<Pixels>,
    first: usize,
    rows: Vec<Vec<Range<usize>>>,
}

impl Block {
    fn update(&mut self, lines: &[TextLayout], anchor: usize, end: usize, pos: Point<Pixels>) {
        let origin = lines[anchor].bounds().origin + self.origin;
        self.first = anchor.min(end);
        self.rows.clear();
        for line in &lines[self.first..=anchor.max(end)] {
            let bounds = line.bounds();
            let height = line.line_height();
            let mut spans = Vec::new();
            if height > px(0.) {
                let top = origin.y.min(pos.y).max(bounds.top());
                let bottom = origin.y.max(pos.y).min(bounds.bottom());
                let mut y = bounds.top() + height * ((top - bounds.top()) / height).floor();
                while y <= bottom && y < bounds.bottom() {
                    let index = |x| {
                        line.index_for_position(point(x, y + height * 0.5))
                            .unwrap_or_else(|n| n)
                    };
                    spans.push(index(origin.x.min(pos.x))..index(origin.x.max(pos.x)));
                    y += height;
                }
            }
            self.rows.push(spans);
        }
    }
}

#[derive(Default)]
pub(super) struct Selection {
    lines: RefCell<Vec<TextLayout>>,
    span: Option<(Cursor, Cursor)>,
    dragging: bool,
    pressed: bool,
    block: Option<Block>,
    pointer: Point<Pixels>,
    scroll_task: Option<Task<()>>,
}

impl Selection {
    pub fn clear(&mut self) {
        self.stop();
        self.span = None;
        self.block = None;
    }
    pub fn stop(&mut self) {
        self.scroll_task = None;
        self.dragging = false;
        self.pressed = false;
    }
    pub fn begin_frame(&self) {
        self.lines.borrow_mut().clear();
    }
    fn range(&self, row: usize, text: &str) -> Option<Range<usize>> {
        let (a, b) = self.span?;
        let (start, end) = (a.min(b), a.max(b));
        if row < start.row || row > end.row {
            return None;
        }
        let first = if row == start.row { start.byte } else { 0 };
        let last = if row == end.row { end.byte } else { text.len() };
        let range = first..last;
        text.get(range.clone())
            .filter(|v| !v.is_empty())
            .map(|_| range)
    }
    pub fn text(&self) -> Option<String> {
        let (a, b) = self.span?;
        if let Some(block) = &self.block {
            let lines = self.lines.borrow();
            let mut parts = Vec::new();
            for (i, spans) in block.rows.iter().enumerate() {
                let text = lines.get(block.first + i)?.text();
                for range in spans {
                    parts.push(text.get(range.clone())?.to_owned())
                }
            }
            return parts
                .iter()
                .any(|part| !part.is_empty())
                .then(|| parts.join("\n"));
        }
        if a == b {
            return None;
        }
        let lines = self.lines.borrow();
        let mut result = String::new();
        for i in a.row.min(b.row)..=a.row.max(b.row) {
            let text = lines.get(i)?.text();
            if i > a.row.min(b.row) {
                result.push('\n')
            }
            if let Some(range) = self.range(i, &text) {
                result.push_str(&text[range])
            }
        }
        (!result.is_empty()).then_some(result)
    }
    fn cursor(&self, row: usize, pos: Point<Pixels>) -> Cursor {
        let lines = self.lines.borrow();
        let byte = lines[row].index_for_position(pos).unwrap_or_else(|ix| ix);
        Cursor { row, byte }
    }
    fn start(&mut self, row: usize, event: &MouseDownEvent) {
        self.stop();
        self.block = None;
        self.pressed = true;
        let cursor = self.cursor(row, event.position);
        if event.click_count >= 2 {
            let text = self.lines.borrow()[row].text();
            let (mut start, mut end) = (0, text.len());
            if event.click_count == 2
                && let Some(ch) = text.get(cursor.byte..).and_then(|s| s.chars().next())
            {
                let class = |c: char| (c.is_alphanumeric() || c == '_', c.is_whitespace());
                let same = |c: char| class(c) == class(ch);
                start = text[..cursor.byte]
                    .rfind(|c| !same(c))
                    .map_or(0, |i| i + text[i..].chars().next().unwrap().len_utf8());
                end = text[cursor.byte..]
                    .find(|c| !same(c))
                    .map_or(text.len(), |i| cursor.byte + i);
            }
            self.span = Some((Cursor { row, byte: start }, Cursor { row, byte: end }));
            self.dragging = false;
        } else {
            let anchor = if event.modifiers.alt {
                self.block = Some(Block {
                    origin: event.position - self.lines.borrow()[row].bounds().origin,
                    first: row,
                    rows: vec![],
                });
                cursor
            } else if event.modifiers.shift {
                self.span.map_or(cursor, |(a, _)| a)
            } else {
                cursor
            };
            self.span = Some((anchor, cursor));
            self.dragging = true;
        }
    }
    pub fn extend(&mut self, pos: Point<Pixels>) -> bool {
        if !self.dragging {
            return false;
        }
        let lines = self.lines.borrow();
        if lines.is_empty() {
            return false;
        }
        let row = lines
            .partition_point(|line| line.bounds().bottom() < pos.y)
            .min(lines.len() - 1);
        let cursor = self.cursor(row, pos);
        if let Some(block) = &mut self.block
            && let Some((anchor, end)) = &mut self.span
        {
            block.update(&lines, anchor.row, row, pos);
            *end = cursor;
            return true;
        }
        if let Some((_, end)) = &mut self.span
            && *end != cursor
        {
            *end = cursor;
            return true;
        }
        false
    }
    pub fn finish(&mut self, pos: Point<Pixels>) -> bool {
        if !std::mem::take(&mut self.pressed) {
            return false;
        }
        self.scroll_task = None;
        if self.dragging {
            self.extend(pos);
            self.dragging = false;
            if let Some((a, b)) = self.span
                && self.block.is_none()
                && a == b
            {
                self.span = Some((
                    Cursor { byte: 0, ..a },
                    Cursor {
                        byte: self.lines.borrow()[a.row].len(),
                        ..a
                    },
                ));
            }
        }
        true
    }
    pub fn render(
        &self,
        row: usize,
        text: &str,
        base: Div,
        mut spans: Vec<(Range<usize>, HighlightStyle)>,
        c: &Ctx,
    ) -> Div {
        let linear;
        let ranges = if let Some(block) = &self.block {
            row.checked_sub(block.first)
                .and_then(|i| block.rows.get(i))
                .map(Vec::as_slice)
                .unwrap_or_default()
        } else {
            linear = self.range(row, text);
            linear.as_slice()
        };
        for range in ranges
            .iter()
            .filter(|r| !r.is_empty() && text.get((*r).clone()).is_some())
        {
            // StyledText requires non-overlapping runs.
            spans.retain(|(r, _)| r.end <= range.start || r.start >= range.end);
            spans.push((
                range.clone(),
                HighlightStyle {
                    background_color: Some(rgba(0x7984c699).into()),
                    ..Default::default()
                },
            ));
        }
        if !ranges.is_empty() {
            spans.sort_by_key(|(range, _)| range.start);
        }
        let styled = StyledText::new(text.to_owned()).with_highlights(spans);
        self.lines.borrow_mut().push(styled.layout().clone());
        base.cursor_text().child(styled).on_mouse_down(
            MouseButton::Left,
            c.listener(move |s, event: &MouseDownEvent, w, c| {
                if event.modifiers.platform {
                    let link = {
                        let lines = s.ui.selection.lines.borrow();
                        let layout = &lines[row];
                        let text = layout.text();
                        layout
                            .index_for_position(event.position)
                            .ok()
                            .and_then(|index| {
                                super::main_pane::web_links(&text)
                                    .find(|range| range.contains(&index))
                                    .map(|range| text[range].to_owned())
                            })
                    };
                    if let Some(link) = link {
                        s.preview_link(link, w, c);
                        c.stop_propagation();
                        return;
                    }
                }
                s.ui.selection.start(row, event);
                if let Some(field) = &s.ui.terminal {
                    field.input.update(c, |i, c| {
                        i.unselect(w, c);
                        i.focus(w, c)
                    })
                }
                c.notify()
            }),
        )
    }
}

// Capture the gesture at window level: the pointer can be over another pane
// by the time the user releases the button.
pub(super) fn tracker(c: &Ctx) -> impl IntoElement {
    let moved = c.listener(|s, event: &MouseMoveEvent, _, c| {
        let sel = &mut s.ui.selection;
        if !sel.dragging {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            sel.stop();
            return;
        }
        sel.pointer = event.position;
        let scroll = &s.ui.terminal_scroll;
        if sel.extend(clamp_pointer(event.position, scroll)) {
            c.notify()
        }
        if speed(event.position, scroll) == 0. {
            sel.scroll_task = None;
        } else if sel.scroll_task.is_none() {
            sel.scroll_task = Some(c.spawn(async move |view, c| {
                loop {
                    c.background_executor()
                        .timer(std::time::Duration::from_millis(16))
                        .await;
                    if view
                        .update(c, |s, c| {
                            let sel = &mut s.ui.selection;
                            let scroll = &s.ui.terminal_scroll;
                            let offset = scroll.offset();
                            let y = (offset.y + px(speed(sel.pointer, scroll)))
                                .clamp(-scroll.max_offset().y, px(0.));
                            if !sel.dragging || y == offset.y {
                                sel.scroll_task = None;
                                return false;
                            }
                            scroll.set_offset(point(offset.x, y));
                            // Layouts still describe the previous frame until the next paint.
                            let mut p = clamp_pointer(sel.pointer, scroll);
                            p.y += offset.y - y;
                            sel.extend(p);
                            c.notify();
                            true
                        })
                        .ok()
                        != Some(true)
                    {
                        break;
                    }
                }
            }));
        }
    });
    let released = c.listener(|s, event: &MouseUpEvent, _, c| {
        if event.button == MouseButton::Left
            && s.ui
                .selection
                .finish(clamp_pointer(event.position, &s.ui.terminal_scroll))
        {
            if s.prefs.copy_on_select
                && let Some(text) = s.ui.selection.text()
            {
                copy(text, c)
            }
            c.notify()
        }
    });
    canvas(
        |_, _, _| {},
        move |_, _, w, _| {
            w.on_mouse_event(move |event: &MouseMoveEvent, phase, w, c| {
                if phase == DispatchPhase::Capture {
                    moved(event, w, c)
                }
            });
            w.on_mouse_event(move |event: &MouseUpEvent, phase, w, c| {
                if phase == DispatchPhase::Capture {
                    released(event, w, c)
                }
            })
        },
    )
    .absolute()
    .size_0()
}
fn clamp_pointer(mut pos: Point<Pixels>, scroll: &ScrollHandle) -> Point<Pixels> {
    let b = scroll.bounds();
    pos.y = pos.y.clamp(b.top(), (b.bottom() - px(1.)).max(b.top()));
    pos
}
fn speed(pos: Point<Pixels>, scroll: &ScrollHandle) -> f32 {
    let b = scroll.bounds();
    let dy = if pos.y < b.top() {
        b.top() - pos.y
    } else if pos.y > b.bottom() {
        b.bottom() - pos.y
    } else {
        return 0.;
    };
    dy.as_f32().signum() * (2. + dy.as_f32().abs() * 0.35).min(36.)
}
