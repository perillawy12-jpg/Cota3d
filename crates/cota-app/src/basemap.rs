//! Mapa satelital o de calles debajo del dibujo. Los mosaicos se piden a medida que se mira cada zona, se
//! guardan unos días en el disco y se ubican con el sistema de coordenadas del dibujo.
use crate::app::App;
use crate::canvas::Xf;
use crate::theme;
use cota_core::crs::{self, Basemap, Crs, MapKind};
use cota_core::geom::{BBox, P2};
use egui::{Color32, Pos2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const SAT: &str = "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}?blankTile=false";
const ROADS: &str = "https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Transportation/MapServer/tile/{z}/{y}/{x}?blankTile=false";
const NAMES: &str = "https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Boundaries_and_Places/MapServer/tile/{z}/{y}/{x}?blankTile=false";
const OSM: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";
const MAX_Z: u32 = 19;
/// Días que un mosaico guardado se usa sin volver a pedirlo.
const KEEP_DAYS: u64 = 30;

pub fn layers(m: &Basemap) -> Vec<String> {
    // para probar sin internet con un servidor propio
    if let Some(u) = std::env::var("COTA_MAPA_URL").ok().filter(|u| !u.is_empty()) {
        return vec![u];
    }
    match m.kind {
        MapKind::Satellite => vec![SAT.into()],
        MapKind::Hybrid => vec![SAT.into(), ROADS.into(), NAMES.into()],
        MapKind::Streets => vec![OSM.into()],
        MapKind::Custom => vec![m.url.clone()],
    }
}
pub fn credit(k: MapKind) -> &'static str {
    match k {
        MapKind::Satellite | MapKind::Hybrid => "Powered by Esri · Esri, Maxar, Earthstar Geographics y la comunidad GIS",
        MapKind::Streets => "© colaboradores de OpenStreetMap",
        MapKind::Custom => "",
    }
}
pub fn kind_name(k: MapKind) -> &'static str {
    match k {
        MapKind::Satellite => "Satélite",
        MapKind::Hybrid => "Satélite con calles",
        MapKind::Streets => "Calles",
        MapKind::Custom => "Otro servidor",
    }
}

/// Mosaico: capa, nivel, columna y fila.
type Key = (u64, u32, u32, u32);

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// El servidor no tiene foto a ese nivel de detalle.
    None,
    Net(String),
}

fn cache_dir() -> PathBuf {
    crate::files::data_dir().join("mapas")
}

/// Mosaico del disco o de internet, sin decodificar.
pub fn fetch(agent: &Net, url: &str, k: Key) -> Result<Vec<u8>, Fail> {
    let f = cache_dir().join(format!("{:016x}", k.0)).join(k.1.to_string()).join(k.2.to_string()).join(format!("{}.dat", k.3));
    let age = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if age.is_some_and(|a| a < Duration::from_secs(KEEP_DAYS * 86_400)) {
        if let Ok(b) = std::fs::read(&f) {
            return if b.is_empty() { Err(Fail::None) } else { Ok(b) };
        }
    }
    let u = url.replace("{z}", &k.1.to_string()).replace("{x}", &k.2.to_string()).replace("{y}", &k.3.to_string());
    let r = agent.get(&u);
    let got = match r {
        Ok(mut r) => r.body_mut().with_config().limit(8 << 20).read_to_vec().map_err(|e| Fail::Net(e.to_string())),
        Err(ureq::Error::StatusCode(404 | 204)) => Err(Fail::None),
        Err(ureq::Error::StatusCode(c)) => Err(Fail::Net(format!("el servidor respondió {c}"))),
        Err(e) => Err(Fail::Net(e.to_string())),
    };
    let got = got.and_then(|b| if b.is_empty() { Err(Fail::None) } else { Ok(b) });
    if !matches!(got, Err(Fail::Net(_))) {
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // a un archivo aparte y luego se renombra: si se cierra a mitad no queda un mosaico cortado
        let tmp = f.with_extension(format!("{:?}", std::thread::current().id()).replace(['(', ')'], ""));
        if std::fs::write(&tmp, got.as_deref().unwrap_or(&[])).is_ok() {
            let _ = std::fs::rename(&tmp, &f);
        }
    } else if let Ok(b) = std::fs::read(&f) {
        // sin conexión sirve el guardado, aunque sea viejo
        if !b.is_empty() {
            return Ok(b);
        }
    }
    got
}

