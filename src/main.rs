#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod models;
mod services;
mod theme;
mod ui_apps;
mod ui_dialogs;
mod ui_monitor;
mod ui_toolbox;
mod ui_tweaks;
mod widgets;
mod workers;

use eframe::egui;
use std::sync::Arc;

fn load_window_icon() -> Option<Arc<egui::IconData>> {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets").join("app.ico"));
            candidates.push(dir.join("assets").join("logo-256.png"));
            candidates.push(dir.join("app.ico"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets").join("app.ico"));
        candidates.push(cwd.join("assets").join("logo-256.png"));
    }
    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let Ok(img) = image::open(&path) else { continue };
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            continue;
        }
        return Some(Arc::new(egui::IconData {
            rgba: rgba.into_raw(),
            width: w,
            height: h,
        }));
    }
    None
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1480.0, 900.0])
        .with_min_inner_size([1180.0, 720.0])
        .with_title("荣耀 ADB 应用包管理工具");
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "荣耀 ADB 应用包管理工具",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
