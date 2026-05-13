#[cfg(windows)]
mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ToggleVisibility,
    OpenConfig,
    Quit,
}

#[cfg(windows)]
pub use windows::install_overlay_hooks;

#[cfg(windows)]
pub use windows::reassert_topmost;

#[cfg(windows)]
pub use windows::update_radius;

#[cfg(windows)]
pub use windows::get_cursor_screen_pos;

#[cfg(windows)]
pub use windows::is_secondary_button_down;

#[cfg(windows)]
pub use windows::install_tray;

#[cfg(windows)]
pub use windows::take_tray_commands;

#[cfg(not(windows))]
pub fn install_overlay_hooks(_frame: &mut eframe::Frame, _installed: &mut bool) {}

#[cfg(not(windows))]
pub fn reassert_topmost(_frame: &mut eframe::Frame) {}

#[cfg(not(windows))]
pub fn update_radius(_radius: f32) {}

#[cfg(not(windows))]
pub fn get_cursor_screen_pos() -> Option<eframe::egui::Pos2> {
    None
}

#[cfg(not(windows))]
pub fn is_secondary_button_down() -> bool {
    false
}

#[cfg(not(windows))]
pub fn install_tray() {}

#[cfg(not(windows))]
pub fn take_tray_commands() -> Vec<TrayCommand> {
    Vec::new()
}