/// Conexión con dos maneras de comprobar el certificado del servidor: la lista propia de autoridades y, si esa
/// no lo reconoce (redes de empresa que revisan el tráfico), los certificados instalados en Windows.
#[derive(Clone)]
pub struct Net {
    ways: Vec<ureq::Agent>,
    good: Arc<std::sync::atomic::AtomicUsize>,
}

pub fn agent() -> Net {
    let base = || ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20)));
    #[allow(unused_mut)]
    let mut ways: Vec<ureq::Agent> = vec![base().build().into()];
    #[cfg(windows)]
    ways.push(base().tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build()).build().into());
    Net { ways, good: Default::default() }
}

impl Net {
    fn get(&self, u: &str) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        use std::sync::atomic::Ordering::Relaxed;
        let first = self.good.load(Relaxed);
        let mut err = None;
        for k in 0..self.ways.len() {
            let i = (first + k) % self.ways.len();
            match self.ways[i].get(u).header("User-Agent", "Cota3D/1.0 (visor CAD de escritorio, uso interno)").call() {
                // el servidor contestó: la conexión sirve, aunque diga que no
                Ok(r) => {
                    self.good.store(i, Relaxed);
                    return Ok(r);
                }
                Err(e @ ureq::Error::StatusCode(_)) => {
                    self.good.store(i, Relaxed);
                    return Err(e);
                }
                Err(e) => err = err.or(Some(e)),
            }
        }
        Err(err.unwrap())
    }
}

fn decode(b: &[u8]) -> Option<image::RgbaImage> {
    image::load_from_memory(b).ok().map(|i| i.into_rgba8())
}

struct Queue {
    want: Mutex<Vec<(Key, String)>>,
    bell: Condvar,
}

enum Tile {
    Loading,
    Ready(egui::TextureHandle, u64),
    None,
    Failed(Instant),
}

pub struct Tiles {
    q: Arc<Queue>,
    rx: Receiver<(Key, Result<egui::ColorImage, Fail>)>,
    tx: Sender<(Key, Result<egui::ColorImage, Fail>)>,
    map: HashMap<Key, Tile>,
    started: bool,
    frame: u64,
    pub error: Option<String>,
    pub pending: usize,
    shot: Option<Receiver<Result<PathBuf, String>>>,
    pub locate: bool,
    pub lat: String,
    pub lon: String,
    pub pt: P2,
}

impl Default for Tiles {
    fn default() -> Self {
        let (tx, rx) = channel();
        Tiles { q: Arc::new(Queue { want: Mutex::new(vec![]), bell: Condvar::new() }), rx, tx, map: HashMap::new(), started: false, frame: 0, error: None, pending: 0, shot: None, locate: false, lat: String::new(), lon: String::new(), pt: P2::default() }
    }
}

impl Tiles {
    fn start(&mut self, ctx: &egui::Context) {
        if std::mem::replace(&mut self.started, true) {
            return;
        }
        let ag = agent();
        for _ in 0..6 {
            let (q, tx, ctx, ag) = (self.q.clone(), self.tx.clone(), ctx.clone(), ag.clone());
            std::thread::spawn(move || loop {
                let (k, url) = {
                    let mut w = q.want.lock().unwrap();
                    loop {
                        if let Some(x) = w.pop() {
                            break x;
                        }
                        w = q.bell.wait(w).unwrap();
                    }
                };
                let r = fetch(&ag, &url, k).and_then(|b| decode(&b).map(|i| egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i)).ok_or(Fail::None));
                if tx.send((k, r)).is_err() {
                    return;
                }
                ctx.request_repaint();
            });
        }
    }
    fn collect(&mut self, ctx: &egui::Context) {
        while let Ok((k, r)) = self.rx.try_recv() {
            let t = match r {
                Ok(i) => {
                    self.error = None;
                    Tile::Ready(ctx.load_texture(format!("mapa{k:?}"), i, egui::TextureOptions::LINEAR), self.frame)
                }
                Err(Fail::None) => Tile::None,
                Err(Fail::Net(e)) => {
                    self.error = Some(e);
                    Tile::Failed(Instant::now())
                }
            };
            self.map.insert(k, t);
        }
        // memoria: se sueltan los que llevan más tiempo sin verse
        if self.map.len() > 900 {
            let mut used: Vec<u64> = self.map.values().filter_map(|t| if let Tile::Ready(_, f) = t { Some(*f) } else { None }).collect();
            if used.len() > 600 {
                used.sort_unstable();
                let cut = used[used.len() - 450];
                self.map.retain(|_, t| !matches!(t, Tile::Ready(_, f) if *f < cut));
            }
        }
    }
}

