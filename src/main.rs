#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod exif_reader;
mod loader;
mod model;

use app::PhotoLocationMapApp;
use eframe::egui;
use std::sync::{Arc, OnceLock};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PhotoLocationMap")
            .with_icon(app_icon())
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1000.0, 700.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "PhotoLocationMap",
        options,
        Box::new(|creation_context| {
            Ok(Box::new(PhotoLocationMapApp::new(
                &creation_context.egui_ctx,
            )))
        }),
    )
}

fn app_icon() -> Arc<egui::IconData> {
    static ICON: OnceLock<Arc<egui::IconData>> = OnceLock::new();
    ICON.get_or_init(|| {
        Arc::new(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                .expect("icon.png must be a valid PNG image"),
        )
    })
    .clone()
}
