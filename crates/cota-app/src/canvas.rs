//! Lienzo de modelo: dibujo de primitivas, zoom/encuadre, selección, referencias y herramientas.
use crate::app::{App, Tool};
use crate::theme;
use cota_core::cad::{Align, Geometry, ObjRef, PrimKind};
use cota_core::geom::{station_text, BBox, P2, P3};
use cota_core::pipes::{NetworkKind, PipeNetwork, PressureNetwork};
use egui::{Color32, Pos2, Shape, Stroke};

pub struct Xf {
    pub rect: egui::Rect,
    pub center: P2,
    pub scale: f64,
}

impl Xf {
    pub fn to_screen(&self, p: P2) -> Pos2 {
        let c = self.rect.center();
        Pos2::new(c.x + ((p.x - self.center.x) * self.scale) as f32, c.y - ((p.y - self.center.y) * self.scale) as f32)
    }
    pub fn to_world(&self, s: Pos2) -> P2 {
        let c = self.rect.center();
        P2::new(self.center.x + (s.x - c.x) as f64 / self.scale, self.center.y - (s.y - c.y) as f64 / self.scale)
    }
    pub fn world_rect(&self) -> BBox {
        BBox::from_points([self.to_world(self.rect.left_top()), self.to_world(self.rect.right_bottom())])
    }
}

