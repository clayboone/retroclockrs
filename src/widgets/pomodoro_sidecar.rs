use eframe::egui;
use std::f32::consts::TAU;

use crate::config::PomodoroArcStyle;

/// Cyan color used for the pomodoro wedge/arc.
pub const POM_CYAN: egui::Color32 = egui::Color32::from_rgb(0, 210, 230);
/// Dim cyan fill for the wedge interior.
pub fn pom_cyan_fill() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0, 180, 200, 90)
}

/// Actions the pomodoro sidecar can emit back to the app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PomAction {
    None,
    /// User clicked START.
    Start,
    /// User clicked the active pom button to cancel the current pomodoro.
    Cancel,
    /// User scrolled; new clamped duration.
    AdjustDuration(u32),
}

/// Paint the pomodoro sidecar face and handle scroll/click interactions.
///
/// - `center`: center of the sidecar circle in window space
/// - `radius`: radius of the sidecar circle
/// - `duration_minutes`: currently selected pomodoro duration (1..=60)
/// - `scroll_increment`: minutes per scroll tick
/// - `pom_active`: if true, show the ONGOING POM button instead of the normal face
///
/// Returns a [`PomAction`].
pub fn paint_pom_sidecar(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    duration_minutes: u32,
    scroll_increment: u32,
    pom_active: bool,
) -> PomAction {
    use crate::style::{clock_outline, DEFAULT_CIRCLE_STROKE};

    let scale = radius / crate::style::DEFAULT_CIRCLE_RADIUS;

    // ── Outer circle ─────────────────────────────────────────────────────────
    painter.circle_stroke(
        center,
        radius,
        egui::Stroke::new(DEFAULT_CIRCLE_STROKE * scale, clock_outline()),
    );

    // Dark inner fill
    let inner_radius = (radius - DEFAULT_CIRCLE_STROKE * scale - 1.0).max(1.0);
    painter.circle_filled(
        center,
        inner_radius,
        egui::Color32::from_rgba_unmultiplied(10, 10, 10, 200),
    );

    // ── Cyan wedge fill (0 → duration_minutes) ───────────────────────────────
    if !pom_active {
        paint_pom_wedge(painter, center, inner_radius, duration_minutes);
    }

    // ── Tick marks (60 per revolution) ───────────────────────────────────────
    let tick_outer = inner_radius;
    let tick_short = tick_outer - 6.0 * scale;
    let tick_long = tick_outer - 12.0 * scale;
    let tick_stroke_thin = egui::Stroke::new(1.0 * scale, egui::Color32::from_rgb(160, 160, 160));
    let tick_stroke_five = egui::Stroke::new(2.0 * scale, egui::Color32::from_rgb(220, 220, 220));

    for tick in 0..60 {
        let turns = tick as f32 / 60.0;
        let angle = turns * TAU;
        let sin = angle.sin();
        let cos = angle.cos();
        let is_five = tick % 5 == 0;
        let inner_r = if is_five { tick_long } else { tick_short };
        let p1 = egui::pos2(center.x + tick_outer * sin, center.y - tick_outer * cos);
        let p2 = egui::pos2(center.x + inner_r * sin, center.y - inner_r * cos);
        painter.line_segment(
            [p1, p2],
            if is_five {
                tick_stroke_five
            } else {
                tick_stroke_thin
            },
        );
    }

    // ── Minute labels at 0, 5, 10, …, 55 ────────────────────────────────────
    let label_radius = inner_radius - 24.0 * scale;
    let font_size = (12.0 * scale).clamp(8.0, 18.0);
    for step in 0..12u32 {
        let minute_val = step * 5;
        let turns = minute_val as f32 / 60.0;
        let angle = turns * TAU;
        let pos = egui::pos2(
            center.x + label_radius * angle.sin(),
            center.y - label_radius * angle.cos(),
        );
        painter.text(
            pos,
            egui::Align2::CENTER_CENTER,
            minute_val.to_string(),
            egui::FontId::proportional(font_size),
            egui::Color32::WHITE,
        );
    }

    // ── Center START / ONGOING POM button ────────────────────────────────────
    let btn_radius = radius / 3.0;
    let btn_rect =
        egui::Rect::from_center_size(center, egui::vec2(btn_radius * 2.0, btn_radius * 2.0));

    let action = if pom_active {
        let btn_resp = ui.interact(
            btn_rect,
            ui.id().with("pom-cancel-btn"),
            egui::Sense::click(),
        );
        let (btn_fill, btn_outline, status_color, action_color) = if btn_resp.hovered() {
            (
                egui::Color32::from_rgba_unmultiplied(120, 18, 18, 245),
                egui::Stroke::new(2.5 * scale, egui::Color32::from_rgb(255, 120, 120)),
                egui::Color32::from_rgb(255, 210, 210),
                egui::Color32::from_rgb(255, 245, 245),
            )
        } else {
            (
                egui::Color32::from_rgba_unmultiplied(95, 14, 14, 235),
                egui::Stroke::new(2.0 * scale, egui::Color32::from_rgb(230, 90, 90)),
                egui::Color32::from_rgb(255, 185, 185),
                egui::Color32::WHITE,
            )
        };

        painter.circle_filled(center, btn_radius, btn_fill);
        painter.circle_stroke(center, btn_radius, btn_outline);

        let status_size = (8.0 * scale).clamp(6.0, 11.0);
        let action_size = (12.5 * scale).clamp(8.5, 17.0);
        painter.text(
            egui::pos2(center.x, center.y - 7.0 * scale),
            egui::Align2::CENTER_CENTER,
            "ONGOING",
            egui::FontId::proportional(status_size),
            status_color,
        );
        painter.text(
            egui::pos2(center.x, center.y + 7.0 * scale),
            egui::Align2::CENTER_CENTER,
            "CANCEL",
            egui::FontId::proportional(action_size),
            action_color,
        );

        if btn_resp.clicked() {
            PomAction::Cancel
        } else {
            PomAction::None
        }
    } else {
        let btn_resp = ui.interact(
            btn_rect,
            ui.id().with("pom-start-btn"),
            egui::Sense::click(),
        );
        let (btn_fill, btn_outline, text_color) = if btn_resp.hovered() {
            (
                egui::Color32::from_rgba_unmultiplied(0, 90, 45, 240),
                egui::Stroke::new(2.5 * scale, egui::Color32::from_rgb(0, 230, 90)),
                egui::Color32::from_rgb(180, 255, 200),
            )
        } else {
            (
                egui::Color32::from_rgba_unmultiplied(10, 40, 20, 220),
                egui::Stroke::new(2.0 * scale, egui::Color32::from_rgb(0, 200, 100)),
                egui::Color32::WHITE,
            )
        };

        painter.circle_filled(center, btn_radius, btn_fill);
        painter.circle_stroke(center, btn_radius, btn_outline);

        let label_size = (13.0 * scale).clamp(9.0, 18.0);
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            "START",
            egui::FontId::proportional(label_size),
            text_color,
        );

        if btn_resp.clicked() {
            PomAction::Start
        } else {
            PomAction::None
        }
    };

    // ── Scroll to adjust duration ─────────────────────────────────────────────
    if !pom_active {
        let sidecar_rect =
            egui::Rect::from_center_size(center, egui::vec2(radius * 2.0, radius * 2.0));
        let scroll_resp = ui.interact(
            sidecar_rect,
            ui.id().with("pom-scroll"),
            egui::Sense::hover(),
        );
        if scroll_resp.hovered() {
            // Use raw wheel input here: smooth_scroll_delta decays across frames,
            // which makes one wheel notch apply multiple duration changes.
            let scroll_delta = ui.input(|i| i.raw_scroll_delta.y);
            if scroll_delta.abs() > 0.1 {
                let increment = scroll_increment as i32;
                // Scroll up (positive y) = shorter; scroll down (negative y) = longer
                let delta = if scroll_delta > 0.0 {
                    -increment
                } else {
                    increment
                };
                let new_duration = ((duration_minutes as i32) + delta).clamp(1, 60) as u32;
                if new_duration != duration_minutes {
                    return PomAction::AdjustDuration(new_duration);
                }
            }
        }
    }

    action
}

