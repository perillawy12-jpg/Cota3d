//! Vista 3D del proyecto completo, en su propia pestaña junto a Modelo.
use crate::app::App;
use crate::gl3d::{mul, Frame, Gpu, M4};
use crate::scene3d::{self, Model, Options};
use crate::theme;
use cota_core::cad::ObjRef;
use cota_core::geom::{P2, P3};
use egui::{Align2, Color32, FontId, Pos2, Shape, Stroke};
use std::sync::{Arc, Mutex};

pub struct View3d {
    pub open: bool,
    pub yaw: f32,
    pub pitch: f32,
    /// Alto de lo que se ve, en metros, a la distancia del punto de mira.
    pub span: f64,
    /// Punto de mira, relativo al origen del modelo y con la cota ya exagerada.
    pub target: [f64; 3],
    pub vexag: f32,
    pub persp: bool,
    pub point: f32,
    pub opts: Options,
    pub lift_layer: String,
    pub lift_h: f64,
    model: Option<Arc<Model>>,
    /// Con qué revisión del dibujo, opciones y archivos cargados se armó el modelo.
    built: Option<(u64, Options)>,
    /// Número del modelo armado y de la última selección, para saber qué falta subir a la tarjeta.
    id: u64,
    model_id: u64,
    sel: Option<(Vec<ObjRef>, u64, Arc<Model>)>,
    fit: bool,
    aim: Option<(f64, P2)>,
    gpu: Arc<Mutex<Shared>>,
    cursor: Option<P3>,
    asked: Option<(Pos2, bool)>,
    pub save_png: Option<std::path::PathBuf>,
}

#[derive(Default)]
struct Shared {
    gpu: Option<Gpu>,
    err: Option<String>,
    /// Píxel del que se quiere la profundidad, y la respuesta.
    ask: Option<(i32, i32)>,
    depth: Option<f32>,
    want_image: bool,
    image: Option<([usize; 2], Vec<u8>)>,
}

impl Default for View3d {
    fn default() -> Self {
        View3d {
            open: false,
            yaw: 0.785,
            pitch: 0.6155,
            span: 100.0,
            target: [0.0; 3],
            vexag: 1.0,
            persp: true,
            point: 2.0,
            opts: Options::default(),
            lift_layer: String::new(),
            lift_h: 6.0,
            model: None,
            built: None,
            id: 0,
            model_id: 0,
            sel: None,
            fit: true,
            aim: None,
            gpu: Default::default(),
            cursor: None,
            asked: None,
            save_png: None,
        }
    }
}

const FOV: f64 = 0.70;

