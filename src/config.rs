use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const STATE_FILE_NAME: &str = "state.toml";
const MAX_ABS_WINDOW_COORD: f32 = 100_000.0;

/// Hard minimum clock canvas size in logical pixels; not user-configurable.
pub const MIN_CANVAS_SIZE: u32 = 100;

/// Where the window should appear when the app starts.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StartupPositionMode {
    /// Reopen at the position where the window was last closed.
    #[default]
    LastClosed,
    /// Let the OS or window manager decide where to place the window.
    SystemDefault,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PomodoroArcStyle {
    #[default]
    Line,
    Fill,
}

// ---------------------------------------------------------------------------
// Window state (app-managed; all user settings live here)
// ---------------------------------------------------------------------------

/// All persisted state and user settings for the app.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WindowStateFile {
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    /// Clock radius in logical pixels. Derived from canvas_size = radius * 2 + 10.
    #[serde(default = "default_radius")]
    pub radius: f32,
    /// Smooth-sweep second hand instead of once-per-second tick.
    #[serde(default)]
    pub smooth_second_hand: bool,
    /// Reduce numeral scaling (nonlinear): keeps size changes more subtle.
    #[serde(default, alias = "font_scaling_enabled")]
    pub reduce_font_scaling: bool,
    /// Show the debug overlay text.
    #[serde(default)]
    pub debug_text: bool,
    /// Alpha used for the dark fill inside the clock circle.
    #[serde(default = "default_inner_face_alpha")]
    pub inner_face_alpha: u8,
    /// Label shown next to the PM indicator dot.
    #[serde(default = "default_pm_marker_label")]
    pub pm_marker_label: String,
    /// Where to place the window on startup.
    #[serde(default)]
    pub startup_position_mode: StartupPositionMode,
    /// Maximum window canvas size in logical pixels.
    #[serde(default = "default_max_canvas_size")]
    pub max_canvas_size: u32,
    /// How long (in seconds) Config mode stays open before automatically closing.
    #[serde(default = "default_config_mode_timeout_secs")]
    pub config_mode_timeout_secs: u32,
    /// Periodically reassert always-on-top z-order.
    #[serde(default)]
    pub always_on_top_reclaim: bool,
    /// Last pomodoro duration set by the user (minutes, 1..=60).
    #[serde(default = "default_pom_duration_minutes")]
    pub pom_duration_minutes: u32,
    /// How many minutes each scroll tick adjusts the pomodoro timer (1..=10).
    #[serde(default = "default_pom_scroll_increment")]
    pub pom_scroll_increment: u32,
    /// How the active pomodoro indicator is drawn on the main clock.
    #[serde(default)]
    pub pom_arc_style: PomodoroArcStyle,
}

fn default_radius() -> f32 {
    crate::style::DEFAULT_CIRCLE_RADIUS
}

fn default_inner_face_alpha() -> u8 {
    150
}

fn default_pm_marker_label() -> String {
    String::from("\u{1F506}")
}

fn default_max_canvas_size() -> u32 {
    1000
}

fn default_config_mode_timeout_secs() -> u32 {
    20
}

fn default_pom_duration_minutes() -> u32 {
    25
}

fn default_pom_scroll_increment() -> u32 {
    1
}

impl Default for WindowStateFile {
    fn default() -> Self {
        Self {
            window_x: None,
            window_y: None,
            radius: crate::style::DEFAULT_CIRCLE_RADIUS,
            smooth_second_hand: false,
            reduce_font_scaling: false,
            debug_text: false,
            inner_face_alpha: default_inner_face_alpha(),
            pm_marker_label: default_pm_marker_label(),
            startup_position_mode: StartupPositionMode::default(),
            max_canvas_size: default_max_canvas_size(),
            config_mode_timeout_secs: default_config_mode_timeout_secs(),
            always_on_top_reclaim: false,
            pom_duration_minutes: default_pom_duration_minutes(),
            pom_scroll_increment: default_pom_scroll_increment(),
            pom_arc_style: PomodoroArcStyle::default(),
        }
    }
}

