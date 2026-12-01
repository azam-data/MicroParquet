#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod headless;
mod ui;

#[allow(unused_imports)]
pub use app::*;

fn main() -> eframe::Result<()> {
    app::run()
}
