use chrono::{DateTime, Local, Timelike};
use eframe::egui;

use crate::config::WindowStateFile;
use crate::style::debug_text_color;

#[allow(clippy::too_many_arguments)]
pub fn paint_debug(
    painter: &egui::Painter,
    rect: egui::Rect,
    center: egui::Pos2,
    ctx: &egui::Context,
    now: DateTime<Local>,
    state: &WindowStateFile,
    radius: f32,
    subclass_status: &str,
) {
    let debug_line1 = format!(
        "{:02}:{:02}:{:02}  smooth:{}  pm:{}  debug:{}  subclass:{}  q:quit",
        now.hour(),
        now.minute(),
        now.second(),
        state.smooth_second_hand as u8,
        state.pm_marker_label,
        state.debug_text as u8,
        subclass_status,
    );
    let debug_line2 = ctx.input(|i| {
        i.pointer
            .hover_pos()
            .map_or(String::from("mouse: --"), |p| {
                let dx = p.x - center.x;
                let dy = p.y - center.y;
                let dist = (dx * dx + dy * dy).sqrt();
                let region = if dist <= radius {
                    "INSIDE"
                } else {
                    "OUTSIDE (passthrough)"
                };
                format!(
                    "mouse: {:.1},{:.1}  dist: {:.1}  {}  r:{:.0}",
                    p.x, p.y, dist, region, radius
                )
            })
    });

    painter.text(
        rect.left_top() + egui::vec2(12.0, 12.0),
        egui::Align2::LEFT_TOP,
        format!("{}\n{}", debug_line1, debug_line2),
        egui::FontId::monospace(13.0),
        debug_text_color(),
    );
}
