use eframe::egui;

use crate::config::{PomodoroArcStyle, StartupPositionMode, WindowStateFile};

const PM_OPTIONS: &[&str] = &[
    "\u{2600}",
    "\u{1F31E}",
    "\u{1F313}",
    "\u{1F31C}",
    "\u{1F940}",
    "\u{1F551}",
    "PM",
];

/// Show the configuration panel inside the secondary config viewport.
///
/// Returns `(exit, preview_max_radius)`:
/// - `exit`: user clicked the Close button
/// - `preview_max_radius`: radius to draw as a ghost circle on the main clock face this frame
pub fn show(ui: &mut egui::Ui, state: &mut WindowStateFile) -> (bool, Option<f32>) {
    const PADDING: f32 = 12.0;

    let mut exit = false;
    let mut preview_max_radius: Option<f32> = None;
    let available_size = ui.available_size();

    egui::Frame::new()
        .fill(egui::Color32::from_rgba_unmultiplied(10, 22, 12, 240))
        .inner_margin(egui::Margin::same(12_i8))
        .show(ui, |ui| {
            // Consume the full config viewport so there is no one-sided letterbox.
            let content_size = egui::vec2(
                (available_size.x - PADDING * 2.0).max(0.0),
                (available_size.y - PADDING * 2.0).max(0.0),
            );
            ui.set_min_size(content_size);
            ui.set_width(content_size.x);

            // ── Header ───────────────────────────────────────────────────
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("⚙  CONFIG")
                        .color(egui::Color32::from_rgb(0, 230, 90))
                        .size(16.0)
                        .strong(),
                );
            });
            ui.add_space(8.0);

            // ── Smooth Second Hand ───────────────────────────────────────
            toggle_row(
                ui,
                "Smooth Second Hand",
                &mut state.smooth_second_hand,
                28.0,
                "Animates the second hand with a smooth continuous sweep \
                 instead of once-per-second ticks.",
            );
            ui.add_space(4.0);

            // ── Reduce Font Scaling ──────────────────────────────────────
            toggle_row(
                ui,
                "Reduce Font Scaling",
                &mut state.reduce_font_scaling,
                28.0,
                "When enabled, clock numerals use gentler nonlinear scaling so font size
                 changes less aggressively across clock sizes.",
            );
            ui.add_space(4.0);

            // ── Debug Overlay ────────────────────────────────────────────
            toggle_row(
                ui,
                "Debug Overlay",
                &mut state.debug_text,
                28.0,
                "Shows real-time debug information about the clock's internal state.",
            );
            ui.add_space(8.0);

            // ── Face Darkness ────────────────────────────────────────────
            section_label(ui, "Face Darkness");
            let mut alpha_f = state.inner_face_alpha as f32;
            let resp = ui.add(
                egui::Slider::new(&mut alpha_f, 0.0..=255.0)
                    .step_by(15.0)
                    .clamping(egui::SliderClamping::Always)
                    .show_value(true),
            );
            if resp.changed() {
                state.inner_face_alpha = alpha_f.round() as u8;
            }
            resp.on_hover_text(
                "Controls how dark the clock face fill is.\n\
                 0 = fully transparent, 255 = fully opaque black.",
            );
            ui.add_space(8.0);

            // ── PM Marker ────────────────────────────────────────────────
            section_label(ui, "PM Marker");
            ui.add_space(2.0);
            let pm_resp = ui.horizontal_wrapped(|ui| {
                for opt in PM_OPTIONS {
                    let selected = state.pm_marker_label.as_str() == *opt;
                    if radio_button(ui, opt, selected).clicked() {
                        state.pm_marker_label = opt.to_string();
                    }
                }
            });
            pm_resp.response.on_hover_text(
                "The symbol displayed next to the PM indicator dot on the clock face.",
            );
            ui.add_space(8.0);

            // ── Startup Position ─────────────────────────────────────────
            section_label(ui, "Startup Position");
            ui.add_space(2.0);
            let sp_resp = ui.horizontal(|ui| {
                let is_last = state.startup_position_mode == StartupPositionMode::LastClosed;
                if radio_button(ui, "Last Closed", is_last).clicked() {
                    state.startup_position_mode = StartupPositionMode::LastClosed;
                }
                if radio_button(ui, "System Default", !is_last).clicked() {
                    state.startup_position_mode = StartupPositionMode::SystemDefault;
                }
            });
            sp_resp.response.on_hover_text(
                "Where the clock appears when launched.\n\
                 'Last Closed' restores the previous window position.",
            );
            ui.add_space(8.0);

            // ── Max Canvas Size ───────────────────────────────────────────
            section_label(ui, "Max Canvas Size");
            let mut max_size = state.max_canvas_size as f32;
            let max_resp = ui.add(
                egui::Slider::new(&mut max_size, 200.0..=2000.0)
                    .step_by(10.0)
                    .clamping(egui::SliderClamping::Always)
                    .suffix(" px")
                    .show_value(true),
            );
            if max_resp.changed() {
                state.max_canvas_size = max_size as u32;
            }
            if max_resp.hovered() || max_resp.dragged() {
                preview_max_radius = Some((max_size - 10.0) / 2.0);
            }
            max_resp.on_hover_text(
                "The maximum size the clock can be resized to by right-click dragging.\n\
                 The ghost circle on the clock face previews the new boundary.",
            );
            ui.add_space(8.0);

            // ── Pomodoro Scroll Increment ────────────────────────────────
            section_label(ui, "Pomodoro Scroll Increment");
            let mut scroll_inc = state.pom_scroll_increment as f32;
            let inc_resp = ui.add(
                egui::Slider::new(&mut scroll_inc, 1.0..=10.0)
                    .step_by(1.0)
                    .clamping(egui::SliderClamping::Always)
                    .suffix(" min")
                    .show_value(true),
            );
            if inc_resp.changed() {
                state.pom_scroll_increment = scroll_inc as u32;
            }
            inc_resp.on_hover_text("How many minutes each scroll tick adjusts the pomodoro timer.");
            ui.add_space(8.0);

            // ── Pomodoro Clock Arc Style ───────────────────────────────
            section_label(ui, "Pomodoro Clock Arc Style");
            ui.add_space(2.0);
            let pom_style_resp = ui.horizontal(|ui| {
                let line_selected = state.pom_arc_style == PomodoroArcStyle::Line;
                if radio_button(ui, "Line", line_selected).clicked() {
                    state.pom_arc_style = PomodoroArcStyle::Line;
                }
                if radio_button(ui, "Filled", !line_selected).clicked() {
                    state.pom_arc_style = PomodoroArcStyle::Fill;
                }
            });
            pom_style_resp.response.on_hover_text(
                "Choose whether the active pomodoro indicator on the main clock is drawn as a line arc or a translucent filled sector.",
            );
            ui.add_space(8.0);

            // ── Always on Top ────────────────────────────────────────────
            toggle_row(
                ui,
                "Always on Top",
                &mut state.always_on_top_reclaim,
                28.0,
                "Periodically reasserts the clock's always-on-top window ordering \
                 in case other apps push it behind.",
            );
            ui.add_space(PADDING);

            // ── Close button ─────────────────────────────────────────────
            ui.separator();
            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                let close_btn = egui::Button::new(
                    egui::RichText::new("✕  Close")
                        .color(egui::Color32::from_rgb(180, 255, 200))
                        .size(13.0),
                )
                .fill(egui::Color32::from_rgba_unmultiplied(0, 60, 30, 220))
                .stroke(egui::Stroke::new(1.5, egui::Color32::from_rgb(0, 200, 80)))
                .corner_radius(egui::CornerRadius::same(5_u8));
                if ui.add_sized([120.0, 28.0], close_btn).clicked() {
                    exit = true;
                }
            });
        });

    (exit, preview_max_radius)
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .color(egui::Color32::from_rgba_unmultiplied(180, 220, 180, 220))
            .size(12.0),
    );
}

