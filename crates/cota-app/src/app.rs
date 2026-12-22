//! Estado de la aplicación y ventana principal: menú, cinta, Prospector, propiedades, línea de comandos.
use crate::dialogs::Dialogs;
use crate::theme;
use cota_core::cad::{ObjRef, Prim};
use cota_core::geom::{BBox, P2};
use cota_core::Project;
use egui::{Color32, RichText};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    Select,
    Line(Vec<P2>),
    Polyline(Vec<P2>),
    Circle(Vec<P2>),
    Arc(Vec<P2>),
    Text,
    CadPoint,
    Dim(Vec<P2>),
    Move { base: Option<P2> },
    Copy { base: Option<P2> },
    Rotate { base: Option<P2> },
    Scale { base: Option<P2> },
    Mirror(Vec<P2>),
    CogoPoint,
    Alignment(Vec<P2>),
    Breakline { surface: u64, pts: Vec<P2> },
    Boundary { surface: u64, pts: Vec<P2> },
    Structure { net: u64, last: Option<u64> },
    PressureNode { net: u64, last: Option<u64> },
    SpotElevation,
    StationOffset(u64),
    Distance(Vec<P2>),
    Area(Vec<P2>),
    PlaceProfileView(u64),
    PlaceSectionViews(u64),
    ZoomWindow(Option<P2>),
    Rect(Vec<P2>),
    Polygon { n: usize, inscribed: bool, center: Option<P2> },
    Offset { dist: f64, src: Option<u64> },
    Trim,
    Extend,
    Fillet { r: f64, first: Option<(u64, P2)> },
    Break,
    ArrayPolar { n: usize, total: f64 },
    IdPoint,
    Pan(Option<P2>),
    WaterDrop,
}