impl View3d {
    /// Proyecto nuevo: se olvida lo armado, y se vuelve a encuadrar al mostrarla.
    pub fn reset(&mut self) {
        self.model = None;
        self.built = None;
        self.sel = None;
        self.cursor = None;
        self.fit = true;
        self.opts.lift.clear();
    }
    /// Mira un punto del terreno con cierto acercamiento (para documentación y pruebas).
    pub fn look(&mut self, yaw: f32, pitch: f32, span: f64, at: P2) {
        (self.yaw, self.pitch) = (yaw, pitch);
        self.aim = Some((span, at));
    }
    pub fn refit(&mut self) {
        self.fit = true;
    }
    fn dir(&self) -> [f64; 3] {
        let (sy, cy) = (self.yaw as f64).sin_cos();
        let (sp, cp) = (self.pitch as f64).sin_cos();
        // hacia el observador
        [-sy * cp, -cy * cp, sp]
    }
    /// Ejes derecha y arriba de la pantalla.
    fn axes(&self) -> ([f64; 3], [f64; 3]) {
        let (sy, cy) = (self.yaw as f64).sin_cos();
        let (sp, cp) = (self.pitch as f64).sin_cos();
        ([cy, -sy, 0.0], [sy * sp, cy * sp, cp])
    }
    fn dist(&self) -> f64 {
        self.span / 2.0 / (FOV / 2.0).tan()
    }
    /// Matriz de cámara para una zona de `aspect` = ancho/alto. `r` es el radio del modelo.
    fn matrix(&self, aspect: f64, r: f64) -> M4 {
        let (x, y) = self.axes();
        let z = self.dir();
        let d = self.dist();
        let t = self.target;
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let view: M4 = [
            x[0] as f32, y[0] as f32, z[0] as f32, 0.0, x[1] as f32, y[1] as f32, z[1] as f32, 0.0, x[2] as f32, y[2] as f32, z[2] as f32, 0.0,
            -dot(x, t) as f32, -dot(y, t) as f32, (-dot(z, t) - d) as f32, 1.0,
        ];
        let off = dot(t, t).sqrt();
        let proj: M4 = if self.persp {
            let far = d + r * 2.0 + off;
            let near = (d - r * 2.0 - off).max(far / 4000.0).min(d * 0.2).max(1e-3);
            let f = 1.0 / (FOV / 2.0).tan();
            [(f / aspect) as f32, 0.0, 0.0, 0.0, 0.0, f as f32, 0.0, 0.0, 0.0, 0.0, ((far + near) / (near - far)) as f32, -1.0, 0.0, 0.0, (2.0 * far * near / (near - far)) as f32, 0.0]
        } else {
            let h = self.span / 2.0;
            let k = d + r * 2.0 + off;
            let (n, f) = (d - k, d + k);
            [(1.0 / (h * aspect)) as f32, 0.0, 0.0, 0.0, 0.0, (1.0 / h) as f32, 0.0, 0.0, 0.0, 0.0, (-2.0 / (f - n)) as f32, 0.0, 0.0, 0.0, (-(f + n) / (f - n)) as f32, 1.0]
        };
        mul(&proj, &view)
    }
    /// Encuadra una caja (relativa al origen, cota real) dejando un margen.
    pub fn frame_box(&mut self, lo: [f64; 3], hi: [f64; 3], zref: f64, aspect: f64) {
        let v = self.vexag as f64;
        let (a, b) = ([lo[0], lo[1], (lo[2] - zref) * v], [hi[0], hi[1], (hi[2] - zref) * v]);
        self.target = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
        let (x, y) = self.axes();
        let z = self.dir();
        let (mut w, mut h) = (0.0f64, 0.0f64);
        let d0 = 1.0 / (2.0 * (FOV / 2.0).tan());
        for i in 0..8 {
            let c = [0, 1, 2].map(|k| (if i >> k & 1 == 1 { b[k] } else { a[k] }) - self.target[k]);
            let dot = |e: [f64; 3]| e[0] * c[0] + e[1] * c[1] + e[2] * c[2];
            // en perspectiva lo cercano se ve más grande: se compensa con la profundidad
            let near = if self.persp { dot(z).max(0.0) / d0 } else { 0.0 };
            w = w.max(dot(x).abs() * 2.0 + near * aspect * 0.5);
            h = h.max(dot(y).abs() * 2.0 + near * 0.5);
        }
        self.span = (h.max(w / aspect) * 1.2).max(1.0);
    }
}

/// Punto (relativo, cota exagerada) → posición en pantalla.
fn project(m: &M4, p: [f64; 3], r: egui::Rect) -> Option<Pos2> {
    let v: [f64; 4] = std::array::from_fn(|i| m[i] as f64 * p[0] + m[4 + i] as f64 * p[1] + m[8 + i] as f64 * p[2] + m[12 + i] as f64);
    if v[3] <= 1e-9 || v[2] < -v[3] || v[2] > v[3] {
        return None;
    }
    Some(Pos2::new(r.left() + ((v[0] / v[3] + 1.0) / 2.0) as f32 * r.width(), r.top() + ((1.0 - v[1] / v[3]) / 2.0) as f32 * r.height()))
}

fn invert(m: &M4) -> Option<[f64; 16]> {
    let mut a = [[0.0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = m[c * 4 + r] as f64;
        }
        a[r][4 + r] = 1.0;
    }
    for c in 0..4 {
        let p = (c..4).max_by(|x, y| a[*x][c].abs().total_cmp(&a[*y][c].abs()))?;
        if a[p][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, p);
        let k = a[c][c];
        a[c].iter_mut().for_each(|v| *v /= k);
        for r in 0..4 {
            if r != c {
                let k = a[r][c];
                for j in 0..8 {
                    a[r][j] -= k * a[c][j];
                }
            }
        }
    }
    Some(std::array::from_fn(|i| a[i % 4][4 + i / 4]))
}

