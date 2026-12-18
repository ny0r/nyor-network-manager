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
        renderer: eframe::Renderer::Wgpu,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/nyor.png"))
                    .expect("Embedded NYOR icon"),
            )
            .with_inner_size([1150., 760.])
            .with_min_inner_size([860., 600.]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "NYOR   /   Network Manager     •     Rust preview",
        options,
        Box::new(move |cc| {
            if check {
                let info = cc
                    .wgpu_render_state
                    .as_ref()
                    .expect("DirectX renderer")
                    .adapter
                    .get_info();
                eprintln!("Renderer {:?} on {}", info.backend, info.name);
                assert_eq!(info.backend, wgpu::Backend::Dx12);
            }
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
    if result.is_err() && !check {
        // SAFETY: both strings are NUL-terminated and remain valid until the dialog closes.
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
            let msg: Vec<u16> = "NYOR could not open its window. Check DirectX 12 support and your display driver. No settings were reset.\0".encode_utf16().collect();
            MessageBoxW(
                std::ptr::null_mut(),
                msg.as_ptr(),
                windows_sys::w!("NYOR startup"),
                MB_ICONERROR,
            );
        }
    }
    result
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows required for live monitoring.")
}
