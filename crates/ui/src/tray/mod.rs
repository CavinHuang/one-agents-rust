//! System tray residency controller (Windows `tray-icon` + non-Windows no-op stub).

#[cfg(windows)]
mod windows;

pub const HIDE_TO_TRAY_NOTICE: &str = "OneRust 已最小化到系统托盘，活跃任务仍在后台运行";

/// Formats the tray hover tooltip showing live running and waiting session counts.
pub fn format_tray_tooltip(running: usize, waiting: usize) -> String {
    format!("OneRust — 运行中: {running} · 待审批: {waiting}")
}

/// Formats the read-only status menu row inside the tray context menu.
pub fn format_tray_status_label(running: usize, waiting: usize) -> String {
    format!("状态：运行中 {running} / 待审批 {waiting}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ShowMainWindow,
    RequestQuit,
}

#[cfg(windows)]
pub use windows::TrayController;

#[cfg(not(windows))]
pub struct TrayController;

#[cfg(not(windows))]
impl TrayController {
    pub fn install() -> Result<Self, String> {
        Ok(Self)
    }

    pub fn update_counts(&self, _running: usize, _waiting: usize) {}

    pub fn show_hide_notice(&self) {}

    pub fn poll_command(&self) -> Option<TrayCommand> {
        None
    }
}
