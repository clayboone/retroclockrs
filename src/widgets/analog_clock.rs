use chrono::{DateTime, Local, Timelike};
use eframe::egui;
use std::f32::consts::TAU;

use crate::style::{
    clock_outline, inner_face_color, pm_off_color, CENTER_DOT, DEFAULT_CIRCLE_STROKE,
    DEFAULT_HOUR_HAND_LENGTH, DEFAULT_HOUR_HAND_STROKE, DEFAULT_HOUR_NUMBER_RADIUS,
    DEFAULT_MINUTE_HAND_LENGTH, DEFAULT_MINUTE_HAND_STROKE, DEFAULT_PM_DOT_RADIUS,
    DEFAULT_SECOND_HAND_LENGTH, DEFAULT_SECOND_HAND_STROKE, HOUR_COLOR, MINUTE_COLOR, PM_ON_COLOR,
    SECOND_COLOR,
};

fn draw_hand(
    painter: &egui::Painter,
    center: egui::Pos2,
    turns: f32,
    length: f32,
    stroke: egui::Stroke,
) {
    let angle = turns * TAU;
    let tip = egui::pos2(
        center.x + length * angle.sin(),
        center.y - length * angle.cos(),
    );
    painter.line_segment([center, tip], stroke);
}

pub struct ClockPaintParams<'a> {
    pub center: egui::Pos2,
    pub now: DateTime<Local>,
    pub pm_marker_label: &'a str,
    pub radius: f32,
    pub smooth: bool,
    pub reduce_font_scaling: bool,
    pub inner_face_alpha: u8,
    pub preview_max_radius: Option<f32>,
}

fn hour_number_font_size(radius: f32, reduce_font_scaling: bool) -> f32 {
    if !reduce_font_scaling {
        let scale = radius / crate::style::DEFAULT_CIRCLE_RADIUS;
        return 24.0 * scale;
    }

    // Keep numerals around 12pt for typical clock sizes (about 400-600 px canvas)
    // while changing more gently outside that band.
    let canvas = radius * 2.0 + 10.0;
    let normalized = (canvas / 500.0).clamp(0.25, 4.0);
    (40.0 * normalized.powf(0.35)).clamp(8.0, 20.0)
}