fn draw_text(painter: &egui::Painter, xf: &Xf, p: P2, h: f64, rot: f64, s: &str, align: Align, color: Color32) {
    let px = (h * xf.scale * 1.38) as f32;
    if px < 4.0 || px > 400.0 {
        return;
    }
    let galley = painter.layout_no_wrap(s.to_string(), egui::FontId::proportional(px), color);
    let w = galley.size().x;
    let dx = match align {
        Align::Left => 0.0,
        Align::Center => -w / 2.0,
        Align::Right => -w,
    };
    let ang = -(rot as f32);
    let (sn, cs) = ang.sin_cos();
    // desplazar desde la línea base al borde superior izquierdo de la caja
    let oy = -px * 0.80;
    let off = egui::vec2(dx * cs - oy * sn, dx * sn + oy * cs);
    let pos = xf.to_screen(p) + off;
    painter.add(Shape::Text(egui::epaint::TextShape::new(pos, galley, color).with_angle(ang)));
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    egui::Panel::bottom("layout_tabs").frame(egui::Frame::default().fill(theme::TABSTRIP).inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 2 })).show(ui, |ui| crate::paper::layout_tabs(app, ui));
    if let Some(lid) = app.active_layout {
        if app.doc.layouts.iter().any(|l| l.id == lid) {
            crate::paper::show(app, ui, lid);
            return;
        }
        app.active_layout = None;
    }
    app.refresh_cache();
    let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let rect = resp.rect;
    if let Some(b) = app.zoom_request.take() {
        let w = b.width().max(1.0);
        let h = b.height().max(1.0);
        app.view.center = b.center();
        app.view.scale = ((rect.width() as f64 / w).min(rect.height() as f64 / h) * 0.92).clamp(1e-4, 1e5);
    }
    // zoom con rueda
    if resp.hovered() {
        let (scroll, zoom_delta) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = if zoom_delta != 1.0 { zoom_delta as f64 } else { (scroll as f64 * 0.0025).exp() };
        if (factor - 1.0).abs() > 1e-6 {
            if let Some(hp) = resp.hover_pos() {
                let xf = Xf { rect, center: app.view.center, scale: app.view.scale };
                let before = xf.to_world(hp);
                app.view.scale = (app.view.scale * factor).clamp(1e-4, 1e5);
                let xf2 = Xf { rect, center: app.view.center, scale: app.view.scale };
                let after = xf2.to_world(hp);
                app.view.center = app.view.center.add(before.sub(after));
            }
        }
    }
    // encuadre con botón central o derecho arrastrando
    if resp.dragged_by(egui::PointerButton::Middle) || resp.dragged_by(egui::PointerButton::Secondary) {
        let d = resp.drag_delta();
        app.view.center = app.view.center.add(P2::new(-d.x as f64 / app.view.scale, d.y as f64 / app.view.scale));
    }
    let xf = Xf { rect, center: app.view.center, scale: app.view.scale };
    let painter = painter.with_clip_rect(rect);
    let wr = xf.world_rect();

    // cuadrícula
    if app.grid {
        let step = cota_core::project::nice_step(60.0 / xf.scale);
        let mut x = (wr.min.x / step).floor() * step;
        let gc = Color32::from_rgb(0x26, 0x2C, 0x34);
        while x <= wr.max.x {
            painter.line_segment([xf.to_screen(P2::new(x, wr.min.y)), xf.to_screen(P2::new(x, wr.max.y))], Stroke::new(1.0, gc));
            x += step;
        }
        let mut y = (wr.min.y / step).floor() * step;
        while y <= wr.max.y {
            painter.line_segment([xf.to_screen(P2::new(wr.min.x, y)), xf.to_screen(P2::new(wr.max.x, y))], Stroke::new(1.0, gc));
            y += step;
        }
    }

    // primitivas: primero los rellenos de análisis en una sola malla
    let mut mesh = egui::Mesh::default();
    for pr in &app.prims {
        if let PrimKind::Tri { pts } = &pr.kind {
            if !pr.bbox().intersects(&wr) {
                continue;
            }
            let c = theme::rgb(pr.color).linear_multiply(0.75);
            let base = mesh.vertices.len() as u32;
            for q in pts {
                mesh.colored_vertex(xf.to_screen(*q), c);
            }
            mesh.add_triangle(base, base + 1, base + 2);
        }
    }
    if !mesh.vertices.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
    let sel = &app.selection;
    let hov = app.hovered;
    for pr in &app.prims {
        if !pr.bbox().intersects(&wr) {
            continue;
        }
        let selected = pr.owner.map(|o| sel.contains(&o)).unwrap_or(false);
        let hovered = pr.owner.is_some() && pr.owner == hov && !selected;
        let col = if selected {
            theme::SELECT
        } else if hovered {
            theme::rgb(pr.color).gamma_multiply(1.0).lerp_to_gamma(Color32::WHITE, 0.35)
        } else {
            theme::rgb(pr.color)
        };
        let w = if selected { pr.width + 1.2 } else if hovered { pr.width + 1.6 } else { pr.width };
        match &pr.kind {
            PrimKind::Poly { pts, closed } => {
                if pts.len() < 2 {
                    continue;
                }
                let sp: Vec<Pos2> = pts.iter().map(|p| xf.to_screen(*p)).collect();
                if *closed {
                    painter.add(Shape::closed_line(sp, Stroke::new(w, col)));
                } else {
                    painter.add(Shape::line(sp, Stroke::new(w, col)));
                }
            }
            PrimKind::Tri { .. } => {}
            PrimKind::Circle { c, r } => {
                let rr = (*r * xf.scale) as f32;
                painter.add(Shape::circle_stroke(xf.to_screen(*c), rr.max(1.5), Stroke::new(w, col)));
            }
            PrimKind::Marker { p } => {
                let s = xf.to_screen(*p);
                let k = if selected { 5.0 } else { 3.5 };
                painter.line_segment([s + egui::vec2(-k, -k), s + egui::vec2(k, k)], Stroke::new(1.2, col));
                painter.line_segment([s + egui::vec2(-k, k), s + egui::vec2(k, -k)], Stroke::new(1.2, col));
            }
            PrimKind::Text { p, h, rot, s, align } => draw_text(&painter, &xf, *p, *h, *rot, s, *align, col),
        }
    }

    // ratón
    let hover = resp.hover_pos();
    app.mouse_world = hover.map(|h| xf.to_world(h));
    app.snap_point = None;
    let mut cursor_world = app.mouse_world;
    if let (Some(m), true) = (app.mouse_world, app.snap && app.tool != Tool::Select) {
        let tol = 10.0 / xf.scale;
        let mut best: Option<(f64, P2)> = None;
        let mut consider = |p: P2| {
            let d = p.dist(m);
            if d < tol && best.map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, p));
            }
        };
        for e in &app.doc.entities {
            if e.bbox().intersects(&wr) {
                for p in e.snap_points() {
                    consider(p);
                }
            }
        }
        for p in &app.doc.points {
            consider(p.xy());
        }
        for n in &app.doc.pipe_networks {
            for s in &n.structures {
                consider(s.p);
            }
        }
        for n in &app.doc.pressure_networks {
            for s in &n.nodes {
                consider(s.p);
            }
        }
        for a in &app.doc.alignments {
            for pi in &a.pis {
                consider(pi.p);
            }
        }
        if let Some((_, p)) = best {
            app.snap_point = Some(p);
            cursor_world = Some(p);
        }
    }
    // ortogonal
    if app.ortho {
        if let (Some(c), Some(last)) = (cursor_world, last_point(&app.tool)) {
            if app.snap_point.is_none() {
                let d = c.sub(last);
                cursor_world = Some(if d.x.abs() > d.y.abs() { P2::new(c.x, last.y) } else { P2::new(last.x, c.y) });
            }
        }
    }

    // vista previa de la herramienta
    if let Some(c) = cursor_world {
        draw_tool_preview(app, &painter, &xf, c);
    }
    if let Some(sp) = app.snap_point {
        let s = xf.to_screen(sp);
        painter.add(Shape::closed_line(vec![s + egui::vec2(-6.0, -6.0), s + egui::vec2(6.0, -6.0), s + egui::vec2(6.0, 6.0), s + egui::vec2(-6.0, 6.0)], Stroke::new(1.5, theme::WARN)));
    }
    // pinzamientos (grips) azules de la selección
    draw_grips(app, &painter, &xf);
    // cursor en cruz con caja de selección, como en un programa CAD
    if let Some(h) = hover {
        let over_overlay = h.x > rect.right() - 130.0 && h.y < rect.top() + 250.0;
        if !over_overlay {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            let c = Color32::from_white_alpha(150);
            painter.line_segment([Pos2::new(rect.left(), h.y), Pos2::new(rect.right(), h.y)], Stroke::new(0.7, c));
            painter.line_segment([Pos2::new(h.x, rect.top()), Pos2::new(h.x, rect.bottom())], Stroke::new(0.7, c));
            if app.tool == Tool::Select {
                let k = 5.0;
                painter.add(Shape::closed_line(vec![h + egui::vec2(-k, -k), h + egui::vec2(k, -k), h + egui::vec2(k, k), h + egui::vec2(-k, k)], Stroke::new(1.0, Color32::WHITE)));
            }
        }
    }
    // entrada dinámica: lo que se escribe aparece junto al cursor
    if let (Some(h), false) = (hover, app.cmd.is_empty()) {
        let g = painter.layout_no_wrap(app.cmd.clone(), egui::FontId::monospace(12.5), theme::TEXT);
        let r = egui::Rect::from_min_size(h + egui::vec2(18.0, 14.0), g.size() + egui::vec2(12.0, 6.0));
        painter.rect_filled(r, 3.0, Color32::from_rgb(0x2C, 0x5F, 0x9E));
        painter.galley(r.min + egui::vec2(6.0, 3.0), g, theme::TEXT);
    }
    // objeto bajo el cursor (resaltado previo)
    app.hovered = match (app.tool == Tool::Select, app.mouse_world) {
        (true, Some(m)) => cota_core::project::pick(&app.prims, m, 6.0 / xf.scale),
        _ => None,
    };

    // selección por ventana (arrastre con botón izquierdo en modo seleccionar)
    if app.tool == Tool::Select && resp.dragged_by(egui::PointerButton::Primary) {
        if let (Some(start), Some(now)) = (resp.interact_pointer_pos().map(|_| ui.input(|i| i.pointer.press_origin())).flatten(), hover) {
            let r = egui::Rect::from_two_pos(start, now);
            let crossing = now.x < start.x;
            let col = if crossing { Color32::from_rgba_unmultiplied(80, 200, 120, 40) } else { Color32::from_rgba_unmultiplied(80, 140, 230, 40) };
            painter.rect_filled(r, 0.0, col);
            let bc = if crossing { Color32::from_rgb(90, 210, 120) } else { Color32::from_rgb(90, 150, 240) };
            if crossing {
                let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                for w2 in pts.windows(2) {
                    painter.add(Shape::dashed_line(&[w2[0], w2[1]], Stroke::new(1.0, bc), 6.0, 4.0));
                }
            } else {
                painter.add(Shape::closed_line(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], Stroke::new(1.0, bc)));
            }
        }
    }
    if app.tool == Tool::Select && resp.drag_stopped_by(egui::PointerButton::Primary) {
        if let (Some(start), Some(now)) = (ui.input(|i| i.pointer.press_origin()), hover) {
            let crossing = now.x < start.x;
            let wb = BBox::from_points([xf.to_world(start), xf.to_world(now)]);
            let mut found: Vec<ObjRef> = Vec::new();
            for pr in &app.prims {
                let Some(o) = pr.owner else { continue };
                if matches!(pr.kind, PrimKind::Tri { .. }) || found.contains(&o) {
                    continue;
                }
                let b = pr.bbox();
                let hit = if crossing { b.intersects(&wb) } else { wb.contains(b.min) && wb.contains(b.max) };
                if hit {
                    found.push(o);
                }
            }
            // en modo ventana, solo objetos completamente contenidos: quitar los que tengan alguna primitiva fuera
            if !crossing {
                found.retain(|o| app.prims.iter().filter(|p| p.owner == Some(*o)).all(|p| {
                    let b = p.bbox();
                    wb.contains(b.min) && wb.contains(b.max)
                }));
            }
            if !ui.input(|i| i.modifiers.shift) {
                app.selection.clear();
            }
            let n = found.len();
            for o in found {
                if !app.selection.contains(&o) {
                    app.selection.push(o);
                }
            }
            app.info(format!("{} objetos seleccionados", n));
        }
    }

    // clics
    if resp.clicked_by(egui::PointerButton::Primary) {
        if let Some(c) = cursor_world {
            if app.tool == Tool::Select {
                let tol = 6.0 / xf.scale;
                let hit = cota_core::project::pick(&app.prims, c, tol);
                let shift = ui.input(|i| i.modifiers.shift);
                match hit {
                    Some(o) => {
                        if shift {
                            if let Some(i) = app.selection.iter().position(|x| *x == o) {
                                app.selection.remove(i);
                            } else {
                                app.selection.push(o);
                            }
                        } else {
                            app.selection = vec![o];
                        }
                    }
                    None => {
                        if !shift {
                            app.selection.clear();
                        }
                    }
                }
            } else {
                app.tool_point(c);
            }
        }
    }
    if resp.double_clicked_by(egui::PointerButton::Primary) && app.tool == Tool::Select {
        if let Some(o) = app.selection.first().copied() {
            crate::dialogs::open_editor_for(app, o);
        }
    }
    if resp.clicked_by(egui::PointerButton::Secondary) && app.tool != Tool::Select {
        app.finish_tool(true);
    }
    // indicador de herramienta
    if app.tool != Tool::Select {
        let g = painter.layout_no_wrap(format!("{} — {}", app.tool.name(), app.tool.prompt()), egui::FontId::proportional(12.5), theme::TEXT);
        let r = egui::Rect::from_min_size(rect.left_top() + egui::vec2(10.0, 10.0), g.size() + egui::vec2(16.0, 8.0));
        painter.rect_filled(r, 4.0, Color32::from_black_alpha(150));
        painter.galley(r.min + egui::vec2(8.0, 4.0), g, theme::TEXT);
    }
    overlays(app, ui, &painter, rect, &xf);
}

