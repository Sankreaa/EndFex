#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod downloads_sorter;
mod fs_ops;
mod fs_worker;
mod i18n;
mod shell_new;
mod thumbnails;
mod ui;
mod watcher;

use app::ExplorerApp;
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1160.0, 720.0])
            .with_min_inner_size([760.0, 480.0])
            .with_decorations(false)
            .with_drag_and_drop(true)
            .with_icon(load_app_icon())
            .with_title("Endfex"),
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 0,
        ..Default::default()
    };

    eframe::run_native(
        "Endfex",
        options,
        Box::new(|cc| Ok(Box::new(ExplorerApp::new(cc)))),
    )
}

/// Decodes the embedded 64x64 Endfex app icon for the window & taskbar.
fn load_app_icon() -> egui::IconData {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes)
        .expect("embedded icon.png must be valid")
        .to_rgba8();
    let (width, height) = img.dimensions();
    egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }
}
