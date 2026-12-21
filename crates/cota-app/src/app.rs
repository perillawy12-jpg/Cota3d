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
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ribbon {
    Inicio,
    Topografia,
    Vias,
    Redes,
    Dibujo,
    Planos,
    Analisis,
    Vista,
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
            .add_filter("Todos los compatibles", &["cota", "dxf", "xml", "csv", "txt"])
            .add_filter("Proyecto Cota 3D", &["cota"])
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

    pub fn zoom_extents(&mut self) {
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

    fn title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| self.doc.name.clone());
        format!("Cota 3D — {}{}", name, if self.dirty { " *" } else { "" })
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
    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Archivo", |ui| {
                if ui.button("Nuevo   Ctrl+N").clicked() {
                    self.new_project();
                    ui.close();
                }
                if ui.button("Abrir…   Ctrl+O").clicked() {
                    ui.close();
                    self.open_dialog();
                }
                if ui.button("Guardar   Ctrl+S").clicked() {
                    ui.close();
                    self.save(false);
                }
                if ui.button("Guardar como…").clicked() {
                    ui.close();
                    self.save(true);
                }
                ui.separator();
                if ui.button("Importar puntos (CSV/TXT)…").clicked() {
                    ui.close();
                    self.dialogs.import_points.pick();
                }
                if ui.button("Importar DXF…").clicked() {
                    ui.close();
                    if let Some(p) = rfd::FileDialog::new().add_filter("DXF", &["dxf"]).pick_file() {
                        self.open_path(p);
                    }
                }
                if ui.button("Importar LandXML…").clicked() {
                    ui.close();
                    if let Some(p) = rfd::FileDialog::new().add_filter("LandXML", &["xml"]).pick_file() {
                        self.open_path(p);
                    }
                }
                ui.separator();
                if ui.button("Exportar DXF…").clicked() {
                    ui.close();
                    let b = self.doc.export_dxf(true);
                    self.save_bytes(&format!("{}.dxf", self.doc.name), ("DXF", "dxf"), &b);
                }
                if ui.button("Exportar LandXML…").clicked() {
                    ui.close();
                    let x = self.doc.export_landxml();
                    self.save_bytes(&format!("{}.xml", self.doc.name), ("LandXML", "xml"), x.as_bytes());
                }
                if ui.button("Exportar puntos CSV…").clicked() {
                    ui.close();
                    let s = cota_core::points::export_points(&self.doc.points, cota_core::points::PointFormat::PNEZD);
                    self.save_bytes("puntos.csv", ("CSV", "csv"), s.as_bytes());
                }
                if ui.button("Planos a PDF…").clicked() {
                    ui.close();
                    self.dialogs.layout.open = true;
                }
                ui.separator();
                if ui.button("Abrir ejemplo (topografía + vía + redes)").clicked() {
                    ui.close();
                    self.load_sample();
                }
                ui.separator();
                if ui.button("Salir").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Editar", |ui| {
                if ui.button("Deshacer   Ctrl+Z").clicked() {
                    self.do_undo();
                    ui.close();
                }
                if ui.button("Rehacer   Ctrl+Y").clicked() {
                    self.do_redo();
                    ui.close();
                }
                ui.separator();
                if ui.button("Borrar selección   Supr").clicked() {
                    self.delete_selection();
                    ui.close();
                }
                if ui.button("Recalcular todo").clicked() {
                    self.checkpoint();
                    let m = self.doc.rebuild_all();
                    for s in m {
                        self.warn(s);
                    }
                    self.changed();
                    self.info("Modelo recalculado");
                    ui.close();
                }
                if ui.button("Configuración del dibujo…").clicked() {
                    self.dialogs.settings = true;
                    ui.close();
                }
            });
            ui.menu_button("Vista", |ui| {
                ui.checkbox(&mut self.show_prospector, "Prospector");
                ui.checkbox(&mut self.show_props, "Propiedades");
                ui.checkbox(&mut self.grid, "Cuadrícula");
                if ui.button("Zoom extensión").clicked() {
                    self.zoom_extents();
                    ui.close();
                }
                if ui.button("Visor 3D").clicked() {
                    self.view3d.open = true;
                    ui.close();
                }
            });
            ui.menu_button("Ayuda", |ui| {
                if ui.button("Comandos").clicked() {
                    self.dialogs.report = Some(("Comandos de Cota 3D".into(), crate::commands::HELP.into()));
                    ui.close();
                }
                if ui.button("Acerca de Cota 3D").clicked() {
                    self.dialogs.report = Some((
                        "Acerca de".into(),
                        "Cota 3D 1.0 — diseño civil de escritorio para uso interno de la oficina.\n\nTopografía, superficies TIN, vías (alineamientos, perfiles, corredores, secciones, volúmenes), redes por gravedad y a presión, dibujo CAD, planos PDF, DXF y LandXML.\n\nEscrito desde cero en Rust; no contiene código ni recursos de Autodesk.".into(),
                    ));
                    ui.close();
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(self.title()).color(theme::MUTED));
            });
        });
    }

    fn ribbon_button(ui: &mut egui::Ui, icon: &str, label: &str, tip: &str) -> bool {
        let _ = icon;
        let b = egui::Button::new(RichText::new(label).size(12.5)).min_size(egui::vec2(72.0, 34.0));
        ui.add(b).on_hover_text(tip).clicked()
    }

    fn ribbon(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (r, name) in [
                (Ribbon::Inicio, "Inicio"),
                (Ribbon::Topografia, "Topografía"),
                (Ribbon::Vias, "Vías"),
                (Ribbon::Redes, "Redes"),
                (Ribbon::Dibujo, "Dibujo"),
                (Ribbon::Planos, "Planos"),
                (Ribbon::Analisis, "Análisis"),
                (Ribbon::Vista, "Vista"),
            ] {
                let sel = self.ribbon == r;
                let t = RichText::new(name).color(if sel { theme::ACCENT } else { theme::TEXT });
                if ui.selectable_label(sel, t).clicked() {
                    self.ribbon = r;
                }
            }
        });
        ui.separator();
        egui::ScrollArea::horizontal().id_salt("ribbon_scroll").show(ui, |ui| {
            ui.horizontal(|ui| match self.ribbon {
                Ribbon::Inicio => {
                    if Self::ribbon_button(ui, "⬇", "Puntos", "Importar puntos desde CSV/TXT") {
                        self.dialogs.import_points.pick();
                    }
                    if Self::ribbon_button(ui, "◭", "Superficie", "Crear superficie TIN") {
                        self.dialogs.create_surface.open = true;
                    }
                    if Self::ribbon_button(ui, "↝", "Alineamiento", "Trazar alineamiento por PI") {
                        self.set_tool(Tool::Alignment(vec![]));
                    }
                    if Self::ribbon_button(ui, "📈", "Perfil", "Perfiles: terreno, rasante y vista") {
                        self.dialogs.profile.open = true;
                    }
                    if Self::ribbon_button(ui, "🛣", "Corredor", "Crear o editar corredor") {
                        self.dialogs.corridor.open = true;
                    }
                    if Self::ribbon_button(ui, "⫼", "Secciones", "Líneas de muestreo, secciones y volúmenes") {
                        self.dialogs.sections.open = true;
                    }
                    if Self::ribbon_button(ui, "◎", "Red gravedad", "Alcantarillado sanitario o pluvial") {
                        self.dialogs.network.open = true;
                    }
                    if Self::ribbon_button(ui, "💧", "Red presión", "Acueducto / red a presión") {
                        self.dialogs.pressure.open = true;
                    }
                    if Self::ribbon_button(ui, "▦", "Capas", "Administrador de capas") {
                        self.dialogs.layers = true;
                    }
                    if Self::ribbon_button(ui, "🗎", "Plano PDF", "Presentaciones y exportación a PDF") {
                        self.dialogs.layout.open = true;
                    }
                }
                Ribbon::Topografia => {
                    if Self::ribbon_button(ui, "⬇", "Importar", "Importar puntos") {
                        self.dialogs.import_points.pick();
                    }
                    if Self::ribbon_button(ui, "✚", "Punto COGO", "Crear puntos con clic") {
                        self.set_tool(Tool::CogoPoint);
                    }
                    if Self::ribbon_button(ui, "☰", "Editor", "Tabla de puntos") {
                        self.dialogs.points_table = true;
                    }
                    if Self::ribbon_button(ui, "⛶", "Grupos", "Grupos de puntos") {
                        self.dialogs.point_groups = true;
                    }
                    if Self::ribbon_button(ui, "◭", "Superficie", "Crear superficie") {
                        self.dialogs.create_surface.open = true;
                    }
                    if Self::ribbon_button(ui, "⚟", "Propiedades", "Estilo, estadísticas, análisis y volúmenes de superficie") {
                        self.dialogs.surface_props.open = true;
                    }
                    if Self::ribbon_button(ui, "⟋", "Quiebre", "Agregar línea de quiebre a la superficie") {
                        if let Some(s) = self.doc.surfaces.first().map(|s| s.id) {
                            let sid = self.dialogs.surface_props.surface.unwrap_or(s);
                            self.set_tool(Tool::Breakline { surface: sid, pts: vec![] });
                        } else {
                            self.warn("Primero cree una superficie");
                        }
                    }
                    if Self::ribbon_button(ui, "⬠", "Contorno", "Contorno exterior de la superficie") {
                        if let Some(s) = self.doc.surfaces.first().map(|s| s.id) {
                            let sid = self.dialogs.surface_props.surface.unwrap_or(s);
                            self.set_tool(Tool::Boundary { surface: sid, pts: vec![] });
                        } else {
                            self.warn("Primero cree una superficie");
                        }
                    }
                    if Self::ribbon_button(ui, "⌖", "Cota", "Consultar cota y pendiente en un punto") {
                        self.set_tool(Tool::SpotElevation);
                    }
                    if Self::ribbon_button(ui, "⇪", "Desde DXF", "Agregar puntos/polilíneas 3D seleccionadas a una superficie") {
                        self.dialogs.dxf_to_surface = true;
                    }
                }
                Ribbon::Vias => {
                    if Self::ribbon_button(ui, "↝", "Alineamiento", "Trazar alineamiento por PI") {
                        self.set_tool(Tool::Alignment(vec![]));
                    }
                    if Self::ribbon_button(ui, "⟿", "De polilínea", "Convertir la polilínea seleccionada en alineamiento") {
                        crate::commands::run(self, "ALINPOL");
                    }
                    if Self::ribbon_button(ui, "✎", "Editar alin.", "Tabla de PI, radios y chequeos") {
                        self.dialogs.alignment.open = true;
                    }
                    if Self::ribbon_button(ui, "📈", "Perfiles", "Perfil de terreno, rasante y vista") {
                        self.dialogs.profile.open = true;
                    }
                    if Self::ribbon_button(ui, "⊥", "Ensamblaje", "Editor de sección típica") {
                        self.dialogs.assembly.open = true;
                    }
                    if Self::ribbon_button(ui, "🛣", "Corredor", "Crear o reconstruir corredor") {
                        self.dialogs.corridor.open = true;
                    }
                    if Self::ribbon_button(ui, "⫼", "Secciones", "Secciones transversales y volúmenes") {
                        self.dialogs.sections.open = true;
                    }
                    if Self::ribbon_button(ui, "⌗", "Abs./Desp.", "Consultar abscisa y desplazamiento") {
                        if let Some(a) = self.doc.alignments.first().map(|a| a.id) {
                            self.set_tool(Tool::StationOffset(self.dialogs.alignment.alignment.unwrap_or(a)));
                        } else {
                            self.warn("No hay alineamientos");
                        }
                    }
                }
                Ribbon::Redes => {
                    if Self::ribbon_button(ui, "◎", "Gravedad", "Red de alcantarillado") {
                        self.dialogs.network.open = true;
                    }
                    if Self::ribbon_button(ui, "💧", "Presión", "Red de acueducto") {
                        self.dialogs.pressure.open = true;
                    }
                    if Self::ribbon_button(ui, "⚠", "Interferencias", "Chequeo de cruces entre redes") {
                        crate::commands::run(self, "INTERFERENCIAS");
                    }
                    if Self::ribbon_button(ui, "🌧", "Hidrología", "Método racional y tiempo de concentración") {
                        self.dialogs.hydrology = true;
                    }
                }
                Ribbon::Dibujo => {
                    for (icon, label, cmd) in [
                        ("╱", "Línea", "LINEA"),
                        ("⟋", "Polilínea", "PLINEA"),
                        ("○", "Círculo", "CIRCULO"),
                        ("◠", "Arco", "ARCO"),
                        ("·", "Punto", "PUNTO"),
                        ("T", "Texto", "TEXTO"),
                        ("↔", "Cota", "COTA"),
                        ("✥", "Mover", "MOVER"),
                        ("⧉", "Copiar", "COPIAR"),
                        ("⟳", "Rotar", "ROTAR"),
                        ("S", "Escala", "ESCALA"),
                        ("M", "Simetría", "SIMETRIA"),
                        ("✖", "Borrar", "BORRAR"),
                        ("📏", "Distancia", "DIST"),
                        ("⬚", "Área", "AREA"),
                    ] {
                        if Self::ribbon_button(ui, icon, label, cmd) {
                            crate::commands::run(self, cmd);
                        }
                    }
                    if Self::ribbon_button(ui, "▦", "Capas", "Administrador de capas") {
                        self.dialogs.layers = true;
                    }
                }
                Ribbon::Planos => {
                    if Self::ribbon_button(ui, "🗎", "Presentación", "Crear y exportar planos PDF") {
                        self.dialogs.layout.open = true;
                    }
                    if Self::ribbon_button(ui, "⇩", "DXF", "Exportar todo a DXF") {
                        let b = self.doc.export_dxf(true);
                        self.save_bytes(&format!("{}.dxf", self.doc.name), ("DXF", "dxf"), &b);
                    }
                    if Self::ribbon_button(ui, "⇩", "LandXML", "Exportar LandXML") {
                        let x = self.doc.export_landxml();
                        self.save_bytes(&format!("{}.xml", self.doc.name), ("LandXML", "xml"), x.as_bytes());
                    }
                    if Self::ribbon_button(ui, "⚙", "Escala texto", "Altura de texto y escala de anotación") {
                        self.dialogs.settings = true;
                    }
                }
                Ribbon::Analisis => {
                    if Self::ribbon_button(ui, "⚟", "Superficie", "Estadísticas, análisis y volúmenes") {
                        self.dialogs.surface_props.open = true;
                    }
                    if Self::ribbon_button(ui, "Σ", "Cantidades", "Informe general de cantidades") {
                        let r = self.doc.quantities_report();
                        self.dialogs.report = Some(("Informe de cantidades".into(), r));
                    }
                    if Self::ribbon_button(ui, "⫼", "Volúmenes", "Volúmenes por secciones y masas") {
                        self.dialogs.sections.open = true;
                    }
                    if Self::ribbon_button(ui, "🌧", "Hidrología", "Método racional, Kirpich, FAA") {
                        self.dialogs.hydrology = true;
                    }
                    if Self::ribbon_button(ui, "⌖", "Cota", "Consultar cota") {
                        self.set_tool(Tool::SpotElevation);
                    }
                    if Self::ribbon_button(ui, "📏", "Distancia", "Medir distancia") {
                        self.set_tool(Tool::Distance(vec![]));
                    }
                }
                Ribbon::Vista => {
                    if Self::ribbon_button(ui, "⛶", "Extensión", "Zoom a todo") {
                        self.zoom_extents();
                    }
                    if Self::ribbon_button(ui, "⬚", "Ventana", "Zoom ventana") {
                        self.set_tool(Tool::ZoomWindow(None));
                    }
                    if Self::ribbon_button(ui, "🧊", "Visor 3D", "Vista 3D orbitable") {
                        self.view3d.open = true;
                    }
                    if Self::ribbon_button(ui, "#", "Cuadrícula", "Mostrar u ocultar cuadrícula") {
                        self.grid = !self.grid;
                    }
                }
            });
        });
    }

    fn prospector(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Prospector").size(15.0));
        ui.add_space(2.0);
        egui::ScrollArea::vertical().id_salt("prospector").show(ui, |ui| {
            let mut select: Option<ObjRef> = None;
            let mut open_dialog: Option<&str> = None;
            let mut zoom_to: Option<BBox> = None;
            egui::CollapsingHeader::new(RichText::new(format!("{}", self.doc.name)).strong()).default_open(true).show(ui, |ui| {
                egui::CollapsingHeader::new(format!("Puntos ({})", self.doc.points.len())).id_salt("p_pts").show(ui, |ui| {
                    if ui.small_button("Abrir editor de puntos").clicked() {
                        open_dialog = Some("points");
                    }
                    for p in self.doc.points.iter().take(300) {
                        let r = ObjRef::Point(p.number);
                        if ui.selectable_label(self.selection.contains(&r), format!("{}  {:.2}  {}", p.number, p.elevation, p.desc)).clicked() {
                            select = Some(r);
                        }
                    }
                    if self.doc.points.len() > 300 {
                        ui.label(RichText::new(format!("… y {} más (use el editor)", self.doc.points.len() - 300)).color(theme::MUTED));
                    }
                });
                egui::CollapsingHeader::new(format!("Grupos de puntos ({})", self.doc.point_groups.len())).id_salt("p_grp").show(ui, |ui| {
                    for g in &self.doc.point_groups {
                        let n = g.select(&self.doc.points).len();
                        if ui.selectable_label(false, format!("{} ({})", g.name, n)).clicked() {
                            open_dialog = Some("groups");
                        }
                    }
                });
                egui::CollapsingHeader::new(format!("Superficies ({})", self.doc.surfaces.len())).id_salt("p_srf").default_open(true).show(ui, |ui| {
                    for s in &self.doc.surfaces {
                        let r = ObjRef::Surface(s.id);
                        let resp = ui.selectable_label(self.selection.contains(&r), format!("{}", s.name));
                        if resp.clicked() {
                            select = Some(r);
                        }
                        if resp.double_clicked() {
                            zoom_to = Some(s.tin.bbox());
                        }
                    }
                });
                egui::CollapsingHeader::new(format!("Alineamientos ({})", self.doc.alignments.len())).id_salt("p_al").default_open(true).show(ui, |ui| {
                    for a in &self.doc.alignments {
                        let r = ObjRef::Alignment(a.id);
                        let resp = ui.selectable_label(self.selection.contains(&r), format!("{}  ({:.1} m)", a.name, a.length()));
                        if resp.clicked() {
                            select = Some(r);
                        }
                        if resp.double_clicked() {
                            zoom_to = Some(BBox::from_points(a.polyline(5.0)));
                        }
                        ui.indent(("prof", a.id), |ui| {
                            for p in self.doc.profiles.iter().filter(|p| p.alignment_id == a.id) {
                                if ui.selectable_label(false, RichText::new(format!("{}", p.name)).size(12.0)).clicked() {
                                    open_dialog = Some("profile");
                                }
                            }
                            for v in self.doc.profile_views.iter().filter(|p| p.alignment_id == a.id) {
                                let r = ObjRef::ProfileView(v.id);
                                if ui.selectable_label(self.selection.contains(&r), RichText::new(format!("{}", v.name)).size(12.0)).clicked() {
                                    select = Some(r);
                                }
                            }
                        });
                    }
                });
                egui::CollapsingHeader::new(format!("Ensamblajes ({})", self.doc.assemblies.len())).id_salt("p_asm").show(ui, |ui| {
                    for a in &self.doc.assemblies {
                        if ui.selectable_label(false, format!("{}", a.name)).clicked() {
                            open_dialog = Some("assembly");
                        }
                    }
                });
                egui::CollapsingHeader::new(format!("Corredores ({})", self.doc.corridors.len())).id_salt("p_cor").show(ui, |ui| {
                    for c in &self.doc.corridors {
                        let r = ObjRef::Corridor(c.id);
                        if ui.selectable_label(self.selection.contains(&r), format!("{} ({} secciones)", c.name, c.sections.len())).clicked() {
                            select = Some(r);
                        }
                    }
                });
                egui::CollapsingHeader::new(format!("Grupos de secciones ({})", self.doc.sample_groups.len())).id_salt("p_sec").show(ui, |ui| {
                    for g in &self.doc.sample_groups {
                        if ui.selectable_label(false, format!("{} ({})", g.name, g.sections.len())).clicked() {
                            open_dialog = Some("sections");
                        }
                    }
                });
                egui::CollapsingHeader::new(format!("Redes por gravedad ({})", self.doc.pipe_networks.len())).id_salt("p_net").show(ui, |ui| {
                    for n in &self.doc.pipe_networks {
                        ui.label(format!("{} — {} ({} pozos, {} tubos)", n.name, n.kind.label(), n.structures.len(), n.pipes.len()));
                        ui.indent(("net", n.id), |ui| {
                            for s in &n.structures {
                                let r = ObjRef::Structure(n.id, s.id);
                                if ui.selectable_label(self.selection.contains(&r), RichText::new(&s.name).size(12.0)).clicked() {
                                    select = Some(r);
                                }
                            }
                            for p in &n.pipes {
                                let r = ObjRef::Pipe(n.id, p.id);
                                if ui.selectable_label(self.selection.contains(&r), RichText::new(format!("{} Ø{:.0}", p.name, p.diameter * 1000.0)).size(12.0)).clicked() {
                                    select = Some(r);
                                }
                            }
                        });
                    }
                });
                egui::CollapsingHeader::new(format!("Redes a presión ({})", self.doc.pressure_networks.len())).id_salt("p_pres").show(ui, |ui| {
                    for n in &self.doc.pressure_networks {
                        if ui.selectable_label(false, format!("{} ({} nudos, {} tubos)", n.name, n.nodes.len(), n.pipes.len())).clicked() {
                            open_dialog = Some("pressure");
                        }
                    }
                });
                egui::CollapsingHeader::new(format!("Presentaciones ({})", self.doc.layouts.len())).id_salt("p_lay").show(ui, |ui| {
                    for l in &self.doc.layouts {
                        if ui.selectable_label(false, format!("{} ({} 1:{:.0})", l.name, l.paper, l.scale)).clicked() {
                            open_dialog = Some("layout");
                        }
                    }
                });
                egui::CollapsingHeader::new(format!("Entidades CAD ({})", self.doc.entities.len())).id_salt("p_ent").show(ui, |ui| {
                    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
                    for e in &self.doc.entities {
                        *counts.entry(e.geom.type_name()).or_insert(0) += 1;
                    }
                    for (k, v) in counts {
                        ui.label(format!("{}: {}", k, v));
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
                Some("layout") => self.dialogs.layout.open = true,
                _ => {}
            }
        });
    }

    fn command_line(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("log").max_height(70.0).stick_to_bottom(true).show(ui, |ui| {
            let start = self.log.len().saturating_sub(200);
            for (c, s) in &self.log[start..] {
                ui.label(RichText::new(s).color(*c).monospace().size(12.0));
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.tool.prompt()).color(theme::ACCENT).monospace());
            let resp = ui.add(egui::TextEdit::singleline(&mut self.cmd).id(egui::Id::unique("cmdline")).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace).hint_text("Escriba un comando o coordenadas x,y"));
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let c = std::mem::take(&mut self.cmd);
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
                resp.request_focus();
            }
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(m) = self.mouse_world {
                ui.label(RichText::new(format!("E {:.3}   N {:.3}", m.x, m.y)).monospace());
                if let Some(s) = self.doc.surfaces.iter().find(|s| !s.tin.is_empty()) {
                    if let Some(z) = s.tin.elevation_at(m) {
                        ui.label(RichText::new(format!("Z {:.3} ({})", z, s.name)).monospace().color(theme::MUTED));
                    }
                }
            }
            ui.separator();
            ui.toggle_value(&mut self.snap, "REFENT (F3)");
            ui.toggle_value(&mut self.ortho, "ORTO (F8)");
            ui.toggle_value(&mut self.grid, "REJILLA");
            ui.separator();
            ui.label("Capa actual:");
            let cur = self.doc.current_layer.clone();
            egui::ComboBox::from_id_salt("curlayer").selected_text(&cur).show_ui(ui, |ui| {
                let names: Vec<String> = self.doc.layers.iter().map(|l| l.name.clone()).collect();
                for n in names {
                    if ui.selectable_label(n == cur, &n).clicked() {
                        self.doc.current_layer = n;
                    }
                }
            });
            ui.separator();
            ui.label(RichText::new(format!("Escala anot. 1:{:.0}", self.doc.settings.annotation_scale)).color(theme::MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(self.doc.settings.coordinate_system.clone()).color(theme::MUTED).size(11.0));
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
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.title()));
        self.shortcuts(&ctx);
        egui::Panel::top("menu").frame(egui::Frame::default().fill(theme::PANEL_DARK).inner_margin(egui::Margin::symmetric(6, 3))).show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("ribbon").frame(egui::Frame::default().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(6, 4))).show(ui, |ui| self.ribbon(ui));
        egui::Panel::bottom("status").frame(egui::Frame::default().fill(theme::PANEL_DARK).inner_margin(egui::Margin::symmetric(6, 2))).show(ui, |ui| self.status_bar(ui));
        egui::Panel::bottom("cmd").resizable(true).frame(egui::Frame::default().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(6, 4))).show(ui, |ui| self.command_line(ui));
        if self.show_prospector {
            egui::Panel::left("prospector").resizable(true).default_size(260.0).frame(egui::Frame::default().fill(theme::PANEL).inner_margin(egui::Margin::same(6))).show(ui, |ui| self.prospector(ui));
        }
        if self.show_props {
            egui::Panel::right("props").resizable(true).default_size(300.0).frame(egui::Frame::default().fill(theme::PANEL).inner_margin(egui::Margin::same(6))).show(ui, |ui| crate::dialogs::properties(self, ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::default().fill(theme::BG_CANVAS)).show(ui, |ui| crate::canvas::show(self, ui));
        crate::dialogs::show_all(self, &ctx);
        crate::view3d::show(self, &ctx);
    }
}
