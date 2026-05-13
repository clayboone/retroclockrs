use chrono::{Local, Timelike};
use eframe::egui;
use std::time::{Duration, Instant};

use crate::config::WindowState;
use crate::modes::Mode;
use crate::platform;
use crate::style::{canvas_size_for_radius, clock_outline, DEFAULT_CIRCLE_RADIUS, FRAME_BG};
use crate::widgets::analog_clock;
use crate::widgets::config_overlay;
use crate::widgets::debug_overlay;

const REPAINT_INTERVAL: Duration = Duration::from_millis(100);
const STATE_SAVE_INTERVAL: Duration = Duration::from_secs(5);
/// Pointer must move more than this many logical pixels before a right-click is
/// treated as a resize drag rather than a tap to enter Config mode.
const RESIZE_DRAG_THRESHOLD: f32 = 5.0;
const WINDOW_EDGE_MARGIN: f32 = 5.0;
const SIDECAR_GAP_MIN: f32 = 16.0;
const SIDECAR_GAP_MAX: f32 = 56.0;
/// Duration of the Side Car slide-out / slide-in animation in seconds.
const SIDECAR_ANIM_SECS: f32 = 0.28;

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

pub fn run() -> eframe::Result<()> {
    let window_state = WindowState::load_or_default();

    let initial_pos = if window_state.value.restore_position_enabled() {
        window_state.value.valid_position()
    } else {
        None
    };

    let radius = window_state.value.radius;
    let canvas = canvas_size_for_radius(radius);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RetroClock RS")
        .with_inner_size([canvas, canvas])
        .with_min_inner_size([
            canvas_size_for_radius(DEFAULT_CIRCLE_RADIUS * 0.2),
            canvas_size_for_radius(DEFAULT_CIRCLE_RADIUS * 0.2),
        ])
        .with_decorations(false)
        .with_resizable(false)
        .with_taskbar(false)
        .with_window_level(egui::WindowLevel::AlwaysOnTop)
        .with_transparent(true);

    if let Some([x, y]) = initial_pos {
        viewport = viewport.with_position(egui::pos2(x, y));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RetroClock RS",
        options,
        Box::new(move |_cc| Ok(Box::new(RetroClockApp::new(window_state)))),
    )
}

#[derive(Clone, Copy)]
struct LayoutMetrics {
    window_size: egui::Vec2,
    primary_center: egui::Pos2,
    sidecar_center: Option<egui::Pos2>,
}

fn sidecar_gap(radius: f32) -> f32 {
    (radius * 0.24).clamp(SIDECAR_GAP_MIN, SIDECAR_GAP_MAX)
}

fn layout_metrics(mode: Mode, radius: f32) -> LayoutMetrics {
    let diameter = radius * 2.0;
    let primary_center = egui::pos2(WINDOW_EDGE_MARGIN + radius, WINDOW_EDGE_MARGIN + radius);

    if mode == Mode::Config {
        let gap = sidecar_gap(radius);
        let sidecar_center = egui::pos2(primary_center.x + diameter + gap, primary_center.y);
        let width = WINDOW_EDGE_MARGIN + diameter + gap + diameter + WINDOW_EDGE_MARGIN;
        let height = diameter + WINDOW_EDGE_MARGIN * 2.0;
        LayoutMetrics {
            window_size: egui::vec2(width, height),
            primary_center,
            sidecar_center: Some(sidecar_center),
        }
    } else {
        let canvas = canvas_size_for_radius(radius);
        LayoutMetrics {
            window_size: egui::vec2(canvas, canvas),
            primary_center: egui::pos2(canvas / 2.0, canvas / 2.0),
            sidecar_center: None,
        }
    }
}

