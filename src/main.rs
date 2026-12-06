#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod arduino;
mod boards;
mod config;
mod editor;
mod events;
mod highlight;
mod proc;
mod runner;
mod serial;
mod theme;
mod toolchain;
mod util;

/// 64x64 RGBA pixels for the running window's taskbar icon.
/// Regenerate with `py tools/make_icon.py`.
const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../assets/icon64.rgba");
const WINDOW_ICON_SIZE: u32 = 64;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Ye IDE · 野IDE")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([1024.0, 640.0])
            // Taskbar / window icon; the .exe file icon comes from build.rs.
            .with_icon(std::sync::Arc::new(eframe::egui::IconData {
                width: WINDOW_ICON_SIZE,
                height: WINDOW_ICON_SIZE,
                rgba: WINDOW_ICON_RGBA.to_vec(),
            })),
        ..Default::default()
    };

    eframe::run_native(
        "Ye IDE",
        options,
        Box::new(|cc| Ok(Box::new(app::YeApp::new(cc)))),
    )
}