fn unproject(m: &M4, r: egui::Rect, p: Pos2, depth: f64) -> Option<[f64; 3]> {
    let i = invert(m)?;
    let q = [((p.x - r.left()) / r.width()) as f64 * 2.0 - 1.0, 1.0 - ((p.y - r.top()) / r.height()) as f64 * 2.0, depth * 2.0 - 1.0, 1.0];
    let v: [f64; 4] = std::array::from_fn(|k| (0..4).map(|c| i[c * 4 + k] * q[c]).sum());
    (v[3].abs() > 1e-300).then(|| [v[0] / v[3], v[1] / v[3], v[2] / v[3]])
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    app.refresh_cache();
    toolbar(app, ui);
    if app.view3d.built.as_ref().map(|b| b.0 != app.rev || b.1 != app.view3d.opts).unwrap_or(true) {
        let focus = crate::app::robust_extents(&app.prims).unwrap_or_else(|| app.doc.extents());
        let first = app.view3d.model.as_ref().map(|m| m.is_empty()).unwrap_or(true);
        let m = scene3d::build(&app.doc, &app.view3d.opts, focus);
        let v = &mut app.view3d;
        if let Some(old) = &v.model {
            // el modelo pudo cambiar de origen: la cámara sigue mirando el mismo sitio
            v.target[0] += old.origin.x - m.origin.x;
            v.target[1] += old.origin.y - m.origin.y;
        }
        v.fit |= first;
        v.model = Some(Arc::new(m));
        v.id += 1;
        v.model_id = v.id;
        v.built = Some((app.rev, v.opts.clone()));
        v.sel = None;
    }
    let model = app.view3d.model.clone().unwrap();
    let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let r = resp.rect;
    if r.width() < 8.0 || r.height() < 8.0 {
        return;
    }
    if model.is_empty() {
        painter.rect_filled(r, 0.0, Color32::from_rgb(0x1D, 0x22, 0x2A));
        painter.text(r.center() - egui::vec2(0.0, 12.0), Align2::CENTER_CENTER, "No hay nada que mostrar en 3D", FontId::proportional(17.0), theme::TEXT);
        painter.text(r.center() + egui::vec2(0.0, 12.0), Align2::CENTER_CENTER, "Abra un DWG, un DXF o una nube de puntos, o encienda las capas apagadas.", FontId::proportional(13.0), theme::MUTED);
        return;
    }
    let aspect = (r.width() / r.height()) as f64;
    let zref = if model.lo[2].is_finite() { model.lo[2] } else { 0.0 };
    let v = &mut app.view3d;
    if std::mem::take(&mut v.fit) {
        v.frame_box(model.lo, model.hi, zref, aspect);
    }
    if let Some((s, p)) = v.aim.take() {
        v.span = s;
        (v.target[0], v.target[1]) = (p.x - model.origin.x, p.y - model.origin.y);
    }
    // cámara
    let radius = {
        let s: f64 = (0..3).map(|k| (model.hi[k] - model.lo[k]).powi(2)).sum();
        s.sqrt().max(10.0) * v.vexag.max(1.0) as f64
    };
    if resp.dragged_by(egui::PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) {
        let d = resp.drag_delta();
        v.yaw += d.x * 0.006;
        v.pitch = (v.pitch + d.y * 0.006).clamp(-1.5, std::f32::consts::FRAC_PI_2);
    } else if resp.dragged() {
        let d = resp.drag_delta();
        let k = v.span / r.height() as f64;
        let (x, y) = v.axes();
        for i in 0..3 {
            v.target[i] += (-d.x as f64 * x[i] + d.y as f64 * y[i]) * k;
        }
    }
    if resp.hovered() {
        let (s, z) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let f = if z != 1.0 { 1.0 / z as f64 } else { (-s as f64 * 0.0025).exp() };
        if (f - 1.0).abs() > 1e-6 {
            // acercarse hacia lo que está bajo el cursor
            let new = (v.span * f).clamp(0.05, radius * 20.0);
            let f = new / v.span;
            let at = v.cursor.map(|c| [c.x - model.origin.x, c.y - model.origin.y, (c.z - zref) * v.vexag as f64]).unwrap_or_else(|| {
                let (x, y) = v.axes();
                let p = resp.hover_pos().unwrap_or(r.center()) - r.center();
                let k = v.span / r.height() as f64;
                std::array::from_fn(|i| v.target[i] + (p.x as f64 * x[i] - p.y as f64 * y[i]) * k)
            });
            for i in 0..3 {
                v.target[i] = at[i] + (v.target[i] - at[i]) * f;
            }
            v.span = new;
        }
    }
    let mvp = v.matrix(aspect, radius);
    let ppp = ui.ctx().pixels_per_point();
    let size = [(r.width() * ppp).round() as i32, (r.height() * ppp).round() as i32];
    let bg = [[0x2B as f32 / 255.0, 0x36 as f32 / 255.0, 0x46 as f32 / 255.0], [0x17 as f32 / 255.0, 0x1B as f32 / 255.0, 0x22 as f32 / 255.0]];
    let frame = Frame { mvp, zref: zref as f32, vex: v.vexag, size, point: v.point * ppp, xray: v.opts.networks, bg };

    // selección resaltada
    if v.sel.as_ref().map(|s| s.0 != app.selection).unwrap_or(true) {
        let ids = app.selection.iter().filter_map(|o| if let ObjRef::Entity(i) = o { Some(*i) } else { None }).take(5000).collect::<std::collections::HashSet<u64>>();
        let m = if ids.is_empty() { Model::default() } else { scene3d::build_selection(&app.doc, &ids, &v.opts, model.origin, [79, 168, 255]) };
        v.id += 1;
        v.sel = Some((app.selection.clone(), v.id, Arc::new(m)));
    }

    // respuesta de profundidad pedida en el cuadro anterior
    let mut pick = None;
    let mut err = None;
    let mut image = None;
    {
        let mut s = v.gpu.lock().unwrap();
        if let (Some(d), Some((p, click))) = (s.depth.take(), v.asked.take()) {
            v.cursor = (d < 0.999_999).then(|| unproject(&mvp, r, p, d as f64)).flatten().map(|q| P3::new(q[0] + model.origin.x, q[1] + model.origin.y, q[2] / v.vexag as f64 + zref));
            if click {
                pick = Some(v.cursor);
            }
        }
        let ask = if resp.clicked() { resp.interact_pointer_pos().map(|p| (p, true)) } else { resp.hover_pos().filter(|_| !resp.dragged()).map(|p| (p, false)) };
        if let Some((p, click)) = ask {
            if click || !v.asked.map(|a| a.1).unwrap_or(false) {
                s.ask = Some((((p.x - r.left()) * ppp) as i32, ((r.bottom() - p.y) * ppp) as i32));
                v.asked = Some((p, click));
            }
            if click {
                ui.ctx().request_repaint();
            }
        } else if !resp.contains_pointer() {
            v.cursor = None;
        }
        err = err.or(s.err.clone());
        if v.save_png.is_some() {
            match s.image.take() {
                Some(i) => image = Some(i),
                None => {
                    s.want_image = true;
                    ui.ctx().request_repaint();
                }
            }
        }
    }
    if let (Some(([w, h], px)), Some(path)) = (image, v.save_png.take()) {
        let r = crate::files::write_png(&path, w, h, &px);
        match r {
            Ok(()) => app.info(format!("Imagen 3D guardada en {}", path.display())),
            Err(e) => app.error(format!("No se pudo guardar la imagen: {e}")),
        }
    }
    let v = &mut app.view3d;

    // dibujo
    let (gpu, id, m) = (v.gpu.clone(), v.model_id, model.clone());
    let (sid, sm) = v.sel.as_ref().map(|s| (s.1, s.2.clone())).unwrap();
    painter.add(egui::PaintCallback {
        rect: r,
        callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, p| {
            let gl = p.gl();
            let back = p.intermediate_fbo();
            let mut s = gpu.lock().unwrap();
            if s.err.is_some() {
                return;
            }
            if s.gpu.is_none() {
                match Gpu::new(gl) {
                    Ok(g) => s.gpu = Some(g),
                    Err(e) => {
                        s.err = Some(e);
                        return;
                    }
                }
            }
            let (ask, want) = (s.ask.take(), std::mem::take(&mut s.want_image));
            let g = s.gpu.as_mut().unwrap();
            if g.model != id {
                g.set_model(gl, &m, id);
            }
            if g.sel != sid {
                g.set_selection(gl, &sm, sid);
            }
            let vp = info.viewport_in_pixels();
            let res = g.paint(gl, back, &frame, [vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px]);
            let depth = ask.and_then(|(x, y)| g.depth(gl, x, y, back));
            let img = if want { g.read(gl, back) } else { None };
            if let Err(e) = res {
                s.err = Some(e);
            }
            if ask.is_some() {
                s.depth = Some(depth.unwrap_or(1.0));
            }
            if img.is_some() {
                s.image = img;
            }
        })),
    });
    if let Some(e) = err {
        painter.rect_filled(r, 0.0, Color32::from_rgb(0x1D, 0x22, 0x2A));
        painter.text(r.center(), Align2::CENTER_CENTER, format!("La tarjeta gráfica no pudo dibujar la vista 3D: {e}"), FontId::proportional(13.0), theme::WARN);
        return;
    }
    overlay(app, ui, &painter, r, &mvp, &model, zref);
    if let Some(at) = pick {
        app.selection.clear();
        if let Some(q) = at {
            let tol = (app.view3d.span / r.height() as f64 * 6.0).max(1e-3);
            app.selection.extend(cota_core::project::pick(app.scene.query(&cota_core::geom::BBox { min: P2::new(q.x - tol, q.y - tol), max: P2::new(q.x + tol, q.y + tol) }).iter().map(|i| &app.prims[*i as usize]), q.xy(), tol));
        }
        ui.ctx().request_repaint();
    }
    app.mouse_world = app.view3d.cursor.map(|c| c.xy());
}

