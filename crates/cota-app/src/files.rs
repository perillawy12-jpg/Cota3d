//! Archivos: guardado seguro, autoguardado y recuperación, recientes, y la pregunta antes de descartar cambios.
use crate::app::{App, Tool, ViewState};
use crate::theme;
use cota_core::geom::P2;
use cota_core::Project;
use egui::RichText;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Cada cuánto se guarda una copia de recuperación si hay cambios.
const AUTOSAVE: Duration = Duration::from_secs(120);

/// Acción que descartaría el dibujo abierto: espera la respuesta del usuario si hay cambios sin guardar.
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
    New,
    OpenDialog,
    Open(PathBuf),
    Sample,
    Quit,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("COTA_DATOS")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Cota3D")
}

/// Escribe sin arriesgar lo que ya había: primero un archivo temporal completo en la misma carpeta y luego
/// el cambio de nombre. Con `backup`, la versión anterior queda como «archivo.cota.bak».
pub fn write_atomic(path: &Path, bytes: &[u8], backup: bool) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        if backup && path.exists() {
            let mut bak = path.as_os_str().to_owned();
            bak.push(".bak");
            std::fs::copy(path, PathBuf::from(bak))?;
        }
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

// ------------------------------------------------------------------ recientes

pub fn recents() -> Vec<PathBuf> {
    std::fs::read_to_string(data_dir().join("recientes.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<PathBuf>>(&s).ok())
        .unwrap_or_default()
}

pub fn add_recent(p: &Path) {
    let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut v = recents();
    v.retain(|x| *x != p);
    v.insert(0, p);
    v.truncate(12);
    let d = data_dir();
    let _ = std::fs::create_dir_all(&d);
    let _ = write_atomic(&d.join("recientes.json"), serde_json::to_string(&v).unwrap_or_default().as_bytes(), false);
}

// ------------------------------------------------------------------ autoguardado

/// Copia de recuperación de esta sesión. El archivo `.lock` queda bloqueado mientras el programa vive: si
/// otro arranque logra bloquearlo, es que esta sesión murió sin cerrar.
pub struct Autosave {
    dir: PathBuf,
    id: String,
    _lock: Option<std::fs::File>,
    last: Instant,
    rev: u64,
    busy: Option<std::sync::mpsc::Receiver<()>>,
}

#[derive(Clone, Debug)]
pub struct Orphan {
    pub data: PathBuf,
    pub name: String,
    pub path: Option<PathBuf>,
    pub when: String,
}

impl Autosave {
    pub fn start() -> Autosave {
        Self::start_in(data_dir().join("recuperacion"))
    }
    pub fn start_in(dir: PathBuf) -> Autosave {
        let _ = std::fs::create_dir_all(&dir);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let id = format!("{}-{}-{}", std::process::id(), t, N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let lock = std::fs::File::create(dir.join(format!("{id}.lock"))).ok().filter(|f| f.try_lock().is_ok());
        Autosave { dir, id, _lock: lock, last: Instant::now(), rev: 0, busy: None }
    }

    /// Copias que dejaron sesiones que no se cerraron bien.
    pub fn orphans(&self) -> Vec<Orphan> {
        let mut v = Vec::new();
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("lock") || p.file_stem().and_then(|x| x.to_str()) == Some(&self.id) {
                continue;
            }
            let free = std::fs::OpenOptions::new().write(true).open(&p).map(|f| f.try_lock().is_ok()).unwrap_or(false);
            if !free {
                continue;
            }
            let (data, meta) = (p.with_extension("cota"), p.with_extension("json"));
            if !data.exists() {
                let _ = std::fs::remove_file(&p);
                let _ = std::fs::remove_file(&meta);
                continue;
            }
            let m: Value = std::fs::read_to_string(&meta).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
            let mins = data.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() / 60).unwrap_or(0);
            let when = match mins {
                0..=1 => "hace un momento".into(),
                2..=119 => format!("hace {mins} minutos"),
                120..=2879 => format!("hace {} horas", mins / 60),
                _ => format!("hace {} días", mins / 1440),
            };
            v.push(Orphan { data, name: m["nombre"].as_str().unwrap_or("Dibujo").into(), path: m["ruta"].as_str().map(PathBuf::from), when });
        }
        v
    }

    pub fn discard(o: &Orphan) {
        for ext in ["cota", "json", "lock"] {
            let _ = std::fs::remove_file(o.data.with_extension(ext));
        }
    }

    /// Borra la copia de esta sesión (ya se guardó o no hay nada que recuperar).
    pub fn clear(&mut self) {
        for ext in ["cota", "json"] {
            let _ = std::fs::remove_file(self.dir.join(&self.id).with_extension(ext));
        }
    }

    pub fn finish(&mut self) {
        // si hay una copia escribiéndose en segundo plano, esperarla para no dejarla huérfana
        if let Some(b) = self.busy.take() {
            let _ = b.recv_timeout(Duration::from_secs(20));
        }
        self.clear();
        self._lock = None;
        let _ = std::fs::remove_file(self.dir.join(format!("{}.lock", self.id)));
    }

    /// Guarda ya. Copiar el proyecto cuesta casi nada (listas compartidas); escribirlo va en otro hilo.
    pub fn save(&mut self, doc: &Project, path: Option<&Path>, rev: u64) {
        let base = self.dir.join(&self.id);
        let meta = json!({"nombre": doc.name, "ruta": path}).to_string();
        let doc = doc.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            if write_atomic(&base.with_extension("cota"), doc.to_json().as_bytes(), false).is_ok() {
                let _ = write_atomic(&base.with_extension("json"), meta.as_bytes(), false);
            }
            let _ = tx.send(());
        });
        self.busy = Some(rx);
        self.last = Instant::now();
        self.rev = rev;
    }

    fn writing(&mut self) -> bool {
        match &self.busy {
            Some(b) if matches!(b.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) => true,
            _ => {
                self.busy = None;
                false
            }
        }
    }
}