impl WindowStateFile {
    fn sanitized(mut self) -> Self {
        self.radius = self.radius.clamp(25.0, 5_000.0);
        let label = self.pm_marker_label.trim().to_owned();
        self.pm_marker_label = if label.is_empty() {
            default_pm_marker_label()
        } else {
            label
        };
        self.max_canvas_size = self.max_canvas_size.max(MIN_CANVAS_SIZE + 100);
        self.config_mode_timeout_secs = self.config_mode_timeout_secs.max(3);
        self.pom_duration_minutes = self.pom_duration_minutes.clamp(1, 60);
        self.pom_scroll_increment = self.pom_scroll_increment.clamp(1, 10);
        self
    }

    /// Returns the saved coordinates only when both are finite numbers.
    pub fn valid_position(&self) -> Option<[f32; 2]> {
        match (self.window_x, self.window_y) {
            (Some(x), Some(y))
                if is_reasonable_window_coord(x) && is_reasonable_window_coord(y) =>
            {
                Some([x, y])
            }
            _ => None,
        }
    }

    pub fn restore_position_enabled(&self) -> bool {
        matches!(self.startup_position_mode, StartupPositionMode::LastClosed)
    }

    /// Minimum clock radius (hardcoded MIN_CANVAS_SIZE).
    pub fn min_radius(&self) -> f32 {
        (MIN_CANVAS_SIZE as f32 - 10.0) / 2.0
    }

    /// Maximum clock radius derived from max_canvas_size.
    pub fn max_radius(&self) -> f32 {
        (self.max_canvas_size as f32 - 10.0) / 2.0
    }
}

fn is_reasonable_window_coord(v: f32) -> bool {
    v.is_finite() && v.abs() <= MAX_ABS_WINDOW_COORD
}

pub struct WindowState {
    path: PathBuf,
    pub value: WindowStateFile,
    dirty: bool,
}

impl WindowState {
    pub fn load_or_default() -> Self {
        let path = default_state_path();
        let value = if path.exists() {
            load_state_value(&path).unwrap_or_else(|err| {
                eprintln!("retroclockrs: failed to parse window state, using defaults: {err}");
                WindowStateFile::default()
            })
        } else {
            WindowStateFile::default()
        }
        .sanitized();
        Self {
            path,
            value,
            dirty: false,
        }
    }

    /// Update the cached position. Marks dirty only when the rounded value changes.
    pub fn set_position(&mut self, x: f32, y: f32) {
        let x = x.round();
        let y = y.round();
        if self.value.window_x != Some(x) || self.value.window_y != Some(y) {
            self.value.window_x = Some(x);
            self.value.window_y = Some(y);
            self.dirty = true;
        }
    }

    /// Update the cached radius. Marks dirty only when the value changes.
    pub fn set_radius(&mut self, r: f32) {
        let r_rounded = (r * 10.0).round() / 10.0; // round to 0.1
        if (self.value.radius - r_rounded).abs() > 0.05 {
            self.value.radius = r_rounded;
            self.dirty = true;
        }
    }

    /// Flush to disk only when the value has changed since the last save.
    pub fn save_if_dirty(&mut self) {
        if self.dirty {
            self.save();
        }
    }

    /// Flush to disk unconditionally (use before shutdown).
    pub fn save(&mut self) {
        if let Some(parent) = self.path.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                eprintln!("retroclockrs: failed to create state directory: {err}");
                return;
            }
        }
        match toml::to_string(&self.value) {
            Ok(text) => {
                if let Err(err) = fs::write(&self.path, text) {
                    eprintln!("retroclockrs: failed to write window state: {err}");
                } else {
                    self.dirty = false;
                }
            }
            Err(err) => {
                eprintln!("retroclockrs: failed to serialize window state: {err}");
            }
        }
    }
}

fn load_state_value(path: &Path) -> Result<WindowStateFile, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    toml::from_str::<WindowStateFile>(&text)
        .map(|v| v.sanitized())
        .map_err(|e| e.to_string())
}