/// Pinzamientos azules sobre los objetos seleccionados.
fn draw_grips(app: &App, painter: &egui::Painter, xf: &Xf) {
    let mut pts: Vec<P2> = Vec::new();
    for o in &app.selection {
        match o {
            ObjRef::Entity(id) => {
                if let Some(e) = app.doc.entities.iter().find(|e| e.id == *id) {
                    pts.extend(e.snap_points().into_iter().take(60));
                }
            }
            ObjRef::Alignment(id) => {
                if let Some(a) = app.doc.alignment(*id) {
                    pts.extend(a.pis.iter().map(|p| p.p));
                }
            }
            ObjRef::Point(n) => {
                if let Some(p) = app.doc.points.iter().find(|p| p.number == *n) {
                    pts.push(p.xy());
                }
            }
            ObjRef::Structure(nid, sid) => {
                if let Some(s) = app.doc.pipe_networks.iter().find(|n| n.id == *nid).and_then(|n| n.structure(*sid)) {
                    pts.push(s.p);
                }
            }
            ObjRef::Pipe(nid, pid) => {
                if let Some(n) = app.doc.pipe_networks.iter().find(|n| n.id == *nid) {
                    if let Some(p) = n.pipes.iter().find(|p| p.id == *pid) {
                        for sid in [p.from, p.to] {
                            if let Some(s) = n.structure(sid) {
                                pts.push(s.p);
                            }
                        }
                    }
                }
            }
            ObjRef::PNode(nid, sid) => {
                if let Some(s) = app.doc.pressure_networks.iter().find(|n| n.id == *nid).and_then(|n| n.node(*sid)) {
                    pts.push(s.p);
                }
            }
            ObjRef::ProfileView(id) => {
                if let Some(v) = app.doc.profile_views.iter().find(|v| v.id == *id) {
                    pts.push(v.origin);
                }
            }
            ObjRef::SectionView(id) => {
                if let Some(v) = app.doc.section_views.iter().find(|v| v.id == *id) {
                    pts.push(v.origin);
                }
            }
            _ => {}
        }
        if pts.len() > 500 {
            break;
        }
    }
    for p in pts {
        let s = xf.to_screen(p);
        let r = egui::Rect::from_center_size(s, egui::vec2(8.0, 8.0));
        painter.rect_filled(r, 0.0, theme::GRIP);
        painter.add(Shape::closed_line(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], Stroke::new(1.0, Color32::from_rgb(200, 225, 255))));
    }
}