fn toolbar(app: &mut App, ui: &mut egui::Ui) {
    egui::Panel::top("bar3d").frame(egui::Frame::default().fill(theme::PANEL_DARK).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
        ui.horizontal(|ui| {
            let half = std::f32::consts::FRAC_PI_2;
            let v = &mut app.view3d;
            ui.spacing_mut().item_spacing.x = 2.0;
            for (t, tip, y, p) in [("Isométrica", "Desde el suroeste", 0.785, 0.6155), ("Planta", "Desde arriba", 0.0, half), ("Frente", "Mirando al norte", 0.0, 0.0), ("Lado", "Mirando al oeste", -half, 0.0)] {
                let on = (v.yaw - y).abs() < 1e-3 && (v.pitch - p).abs() < 1e-3;
                if ui.selectable_label(on, t).on_hover_text(tip).clicked() {
                    (v.yaw, v.pitch) = (y, p);
                    v.fit = true;
                }
            }
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui.button("Encuadrar").on_hover_text("Muestra todo el modelo").clicked() {
                v.fit = true;
            }
            ui.separator();
            ui.menu_button("Mostrar ▾", |ui| {
                let o = &mut v.opts;
                for (b, t) in [(&mut o.drawing, "Dibujo (DWG, DXF)"), (&mut o.surfaces, "Superficies"), (&mut o.wire, "Triángulos de las superficies"), (&mut o.networks, "Redes de tubería"), (&mut o.alignments, "Ejes"), (&mut o.clouds, "Nubes de puntos"), (&mut o.images, "Imágenes"), (&mut o.texts, "Textos")] {
                    ui.checkbox(b, t);
                }
                ui.separator();
                ui.checkbox(&mut o.drape, "Apoyar el plano en el terreno").on_hover_text("Lo que está dibujado en cota 0 se pone sobre la superficie o, si no hay, sobre las curvas de nivel del plano");
                ui.checkbox(&mut o.relief, "Terreno de las curvas del plano");
                ui.checkbox(&mut v.persp, "Perspectiva");
                ui.horizontal(|ui| {
                    ui.label("Tamaño de los puntos");
                    ui.add(egui::DragValue::new(&mut v.point).range(1.0..=12.0).speed(0.1));
                });
            });
            ui.menu_button("Construcciones ▾", |ui| lift_menu(app, ui)).response.on_hover_text("Da altura a los contornos cerrados de una capa");
            let v = &mut app.view3d;
            ui.separator();
            ui.label("Relieve");
            let old = v.vexag;
            ui.spacing_mut().slider_width = 90.0;
            if ui.add(egui::Slider::new(&mut v.vexag, 1.0..=10.0).fixed_decimals(1).suffix("×")).on_hover_text("Exageración vertical").changed() {
                v.target[2] *= (v.vexag / old) as f64;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Guardar imagen").clicked() {
                    if let Some(p) = rfd::FileDialog::new().set_file_name("vista-3d.png").add_filter("PNG", &["png"]).save_file() {
                        app.view3d.save_png = Some(p);
                    }
                }
            });
        });
    });
}

