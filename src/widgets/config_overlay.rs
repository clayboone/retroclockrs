use eframe::egui;

use crate::config::{StartupPositionMode, WindowStateFile};

const PM_OPTIONS: &[&str] = &[
    "\u{2600}",
    "\u{1F31E}",
    "\u{1F313}",
    "\u{1F31C}",
    "\u{1F940}",
    "\u{1F551}",
    "PM",
];

/// Show the configuration overlay panel centered on the sidecar clock face.
///
/// Returns `(exit, keep_alive, preview_max_radius)`:
/// - `exit`: user requested to leave Config mode
/// - `keep_alive`: interaction occurred that should reset the auto-close timer
/// - `preview_max_radius`: radius to draw as a ghost circle on the main clock face this frame
pub fn show(
    ui: &mut egui::Ui,
    sidecar_center: egui::Pos2,
    sidecar_radius: f32,
    state: &mut WindowStateFile,
    time_remaining_secs: f32,
) -> (bool, bool, Option<f32>) {
    const PANEL_MIN_W: f32 = 150.0;

    let sidecar_inner = (sidecar_radius * 2.0 - 20.0).max(40.0);
    let panel_w = 270.0_f32.min(sidecar_inner).max(PANEL_MIN_W);
    let padding = 10.0;
    let _panel_size = egui::vec2(panel_w, 0.0); // height is auto
    let panel_pos = egui::pos2(sidecar_center.x - panel_w / 2.0, sidecar_center.y - 240.0);

    let mut keep_alive = false;
    let mut preview_max_radius: Option<f32> = None;

    let inner = egui::Area::new(egui::Id::new("config-overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(panel_pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgba_unmultiplied(10, 22, 12, 220))
                .corner_radius(egui::CornerRadius::same(8_u8))
                .stroke(egui::Stroke::new(
                    1.5,
                    egui::Color32::from_rgba_unmultiplied(0, 200, 80, 180),
                ))
                .inner_margin(egui::Margin::same(padding as i8))
                .show(ui, |ui| {
                    let content_w = panel_w - padding * 2.0;
                    ui.set_min_width(content_w);
                    ui.set_max_width(content_w);

                    // ── Header ───────────────────────────────────────────
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("⚙  CONFIG MODE")
                                .color(egui::Color32::from_rgb(0, 230, 90))
                                .size(15.0)
                                .strong(),
                        );
                    });
                    ui.add_space(6.0);

                    // ── Smooth Second Hand ───────────────────────────────
                    toggle_row(
                        ui,
                        "Smooth Second Hand",
                        &mut state.smooth_second_hand,
                        28.0,
                        "Animates the second hand with a smooth continuous sweep \
                         instead of once-per-second ticks.",
                    );
                    ui.add_space(4.0);

                    // ── Reduce Font Scaling ─────────────────────────────
                    toggle_row(
                        ui,
                        "Reduce Font Scaling",
                        &mut state.reduce_font_scaling,
                        28.0,
                        "When enabled, clock numerals use gentler nonlinear scaling so font size
                         changes less aggressively across clock sizes.",
                    );
                    ui.add_space(4.0);

                    // ── Debug Overlay ────────────────────────────────────
                    toggle_row(
                        ui,
                        "Debug Overlay",
                        &mut state.debug_text,
                        28.0,
                        "Shows real-time debug information about the clock's internal state.",
                    );
                    ui.add_space(8.0);

                    // ── Face Darkness ────────────────────────────────────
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
                        keep_alive = true;
                    }
                    resp.on_hover_text(
                        "Controls how dark the clock face fill is.\n\
                         0 = fully transparent, 255 = fully opaque black.",
                    );
                    ui.add_space(8.0);

                    // ── PM Marker ────────────────────────────────────────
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

                    // ── Startup Position ─────────────────────────────────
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

                    // ── Max Canvas Size ──────────────────────────────────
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
                        keep_alive = true;
                    }
                    if max_resp.hovered() || max_resp.dragged() {
                        preview_max_radius = Some((max_size - 10.0) / 2.0);
                    }
                    max_resp.on_hover_text(
                        "The maximum size the clock can be resized to by right-click dragging.\n\
                         The ghost circle on the clock face previews the new boundary.",
                    );
                    ui.add_space(8.0);

                    // ── Config Timeout ───────────────────────────────────
                    section_label(ui, "Config Timeout");
                    let mut timeout = state.config_mode_timeout_secs as f32;
                    let to_resp = ui.add(
                        egui::Slider::new(&mut timeout, 3.0..=60.0)
                            .step_by(1.0)
                            .clamping(egui::SliderClamping::Always)
                            .suffix(" s")
                            .show_value(true),
                    );
                    if to_resp.changed() {
                        state.config_mode_timeout_secs = timeout as u32;
                        keep_alive = true;
                    }
                    to_resp.on_hover_text(
                        "How many seconds before Config Mode automatically closes due to inactivity.",
                    );
                    ui.add_space(8.0);

                    // ── Always on Top ────────────────────────────────────
                    toggle_row(
                        ui,
                        "Always on Top",
                        &mut state.always_on_top_reclaim,
                        28.0,
                        "Periodically reasserts the clock's always-on-top window ordering \
                         in case other apps push it behind.",
                    );
                    ui.add_space(padding);

                    // ── Hint bar ─────────────────────────────────────────
                    ui.separator();
                    ui.add_space(2.0);
                    ui.vertical_centered(|ui| {
                        let hint = format!(
                            "MMB or click outside to close  •  {}s",
                            time_remaining_secs.ceil() as u32,
                        );
                        ui.label(
                            egui::RichText::new(hint)
                                .color(egui::Color32::from_rgba_unmultiplied(140, 180, 140, 200))
                                .size(11.0),
                        );
                    });
                });
        });

    let overlay_rect = inner.response.rect;
    let ctx = ui.ctx();

    // Middle-click anywhere → exit
    if ctx.input(|i| i.pointer.button_released(egui::PointerButton::Middle)) {
        return (true, keep_alive, preview_max_radius);
    }

    // Primary click outside the overlay panel → exit
    if ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) {
        let pos = ctx
            .input(|i| i.pointer.hover_pos())
            .unwrap_or(sidecar_center);
        if !overlay_rect.contains(pos) {
            return (true, keep_alive, preview_max_radius);
        }
    }

    (false, keep_alive, preview_max_radius)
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
