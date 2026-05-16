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
use crate::widgets::pomodoro_sidecar;

const REPAINT_INTERVAL: Duration = Duration::from_millis(100);
const STATE_SAVE_INTERVAL: Duration = Duration::from_secs(5);
/// Pointer must move more than this many logical pixels before a right-click is
/// treated as a resize drag rather than a context menu tap.
const RESIZE_DRAG_THRESHOLD: f32 = 5.0;
const WINDOW_EDGE_MARGIN: f32 = 5.0;
const SIDECAR_GAP_MIN: f32 = 16.0;
const SIDECAR_GAP_MAX: f32 = 56.0;
/// Duration of the Side Car slide-out / slide-in animation in seconds.
const SIDECAR_ANIM_SECS: f32 = 0.28;
/// Fixed size of the config window (width, height).
const CONFIG_WINDOW_SIZE: [f32; 2] = [300.0, 560.0];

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

    if mode == Mode::Sidecar {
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
    /// Visual progress of the Side Car slide animation: 0 = hidden behind clock, 1 = fully out.
    sidecar_anim_t: f32,
    /// True while the Side Car is animating closed (mode stays Sidecar until t reaches 0).
    sidecar_closing: bool,
    /// Max-radius preview value from the config overlay interaction.
    preview_max_radius: Option<f32>,
    /// Whether the config secondary window is open.
    config_open: bool,
    /// True once the config viewport has received OS focus at least once since opening.
    /// Guards against instant-dismiss before the window finishes appearing.
    config_had_focus: bool,
    /// Whether the right-click context menu is visible.
    context_menu_open: bool,
    /// Window-space position where the context menu should appear.
    context_menu_pos: Option<egui::Pos2>,
    /// When the active pomodoro timer was started.
    active_pom_start: Option<Instant>,
    /// Duration of the active pomodoro timer in minutes.
    active_pom_duration_mins: u32,
    /// True while `always_on_top_reclaim` has been paused (config window open).
    always_on_top_reclaim_paused: bool,
    #[cfg(windows)]
    overlay_hooks_installed: bool,
    #[cfg(windows)]
    tray_visible: bool,
    #[cfg(windows)]
    quitting_from_tray: bool,
}

impl RetroClockApp {
    fn new(window_state: WindowState) -> Self {
        let pom_duration = window_state.value.pom_duration_minutes;
        Self {
            mode: Mode::default(),
            window_state,
            next_state_save: Instant::now() + STATE_SAVE_INTERVAL,
            rclick_press_screen: None,
            rclick_primary_screen_top_left: egui::Pos2::ZERO,
            rclick_press_diameter: DEFAULT_CIRCLE_RADIUS * 2.0,
            rclick_is_resize: false,
            sidecar_anim_t: 0.0,
            sidecar_closing: false,
            preview_max_radius: None,
            config_open: false,
            config_had_focus: false,
            context_menu_open: false,
            context_menu_pos: None,
            active_pom_start: None,
            active_pom_duration_mins: pom_duration,
            always_on_top_reclaim_paused: false,
            #[cfg(windows)]
            overlay_hooks_installed: false,
            #[cfg(windows)]
            tray_visible: true,
            #[cfg(windows)]
            quitting_from_tray: false,
        }
    }

    fn enter_sidecar_mode(&mut self, ctx: &egui::Context, radius: f32) {
        if self.mode == Mode::Sidecar {
            self.sidecar_closing = false;
            return;
        }

        let old_layout = layout_metrics(Mode::Clock, radius);
        let new_layout = layout_metrics(Mode::Sidecar, radius);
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
        self.mode = Mode::Sidecar;
    }