struct RetroClockApp {
    mode: Mode,
    window_state: WindowState,
    next_state_save: Instant,
    /// Screen-space pointer position at the moment RMB was pressed.
    rclick_press_screen: Option<egui::Pos2>,
    /// Screen-space top-left of the primary clock bounding square at RMB press.
    rclick_primary_screen_top_left: egui::Pos2,
    /// Primary clock diameter at RMB press; used to avoid initial resize jump.
    rclick_press_diameter: f32,
    /// True once the pointer has moved far enough to be treated as a resize drag.
    rclick_is_resize: bool,
    /// When Config mode was entered (used for auto-timeout).
    config_mode_entered: Option<Instant>,
    /// Visual progress of the Side Car slide animation: 0 = hidden behind clock, 1 = fully out.
    sidecar_anim_t: f32,
    /// True while the Side Car is animating closed (mode stays Config until t reaches 0).
    sidecar_closing: bool,
    /// Max-radius preview value from the previous frame's config overlay interaction.
    preview_max_radius: Option<f32>,
    #[cfg(windows)]
    overlay_hooks_installed: bool,
    #[cfg(windows)]
    tray_visible: bool,
    #[cfg(windows)]
    quitting_from_tray: bool,
}

impl RetroClockApp {
    fn new(window_state: WindowState) -> Self {
        Self {
            mode: Mode::default(),
            window_state,
            next_state_save: Instant::now() + STATE_SAVE_INTERVAL,
            rclick_press_screen: None,
            rclick_primary_screen_top_left: egui::Pos2::ZERO,
            rclick_press_diameter: DEFAULT_CIRCLE_RADIUS * 2.0,
            rclick_is_resize: false,
            config_mode_entered: None,
            sidecar_anim_t: 0.0,
            sidecar_closing: false,
            preview_max_radius: None,
            #[cfg(windows)]
            overlay_hooks_installed: false,
            #[cfg(windows)]
            tray_visible: true,
            #[cfg(windows)]
            quitting_from_tray: false,
        }
    }

    fn enter_config_mode(&mut self, ctx: &egui::Context, radius: f32) {
        if self.mode == Mode::Config {
            self.sidecar_closing = false;
            self.config_mode_entered = Some(Instant::now());
            return;
        }

        let old_layout = layout_metrics(Mode::Clock, radius);
        let new_layout = layout_metrics(Mode::Config, radius);
        if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
            let primary_screen = outer.min + old_layout.primary_center.to_vec2();
            let new_pos = primary_screen - new_layout.primary_center.to_vec2();
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(new_layout.window_size));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(new_pos));
            self.window_state.value.window_x = Some(new_pos.x);
            self.window_state.value.window_y = Some(new_pos.y);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(new_layout.window_size));
        }
        self.sidecar_closing = false;
        self.mode = Mode::Config;
        self.config_mode_entered = Some(Instant::now());
    }
}

