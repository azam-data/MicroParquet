#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(feature = "banking", not(debug_assertions)))]
compile_error!("Build pivotry with --no-default-features");

#[cfg(all(feature = "banking", debug_assertions))]
fn main() {
    panic!("Build pivotry with --no-default-features");
}

#[cfg(not(feature = "banking"))]
#[path = "../app.rs"]
mod app;
#[cfg(not(feature = "banking"))]
#[path = "../headless.rs"]
mod headless;
#[cfg(not(feature = "banking"))]
#[path = "../ui/mod.rs"]
mod ui;

#[cfg(not(feature = "banking"))]
#[allow(unused_imports)]
pub use app::*;

#[cfg(not(feature = "banking"))]
fn main() -> eframe::Result<()> {
    app::run()
}
