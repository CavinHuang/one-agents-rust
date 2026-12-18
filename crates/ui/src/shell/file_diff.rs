//! In-memory unified/split presentation of the preview's synthetic Git changes.
use super::{widgets::ui, workbench::*, *};
use gpui_kit::{Div, FontWeight, rgba};

#[derive(Clone, Copy)]
struct Line<'a> {
    index: usize,
    old: Option<u32>,
    new: Option<u32>,
    kind: Kind,
    text: &'a str,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Header,
    Context,
    Removed,
    Added,
}
fn read(patch: &str) -> Vec<Line<'_>> {
    let (mut old, mut new) = (0, 0);
    let mut begun = false;
    patch
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            if line.starts_with("@@ ") {
                let mut range = line.split_whitespace().skip(1);
                let first = |range: Option<&str>| {
                    range
                        .and_then(|s| s.get(1..))
                        .and_then(|s| s.split(',').next())
                        .and_then(|s| s.parse::<u32>().ok())
                };
                old = first(range.next())?;
                new = first(range.next())?;
                begun = true;
                return Some(Line {
                    index,
                    old: None,
                    new: None,
                    kind: Kind::Header,
                    text: line,
                });
            }
            if !begun {
                return None;
            }
            let tail = line.get(1..)?;
            match line.as_bytes().first()? {
                b' ' => {
                    let row = Line {
                        index,
                        old: Some(old),
                        new: Some(new),
                        kind: Kind::Context,
                        text: tail,
                    };
                    old += 1;
                    new += 1;
                    Some(row)
                }
                b'-' => {
                    let row = Line {
                        index,
                        old: Some(old),
                        new: None,
                        kind: Kind::Removed,
                        text: tail,
                    };
                    old += 1;
                    Some(row)
                }
                b'+' => {
                    let row = Line {
                        index,
                        old: None,
                        new: Some(new),
                        kind: Kind::Added,
                        text: tail,
                    };
                    new += 1;
                    Some(row)
                }
                _ => None,
            }
        })
        .collect()
}

enum Split<'a> {
    Header(Line<'a>),
    Pair(Option<Line<'a>>, Option<Line<'a>>),
}
fn pair<'a>(lines: &[Line<'a>]) -> Vec<Split<'a>> {
    let mut result = Vec::new();
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let flush =
        |result: &mut Vec<Split<'a>>, left: &mut Vec<Line<'a>>, right: &mut Vec<Line<'a>>| {
            for i in 0..left.len().max(right.len()) {
                result.push(Split::Pair(left.get(i).copied(), right.get(i).copied()));
            }
            left.clear();
            right.clear();
        };
    for &line in lines {
        match line.kind {
            Kind::Removed => left.push(line),
            Kind::Added => right.push(line),
            Kind::Context | Kind::Header => {
                flush(&mut result, &mut left, &mut right);
                result.push(if line.kind == Kind::Header {
                    Split::Header(line)
                } else {
                    Split::Pair(Some(line), Some(line))
                });
            }
        }
    }
    flush(&mut result, &mut left, &mut right);
    result
}

pub(super) fn render(s: &AppShell, patch: &str, split: bool, c: &Ctx) -> Div {
    let lines = read(patch);
    let colors = shell_colors(c);
    let added = lines.iter().filter(|x| x.kind == Kind::Added).count();
    let removed = lines.iter().filter(|x| x.kind == Kind::Removed).count();
    let chunks = lines.iter().filter(|x| x.kind == Kind::Header).count();
    let count = if Locale::current() == Locale::ZhCn {
        format!("{chunks} 处改动")
    } else {
        format!("{chunks} hunks")
    };
    let banner = row()
        .gap(ui(11.))
        .h(ui(34.))
        .px(ui(10.))
        .flex_shrink_0()
        .child(widgets::label(
            "M",
            11.,
            FontWeight::SEMIBOLD,
            c.theme().primary,
        ))
        .child(widgets::label(
            &format!("+{added}"),
            11.,
            FontWeight::MEDIUM,
            colors.lamp_ready,
        ))
        .child(widgets::label(
            &format!("−{removed}"),
            11.,
            FontWeight::MEDIUM,
            colors.lamp_stopped,
        ))
        .child(widgets::label(
            &count,
            11.,
            FontWeight::NORMAL,
            colors.menu_icon,
        ));
    let area = col()
        .id("file-diff-rows")
        .test_support()
        .overflow_y_scroll()
        .flex_1()
        .border_1()
        .border_color(colors.menu_rule)
        .rounded(ui(8.));
    let area = if split {
        area.children(pair(&lines).into_iter().map(|line| {
            match line {
                Split::Header(header) => hunk(header, c),
                Split::Pair(old, new) => row()
                    .items_stretch()
                    .w_full()
                    .flex_shrink_0()
                    .child(selectable(
                        cell(old, true, false, c)
                            .border_r_1()
                            .border_color(colors.menu_rule),
                        old,
                        "file-diff-old-line",
                        s,
                        c,
                    ))
                    .child(selectable(
                        cell(new, false, true, c),
                        new,
                        "file-diff-new-line",
                        s,
                        c,
                    )),
            }
        }))
    } else {
        area.children(lines.into_iter().map(|line| {
            if line.kind == Kind::Header {
                hunk(line, c).into_any_element()
            } else {
                selectable(
                    cell(Some(line), true, true, c),
                    Some(line),
                    "file-line",
                    s,
                    c,
                )
            }
        }))
    };
    col().size_full().child(
        col()
            .id("file-diff-preview")
            .test_support()
            .w_full()
            .h_full()
            .p(ui(10.))
            .child(banner)
            .child(area),
    )
}

