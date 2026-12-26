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

fn draw_prim(painter: &egui::Painter, xf: &Xf, pr: &cota_core::cad::Prim, selected: bool, hovered: bool) {
    let col = if selected {
        theme::SELECT
    } else if hovered {
        theme::rgb(pr.color).lerp_to_gamma(Color32::WHITE, 0.35)
    } else {
        theme::rgb(pr.color)
    };
    let w = if selected { pr.width + 1.2 } else if hovered { pr.width + 1.6 } else { pr.width };
    match &pr.kind {
        PrimKind::Poly { pts, closed } => {
            if pts.len() < 2 {
                return;
            }
            let sp: Vec<Pos2> = pts.iter().map(|p| xf.to_screen(*p)).collect();
            if *closed {
                painter.add(Shape::closed_line(sp, Stroke::new(w, col)));
            } else {
                painter.add(Shape::line(sp, Stroke::new(w, col)));
            }
        }
        PrimKind::Tri { .. } => {}
        PrimKind::Image { path, quad } => crate::textures::paint(painter, path, quad.map(|q| xf.to_screen(q)), (selected || hovered).then_some(col)),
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
        PrimKind::Text { p, h, rot, s, align } => draw_text(painter, xf, *p, *h, *rot, s, *align, col),
    }
}

/// Punto y objeto de cada pinzamiento de la selección.
fn grips_of(app: &App) -> Vec<(ObjRef, usize, P2)> {
    let mut out = Vec::new();
    for o in app.selection.iter().take(200) {
        let v: Vec<P2> = match o {
            ObjRef::Entity(id) => app.scene.ent.get(id).and_then(|i| app.doc.entities.get(*i)).map(|e| cota_core::edit::grips(&e.geom)).unwrap_or_default(),
            ObjRef::Tag(id) => app.doc.tags.iter().find(|t| t.id == *id).map(|t| vec![t.text, t.at]).unwrap_or_default(),
            ObjRef::Alignment(id) => app.doc.alignment(*id).map(|a| a.pis.iter().map(|p| p.p).collect()).unwrap_or_default(),
            ObjRef::Point(n) => app.doc.points.iter().find(|p| p.number == *n).map(|p| vec![p.xy()]).unwrap_or_default(),
            ObjRef::Structure(n, s) => app.doc.pipe_networks.iter().find(|x| x.id == *n).and_then(|x| x.structure(*s)).map(|s| vec![s.p]).unwrap_or_default(),
            ObjRef::PNode(n, s) => app.doc.pressure_networks.iter().find(|x| x.id == *n).and_then(|x| x.node(*s)).map(|s| vec![s.p]).unwrap_or_default(),
            ObjRef::ProfileView(id) => app.doc.profile_views.iter().find(|v| v.id == *id).map(|v| vec![v.origin]).unwrap_or_default(),
            ObjRef::SectionView(id) => app.doc.section_views.iter().find(|v| v.id == *id).map(|v| vec![v.origin]).unwrap_or_default(),
            _ => vec![],
        };
        out.extend(v.into_iter().take(300).enumerate().map(|(i, p)| (*o, i, p)));
        if out.len() > 1000 {
            break;
        }
    }
    out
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
    if app.view3d.open {
        crate::view3d::show(app, ui);
        return;
    }
    app.refresh_cache();
    let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let rect = resp.rect;
    // si el lienzo cambia de tamaño justo después de encuadrar (al abrir, los paneles aún se acomodan), se
    // vuelve a encuadrar mientras el usuario no haya tocado la vista
    app.fitted = app.fitted.take().filter(|f| f.2 == app.view.center && f.3 == app.view.scale);
    let refit = app.fitted.as_ref().filter(|f| f.1 != rect).map(|f| f.0);
    if let Some(b) = app.zoom_request.take().or(refit) {
        let w = b.width().max(1.0);
        let h = b.height().max(1.0);
        app.view.center = b.center();
        app.view.scale = ((rect.width() as f64 / w).min(rect.height() as f64 / h) * 0.92).clamp(1e-4, 1e5);
        app.fitted = Some((b, rect, app.view.center, app.view.scale));
        ui.ctx().request_repaint();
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

    let map_ok = crate::basemap::paint(app, &painter, &xf);
    // cuadrícula
    if app.grid && app.doc.basemap.is_none() {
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

    let sel: std::collections::HashSet<ObjRef> = app.selection.iter().copied().collect();
    let hov = app.hovered;
    let vis = app.scene.query(&wr);
    // en dibujos grandes, una sola malla que se reutiliza mientras no cambie la vista
    let fast = vis.len() > 12_000;
    // las fotos van debajo de todo, también de los rellenos
    let n_img = vis.iter().take_while(|i| matches!(app.prims[**i as usize].kind, PrimKind::Image { .. })).count();
    for pr in vis[..n_img].iter().map(|i| &app.prims[*i as usize]) {
        let s = pr.owner.map(|o| sel.contains(&o)).unwrap_or(false);
        draw_prim(&painter, &xf, pr, s, false);
    }
    let vis = &vis[n_img..];
    if fast {
        let (mesh, texts) = app.scene.big_mesh(&app.prims, &xf, vis);
        painter.add(Shape::Mesh(mesh));
        for i in texts {
            draw_prim(&painter, &xf, &app.prims[i as usize], false, false);
        }
        // lo designado y lo que está bajo el cursor se dibuja encima
        if !sel.is_empty() || hov.is_some() {
            for pr in vis.iter().map(|i| &app.prims[*i as usize]).filter(|p| p.owner.map(|o| sel.contains(&o) || Some(o) == hov).unwrap_or(false)).take(30_000) {
                let s = pr.owner.map(|o| sel.contains(&o)).unwrap_or(false);
                draw_prim(&painter, &xf, pr, s, !s);
            }
        }
    } else {
        // primero los rellenos, en una sola malla
        let mut mesh = egui::Mesh::default();
        for pr in vis.iter().map(|i| &app.prims[*i as usize]) {
            if let PrimKind::Tri { pts } = &pr.kind {
                let on = pr.owner.map(|o| sel.contains(&o)).unwrap_or(false);
                let c = if on { theme::SELECT } else { theme::rgb(pr.color) }.linear_multiply(0.75);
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
        for pr in vis.iter().map(|i| &app.prims[*i as usize]) {
            let s = pr.owner.map(|o| sel.contains(&o)).unwrap_or(false);
            draw_prim(&painter, &xf, pr, s, pr.owner.is_some() && pr.owner == hov && !s);
        }
    }

    // ratón
    let hover = resp.hover_pos();
    app.mouse_world = hover.map(|h| xf.to_world(h));
    app.snap_point = None;
    let mut cursor_world = app.mouse_world;
    let needs_point = app.tool != Tool::Select && !app.tool.picks_object();
    if let (Some(m), true) = (app.mouse_world, app.snap && (needs_point || app.grip.is_some())) {
        let skip = app.grip.map(|g| g.0);
        if let Some((p, k)) = crate::snap::find(app, m, 10.0 / xf.scale, last_point(&app.tool), skip) {
            app.snap_point = Some(p);
            app.snap_kind = Some(k);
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
        crate::snap::paint(&painter, s, app.snap_kind.unwrap_or(crate::snap::Kind::End));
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
        (true, Some(m)) if app.grip.is_none() => pick_at(app, m, 6.0 / xf.scale),
        _ => None,
    };

    // arrastre con el botón izquierdo: mover un pinzamiento o designar por ventana. El punto donde se apretó
    // se guarda aquí porque egui ya lo ha olvidado en el cuadro en que se suelta el botón.
    if app.tool == Tool::Select && resp.drag_started_by(egui::PointerButton::Primary) {
        app.press = ui.input(|i| i.pointer.press_origin()).or(hover);
        if let Some(p) = app.press {
            app.grip = grips_of(app).into_iter().map(|g| (xf.to_screen(g.2).distance(p), g)).filter(|g| g.0 <= 9.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|g| (g.1 .0, g.1 .1));
        }
    }
    if let (Some((o, i)), Some(c)) = (app.grip, cursor_world) {
        // vista previa de cómo queda
        if let ObjRef::Entity(id) = o {
            if let Some(mut e) = app.scene.ent.get(&id).and_then(|i| app.doc.entities.get(*i)).cloned() {
                cota_core::edit::move_grip(&mut e.geom, i, c);
                for pr in cota_core::cad::entity_prims(&e, 7) {
                    draw_prim(&painter, &xf, &pr, true, false);
                }
            }
        } else if let ObjRef::Alignment(id) = o {
            if let Some(mut a) = app.doc.alignment(id).cloned() {
                if let Some(pi) = a.pis.get_mut(i) {
                    pi.p = c;
                }
                painter.add(Shape::line(a.polyline(2.0).iter().map(|p| xf.to_screen(*p)).collect(), Stroke::new(2.0, theme::SELECT)));
            }
        }
        let r = egui::Rect::from_center_size(xf.to_screen(c), egui::vec2(9.0, 9.0));
        painter.rect_filled(r, 0.0, theme::ERROR);
        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            app.press = None;
            app.drop_grip(c);
        }
    } else if let (Tool::Select, Some(start), Some(now)) = (&app.tool, app.press, hover.or(ui.input(|i| i.pointer.latest_pos()))) {
        let now = now.clamp(rect.min, rect.max);
        let crossing = now.x < start.x;
        if resp.dragged_by(egui::PointerButton::Primary) {
            let r = egui::Rect::from_two_pos(start, now);
            let col = if crossing { Color32::from_rgba_unmultiplied(80, 200, 120, 40) } else { Color32::from_rgba_unmultiplied(80, 140, 230, 40) };
            painter.rect_filled(r, 0.0, col);
            let bc = if crossing { Color32::from_rgb(90, 210, 120) } else { Color32::from_rgb(90, 150, 240) };
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            if crossing {
                for w2 in pts.windows(2) {
                    painter.extend(Shape::dashed_line(&[w2[0], w2[1]], Stroke::new(1.0, bc), 6.0, 4.0));
                }
            } else {
                painter.add(Shape::line(pts.to_vec(), Stroke::new(1.0, bc)));
            }
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            app.press = None;
            let wb = BBox::from_points([xf.to_world(start), xf.to_world(now)]);
            let shift = ui.input(|i| i.modifiers.shift);
            app.select_window(&wb, crossing, shift);
        }
    }

    // clics
    if resp.clicked_by(egui::PointerButton::Primary) {
        if let Some(c) = cursor_world {
            if app.tool == Tool::Select {
                let tol = 6.0 / xf.scale;
                let hit = pick_at(app, c, tol);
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
    crate::basemap::credits(app, &painter, rect);
    overlays(app, ui, &painter, rect, &xf);
    crate::basemap::bar(app, ui, rect, map_ok);
    app.start_screen(ui, rect);
}

/// Objeto bajo el cursor.
fn pick_at(app: &App, m: P2, tol: f64) -> Option<ObjRef> {
    let win = BBox { min: P2::new(m.x - tol, m.y - tol), max: P2::new(m.x + tol, m.y + tol) };
    cota_core::project::pick(app.scene.query(&win).into_iter().map(|i| &app.prims[i as usize]), m, tol)
}

/// Pinzamientos azules sobre los objetos seleccionados.
fn draw_grips(app: &App, painter: &egui::Painter, xf: &Xf) {
    let mouse = app.mouse_world.map(|m| xf.to_screen(m));
    for (_, _, p) in grips_of(app) {
        let s = xf.to_screen(p);
        if !xf.rect.contains(s) {
            continue;
        }
        let near = app.tool == Tool::Select && mouse.map(|m| m.distance(s) <= 9.0).unwrap_or(false);
        let r = egui::Rect::from_center_size(s, egui::vec2(8.0, 8.0));
        painter.rect_filled(r, 0.0, if near { theme::WARN } else { theme::GRIP });
        painter.add(Shape::closed_line(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], Stroke::new(1.0, Color32::from_rgb(200, 225, 255))));
    }
}

/// ¿La primitiva toca de verdad el rectángulo?
fn touches(pr: &cota_core::cad::Prim, r: &BBox) -> bool {
    let seg = |a: P2, b: P2| {
        // recorte de Liang–Barsky
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (p, q) in [(a.x - b.x, a.x - r.min.x), (b.x - a.x, r.max.x - a.x), (a.y - b.y, a.y - r.min.y), (b.y - a.y, r.max.y - a.y)] {
            if p == 0.0 {
                if q < 0.0 {
                    return false;
                }
            } else if p < 0.0 {
                t0 = t0.max(q / p);
            } else {
                t1 = t1.min(q / p);
            }
        }
        t0 <= t1
    };
    match &pr.kind {
        PrimKind::Poly { pts, closed } => pts.windows(2).any(|w| seg(w[0], w[1])) || (*closed && pts.len() > 2 && seg(pts[pts.len() - 1], pts[0])),
        PrimKind::Circle { c, r: rad } => {
            let n = c.dist(P2::new(c.x.clamp(r.min.x, r.max.x), c.y.clamp(r.min.y, r.max.y)));
            let f = [r.min, r.max, P2::new(r.min.x, r.max.y), P2::new(r.max.x, r.min.y)].iter().map(|p| p.dist(*c)).fold(0.0, f64::max);
            n <= *rad && f >= *rad
        }
        PrimKind::Marker { p } => r.contains(*p),
        PrimKind::Text { .. } => pr.bbox().intersects(r),
        PrimKind::Image { quad, .. } => (0..4).any(|i| seg(quad[i], quad[(i + 1) % 4])) || cota_core::geom::point_in_polygon(r.center(), quad),
        PrimKind::Tri { pts } => (0..3).any(|i| seg(pts[i], pts[(i + 1) % 3])) || cota_core::geom::point_in_polygon(r.center(), pts),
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
        (crate::icons::Icon::View3d, "Vista 3D", 3),
        (crate::icons::Icon::Satellite, "Foto satelital de fondo", 4),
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
                3 => app.show_3d(),
                4 => app.map_command(&[]),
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
        Tool::Mirror(p) | Tool::Ellipse(p) | Tool::Spline(p) | Tool::Leader(p) => p.last().copied(),
        Tool::Stretch(p) if p.len() == 3 => p.last().copied(),
        Tool::AlignObjs(p) if p.len() % 2 == 1 => p.last().copied(),
        Tool::SplitParcel { pts, .. } if pts.len() == 2 => p_last(pts),
        _ => None,
    }
}
fn p_last(p: &[P2]) -> Option<P2> {
    p.last().copied()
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
                let sel: std::collections::HashSet<ObjRef> = app.selection.iter().copied().collect();
                {
                    for pr in app.prims.iter().filter(|p| p.owner.map(|o| sel.contains(&o)).unwrap_or(false)).take(5000) {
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
        Tool::Spline(p) if !p.is_empty() => {
            let v: Vec<P3> = p.iter().chain(std::iter::once(&c)).map(|q| q.with_z(0.0)).collect();
            painter.add(Shape::line(cota_core::edit::spline_through(&v, false, 10).iter().map(|q| xf.to_screen(q.xy())).collect(), st));
        }
        Tool::Leader(p) => chain(p, false),
        Tool::Ellipse(p) if p.len() == 1 => chain(p, false),
        Tool::Ellipse(p) if p.len() == 2 => {
            let o = c.sub(p[0]).cross(p[1].sub(p[0]).norm()).abs();
            if let Geometry::Polyline { pts, .. } = cota_core::edit::ellipse(p[0], p[1], o) {
                painter.add(Shape::closed_line(pts.iter().map(|q| xf.to_screen(*q)).collect(), st));
            }
        }
        Tool::Rect(p) | Tool::Cloud(p) | Tool::Stretch(p) if p.len() == 1 => {
            let a = p[0];
            painter.add(Shape::closed_line(vec![xf.to_screen(a), xf.to_screen(P2::new(c.x, a.y)), xf.to_screen(c), xf.to_screen(P2::new(a.x, c.y))], st));
        }
        Tool::Stretch(p) if p.len() == 3 => {
            let (win, d) = (BBox::from_points([p[0], p[1]]), c.sub(p[2]));
            for e in app.doc.entities.iter().filter(|e| e.bbox().intersects(&win)).take(400) {
                let mut e = e.clone();
                if cota_core::edit::stretch(&mut e.geom, &win, d) {
                    cota_core::cad::entity_prims(&e, 7).iter().for_each(|pr| draw_prim(painter, xf, pr, true, false));
                }
            }
        }
        Tool::AlignObjs(p) if p.len() % 2 == 1 => chain(&p[p.len() - 1..], false),
        Tool::SplitParcel { pts, .. } if pts.len() == 2 => chain(&pts[1..], false),
        Tool::PlaceBlock { name, scale, rot } => {
            if let Some(d) = app.doc.block(name).filter(|d| d.total() < 20_000) {
                let i = cota_core::cad::Insert { name: name.clone(), p: c, sx: scale[0], sy: scale[1], sz: scale[2], rot: *rot, attribs: vec![], def: Some(d.clone()) };
                let e = cota_core::cad::Entity::new(0, "0", None, Geometry::Insert(Box::new(i)));
                cota_core::cad::entity_prims(&e, 7).iter().for_each(|pr| draw_prim(painter, xf, pr, true, false));
            }
        }
        Tool::Tag { at: Some(a), .. } => chain(&[*a], false),
        Tool::PlaceTable((t, rows)) => {
            for g in cota_core::parcels::table(t, rows, c, app.doc.settings.th()) {
                if let Geometry::Line { a, b } = g {
                    painter.line_segment([xf.to_screen(a.xy()), xf.to_screen(b.xy())], st);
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
        if matches!(tool, Tool::Hatch | Tool::Ellipse(_) | Tool::Spline(_) | Tool::Leader(_) | Tool::Cloud(_) | Tool::Chamfer { .. } | Tool::Stretch(_) | Tool::AlignObjs(_) | Tool::Catchment | Tool::PlaceTable(_) | Tool::SplitParcel { .. } | Tool::PlaceBlock { .. } | Tool::JunctionCenter | Tool::MapPoint | Tool::Tag { .. }) {
            let keep = self.design_tool_point(&mut tool, p);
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
                    if let Some(g) = cota_core::edit::arc_3p(pts[0], pts[1], pts[2]) {
                        self.checkpoint();
                        self.doc.add_entity(g);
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
                t @ (Tool::Spline(_) | Tool::Leader(_)) => self.finish_design_tool(t),
                _ => {}
            }
        }
        self.info("Comando:");
    }

    /// Designa lo que toca la ventana (`crossing`) o lo que queda completamente dentro.
    pub fn select_window(&mut self, wb: &BBox, crossing: bool, add: bool) {
        use std::collections::{HashMap, HashSet};
        self.refresh_cache();
        let mut hit: Vec<ObjRef> = Vec::new();
        if crossing {
            let mut seen: HashSet<ObjRef> = HashSet::new();
            for i in self.scene.query(wb) {
                let pr = &self.prims[i as usize];
                let Some(o) = pr.owner else { continue };
                // la caja se toca, pero ¿el objeto? una diagonal larga tiene una caja enorme
                if !seen.contains(&o) && touches(pr, wb) {
                    seen.insert(o);
                    hit.push(o);
                }
            }
        } else {
            // dentro = todas sus primitivas dentro: se cuentan las de adentro y luego las totales
            let mut inside: HashMap<ObjRef, i64> = HashMap::new();
            for i in self.scene.query(wb) {
                let b = &self.scene.boxes[i as usize];
                if let (Some(o), true) = (self.prims[i as usize].owner, wb.contains(b.min) && wb.contains(b.max)) {
                    *inside.entry(o).or_insert_with(|| {
                        hit.push(o);
                        0
                    }) += 1;
                }
            }
            if !inside.is_empty() {
                for o in self.prims.iter().filter_map(|p| p.owner) {
                    if let Some(n) = inside.get_mut(&o) {
                        *n -= 1;
                    }
                }
                hit.retain(|o| inside[o] == 0);
            }
        }
        if !add {
            self.selection.clear();
        }
        let have: HashSet<ObjRef> = self.selection.iter().copied().collect();
        let n = hit.len();
        self.selection.extend(hit.into_iter().filter(|o| !have.contains(o)));
        self.info(format!("{} objetos seleccionados", n));
    }

    /// Aplica una transformación (giro `rot`, escala `k`) a todo lo designado y recalcula lo que depende de ello.
    pub fn transform_selection(&mut self, f: &dyn Fn(P2) -> P2, rot: f64, k: f64, copy: bool) -> usize {
        let sel = if copy { self.selection.clone() } else { self.editable() };
        if sel.is_empty() {
            self.warn("No hay objetos seleccionados");
            return 0;
        }
        self.checkpoint();
        let ents: std::collections::HashSet<u64> = sel.iter().filter_map(|o| if let ObjRef::Entity(i) = o { Some(*i) } else { None }).collect();
        let pts: std::collections::HashSet<u32> = sel.iter().filter_map(|o| if let ObjRef::Point(i) = o { Some(*i) } else { None }).collect();
        let mut n = 0;
        if copy {
            let mut new: Vec<cota_core::cad::Entity> = self.doc.entities.iter().filter(|e| ents.contains(&e.id)).cloned().collect();
            for e in &mut new {
                e.transform(f, rot, k);
                e.id = self.doc.new_id();
            }
            n = new.len();
            self.selection = new.iter().map(|e| ObjRef::Entity(e.id)).collect();
            self.doc.entities.extend(new);
            if n < sel.len() {
                self.info(format!("{} objetos de Civil no se copian: solo se copian entidades CAD", sel.len() - n));
            }
            self.changed();
            return n;
        }
        if !ents.is_empty() {
            for e in self.doc.entities.iter_mut().filter(|e| ents.contains(&e.id)) {
                e.transform(f, rot, k);
                n += 1;
            }
        }
        if !pts.is_empty() {
            for p in self.doc.points.iter_mut().filter(|p| pts.contains(&p.number)) {
                let q = f(p.xy());
                (p.easting, p.northing) = (q.x, q.y);
                n += 1;
            }
        }
        let (mut als, mut nets, mut pres) = (vec![], vec![], vec![]);
        for o in &sel {
            match *o {
                ObjRef::Alignment(id) => {
                    if let Some(a) = self.doc.alignments.iter_mut().find(|a| a.id == id) {
                        for pi in &mut a.pis {
                            pi.p = f(pi.p);
                            (pi.radius, pi.spiral_in, pi.spiral_out) = (pi.radius * k, pi.spiral_in * k, pi.spiral_out * k);
                        }
                        als.push(id);
                        n += 1;
                    }
                }
                ObjRef::ProfileView(id) => {
                    if let Some(v) = self.doc.profile_views.iter_mut().find(|v| v.id == id) {
                        v.origin = f(v.origin);
                        n += 1;
                    }
                }
                ObjRef::SectionView(id) => {
                    if let Some(v) = self.doc.section_views.iter_mut().find(|v| v.id == id) {
                        v.origin = f(v.origin);
                        n += 1;
                    }
                }
                ObjRef::Structure(nid, s) => {
                    if let Some(st) = self.doc.pipe_networks.iter_mut().find(|x| x.id == nid).and_then(|x| x.structures.iter_mut().find(|x| x.id == s)) {
                        st.p = f(st.p);
                        nets.push(nid);
                        n += 1;
                    }
                }
                ObjRef::PNode(nid, s) => {
                    if let Some(st) = self.doc.pressure_networks.iter_mut().find(|x| x.id == nid).and_then(|x| x.nodes.iter_mut().find(|x| x.id == s)) {
                        st.p = f(st.p);
                        pres.push(nid);
                        n += 1;
                    }
                }
                _ => {}
            }
        }
        // lo que depende de lo movido se recalcula: superficie ← puntos, perfil y corredor ← eje, tubos ← pozos
        let mut msgs = if pts.is_empty() { vec![] } else { self.doc.refresh_points() };
        for a in als {
            msgs.extend(self.doc.refresh_alignment(a));
        }
        nets.dedup();
        nets.into_iter().for_each(|n| self.doc.refresh_network(n));
        pres.dedup();
        pres.into_iter().for_each(|n| self.doc.refresh_pressure(n));
        msgs.into_iter().take(8).for_each(|m| self.warn(m));
        self.changed();
        n
    }

    pub fn move_selection(&mut self, d: P2, copy: bool) {
        let n = self.transform_selection(&|p| p.add(d), 0.0, 1.0, copy);
        if n > 0 {
            self.info(format!("{} objeto(s) {}", n, if copy { "copiados" } else { "movidos" }));
        }
    }

    pub fn rotate_selection(&mut self, base: P2, ang: f64) {
        let n = self.transform_selection(&|p| p.sub(base).rotate(ang).add(base), ang, 1.0, false);
        if n > 0 {
            self.info(format!("{} objeto(s) girados {:.3}°", n, ang.to_degrees()));
        }
    }

    pub fn scale_selection(&mut self, base: P2, f: f64) {
        if f <= 0.0 || !f.is_finite() {
            self.warn("Factor de escala inválido");
            return;
        }
        let n = self.transform_selection(&|p| p.sub(base).scale(f).add(base), 0.0, f, false);
        if n > 0 {
            self.info(format!("{} objeto(s) escalados ×{:.4}", n, f));
        }
    }

    /// Suelta el pinzamiento que se estaba arrastrando en `p`.
    pub fn drop_grip(&mut self, p: P2) {
        let Some((o, i)) = self.grip.take() else { return };
        let keep = std::mem::replace(&mut self.selection, vec![o]);
        let ok = !self.editable().is_empty();
        self.selection = keep;
        if !ok {
            return;
        }
        match o {
            ObjRef::Entity(id) => {
                self.checkpoint();
                if let Some(e) = self.doc.entities.iter_mut().find(|e| e.id == id) {
                    cota_core::edit::move_grip(&mut e.geom, i, p);
                }
                self.changed();
            }
            ObjRef::Tag(id) => {
                self.checkpoint();
                if let Some(t) = self.doc.tags.iter_mut().find(|t| t.id == id) {
                    // el texto se separa con su línea; el punto anotado lleva la etiqueta completa
                    if i == 0 {
                        t.text = p;
                    } else {
                        t.text = t.text.add(p.sub(t.at));
                        t.at = p;
                    }
                }
                self.changed();
            }
            ObjRef::Alignment(id) => {
                self.checkpoint();
                if let Some(pi) = self.doc.alignments.iter_mut().find(|a| a.id == id).and_then(|a| a.pis.get_mut(i)) {
                    pi.p = p;
                }
                for m in self.doc.refresh_alignment(id).into_iter().take(5) {
                    self.warn(m);
                }
                for m in self.doc.alignment(id).map(|a| a.check()).unwrap_or_default() {
                    self.warn(m);
                }
                self.changed();
            }
            _ => {
                // objetos de un solo punto: se mueven completos
                let from = grips_of(self).into_iter().find(|g| g.0 == o).map(|g| g.2);
                if let Some(q) = from {
                    let keep = std::mem::replace(&mut self.selection, vec![o]);
                    self.move_selection(p.sub(q), false);
                    self.selection = keep;
                }
            }
        }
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

