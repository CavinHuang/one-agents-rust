//! System tray residency controller (Windows `tray-icon` + non-Windows no-op stub).

#[cfg(windows)]
mod windows;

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

    pub fn poll_command(&self) -> Option<TrayCommand> {
        None
    }
}