fn toggle_row(ui: &mut egui::Ui, label: &str, value: &mut bool, height: f32, tooltip: &str) {
    let (fill, stroke, text_color) = if *value {
        (
            egui::Color32::from_rgba_unmultiplied(0, 90, 45, 230),
            egui::Stroke::new(1.5, egui::Color32::from_rgb(0, 210, 90)),
            egui::Color32::from_rgb(180, 255, 200),
        )
    } else {
        (
            egui::Color32::from_rgba_unmultiplied(48, 48, 48, 210),
            egui::Stroke::new(
                1.0,
                egui::Color32::from_rgba_unmultiplied(110, 110, 110, 180),
            ),
            egui::Color32::from_rgba_unmultiplied(180, 180, 180, 200),
        )
    };

    let state_str = if *value { "ON" } else { "OFF" };
    let btn_label = format!("{}   [{}]", label, state_str);

    let btn = egui::Button::new(egui::RichText::new(btn_label).color(text_color).size(13.0))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(5_u8));

    let available_width = ui.available_width();
    let resp = ui.add_sized([available_width, height], btn);
    if resp.clicked() {
        *value = !*value;
    }
    resp.on_hover_text(tooltip);
}

fn radio_button(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let (fill, stroke, text_color) = if selected {
        (
            egui::Color32::from_rgba_unmultiplied(0, 90, 45, 230),
            egui::Stroke::new(1.5, egui::Color32::from_rgb(0, 210, 90)),
            egui::Color32::from_rgb(180, 255, 200),
        )
    } else {
        (
            egui::Color32::from_rgba_unmultiplied(48, 48, 48, 210),
            egui::Stroke::new(
                1.0,
                egui::Color32::from_rgba_unmultiplied(110, 110, 110, 180),
            ),
            egui::Color32::from_rgba_unmultiplied(180, 180, 180, 200),
        )
    };

    let btn = egui::Button::new(egui::RichText::new(label).color(text_color).size(13.0))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(4_u8));

    ui.add(btn)
}
