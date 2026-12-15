#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod downloads_sorter;
mod fs_ops;
mod fs_worker;
mod i18n;
mod ntfs_usn;
mod ole_drag;
mod shell_new;
mod thumbnails;
mod tray;
mod ui;
mod watcher;

use app::ExplorerApp;
use eframe::egui;

fn main() -> eframe::Result {
    // Optional on-demand elevated helper mode (matches Arke: main UI stays unprivileged).
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--elevated-ops")
        && let Some(task_path) = args.get(pos + 1)
    {
        if !ntfs_usn::execute_elevated_ops_file(std::path::Path::new(task_path)) {
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--build-usn-index") {
        let disks: Vec<std::path::PathBuf> = fs_ops::list_disks()
            .into_iter()
            .map(|d| d.mount_point)
            .collect();
        if let Ok(items) = ntfs_usn::build_usn_index_for_drives(&disks, 250_000) {
            fs_ops::save_global_index(&items);
        }
        return Ok(());
    }

    let threads = std::thread::available_parallelism()
        .map(|p| (p.get() / 2).clamp(2, 4))
        .unwrap_or(2);
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global();

    let cfg = config::AppConfig::load();
    let win_w = cfg.window_width.clamp(760.0, 4096.0);
    let win_h = cfg.window_height.clamp(480.0, 2160.0);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([win_w, win_h])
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

    let initial_dir = std::env::args()
        .nth(1)
        .filter(|a| !a.starts_with('-'))
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_dir());

    eframe::run_native(
        "Endfex",
        options,
        Box::new(move |cc| Ok(Box::new(ExplorerApp::new(cc, initial_dir)))),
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