impl Tool {
    pub fn name(&self) -> &'static str {
        match self {
            Tool::Select => "Seleccionar",
            Tool::Line(_) => "Línea",
            Tool::Polyline(_) => "Polilínea",
            Tool::Circle(_) => "Círculo",
            Tool::Arc(_) => "Arco (3 puntos)",
            Tool::Text => "Texto",
            Tool::CadPoint => "Punto CAD",
            Tool::Dim(_) => "Cota alineada",
            Tool::Move { .. } => "Mover",
            Tool::Copy { .. } => "Copiar",
            Tool::Rotate { .. } => "Rotar",
            Tool::Scale { .. } => "Escala",
            Tool::Mirror(_) => "Simetría",
            Tool::CogoPoint => "Punto COGO",
            Tool::Alignment(_) => "Alineamiento por PI",
            Tool::Breakline { .. } => "Línea de quiebre",
            Tool::Boundary { .. } => "Contorno de superficie",
            Tool::Structure { .. } => "Trazar red por gravedad",
            Tool::PressureNode { .. } => "Trazar red a presión",
            Tool::SpotElevation => "Cota en un punto",
            Tool::StationOffset(_) => "Abscisa y desplazamiento",
            Tool::Distance(_) => "Distancia",
            Tool::Area(_) => "Área",
            Tool::PlaceProfileView(_) => "Ubicar vista de perfil",
            Tool::PlaceSectionViews(_) => "Ubicar vistas de sección",
            Tool::ZoomWindow(_) => "Zoom ventana",
            Tool::Rect(_) => "Rectángulo",
            Tool::Polygon { .. } => "Polígono",
            Tool::Offset { .. } => "Desfase",
            Tool::Trim => "Recortar",
            Tool::Extend => "Alargar",
            Tool::Fillet { .. } => "Empalme",
            Tool::Break => "Partir",
            Tool::ArrayPolar { .. } => "Matriz polar",
            Tool::IdPoint => "ID de punto",
            Tool::Pan(_) => "Encuadre",
            Tool::WaterDrop => "Gota de agua",
        }
    }
    pub fn prompt(&self) -> String {
        match self {
            Tool::Select => "Comando:".into(),
            Tool::Line(p) | Tool::Polyline(p) if p.is_empty() => "Precise el primer punto:".into(),
            Tool::Line(_) | Tool::Polyline(_) => "Precise el siguiente punto o [Enter = terminar, C = cerrar]:".into(),
            Tool::Circle(p) if p.is_empty() => "Precise el centro:".into(),
            Tool::Circle(_) => "Precise el radio (punto o número):".into(),
            Tool::Arc(p) => format!("Precise el punto {} del arco:", p.len() + 1),
            Tool::Text => "Precise el punto de inserción del texto:".into(),
            Tool::CadPoint => "Precise la ubicación del punto:".into(),
            Tool::Dim(p) => ["Primer origen de cota:", "Segundo origen de cota:", "Ubicación de la línea de cota:"][p.len().min(2)].into(),
            Tool::Move { base: None } | Tool::Copy { base: None } | Tool::Rotate { base: None } => "Precise el punto base:".into(),
            Tool::Move { .. } | Tool::Copy { .. } => "Precise el segundo punto:".into(),
            Tool::Rotate { .. } => "Precise el ángulo (grados) o un punto:".into(),
            Tool::Scale { base: None } => "Precise el punto base:".into(),
            Tool::Scale { .. } => "Escriba el factor de escala (o clic: la distancia al punto base es el factor):".into(),
            Tool::Mirror(p) if p.is_empty() => "Primer punto del eje de simetría:".into(),
            Tool::Mirror(_) => "Segundo punto del eje de simetría:".into(),
            Tool::CogoPoint => "Clic para crear un punto COGO (la cota sale de la superficie o del cuadro de propiedades):".into(),
            Tool::Alignment(p) => format!("PI {}: clic para agregar; Enter para terminar", p.len() + 1),
            Tool::Breakline { .. } | Tool::Boundary { .. } => "Clic para agregar vértices; Enter para terminar".into(),
            Tool::Structure { .. } => "Clic para ubicar un pozo (se conecta al anterior); Enter para terminar".into(),
            Tool::PressureNode { .. } => "Clic para ubicar un nudo/accesorio (se conecta al anterior); Enter para terminar".into(),
            Tool::SpotElevation => "Clic en la superficie para consultar cota y pendiente:".into(),
            Tool::StationOffset(_) => "Clic para consultar abscisa y desplazamiento:".into(),
            Tool::Distance(p) | Tool::Area(p) => format!("Punto {}: clic; Enter para terminar", p.len() + 1),
            Tool::PlaceProfileView(_) => "Clic para ubicar la esquina inferior izquierda de la vista de perfil:".into(),
            Tool::PlaceSectionViews(_) => "Clic para ubicar las vistas de sección:".into(),
            Tool::ZoomWindow(None) => "Primera esquina:".into(),
            Tool::ZoomWindow(_) => "Esquina opuesta:".into(),
            Tool::Rect(p) if p.is_empty() => "Precise la primera esquina:".into(),
            Tool::Rect(_) => "Precise la esquina opuesta:".into(),
            Tool::Polygon { center: None, n, .. } => format!("Polígono de {} lados: precise el centro:", n),
            Tool::Polygon { inscribed, .. } => if *inscribed { "Precise un vértice (inscrito en el círculo):".into() } else { "Precise el punto medio de un lado (circunscrito):".into() },
            Tool::Offset { src: None, dist } => format!("Desfase {:.3} m: designe el objeto (Enter termina):", dist),
            Tool::Offset { .. } => "Precise el lado hacia donde desfasar:".into(),
            Tool::Trim => "RECORTAR: designe la parte que quiere quitar (todo lo visible corta; Enter termina):".into(),
            Tool::Extend => "ALARGAR: designe el extremo que quiere prolongar (Enter termina):".into(),
            Tool::Fillet { first: None, r } => format!("EMPALME radio {:.3}: designe la primera línea:", r),
            Tool::Fillet { .. } => "Designe la segunda línea:".into(),
            Tool::Break => "PARTIR: designe el punto de corte sobre el objeto (Enter termina):".into(),
            Tool::ArrayPolar { n, total } => format!("Matriz polar de {} elementos en {:.0}°: precise el centro:", n, total),
            Tool::IdPoint => "Precise el punto:".into(),
            Tool::Pan(None) => "ENCUADRE: punto base (también puede arrastrar con el botón central):".into(),
            Tool::Pan(_) => "Segundo punto:".into(),
            Tool::WaterDrop => "GOTA DE AGUA: clic sobre la superficie (Enter termina):".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ribbon {
    Inicio,
    Insertar,
    Anotar,
    Modificar,
    Analizar,
    Vista,
    Gestionar,
    Salida,
    Topografia,
    Ferroviario,
    Transparentes,
    Express,
    Ayuda,
}

pub struct ViewState {
    pub center: P2,
    /// píxeles por metro
    pub scale: f64,
}

pub struct App {
    pub doc: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub undo: Vec<String>,
    pub redo: Vec<String>,
    pub rev: u64,
    pub cache_rev: u64,
    pub prims: Vec<Prim>,
    pub view: ViewState,
    pub tool: Tool,
    pub selection: Vec<ObjRef>,
    pub cmd: String,
    pub log: Vec<(Color32, String)>,
    pub ribbon: Ribbon,
    pub dialogs: Dialogs,
    pub snap: bool,
    pub ortho: bool,
    pub grid: bool,
    pub mouse_world: Option<P2>,
    pub snap_point: Option<P2>,
    pub zoom_request: Option<BBox>,
    pub show_prospector: bool,
    pub show_props: bool,
    pub last_command: String,
    pub text_height: f64,
    pub text_value: String,
    pub cogo_desc: String,
    pub cogo_elev: f64,
    pub pipe_diameter: f64,
    pub structure_kind: cota_core::pipes::StructureKind,
    pub fitting_kind: cota_core::pipes::FittingKind,
    pub alignment_radius: f64,
    pub view3d: crate::view3d::View3d,
    pub toolspace_tab: usize,
    pub active_layout: Option<u64>,
    pub paper_center: egui::Pos2,
    pub paper_scale: f32,
    pub paper_fit: bool,
    pub show_cmdline: bool,
    pub hovered: Option<ObjRef>,
    pub cmd_history: Vec<String>,
    pub job_rx: Option<std::sync::mpsc::Receiver<crate::dwg::Job>>,
    pub job_label: String,
    pub job_stage: String,
    /// Peticiones del conector MCP y respuesta pendiente de una captura de pantalla.
    pub mcp_rx: Option<std::sync::mpsc::Receiver<crate::mcp::Request>>,
    pub job_started: Option<std::time::Instant>,
    pub job_cancel: Option<crate::dwg::Cancel>,
    /// Vista previa de un DWG cargada: (documento anterior en JSON, revisión tras cargarla).
    pub dwg_preview: Option<(String, u64)>,
    /// Conversión definitiva que llegó cuando ya se había editado la vista previa.
    pub dwg_pending: Option<(std::path::PathBuf, String, Vec<u8>)>,
    pub dwg_version: String,
    pub hist_idx: Option<usize>,
}

impl App {
    pub fn new() -> Self {
        let mut a = App {
            doc: Project::new("Proyecto sin título"),
            path: None,
            dirty: false,
            undo: vec![],
            redo: vec![],
            rev: 1,
            cache_rev: 0,
            prims: vec![],
            view: ViewState { center: P2::new(0.0, 0.0), scale: 2.0 },
            tool: Tool::Select,
            selection: vec![],
            cmd: String::new(),
            log: vec![],
            ribbon: Ribbon::Inicio,
            dialogs: Dialogs::default(),
            snap: true,
            ortho: false,
            grid: false,
            mouse_world: None,
            snap_point: None,
            zoom_request: None,
            show_prospector: true,
            show_props: true,
            last_command: String::new(),
            text_height: 2.0,
            text_value: "Texto".into(),
            cogo_desc: "TN".into(),
            cogo_elev: 0.0,
            pipe_diameter: 0.2,
            structure_kind: cota_core::pipes::StructureKind::Manhole,
            fitting_kind: cota_core::pipes::FittingKind::Junction,
            alignment_radius: 30.0,
            view3d: Default::default(),
            toolspace_tab: 0,
            active_layout: None,
            paper_center: egui::pos2(0.0, 0.0),
            paper_scale: 1.0,
            paper_fit: true,
            show_cmdline: true,
            hovered: None,
            cmd_history: vec![],
            job_rx: None,
            job_label: String::new(),
            job_stage: String::new(),
            mcp_rx: None,
            job_started: None,
            job_cancel: None,
            dwg_preview: None,
            dwg_pending: None,
            dwg_version: "2018".into(),
            hist_idx: None,
        };
        a.info("Bienvenido a Cota 3D. Escriba AYUDA para ver los comandos, o use la cinta de opciones.");
        a
    }

    // ---------- mensajes ----------
    pub fn info(&mut self, s: impl Into<String>) {
        self.log.push((theme::TEXT, s.into()));
    }
    pub fn warn(&mut self, s: impl Into<String>) {
        self.log.push((theme::WARN, s.into()));
    }
    pub fn error(&mut self, s: impl Into<String>) {
        self.log.push((theme::ERROR, s.into()));
    }

    // ---------- deshacer ----------
    /// Llamar ANTES de modificar el documento.
    pub fn checkpoint(&mut self) {
        self.undo.push(self.doc.to_json());
        if self.undo.len() > 40 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    /// Llamar DESPUÉS de modificar el documento.
    pub fn changed(&mut self) {
        self.rev += 1;
        self.dirty = true;
    }
    pub fn do_undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.redo.push(self.doc.to_json());
            if let Ok(p) = Project::from_json(&s) {
                self.doc = p;
            }
            self.selection.clear();
            self.changed();
            self.info("Deshacer");
        } else {
            self.warn("No hay nada que deshacer");
        }
    }
    pub fn do_redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.undo.push(self.doc.to_json());
            if let Ok(p) = Project::from_json(&s) {
                self.doc = p;
            }
            self.changed();
            self.info("Rehacer");
        } else {
            self.warn("No hay nada que rehacer");
        }
    }

    // ---------- archivos ----------
    pub fn new_project(&mut self) {
        self.doc = Project::new("Proyecto sin título");
        self.path = None;
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.selection.clear();
        self.view = ViewState { center: P2::new(0.0, 0.0), scale: 2.0 };
        self.changed();
        self.dirty = false;
    }
    pub fn open_path(&mut self, p: PathBuf) {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext == "dwg" {
            self.start_open_dwg(p);
            return;
        }
        match std::fs::read(&p) {
            Ok(bytes) => {
                let r = match ext.as_str() {
                    "dxf" => {
                        self.checkpoint();
                        self.doc.import_dxf(&bytes)
                    }
                    "xml" | "landxml" => {
                        self.checkpoint();
                        self.doc.import_landxml(&String::from_utf8_lossy(&bytes))
                    }
                    "csv" | "txt" | "pnezd" => {
                        self.dialogs.import_points.open_with(p.clone(), String::from_utf8_lossy(&bytes).to_string());
                        return;
                    }
                    _ => match Project::from_json(&String::from_utf8_lossy(&bytes)) {
                        Ok(doc) => {
                            self.doc = doc;
                            self.path = Some(p.clone());
                            self.undo.clear();
                            self.redo.clear();
                            self.selection.clear();
                            Ok(format!("Abierto {}", p.display()))
                        }
                        Err(e) => Err(e),
                    },
                };
                match r {
                    Ok(m) => self.info(m),
                    Err(e) => self.error(e),
                }
                self.changed();
                if ext == "cota" || ext.is_empty() || ext == "json" {
                    self.dirty = false;
                }
                self.zoom_extents();
            }
            Err(e) => self.error(format!("No se pudo leer {}: {e}", p.display())),
        }
    }
    pub fn save(&mut self, as_new: bool) {
        let path = if as_new || self.path.is_none() {
            rfd::FileDialog::new().add_filter("Proyecto Cota 3D", &["cota"]).set_file_name(format!("{}.cota", self.doc.name)).save_file()
        } else {
            self.path.clone()
        };
        if let Some(mut p) = path {
            if p.extension().is_none() {
                p.set_extension("cota");
            }
            match std::fs::write(&p, self.doc.to_json()) {
                Ok(_) => {
                    self.info(format!("Guardado en {}", p.display()));
                    self.path = Some(p);
                    self.dirty = false;
                }
                Err(e) => self.error(format!("No se pudo guardar: {e}")),
            }
        }
    }
    pub fn open_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Todos los compatibles", &["cota", "dwg", "dxf", "xml", "csv", "txt"])
            .add_filter("Proyecto Cota 3D", &["cota"])
            .add_filter("Dibujo DWG", &["dwg"])
            .add_filter("Dibujo DXF", &["dxf"])
            .add_filter("LandXML", &["xml"])
            .add_filter("Puntos", &["csv", "txt"])
            .pick_file()
        {
            self.open_path(p);
        }
    }
    pub fn save_bytes(&mut self, name: &str, filter: (&str, &str), bytes: &[u8]) {
        if let Some(p) = rfd::FileDialog::new().add_filter(filter.0, &[filter.1]).set_file_name(name).save_file() {
            match std::fs::write(&p, bytes) {
                Ok(_) => self.info(format!("Exportado {}", p.display())),
                Err(e) => self.error(format!("No se pudo escribir: {e}")),
            }
        }
    }

    // ---------- DWG (en segundo plano) ----------
    pub fn start_open_dwg(&mut self, path: PathBuf) {
        if self.job_rx.is_some() {
            self.warn("Ya hay una conversión DWG en curso");
            return;
        }
        let Some(conv) = crate::dwg::detect().into_iter().next() else {
            self.error("No hay un convertidor DWG instalado.");
            self.dialogs.report = Some(("Compatibilidad con DWG".into(), crate::dwg::HOW_TO.into()));
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let label = conv.label();
        self.job_label = format!("Abriendo {} con {}", path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), label);
        self.job_stage = String::new();
        self.job_started = Some(std::time::Instant::now());
        self.dwg_preview = None;
        self.info(self.job_label.clone());
        let cancel: crate::dwg::Cancel = Default::default();
        self.job_cancel = Some(cancel.clone());
        std::thread::spawn(move || crate::dwg::open_dwg_staged(conv, path, tx, cancel));
        self.job_rx = Some(rx);
    }

    pub fn start_save_dwg(&mut self, version: Option<String>) {
        if self.job_rx.is_some() {
            self.warn("Ya hay una conversión DWG en curso");
            return;
        }
        let Some(conv) = crate::dwg::detect().into_iter().next() else {
            self.error("No hay un convertidor DWG instalado.");
            self.dialogs.report = Some(("Compatibilidad con DWG".into(), crate::dwg::HOW_TO.into()));
            return;
        };
        let version = version.filter(|v| crate::dwg::VERSIONS.contains(&v.as_str())).unwrap_or_else(|| self.dwg_version.clone());
        let Some(mut dest) = rfd::FileDialog::new().add_filter(&format!("Dibujo DWG {}", version), &["dwg"]).set_file_name(format!("{}.dwg", self.doc.name)).save_file() else { return };
        if dest.extension().is_none() {
            dest.set_extension("dwg");
        }
        let dxf = self.doc.export_dxf(true);
        let (tx, rx) = std::sync::mpsc::channel();
        let label = conv.label();
        self.job_label = format!("Guardando DWG {} con {}", version, label);
        self.job_stage = String::new();
        self.job_started = Some(std::time::Instant::now());
        self.job_cancel = None;
        self.info(self.job_label.clone());
        std::thread::spawn(move || {
            let result = crate::dwg::dxf_to_dwg(&conv, &dxf, &dest, &version);
            let _ = tx.send(crate::dwg::Job::Saved { path: dest, conv: label, result });
        });
        self.job_rx = Some(rx);
    }

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        if self.poll_jobs_now() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// Procesa los mensajes de las conversiones DWG. Devuelve si sigue alguna en curso.
    pub fn poll_jobs_now(&mut self) -> bool {
        loop {
            let Some(rx) = &self.job_rx else { return false };
            match rx.try_recv() {
                Ok(crate::dwg::Job::Stage(s)) => self.job_stage = s,
                Ok(crate::dwg::Job::Opened { path, conv, result, final_ }) => {
                    if final_ {
                        self.job_rx = None;
                        self.job_cancel = None;
                    }
                    match result {
                        Ok(bytes) => self.load_dwg_dxf(&path, &conv, &bytes, final_),
                        Err(e) if e.contains(crate::dwg::CANCELLED) => self.warn("Apertura del DWG cancelada"),
                        Err(e) => self.error(format!("No se pudo abrir el DWG: {e}")),
                    }
                }
                Ok(crate::dwg::Job::Saved { path, conv, result }) => {
                    self.job_rx = None;
                    match result {
                        Ok(()) => self.info(format!("DWG guardado en {} (con {})", path.display(), conv)),
                        Err(e) => self.error(format!("No se pudo guardar el DWG: {e}")),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.job_rx = None;
                    self.job_cancel = None;
                    return false;
                }
            }
        }
    }

    /// Atiende las peticiones del conector MCP (en el hilo de la interfaz).
    fn poll_mcp(&mut self, ctx: &egui::Context) {
        let mut reqs = Vec::new();
        if let Some(rx) = &self.mcp_rx {
            while let Ok(r) = rx.try_recv() {
                reqs.push(r);
            }
        }
        for r in reqs {
            if r.tool == "captura_pantalla" {
                let reply = r.reply;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    let b = crate::mcp::png_base64(&img);
                    let _ = reply.send(Ok(vec![crate::mcp::Content::Image(b), crate::mcp::Content::Text(format!("Captura de la ventana de Cota 3D ({}×{} px)", img.resolution()[0], img.resolution()[1]))]));
                })));
                ctx.request_repaint();
                continue;
            }
            let res = crate::mcp::call(self, &r.tool, &r.args);
            let _ = r.reply.send(res);
            ctx.request_repaint();
        }
    }

    fn elapsed_text(&self) -> String {
        let s = self.job_started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
        format!("{}:{:02}", s / 60, s % 60)
    }

    /// Carga la vista previa o la conversión definitiva de un DWG.
    fn load_dwg_dxf(&mut self, path: &std::path::Path, conv: &str, bytes: &[u8], final_: bool) {
        if final_ {
            if let Some((pre, rev)) = self.dwg_preview.take() {
                if self.rev != rev {
                    // el usuario ya editó la vista previa: no se le pisa el trabajo
                    self.dwg_pending = Some((path.to_path_buf(), conv.to_string(), bytes.to_vec()));
                    self.dwg_preview = Some((pre, rev));
                    self.warn("Ya están listos los objetos de Civil 3D del DWG. Escriba CARGARCIVIL para reemplazar la vista previa (se pierden los cambios hechos sobre ella).");
                    return;
                }
                if let Ok(p) = Project::from_json(&pre) {
                    self.doc = p;
                }
            } else {
                self.checkpoint();
            }
        } else {
            self.dwg_preview = Some((self.doc.to_json(), 0));
            self.checkpoint();
        }
        let t = std::time::Instant::now();
        match self.doc.import_dxf(bytes) {
            Ok(m) => {
                let when = self.elapsed_text();
                if final_ {
                    self.info(format!("{} — {} (convertido con {}, {} en total; lectura {:.1} s)", path.display(), m, conv, when, t.elapsed().as_secs_f32()));
                } else {
                    self.info(format!("Vista previa de {} en {}: {}. Los objetos de Civil 3D (superficies, ejes, etiquetas, perfiles) siguen convirtiéndose; puede navegar mientras tanto.", path.display(), when, m));
                }
                if self.path.is_none() && self.doc.points.is_empty() && self.doc.surfaces.is_empty() {
                    if let Some(stem) = path.file_stem() {
                        self.doc.name = stem.to_string_lossy().to_string();
                    }
                }
            }
            Err(e) => self.error(e),
        }
        self.changed();
        self.zoom_extents();
        if !final_ {
            if let Some(p) = &mut self.dwg_preview {
                p.1 = self.rev;
            }
        }
    }

    /// CARGARCIVIL: aplica la conversión definitiva que quedó pendiente.
    pub fn apply_pending_dwg(&mut self) {
        let Some((path, conv, bytes)) = self.dwg_pending.take() else {
            self.warn("No hay ninguna conversión de DWG pendiente");
            return;
        };
        if let Some((pre, _)) = self.dwg_preview.take() {
            self.checkpoint();
            if let Ok(p) = Project::from_json(&pre) {
                self.doc = p;
            }
        }
        self.dwg_preview = None;
        self.load_dwg_dxf(&path, &conv, &bytes, true);
    }

    pub fn cancel_job(&mut self) {
        if let Some(c) = &self.job_cancel {
            c.store(true, std::sync::atomic::Ordering::Relaxed);
            self.job_stage = "Cancelando…".into();
        }
    }

    /// Zoom a la extensión. Si unos pocos objetos están muy lejos del resto (calcos de PDF, basura
    /// fuera de coordenadas), encuadra lo principal y avisa; ZOOM TODO muestra la extensión completa.
    pub fn zoom_extents(&mut self) {
        self.refresh_cache();
        let mut b = BBox::empty();
        for p in &self.prims {
            b.merge(&p.bbox());
        }
        if b.is_empty() {
            return;
        }
        if let Some(core) = robust_extents(&self.prims) {
            let (cw, ch) = (core.width().max(1.0), core.height().max(1.0));
            if b.width() > 20.0 * cw || b.height() > 20.0 * ch {
                let outside = self.prims.iter().filter(|p| !p.bbox().intersects(&core)).count();
                self.zoom_request = Some(core);
                self.log.push((theme::WARN, format!("Hay {} objetos muy lejos del dibujo principal (extensión total {:.0} × {:.0} m). Se encuadró lo principal; ZOOM TODO muestra todo.", outside, b.width(), b.height())));
                return;
            }
        }
        self.zoom_request = Some(b);
    }

    /// ZOOM TODO: extensión completa, sin descartar objetos lejanos.
    pub fn zoom_all(&mut self) {
        self.refresh_cache();
        let mut b = BBox::empty();
        for p in &self.prims {
            b.merge(&p.bbox());
        }
        if !b.is_empty() {
            self.zoom_request = Some(b);
        }
    }

    pub fn refresh_cache(&mut self) {
        if self.cache_rev != self.rev {
            self.prims = self.doc.render();
            self.cache_rev = self.rev;
        }
    }

    pub fn set_tool(&mut self, t: Tool) {
        self.tool = t;
        let p = self.tool.prompt();
        self.info(format!("{}: {}", self.tool.name(), p));
    }

    pub fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.checkpoint();
        let sel = std::mem::take(&mut self.selection);
        let mut n = 0;
        for r in sel {
            match self.doc.delete(r) {
                Ok(_) => n += 1,
                Err(e) => self.error(e),
            }
        }
        // los cambios de red recalculan bateas
        let ids: Vec<u64> = self.doc.pipe_networks.iter().map(|n| n.id).collect();
        for id in ids {
            self.doc.refresh_network(id);
        }
        self.info(format!("{} objetos borrados", n));
        self.changed();
    }

    /// Como en AutoCAD: lo que se escribe sin tener otro campo activo va a la línea de comandos.
    pub fn capture_typing(&mut self, ctx: &egui::Context) {
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        let mut submit = false;
        for ev in events {
            match ev {
                egui::Event::Text(t) => {
                    for ch in t.chars() {
                        if ch == ' ' {
                            let first = self.cmd.split_whitespace().next().unwrap_or("").to_string();
                            let has_args = crate::commands::takes_args(&first) && self.tool == Tool::Select;
                            if self.cmd.is_empty() || !has_args {
                                // el espacio funciona como Enter
                                submit = true;
                                break;
                            }
                            self.cmd.push(' ');
                        } else if !ch.is_control() {
                            self.cmd.push(ch);
                            self.hist_idx = None;
                        }
                    }
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command => match key {
                    egui::Key::Backspace => {
                        self.cmd.pop();
                    }
                    egui::Key::Enter => submit = true,
                    egui::Key::Tab => {
                        if let Some((name, _)) = crate::commands::suggestions(&self.cmd).first() {
                            self.cmd = name.to_string();
                        }
                    }
                    egui::Key::ArrowUp if !self.cmd_history.is_empty() => {
                        let i = match self.hist_idx {
                            None => self.cmd_history.len() - 1,
                            Some(i) => i.saturating_sub(1),
                        };
                        self.hist_idx = Some(i);
                        self.cmd = self.cmd_history[i].clone();
                    }
                    egui::Key::ArrowDown => {
                        if let Some(i) = self.hist_idx {
                            if i + 1 < self.cmd_history.len() {
                                self.hist_idx = Some(i + 1);
                                self.cmd = self.cmd_history[i + 1].clone();
                            } else {
                                self.hist_idx = None;
                                self.cmd.clear();
                            }
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
            if submit {
                break;
            }
        }
        if submit {
            self.submit_cmd();
        }
    }

    /// Ejecuta lo escrito; si está vacío termina la herramienta o repite el último comando.
    pub fn submit_cmd(&mut self) {
        let c = std::mem::take(&mut self.cmd);
        self.hist_idx = None;
        if c.trim().is_empty() {
            if self.tool != Tool::Select {
                self.finish_tool(true);
            } else if !self.last_command.is_empty() {
                let lc = self.last_command.clone();
                crate::commands::run(self, &lc);
            }
        } else {
            crate::commands::run(self, &c);
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let (undo, redo, save, open, new, del, esc, f3, f8, zoom_e) = ctx.input(|i| {
            let c = i.modifiers.command;
            (
                c && i.key_pressed(egui::Key::Z),
                c && i.key_pressed(egui::Key::Y),
                c && i.key_pressed(egui::Key::S),
                c && i.key_pressed(egui::Key::O),
                c && i.key_pressed(egui::Key::N),
                i.key_pressed(egui::Key::Delete),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::F3),
                i.key_pressed(egui::Key::F8),
                i.key_pressed(egui::Key::F7) && false,
            )
        });
        let typing = ctx.memory(|m| m.focused().is_some()) && !ctx.memory(|m| m.has_focus(egui::Id::unique("cmdline")));
        if undo && !typing {
            self.do_undo();
        }
        if redo && !typing {
            self.do_redo();
        }
        if save {
            self.save(false);
        }
        if open {
            self.open_dialog();
        }
        if new {
            self.new_project();
        }
        if del && !typing && self.cmd.is_empty() {
            self.delete_selection();
        }
        if esc {
            if self.tool != Tool::Select {
                self.finish_tool(false);
            } else {
                self.selection.clear();
            }
            self.cmd.clear();
        }
        if f3 {
            self.snap = !self.snap;
            self.info(format!("Referencia a objetos {}", if self.snap { "activada" } else { "desactivada" }));
        }
        if f8 {
            self.ortho = !self.ortho;
            self.info(format!("Ortogonal {}", if self.ortho { "activado" } else { "desactivado" }));
        }
        let _ = zoom_e;
    }

    // ---------------- paneles ----------------
    pub fn window_title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| format!("{}.cota", self.doc.name));
        format!("Cota 3D  —  {}{}", name, if self.dirty { " *" } else { "" })
    }

    fn tree_node(ui: &mut egui::Ui, ic: crate::icons::Icon, text: impl Into<String>, selected: bool) -> egui::Response {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            crate::icons::icon(ui, ic, 15.0);
            ui.selectable_label(selected, RichText::new(text.into()).size(12.5))
        })
        .inner
    }

    fn collection(ui: &mut egui::Ui, id: &str, ic: crate::icons::Icon, title: String, open: bool, body: impl FnOnce(&mut egui::Ui)) {
        let idd = ui.make_persistent_id(id);
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), idd, open)
            .show_header(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                crate::icons::icon(ui, ic, 15.0);
                ui.label(RichText::new(title).size(12.5));
            })
            .body(|ui| body(ui));
    }

    fn toolspace(&mut self, ui: &mut egui::Ui) {
        // pestañas verticales a la izquierda, contenido a la derecha
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (strip, _) = ui.allocate_exact_size(egui::vec2(24.0, ui.available_height()), egui::Sense::hover());
            ui.painter().rect_filled(strip, 0.0, theme::TABSTRIP);
            let mut y = strip.top() + 4.0;
            for (i, name) in ["Prospector", "Configuración", "Caja de herramientas"].iter().enumerate() {
                let galley = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(12.0), theme::TEXT);
                let h = galley.size().x + 18.0;
                let r = egui::Rect::from_min_size(egui::pos2(strip.left(), y), egui::vec2(24.0, h));
                let resp = ui.interact(r, ui.scope_id().with(("ts_tab", i)), egui::Sense::click());
                let sel = self.toolspace_tab == i;
                if sel {
                    ui.painter().rect_filled(r, 0.0, theme::PANEL);
                    ui.painter().line_segment([r.left_top(), r.left_bottom()], egui::Stroke::new(2.0, theme::ACCENT));
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 0.0, theme::HOVER);
                }
                let col = if sel { theme::TEXT } else { theme::MUTED };
                let g2 = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(12.0), col);
                let pos = egui::pos2(r.center().x - g2.size().y / 2.0, r.bottom() - 9.0);
                ui.painter().add(egui::Shape::Text(egui::epaint::TextShape::new(pos, g2, col).with_angle(-std::f32::consts::FRAC_PI_2)));
                if resp.clicked() {
                    self.toolspace_tab = i;
                }
                y += h + 2.0;
            }
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(["Prospector", "Configuración", "Caja de herramientas"][self.toolspace_tab]).strong().size(13.5));
                ui.separator();
                match self.toolspace_tab {
                    0 => self.prospector(ui),
                    1 => self.settings_tab(ui),
                    _ => self.toolbox_tab(ui),
                }
            });
        });
    }

    fn prospector(&mut self, ui: &mut egui::Ui) {
        use crate::icons::Icon as I;
        egui::ScrollArea::vertical().id_salt("prospector").show(ui, |ui| {
            let mut select: Option<ObjRef> = None;
            let mut open_dialog: Option<&str> = None;
            let mut zoom_to: Option<BBox> = None;
            let n_pts = self.doc.points.len();
            Self::collection(ui, "p_root", I::Folder, self.doc.name.clone(), true, |ui| {
                Self::collection(ui, "p_pts", I::Points, format!("Puntos ({})", n_pts), false, |ui| {
                    if ui.small_button("Editor de puntos…").clicked() {
                        open_dialog = Some("points");
                    }
                    for p in self.doc.points.iter().take(300) {
                        let r = ObjRef::Point(p.number);
                        if Self::tree_node(ui, I::CogoPoint, format!("{}  {:.2}  {}", p.number, p.elevation, p.desc), self.selection.contains(&r)).clicked() {
                            select = Some(r);
                        }
                    }
                    if n_pts > 300 {
                        ui.label(RichText::new(format!("… y {} más (use el editor)", n_pts - 300)).color(theme::MUTED));
                    }
                });
                Self::collection(ui, "p_grp", I::PointGroups, format!("Grupos de puntos ({})", self.doc.point_groups.len()), false, |ui| {
                    for g in &self.doc.point_groups {
                        if Self::tree_node(ui, I::PointGroups, format!("{} ({})", g.name, g.select(&self.doc.points).len()), false).clicked() {
                            open_dialog = Some("groups");
                        }
                    }
                });
                Self::collection(ui, "p_srf", I::Surface, format!("Superficies ({})", self.doc.surfaces.len()), true, |ui| {
                    for s in &self.doc.surfaces {
                        let r = ObjRef::Surface(s.id);
                        let resp = Self::tree_node(ui, I::Surface, &s.name, self.selection.contains(&r));
                        if resp.clicked() {
                            select = Some(r);
                        }
                        if resp.double_clicked() {
                            zoom_to = Some(s.tin.bbox());
                        }
                    }
                });
                Self::collection(ui, "p_al", I::Alignment, format!("Alineamientos ({})", self.doc.alignments.len()), true, |ui| {
                    for a in &self.doc.alignments {
                        let r = ObjRef::Alignment(a.id);
                        let resp = Self::tree_node(ui, I::Alignment, format!("{}  ({:.1} m)", a.name, a.length()), self.selection.contains(&r));
                        if resp.clicked() {
                            select = Some(r);
                        }
                        if resp.double_clicked() {
                            zoom_to = Some(BBox::from_points(a.polyline(5.0)));
                        }
                        ui.indent(("prof", a.id), |ui| {
                            for p in self.doc.profiles.iter().filter(|p| p.alignment_id == a.id) {
                                if Self::tree_node(ui, I::Profile, &p.name, false).clicked() {
                                    open_dialog = Some("profile");
                                }
                            }
                            for v in self.doc.profile_views.iter().filter(|p| p.alignment_id == a.id) {
                                let r = ObjRef::ProfileView(v.id);
                                if Self::tree_node(ui, I::ProfileView, &v.name, self.selection.contains(&r)).clicked() {
                                    select = Some(r);
                                }
                            }
                        });
                    }
                });
                Self::collection(ui, "p_asm", I::Assembly, format!("Ensamblajes ({})", self.doc.assemblies.len()), false, |ui| {
                    for a in &self.doc.assemblies {
                        if Self::tree_node(ui, I::Assembly, &a.name, false).clicked() {
                            open_dialog = Some("assembly");
                        }
                    }
                });
                Self::collection(ui, "p_cor", I::Corridor, format!("Obras lineales ({})", self.doc.corridors.len()), false, |ui| {
                    for c in &self.doc.corridors {
                        let r = ObjRef::Corridor(c.id);
                        if Self::tree_node(ui, I::Corridor, format!("{} ({} secciones)", c.name, c.sections.len()), self.selection.contains(&r)).clicked() {
                            select = Some(r);
                        }
                    }
                });
                Self::collection(ui, "p_sec", I::SampleLines, format!("Grupos de líneas de muestreo ({})", self.doc.sample_groups.len()), false, |ui| {
                    for g in &self.doc.sample_groups {
                        if Self::tree_node(ui, I::SampleLines, format!("{} ({})", g.name, g.sections.len()), false).clicked() {
                            open_dialog = Some("sections");
                        }
                    }
                });
                Self::collection(ui, "p_net", I::PipeNetwork, format!("Redes de tuberías ({})", self.doc.pipe_networks.len()), false, |ui| {
                    for n in &self.doc.pipe_networks {
                        Self::collection(ui, &format!("net{}", n.id), I::PipeNetwork, format!("{} — {}", n.name, n.kind.label()), false, |ui| {
                            for s in &n.structures {
                                let r = ObjRef::Structure(n.id, s.id);
                                if Self::tree_node(ui, I::Structure, &s.name, self.selection.contains(&r)).clicked() {
                                    select = Some(r);
                                }
                            }
                            for p in &n.pipes {
                                let r = ObjRef::Pipe(n.id, p.id);
                                if Self::tree_node(ui, I::Pipe, format!("{} Ø{:.0}", p.name, p.diameter * 1000.0), self.selection.contains(&r)).clicked() {
                                    select = Some(r);
                                }
                            }
                        });
                    }
                });
                Self::collection(ui, "p_pres", I::PressureNetwork, format!("Redes a presión ({})", self.doc.pressure_networks.len()), false, |ui| {
                    for n in &self.doc.pressure_networks {
                        if Self::tree_node(ui, I::PressureNetwork, format!("{} ({} nudos)", n.name, n.nodes.len()), false).clicked() {
                            open_dialog = Some("pressure");
                        }
                    }
                });
                Self::collection(ui, "p_lay", I::Layout, format!("Presentaciones ({})", self.doc.layouts.len()), false, |ui| {
                    for l in &self.doc.layouts {
                        let resp = Self::tree_node(ui, I::Layout, format!("{} ({} 1:{:.0})", l.name, l.paper, l.scale), self.active_layout == Some(l.id));
                        if resp.clicked() {
                            self.active_layout = Some(l.id);
                            self.paper_fit = true;
                        }
                    }
                });
                Self::collection(ui, "p_ent", I::Entities, format!("Entidades AutoCAD ({})", self.doc.entities.len()), false, |ui| {
                    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
                    for e in &self.doc.entities {
                        *counts.entry(e.geom.type_name()).or_insert(0) += 1;
                    }
                    for (k, v) in counts {
                        ui.label(RichText::new(format!("{}: {}", k, v)).size(12.0));
                    }
                });
            });
            if let Some(r) = select {
                if ui.input(|i| i.modifiers.shift) {
                    if !self.selection.contains(&r) {
                        self.selection.push(r);
                    }
                } else {
                    self.selection = vec![r];
                }
            }
            if let Some(b) = zoom_to {
                if !b.is_empty() {
                    self.active_layout = None;
                    self.zoom_request = Some(b);
                }
            }
            match open_dialog {
                Some("points") => self.dialogs.points_table = true,
                Some("groups") => self.dialogs.point_groups = true,
                Some("profile") => self.dialogs.profile.open = true,
                Some("assembly") => self.dialogs.assembly.open = true,
                Some("sections") => self.dialogs.sections.open = true,
                Some("pressure") => self.dialogs.pressure.open = true,
                _ => {}
            }
        });
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        use crate::icons::Icon as I;
        egui::ScrollArea::vertical().id_salt("settings_tab").show(ui, |ui| {
            Self::collection(ui, "s_dwg", I::Settings, self.doc.name.clone(), true, |ui| {
                ui.label(RichText::new("Sistema de coordenadas").color(theme::MUTED).size(11.5));
                ui.label(RichText::new(&self.doc.settings.coordinate_system).size(12.0));
                egui::Grid::new("s_grid").striped(true).num_columns(2).min_col_width(120.0).show(ui, |ui| {
                    ui.label("Unidades");
                    ui.label("Metros");
                    ui.end_row();
                    ui.label("Escala de anotación");
                    ui.label(format!("1:{:.0}", self.doc.settings.annotation_scale));
                    ui.end_row();
                    ui.label("Altura de texto");
                    ui.label(format!("{:.1} mm", self.doc.settings.text_height_mm));
                    ui.end_row();
                });
                if ui.button("Editar configuración del dibujo…").clicked() {
                    self.dialogs.settings = true;
                }
            });
            Self::collection(ui, "s_srf", I::Surface, "Superficie — estilos".into(), true, |ui| {
                for s in &self.doc.surfaces {
                    if Self::tree_node(ui, I::SurfaceProps, format!("{}: curvas cada {:.2} m", s.name, s.style.minor_interval), false).clicked() {
                        self.dialogs.surface_props.surface = Some(s.id);
                        self.dialogs.surface_props.open = true;
                    }
                }
            });
            Self::collection(ui, "s_al", I::Alignment, "Alineamiento — criterios de diseño".into(), false, |ui| {
                for a in &self.doc.alignments {
                    if Self::tree_node(ui, I::AlignEdit, format!("{}: {:.0} km/h, e = {:.0} %", a.name, a.design_speed, a.e_max * 100.0), false).clicked() {
                        self.dialogs.alignment.alignment = Some(a.id);
                        self.dialogs.alignment.open = true;
                    }
                }
            });
            Self::collection(ui, "s_net", I::PipeNetwork, "Red de tuberías — reglas".into(), false, |ui| {
                for n in &self.doc.pipe_networks {
                    if Self::tree_node(ui, I::PipeNetwork, format!("{}: cob. {:.2} m, S mín. {:.2} %", n.name, n.rules.min_cover, n.rules.min_slope * 100.0), false).clicked() {
                        self.dialogs.network.network = Some(n.id);
                        self.dialogs.network.open = true;
                    }
                }
            });
            Self::collection(ui, "s_lay", I::Layers, format!("Capas ({})", self.doc.layers.len()), false, |ui| {
                for l in &self.doc.layers {
                    ui.horizontal(|ui| {
                        let (r, p) = ui.allocate_painter(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        p.rect_filled(r.rect, 2.0, theme::rgb(cota_core::cad::aci_rgb(l.color)));
                        ui.label(RichText::new(&l.name).size(12.0).color(if l.on { theme::TEXT } else { theme::MUTED }));
                    });
                }
                if ui.button("Administrador de capas…").clicked() {
                    self.dialogs.layers = true;
                }
            });
        });
    }

    fn toolbox_tab(&mut self, ui: &mut egui::Ui) {
        use crate::icons::Icon as I;
        let mut cmd: Option<&str> = None;
        Self::collection(ui, "tb_rep", I::Report, "Administrador de informes".into(), true, |ui| {
            for (l, c) in [
                ("Informe de cantidades", "CANTIDADES"),
                ("Tabla de curvas horizontales", "TABLACURVAS"),
                ("Abscisas del alineamiento", "TABLAABSCISAS"),
                ("Tabla de PVI", "TABLAPVI"),
                ("Volúmenes por secciones", "TABLAVOLUMENES"),
                ("Informe de red de tuberías", "INFORMERED"),
                ("Informe de red a presión", "INFORMEPRESION"),
                ("Exportar puntos CSV", "EXPORTARPUNTOS"),
            ] {
                if Self::tree_node(ui, I::Report, l, false).clicked() {
                    cmd = Some(c);
                }
            }
        });
        Self::collection(ui, "tb_tools", I::Settings, "Herramientas".into(), true, |ui| {
            for (ic, l, c) in [(I::Hydrology, "Hidrología (racional)", "HIDROLOGIA"), (I::Interference, "Interferencias", "INTERFERENCIAS"), (I::Rotate, "Recalcular modelo", "RECALCULAR")] {
                if Self::tree_node(ui, ic, l, false).clicked() {
                    cmd = Some(c);
                }
            }
        });
        if let Some(c) = cmd {
            crate::commands::run(self, c);
        }
    }

    fn command_line(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("log").max_height(54.0).stick_to_bottom(true).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let start = self.log.len().saturating_sub(200);
            for (c, s) in &self.log[start..] {
                ui.label(RichText::new(s).color(*c).monospace().size(12.0));
            }
        });
        let sugg = if self.tool == Tool::Select { crate::commands::suggestions(&self.cmd) } else { vec![] };
        let mut picked: Option<&str> = None;
        let frame = egui::Frame::default().fill(theme::CMD_BG).corner_radius(3).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
            ui.horizontal(|ui| {
                crate::icons::icon(ui, crate::icons::Icon::CommandLine, 18.0);
                ui.label(RichText::new(self.tool.prompt()).color(theme::ACCENT).monospace());
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.cmd)
                        .id(egui::Id::unique("cmdline"))
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("Escriba un comando"),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.submit_cmd();
                    // devolver el foco al dibujo: lo siguiente que se escriba seguirá llegando aquí
                    resp.surrender_focus();
                }
                // cursor parpadeante cuando se escribe sin hacer clic en la línea
                if !resp.has_focus() && !self.cmd.is_empty() {
                    let t = ui.input(|i| i.time);
                    if (t * 2.0) as i64 % 2 == 0 {
                        let font = egui::TextStyle::Monospace.resolve(ui.style());
                        let w = ui.painter().layout_no_wrap(self.cmd.clone(), font, theme::TEXT).size().x;
                        let x = resp.rect.left() + w + 2.0;
                        ui.painter().line_segment([egui::pos2(x, resp.rect.top() + 2.0), egui::pos2(x, resp.rect.bottom() - 2.0)], egui::Stroke::new(1.5, theme::TEXT));
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                }
            });
        });
        if !sugg.is_empty() {
            let at = frame.response.rect.left_top();
            egui::Area::new(egui::Id::unique("cmd_sugg")).order(egui::Order::Foreground).fixed_pos(at).pivot(egui::Align2::LEFT_BOTTOM).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).fill(theme::PANEL_DARK).show(ui, |ui| {
                    ui.set_min_width(320.0);
                    for (i, (name, desc)) in sugg.iter().enumerate() {
                        let txt = RichText::new(format!("{:<16} {}", name, desc)).monospace().size(12.0).color(if i == 0 { theme::TEXT } else { theme::MUTED });
                        if ui.selectable_label(i == 0, txt).clicked() {
                            picked = Some(name);
                        }
                    }
                    ui.label(RichText::new("Enter o espacio ejecuta · Tab completa · ↑ historial").size(11.0).color(theme::MUTED));
                });
            });
        }
        if let Some(n) = picked {
            self.cmd.clear();
            crate::commands::run(self, n);
        }
    }

    fn status_toggle(ui: &mut egui::Ui, on: &mut bool, text: &str, tip: &str) {
        let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(11.5), if *on { theme::TEXT } else { theme::MUTED });
        let (r, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 14.0, 20.0), egui::Sense::click());
        if *on {
            ui.painter().rect_filled(r, 3.0, egui::Color32::from_rgb(0x2C, 0x5F, 0x9E));
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 3.0, theme::HOVER);
        }
        ui.painter().galley(r.center() - galley.size() / 2.0, galley, theme::TEXT);
        if resp.on_hover_text(tip).clicked() {
            *on = !*on;
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            match (self.active_layout, self.mouse_world) {
                (None, Some(m)) => {
                    ui.label(RichText::new(format!("{:.4}, {:.4}", m.x, m.y)).monospace().size(12.0));
                    if let Some(s) = self.doc.surfaces.iter().find(|s| !s.tin.is_empty()) {
                        if let Some(z) = s.tin.elevation_at(m) {
                            ui.label(RichText::new(format!(", {:.3}", z)).monospace().size(12.0).color(theme::MUTED));
                        }
                    }
                }
                _ => {
                    ui.label(RichText::new(" ").monospace());
                }
            }
            ui.separator();
            let mut model = self.active_layout.is_none();
            let label = if model { "MODELO" } else { "PAPEL" };
            Self::status_toggle(ui, &mut model, label, "Espacio modelo / presentación");
            if model && self.active_layout.is_some() {
                self.active_layout = None;
            }
            Self::status_toggle(ui, &mut self.grid, "REJILLA", "Rejilla");
            Self::status_toggle(ui, &mut self.ortho, "ORTO", "Modo ortogonal (F8)");
            Self::status_toggle(ui, &mut self.snap, "REFENT", "Referencia a objetos (F3)");
            ui.separator();
            ui.label(RichText::new("Escala de anotación").size(11.5).color(theme::MUTED));
            let cur = self.doc.settings.annotation_scale;
            egui::ComboBox::from_id_salt("annoscale").width(70.0).selected_text(format!("1:{:.0}", cur)).show_ui(ui, |ui| {
                for s in [100.0, 200.0, 250.0, 500.0, 750.0, 1000.0, 2000.0, 2500.0, 5000.0] {
                    if ui.selectable_label(cur == s, format!("1:{:.0}", s)).clicked() {
                        self.checkpoint();
                        self.doc.settings.annotation_scale = s;
                        self.changed();
                    }
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                Self::status_toggle(ui, &mut self.show_props, "PROPIEDADES", "Paleta de propiedades");
                Self::status_toggle(ui, &mut self.show_prospector, "TOOLSPACE", "Toolspace");
                ui.separator();
                ui.label(RichText::new(format!("Metros  ·  {}", self.doc.settings.coordinate_system)).color(theme::MUTED).size(11.0));
            });
        });
    }

    /// Abre ventanas al iniciar (útil para documentación y pruebas): COTA_DEMO=perfil,red,3d…
    pub fn demo(&mut self, list: &str) {
        for d in list.split(',') {
            match d.trim() {
                "perfil" => self.dialogs.profile.open = true,
                "red" => self.dialogs.network.open = true,
                "presion" => self.dialogs.pressure.open = true,
                "3d" => self.view3d.open = true,
                "plano" => self.dialogs.layout.open = true,
                "secciones" => self.dialogs.sections.open = true,
                "ensamblaje" => self.dialogs.assembly.open = true,
                "superficie" => self.dialogs.surface_props.open = true,
                "alineamiento" => self.dialogs.alignment.open = true,
                "corredor" => self.dialogs.corridor.open = true,
                "capas" => self.dialogs.layers = true,
                "papel" => {
                    self.active_layout = self.doc.layouts.first().map(|l| l.id);
                    self.paper_fit = true;
                }
                "seleccion" => {
                    if let Some(n) = self.doc.pipe_networks.first() {
                        if let Some(p) = n.pipes.get(2) {
                            self.selection = vec![ObjRef::Pipe(n.id, p.id)];
                        }
                    }
                }
                z if z.starts_with("pestana:") => {
                    self.ribbon = match &z[8..] {
                        "analizar" => Ribbon::Analizar,
                        "salida" => Ribbon::Salida,
                        "gestionar" => Ribbon::Gestionar,
                        "topografia" => Ribbon::Topografia,
                        "ferroviario" => Ribbon::Ferroviario,
                        "transparentes" => Ribbon::Transparentes,
                        "express" => Ribbon::Express,
                        "ayuda" => Ribbon::Ayuda,
                        "insertar" => Ribbon::Insertar,
                        "modificar" => Ribbon::Modificar,
                        "vista" => Ribbon::Vista,
                        "anotar" => Ribbon::Anotar,
                        _ => Ribbon::Inicio,
                    };
                }
                z if z.starts_with("presentacion:") => {
                    let i: usize = z[13..].parse().unwrap_or(0);
                    if let Some(l) = self.doc.layouts.get(i) {
                        self.active_layout = Some(l.id);
                        self.paper_fit = true;
                    }
                }
                z if z.starts_with("toolspace:") => self.toolspace_tab = z[10..].parse().unwrap_or(0),
                "analisis" => {
                    if let Some(s) = self.doc.surfaces.first_mut() {
                        s.style.analysis = cota_core::surface::AnalysisMode::Elevations;
                    }
                    self.changed();
                }
                z if z.starts_with("zoom:") => {
                    let v: Vec<f64> = z[5..].split(':').filter_map(|x| x.parse().ok()).collect();
                    if v.len() == 4 {
                        self.zoom_request = Some(BBox::from_points([P2::new(v[0], v[1]), P2::new(v[2], v[3])]));
                    }
                }
                _ => {}
            }
        }
    }

    pub fn load_sample(&mut self) {
        self.checkpoint();
        self.doc = crate::commands::sample_project();
        self.path = None;
        self.selection.clear();
        self.changed();
        self.zoom_extents();
        self.info("Ejemplo cargado: levantamiento, superficie, vía con corredor y secciones, red sanitaria y acueducto.");
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.window_title()));
        self.shortcuts(&ctx);
        self.capture_typing(&ctx);
        self.poll_jobs(&ctx);
        self.poll_mcp(&ctx);
        egui::Panel::top("titlebar").frame(egui::Frame::default().fill(theme::TITLEBAR).inner_margin(egui::Margin::symmetric(6, 3))).show(ui, |ui| crate::ribbon::title_row(self, ui));
        egui::Panel::top("ribbon").frame(egui::Frame::default().fill(theme::TABSTRIP).inner_margin(egui::Margin { left: 4, right: 4, top: 2, bottom: 0 })).show(ui, |ui| crate::ribbon::show(self, ui));
        egui::Panel::bottom("status").frame(egui::Frame::default().fill(theme::TITLEBAR).inner_margin(egui::Margin::symmetric(6, 3))).show(ui, |ui| self.status_bar(ui));
        if self.show_cmdline {
            egui::Panel::bottom("cmd").resizable(true).frame(egui::Frame::default().fill(theme::PANEL_DARK).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| self.command_line(ui));
        }
        if self.show_prospector {
            egui::Panel::left("toolspace").resizable(true).default_size(290.0).frame(egui::Frame::default().fill(theme::PANEL).inner_margin(egui::Margin { left: 0, right: 6, top: 4, bottom: 4 })).show(ui, |ui| self.toolspace(ui));
        }
        if self.show_props {
            egui::Panel::right("props").resizable(true).default_size(300.0).frame(egui::Frame::default().fill(theme::PANEL).inner_margin(egui::Margin::same(6))).show(ui, |ui| crate::dialogs::properties(self, ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::default().fill(theme::BG_CANVAS)).show(ui, |ui| crate::canvas::show(self, ui));
        if self.job_rx.is_some() {
            let mut cancel = false;
            let preview = self.dwg_preview.is_some();
            egui::Area::new(egui::Id::unique("job_busy")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, if preview { 140.0 } else { 170.0 })).show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).fill(theme::PANEL_DARK).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(18.0));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(format!("{}  ·  {}", self.job_label, self.elapsed_text())).size(13.5));
                            if !self.job_stage.is_empty() {
                                ui.label(RichText::new(&self.job_stage).size(12.0).color(theme::MUTED));
                            }
                            if preview {
                                ui.label(RichText::new("Vista previa cargada: puede navegar el dibujo mientras termina.").size(12.0).color(theme::ACCENT));
                            }
                        });
                        if self.job_cancel.is_some() && ui.button("Cancelar").clicked() {
                            cancel = true;
                        }
                    });
                });
            });
            if cancel {
                self.cancel_job();
            }
        }
        crate::dialogs::show_all(self, &ctx);
        crate::view3d::show(self, &ctx);
    }
}