/// Draw the cyan filled wedge from 12 o'clock spanning `duration_minutes` clockwise.
fn paint_pom_wedge(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    duration_minutes: u32,
) {
    if duration_minutes == 0 {
        return;
    }

    // Number of triangular segments to approximate the arc fill
    let segments = (duration_minutes * 4).max(4) as usize;
    let fraction = duration_minutes as f32 / 60.0;

    let fill = pom_cyan_fill();

    // Fan triangles from center
    for i in 0..segments {
        let t0 = i as f32 / segments as f32 * fraction;
        let t1 = (i + 1) as f32 / segments as f32 * fraction;
        let a0 = t0 * TAU;
        let a1 = t1 * TAU;
        let p0 = egui::pos2(center.x + radius * a0.sin(), center.y - radius * a0.cos());
        let p1 = egui::pos2(center.x + radius * a1.sin(), center.y - radius * a1.cos());
        painter.add(egui::Shape::convex_polygon(
            vec![center, p0, p1],
            fill,
            egui::Stroke::NONE,
        ));
    }

    // Outline the wedge boundary lines (from center to 0 and from center to end)
    let end_angle = fraction * TAU;
    let end_pt = egui::pos2(
        center.x + radius * end_angle.sin(),
        center.y - radius * end_angle.cos(),
    );
    let start_pt = egui::pos2(center.x, center.y - radius); // 12 o'clock

    let edge_stroke = egui::Stroke::new(2.0, POM_CYAN);
    painter.line_segment([center, start_pt], edge_stroke);
    painter.line_segment([center, end_pt], edge_stroke);

    // Outline arc along the rim
    let arc_pts: Vec<egui::Pos2> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32 * fraction;
            let a = t * TAU;
            egui::pos2(center.x + radius * a.sin(), center.y - radius * a.cos())
        })
        .collect();
    painter.add(egui::Shape::line(arc_pts, egui::Stroke::new(2.0, POM_CYAN)));
}

