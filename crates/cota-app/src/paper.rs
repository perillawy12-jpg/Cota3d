//! Espacio papel: pestañas Modelo / Presentación y vista de la hoja con su ventana y cajetín.
use crate::app::App;
use crate::theme;
use cota_core::cad::{Align, PrimKind, Rgb};
use cota_core::geom::{BBox, P2};
use egui::{Color32, Pos2, Shape, Stroke};

pub fn layout_tabs(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        #[derive(PartialEq, Clone, Copy)]
        enum Tab {
            Model,
            View3d,
            Sheet(u64),
        }
        let now = match app.active_layout {
            Some(id) => Tab::Sheet(id),
            None if app.view3d.open => Tab::View3d,
            None => Tab::Model,
        };
        let mut tabs: Vec<(Tab, String)> = vec![(Tab::Model, "Modelo".into()), (Tab::View3d, "Vista 3D".into())];
        tabs.extend(app.doc.layouts.iter().map(|l| (Tab::Sheet(l.id), l.name.clone())));
        for (id, name) in tabs {
            let sel = now == id;
            let galley = ui.painter().layout_no_wrap(name.clone(), egui::FontId::proportional(12.0), if sel { theme::TEXT } else { theme::MUTED });
            let (r, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 22.0, 22.0), egui::Sense::click());
            let bg = if sel { theme::PANEL } else if resp.hovered() { theme::HOVER } else { theme::TABSTRIP };
            ui.painter().rect_filled(r, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, bg);
            if sel {
                ui.painter().line_segment([r.left_bottom() + egui::vec2(5.0, -1.0), r.right_bottom() + egui::vec2(-5.0, -1.0)], Stroke::new(2.0, theme::ACCENT));
            }
            ui.painter().galley(r.center() - galley.size() / 2.0, galley, theme::TEXT);
            if resp.clicked() {
                app.view3d.open = id == Tab::View3d;
                app.active_layout = if let Tab::Sheet(l) = id { Some(l) } else { None };
                app.paper_fit = true;
            }
            if let (true, Tab::Sheet(l)) = (resp.double_clicked(), id) {
                app.dialogs.layout.layout = Some(l);
                app.dialogs.layout.open = true;
            }
        }
        let (r, resp) = ui.allocate_exact_size(egui::vec2(24.0, 22.0), egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 4.0, theme::HOVER);
        }
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::proportional(16.0), theme::TEXT);
        if resp.on_hover_text("Nueva presentación").clicked() {
            app.checkpoint();
            let n = app.doc.layouts.len() + 1;
            let id = app.doc.create_layout(&format!("Presentación{}", n), 3, 500.0, app.view.center);
            app.changed();
            app.active_layout = Some(id);
            app.paper_fit = true;
        }
    });
}