/// Icono del SCP, brújula con cubo de vista, barra de navegación y escala gráfica.
fn overlays(app: &mut App, ui: &mut egui::Ui, painter: &egui::Painter, rect: egui::Rect, xf: &Xf) {
    // icono del sistema de coordenadas (SCP)
    let o = rect.left_bottom() + egui::vec2(28.0, -30.0);
    let red = Color32::from_rgb(230, 70, 60);
    let green = Color32::from_rgb(90, 200, 80);
    painter.line_segment([o, o + egui::vec2(46.0, 0.0)], Stroke::new(2.0, red));
    painter.add(Shape::convex_polygon(vec![o + egui::vec2(54.0, 0.0), o + egui::vec2(44.0, -4.0), o + egui::vec2(44.0, 4.0)], red, Stroke::NONE));
    painter.line_segment([o, o + egui::vec2(0.0, -46.0)], Stroke::new(2.0, green));
    painter.add(Shape::convex_polygon(vec![o + egui::vec2(0.0, -54.0), o + egui::vec2(-4.0, -44.0), o + egui::vec2(4.0, -44.0)], green, Stroke::NONE));
    painter.rect_filled(egui::Rect::from_center_size(o, egui::vec2(7.0, 7.0)), 0.0, Color32::from_gray(200));
    painter.text(o + egui::vec2(58.0, 0.0), egui::Align2::LEFT_CENTER, "X", egui::FontId::proportional(11.0), red);
    painter.text(o + egui::vec2(0.0, -58.0), egui::Align2::CENTER_BOTTOM, "Y", egui::FontId::proportional(11.0), green);
    // escala gráfica
    let sb = cota_core::project::nice_step(120.0 / xf.scale);
    let px = (sb * xf.scale) as f32;
    let b = rect.left_bottom() + egui::vec2(100.0, -14.0);
    for i in 0..4 {
        let x0 = b.x + px / 4.0 * i as f32;
        let r = egui::Rect::from_min_size(egui::pos2(x0, b.y - 4.0), egui::vec2(px / 4.0, 4.0));
        if i % 2 == 0 {
            painter.rect_filled(r, 0.0, theme::MUTED);
        } else {
            painter.add(Shape::closed_line(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], Stroke::new(1.0, theme::MUTED)));
        }
    }
    painter.text(egui::pos2(b.x + px, b.y - 6.0), egui::Align2::CENTER_BOTTOM, format!("{} m", sb), egui::FontId::proportional(11.0), theme::MUTED);
    // brújula con cubo de vista
    let c = rect.right_top() + egui::vec2(-62.0, 64.0);
    let ring = 44.0;
    painter.circle_stroke(c, ring, Stroke::new(7.0, Color32::from_rgba_unmultiplied(120, 130, 145, 110)));
    for (txt, ang) in [("N", -90.0f32), ("E", 0.0), ("S", 90.0), ("O", 180.0)] {
        let a = ang.to_radians();
        let p = c + egui::vec2(a.cos(), a.sin()) * ring;
        painter.circle_filled(p, 8.0, Color32::from_rgb(0x3A, 0x42, 0x4F));
        painter.text(p, egui::Align2::CENTER_CENTER, txt, egui::FontId::proportional(11.0), if txt == "N" { theme::ERROR } else { theme::TEXT });
    }
    let cube = egui::Rect::from_center_size(c, egui::vec2(46.0, 46.0));
    let cube_resp = ui.interact(cube, ui.scope_id().with("viewcube"), egui::Sense::click());
    painter.rect_filled(cube, 3.0, if cube_resp.hovered() { Color32::from_rgb(0x9C, 0xC4, 0xEC) } else { Color32::from_rgb(0xD6, 0xDB, 0xE2) });
    painter.add(Shape::closed_line(vec![cube.left_top(), cube.right_top(), cube.right_bottom(), cube.left_bottom()], Stroke::new(1.0, Color32::from_gray(90))));
    painter.text(c, egui::Align2::CENTER_CENTER, "SUPERIOR", egui::FontId::proportional(9.5), Color32::from_gray(40));
    if cube_resp.on_hover_text("Vista en planta — clic: zoom extensión").clicked() {
        app.zoom_extents();
    }
    // barra de navegación
    let items = [
        (crate::icons::Icon::ZoomExtents, "Zoom extensión", 0),
        (crate::icons::Icon::ZoomWindow, "Zoom ventana", 1),
        (crate::icons::Icon::Pan, "Encuadre: arrastre con el botón central o derecho", 2),
        (crate::icons::Icon::View3d, "Visor 3D (órbita)", 3),
    ];
    let top = egui::pos2(rect.right() - 40.0, rect.top() + 130.0);
    let bar = egui::Rect::from_min_size(top, egui::vec2(30.0, 8.0 + items.len() as f32 * 28.0));
    painter.rect_filled(bar, 6.0, Color32::from_rgba_unmultiplied(0x3A, 0x42, 0x4F, 220));
    for (i, (ic, tip, act)) in items.iter().enumerate() {
        let r = egui::Rect::from_min_size(top + egui::vec2(3.0, 4.0 + i as f32 * 28.0), egui::vec2(24.0, 24.0));
        let resp = ui.interact(r, ui.scope_id().with(("navbar", i)), egui::Sense::click());
        if resp.hovered() {
            painter.rect_filled(r, 3.0, theme::HOVER);
        }
        crate::icons::paint(painter, r.shrink(3.0), *ic);
        if resp.on_hover_text(*tip).clicked() {
            match act {
                0 => app.zoom_extents(),
                1 => app.set_tool(Tool::ZoomWindow(None)),
                3 => app.view3d.open = true,
                _ => {}
            }
        }
    }
}