// ------------------------------------------------------------------ en la aplicación

impl App {
    /// Pide una acción que reemplaza el dibujo: si hay cambios sin guardar, primero pregunta.
    pub fn request(&mut self, p: Pending) {
        if self.dirty {
            self.ask = Some(p);
        } else {
            self.perform(p);
        }
    }

    pub fn perform(&mut self, p: Pending) {
        self.ask = None;
        match p {
            Pending::New => self.new_project(),
            Pending::OpenDialog => {
                if let Some(f) = self.pick_open() {
                    self.open_now(f);
                }
            }
            Pending::Open(f) => self.open_now(f),
            Pending::Sample => self.load_sample(),
            Pending::Quit => self.closing = true,
        }
    }

    fn remember(&mut self, p: &Path) {
        add_recent(p);
        self.recent = recents();
    }

    /// Reemplaza el documento y deja la aplicación en estado inicial.
    pub fn replace_doc(&mut self, doc: Project, path: Option<PathBuf>) {
        self.doc = doc;
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        self.selection.clear();
        self.tool = Tool::Select;
        self.active_layout = None;
        self.block_edit = None;
        self.view3d.reset();
        self.view3d.open = false;
        self.links.forget_errors();
        if let Some(d) = self.path.as_ref().and_then(|p| p.parent()) {
            cota_core::raster::add_dir(d);
        }
        self.hovered = None;
        self.grip = None;
        self.dwg_preview = None;
        self.dwg_pending = None;
        self.dialogs.forget_objects();
        self.changed();
        self.dirty = false;
        if let Some(a) = &mut self.autosave {
            a.clear();
        }
    }

    pub fn new_project(&mut self) {
        self.replace_doc(Project::new("Proyecto sin título"), None);
        self.view = ViewState { center: P2::new(0.0, 0.0), scale: 2.0 };
    }

    /// Abrir (con pregunta si se perderían cambios). Los puntos y LandXML se agregan al dibujo actual.
    pub fn open_path(&mut self, p: PathBuf) {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if matches!(ext.as_str(), "csv" | "txt" | "pnezd" | "xml" | "landxml") || Self::is_image(&ext) || Self::is_cloud(&ext) {
            self.insert_path(p);
        } else {
            self.request(Pending::Open(p));
        }
    }