pub fn default_state_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("retroclockrs")
                .join(STATE_FILE_NAME);
        }
        if let Some(app_data) = std::env::var_os("APPDATA") {
            return PathBuf::from(app_data)
                .join("retroclockrs")
                .join(STATE_FILE_NAME);
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(xdg_state) = std::env::var_os("XDG_STATE_HOME") {
            return PathBuf::from(xdg_state)
                .join("retroclockrs")
                .join(STATE_FILE_NAME);
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("state")
                .join("retroclockrs")
                .join(STATE_FILE_NAME);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("retroclockrs")
                .join(STATE_FILE_NAME);
        }
    }

    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("retroclockrs")
            .join(STATE_FILE_NAME);
    }

    PathBuf::from(STATE_FILE_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_window_state_file() {
        let state = WindowStateFile::default();
        assert!(state.window_x.is_none());
        assert!(state.window_y.is_none());
        assert!(!state.smooth_second_hand);
        assert!(!state.reduce_font_scaling);
        assert!(!state.debug_text);
        assert_eq!(state.inner_face_alpha, 150);
        assert_eq!(state.pm_marker_label, "\u{1F506}");
        assert_eq!(state.startup_position_mode, StartupPositionMode::LastClosed);
        assert_eq!(state.max_canvas_size, 1000);
        assert_eq!(state.config_mode_timeout_secs, 20);
        assert!(!state.always_on_top_reclaim);
    }

    #[test]
    fn test_startup_position_mode_defaults() {
        let mode: StartupPositionMode = Default::default();
        assert_eq!(mode, StartupPositionMode::LastClosed);
    }

    #[test]
    fn test_sanitize_radius_clamping() {
        let state = WindowStateFile {
            radius: 10.0,
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.radius, 25.0);

        let state = WindowStateFile {
            radius: 6000.0,
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.radius, 5000.0);

        let state = WindowStateFile {
            radius: 100.0,
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.radius, 100.0);
    }

    #[test]
    fn test_sanitize_pm_marker_trimming() {
        let state = WindowStateFile {
            pm_marker_label: String::new(),
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.pm_marker_label, "\u{1F506}");

        let state = WindowStateFile {
            pm_marker_label: "   ".to_string(),
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.pm_marker_label, "\u{1F506}");

        let state = WindowStateFile {
            pm_marker_label: "  PM  ".to_string(),
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.pm_marker_label, "PM");

        let state = WindowStateFile {
            pm_marker_label: "🌙".to_string(),
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.pm_marker_label, "🌙");
    }

    #[test]
    fn test_sanitize_max_canvas_size() {
        let state = WindowStateFile {
            max_canvas_size: 50,
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert!(sanitized.max_canvas_size >= MIN_CANVAS_SIZE + 100);

        let state = WindowStateFile {
            max_canvas_size: 2000,
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.max_canvas_size, 2000);
    }

    #[test]
    fn test_sanitize_config_mode_timeout() {
        let state = WindowStateFile {
            config_mode_timeout_secs: 1,
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.config_mode_timeout_secs, 3);

        let state = WindowStateFile {
            config_mode_timeout_secs: 30,
            ..Default::default()
        };
        let sanitized = state.sanitized();
        assert_eq!(sanitized.config_mode_timeout_secs, 30);
    }

    #[test]
    fn test_valid_position_with_both_coords() {
        let state = WindowStateFile {
            window_x: Some(100.0),
            window_y: Some(200.0),
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, Some([100.0, 200.0]));
    }

    #[test]
    fn test_valid_position_missing_x() {
        let state = WindowStateFile {
            window_x: None,
            window_y: Some(200.0),
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, None);
    }

    #[test]
    fn test_valid_position_missing_y() {
        let state = WindowStateFile {
            window_x: Some(100.0),
            window_y: None,
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, None);
    }

    #[test]
    fn test_valid_position_nan_rejected() {
        let state = WindowStateFile {
            window_x: Some(f32::NAN),
            window_y: Some(200.0),
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, None);
    }

    #[test]
    fn test_valid_position_infinite_rejected() {
        let state = WindowStateFile {
            window_x: Some(f32::INFINITY),
            window_y: Some(200.0),
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, None);

        let state = WindowStateFile {
            window_x: Some(100.0),
            window_y: Some(f32::NEG_INFINITY),
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, None);
    }

    #[test]
    fn test_valid_position_out_of_bounds() {
        let state = WindowStateFile {
            window_x: Some(150_000.0),
            window_y: Some(200.0),
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, None);

        let state = WindowStateFile {
            window_x: Some(-150_000.0),
            window_y: Some(200.0),
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, None);
    }

    #[test]
    fn test_valid_position_at_bounds() {
        let state = WindowStateFile {
            window_x: Some(100_000.0),
            window_y: Some(-100_000.0),
            ..Default::default()
        };
        let pos = state.valid_position();
        assert_eq!(pos, Some([100_000.0, -100_000.0]));
    }

    #[test]
    fn test_restore_position_enabled() {
        let state = WindowStateFile {
            startup_position_mode: StartupPositionMode::LastClosed,
            ..Default::default()
        };
        assert!(state.restore_position_enabled());

        let state = WindowStateFile {
            startup_position_mode: StartupPositionMode::SystemDefault,
            ..Default::default()
        };
        assert!(!state.restore_position_enabled());
    }

    #[test]
    fn test_min_radius_calculation() {
        let state = WindowStateFile::default();
        let min_r = state.min_radius();
        // MIN_CANVAS_SIZE is 100, so (100 - 10) / 2 = 45
        assert_eq!(min_r, 45.0);
    }

    #[test]
    fn test_max_radius_calculation() {
        let state = WindowStateFile {
            max_canvas_size: 1000,
            ..Default::default()
        };
        let max_r = state.max_radius();
        assert_eq!(max_r, 495.0);

        let state = WindowStateFile {
            max_canvas_size: 500,
            ..Default::default()
        };
        let max_r = state.max_radius();
        assert_eq!(max_r, 245.0);
    }

    #[test]
    fn test_max_radius_scales_with_canvas_size() {
        let mut state = WindowStateFile::default();
        let small_max = {
            state.max_canvas_size = 200;
            state.max_radius()
        };
        let large_max = {
            state.max_canvas_size = 2000;
            state.max_radius()
        };
        assert!(large_max > small_max);
    }

    #[test]
    fn test_window_state_set_position_marks_dirty() {
        let path = PathBuf::from("test_state.toml");
        let mut win_state = WindowState {
            path: path.clone(),
            value: WindowStateFile::default(),
            dirty: false,
        };

        win_state.set_position(100.0, 200.0);
        assert!(win_state.dirty);
        assert_eq!(win_state.value.window_x, Some(100.0));
        assert_eq!(win_state.value.window_y, Some(200.0));

        // Setting the same position again should not mark dirty
        win_state.dirty = false;
        win_state.set_position(100.0, 200.0);
        assert!(!win_state.dirty);

        // Setting a slightly different position (within rounding) should not mark dirty
        win_state.dirty = false;
        win_state.set_position(100.2, 200.3);
        assert!(!win_state.dirty);
    }

    #[test]
    fn test_window_state_set_radius_marks_dirty() {
        let path = PathBuf::from("test_state.toml");
        let mut win_state = WindowState {
            path,
            value: WindowStateFile::default(),
            dirty: false,
        };

        win_state.set_radius(100.0);
        assert!(win_state.dirty);
        assert!((win_state.value.radius - 100.0).abs() < 0.01);

        // Setting a radius within 0.05 threshold should not mark dirty
        win_state.dirty = false;
        win_state.set_radius(100.03);
        assert!(!win_state.dirty);

        // Setting a radius beyond 0.05 threshold should mark dirty
        win_state.dirty = false;
        win_state.set_radius(100.1);
        assert!(win_state.dirty);
    }

    #[test]
    fn test_is_reasonable_window_coord() {
        assert!(is_reasonable_window_coord(0.0));
        assert!(is_reasonable_window_coord(50_000.0));
        assert!(is_reasonable_window_coord(-50_000.0));
        assert!(is_reasonable_window_coord(100_000.0));

        assert!(!is_reasonable_window_coord(150_000.0));
        assert!(!is_reasonable_window_coord(-150_000.0));

        assert!(!is_reasonable_window_coord(f32::NAN));
        assert!(!is_reasonable_window_coord(f32::INFINITY));
        assert!(!is_reasonable_window_coord(f32::NEG_INFINITY));
    }

    #[test]
    fn test_sanitization_idempotent() {
        let state = WindowStateFile {
            radius: 10.0,
            pm_marker_label: "  INVALID  ".to_string(),
            max_canvas_size: 50,
            config_mode_timeout_secs: 1,
            ..Default::default()
        };

        let once = state.clone().sanitized();
        let twice = once.clone().sanitized();

        assert_eq!(once.radius, twice.radius);
        assert_eq!(once.pm_marker_label, twice.pm_marker_label);
        assert_eq!(once.max_canvas_size, twice.max_canvas_size);
        assert_eq!(
            once.config_mode_timeout_secs,
            twice.config_mode_timeout_secs
        );
    }
}
