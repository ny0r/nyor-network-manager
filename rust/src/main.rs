#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod transfer;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
fn main() -> eframe::Result<()> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--offline-check")
    {
        desktop::offline_check();
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1150., 760.])
            .with_min_inner_size([860., 600.]),
        ..Default::default()
    };
    eframe::run_native(
        "NYOR   /   Network Manager     •     Rust preview",
        options,
        Box::new(|cc| Ok(Box::new(desktop::App::new(&cc.egui_ctx)))),
    )
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows required for live monitoring.")
}