pub fn paint_clock(painter: &egui::Painter, params: &ClockPaintParams<'_>) {
    let scale = params.radius / crate::style::DEFAULT_CIRCLE_RADIUS;
    let hour_font_size = hour_number_font_size(params.radius, params.reduce_font_scaling);

    let second = if params.smooth {
        params.now.second() as f32 + params.now.nanosecond() as f32 / 1_000_000_000.0
    } else {
        params.now.second() as f32
    };
    let minute = params.now.minute() as f32 + second / 60.0;
    let hour = (params.now.hour() % 12) as f32 + minute / 60.0;
    let is_pm = params.now.hour() >= 12;

    painter.circle_stroke(
        params.center,
        params.radius,
        egui::Stroke::new(DEFAULT_CIRCLE_STROKE * scale, clock_outline()),
    );

    // Ghost circle: preview of the maximum canvas size while the slider is active.
    if let Some(max_r) = params.preview_max_radius {
        if max_r > params.radius {
            painter.circle_stroke(
                params.center,
                max_r,
                egui::Stroke::new(1.5, egui::Color32::from_rgba_unmultiplied(80, 200, 120, 60)),
            );
        }
    }

    let inner_radius = (params.radius - DEFAULT_CIRCLE_STROKE * scale - 1.0).max(1.0);
    painter.circle_filled(
        params.center,
        inner_radius,
        inner_face_color(params.inner_face_alpha),
    );

    let hour_number_radius = DEFAULT_HOUR_NUMBER_RADIUS * scale;
    for number in 1..=12 {
        let turns = number as f32 / 12.0;
        let angle = turns * TAU;
        let pos = egui::pos2(
            params.center.x + hour_number_radius * angle.sin(),
            params.center.y - hour_number_radius * angle.cos(),
        );
        painter.text(
            pos,
            egui::Align2::CENTER_CENTER,
            number.to_string(),
            egui::FontId::proportional(hour_font_size),
            egui::Color32::WHITE,
        );
    }

    draw_hand(
        painter,
        params.center,
        hour / 12.0,
        DEFAULT_HOUR_HAND_LENGTH * scale,
        egui::Stroke::new(DEFAULT_HOUR_HAND_STROKE * scale, HOUR_COLOR),
    );
    draw_hand(
        painter,
        params.center,
        minute / 60.0,
        DEFAULT_MINUTE_HAND_LENGTH * scale,
        egui::Stroke::new(DEFAULT_MINUTE_HAND_STROKE * scale, MINUTE_COLOR),
    );
    draw_hand(
        painter,
        params.center,
        second / 60.0,
        DEFAULT_SECOND_HAND_LENGTH * scale,
        egui::Stroke::new(DEFAULT_SECOND_HAND_STROKE * scale, SECOND_COLOR),
    );

    painter.circle_filled(params.center, 4.0 * scale, CENTER_DOT);

    let pm_turns = 4.5 / 12.0;
    let pm_angle = pm_turns * TAU;
    let pm_radius = DEFAULT_HOUR_NUMBER_RADIUS * scale * 0.5;
    let pm_anchor = egui::pos2(
        params.center.x + pm_radius * pm_angle.sin(),
        params.center.y - pm_radius * pm_angle.cos(),
    );
    let pm_label_pos = pm_anchor;
    let pm_dot_center = egui::pos2(pm_anchor.x + 28.0 * scale, pm_anchor.y);
    let pm_dot_color = if is_pm { PM_ON_COLOR } else { pm_off_color() };
    painter.text(
        pm_label_pos,
        egui::Align2::LEFT_CENTER,
        params.pm_marker_label,
        egui::FontId::proportional(18.0 * scale),
        egui::Color32::WHITE,
    );
    painter.circle_filled(pm_dot_center, DEFAULT_PM_DOT_RADIUS * scale, pm_dot_color);
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Timelike};

    /// Helper to create a DateTime for testing at a specific time
    fn test_time(hour: u32, minute: u32, second: u32) -> DateTime<Local> {
        let naive =
            NaiveDateTime::parse_from_str("2024-01-01 00:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
        let naive = naive
            .with_hour(hour)
            .and_then(|dt| dt.with_minute(minute))
            .and_then(|dt| dt.with_second(second))
            .unwrap();
        Local.from_local_datetime(&naive).unwrap()
    }

    #[test]
    fn test_hour_hand_at_12_oclock() {
        // At 12:00, hour hand should point to 12 (0.0 turns)
        let now = test_time(12, 0, 0);
        let hour = (now.hour() % 12) as f32;
        let hour_turns = hour / 12.0;
        assert_eq!(hour_turns, 0.0);
    }

    #[test]
    fn test_hour_hand_at_3_oclock() {
        // At 3:00, hour hand should point to 3 (0.25 turns)
        let now = test_time(3, 0, 0);
        let hour = (now.hour() % 12) as f32;
        let hour_turns = hour / 12.0;
        assert_eq!(hour_turns, 0.25);
    }

    #[test]
    fn test_hour_hand_at_6_oclock() {
        // At 6:00, hour hand should point to 6 (0.5 turns)
        let now = test_time(6, 0, 0);
        let hour = (now.hour() % 12) as f32;
        let hour_turns = hour / 12.0;
        assert_eq!(hour_turns, 0.5);
    }

    #[test]
    fn test_hour_hand_at_9_oclock() {
        // At 9:00, hour hand should point to 9 (0.75 turns)
        let now = test_time(9, 0, 0);
        let hour = (now.hour() % 12) as f32;
        let hour_turns = hour / 12.0;
        assert_eq!(hour_turns, 0.75);
    }

    #[test]
    fn test_hour_hand_moves_with_minutes() {
        // At 3:30, hour hand should be halfway between 3 and 4
        let now = test_time(3, 30, 0);
        let second = now.second() as f32;
        let minute = now.minute() as f32 + second / 60.0;
        let hour = (now.hour() % 12) as f32 + minute / 60.0;
        let hour_turns = hour / 12.0;
        assert!((hour_turns - 0.2875).abs() < 0.01); // Between 0.25 and 0.3
    }

    #[test]
    fn test_minute_hand_at_12() {
        // At x:00, minute hand should point to 12 (0.0 turns)
        let now = test_time(3, 0, 0);
        let second = now.second() as f32;
        let minute = now.minute() as f32 + second / 60.0;
        let minute_turns = minute / 60.0;
        assert_eq!(minute_turns, 0.0);
    }

    #[test]
    fn test_minute_hand_at_3() {
        // At x:15, minute hand should point to 3 (0.25 turns)
        let now = test_time(3, 15, 0);
        let second = now.second() as f32;
        let minute = now.minute() as f32 + second / 60.0;
        let minute_turns = minute / 60.0;
        assert_eq!(minute_turns, 0.25);
    }

    #[test]
    fn test_minute_hand_at_6() {
        // At x:30, minute hand should point to 6 (0.5 turns)
        let now = test_time(3, 30, 0);
        let second = now.second() as f32;
        let minute = now.minute() as f32 + second / 60.0;
        let minute_turns = minute / 60.0;
        assert_eq!(minute_turns, 0.5);
    }

    #[test]
    fn test_second_hand_at_0() {
        // At x:xx:00, second hand should point to 12 (0.0 turns)
        let now = test_time(3, 15, 0);
        let second = now.second() as f32;
        let second_turns = second / 60.0;
        assert_eq!(second_turns, 0.0);
    }

    #[test]
    fn test_second_hand_at_15() {
        // At x:xx:15, second hand should point to 3 (0.25 turns)
        let now = test_time(3, 15, 15);
        let second = now.second() as f32;
        let second_turns = second / 60.0;
        assert_eq!(second_turns, 0.25);
    }

    #[test]
    fn test_second_hand_at_30() {
        // At x:xx:30, second hand should point to 6 (0.5 turns)
        let now = test_time(3, 15, 30);
        let second = now.second() as f32;
        let second_turns = second / 60.0;
        assert_eq!(second_turns, 0.5);
    }

    #[test]
    fn test_second_hand_at_45() {
        // At x:xx:45, second hand should point to 9 (0.75 turns)
        let now = test_time(3, 15, 45);
        let second = now.second() as f32;
        let second_turns = second / 60.0;
        assert_eq!(second_turns, 0.75);
    }

    #[test]
    fn test_discrete_second_hand() {
        // With smooth=false, second hand should be integer seconds only
        let now = test_time(3, 15, 30);
        let second = now.second() as f32;
        assert_eq!(second, 30.0);
    }

    #[test]
    fn test_smooth_second_hand() {
        // With smooth=true, second hand should include nanoseconds
        let now = test_time(3, 15, 30);
        let nanos = now.nanosecond() as f32;
        let second_smooth = now.second() as f32 + nanos / 1_000_000_000.0;
        assert!((30.0..31.0).contains(&second_smooth));
    }

    #[test]
    fn test_pm_indicator_morning() {
        // 11:59 AM should not be PM (hour < 12)
        let now = test_time(11, 59, 59);
        let is_pm = now.hour() >= 12;
        assert!(!is_pm);
    }

    #[test]
    fn test_pm_indicator_noon() {
        // 12:00 PM should be PM (hour >= 12)
        let now = test_time(12, 0, 0);
        let is_pm = now.hour() >= 12;
        assert!(is_pm);
    }

    #[test]
    fn test_pm_indicator_afternoon() {
        // 3:00 PM should be PM
        let now = test_time(15, 0, 0);
        let is_pm = now.hour() >= 12;
        assert!(is_pm);
    }

    #[test]
    fn test_pm_indicator_midnight() {
        // 12:01 AM should not be PM (hour < 12)
        let now = test_time(0, 1, 0);
        let is_pm = now.hour() >= 12;
        assert!(!is_pm);
    }

    #[test]
    fn test_hour_wraps_to_12_hour_format() {
        // 13:00 (1 PM) should be treated as hour 1
        let now = test_time(13, 0, 0);
        let hour = (now.hour() % 12) as f32;
        assert_eq!(hour, 1.0);

        // 23:00 (11 PM) should be treated as hour 11
        let now = test_time(23, 0, 0);
        let hour = (now.hour() % 12) as f32;
        assert_eq!(hour, 11.0);
    }

    #[test]
    fn test_minute_hand_moves_with_seconds() {
        // At x:15:30, minute hand should be halfway through the minute
        let now = test_time(3, 15, 30);
        let second = now.second() as f32;
        let minute = now.minute() as f32 + second / 60.0;
        let minute_turns = minute / 60.0;
        let expected = (15.5) / 60.0; // 0.25833...
        assert!((minute_turns - expected).abs() < 0.001);
    }
}