/// Mosaicos que cubren una zona: (nivel, x0..=x1, y0..=y1). `px` son metros por píxel que se quieren.
pub fn cover(c: &Crs, w: &BBox, px: f64) -> Option<(u32, [u32; 4])> {
    // el borde se recorre por varios puntos: en una zona amplia los lados se curvan
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for i in 0..=8 {
        for j in 0..=8 {
            let p = P2::new(w.min.x + w.width() * i as f64 / 8.0, w.min.y + w.height() * j as f64 / 8.0);
            let (lon, lat) = c.to_lonlat(p);
            if !(lon.is_finite() && lat.is_finite()) || lon.abs() > 180.0 || lat.abs() > 85.0 {
                return None;
            }
            let (x, y) = crs::to_world(lon, lat);
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
        }
    }
    let lat = c.to_lonlat(w.center()).1;
    let mut z = (crs::ground_res(lat, 0) / px).log2().ceil().clamp(0.0, MAX_Z as f64) as u32;
    loop {
        let n = (1u64 << z) as f64;
        let t = |v: f64| (v * n).floor().clamp(0.0, n - 1.0) as u32;
        let r = [t(x0), t(x1), t(y0), t(y1)];
        // nunca más de unos 150 mosaicos por pantalla
        if z == 0 || (r[1] - r[0] + 1) as u64 * (r[3] - r[2] + 1) as u64 <= 150 {
            return Some((z, r));
        }
        z -= 1;
    }
}

/// Posición en el dibujo de un punto del mosaico (0–1, desde arriba a la izquierda).
fn corner(c: &Crs, k: Key, u: f64, v: f64) -> P2 {
    let n = (1u64 << k.1) as f64;
    let (lon, lat) = crs::from_world((k.2 as f64 + u) / n, (k.3 as f64 + v) / n);
    c.from_lonlat(lon, lat)
}

fn tile_mesh(xf: &Xf, c: &Crs, k: Key, id: egui::TextureId, uv: [f32; 3], tint: Color32) -> egui::Mesh {
    let mut m = egui::Mesh::with_texture(id);
    // de cerca un mosaico es prácticamente un cuadro; de lejos se curva y hay que partirlo
    let n = if k.1 >= 12 { 1 } else if k.1 >= 7 { 4 } else { 10 };
    for j in 0..=n {
        for i in 0..=n {
            let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
            m.vertices.push(egui::epaint::Vertex { pos: xf.to_screen(corner(c, k, u, v)), uv: egui::pos2(uv[0] + u as f32 * uv[2], uv[1] + v as f32 * uv[2]), color: tint });
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u32;
            let b = a + n as u32 + 1;
            m.add_triangle(a, a + 1, b + 1);
            m.add_triangle(a, b + 1, b);
        }
    }
    m
}