fn paper_col(c: Rgb) -> Color32 {
    let lum = 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32;
    let grey = (c[0] as i32 - c[1] as i32).abs() < 25 && (c[1] as i32 - c[2] as i32).abs() < 25;
    if lum > 200.0 {
        Color32::from_rgb(20, 20, 20)
    } else if grey && lum < 120.0 {
        Color32::from_rgb(190, 190, 190)
    } else {
        Color32::from_rgb((c[0] as f32 * 0.8) as u8, (c[1] as f32 * 0.8) as u8, (c[2] as f32 * 0.8) as u8)
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui, lid: u64) {
    let Some(l) = app.doc.layouts.iter().find(|l| l.id == lid).cloned() else { return };
    app.refresh_cache();
    let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let rect = resp.rect;
    let painter = painter.with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, theme::PAPER_BG);
    if app.paper_fit {
        app.paper_scale = (rect.width() / (l.paper_w as f32 * 1.08)).min(rect.height() / (l.paper_h as f32 * 1.12));
        app.paper_center = egui::pos2(l.paper_w as f32 / 2.0, l.paper_h as f32 / 2.0);
        app.paper_fit = false;
    }
    if resp.hovered() {
        let s = ui.input(|i| i.smooth_scroll_delta.y);
        if s != 0.0 {
            if let Some(h) = resp.hover_pos() {
                let before = egui::pos2(app.paper_center.x + (h.x - rect.center().x) / app.paper_scale, app.paper_center.y - (h.y - rect.center().y) / app.paper_scale);
                app.paper_scale = (app.paper_scale * (s * 0.0025).exp()).clamp(0.05, 60.0);
                let after = egui::pos2(app.paper_center.x + (h.x - rect.center().x) / app.paper_scale, app.paper_center.y - (h.y - rect.center().y) / app.paper_scale);
                app.paper_center += before - after;
            }
        }
    }
    if resp.dragged_by(egui::PointerButton::Middle) || resp.dragged_by(egui::PointerButton::Secondary) {
        let d = resp.drag_delta();
        app.paper_center += egui::vec2(-d.x / app.paper_scale, d.y / app.paper_scale);
    }
    if resp.double_clicked() {
        app.dialogs.layout.layout = Some(lid);
        app.dialogs.layout.open = true;
    }
    let (pc, s) = (app.paper_center, app.paper_scale);
    let to = |x: f64, y: f64| Pos2::new(rect.center().x + (x as f32 - pc.x) * s, rect.center().y - (y as f32 - pc.y) * s);
    let labels = app.doc.label_scales();
    if l.paper_space.is_some() {
        show_imported(app, &painter, rect, &l, &to, s, &labels);
        return;
    }
    // hoja con sombra
    let sheet = egui::Rect::from_two_pos(to(0.0, 0.0), to(l.paper_w, l.paper_h));
    painter.rect_filled(sheet.translate(egui::vec2(5.0, 5.0)), 0.0, Color32::from_black_alpha(90));
    painter.rect_filled(sheet, 0.0, Color32::WHITE);
    let black = Color32::from_rgb(20, 20, 20);
    let lw = (0.35 * s).clamp(0.6, 2.5);
    let thin = (0.18 * s).clamp(0.4, 1.4);
    // ventanas
    let mut vps: Vec<((f64, f64, f64, f64), f64, P2, String)> = vec![(l.viewport_mm(), l.scale, l.center, String::new())];
    vps.extend(l.viewports.iter().map(|v| ((v.x, v.y, v.w, v.h), v.scale, v.center, v.title.clone())));
    for (i, ((vx, vy, vw, vh), scale, center, title)) in vps.iter().enumerate() {
        let k = 1000.0 / scale;
        let (mw, mh) = (vw / k, vh / k);
        let win = BBox { min: P2::new(center.x - mw / 2.0, center.y - mh / 2.0), max: P2::new(center.x + mw / 2.0, center.y + mh / 2.0) };
        let vr = egui::Rect::from_two_pos(to(*vx, *vy), to(vx + vw, vy + vh));
        if i > 0 {
            painter.rect_filled(vr, 0.0, Color32::WHITE);
        }
        let vp = painter.with_clip_rect(vr.intersect(rect));
        let tp = |p: P2| to(vx + (p.x - win.min.x) * k, vy + (p.y - win.min.y) * k);
        let prims = app.prims_at(*scale);
        draw_prims(&vp, prims.iter(), &win, &tp, k, s, 0.0, &labels, false);
        painter.add(Shape::closed_line(vec![vr.left_top(), vr.right_top(), vr.right_bottom(), vr.left_bottom()], Stroke::new(lw, black)));
        if !title.is_empty() {
            painter.text(to(vx + vw / 2.0, vy - 3.0), egui::Align2::CENTER_TOP, format!("{}  ESC. 1:{:.0}", title, scale), egui::FontId::proportional((3.0 * s).clamp(6.0, 40.0)), black);
        }
    }
    // marco y cajetín
    let m = 10.0;
    painter.add(Shape::closed_line(vec![to(m, m), to(l.paper_w - m, m), to(l.paper_w - m, l.paper_h - m), to(m, l.paper_h - m)], Stroke::new(lw, black)));
    let (vx, _, vw, _) = l.viewport_mm();
    let sx = vx + vw;
    let sw = l.paper_w - m - sx;
    let t = &l.title;
    let rows: [(&str, String); 9] = [
        ("EMPRESA", t.company.clone()),
        ("PROYECTO", t.project.clone()),
        ("CONTENIDO", t.sheet_title.clone()),
        ("LOCALIZACIÓN", t.location.clone()),
        ("DIBUJÓ", t.drawn.clone()),
        ("REVISÓ", t.checked.clone()),
        ("FECHA", t.date.clone()),
        ("ESCALA", format!("1:{:.0}", l.scale)),
        ("PLANO", t.sheet_number.clone()),
    ];
    let rh = 14.0;
    let mut y = m;
    let fs = |mm: f64| egui::FontId::proportional(((mm * s as f64) as f32 * 1.38).clamp(4.0, 60.0));
    for (lbl, val) in rows.iter().rev() {
        let r = egui::Rect::from_two_pos(to(sx, y), to(sx + sw, y + rh));
        painter.add(Shape::closed_line(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], Stroke::new(thin, black)));
        painter.text(to(sx + 2.0, y + rh - 2.0), egui::Align2::LEFT_TOP, *lbl, fs(1.8), Color32::from_gray(110));
        painter.text(to(sx + 2.0, y + 6.0), egui::Align2::LEFT_TOP, val, fs(2.8), black);
        y += rh;
    }
    painter.text(to(sx + 2.0, y + 7.0), egui::Align2::LEFT_TOP, &app.doc.settings.coordinate_system, fs(2.0), black);
    // norte
    let (nx, ny) = (sx + sw / 2.0, l.paper_h - 25.0);
    painter.add(Shape::convex_polygon(vec![to(nx, ny + 10.0), to(nx - 4.0, ny - 4.0), to(nx, ny)], black, Stroke::NONE));
    painter.add(Shape::closed_line(vec![to(nx, ny + 10.0), to(nx + 4.0, ny - 4.0), to(nx, ny)], Stroke::new(thin, black)));
    painter.text(to(nx, ny + 16.0), egui::Align2::CENTER_TOP, "N", fs(3.5), black);
    painter.text(rect.left_top() + egui::vec2(10.0, 8.0), egui::Align2::LEFT_TOP, format!("{}  ·  {}  ·  Escala 1:{:.0}  ·  doble clic para editar", l.name, l.paper, l.scale), egui::FontId::proportional(12.5), theme::TEXT);
}

