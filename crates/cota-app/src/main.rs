#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Cota 3D — diseño civil 3D de escritorio (uso interno).

#[cfg(test)]
mod adversas;
#[cfg(test)]
mod ronda3;
mod app;
mod canvas;
mod commands;
mod design_tools;
mod dialogs;
mod dwg;
mod edit_tools;
mod files;
mod mcp;
mod icons;
mod paper;
mod refs;
mod ribbon;
mod scene;
mod snap;
mod textures;
mod theme;
mod basemap;
mod gl3d;
mod scene3d;
mod view3d;

/// Modos por línea de comandos (sin ventana) para conversiones por lotes:
///   Cota3D --dwg-a-cota entrada.dwg salida.cota
///   Cota3D --cota-a-dwg entrada.cota salida.dwg [2018|2013|2010|2007|2004|2000]
fn batch(args: &[String]) -> Option<i32> {
    let mode = args.get(1)?.as_str();
    if mode != "--dwg-a-cota" && mode != "--cota-a-dwg" {
        return None;
    }
    let (Some(inp), Some(out)) = (args.get(2), args.get(3)) else {
        eprintln!("uso: Cota3D {} <entrada> <salida>", mode);
        return Some(2);
    };
    let Some(conv) = dwg::detect().into_iter().next() else {
        eprintln!("{}", dwg::HOW_TO);
        return Some(3);
    };
    let log = |m: String| {
        eprintln!("{}", m);
        let _ = std::fs::write(format!("{}.log", out), m);
    };
    if mode == "--dwg-a-cota" {
        match dwg::dwg_to_dxf(&conv, std::path::Path::new(inp)) {
            Ok(bytes) => {
                let mut p = cota_core::Project::new(std::path::Path::new(inp).file_stem().map(|s| s.to_string_lossy().to_string()).as_deref().unwrap_or("DWG"));
                match p.import_dxf(&bytes) {
                    Ok(m) => {
                        let _ = std::fs::write(out, p.to_json());
                        log(format!("OK ({}): {}", conv.label(), m));
                        Some(0)
                    }
                    Err(e) => {
                        log(format!("ERROR: {e}"));
                        Some(1)
                    }
                }
            }
            Err(e) => {
                log(format!("ERROR: {e}"));
                Some(1)
            }
        }
    } else {
        let p = match std::fs::read_to_string(inp).map_err(|e| e.to_string()).and_then(|s| cota_core::Project::from_json(&s)) {
            Ok(p) => p,
            Err(e) => {
                log(format!("ERROR: {e}"));
                return Some(1);
            }
        };
        let ver = args.get(4).cloned().unwrap_or_else(|| "2018".into());
        match dwg::dxf_to_dwg(&conv, &p.export_dxf(true), std::path::Path::new(out), &ver) {
            Ok(()) => {
                log(format!("OK ({}): DWG {} escrito", conv.label(), ver));
                Some(0)
            }
            Err(e) => {
                log(format!("ERROR: {e}"));
                Some(1)
            }
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|a| a == "--mcp").unwrap_or(false) {
        mcp::stdio_server();
        return Ok(());
    }
    if let Some(code) = batch(&args) {
        std::process::exit(code);
    }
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
            if std::env::var_os("COTA_SIN_MCP").is_none() {
                a.mcp_rx = mcp::start_server(cc.egui_ctx.clone());
            }
            let auto = files::Autosave::start();
            a.orphans = auto.orphans();
            a.autosave = Some(auto);
            a.recent = files::recents();
            match open.as_deref() {
                Some("--ejemplo") | Some("--sample") => a.load_sample(),
                Some(p) => a.open_path(std::path::PathBuf::from(p)),
                None => {}
            }
            if let Ok(d) = std::env::var("COTA_DEMO") {
                a.demo(&d);
            }
            // para documentación y pruebas: comandos separados por «|», igual que si se escribieran
            if let Ok(c) = std::env::var("COTA_CMD") {
                a.refresh_cache();
                for l in c.split('|') {
                    match l.trim() {
                        "" => a.finish_tool(true),
                        x if x.starts_with("SEL ") => a.selection = x[4..].split_whitespace().filter_map(|n| n.parse::<usize>().ok()).filter_map(|n| a.doc.entities.iter().rev().nth(n)).map(|e| cota_core::cad::ObjRef::Entity(e.id)).collect(),
                        x => commands::run(&mut a, x),
                    }
                    a.refresh_cache();
                }
            }
            Ok(Box::new(a))
        }),
    )
}
