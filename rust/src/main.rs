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
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--network-check")
    {
        monitor::network_check();
        return Ok(());
    }
    let check = std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--window-check");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1150., 760.])
            .with_min_inner_size([860., 600.]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "NYOR   /   Network Manager     •     Rust preview",
        options,
        Box::new(move |cc| {
            Ok(Box::new(if check {
                desktop::App::window_check(&cc.egui_ctx)
            } else {
                desktop::App::new(&cc.egui_ctx)
            }))
        }),
    );
    if check {
        if let Err(error) = &result {
            eprintln!("Window initialization failed: {error}");
            std::process::exit(2)
        }
        if !desktop::CHECK_DONE.load(std::sync::atomic::Ordering::SeqCst) {
            std::process::exit(3)
        }
    }
    result
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows required for live monitoring.")
}