/// Pinta el mapa de fondo. Devuelve false si el dibujo no se puede ubicar.
pub fn paint(app: &mut App, painter: &egui::Painter, xf: &Xf) -> bool {
    let Some(b) = app.doc.basemap.clone() else { return true };
    let Some(c) = app.doc.crs() else { return false };
    let ctx = painter.ctx().clone();
    let t = &mut app.tiles;
    t.start(&ctx);
    t.frame += 1;
    t.collect(&ctx);
    let w = xf.world_rect();
    let ppp = ctx.pixels_per_point() as f64;
    let scale = app.doc.geo.map(|g| g.scale).unwrap_or(1.0);
    let Some((z, r)) = cover(&c, &w, scale / xf.scale / ppp * 1.4) else { return false };
    let tint = Color32::from_white_alpha((b.opacity.clamp(0.0, 1.0) * 255.0) as u8);
    let mid = ((r[0] + r[1]) as f64 / 2.0, (r[2] + r[3]) as f64 / 2.0);
    let mut want: Vec<(f64, Key, String)> = Vec::new();
    for url in layers(&b) {
        if !(url.contains("{x}") && url.contains("{y}") && url.contains("{z}")) {
            continue;
        }
        let h = hash(&url);
        for y in r[2]..=r[3] {
            for x in r[0]..=r[1] {
                let k = (h, z, x, y);
                let d = (x as f64 - mid.0).hypot(y as f64 - mid.1);
                let need = match t.map.get_mut(&k) {
                    Some(Tile::Ready(tex, f)) => {
                        *f = t.frame;
                        let id = tex.id();
                        painter.add(egui::Shape::mesh(tile_mesh(xf, &c, k, id, [0.0, 0.0, 1.0], tint)));
                        continue;
                    }
                    Some(Tile::Failed(at)) => at.elapsed() > Duration::from_secs(8),
                    Some(Tile::None) => false,
                    Some(Tile::Loading) | None => true,
                };
                if need {
                    want.push((d, k, url.clone()));
                }
                // mientras llega (o si no hay foto tan detallada) se amplía el mosaico de un nivel anterior
                let gone = matches!(t.map.get(&k), Some(Tile::None));
                for up in 1..=z.min(8) {
                    let p = (h, z - up, x >> up, y >> up);
                    match t.map.get_mut(&p) {
                        Some(Tile::Ready(tex, f)) => {
                            *f = t.frame;
                            let s = 1.0 / (1u32 << up) as f32;
                            let uv = [(x & ((1 << up) - 1)) as f32 * s, (y & ((1 << up) - 1)) as f32 * s, s];
                            let id = tex.id();
                            painter.add(egui::Shape::mesh(tile_mesh(xf, &c, k, id, uv, tint)));
                            break;
                        }
                        Some(Tile::None) => {}
                        _ if gone => {
                            want.push((d, p, url.clone()));
                            break;
                        }
                        // una vista general primero, para no ver el fondo vacío
                        None if up == 3 && !gone => want.push((d - 1e3, p, url.clone())),
                        _ => {}
                    }
                }
            }
        }
    }
    // el que está más cerca del centro de la pantalla sale primero (la cola se atiende por el final)
    want.sort_by(|a, b| b.0.total_cmp(&a.0));
    want.dedup_by(|a, b| a.1 == b.1);
    let mut q = t.q.want.lock().unwrap();
    let queued: std::collections::HashSet<Key> = q.iter().map(|x| x.0).collect();
    let mut next = Vec::new();
    for (_, k, u) in want {
        let running = matches!(t.map.get(&k), Some(Tile::Loading)) && !queued.contains(&k);
        if !running && !next.iter().any(|n: &(Key, String)| n.0 == k) {
            t.map.insert(k, Tile::Loading);
            next.push((k, u));
        }
    }
    // lo que ya no se ve deja de pedirse
    let keep: std::collections::HashSet<Key> = next.iter().map(|x| x.0).collect();
    for k in queued.difference(&keep) {
        t.map.remove(k);
    }
    *q = next;
    drop(q);
    t.pending = t.map.values().filter(|x| matches!(x, Tile::Loading)).count();
    t.q.bell.notify_all();
    if t.error.is_some() {
        ctx.request_repaint_after(Duration::from_secs(9));
    }
    true
}

