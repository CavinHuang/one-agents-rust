use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::TrayCommand;

pub struct TrayController {
    tray: TrayIcon,
    status_item: MenuItem,
    show_id: MenuId,
    quit_id: MenuId,
}

impl TrayController {
    pub fn install() -> Result<Self, String> {
        let menu = Menu::new();
        let show_item = MenuItem::new("打开 OneRust 主窗口", true, None);
        let status_item = MenuItem::new("状态：运行中 0 / 待审批 0", false, None);
        let quit_item = MenuItem::new("退出 OneRust", true, None);

        let show_id = show_item.id().clone();
        let quit_id = quit_item.id().clone();

        menu.append(&show_item).map_err(|e| e.to_string())?;
        menu.append(&status_item).map_err(|e| e.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        menu.append(&quit_item).map_err(|e| e.to_string())?;

        // Generate a crisp 16x16 RGBA fallback badge icon so tray creation never fails
        // if an external ICO asset is absent.
        let icon = build_default_rgba_icon()?;

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("OneRust — 运行中: 0 · 待审批: 0")
            .with_icon(icon)
            .build()
            .map_err(|e| e.to_string())?;

        Ok(Self {
            tray,
            status_item,
            show_id,
            quit_id,
        })
    }

    pub fn update_counts(&self, running: usize, waiting: usize) {
        let tooltip = format!("OneRust — 运行中: {running} · 待审批: {waiting}");
        let _ = self.tray.set_tooltip(Some(tooltip));
        self.status_item
            .set_text(format!("状态：运行中 {running} / 待审批 {waiting}"));
    }

    pub fn poll_command(&self) -> Option<TrayCommand> {
        if let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.show_id {
                return Some(TrayCommand::ShowMainWindow);
            }
            if ev.id == self.quit_id {
                return Some(TrayCommand::RequestQuit);
            }
        }
        if let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if matches!(
                ev,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                return Some(TrayCommand::ShowMainWindow);
            }
        }
        None
    }
}

fn build_default_rgba_icon() -> Result<Icon, String> {
    const SIZE: u32 = 16;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let idx = ((y * SIZE + x) * 4) as usize;
            let border = x == 0 || y == 0 || x == SIZE - 1 || y == SIZE - 1;
            if border {
                rgba[idx..idx + 4].copy_from_slice(&[38, 128, 235, 255]);
            } else {
                rgba[idx..idx + 4].copy_from_slice(&[24, 30, 42, 255]);
            }
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE).map_err(|e| e.to_string())
}
