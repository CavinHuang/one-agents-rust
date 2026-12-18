//! Embedded CLI terminal view backed by `one_pty::session::PtySessionHandle`.
//! Renders structured viewport lines from `alacritty_terminal`, forwards keyboard
//! input bytes and clipboard paste, supports Ctrl+C interrupt, resize sync, and
//! in-viewport text search highlighting.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, Div, FontWeight, KeyDownEvent, Stateful, Styled, div, prelude::*, px, rgb, rgba,
};
use one_pty::session::PtySessionHandle;
use one_pty::snapshot::ViewportSnapshot;

/// Encodes a GPUI `KeyDownEvent` into VT/ANSI terminal input bytes suitable for
/// writing to a ConPTY / POSIX PTY session.
pub fn encode_key_event_to_pty(ev: &KeyDownEvent) -> Option<Vec<u8>> {
    let ks = &ev.keystroke;
    if ks.modifiers.control {
        if ks.key.len() == 1 {
            let b = ks.key.as_bytes()[0].to_ascii_lowercase();
            if b.is_ascii_lowercase() {
                return Some(vec![b - b'a' + 1]);
            }
        }
        return None;
    }

    match ks.key.as_str() {
        "enter" => Some(b"\r".to_vec()),
        "backspace" => Some(vec![0x7f]),
        "tab" => Some(b"\t".to_vec()),
        "escape" => Some(vec![0x1b]),
        "up" => Some(b"\x1b[A".to_vec()),
        "down" => Some(b"\x1b[B".to_vec()),
        "right" => Some(b"\x1b[C".to_vec()),
        "left" => Some(b"\x1b[D".to_vec()),
        "home" => Some(b"\x1b[H".to_vec()),
        "end" => Some(b"\x1b[F".to_vec()),
        "delete" => Some(b"\x1b[3~".to_vec()),
        "space" => Some(b" ".to_vec()),
        _ => ks
            .key_char
            .as_ref()
            .filter(|s| !s.is_empty())
            .map(|s| s.as_bytes().to_vec()),
    }
}

/// Computes terminal `(cols, rows)` from an approximate pixel viewport box.
pub fn estimate_terminal_grid(width_px: f32, height_px: f32) -> (u16, u16) {
    let cell_w = 7.6_f32;
    let cell_h = 18.0_f32;
    let cols = ((width_px - 28.0).max(160.0) / cell_w).floor() as u16;
    let rows = ((height_px - 28.0).max(80.0) / cell_h).floor() as u16;
    (cols.clamp(40, 240), rows.clamp(10, 80))
}

/// Joins non-empty trailing viewport lines into plain text for clipboard copy.
pub fn viewport_plain_text(snapshot: &ViewportSnapshot) -> String {
    let last_non_empty = snapshot
        .lines
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .map(|i| i + 1)
        .unwrap_or(0);
    snapshot.lines[..last_non_empty].join("\n")
}

/// Renders the live CLI terminal surface from a `ViewportSnapshot`, highlighting
/// any lines matching `find_query`.
pub fn render_terminal_surface(
    snapshot: &ViewportSnapshot,
    find_query: &str,
    pty_alive: bool,
) -> Stateful<Div> {
    let query_lower = find_query.trim().to_lowercase();
    let mut container = div()
        .id("live-cli-terminal")
        .flex_1()
        .w_full()
        .min_h_0()
        .overflow_y_scroll()
        .bg(rgb(0x0d1117))
        .border_1()
        .border_color(rgba(0xffffff1a))
        .rounded(px(8.))
        .p(px(12.))
        .flex()
        .flex_col()
        .gap(px(2.));

    if snapshot.lines.is_empty() {
        container = container.child(
            div()
                .text_size(px(12.))
                .text_color(rgb(0x8b949e))
                .child(if pty_alive {
                    "终端正在启动，等待 PTY 输出..."
                } else {
                    "终端进程已退出，可点击上方“冷恢复会话”重新接入。"
                }),
        );
        return container;
    }

    for (idx, line) in snapshot.lines.iter().enumerate() {
        let is_match = !query_lower.is_empty() && line.to_lowercase().contains(&query_lower);
        let is_cursor_line = idx == snapshot.cursor_row && pty_alive;
        let display_line = if line.is_empty() {
            " ".to_string()
        } else {
            line.clone()
        };

        let mut row = div()
            .w_full()
            .px(px(4.))
            .text_size(px(12.5))
            .line_height(px(18.))
            .text_color(rgb(0xe6edf3));

        if is_match {
            row = row.bg(rgba(0xf2cc6033)).font_weight(FontWeight::SEMIBOLD);
        } else if is_cursor_line {
            row = row.bg(rgba(0x58a6ff18));
        }

        container = container.child(row.child(display_line));
    }

    container
}

/// Convenience helper to forward an encoded keystroke directly to a live PTY handle.
pub fn forward_key_to_pty(pty: &Arc<PtySessionHandle>, ev: &KeyDownEvent) -> bool {
    if let Some(bytes) = encode_key_event_to_pty(ev) {
        return pty.write_bytes(&bytes).is_ok();
    }
    false
}

/// Forwards pasted text to the live PTY handle (normalizing CRLF -> CR).
pub fn forward_paste_to_pty(pty: &Arc<PtySessionHandle>, text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
    pty.write_bytes(normalized.as_bytes()).is_ok()
}

/// Renders the CLI mode informational header banner.
pub fn render_cli_mode_banner(cols: usize, rows: usize, alive: bool) -> AnyElement {
    let status = if alive {
        format!("CLI 模式 · 终端内直接审批与交互 · {cols}x{rows}")
    } else {
        "CLI 模式 · 进程已退出（支持冷恢复）".to_string()
    };

    div()
        .flex_1()
        .px(px(10.))
        .py(px(6.))
        .rounded(px(6.))
        .bg(rgba(0x58a6ff18))
        .border_1()
        .border_color(rgba(0x58a6ff44))
        .text_size(px(12.))
        .text_color(rgb(0xa5d6ff))
        .child(status)
        .into_any_element()
}
