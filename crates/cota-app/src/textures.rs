//! Texturas de las imágenes del dibujo.
use cota_core::raster;
use egui::{Color32, Pos2, TextureHandle};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static TEX: RefCell<HashMap<String, TextureHandle>> = RefCell::new(HashMap::new());
}

pub fn get(ctx: &egui::Context, path: &str) -> Option<TextureHandle> {
    TEX.with(|t| {
        if let Some(h) = t.borrow().get(path) {
            return Some(h.clone());
        }
        let r = raster::load(path)?;
        let img = egui::ColorImage::from_rgba_unmultiplied([r.w as usize, r.h as usize], &r.rgba);
        let h = ctx.load_texture(path, img, egui::TextureOptions::LINEAR);
        t.borrow_mut().insert(path.to_string(), h.clone());
        Some(h)
    })
}

/// Pinta una imagen entre sus cuatro esquinas; si falta el archivo, el marco con su nombre.
pub fn paint(p: &egui::Painter, path: &str, q: [Pos2; 4], frame: Option<Color32>) {
    match get(p.ctx(), path) {
        Some(t) => {
            let mut m = egui::Mesh::with_texture(t.id());
            for (i, (u, v)) in [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)].iter().enumerate() {
                m.vertices.push(egui::epaint::Vertex { pos: q[i], uv: egui::pos2(*u, *v), color: Color32::WHITE });
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(egui::Shape::mesh(m));
            if let Some(c) = frame {
                p.add(egui::Shape::closed_line(q.to_vec(), egui::Stroke::new(2.0, c)));
            }
        }
        None => {
            let c = frame.unwrap_or(Color32::from_gray(130));
            p.add(egui::Shape::closed_line(q.to_vec(), egui::Stroke::new(1.0, c)));
            let mid = q[0] + (q[2] - q[0]) / 2.0;
            let name = path.replace('\\', "/");
            if (q[2] - q[0]).length() > 60.0 {
                p.text(mid, egui::Align2::CENTER_CENTER, format!("Falta la imagen {}", name.rsplit('/').next().unwrap_or(&name)), egui::FontId::proportional(11.0), c);
            }
        }
    }
}