    fn open_config(&mut self) {
        self.config_open = true;
        self.config_had_focus = false;
        // Pause always-on-top reclaim so the config window can stay on top
        if self.window_state.value.always_on_top_reclaim {
            self.always_on_top_reclaim_paused = true;
        }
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
                    self.open_config();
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
        if self.window_state.value.always_on_top_reclaim && !self.always_on_top_reclaim_paused {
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
            let target = if self.mode == Mode::Sidecar && !self.sidecar_closing {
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
            let closed_layout = layout_metrics(Mode::Sidecar, radius);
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

        // ── Config secondary viewport ─────────────────────────────────────
        if self.config_open {
            let clock_pos = ctx.input(|i| i.viewport().outer_rect).map(|r| r.min);
            let clock_canvas = canvas_size_for_radius(radius);
            let config_w = CONFIG_WINDOW_SIZE[0];
            let config_h = CONFIG_WINDOW_SIZE[1];
            // Center the config window over the main clock
            let config_pos = clock_pos
                .map(|p| {
                    egui::pos2(
                        p.x + clock_canvas / 2.0 - config_w / 2.0,
                        p.y + clock_canvas / 2.0 - config_h / 2.0,
                    )
                })
                .unwrap_or(egui::pos2(100.0, 100.0));

            let mut local_state = self.window_state.value.clone();
            let mut config_exit = false;
            let mut preview_max_r: Option<f32> = None;
            let mut config_gained_focus = self.config_had_focus;

            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("config-window"),
                egui::ViewportBuilder::default()
                    .with_title("RetroClock Config")
                    .with_inner_size(CONFIG_WINDOW_SIZE)
                    .with_decorations(false)
                    .with_resizable(false)
                    .with_transparent(true)
                    .with_window_level(egui::WindowLevel::AlwaysOnTop)
                    .with_position(config_pos),
                |vp_ctx, _class| {
                    let vp_focused = vp_ctx.input(|i| i.focused);
                    if vp_focused {
                        config_gained_focus = true;
                    }
                    // Light-dismiss: close when the window loses OS focus after having had it.
                    if config_gained_focus && !vp_focused {
                        config_exit = true;
                    }
                    if vp_ctx.input(|i| i.viewport().close_requested()) {
                        config_exit = true;
                    }
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
                        .show(vp_ctx, |ui| {
                            let (exit, preview) = config_overlay::show(ui, &mut local_state);
                            if exit {
                                config_exit = true;
                            }
                            preview_max_r = preview;
                        });
                },
            );

            self.config_had_focus = config_gained_focus;
            self.window_state.value = local_state;
            self.preview_max_radius = preview_max_r;

            if config_exit {
                self.config_open = false;
                self.always_on_top_reclaim_paused = false;
                self.window_state.save();
            }
        } else {
            self.preview_max_radius = None;
        }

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
                let mbutton_clicked =
                    ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Middle));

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

                // Left-click drag on the primary clock always moves the window, including in Sidecar mode.
                let pointer_in_primary = ctx.input(|i| {
                    i.pointer.hover_pos().is_some_and(|p| {
                        let dx = p.x - primary_center.x;
                        let dy = p.y - primary_center.y;
                        dx * dx + dy * dy <= radius * radius
                    })
                });
                let pointer_in_sidecar_background = if self.mode == Mode::Sidecar {
                    sidecar_center.is_some_and(|sc| {
                        ctx.input(|i| {
                            i.pointer.hover_pos().is_some_and(|p| {
                                let dx = p.x - sc.x;
                                let dy = p.y - sc.y;
                                let distance_sq = dx * dx + dy * dy;
                                let button_radius = radius / 3.0;
                                distance_sq <= radius * radius
                                    && distance_sq > button_radius * button_radius
                            })
                        })
                    })
                } else {
                    false
                };

                if pointer_in_primary {
                    let response =
                        ui.interact(rect, ui.id().with("drag-area"), egui::Sense::drag());
                    if response.dragged_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                }

                if pointer_in_sidecar_background {
                    let response =
                        ui.interact(rect, ui.id().with("sidecar-drag-area"), egui::Sense::drag());
                    if response.dragged_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                }

                // Middle-click anywhere while the sidecar is open starts the slide-in close animation.
                if self.mode == Mode::Sidecar && !self.sidecar_closing && mbutton_clicked {
                    self.sidecar_closing = true;
                }