fn last_point(t: &Tool) -> Option<P2> {
    match t {
        Tool::Line(p) | Tool::Polyline(p) | Tool::Alignment(p) | Tool::Distance(p) | Tool::Area(p) | Tool::Dim(p) | Tool::Circle(p) | Tool::Arc(p) => p.last().copied(),
        Tool::Breakline { pts, .. } | Tool::Boundary { pts, .. } => pts.last().copied(),
        Tool::Move { base } | Tool::Copy { base } | Tool::Rotate { base } | Tool::Scale { base } => *base,
        Tool::Mirror(p) => p.last().copied(),
        _ => None,
    }
}

fn draw_tool_preview(app: &App, painter: &egui::Painter, xf: &Xf, c: P2) {
    let st = Stroke::new(1.2, theme::ACCENT);
    let chain = |pts: &[P2], closed: bool| {
        let mut v: Vec<Pos2> = pts.iter().map(|p| xf.to_screen(*p)).collect();
        v.push(xf.to_screen(c));
        if closed && pts.len() >= 2 {
            v.push(xf.to_screen(pts[0]));
        }
        if v.len() >= 2 {
            painter.add(Shape::line(v, st));
        }
    };
    match &app.tool {
        Tool::Line(p) | Tool::Polyline(p) | Tool::Distance(p) | Tool::Breakline { pts: p, .. } => chain(p, false),
        Tool::Area(p) | Tool::Boundary { pts: p, .. } => chain(p, true),
        Tool::Alignment(p) => {
            chain(p, false);
            for q in p {
                painter.circle_stroke(xf.to_screen(*q), 4.0, st);
            }
        }
        Tool::Circle(p) if p.len() == 1 => {
            painter.circle_stroke(xf.to_screen(p[0]), (p[0].dist(c) * xf.scale) as f32, st);
        }
        Tool::Arc(p) | Tool::Mirror(p) => chain(p, false),
        Tool::Scale { base: Some(b) } => {
            painter.line_segment([xf.to_screen(*b), xf.to_screen(c)], Stroke::new(1.0, theme::WARN));
        }
        Tool::Dim(p) => chain(p, false),
        Tool::Move { base: Some(b) } | Tool::Copy { base: Some(b) } | Tool::Rotate { base: Some(b) } => {
            painter.line_segment([xf.to_screen(*b), xf.to_screen(c)], Stroke::new(1.0, theme::WARN));
            if !matches!(app.tool, Tool::Rotate { .. }) {
                let d = c.sub(*b);
                for o in &app.selection {
                    for pr in app.prims.iter().filter(|p| p.owner == Some(*o)) {
                        if let PrimKind::Poly { pts, .. } = &pr.kind {
                            let v: Vec<Pos2> = pts.iter().map(|q| xf.to_screen(q.add(d))).collect();
                            painter.add(Shape::line(v, Stroke::new(1.0, theme::SELECT.linear_multiply(0.6))));
                        }
                    }
                }
            }
        }
        Tool::Structure { net, last: Some(l) } => {
            if let Some(n) = app.doc.pipe_networks.iter().find(|n| n.id == *net) {
                if let Some(s) = n.structure(*l) {
                    painter.line_segment([xf.to_screen(s.p), xf.to_screen(c)], st);
                }
            }
        }
        Tool::PressureNode { net, last: Some(l) } => {
            if let Some(n) = app.doc.pressure_networks.iter().find(|n| n.id == *net) {
                if let Some(s) = n.node(*l) {
                    painter.line_segment([xf.to_screen(s.p), xf.to_screen(c)], st);
                }
            }
        }
        Tool::ZoomWindow(Some(a)) => {
            painter.add(Shape::closed_line(
                vec![xf.to_screen(*a), xf.to_screen(P2::new(c.x, a.y)), xf.to_screen(c), xf.to_screen(P2::new(a.x, c.y))],
                st,
            ));
        }
        _ => {}
    }
}

impl App {
    pub fn ground_z(&self, p: P2) -> Option<f64> {
        self.doc.surfaces.iter().filter(|s| !s.name.starts_with("Rasante")).find_map(|s| s.tin.elevation_at(p))
    }