/// Dibuja primitivas con una transformación modelo→pantalla (k = mm de papel por unidad, s = px por mm).
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn draw_prims<'a>(vp: &egui::Painter, prims: impl IntoIterator<Item = &'a cota_core::cad::Prim>, win: &BBox, tp: &dyn Fn(P2) -> Pos2, k: f64, s: f32, rot_off: f64, labels: &std::collections::HashMap<String, f64>, paper_entities: bool) {
    let mut mesh = egui::Mesh::default();
    for pr in prims {
        if !pr.bbox().intersects(win) {
            continue;
        }
        let c = paper_col(pr.color);
        match &pr.kind {
            PrimKind::Poly { pts, closed } => {
                let v: Vec<Pos2> = pts.iter().map(|q| tp(*q)).collect();
                let w = if paper_entities { 0.8 } else { (pr.width * 0.5).max(0.5) };
                let st = Stroke::new(w, c);
                if *closed {
                    vp.add(Shape::closed_line(v, st));
                } else {
                    vp.add(Shape::line(v, st));
                }
            }
            PrimKind::Image { path, quad } => crate::textures::paint(vp, path, quad.map(tp), None),
            PrimKind::Tri { pts } => {
                let b = mesh.vertices.len() as u32;
                for q in pts {
                    mesh.colored_vertex(tp(*q), theme::rgb(pr.color).linear_multiply(0.7));
                }
                mesh.add_triangle(b, b + 1, b + 2);
            }
            PrimKind::Circle { c: cc, r } => {
                vp.add(Shape::circle_stroke(tp(*cc), ((*r * k) as f32 * s).max(1.0), Stroke::new(0.7, c)));
            }
            PrimKind::Marker { p } => {
                let q = tp(*p);
                vp.line_segment([q + egui::vec2(-2.0, -2.0), q + egui::vec2(2.0, 2.0)], Stroke::new(0.7, c));
                vp.line_segment([q + egui::vec2(-2.0, 2.0), q + egui::vec2(2.0, -2.0)], Stroke::new(0.7, c));
            }
            PrimKind::Text { p, h, rot, s: txt, align } => {
                let (hmm, ang, al) = cota_core::project::label_text(*h, k, *rot + rot_off, *align, labels.get(&pr.layer).copied());
                let px = hmm as f32 * s * 1.38;
                if px >= 3.5 && px < 400.0 {
                    let galley = vp.layout_no_wrap(txt.clone(), egui::FontId::proportional(px), c);
                    let w = galley.size().x;
                    let dx = match al {
                        Align::Left => 0.0,
                        Align::Center => -w / 2.0,
                        Align::Right => -w,
                    };
                    let ang = -(ang as f32);
                    let (sn, cs) = ang.sin_cos();
                    let oy = -px * 0.8;
                    let pos = tp(*p) + egui::vec2(dx * cs - oy * sn, dx * sn + oy * cs);
                    vp.add(Shape::Text(egui::epaint::TextShape::new(pos, galley, c).with_angle(ang)));
                } else if px >= 1.0 && px < 3.5 {
                    // texto diminuto: una raya gris para no saturar
                    let q = tp(*p);
                    let len = txt.chars().count() as f32 * px * 0.6;
                    let ang = -(ang as f32);
                    vp.line_segment([q, q + egui::vec2(len * ang.cos(), len * ang.sin())], Stroke::new(px * 0.5, c.linear_multiply(0.5)));
                }
            }
        }
    }
    if !mesh.vertices.is_empty() {
        vp.add(Shape::mesh(mesh));
    }
}