/// Barra del mapa sobre el lienzo.
pub fn bar(app: &mut App, ui: &mut egui::Ui, rect: egui::Rect, ok: bool) {
    let Some(mut b) = app.doc.basemap.clone() else { return };
    let old = b.clone();
    let mut close = false;
    let mut epsg = None;
    let cur = crs::code_in(&app.doc.settings.coordinate_system);
    let local = app.doc.geo.is_some();
    let mut shot = false;
    egui::Area::new(egui::Id::unique("map_bar")).order(egui::Order::Middle).fixed_pos(rect.left_top() + egui::vec2(10.0, 10.0)).constrain(false).show(ui.ctx(), |ui| {
        egui::Frame::default().fill(theme::PANEL_DARK).corner_radius(5.0).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("mapkind").width(130.0).selected_text(kind_name(b.kind)).show_ui(ui, |ui| {
                    for k in [MapKind::Satellite, MapKind::Hybrid, MapKind::Streets, MapKind::Custom] {
                        ui.selectable_value(&mut b.kind, k, kind_name(k));
                    }
                });
                let t = if local { "Ubicado con un punto".to_string() } else { cur.map(crs::label).unwrap_or_else(|| "Elija el sistema…".into()) };
                egui::ComboBox::from_id_salt("mapcrs").width(230.0).selected_text(t).show_ui(ui, |ui| {
                    for (c, _) in crs::KNOWN {
                        if ui.selectable_label(!local && cur == Some(c), crs::label(c)).clicked() {
                            epsg = Some(c);
                        }
                    }
                    ui.separator();
                    if ui.selectable_label(local, "Coordenadas locales: ubicar con un punto…").clicked() {
                        app.tiles.locate = true;
                    }
                }).response.on_hover_text("Sistema de coordenadas en que está el dibujo");
                ui.spacing_mut().slider_width = 70.0;
                ui.add(egui::Slider::new(&mut b.opacity, 0.1..=1.0).show_value(false)).on_hover_text("Qué tan fuerte se ve la foto");
                shot = ui.button("Fijar imagen").on_hover_text("Guarda lo que se ve como una imagen del dibujo: sirve sin internet y sale en el PDF").clicked();
                close = ui.button("Quitar").on_hover_text("Apaga el mapa").clicked();
            });
            if b.kind == MapKind::Custom {
                ui.horizontal(|ui| {
                    ui.label("Dirección");
                    ui.add(egui::TextEdit::singleline(&mut b.url).hint_text("https://servidor/{z}/{x}/{y}.png").desired_width(380.0));
                });
            }
            let msg = if !ok {
                Some(("El dibujo no cae en ningún lugar del mapa con ese sistema. Cámbielo o ubíquelo con un punto.".to_string(), theme::WARN))
            } else if let Some(e) = &app.tiles.error {
                Some((format!("No llega el mapa: {}. Revise internet.", short(e)), theme::WARN))
            } else if app.tiles.pending > 0 {
                Some((format!("Trayendo el mapa… {}", app.tiles.pending), theme::MUTED))
            } else {
                None
            };
            if let Some((m, c)) = msg {
                ui.label(egui::RichText::new(m).color(c).size(12.0));
            }
        });
    });
    if b != old {
        app.doc.basemap = Some(b);
        app.dirty = true;
    }
    if close {
        app.doc.basemap = None;
        app.dirty = true;
    }
    if let Some(c) = epsg {
        app.checkpoint();
        app.doc.settings.coordinate_system = crs::label(c);
        app.doc.geo = None;
        app.changed();
    }
    if shot {
        let xf = Xf { rect, center: app.view.center, scale: app.view.scale };
        app.capture_map(xf.world_rect(), ((rect.width() * 2.0) as u32).clamp(256, 4096));
    }
    locate(app, ui.ctx());
}

fn short(e: &str) -> String {
    e.chars().take(110).collect()
}

/// Créditos del mapa, que sus dueños piden mostrar.
pub fn credits(app: &App, painter: &egui::Painter, rect: egui::Rect) {
    if let Some(b) = &app.doc.basemap {
        let g = painter.layout_no_wrap(credit(b.kind).into(), egui::FontId::proportional(10.5), Color32::WHITE);
        let r = egui::Rect::from_min_size(rect.right_bottom() - g.size() - egui::vec2(12.0, 6.0), g.size() + egui::vec2(8.0, 4.0));
        painter.rect_filled(r, 2.0, Color32::from_black_alpha(130));
        painter.galley(r.min + egui::vec2(4.0, 2.0), g, Color32::WHITE);
    }
}

fn locate(app: &mut App, ctx: &egui::Context) {
    let mut open = app.tiles.locate;
    if !open {
        return;
    }
    let mut go = None;
    let mut pick = false;
    egui::Window::new("Ubicar el dibujo en el mapa").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        ui.label("Diga dónde queda un punto del dibujo. En Google Maps, clic derecho sobre el sitio copia su latitud y longitud.");
        ui.add_space(4.0);
        let t = &mut app.tiles;
        egui::Grid::new("loc").num_columns(2).show(ui, |ui| {
            ui.label("Punto del dibujo");
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{:.2}, {:.2}", t.pt.x, t.pt.y)).monospace());
                pick = ui.button("Señalar").clicked();
            });
            ui.end_row();
            ui.label("Latitud");
            ui.add(egui::TextEdit::singleline(&mut t.lat).hint_text("5.3378"));
            ui.end_row();
            ui.label("Longitud");
            ui.add(egui::TextEdit::singleline(&mut t.lon).hint_text("-72.3959"));
            ui.end_row();
        });
        // «5.3378, -72.3959» pegado completo en la primera casilla
        if let Some((a, b)) = t.lat.clone().split_once(", ") {
            (t.lat, t.lon) = (a.trim().into(), b.trim().into());
        }
        let n = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok();
        let v = n(&t.lat).zip(n(&t.lon)).filter(|(a, o)| a.abs() <= 85.0 && o.abs() <= 180.0);
        if ui.add_enabled(v.is_some(), egui::Button::new("Ubicar").fill(theme::PRIMARY)).clicked() {
            go = v;
        }
    });
    app.tiles.locate = open;
    if pick {
        app.set_tool(crate::app::Tool::MapPoint);
    }
    if let Some((lat, lon)) = go {
        app.checkpoint();
        app.doc.geo = Some(crs::Local { lon, lat, at: app.tiles.pt, north: 0.0, scale: 1.0 });
        app.doc.basemap.get_or_insert_with(Default::default);
        app.changed();
        app.tiles.locate = false;
        app.info("Dibujo ubicado en el mapa");
    }
}