                // Handle RMB release: finish resize, or tap → context menu.
                if rbutton_released && self.rclick_press_screen.is_some() {
                    if self.rclick_is_resize {
                        self.window_state.save();
                    } else if self.mode == Mode::Clock && !self.context_menu_open {
                        // Clean tap in Clock mode → show context menu
                        self.context_menu_open = true;
                        self.context_menu_pos = ctx.input(|i| i.pointer.hover_pos());
                    }

                    self.rclick_press_screen = None;
                    self.rclick_is_resize = false;
                }

                // Dismiss context menu and config window on Escape
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.context_menu_open = false;
                    if self.config_open {
                        self.config_open = false;
                        self.always_on_top_reclaim_paused = false;
                        self.window_state.save();
                    }
                }

                // ── Context menu ──────────────────────────────────────────
                if self.context_menu_open {
                    if let Some(menu_pos) = self.context_menu_pos {
                        let alpha = self.window_state.value.inner_face_alpha;
                        let bg = egui::Color32::from_rgba_unmultiplied(
                            0,
                            0,
                            0,
                            alpha.saturating_add(50).min(230),
                        );
                        let hover_green = egui::Color32::from_rgb(0, 230, 90);

                        let mut chosen: Option<&str> = None;
                        let mut clicked_outside = false;

                        let menu_resp = egui::Area::new(egui::Id::new("context-menu"))
                            .order(egui::Order::Foreground)
                            .fixed_pos(menu_pos)
                            .show(ctx, |ui| {
                                egui::Frame::new()
                                    .fill(bg)
                                    .corner_radius(egui::CornerRadius::same(6_u8))
                                    .stroke(egui::Stroke::new(
                                        1.0,
                                        egui::Color32::from_rgba_unmultiplied(80, 80, 80, 180),
                                    ))
                                    .inner_margin(egui::Margin::same(4_i8))
                                    .show(ui, |ui| {
                                        ui.set_min_width(110.0);
                                        for label in &["Config", "Sidecar"] {
                                            let btn_pos = ui.next_widget_position();
                                            let btn_rect_est = egui::Rect::from_min_size(
                                                btn_pos,
                                                egui::vec2(110.0, 26.0),
                                            );
                                            let is_hovered = ui.rect_contains_pointer(btn_rect_est);
                                            let (fill, text_color) = if is_hovered {
                                                (
                                                    egui::Color32::from_rgba_unmultiplied(
                                                        0, 80, 30, 180,
                                                    ),
                                                    hover_green,
                                                )
                                            } else {
                                                (egui::Color32::TRANSPARENT, egui::Color32::WHITE)
                                            };
                                            let btn = egui::Button::new(
                                                egui::RichText::new(*label)
                                                    .color(text_color)
                                                    .size(13.0),
                                            )
                                            .fill(fill)
                                            .stroke(egui::Stroke::NONE)
                                            .corner_radius(egui::CornerRadius::same(4_u8));
                                            if ui.add_sized([110.0, 26.0], btn).clicked() {
                                                chosen = Some(*label);
                                            }
                                        }
                                    });
                            });

                        let menu_rect = menu_resp.response.rect;
                        if ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) {
                            let pos = ctx.input(|i| i.pointer.hover_pos());
                            if pos.is_none_or(|p| !menu_rect.contains(p)) {
                                clicked_outside = true;
                            }
                        }

                        if clicked_outside || chosen.is_some() {
                            self.context_menu_open = false;
                            self.context_menu_pos = None;
                            match chosen {
                                Some("Config") => self.open_config(),
                                Some("Sidecar") => self.enter_sidecar_mode(ctx, radius),
                                _ => {}
                            }
                        }
                    }
                }

                // ── Paint clock (both modes) ──────────────────────────────
                let painter = ui.painter_at(rect);
                let now = Local::now();
                let smooth = self.window_state.value.smooth_second_hand;
                let preview_max_r = self.preview_max_radius;

                // Clear expired pomodoro
                if let Some(start) = self.active_pom_start {
                    let elapsed_mins = start.elapsed().as_secs_f32() / 60.0;
                    if elapsed_mins >= self.active_pom_duration_mins as f32 {
                        self.active_pom_start = None;
                    }
                }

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

                // ── Active pom arc ───────────────────────────────────────
                if let Some(_pom_start) = self.active_pom_start {
                    // Compute the minute fractional position when the pom started
                    // (stored as the minute of the clock at start time, not advancing)
                    let start_minute = {
                        // We stored pom_start_minute in active_pom_start indirectly;
                        // use the current-minus-elapsed to get the original start minute.
                        let elapsed_secs = _pom_start.elapsed().as_secs_f32();
                        let elapsed_minutes = elapsed_secs / 60.0;
                        let current_minute = now.minute() as f32 + now.second() as f32 / 60.0;
                        // Start minute = current - elapsed (wrapping at 60)
                        ((current_minute - elapsed_minutes).rem_euclid(60.0)) / 60.0
                    };
                    pomodoro_sidecar::paint_pom_arc_on_clock(
                        &painter,
                        primary_center,
                        radius,
                        start_minute,
                        self.active_pom_duration_mins,
                        self.window_state.value.pom_arc_style,
                    );
                }

                // ── Sidecar circle (slide animation) ─────────────────────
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

                    // Draw sidecar face (only when fully visible)
                    if self.mode == Mode::Sidecar
                        && !self.sidecar_closing
                        && self.sidecar_anim_t >= 1.0
                    {
                        let pom_active = self.active_pom_start.is_some();
                        let action = pomodoro_sidecar::paint_pom_sidecar(
                            ui,
                            &painter.with_clip_rect(clip),
                            visual_sc,
                            radius,
                            self.window_state.value.pom_duration_minutes,
                            self.window_state.value.pom_scroll_increment,
                            pom_active,
                        );
                        match action {
                            pomodoro_sidecar::PomAction::Start => {
                                // Record pom start and close sidecar
                                self.active_pom_start = Some(Instant::now());
                                self.active_pom_duration_mins =
                                    self.window_state.value.pom_duration_minutes;
                                self.window_state.save();
                                self.sidecar_closing = true;
                            }
                            pomodoro_sidecar::PomAction::Cancel => {
                                self.active_pom_start = None;
                            }
                            pomodoro_sidecar::PomAction::AdjustDuration(new_dur) => {
                                self.window_state.value.pom_duration_minutes = new_dur;
                            }
                            pomodoro_sidecar::PomAction::None => {}
                        }
                    } else {
                        // Just draw the outline circle during animation
                        painter.with_clip_rect(clip).circle_stroke(
                            visual_sc,
                            radius,
                            egui::Stroke::new(3.0, clock_outline()),
                        );
                    }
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
    fn test_layout_metrics_sidecar_mode() {
        let metrics = layout_metrics(Mode::Sidecar, 100.0);
        // In sidecar mode, there should be a sidecar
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
    fn test_layout_metrics_window_size_sidecar() {
        let radius = 100.0;
        let diameter = radius * 2.0;
        let gap = sidecar_gap(radius);
        let metrics = layout_metrics(Mode::Sidecar, radius);
        // In sidecar mode, window width should be: margin + diameter + gap + diameter + margin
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
        let metrics = layout_metrics(Mode::Sidecar, radius);

        let primary = metrics.primary_center;
        let sidecar = metrics.sidecar_center.unwrap();

        // Sidecar X should be: primary_center.x + diameter + gap
        let expected_sidecar_x = primary.x + diameter + gap;
        assert_eq!(sidecar.x, expected_sidecar_x);
    }

    #[test]
    fn test_layout_metrics_different_radii() {
        // Layout metrics should scale proportionally with radius
        let metrics_small = layout_metrics(Mode::Sidecar, 50.0);
        let metrics_large = layout_metrics(Mode::Sidecar, 100.0);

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
    fn test_layout_preserves_primary_center_in_sidecar() {
        let metrics = layout_metrics(Mode::Sidecar, 100.0);
        // Primary center should be same in both modes
        let metrics_normal = layout_metrics(Mode::Clock, 100.0);
        assert_eq!(metrics.primary_center.x, metrics_normal.primary_center.x);
        assert_eq!(metrics.primary_center.y, metrics_normal.primary_center.y);
    }
}