fn lift_menu(app: &mut App, ui: &mut egui::Ui) {
    ui.set_min_width(300.0);
    ui.label(egui::RichText::new("Da altura a los contornos cerrados de una capa. Solo cambia esta vista, no el dibujo.").color(theme::MUTED).size(12.0));
    let l = scene3d::liftable(&app.doc);
    let v = &mut app.view3d;
    if l.is_empty() {
        ui.label("El dibujo no tiene contornos cerrados.");
        return;
    }
    if !l.iter().any(|x| x.0 == v.lift_layer) {
        // si alguna capa parece de construcciones, esa primero
        let like = |n: &str| ["CONSTR", "EDIF", "CASA", "BUILD", "PREDIO"].iter().any(|k| n.to_uppercase().contains(k));
        v.lift_layer = l.iter().find(|x| like(&x.0)).unwrap_or(&l[0]).0.clone();
    }
    egui::ComboBox::from_id_salt("lift").width(280.0).selected_text(v.lift_layer.clone()).show_ui(ui, |ui| {
        for (n, k) in &l {
            ui.selectable_value(&mut v.lift_layer, n.clone(), format!("{n}  ({k})"));
        }
    });
    ui.horizontal(|ui| {
        ui.label("Altura");
        ui.add(egui::DragValue::new(&mut v.lift_h).range(0.1..=500.0).speed(0.1).suffix(" m"));
        if ui.add(egui::Button::new("Levantar").fill(theme::PRIMARY)).clicked() {
            v.opts.lift.insert(v.lift_layer.clone(), v.lift_h);
        }
    });
    let mut del = None;
    for (n, h) in &v.opts.lift {
        ui.horizontal(|ui| {
            ui.label(format!("{n}: {h:.1} m"));
            if ui.small_button("Quitar").clicked() {
                del = Some(n.clone());
            }
        });
    }
    if let Some(d) = del {
        v.opts.lift.remove(&d);
    }
}

