use eframe::egui;

pub const DEFAULT_CANVAS_SIZE: f32 = 400.0;
pub const DEFAULT_CIRCLE_RADIUS: f32 = 195.0;
pub const DEFAULT_CIRCLE_STROKE: f32 = 4.0;
pub const DEFAULT_HOUR_HAND_LENGTH: f32 = 92.0;
pub const DEFAULT_MINUTE_HAND_LENGTH: f32 = 132.0;
pub const DEFAULT_SECOND_HAND_LENGTH: f32 = 146.0;
pub const DEFAULT_HOUR_HAND_STROKE: f32 = 6.0;
pub const DEFAULT_MINUTE_HAND_STROKE: f32 = 4.0;
pub const DEFAULT_SECOND_HAND_STROKE: f32 = 2.0;
pub const DEFAULT_HOUR_NUMBER_RADIUS: f32 = 164.0;
pub const DEFAULT_PM_DOT_RADIUS: f32 = 5.0;

pub const FRAME_BG: egui::Color32 = egui::Color32::TRANSPARENT;
pub const HOUR_COLOR: egui::Color32 = egui::Color32::WHITE;
pub const MINUTE_COLOR: egui::Color32 = egui::Color32::WHITE;
pub const SECOND_COLOR: egui::Color32 = egui::Color32::RED;
pub const CENTER_DOT: egui::Color32 = egui::Color32::WHITE;
pub const PM_ON_COLOR: egui::Color32 = egui::Color32::from_rgb(0, 255, 120);

/// Compute the square canvas (window) size in logical pixels for a given clock radius.
/// Adds a 5 px margin on each side so the circle outline is never clipped.
pub fn canvas_size_for_radius(radius: f32) -> f32 {
    radius * 2.0 + 10.0
}

pub fn clock_outline() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0, 255, 0, 255)
}

pub fn pm_off_color() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0, 255, 120, 70)
}

pub fn inner_face_color(alpha: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(10, 10, 10, alpha)
}

pub fn debug_text_color() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(170, 255, 170, 255)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canvas_size_for_default_radius() {
        let size = canvas_size_for_radius(DEFAULT_CIRCLE_RADIUS);
        // Should be 195 * 2 + 10 = 400
        assert_eq!(size, 400.0);
    }

    #[test]
    fn test_canvas_size_includes_margin() {
        let radius = 100.0;
        let size = canvas_size_for_radius(radius);
        // Size should be exactly radius * 2 + 10 (5px margin on each side)
        assert_eq!(size, 210.0);
    }

    #[test]
    fn test_canvas_size_zero_radius() {
        let size = canvas_size_for_radius(0.0);
        // Even with zero radius, should have 10px total (5 on each side)
        assert_eq!(size, 10.0);
    }

    #[test]
    fn test_canvas_size_small_radius() {
        let size = canvas_size_for_radius(50.0);
        assert_eq!(size, 110.0);
    }

    #[test]
    fn test_canvas_size_large_radius() {
        let size = canvas_size_for_radius(1000.0);
        assert_eq!(size, 2010.0);
    }

    #[test]
    fn test_canvas_size_linear_scaling() {
        // Canvas size should scale linearly with radius
        let size1 = canvas_size_for_radius(50.0);
        let size2 = canvas_size_for_radius(100.0);
        let size3 = canvas_size_for_radius(150.0);

        // Each 50-unit increase in radius should increase size by 100
        assert_eq!(size2 - size1, 100.0);
        assert_eq!(size3 - size2, 100.0);
    }

    #[test]
    fn test_inner_face_color_opaque() {
        let color = inner_face_color(255);
        // At full alpha, should be opaque black with some red/green
        assert_eq!(color.a(), 255);
    }

    #[test]
    fn test_inner_face_color_transparent() {
        let color = inner_face_color(0);
        // At zero alpha, should be fully transparent
        assert_eq!(color.a(), 0);
    }

    #[test]
    fn test_inner_face_color_respects_alpha() {
        let color1 = inner_face_color(100);
        let color2 = inner_face_color(200);
        // Alpha value should directly map to the color's alpha channel
        assert_eq!(color1.a(), 100);
        assert_eq!(color2.a(), 200);
    }

    #[test]
    fn test_clock_outline_color_is_bright_green() {
        let color = clock_outline();
        // Should be bright green: (0, 255, 0, 255)
        assert_eq!(color.r(), 0);
        assert_eq!(color.g(), 255);
        assert_eq!(color.b(), 0);
        assert_eq!(color.a(), 255);
    }

    #[test]
    fn test_pm_on_color_is_bright() {
        let color = PM_ON_COLOR;
        // Should be bright cyan/green
        assert!(color.g() > color.r()); // Green > Red
        assert!(color.g() > color.b()); // Green > Blue
    }

    #[test]
    fn test_pm_off_color_is_dim() {
        let color = pm_off_color();
        // Should be dim cyan/green (alpha is 70, much less than 255)
        assert_eq!(color.a(), 70);
        assert!(color.a() < PM_ON_COLOR.a());
    }

    #[test]
    fn test_debug_text_color_is_bright_green() {
        let color = debug_text_color();
        // Should be bright green with full alpha
        assert!(color.g() > color.r()); // Green is primary
        assert!(color.g() > color.b());
        assert_eq!(color.a(), 255);
    }
}