/// Arma en una sola imagen, orientada con el dibujo, los mosaicos que cubren una zona.
pub fn stitch(agent: &Net, c: &Crs, b: &Basemap, win: &BBox, w: u32, scale: f64) -> Result<image::RgbaImage, String> {
    let h = ((w as f64 * win.height() / win.width()).round() as u32).clamp(1, 8192);
    let px = win.width() / w as f64;
    let (z, _) = cover(c, win, px * scale).ok_or("El dibujo no se puede ubicar en el mapa")?;
    let mut out = image::RgbaImage::new(w, h);
    let mut any = false;
    let mut net = None;
    for url in layers(b) {
        let id = hash(&url);
        let mut have: HashMap<(u32, u32, u32), Option<image::RgbaImage>> = HashMap::new();
        let n = (1u64 << z) as f64;
        for y in 0..h {
            for x in 0..w {
                let p = P2::new(win.min.x + (x as f64 + 0.5) * px, win.max.y - (y as f64 + 0.5) * px);
                let (lon, lat) = c.to_lonlat(p);
                let (u, v) = crs::to_world(lon, lat);
                for up in 0..=z.min(8) {
                    let m = n / (1u64 << up) as f64;
                    let (fx, fy) = (u * m, v * m);
                    let k = (z - up, fx as u32, fy as u32);
                    let t = have.entry(k).or_insert_with(|| match fetch(agent, &url, (id, k.0, k.1, k.2)) {
                        Ok(b) => decode(&b),
                        Err(Fail::Net(e)) => {
                            net = Some(e);
                            None
                        }
                        Err(Fail::None) => None,
                    });
                    if let Some(t) = t {
                        let q = t.get_pixel((((fx.fract()) * t.width() as f64) as u32).min(t.width() - 1), ((fy.fract() * t.height() as f64) as u32).min(t.height() - 1)).0;
                        let a = q[3] as u32;
                        let o = &mut out.get_pixel_mut(x, y).0;
                        for i in 0..3 {
                            o[i] = ((q[i] as u32 * a + o[i] as u32 * (255 - a)) / 255) as u8;
                        }
                        o[3] = o[3].max(q[3]);
                        any = true;
                        break;
                    }
                    if net.is_some() {
                        break;
                    }
                }
            }
            if net.is_some() && !any {
                break;
            }
        }
    }
    match (any, net) {
        (true, _) => Ok(out),
        (_, Some(e)) => Err(format!("no llega el mapa ({e})")),
        _ => Err("no hay foto de esa zona".into()),
    }
}