/// 1234567 → «1 234 567».
fn thousands(n: usize) -> String {
    let s = n.to_string();
    s.char_indices().flat_map(|(i, c)| (i > 0 && (s.len() - i) % 3 == 0).then_some('\u{202f}').into_iter().chain(std::iter::once(c))).collect()
}

fn overlay(app: &mut App, ui: &mut egui::Ui, painter: &egui::Painter, r: egui::Rect, mvp: &M4, model: &Model, zref: f64) {
    let p = painter.with_clip_rect(r);
    let v = &app.view3d;
    let vex = v.vexag as f64;
    let rel = |q: P3| [q.x - model.origin.x, q.y - model.origin.y, (q.z - zref) * vex];
    // textos: los que se alcanzan a leer, sin encimarse
    let mut used: std::collections::HashSet<(i32, i32)> = Default::default();
    let mut n = 0;
    let base = r.height() as f64 / v.span;
    if model.labels.first().is_some() {
        let d = v.dist();
        let dir = v.dir();
        for l in &model.labels {
            let q = rel(l.p);
            // en perspectiva el tamaño depende de la distancia
            let depth = if v.persp { d - (0..3).map(|i| (q[i] - v.target[i]) * dir[i]).sum::<f64>() } else { d };
            let px = (l.h * base * d / depth.max(d * 0.02) * 1.3) as f32;
            if px < 8.0 || depth <= 0.0 {
                continue;
            }
            let Some(s) = project(mvp, q, r).filter(|s| r.contains(*s)) else { continue };
            let w = ((l.s.chars().count() as f32 * px.min(26.0) * 0.5) / 24.0).ceil() as i32;
            let (cx, cy) = ((s.x / 24.0) as i32, (s.y / 14.0) as i32);
            if (0..=w).any(|i| (-1..=1).any(|j| used.contains(&(cx + i, cy + j)))) {
                continue;
            }
            (0..=w).for_each(|i| {
                used.insert((cx + i, cy));
            });
            let c = theme::rgb(l.c);
            let f = FontId::proportional(px.min(26.0));
            p.text(s + egui::vec2(1.0, 1.0), Align2::LEFT_BOTTOM, &l.s, f.clone(), Color32::from_black_alpha(170));
            p.text(s, Align2::LEFT_BOTTOM, &l.s, f, c);
            n += 1;
            if n >= 400 {
                break;
            }
        }
    }
    // ejes X Y Z
    let o = r.left_bottom() + egui::vec2(52.0, -78.0);
    p.circle_filled(o, 44.0, Color32::from_rgba_unmultiplied(0x17, 0x1B, 0x22, 120));
    let (x, y) = v.axes();
    for (i, (t, c)) in [("X", Color32::from_rgb(235, 85, 75)), ("Y", Color32::from_rgb(100, 205, 95)), ("Z", Color32::from_rgb(95, 150, 255))].iter().enumerate() {
        let e = o + egui::vec2(x[i] as f32, -y[i] as f32) * 34.0;
        p.line_segment([o, e], Stroke::new(2.0, *c));
        p.text(e + (e - o) * 0.22, Align2::CENTER_CENTER, *t, FontId::proportional(12.0), *c);
    }
    // brújula: gira con la vista y sus letras cambian la dirección de la mirada
    let c = r.right_top() + egui::vec2(-62.0, 64.0);
    let ring = 42.0;
    p.circle_filled(c, 56.0, Color32::from_rgba_unmultiplied(0x17, 0x1B, 0x22, 90));
    let k = (v.pitch.sin().abs()).max(0.28);
    let pts: Vec<Pos2> = (0..48).map(|i| {
        let a = i as f32 / 48.0 * std::f32::consts::TAU;
        c + egui::vec2(a.cos() * ring, a.sin() * ring * k)
    }).collect();
    p.add(Shape::closed_line(pts, Stroke::new(6.0, Color32::from_rgba_unmultiplied(130, 140, 156, 110))));
    let mut go: Option<(f32, f32)> = None;
    for (t, ang, yaw) in [("N", 0.0f32, 0.0f32), ("E", 90.0, std::f32::consts::FRAC_PI_2), ("S", 180.0, std::f32::consts::PI), ("O", 270.0, -std::f32::consts::FRAC_PI_2)] {
        let a = ang.to_radians() - v.yaw;
        let q = c + egui::vec2(a.sin() * ring, -a.cos() * ring * k);
        let resp = ui.interact(egui::Rect::from_center_size(q, egui::vec2(20.0, 20.0)), ui.scope_id().with(("rose", t)), egui::Sense::click());
        p.circle_filled(q, 9.0, if resp.hovered() { theme::ACCENT } else { Color32::from_rgb(0x3A, 0x42, 0x4F) });
        p.text(q, Align2::CENTER_CENTER, t, FontId::proportional(11.0), if t == "N" { theme::ERROR } else { theme::TEXT });
        if resp.on_hover_text(format!("Mirar hacia el {}", match t { "N" => "norte", "E" => "este", "S" => "sur", _ => "oeste" })).clicked() {
            go = Some((yaw, 0.35));
        }
    }
    // el terreno que se ve se dedujo de las curvas: aquí se vuelve una superficie de verdad
    if model.guessed && v.opts.relief {
        let b = egui::Rect::from_min_size(r.left_top() + egui::vec2(12.0, 12.0), egui::vec2(262.0, 26.0));
        let resp = ui.put(b, egui::Button::new("Crear superficie con estas curvas"));
        if resp.on_hover_text("El relieve gris se dedujo de las curvas de nivel del plano. Así queda como superficie del proyecto, para perfiles y volúmenes.").clicked() {
            let m = app.terrain_from_drawing();
            app.info(m);
            return;
        }
    }
    let v = &app.view3d;
    // resumen y coordenadas
    let mut info = vec![format!("{} objetos", thousands(model.objects))];
    if model.points.len() > 1000 {
        info.push(format!("{} puntos", thousands(model.points.len())));
    }
    if model.draped > 0 {
        info.push(format!("{} apoyados en el terreno", thousands(model.draped)));
    }
    if model.cut {
        info.push("el dibujo es tan grande que solo se muestra una parte".into());
    }
    // una franja detrás: sobre un plano de colores vivos el texto no se leía
    p.rect_filled(egui::Rect::from_min_max(r.left_bottom() - egui::vec2(0.0, 26.0), r.right_bottom()), 0.0, Color32::from_rgba_unmultiplied(0x17, 0x1B, 0x22, 205));
    p.text(r.right_bottom() + egui::vec2(-10.0, -7.0), Align2::RIGHT_BOTTOM, info.join("  ·  "), FontId::proportional(11.5), theme::MUTED);
    if let Some(q) = v.cursor {
        p.text(r.left_bottom() + egui::vec2(12.0, -7.0), Align2::LEFT_BOTTOM, format!("E {:.2}   N {:.2}   Cota {:.2}", q.x, q.y, q.z), FontId::monospace(12.0), theme::TEXT);
    } else {
        p.text(r.left_bottom() + egui::vec2(12.0, -7.0), Align2::LEFT_BOTTOM, "Izquierdo: girar  ·  derecho o central: desplazar  ·  rueda: acercar", FontId::proportional(11.5), theme::MUTED);
    }
    if let Some((y, p)) = go {
        app.view3d.yaw = y;
        app.view3d.pitch = p;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proyectar_y_volver_da_el_mismo_punto() {
        let r = egui::Rect::from_min_size(Pos2::new(30.0, 50.0), egui::vec2(1200.0, 700.0));
        for persp in [true, false] {
            for (yaw, pitch) in [(0.0, 0.0), (0.7, 0.6), (-2.0, 1.5707), (3.0, -0.4)] {
                let mut v = View3d { persp, yaw, pitch, ..Default::default() };
                v.frame_box([-500.0, -300.0, 2500.0], [500.0, 300.0, 2600.0], 2500.0, 1200.0 / 700.0);
                let m = v.matrix(1200.0 / 700.0, 1200.0);
                for x in [-500.0, 0.0, 500.0] {
                    for y in [-300.0, 300.0] {
                        for z in [0.0, 100.0] {
                            let s = project(&m, [x, y, z], r).unwrap_or_else(|| panic!("({x},{y},{z}) queda fuera con giro {yaw} {pitch}, perspectiva {persp}"));
                            assert!(r.contains(s), "no cabe en la pantalla: {s:?} con giro {yaw} {pitch}, perspectiva {persp}");
                            // profundidad exacta del mismo punto
                            let w: Vec<f64> = (0..4).map(|i| m[i] as f64 * x + m[4 + i] as f64 * y + m[8 + i] as f64 * z + m[12 + i] as f64).collect();
                            let q = unproject(&m, r, s, (w[2] / w[3] + 1.0) / 2.0).unwrap();
                            assert!((q[0] - x).abs() < 0.3 && (q[1] - y).abs() < 0.3 && (q[2] - z).abs() < 0.3, "{q:?} y era ({x},{y},{z})");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn el_norte_queda_arriba_y_el_este_a_la_derecha() {
        let r = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        for pitch in [0.4, std::f32::consts::FRAC_PI_2] {
            let mut v = View3d { yaw: 0.0, pitch, ..Default::default() };
            v.frame_box([-10.0, -10.0, 0.0], [10.0, 10.0, 5.0], 0.0, 4.0 / 3.0);
            let m = v.matrix(4.0 / 3.0, 30.0);
            let s = |p| project(&m, p, r).unwrap();
            assert!(s([0.0, 8.0, 0.0]).y < s([0.0, -8.0, 0.0]).y);
            assert!(s([8.0, 0.0, 0.0]).x > s([-8.0, 0.0, 0.0]).x);
            if pitch < 1.0 {
                assert!(s([0.0, 0.0, 5.0]).y < s([0.0, 0.0, 0.0]).y, "lo alto debe verse arriba");
            }
        }
        // mirando al este, el norte queda a la izquierda
        let mut v = View3d { yaw: std::f32::consts::FRAC_PI_2, pitch: 0.3, ..Default::default() };
        v.frame_box([-10.0, -10.0, 0.0], [10.0, 10.0, 5.0], 0.0, 4.0 / 3.0);
        let m = v.matrix(4.0 / 3.0, 30.0);
        assert!(project(&m, [0.0, 8.0, 0.0], r).unwrap().x < project(&m, [0.0, -8.0, 0.0], r).unwrap().x);
    }
}