/// Paint the active pomodoro arc on the main clock face.
///
/// - `start_minute_turns`: fractional position of the arc start (0..1, where 0 = 12 o'clock)
/// - `duration_minutes`: length of the arc in minutes
/// - `radius`: main clock radius
pub fn paint_pom_arc_on_clock(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    start_minute_turns: f32,
    duration_minutes: u32,
    style: PomodoroArcStyle,
) {
    use crate::style::{DEFAULT_CIRCLE_STROKE, DEFAULT_HOUR_NUMBER_RADIUS};

    let scale = radius / crate::style::DEFAULT_CIRCLE_RADIUS;
    // Keep the active pom indicator clear of the numeral ring in both aliasing modes.
    let arc_radius = DEFAULT_HOUR_NUMBER_RADIUS * scale - 29.0 * scale;
    let arc_stroke = egui::Stroke::new(DEFAULT_CIRCLE_STROKE * scale * 2.0, POM_CYAN);

    let segments = (duration_minutes * 4).max(8) as usize;
    let fraction = duration_minutes as f32 / 60.0;

    let arc_pts: Vec<egui::Pos2> = (0..=segments)
        .map(|i| {
            let t = start_minute_turns + i as f32 / segments as f32 * fraction;
            let a = t * TAU;
            egui::pos2(
                center.x + arc_radius * a.sin(),
                center.y - arc_radius * a.cos(),
            )
        })
        .collect();

    match style {
        PomodoroArcStyle::Line => {
            painter.add(egui::Shape::line(arc_pts, arc_stroke));
        }
        PomodoroArcStyle::Fill => {
            let mut fill_points = Vec::with_capacity(arc_pts.len() + 1);
            fill_points.push(center);
            fill_points.extend(arc_pts.iter().copied());
            painter.add(egui::Shape::convex_polygon(
                fill_points,
                pom_cyan_fill(),
                egui::Stroke::NONE,
            ));

            if let Some(first_pt) = arc_pts.first().copied() {
                painter.line_segment([center, first_pt], egui::Stroke::new(2.0 * scale, POM_CYAN));
            }
            if let Some(last_pt) = arc_pts.last().copied() {
                painter.line_segment([center, last_pt], egui::Stroke::new(2.0 * scale, POM_CYAN));
            }
            painter.add(egui::Shape::line(arc_pts, arc_stroke));
        }
    }
}