impl App {
    /// MAPA [SATELITE|HIBRIDO|CALLES|NO|UBICAR]
    pub fn map_command(&mut self, args: &[String]) {
        let a = args.first().map(|s| s.to_uppercase()).unwrap_or_default();
        let kind = match a.as_str() {
            "NO" | "OFF" | "QUITAR" => {
                self.doc.basemap = None;
                self.dirty = true;
                return self.info("Mapa apagado");
            }
            "UBICAR" => {
                self.tiles.locate = true;
                self.doc.basemap.get_or_insert_with(Default::default);
                return;
            }
            "FIJAR" => {
                let r = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 800.0));
                return self.capture_map(Xf { rect: r, center: self.view.center, scale: self.view.scale }.world_rect(), 2400);
            }
            s if s.starts_with('H') => MapKind::Hybrid,
            s if s.starts_with('C') => MapKind::Streets,
            "" if self.doc.basemap.is_some() => {
                self.doc.basemap = None;
                self.dirty = true;
                return self.info("Mapa apagado");
            }
            _ => MapKind::Satellite,
        };
        self.active_layout = None;
        self.view3d.open = false;
        self.doc.basemap = Some(Basemap { kind, ..self.doc.basemap.clone().unwrap_or_default() });
        self.dirty = true;
        self.guess_crs();
        // un dibujo vacío abre el mapa sobre el país en vez de un punto en la nada
        if self.doc.entities.is_empty() && self.scene.boxes.is_empty() {
            if let Some(c) = self.doc.crs() {
                let (a, b) = (c.from_lonlat(-75.5, 2.5), c.from_lonlat(-71.0, 8.0));
                self.zoom_request = Some(BBox::from_points([a, b]));
            }
        }
    }

    /// Al abrir un plano con coordenadas de Colombia se cuenta que se le puede ver la foto debajo.
    pub fn hint_map(&mut self) {
        self.refresh_cache();
        if self.doc.basemap.is_none() && !crs::plausible(&robust(self)).is_empty() {
            self.info("Este dibujo se puede ver sobre la foto satelital: toque MAPA en la barra de abajo.");
        }
    }

    /// Si con el sistema anotado el dibujo no cae en Colombia pero con otro sí, usa ese y lo avisa.
    fn guess_crs(&mut self) {
        self.refresh_cache();
        let b = robust(self);
        if self.doc.geo.is_some() || b.is_empty() {
            return;
        }
        let ok = crs::plausible(&b);
        let cur = crs::code_in(&self.doc.settings.coordinate_system);
        if cur.is_some_and(|c| ok.contains(&c)) {
            return;
        }
        match ok.first() {
            Some(c) => {
                self.checkpoint();
                self.doc.settings.coordinate_system = crs::label(*c);
                self.changed();
                let more = if ok.len() > 1 { ". Si la foto no coincide con el dibujo, cambie el origen en la barra del mapa: los orígenes viejos usan los mismos números" } else { "" };
                self.warn(format!("Por sus coordenadas el dibujo parece estar en {}{more}", crs::label(*c)));
            }
            None => {
                self.tiles.pt = b.center();
                self.tiles.locate = true;
                self.warn("El dibujo está en coordenadas locales. Diga dónde queda uno de sus puntos para ver el mapa debajo.");
            }
        }
    }

    pub fn capture_map(&mut self, win: BBox, w: u32) {
        let (Some(b), Some(c)) = (self.doc.basemap.clone(), self.doc.crs()) else { return self.warn("Primero encienda el mapa con MAPA") };
        let dir = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| crate::files::data_dir().join("capturas"));
        let stem = self.path.as_ref().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_string())).unwrap_or_else(|| "mapa".into());
        let (tx, rx) = channel();
        self.tiles.shot = Some(rx);
        let ctx = self.ctx.clone();
        let scale = self.doc.geo.map(|g| g.scale).unwrap_or(1.0);
        self.info("Guardando la imagen del mapa…");
        std::thread::spawn(move || {
            let r = stitch(&agent(), &c, &b, &win, w, scale).and_then(|i| {
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let f = (1..).map(|n| dir.join(format!("{stem}-mapa-{n}.png"))).find(|f| !f.exists()).unwrap();
                i.save(&f).map_err(|e| e.to_string())?;
                // archivo de mundo: así la imagen también cae en su sitio en AutoCAD o QGIS
                let s = win.width() / i.width() as f64;
                std::fs::write(f.with_extension("pgw"), format!("{s}\n0\n0\n-{s}\n{}\n{}\n", win.min.x + s / 2.0, win.max.y - s / 2.0)).map_err(|e| e.to_string())?;
                Ok(f)
            });
            let _ = tx.send(r);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    /// Recoge la imagen del mapa cuando está lista.
    pub fn map_tasks(&mut self) {
        let Some(r) = self.tiles.shot.as_ref().and_then(|r| r.try_recv().ok()) else { return };
        self.tiles.shot = None;
        match r {
            Ok(f) => {
                self.attach_image(f);
                self.selection.clear();
                self.zoom_request = None;
            }
            Err(e) => self.error(format!("No se pudo guardar la imagen del mapa: {e}")),
        }
    }
}

fn robust(app: &App) -> BBox {
    crate::app::robust_extents(&app.prims).unwrap_or_else(|| app.doc.extents())
}