    /// Un punto (clic o coordenada escrita) para la herramienta activa.
    pub fn tool_point(&mut self, p: P2) {
        let mut tool = std::mem::replace(&mut self.tool, Tool::Select);
        if matches!(tool, Tool::Rect(_) | Tool::Polygon { .. } | Tool::Offset { .. } | Tool::Trim | Tool::Extend | Tool::Fillet { .. } | Tool::Break | Tool::ArrayPolar { .. } | Tool::IdPoint | Tool::Pan(_) | Tool::WaterDrop) {
            let keep = self.edit_tool_point(&mut tool, p);
            self.tool = if keep { tool } else { Tool::Select };
            if !keep {
                self.info("Comando:");
            }
            return;
        }
        let mut keep = true;
        match &mut tool {
            Tool::Select => keep = false,
            Tool::Line(pts) => {
                if let Some(last) = pts.last().copied() {
                    self.checkpoint();
                    self.doc.add_entity(Geometry::Line { a: last.with_z(0.0), b: p.with_z(0.0) });
                    self.changed();
                }
                pts.push(p);
            }
            Tool::Polyline(pts) | Tool::Alignment(pts) | Tool::Distance(pts) | Tool::Area(pts) => pts.push(p),
            Tool::Breakline { pts, .. } | Tool::Boundary { pts, .. } => pts.push(p),
            Tool::Circle(pts) => {
                if pts.is_empty() {
                    pts.push(p);
                } else {
                    let c = pts[0];
                    self.checkpoint();
                    self.doc.add_entity(Geometry::Circle { c, r: c.dist(p) });
                    self.changed();
                    keep = false;
                }
            }
            Tool::Arc(pts) => {
                pts.push(p);
                if pts.len() == 3 {
                    if let Some((c, r, a0, a1)) = arc_3p(pts[0], pts[1], pts[2]) {
                        self.checkpoint();
                        self.doc.add_entity(Geometry::Arc { c, r, a0, a1 });
                        self.changed();
                    } else {
                        self.warn("Los tres puntos son colineales");
                    }
                    keep = false;
                }
            }
            Tool::Text => {
                self.checkpoint();
                let t = self.text_value.clone();
                self.doc.add_entity(Geometry::Text { p, h: self.text_height, rot: 0.0, text: t });
                self.changed();
            }
            Tool::CadPoint => {
                self.checkpoint();
                let z = self.ground_z(p).unwrap_or(0.0);
                self.doc.add_entity(Geometry::Point { p: P3::new(p.x, p.y, z) });
                self.changed();
            }
            Tool::Dim(pts) => {
                pts.push(p);
                if pts.len() == 3 {
                    self.checkpoint();
                    self.doc.add_entity(Geometry::Dim { a: pts[0], b: pts[1], loc: pts[2], h: self.doc.settings.th() });
                    self.changed();
                    pts.clear();
                }
            }
            Tool::Move { base } | Tool::Copy { base } => {
                if let Some(b) = *base {
                    let copy = matches!(tool, Tool::Copy { .. });
                    self.move_selection(p.sub(b), copy);
                    keep = false;
                } else {
                    *base = Some(p);
                }
            }
            Tool::Rotate { base } => {
                if let Some(b) = *base {
                    let ang = (p.y - b.y).atan2(p.x - b.x);
                    self.rotate_selection(b, ang);
                    keep = false;
                } else {
                    *base = Some(p);
                }
            }
            Tool::Scale { base } => {
                if let Some(b) = *base {
                    let f = b.dist(p);
                    self.scale_selection(b, f);
                    keep = false;
                } else {
                    *base = Some(p);
                }
            }
            Tool::Mirror(pts) => {
                pts.push(p);
                if pts.len() == 2 {
                    let (a, b) = (pts[0], pts[1]);
                    self.mirror_selection(a, b);
                    keep = false;
                }
            }
            Tool::CogoPoint => {
                self.checkpoint();
                let z = self.ground_z(p).unwrap_or(self.cogo_elev);
                let n = self.doc.next_point_number();
                self.doc.add_points(vec![cota_core::points::CogoPoint { number: n, northing: p.y, easting: p.x, elevation: z, desc: self.cogo_desc.clone() }]);
                self.info(format!("Punto {} creado: N {:.3} E {:.3} Z {:.3}", n, p.y, p.x, z));
                self.changed();
            }
            Tool::Structure { net, last } => {
                self.checkpoint();
                let z = self.ground_z(p).unwrap_or(0.0);
                let kind = self.structure_kind;
                let d = self.pipe_diameter;
                let nid = *net;
                if let Some(n) = self.doc.pipe_networks.iter_mut().find(|n| n.id == nid) {
                    // ¿clic sobre un pozo existente? entonces conecta a él
                    let existing = n.structures.iter().find(|s| s.p.dist(p) < 0.01).map(|s| s.id);
                    let id = existing.unwrap_or_else(|| n.add_structure(p, z, kind));
                    if let Some(l) = *last {
                        if l != id {
                            n.add_pipe(l, id, d);
                        }
                    }
                    *last = Some(id);
                }
                self.doc.refresh_network(nid);
                self.changed();
            }
            Tool::PressureNode { net, last } => {
                self.checkpoint();
                let z = self.ground_z(p).unwrap_or(0.0);
                let kind = self.fitting_kind;
                let d = self.pipe_diameter;
                let nid = *net;
                if let Some(n) = self.doc.pressure_networks.iter_mut().find(|n| n.id == nid) {
                    let existing = n.nodes.iter().find(|s| s.p.dist(p) < 0.01).map(|s| s.id);
                    let id = existing.unwrap_or_else(|| n.add_node(p, z, kind));
                    if let Some(l) = *last {
                        if l != id {
                            n.add_pipe(l, id, d);
                        }
                    }
                    *last = Some(id);
                }
                self.changed();
            }
            Tool::SpotElevation => {
                let mut found = false;
                for s in &self.doc.surfaces {
                    if let Some(z) = s.tin.elevation_at(p) {
                        let (sl, dir) = s.tin.slope_at(p).unwrap_or((0.0, 0.0));
                        self.log.push((theme::ACCENT, format!("{}: E {:.3} N {:.3}  Cota {:.3}  Pendiente {:.2} % hacia {}", s.name, p.x, p.y, z, sl * 100.0, cota_core::geom::bearing_text(dir))));
                        found = true;
                    }
                }
                if !found {
                    self.warn("El punto está fuera de todas las superficies");
                }
            }
            Tool::StationOffset(aid) => {
                if let Some(a) = self.doc.alignment(*aid) {
                    match a.station_offset(p) {
                        Some((st, off)) => {
                            let msg = format!("{}: abscisa {}  desplazamiento {:.3} m {}", a.name, station_text(st), off.abs(), if off >= 0.0 { "derecha" } else { "izquierda" });
                            self.log.push((theme::ACCENT, msg));
                        }
                        None => self.warn("El punto no se proyecta sobre el alineamiento"),
                    }
                }
            }
            Tool::PlaceProfileView(aid) => {
                self.checkpoint();
                if let Some(id) = self.doc.create_profile_view(*aid, p) {
                    // incluir redes cercanas al alineamiento
                    let nets: Vec<u64> = self.doc.pipe_networks.iter().map(|n| n.id).collect();
                    let pres: Vec<u64> = self.doc.pressure_networks.iter().map(|n| n.id).collect();
                    let mut v = self.doc.profile_views.iter().find(|v| v.id == id).unwrap().clone();
                    v.pipe_network_ids = nets;
                    v.pressure_network_ids = pres;
                    self.doc.fit_profile_view(&mut v);
                    if let Some(x) = self.doc.profile_views.iter_mut().find(|x| x.id == id) {
                        *x = v;
                    }
                    self.info("Vista de perfil creada");
                }
                self.changed();
                keep = false;
            }
            Tool::PlaceSectionViews(gid) => {
                self.checkpoint();
                self.doc.create_section_views(*gid, p);
                self.changed();
                self.info("Vistas de sección creadas");
                keep = false;
            }
            Tool::ZoomWindow(a) => {
                if let Some(a0) = *a {
                    self.zoom_request = Some(BBox::from_points([a0, p]));
                    keep = false;
                } else {
                    *a = Some(p);
                }
            }
            _ => keep = false,
        }
        self.tool = if keep { tool } else { Tool::Select };
        if !keep {
            self.info("Comando:");
        }
    }

