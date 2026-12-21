#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Cota 3D — diseño civil 3D de escritorio (uso interno).

mod app;
mod canvas;
mod commands;
mod dialogs;
mod icons;
mod paper;
mod ribbon;
mod theme;
mod view3d;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let open = args.get(1).cloned();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Cota 3D")
            .with_inner_size([1500.0, 920.0])
            .with_min_inner_size([960.0, 600.0])
            .with_icon(theme::app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Cota 3D",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let mut a = app::App::new();
            match open.as_deref() {
                Some("--ejemplo") | Some("--sample") => a.load_sample(),
                Some(p) => a.open_path(std::path::PathBuf::from(p)),
                None => {}
            }
            if let Ok(d) = std::env::var("COTA_DEMO") {
                a.demo(&d);
            }
            Ok(Box::new(a))
        }),
    )
}