    /// Abre un proyecto, DXF o DWG como dibujo nuevo, sin preguntar.
    pub fn open_now(&mut self, p: PathBuf) {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if let Some(d) = p.parent() {
            cota_core::raster::add_dir(d);
        }
        match ext.as_str() {
            "dwg" => return self.start_open_dwg(p, false),
            "csv" | "txt" | "pnezd" | "xml" | "landxml" => return self.insert_path(p),
            _ => {}
        }
        let bytes = match std::fs::read(&p) {
            Ok(b) => b,
            Err(e) => return self.error(format!("No se pudo leer {}: {e}", p.display())),
        };
        if ext == "dxf" {
            let mut doc = Project::new(&p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Dibujo".into()));
            match doc.import_dxf(&bytes) {
                Ok(m) => {
                    self.replace_doc(doc, None);
                    self.info(format!("{}: {}", p.display(), m));
                }
                Err(e) => return self.error(format!("No se pudo abrir {}: {e}", p.display())),
            }
        } else {
            match Project::from_json_report(&cota_core::points::decode_text(&bytes)) {
                Ok((doc, warns)) => {
                    self.replace_doc(doc, Some(p.clone()));
                    self.info(format!("Abierto {}", p.display()));
                    if !warns.is_empty() {
                        for w in warns {
                            self.warn(w);
                        }
                        self.warn("El archivo tenía partes dañadas y se recuperó lo demás. Revíselo y guárdelo con otro nombre.");
                        self.path = None;
                        self.dirty = true;
                    }
                }
                Err(e) => {
                    self.error(format!("No se pudo abrir {}: {e}", p.display()));
                    let bak = PathBuf::from(format!("{}.bak", p.display()));
                    if bak.exists() {
                        self.warn(format!("Hay una copia de la versión anterior: {}", bak.display()));
                    }
                    return;
                }
            }
        }
        self.remember(&p);
        self.zoom_extents();
        self.hint_map();
    }

    /// Agrega el contenido de un archivo al dibujo abierto.
    pub fn insert_path(&mut self, p: PathBuf) {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if let Some(d) = p.parent() {
            cota_core::raster::add_dir(d);
        }
        if ext == "dwg" {
            return self.start_open_dwg(p, true);
        }
        if Self::is_image(&ext) {
            return self.attach_image(p);
        }
        if Self::is_cloud(&ext) {
            return self.attach_cloud(p);
        }
        let bytes = match std::fs::read(&p) {
            Ok(b) => b,
            Err(e) => return self.error(format!("No se pudo leer {}: {e}", p.display())),
        };
        if matches!(ext.as_str(), "csv" | "txt" | "pnezd") {
            self.dialogs.import_points.open_with(p, cota_core::points::decode_text(&bytes));
            return;
        }
        self.checkpoint();
        let r = if ext == "dxf" { self.doc.import_dxf(&bytes) } else { self.doc.import_landxml(&cota_core::landxml::decode(&bytes)) };
        match r {
            Ok(m) => {
                self.info(m);
                self.changed();
                self.zoom_extents();
            }
            Err(e) => {
                self.undo.pop();
                self.error(e);
            }
        }
    }

    pub fn save(&mut self, as_new: bool) -> bool {
        if self.block_edit.is_some() {
            self.warn("Está editando un bloque: guárdelo o cancele antes de guardar el proyecto");
            return false;
        }
        let path = if as_new || self.path.is_none() {
            rfd::FileDialog::new().add_filter("Proyecto Cota 3D", &["cota"]).set_file_name(format!("{}.cota", safe_name(&self.doc.name))).save_file()
        } else {
            self.path.clone()
        };
        let Some(mut p) = path else { return false };
        if p.extension().and_then(|e| e.to_str()) != Some("cota") {
            // «obra.v2» no es una extensión: se agrega .cota, no se reemplaza
            p = PathBuf::from(format!("{}.cota", p.display()));
        }
        self.save_to(p)
    }

    pub fn save_to(&mut self, p: PathBuf) -> bool {
        match write_atomic(&p, self.doc.to_json().as_bytes(), true) {
            Ok(_) => {
                self.info(format!("Guardado en {}", p.display()));
                self.remember(&p);
                self.path = Some(p);
                self.dirty = false;
                if let Some(a) = &mut self.autosave {
                    a.clear();
                }
                true
            }
            Err(e) => {
                self.error(format!("No se pudo guardar en {}: {e}. El dibujo sigue abierto y sin guardar.", p.display()));
                false
            }
        }
    }

    fn pick_open(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Todos los compatibles", &["cota", "dwg", "dxf", "xml", "csv", "txt", "las", "laz", "xyz", "png", "jpg", "jpeg", "tif", "tiff"])
            .add_filter("Proyecto Cota 3D", &["cota"])
            .add_filter("Dibujo DWG", &["dwg"])
            .add_filter("Dibujo DXF", &["dxf"])
            .add_filter("LandXML", &["xml"])
            .add_filter("Puntos", &["csv", "txt"])
            .add_filter("Nubes de puntos", &["las", "laz", "xyz", "asc", "pts"])
            .add_filter("Imágenes", &["png", "jpg", "jpeg", "tif", "tiff", "bmp"])
            .pick_file()
    }

    /// Autoguardado, cierre de ventana y archivos arrastrados. Una vez por cuadro.
    pub fn file_tasks(&mut self, ctx: &egui::Context) {
        let due = match &mut self.autosave {
            Some(a) => self.dirty && a.rev != self.rev && a.last.elapsed() > AUTOSAVE && !a.writing(),
            None => false,
        };
        if due {
            let (doc, path, rev) = (self.doc.clone(), self.path.clone(), self.rev);
            if let Some(a) = &mut self.autosave {
                a.save(&doc, path.as_deref(), rev);
            }
        }
        if self.dirty && self.autosave.is_some() {
            ctx.request_repaint_after(Duration::from_secs(30));
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            if self.dirty {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.ask = Some(Pending::Quit);
            } else {
                self.closing = true;
            }
        }
        if self.closing {
            if let Some(mut a) = self.autosave.take() {
                a.finish();
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if let Some(p) = dropped.into_iter().next() {
            self.open_path(p);
        }
    }

    /// Ventanas de este módulo: guardar cambios y recuperar una sesión que se cayó.
    pub fn file_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.ask.clone() {
            let name = self.path.as_ref().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| self.doc.name.clone());
            let mut act = 0;
            modal(ctx, "guardar_cambios", |ui| {
                ui.label(RichText::new(format!("¿Guardar los cambios de «{name}»?")).size(16.0).strong());
                ui.add_space(4.0);
                ui.label(RichText::new("Si no los guarda, se pierden.").color(theme::MUTED));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Guardar").strong().color(egui::Color32::WHITE)).fill(theme::PRIMARY).min_size(egui::vec2(96.0, 28.0))).clicked() {
                        act = 1;
                    }
                    if ui.add(egui::Button::new("No guardar").min_size(egui::vec2(96.0, 28.0))).clicked() {
                        act = 2;
                    }
                    if ui.add(egui::Button::new("Cancelar").min_size(egui::vec2(96.0, 28.0))).clicked() {
                        act = 3;
                    }
                });
            });
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                act = 3;
            }
            match act {
                1 => {
                    if self.save(false) {
                        self.perform(p);
                    }
                }
                2 => {
                    self.dirty = false;
                    self.perform(p);
                }
                3 => self.ask = None,
                _ => {}
            }
            return;
        }
        if let Some(o) = self.orphans.first().cloned() {
            let mut act = 0;
            modal(ctx, "recuperar", |ui| {
                ui.label(RichText::new("Cota 3D se cerró sin guardar").size(16.0).strong());
                ui.add_space(4.0);
                ui.label(format!("Hay una copia automática de «{}», {}.", o.name, o.when));
                if let Some(p) = &o.path {
                    ui.label(RichText::new(p.display().to_string()).color(theme::MUTED).size(12.0));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Recuperar").strong().color(egui::Color32::WHITE)).fill(theme::PRIMARY).min_size(egui::vec2(96.0, 28.0))).clicked() {
                        act = 1;
                    }
                    if ui.add(egui::Button::new("Descartar copia").min_size(egui::vec2(96.0, 28.0))).clicked() {
                        act = 2;
                    }
                    if ui.add(egui::Button::new("Después").min_size(egui::vec2(96.0, 28.0))).clicked() {
                        act = 3;
                    }
                });
            });
            match act {
                1 => {
                    self.orphans.remove(0);
                    self.recover(&o);
                }
                2 => {
                    Autosave::discard(&o);
                    self.orphans.remove(0);
                }
                3 => self.orphans.clear(),
                _ => {}
            }
        }
    }

    pub fn recover(&mut self, o: &Orphan) {
        match std::fs::read_to_string(&o.data).map_err(|e| e.to_string()).and_then(|s| Project::from_json_report(&s)) {
            Ok((doc, warns)) => {
                self.replace_doc(doc, o.path.clone());
                // recuperado ≠ guardado: queda marcado hasta que el usuario lo guarde
                self.dirty = true;
                self.info(format!("Recuperado «{}». Guárdelo para conservarlo.", o.name));
                warns.into_iter().for_each(|w| self.warn(w));
                if let Some(a) = &mut self.autosave {
                    let (d, p, r) = (self.doc.clone(), self.path.clone(), self.rev);
                    a.save(&d, p.as_deref(), r);
                }
                Autosave::discard(o);
                self.zoom_extents();
            }
            Err(e) => self.error(format!("No se pudo recuperar la copia {}: {e}", o.data.display())),
        }
    }

    /// ¿Dibujo recién creado, sin nada? Entonces el lienzo muestra la pantalla de inicio.
    pub fn is_blank(&self) -> bool {
        let d = &self.doc;
        !self.dirty && self.path.is_none() && d.entities.is_empty() && d.points.is_empty() && d.surfaces.is_empty() && d.alignments.is_empty() && self.tool == Tool::Select && self.job_rx.is_none()
    }

    /// Pantalla de inicio sobre el lienzo vacío.
    pub fn start_screen(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        if !self.show_start || !self.is_blank() {
            return;
        }
        let mut action: Option<Pending> = None;
        let mut hide = false;
        let w = 620.0_f32.min(rect.width() - 40.0);
        if w < 300.0 {
            return;
        }
        let list: Vec<PathBuf> = self.recent.clone();
        let area = egui::Area::new(egui::Id::unique("inicio")).order(egui::Order::Middle).fixed_pos(rect.center() - egui::vec2(w / 2.0, 190.0_f32.min(rect.height() / 2.0 - 10.0)));
        area.show(ui.ctx(), |ui| {
            egui::Frame::default().fill(theme::PANEL).stroke(egui::Stroke::new(1.0, theme::BORDER)).corner_radius(8).inner_margin(egui::Margin::same(20)).show(ui, |ui| {
                ui.set_width(w - 40.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Cota 3D").size(22.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Dibujo en blanco").on_hover_text("Cierra esta pantalla y empieza a dibujar").clicked() {
                            hide = true;
                        }
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let b = |ui: &mut egui::Ui, t: &str, main: bool| {
                        let x = egui::Button::new(RichText::new(t).size(13.5).color(egui::Color32::WHITE)).min_size(egui::vec2(150.0, 32.0));
                        ui.add(if main { x.fill(theme::PRIMARY) } else { x }).clicked()
                    };
                    if b(ui, "Abrir archivo…", true) {
                        action = Some(Pending::OpenDialog);
                    }
                    if b(ui, "Importar puntos…", false) {
                        self.dialogs.import_points.pick();
                    }
                    if b(ui, "Proyecto de ejemplo", false) {
                        action = Some(Pending::Sample);
                    }
                });
                ui.add_space(14.0);
                ui.label(RichText::new("Recientes").strong());
                ui.add_space(2.0);
                if list.is_empty() {
                    ui.label(RichText::new("Aquí aparecerán los archivos que abra o guarde.").color(theme::MUTED));
                }
                egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                    for p in &list {
                        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
                        let exists = p.exists();
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, 4.0, theme::HOVER);
                        }
                        let ic = if name.to_lowercase().ends_with(".dwg") { crate::icons::Icon::Dwg } else if name.to_lowercase().ends_with(".dxf") { crate::icons::Icon::Dxf } else { crate::icons::Icon::Save };
                        crate::icons::paint(ui.painter(), egui::Rect::from_min_size(r.min + egui::vec2(8.0, 9.0), egui::vec2(20.0, 20.0)), ic);
                        let c = if exists { theme::TEXT } else { theme::MUTED };
                        ui.painter().text(r.min + egui::vec2(38.0, 4.0), egui::Align2::LEFT_TOP, &name, egui::FontId::proportional(13.5), c);
                        ui.painter().text(r.min + egui::vec2(38.0, 21.0), egui::Align2::LEFT_TOP, if exists { dir } else { format!("{dir}  (ya no está)") }, egui::FontId::proportional(11.0), theme::MUTED);
                        if resp.clicked() && exists {
                            action = Some(Pending::Open(p.clone()));
                        }
                    }
                });
                ui.add_space(10.0);
                ui.label(RichText::new("También puede arrastrar un archivo a esta ventana o escribir un comando.").color(theme::MUTED).size(12.0));
            });
        });
        if hide {
            self.show_start = false;
        }
        if let Some(a) = action {
            self.request(a);
        }
    }
}

/// Nombre de archivo sin caracteres que Windows no acepta.
pub fn safe_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 { '-' } else { c }).collect();
    let t = t.trim().trim_end_matches('.').to_string();
    if t.is_empty() { "Proyecto".into() } else { t }
}

/// Ventana modal centrada sobre un velo oscuro.
fn modal(ctx: &egui::Context, id: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Modal::new(egui::Id::unique(id)).frame(egui::Frame::default().fill(theme::PANEL).stroke(egui::Stroke::new(1.0, theme::BORDER)).corner_radius(8).inner_margin(egui::Margin::same(20))).show(ctx, |ui| {
        ui.set_width(380.0);
        body(ui)
    });
}

/// Escribe una imagen RGBA como PNG.
pub fn write_png(p: &std::path::Path, w: usize, h: usize, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(p).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().and_then(|mut w| w.write_image_data(rgba)).map_err(|e| e.to_string())
}