    /// Termina la herramienta (Enter / clic derecho). `commit` = crear lo pendiente.
    pub fn finish_tool(&mut self, commit: bool) {
        let tool = std::mem::replace(&mut self.tool, Tool::Select);
        if commit {
            match tool {
                Tool::Polyline(pts) if pts.len() >= 2 => {
                    self.checkpoint();
                    self.doc.add_entity(Geometry::Polyline { pts, closed: false, elevation: 0.0 });
                    self.changed();
                }
                Tool::Alignment(pts) if pts.len() >= 2 => {
                    self.checkpoint();
                    let n = self.doc.alignments.len() + 1;
                    let id = self.doc.create_alignment(&format!("Eje {}", n), &pts, self.alignment_radius);
                    let warns = self.doc.alignment(id).map(|a| a.check()).unwrap_or_default();
                    self.changed();
                    self.info(format!("Alineamiento «Eje {}» creado ({} PI). Edite radios en Vías > Editar alin.", n, pts.len()));
                    for w in warns {
                        self.warn(w);
                    }
                    self.dialogs.alignment.alignment = Some(id);
                }
                Tool::Breakline { surface, pts } if pts.len() >= 2 => {
                    self.checkpoint();
                    let p3: Vec<P3> = pts.iter().map(|p| P3::new(p.x, p.y, self.ground_z(*p).unwrap_or(0.0))).collect();
                    if let Some(s) = self.doc.surfaces.iter_mut().find(|s| s.id == surface) {
                        s.definition.breaklines.push(p3);
                    }
                    for m in self.doc.rebuild_surface(surface) {
                        self.warn(m);
                    }
                    self.changed();
                    self.info("Línea de quiebre agregada (cotas tomadas de la superficie)");
                }
                Tool::Boundary { surface, pts } if pts.len() >= 3 => {
                    self.checkpoint();
                    if let Some(s) = self.doc.surfaces.iter_mut().find(|s| s.id == surface) {
                        s.definition.boundary = Some(pts);
                    }
                    self.doc.rebuild_surface(surface);
                    self.changed();
                    self.info("Contorno aplicado a la superficie");
                }
                Tool::Distance(pts) if pts.len() >= 2 => {
                    let l = cota_core::geom::polyline_length(&pts);
                    let az = cota_core::geom::azimuth(pts[0], pts[pts.len() - 1]);
                    self.log.push((theme::ACCENT, format!("Distancia {:.3} m  (rumbo inicial–final {}, ΔE {:.3}, ΔN {:.3})", l, cota_core::geom::bearing_text(az), pts[pts.len() - 1].x - pts[0].x, pts[pts.len() - 1].y - pts[0].y)));
                }
                Tool::Area(pts) if pts.len() >= 3 => {
                    let a = cota_core::geom::polygon_area(&pts).abs();
                    let mut per = cota_core::geom::polyline_length(&pts);
                    per += pts[pts.len() - 1].dist(pts[0]);
                    self.log.push((theme::ACCENT, format!("Área {:.3} m² ({:.4} ha), perímetro {:.3} m", a, a / 10000.0, per)));
                }
                _ => {}
            }
        }
        self.info("Comando:");
    }

    pub fn move_selection(&mut self, d: P2, copy: bool) {
        if self.selection.is_empty() {
            self.warn("No hay objetos seleccionados");
            return;
        }
        self.checkpoint();
        let sel = self.selection.clone();
        let mut new_sel = vec![];
        for o in sel {
            match o {
                ObjRef::Entity(id) => {
                    if let Some(e) = self.doc.entities.iter().find(|e| e.id == id).cloned() {
                        let mut e2 = e.clone();
                        e2.transform(&|p| p.add(d), 0.0, 1.0);
                        if copy {
                            e2.id = self.doc.new_id();
                            new_sel.push(ObjRef::Entity(e2.id));
                            self.doc.entities.push(e2);
                        } else if let Some(x) = self.doc.entities.iter_mut().find(|e| e.id == id) {
                            *x = e2;
                        }
                    }
                }
                ObjRef::Point(n) if !copy => {
                    if let Some(p) = self.doc.points.iter_mut().find(|p| p.number == n) {
                        p.easting += d.x;
                        p.northing += d.y;
                    }
                }
                ObjRef::Alignment(id) if !copy => {
                    if let Some(a) = self.doc.alignments.iter_mut().find(|a| a.id == id) {
                        for pi in &mut a.pis {
                            pi.p = pi.p.add(d);
                        }
                    }
                }
                ObjRef::ProfileView(id) => {
                    if let Some(v) = self.doc.profile_views.iter_mut().find(|v| v.id == id) {
                        v.origin = v.origin.add(d);
                    }
                }
                ObjRef::SectionView(id) => {
                    if let Some(v) = self.doc.section_views.iter_mut().find(|v| v.id == id) {
                        v.origin = v.origin.add(d);
                    }
                }
                ObjRef::Structure(n, s) if !copy => {
                    if let Some(net) = self.doc.pipe_networks.iter_mut().find(|x| x.id == n) {
                        if let Some(st) = net.structures.iter_mut().find(|x| x.id == s) {
                            st.p = st.p.add(d);
                        }
                    }
                    self.doc.refresh_network(n);
                }
                ObjRef::PNode(n, s) if !copy => {
                    if let Some(net) = self.doc.pressure_networks.iter_mut().find(|x| x.id == n) {
                        if let Some(st) = net.nodes.iter_mut().find(|x| x.id == s) {
                            st.p = st.p.add(d);
                        }
                    }
                    self.doc.refresh_pressure(n);
                }
                _ => {}
            }
        }
        if copy {
            self.selection = new_sel;
        }
        self.changed();
        self.info(if copy { "Copiado" } else { "Movido" });
    }

