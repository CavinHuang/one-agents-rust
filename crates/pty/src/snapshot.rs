use std::fmt::Write as _;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

/// Plain-text structured viewport line snapshot for native desktop (GPUI) rendering
/// and terminal find/selection integration without re-parsing ANSI escape sequences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportSnapshot {
    pub cols: usize,
    pub rows: usize,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub lines: Vec<String>,
}

/// Extracts the visible viewport lines and cursor coordinates directly from
/// `alacritty_terminal::Term`.
pub fn extract_viewport_snapshot(term: &Term<VoidListener>) -> ViewportSnapshot {
    let grid = term.grid();
    let cols = grid.columns();
    let rows = grid.screen_lines();
    let mut lines = Vec::with_capacity(rows);

    for row in 0..rows {
        let line = Line(row as i32);
        let mut last_col = 0usize;
        for col in (0..cols).rev() {
            let cell = &grid[line][Column(col)];
            if cell.c != ' ' {
                last_col = col + 1;
                break;
            }
        }
        let mut text = String::with_capacity(last_col);
        for col in 0..last_col {
            let cell = &grid[line][Column(col)];
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            text.push(cell.c);
        }
        lines.push(text);
    }

    let cursor = grid.cursor.point;
    ViewportSnapshot {
        cols,
        rows,
        cursor_row: cursor.line.0.max(0) as usize,
        cursor_col: cursor.column.0,
        lines,
    }
}

/// Serializes the current visible viewport of an `alacritty_terminal::Term`
/// into an ANSI/SGR byte stream suitable for restoring `xterm.js` on attach/reconnect.
pub fn serialize_term_snapshot(term: &Term<VoidListener>) -> Vec<u8> {
    let grid = term.grid();
    let cols = grid.columns();
    let rows = grid.screen_lines();

    let mut out = String::with_capacity(cols * rows * 2);
    // Clear screen and move cursor home
    out.push_str("\x1b[0m\x1b[2J\x1b[H");

    let mut prev_fg: Option<Color> = None;
    let mut prev_bg: Option<Color> = None;
    let mut prev_flags = Flags::empty();

    for row in 0..rows {
        let line = Line(row as i32);
        // Find last non-empty cell to avoid trailing spaces bloat
        let mut last_col = 0usize;
        for col in (0..cols).rev() {
            let cell = &grid[line][Column(col)];
            if cell.c != ' ' || cell.bg != Color::Named(NamedColor::Background) {
                last_col = col + 1;
                break;
            }
        }

        for col in 0..last_col {
            let cell = &grid[line][Column(col)];
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }

            let style_flags = cell.flags & (Flags::BOLD | Flags::ITALIC | Flags::UNDERLINE | Flags::INVERSE);
            if prev_fg != Some(cell.fg) || prev_bg != Some(cell.bg) || prev_flags != style_flags {
                out.push_str("\x1b[0");
                if style_flags.contains(Flags::BOLD) {
                    out.push_str(";1");
                }
                if style_flags.contains(Flags::ITALIC) {
                    out.push_str(";3");
                }
                if style_flags.contains(Flags::UNDERLINE) {
                    out.push_str(";4");
                }
                if style_flags.contains(Flags::INVERSE) {
                    out.push_str(";7");
                }
                push_fg(&mut out, cell.fg);
                push_bg(&mut out, cell.bg);
                out.push('m');
                prev_fg = Some(cell.fg);
                prev_bg = Some(cell.bg);
                prev_flags = style_flags;
            }

            out.push(cell.c);
        }

        if row + 1 < rows {
            out.push_str("\x1b[0m\r\n");
            prev_fg = None;
            prev_bg = None;
            prev_flags = Flags::empty();
        }
    }

    // Restore cursor position (1-indexed)
    let cursor = grid.cursor.point;
    let _ = write!(
        out,
        "\x1b[0m\x1b[{};{}H",
        cursor.line.0.max(0) + 1,
        cursor.column.0 + 1
    );

    out.into_bytes()
}

fn push_fg(out: &mut String, color: Color) {
    match color {
        Color::Named(NamedColor::Foreground) => {}
        Color::Named(n) => {
            if let Some(code) = named_fg_code(n) {
                let _ = write!(out, ";{code}");
            }
        }
        Color::Indexed(idx) => {
            let _ = write!(out, ";38;5;{idx}");
        }
        Color::Spec(rgb) => {
            let _ = write!(out, ";38;2;{};{};{}", rgb.r, rgb.g, rgb.b);
        }
    }
}

fn push_bg(out: &mut String, color: Color) {
    match color {
        Color::Named(NamedColor::Background) => {}
        Color::Named(n) => {
            if let Some(code) = named_bg_code(n) {
                let _ = write!(out, ";{code}");
            }
        }
        Color::Indexed(idx) => {
            let _ = write!(out, ";48;5;{idx}");
        }
        Color::Spec(rgb) => {
            let _ = write!(out, ";48;2;{};{};{}", rgb.r, rgb.g, rgb.b);
        }
    }
}

fn named_fg_code(n: NamedColor) -> Option<u8> {
    Some(match n {
        NamedColor::Black => 30,
        NamedColor::Red => 31,
        NamedColor::Green => 32,
        NamedColor::Yellow => 33,
        NamedColor::Blue => 34,
        NamedColor::Magenta => 35,
        NamedColor::Cyan => 36,
        NamedColor::White => 37,
        NamedColor::BrightBlack => 90,
        NamedColor::BrightRed => 91,
        NamedColor::BrightGreen => 92,
        NamedColor::BrightYellow => 93,
        NamedColor::BrightBlue => 94,
        NamedColor::BrightMagenta => 95,
        NamedColor::BrightCyan => 96,
        NamedColor::BrightWhite => 97,
        _ => return None,
    })
}

fn named_bg_code(n: NamedColor) -> Option<u8> {
    Some(match n {
        NamedColor::Black => 40,
        NamedColor::Red => 41,
        NamedColor::Green => 42,
        NamedColor::Yellow => 43,
        NamedColor::Blue => 44,
        NamedColor::Magenta => 45,
        NamedColor::Cyan => 46,
        NamedColor::White => 47,
        NamedColor::BrightBlack => 100,
        NamedColor::BrightRed => 101,
        NamedColor::BrightGreen => 102,
        NamedColor::BrightYellow => 103,
        NamedColor::BrightBlue => 104,
        NamedColor::BrightMagenta => 105,
        NamedColor::BrightCyan => 106,
        NamedColor::BrightWhite => 107,
        _ => return None,
    })
}