/// Extensión de la parte principal del dibujo: percentiles 1–99 de los centros, ampliada al
/// contenido que cae dentro de esa zona.
fn robust_extents(prims: &[cota_core::cad::Prim]) -> Option<BBox> {
    if prims.len() < 50 {
        return None;
    }
    let step = (prims.len() / 20000).max(1);
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for p in prims.iter().step_by(step) {
        let c = p.bbox().center();
        if c.x.is_finite() && c.y.is_finite() {
            xs.push(c.x);
            ys.push(c.y);
        }
    }
    if xs.len() < 20 {
        return None;
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |v: &[f64], f: f64| v[((v.len() - 1) as f64 * f) as usize];
    let (x0, x1, y0, y1) = (q(&xs, 0.01), q(&xs, 0.99), q(&ys, 0.01), q(&ys, 0.99));
    let (mx, my) = (((x1 - x0) * 0.5).max(1.0), ((y1 - y0) * 0.5).max(1.0));
    let zone = BBox::from_points([P2::new(x0 - mx, y0 - my), P2::new(x1 + mx, y1 + my)]);
    let mut b = BBox::empty();
    for p in prims {
        let pb = p.bbox();
        if zone.contains(pb.center()) {
            b.merge(&pb);
        }
    }
    (!b.is_empty()).then_some(b)
}
