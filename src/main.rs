#![recursion_limit = "512"]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
mod icons;
mod media;
mod mpv;
mod render;
mod theme;
mod widgets;

use std::path::PathBuf;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let paths = config::AppPaths::resolve();
    paths.ensure_dirs();
    let cfg = config::AppConfig::load(&paths);

    let mut startup_files: Vec<PathBuf> = Vec::new();
    for arg in std::env::args_os().skip(1) {
        let p = PathBuf::from(arg);
        if p.exists() {
            startup_files.push(p);
        }
    }

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("星光播放器")
        .with_inner_size(cfg.window_size)
        .with_min_inner_size([980.0, 620.0])
        .with_decorations(false)
        .with_app_id("starlight-player")
        .with_transparent(false);
    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/app.png")) {
        let rgba = img.to_rgba8();
        let (width, height) = rgba.dimensions();
        viewport = viewport.with_icon(std::sync::Arc::new(eframe::egui::IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        }));
    }
    if let Some(pos) = cfg.window_pos {
        viewport = viewport.with_position(eframe::egui::pos2(pos[0], pos[1]));
    }
    if cfg.always_on_top {
        viewport = viewport.with_window_level(eframe::egui::WindowLevel::AlwaysOnTop);
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: cfg.window_pos.is_none(),
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "StarlightPlayer",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::StarlightApp::new(cc, paths, cfg, startup_files)))
        }),
    )
}

#[allow(dead_code)]
fn _assert_send_sync() {
    fn check<T: Send + Sync + 'static>() {}
    check::<Arc<()>>();
}