impl eframe::App for RetroClockApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Color32::TRANSPARENT.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.window_state.save_if_dirty();
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let radius = self.window_state.value.radius;

        // Inform the Windows NCHITTEST subclass of the current radius so that
        // click-through detection stays accurate as the clock resizes.
        platform::update_radius(radius);

        // ── Window position tracking ──────────────────────────────────────
        if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
            self.window_state.set_position(outer.left(), outer.top());
        }
        if Instant::now() >= self.next_state_save {
            self.window_state.save_if_dirty();
            self.next_state_save = Instant::now() + STATE_SAVE_INTERVAL;
        }

        // ── Repaint scheduling ────────────────────────────────────────────
        let now_for_repaint = Local::now();
        let second_repaint = if self.window_state.value.smooth_second_hand {
            Duration::from_millis(16)
        } else {
            let nanos_until_next_second =
                1_000_000_000_u32.saturating_sub(now_for_repaint.nanosecond());
            Duration::from_nanos(u64::from(nanos_until_next_second.max(1)))
        };
        ctx.request_repaint_after(second_repaint.min(REPAINT_INTERVAL));

        // ── Quit ─────────────────────────────────────────────────────────
        if ctx.input(|i| i.key_pressed(egui::Key::Q)) {
            self.window_state.save();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // ── Window close button: hide to tray unless quit was explicitly requested ──
        #[cfg(windows)]
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting_from_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            self.tray_visible = false;
        }

        // ── Platform hooks ────────────────────────────────────────────────
        #[cfg(windows)]
        platform::install_overlay_hooks(frame, &mut self.overlay_hooks_installed);

        #[cfg(windows)]
        platform::install_tray();

        #[cfg(windows)]
        for cmd in platform::take_tray_commands() {
            match cmd {
                platform::TrayCommand::ToggleVisibility => {
                    self.tray_visible = !self.tray_visible;
                    if self.tray_visible {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                }
                platform::TrayCommand::OpenConfig => {
                    self.tray_visible = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.enter_config_mode(ctx, radius);
                }
                platform::TrayCommand::Quit => {
                    self.quitting_from_tray = true;
                    self.window_state.save();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
        }

        #[cfg(windows)]
        if self.window_state.value.always_on_top_reclaim {
            platform::reassert_topmost(frame);
        }

        // ── Derive min/max radius from config ─────────────────────────────
        let min_r = self.window_state.value.min_radius();
        let max_r = self.window_state.value.max_radius();
        let current_layout = layout_metrics(self.mode, radius);

        // ── Side Car slide animation drive ────────────────────────────────
        // Advance or retreat sidecar_anim_t toward its target using frame dt.
        {
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            let speed = 1.0 / SIDECAR_ANIM_SECS;
            let target = if self.mode == Mode::Config && !self.sidecar_closing {
                1.0_f32
            } else {
                0.0_f32
            };
            if self.sidecar_anim_t < target {
                self.sidecar_anim_t = (self.sidecar_anim_t + dt * speed).min(1.0);
                ctx.request_repaint();
            } else if self.sidecar_anim_t > target {
                self.sidecar_anim_t = (self.sidecar_anim_t - dt * speed).max(0.0);
                ctx.request_repaint();
            }
        }

        // When the close animation finishes, collapse the window and switch mode.
        if self.sidecar_closing && self.sidecar_anim_t <= 0.0 {
            self.sidecar_closing = false;
            self.mode = Mode::Clock;
            self.config_mode_entered = None;
            let closed_layout = layout_metrics(Mode::Config, radius);
            let clock_layout = layout_metrics(Mode::Clock, radius);
            if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
                let primary_screen = outer.min + closed_layout.primary_center.to_vec2();
                let new_pos = primary_screen - clock_layout.primary_center.to_vec2();
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(clock_layout.window_size));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(new_pos));
                self.window_state.value.window_x = Some(new_pos.x);
                self.window_state.value.window_y = Some(new_pos.y);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(clock_layout.window_size));
            }
            self.window_state.save();
        }

        // ── Current absolute cursor position (Windows: via GetCursorPos) ──
        let cursor_screen: Option<egui::Pos2> = platform::get_cursor_screen_pos();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(FRAME_BG))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let primary_center = current_layout.primary_center;
                let sidecar_center = current_layout.sidecar_center;

                // ── Pointer-in-circle test ────────────────────────────────
                let pointer_in_circle = ctx.input(|i| {
                    i.pointer.hover_pos().is_some_and(|p| {
                        let in_primary = {
                            let dx = p.x - primary_center.x;
                            let dy = p.y - primary_center.y;
                            dx * dx + dy * dy <= radius * radius
                        };
                        let in_sidecar = sidecar_center.is_some_and(|sc| {
                            let dx = p.x - sc.x;
                            let dy = p.y - sc.y;
                            dx * dx + dy * dy <= radius * radius
                        });
                        in_primary || in_sidecar
                    })
                });

                // ── Raw RMB state ─────────────────────────────────────────
                let rbutton_pressed =
                    ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
                let rbutton_down_egui =
                    ctx.input(|i| i.pointer.button_down(egui::PointerButton::Secondary));
                let rbutton_released_egui =
                    ctx.input(|i| i.pointer.button_released(egui::PointerButton::Secondary));
                let rbutton_down = if cfg!(windows) {
                    platform::is_secondary_button_down()
                } else {
                    rbutton_down_egui
                };
                let rbutton_released =
                    rbutton_released_egui || (self.rclick_press_screen.is_some() && !rbutton_down);

                // Right-click press starts potential radial resize in both modes.
                if pointer_in_circle && rbutton_pressed {
                    if let Some(screen_pos) = cursor_screen {
                        // Compute primary clock center in screen space from outer_rect.
                        let screen_center = ctx
                            .input(|i| i.viewport().outer_rect)
                            .map(|r| r.min + primary_center.to_vec2())
                            .unwrap_or(screen_pos); // fallback: use cursor
                        let screen_top_left = screen_center - egui::vec2(radius, radius);
                        self.rclick_press_screen = Some(screen_pos);
                        self.rclick_primary_screen_top_left = screen_top_left;
                        self.rclick_press_diameter = radius * 2.0;
                        self.rclick_is_resize = false;
                    }
                }

                // While RMB is held, resize from the primary clock's top-left anchor.
                if rbutton_down {
                    if let (Some(press_pos), Some(cur_screen)) =
                        (self.rclick_press_screen, cursor_screen)
                    {
                        if cur_screen.distance(press_pos) > RESIZE_DRAG_THRESHOLD {
                            self.rclick_is_resize = true;
                        }

                        if self.rclick_is_resize {
                            // Cursor is read in physical pixels on Windows; convert to logical
                            // points so high-DPI displays don't feel overly sensitive.
                            let logical_scale = ctx.pixels_per_point().max(1.0);
                            let delta = (cur_screen - press_pos) / logical_scale;
                            let delta_diameter = delta.x.max(delta.y);
                            let new_diameter =
                                (self.rclick_press_diameter + delta_diameter).max(2.0);
                            let new_radius = (new_diameter * 0.5).clamp(min_r, max_r);
                            let new_layout = layout_metrics(self.mode, new_radius);
                            // Keep the clock's top-left anchor fixed while resizing.
                            let new_primary_center = self.rclick_primary_screen_top_left
                                + egui::vec2(new_radius, new_radius);
                            let new_pos = new_primary_center - new_layout.primary_center.to_vec2();

                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                                new_layout.window_size,
                            ));
                            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(new_pos));

                            // Update state (saved on release or periodic flush).
                            self.window_state.value.radius = new_radius;
                            self.window_state.value.window_x = Some(new_pos.x);
                            self.window_state.value.window_y = Some(new_pos.y);
                        }
                    }
                }

                match self.mode {
                    // ══════════════════════════════════════════════════════
                    // CLOCK mode
                    // ══════════════════════════════════════════════════════
                    Mode::Clock => {
                        // Left-click drag: move the window
                        let pointer_in_primary = ctx.input(|i| {
                            i.pointer.hover_pos().is_some_and(|p| {
                                let dx = p.x - primary_center.x;
                                let dy = p.y - primary_center.y;
                                dx * dx + dy * dy <= radius * radius
                            })
                        });

                        if pointer_in_primary {
                            let response =
                                ui.interact(rect, ui.id().with("drag-area"), egui::Sense::drag());
                            if response.dragged_by(egui::PointerButton::Primary) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                        }
                    }

                    // ══════════════════════════════════════════════════════
                    // CONFIG mode  (no window drag, overlay on top)
                    // ══════════════════════════════════════════════════════
                    Mode::Config => {}
                } // end match self.mode

                // Handle RMB release for both modes: finish resize, or tap-to-enter Config.
                if rbutton_released && self.rclick_press_screen.is_some() {
                    if self.rclick_is_resize {
                        // Flush the new radius to disk immediately.
                        self.window_state.save();
                    } else if self.mode == Mode::Clock {
                        // Clean tap in Clock mode → enter Config mode.
                        self.enter_config_mode(ctx, radius);
                    }

                    self.rclick_press_screen = None;
                    self.rclick_is_resize = false;
                }

                // ── Config mode: focus-loss + timeout auto-exit ───────────
                if self.mode == Mode::Config {
                    let timeout_secs = self.window_state.value.config_mode_timeout_secs as f32;
                    let elapsed = self
                        .config_mode_entered
                        .map(|t| t.elapsed().as_secs_f32())
                        .unwrap_or(0.0);

                    // Auto-exit on timeout.
                    if elapsed >= timeout_secs && !self.sidecar_closing {
                        self.sidecar_closing = true;
                    }

                    // Auto-exit when window loses focus (user clicked another window).
                    let focused = ctx.input(|i| i.viewport().focused);
                    if focused == Some(false) && !self.sidecar_closing {
                        self.sidecar_closing = true;
                    }
                }

                // ── Paint clock (both modes) ──────────────────────────────
                let painter = ui.painter_at(rect);
                let now = Local::now();
                let smooth = self.window_state.value.smooth_second_hand;
                let preview_max_r = self.preview_max_radius;

                analog_clock::paint_clock(
                    &painter,
                    &analog_clock::ClockPaintParams {
                        center: primary_center,
                        now,
                        pm_marker_label: &self.window_state.value.pm_marker_label,
                        radius,
                        smooth,
                        reduce_font_scaling: self.window_state.value.reduce_font_scaling,
                        inner_face_alpha: self.window_state.value.inner_face_alpha,
                        preview_max_radius: preview_max_r,
                    },
                );

                // Draw the Side Car circle sliding out from behind the main clock.
                // Clip to the region right of the main clock edge so it literally
                // emerges from behind it as the animation progresses.
                if let Some(target_sc) = sidecar_center {
                    let eased = ease_out_cubic(self.sidecar_anim_t);
                    let visual_sc = egui::pos2(
                        primary_center.x + (target_sc.x - primary_center.x) * eased,
                        primary_center.y,
                    );
                    let clip = egui::Rect::from_min_max(
                        egui::pos2(primary_center.x + radius, rect.min.y),
                        rect.max,
                    );
                    painter.with_clip_rect(clip).circle_stroke(
                        visual_sc,
                        radius,
                        egui::Stroke::new(3.0, clock_outline()),
                    );
                }

                // ── Config overlay (shown only once Side Car is fully extended) ──
                if self.mode == Mode::Config && !self.sidecar_closing && self.sidecar_anim_t >= 1.0
                {
                    let timeout_secs = self.window_state.value.config_mode_timeout_secs as f32;
                    let elapsed = self
                        .config_mode_entered
                        .map(|t| t.elapsed().as_secs_f32())
                        .unwrap_or(0.0);
                    let time_remaining = (timeout_secs - elapsed).max(0.0);

                    let (exit, keep_alive, new_preview) = config_overlay::show(
                        ui,
                        sidecar_center.unwrap_or(primary_center),
                        radius,
                        &mut self.window_state.value,
                        time_remaining,
                    );
                    self.preview_max_radius = new_preview;
                    if keep_alive {
                        self.config_mode_entered = Some(Instant::now());
                    }
                    if exit && !self.sidecar_closing {
                        // Persist any toggle changes immediately, then start close animation.
                        self.window_state.save();
                        self.sidecar_closing = true;
                        self.preview_max_radius = None;
                    }
                } else {
                    self.preview_max_radius = None;
                }

                // ── Debug overlay ─────────────────────────────────────────
                if self.window_state.value.debug_text {
                    #[cfg(windows)]
                    let subclass_status = if self.overlay_hooks_installed {
                        "ok"
                    } else {
                        "pending"
                    };
                    #[cfg(not(windows))]
                    let subclass_status = "n/a";

                    debug_overlay::paint_debug(
                        &painter,
                        rect,
                        primary_center,
                        ctx,
                        now,
                        &self.window_state.value,
                        radius,
                        subclass_status,
                    );
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::Mode;

    #[test]
    fn test_ease_out_cubic_at_zero() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
    }

    #[test]
    fn test_ease_out_cubic_at_one() {
        assert_eq!(ease_out_cubic(1.0), 1.0);
    }

    #[test]
    fn test_ease_out_cubic_midpoint() {
        // At t=0.5, should be > 0.5 (easing out makes it faster at the end)
        let val = ease_out_cubic(0.5);
        assert!(val > 0.5);
        assert!(val < 1.0);
    }

    #[test]
    fn test_ease_out_cubic_monotonic() {
        // Should be monotonically increasing
        let t1 = 0.25;
        let t2 = 0.75;
        assert!(ease_out_cubic(t1) < ease_out_cubic(t2));
    }

    #[test]
    fn test_sidecar_gap_small_radius() {
        // For very small radius, gap should be clamped to SIDECAR_GAP_MIN (16.0)
        let gap = sidecar_gap(10.0);
        assert_eq!(gap, 16.0);
    }

    #[test]
    fn test_sidecar_gap_large_radius() {
        // For very large radius, gap should be clamped to SIDECAR_GAP_MAX (56.0)
        let gap = sidecar_gap(500.0);
        assert_eq!(gap, 56.0);
    }

    #[test]
    fn test_sidecar_gap_normal_radius() {
        // For a normal radius, gap should scale as radius * 0.24
        let radius = 100.0;
        let gap = sidecar_gap(radius);
        let expected = (radius * 0.24).clamp(SIDECAR_GAP_MIN, SIDECAR_GAP_MAX);
        assert_eq!(gap, expected);
    }

    #[test]
    fn test_sidecar_gap_monotonic_increase() {
        // Gap should increase with radius (within bounds)
        let gap1 = sidecar_gap(50.0);
        let gap2 = sidecar_gap(100.0);
        let gap3 = sidecar_gap(150.0);
        assert!(gap1 <= gap2);
        assert!(gap2 <= gap3);
    }

    #[test]
    fn test_layout_metrics_normal_mode() {
        let metrics = layout_metrics(Mode::Clock, 100.0);
        // In normal mode, there should be no sidecar
        assert_eq!(metrics.sidecar_center, None);
        // Primary center should be offset from top-left by WINDOW_EDGE_MARGIN + radius
        assert_eq!(metrics.primary_center.x, WINDOW_EDGE_MARGIN + 100.0);
        assert_eq!(metrics.primary_center.y, WINDOW_EDGE_MARGIN + 100.0);
    }

    #[test]
    fn test_layout_metrics_config_mode() {
        let metrics = layout_metrics(Mode::Config, 100.0);
        // In config mode, there should be a sidecar
        assert_ne!(metrics.sidecar_center, None);
        let sidecar = metrics.sidecar_center.unwrap();
        // Sidecar should be to the right of primary
        assert!(sidecar.x > metrics.primary_center.x);
        // Sidecar should be at same Y as primary
        assert_eq!(sidecar.y, metrics.primary_center.y);
    }

    #[test]
    fn test_layout_metrics_window_size_normal() {
        let radius = 100.0;
        let canvas = canvas_size_for_radius(radius);
        let metrics = layout_metrics(Mode::Clock, radius);
        // In normal mode, window size should equal canvas size
        assert_eq!(metrics.window_size.x, canvas);
        assert_eq!(metrics.window_size.y, canvas);
    }

    #[test]
    fn test_layout_metrics_window_size_config() {
        let radius = 100.0;
        let diameter = radius * 2.0;
        let gap = sidecar_gap(radius);
        let metrics = layout_metrics(Mode::Config, radius);
        // In config mode, window width should be: margin + diameter + gap + diameter + margin
        let expected_width = WINDOW_EDGE_MARGIN + diameter + gap + diameter + WINDOW_EDGE_MARGIN;
        let expected_height = diameter + WINDOW_EDGE_MARGIN * 2.0;
        assert_eq!(metrics.window_size.x, expected_width);
        assert_eq!(metrics.window_size.y, expected_height);
    }

    #[test]
    fn test_layout_metrics_sidecar_positioned_correctly() {
        let radius = 100.0;
        let diameter = radius * 2.0;
        let gap = sidecar_gap(radius);
        let metrics = layout_metrics(Mode::Config, radius);

        let primary = metrics.primary_center;
        let sidecar = metrics.sidecar_center.unwrap();

        // Sidecar X should be: primary_center.x + diameter + gap
        let expected_sidecar_x = primary.x + diameter + gap;
        assert_eq!(sidecar.x, expected_sidecar_x);
    }

    #[test]
    fn test_layout_metrics_different_radii() {
        // Layout metrics should scale proportionally with radius
        let metrics_small = layout_metrics(Mode::Config, 50.0);
        let metrics_large = layout_metrics(Mode::Config, 100.0);

        // Larger radius should result in larger window size
        assert!(metrics_large.window_size.x > metrics_small.window_size.x);
        assert!(metrics_large.window_size.y > metrics_small.window_size.y);
    }

    #[test]
    fn test_primary_center_always_centered_in_margin() {
        let radius = 100.0;
        let metrics = layout_metrics(Mode::Clock, radius);
        // Primary should be at WINDOW_EDGE_MARGIN + radius (centered in the margin)
        assert_eq!(metrics.primary_center.x, WINDOW_EDGE_MARGIN + radius);
        assert_eq!(metrics.primary_center.y, WINDOW_EDGE_MARGIN + radius);
    }

    #[test]
    fn test_layout_preserves_primary_center_in_config() {
        let metrics = layout_metrics(Mode::Config, 100.0);
        // Primary center should be same in both modes
        let metrics_normal = layout_metrics(Mode::Clock, 100.0);
        assert_eq!(metrics.primary_center.x, metrics_normal.primary_center.x);
        assert_eq!(metrics.primary_center.y, metrics_normal.primary_center.y);
    }
}
