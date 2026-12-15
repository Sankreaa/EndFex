#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod fs_ops;
mod fs_worker;
mod i18n;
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
            .with_icon(build_pastel_app_icon())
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

/// Generates a crisp 32x32 pastel folder icon for the window & taskbar without external assets.
fn build_pastel_app_icon() -> egui::IconData {
    let w = 32usize;
    let h = 32usize;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let in_tab = (4..=14).contains(&x) && (6..=9).contains(&y);
            let in_body = (4..=27).contains(&x) && (9..=25).contains(&y);
            if in_tab || in_body {
                let is_border = (in_tab && (x == 4 || x == 14 || y == 6))
                    || (in_body
                        && (x == 4 || x == 27 || y == 25 || (y == 9 && x > 14)));
                let idx = (y * w + x) * 4;
                if is_border {
                    // Sky-blue stroke #4fa6c2
                    rgba[idx..idx + 4].copy_from_slice(&[0x4f, 0xa6, 0xc2, 0xff]);
                } else {
                    // Sky-blue pastel fill #a6ecff
                    rgba[idx..idx + 4].copy_from_slice(&[0xa6, 0xec, 0xff, 0xff]);
                }
            }
        }
    }
    egui::IconData {
        rgba,
        width: w as u32,
        height: h as u32,
    }
}