fn selectable(
    entry: Div,
    line: Option<Line<'_>>,
    id: &'static str,
    s: &AppShell,
    c: &Ctx,
) -> AnyElement {
    let Some(line) = line else {
        return entry.into_any_element();
    };
    let entry = entry.when(files::line_selected(s, line.index), |v| {
        v.bg(c.theme().primary.opacity(0.22))
    });
    click(entry, (id, line.index), c, move |s, w, _| {
        files::select_line(s, line.index, w);
    })
}

fn hunk(line: Line<'_>, c: &Ctx) -> Div {
    row()
        .w_full()
        .min_h(ui(23.))
        .flex_shrink_0()
        .px(ui(9.))
        .bg(c.theme().primary.opacity(0.09))
        .child(widgets::mono(line.text, 11., c.theme().primary, c).whitespace_normal())
}
fn cell(line: Option<Line<'_>>, old: bool, new: bool, c: &Ctx) -> Div {
    let colors = shell_colors(c);
    let theme = c.theme();
    let code = line.map_or("", |l| l.text);
    let (number, fill, indicator, ink) = match line.map(|l| l.kind) {
        Some(Kind::Added) => (
            "+",
            colors.lamp_ready.opacity(0.13),
            colors.lamp_ready,
            theme.foreground,
        ),
        Some(Kind::Removed) => (
            "−",
            colors.lamp_stopped.opacity(0.12),
            colors.lamp_stopped,
            theme.foreground,
        ),
        _ => ("", rgba(0).into(), rgba(0).into(), theme.foreground),
    };
    let gutter = |number: Option<u32>| {
        let label = number.map(|n| n.to_string()).unwrap_or_default();
        widgets::mono(&label, 11., colors.menu_icon, c)
            .w(ui(34.))
            .text_center()
            .flex_shrink_0()
    };
    row()
        .min_w_0()
        // Only split cells flex: their parent is a horizontal pair.
        // Unified rows sit in a column and keep their natural line height.
        .when(old && new, |v| v.w_full())
        .when(!old || !new, |v| v.flex_1())
        .flex_shrink_0()
        .min_h(ui(23.))
        .bg(fill)
        .border_l_2()
        .border_color(indicator)
        .items_start()
        .when(old, |v| v.child(gutter(line.and_then(|l| l.old))))
        .when(new, |v| v.child(gutter(line.and_then(|l| l.new))))
        .child(
            widgets::mono(number, 11., indicator, c)
                .w(ui(16.))
                .flex_shrink_0(),
        )
        .child(
            widgets::mono(code, 12., ink, c)
                .min_w_0()
                .flex_1()
                .whitespace_normal(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_aligns_unbalanced_edits_and_keeps_independent_counters() {
        let lines = read(
            "--- a/README.md
+++ b/README.md
@@ -4,3 +4,4 @@
 title
-old
+甲
+乙
 footer
",
        );
        let pairs = pair(&lines);
        assert!(matches!(
            pairs[2],
            Split::Pair(
                Some(Line { old: Some(5), .. }),
                Some(Line {
                    new: Some(5),
                    text: "甲",
                    ..
                })
            )
        ));
        assert!(matches!(
            pairs[3],
            Split::Pair(
                None,
                Some(Line {
                    new: Some(6),
                    text: "乙",
                    ..
                })
            )
        ));
        assert!(matches!(
            pairs[4],
            Split::Pair(
                Some(Line { old: Some(6), .. }),
                Some(Line { new: Some(7), .. })
            )
        ));
    }
}
