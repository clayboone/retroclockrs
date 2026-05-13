pub mod app;
pub mod config;
pub mod modes;
pub mod platform;
pub mod style;
pub mod widgets;

pub fn run() -> eframe::Result<()> {
    app::run()
}