    pub fn rotate_selection(&mut self, base: P2, ang: f64) {
        self.checkpoint();
        let rot = |p: P2| p.sub(base).rotate(ang).add(base);
        for o in self.selection.clone() {
            match o {
                ObjRef::Entity(id) => {
                    if let Some(e) = self.doc.entities.iter_mut().find(|e| e.id == id) {
                        e.transform(&rot, ang, 1.0);
                    }
                }
                ObjRef::Alignment(id) => {
                    if let Some(a) = self.doc.alignments.iter_mut().find(|a| a.id == id) {
                        for pi in &mut a.pis {
                            pi.p = rot(pi.p);
                        }
                    }
                }
                _ => {}
            }
        }
        self.changed();
        self.info(format!("Rotado {:.3}°", ang.to_degrees()));
    }

    pub fn scale_selection(&mut self, base: P2, f: f64) {
        if f <= 0.0 || !f.is_finite() {
            self.warn("Factor de escala inválido");
            return;
        }
        self.checkpoint();
        let sc = |p: P2| p.sub(base).scale(f).add(base);
        let mut n = 0;
        for o in self.selection.clone() {
            if let ObjRef::Entity(id) = o {
                if let Some(e) = self.doc.entities.iter_mut().find(|e| e.id == id) {
                    e.transform(&sc, 0.0, f);
                    n += 1;
                }
            }
        }
        self.changed();
        self.info(format!("{} entidades escaladas ×{:.4}", n, f));
    }

    /// Simetría: crea copias reflejadas de las entidades seleccionadas respecto al eje a–b.
    pub fn mirror_selection(&mut self, a: P2, b: P2) {
        let d = b.sub(a).norm();
        if d.len() < 1e-12 {
            return;
        }
        self.checkpoint();
        let th = d.y.atan2(d.x);
        let refl = |p: P2| {
            let v = p.sub(a);
            let t = v.dot(d);
            let proj = a.add(d.scale(t));
            proj.scale(2.0).sub(p)
        };
        let mut new_sel = vec![];
        for o in self.selection.clone() {
            let ObjRef::Entity(id) = o else { continue };
            let Some(mut e) = self.doc.entities.iter().find(|e| e.id == id).cloned() else { continue };
            e.transform(&refl, 0.0, 1.0);
            match &mut e.geom {
                Geometry::Arc { a0, a1, .. } => {
                    let (n0, n1) = (2.0 * th - *a1, 2.0 * th - *a0);
                    *a0 = n0;
                    *a1 = n1;
                }
                Geometry::Text { rot, p, h, text } => {
                    // el texto se mantiene legible: se refleja el punto y se ajusta el ángulo
                    let w = text.chars().count() as f64 * *h * 0.62;
                    let r2 = 2.0 * th - *rot;
                    *p = p.sub(P2::new(r2.cos(), r2.sin()).scale(w));
                    *rot = r2;
                }
                _ => {}
            }
            e.id = self.doc.new_id();
            new_sel.push(ObjRef::Entity(e.id));
            self.doc.entities.push(e);
        }
        self.selection = new_sel;
        self.changed();
        self.info("Simetría creada (los originales se conservan)");
    }

    pub fn new_gravity_network(&mut self, kind: NetworkKind) -> u64 {
        self.checkpoint();
        let id = self.doc.new_id();
        let n = self.doc.pipe_networks.len() + 1;
        let mut net = PipeNetwork::new(id, &format!("Red {} {}", kind.label(), n), kind);
        net.surface_id = self.doc.surfaces.iter().find(|s| !s.name.starts_with("Rasante")).map(|s| s.id);
        self.doc.pipe_networks.push(net);
        self.changed();
        id
    }

    pub fn new_pressure_network(&mut self) -> u64 {
        self.checkpoint();
        let id = self.doc.new_id();
        let n = self.doc.pressure_networks.len() + 1;
        let mut net = PressureNetwork::new(id, &format!("Acueducto {}", n));
        net.surface_id = self.doc.surfaces.iter().find(|s| !s.name.starts_with("Rasante")).map(|s| s.id);
        self.doc.pressure_networks.push(net);
        self.changed();
        id
    }
}

/// Arco por tres puntos: centro, radio y ángulos (antihorario de a0 a a1 pasando por el punto medio).
pub fn arc_3p(a: P2, b: P2, c: P2) -> Option<(P2, f64, f64, f64)> {
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() < 1e-12 {
        return None;
    }
    let ux = ((a.x * a.x + a.y * a.y) * (b.y - c.y) + (b.x * b.x + b.y * b.y) * (c.y - a.y) + (c.x * c.x + c.y * c.y) * (a.y - b.y)) / d;
    let uy = ((a.x * a.x + a.y * a.y) * (c.x - b.x) + (b.x * b.x + b.y * b.y) * (a.x - c.x) + (c.x * c.x + c.y * c.y) * (b.x - a.x)) / d;
    let cen = P2::new(ux, uy);
    let r = cen.dist(a);
    let ang = |p: P2| (p.y - cen.y).atan2(p.x - cen.x);
    let (aa, ab, ac) = (ang(a), ang(b), ang(c));
    let ccw = |from: f64, to: f64| cota_core::geom::norm_angle(to - from);
    // si b está en el barrido antihorario de a a c, el arco va a→c; si no, c→a
    if ccw(aa, ab) <= ccw(aa, ac) {
        Some((cen, r, aa, ac))
    } else {
        Some((cen, r, ac, aa))
    }
}