/// Presentación importada de un DWG/DXF: hoja, cajetín y ventanas tal como vienen del archivo.
fn show_imported(app: &mut App, painter: &egui::Painter, rect: egui::Rect, l: &cota_core::project::Layout, to: &dyn Fn(f64, f64) -> Pos2, s: f32, labels: &std::collections::HashMap<String, f64>) {
    let ps = l.paper_space.as_ref().unwrap();
    let prims = app.prims_at(ps.viewports.first().map(|v| v.scale_den()).unwrap_or(0.0));
    let sheet = egui::Rect::from_two_pos(to(0.0, 0.0), to(l.paper_w, l.paper_h));
    painter.rect_filled(sheet.translate(egui::vec2(5.0, 5.0)), 0.0, Color32::from_black_alpha(90));
    painter.rect_filled(sheet, 0.0, Color32::WHITE);
    for v in &ps.viewports {
        let vr = egui::Rect::from_two_pos(to(v.center.x - v.w / 2.0, v.center.y - v.h / 2.0), to(v.center.x + v.w / 2.0, v.center.y + v.h / 2.0));
        let vpp = painter.with_clip_rect(vr.intersect(rect));
        let tp = |p: P2| {
            let q = v.to_paper(p);
            to(q.x, q.y)
        };
        draw_prims(&vpp, prims.iter().filter(|p| v.show.admits(p)), &v.model_window(), &tp, v.k(), s, v.twist, labels, false);
    }
    let paper = app.doc.paper_prims(l);
    let all = BBox { min: P2::new(-1e9, -1e9), max: P2::new(1e9, 1e9) };
    draw_prims(painter, &paper, &all, &|p: P2| to(p.x, p.y), 1.0, s, 0.0, &Default::default(), true);
    let scales: Vec<String> = ps.viewports.iter().map(|v| format!("1:{:.0}", v.scale_den())).collect();
    painter.text(rect.left_top() + egui::vec2(10.0, 8.0), egui::Align2::LEFT_TOP, format!("{}  ·  {}  ·  ventanas {}{}", l.name, l.paper, if scales.is_empty() { "—".into() } else { scales.join(", ") }, if l.paper.ends_with("(importado)") { "  ·  importada del DWG" } else { "" }), egui::FontId::proportional(12.5), theme::TEXT);
}

impl App {
    /// Dibujo con los rótulos al tamaño de una ventana 1:`scale`, igual que saldrá en el PDF.
    pub fn prims_at(&mut self, scale: f64) -> std::sync::Arc<Vec<cota_core::cad::Prim>> {
        self.paper_cache.retain(|c| c.0 == self.rev);
        if let Some(c) = self.paper_cache.iter().find(|c| (c.1 - scale).abs() < 1e-6) {
            return c.2.clone();
        }
        let p = std::sync::Arc::new(self.doc.render_at(scale));
        // unas pocas escalas a la vez: una hoja puede tener ventanas distintas
        if self.paper_cache.len() >= 4 {
            self.paper_cache.remove(0);
        }
        self.paper_cache.push((self.rev, scale, p.clone()));
        p
    }
}
