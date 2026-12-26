//! Bloques, referencias externas, imágenes, nubes de puntos, intersecciones y glorietas: órdenes, carga de
//! archivos en segundo plano y sus ventanas.
use crate::app::{App, Tool};
use crate::theme;
use cota_core::blocks::XrefData;
use cota_core::cad::{Aff, AttDef, Entity, Geometry, ObjRef};
use cota_core::cloud::{CloudColor, CloudData};
use cota_core::geom::{BBox, P2};
use cota_core::junction::Kind;
use cota_core::raster;
use egui::RichText;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub enum Loaded {
    Xref(String, Result<Arc<XrefData>, String>),
    Cloud(String, Result<Arc<CloudData>, String>),
}

/// Archivos enlazados al proyecto. Lo ya leído se conserva por ruta: así deshacer no obliga a leerlo otra vez.
pub struct Links {
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    xrefs: HashMap<String, Result<Arc<XrefData>, String>>,
    clouds: HashMap<String, Result<Arc<CloudData>, String>>,
    pub busy: Vec<String>,
    /// Hay que encuadrar cuando termine la carga.
    pub zoom: bool,
    seen: u64,
}

impl Links {
    /// Un archivo que no apareció puede estar en la carpeta del proyecto que se abre ahora.
    pub fn forget_errors(&mut self) {
        self.xrefs.retain(|_, r| r.is_ok());
        self.clouds.retain(|_, r| r.is_ok());
    }
}

impl Default for Links {
    fn default() -> Self {
        let (tx, rx) = channel();
        Links { tx, rx, xrefs: HashMap::new(), clouds: HashMap::new(), busy: vec![], zoom: false, seen: 0 }
    }
}

#[derive(Default)]
pub struct RefsDlg {
    pub blocks: bool,
    pub new_block: bool,
    pub block_name: String,
    pub pick: String,
    pub scale: [f64; 3],
    pub rot: f64,
    pub xrefs: bool,
    pub clouds: bool,
    pub cell: f64,
    pub slope: f64,
    pub object: f64,
    pub cross: bool,
    pub a: Option<u64>,
    pub b: Option<u64>,
    pub half: [f64; 2],
    pub radius: f64,
    pub crown: f64,
    pub round: bool,
    pub legs: Vec<u64>,
    pub center: Option<P2>,
    pub dia: f64,
    pub ring: f64,
    pub apron: f64,
    pub leg_half: f64,
    pub entry: f64,
    pub exit: f64,
    pub splitter: f64,
    pub att: AttDef,
}

/// Edición de un bloque en su sitio: su contenido se abre en el dibujo y al terminar vuelve a la definición.
pub struct BlockEdit {
    pub name: String,
    insert: Entity,
    xf: Aff,
    /// Objetos que había antes: lo demás es del bloque.
    others: std::collections::HashSet<u64>,
}

pub fn read_link(p: &Path) -> Result<Arc<XrefData>, String> {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let bytes = match ext.as_str() {
        "dwg" => {
            let c = crate::dwg::detect().into_iter().next().ok_or("para leer DWG hace falta un convertidor (escriba CONVERTIDORDWG)")?;
            crate::dwg::dwg_to_dxf(&c, p)?
        }
        "dxf" | "cota" => std::fs::read(p).map_err(|e| e.to_string())?,
        _ => return Err("solo se admiten DWG, DXF y proyectos .cota".into()),
    };
    if let Some(d) = p.parent() {
        raster::add_dir(d);
    }
    cota_core::blocks::read_xref(&bytes, ext == "cota").map(Arc::new)
}

pub fn read_cloud(p: &Path) -> Result<Arc<CloudData>, String> {
    let b = std::fs::read(p).map_err(|e| e.to_string())?;
    if b.starts_with(b"LASF") {
        cota_core::cloud::read_las(&b, cota_core::cloud::MAX_POINTS)
    } else {
        cota_core::cloud::read_xyz(&cota_core::points::decode_text(&b), cota_core::cloud::MAX_POINTS)
    }.map(Arc::new)
}

const IMAGES: [&str; 6] = ["png", "jpg", "jpeg", "tif", "tiff", "bmp"];

impl App {
    pub fn show_3d(&mut self) {
        self.active_layout = None;
        self.view3d.open = true;
    }

    /// Superficie con las curvas de nivel, mallas y puntos acotados del dibujo.
    pub fn terrain_from_drawing(&mut self) -> String {
        let ids: Vec<u64> = self.doc.entities.iter().filter(|e| self.doc.layer_visible(&e.layer)).filter(|e| match &e.geom {
            Geometry::Polyline { elevation, pts, closed } => *elevation != 0.0 && e.thick == 0.0 && (!closed || pts.len() > 12),
            Geometry::Polyline3d { pts, .. } => pts.iter().all(|p| p.z != 0.0),
            Geometry::Point { p } => p.z != 0.0,
            _ => false,
        }).map(|e| e.id).collect();
        if ids.len() < 3 {
            return "El dibujo no trae curvas de nivel ni puntos con cota".into();
        }
        self.checkpoint();
        let sid = self.doc.create_surface("Terreno del plano", vec![]);
        let n = self.doc.entities_to_surface_data(sid, &ids);
        self.changed();
        format!("Superficie «Terreno del plano» creada con {n} curvas y puntos")
    }

    // ---------------- archivos enlazados ----------------

    /// Une lo que ya se leyó y pide lo que falta. Se llama una vez por cuadro.
    pub fn link_tasks(&mut self) {
        let mut news = false;
        while let Ok(l) = self.links.rx.try_recv() {
            news = true;
            match l {
                Loaded::Xref(p, r) => {
                    self.links.busy.retain(|b| *b != p);
                    match &r {
                        Err(e) => self.warn(format!("Referencia {p}: {e}")),
                        Ok(d) if !d.nested.is_empty() => self.warn(format!("Referencia {p}: a su vez usa {} y esas no se cargan", d.nested.join(", "))),
                        _ => {}
                    }
                    self.links.xrefs.insert(p, r);
                }
                Loaded::Cloud(p, r) => {
                    self.links.busy.retain(|b| *b != p);
                    match &r {
                        Err(e) => self.error(format!("Nube {p}: {e}")),
                        Ok(d) => self.info(format!("Nube {p}: {} puntos{}", d.total, if (d.pts.len() as u64) < d.total { format!(" (se muestran {})", d.pts.len()) } else { String::new() })),
                    }
                    self.links.clouds.insert(p, r);
                }
            }
        }
        if !news && self.links.seen == self.rev {
            return;
        }
        let mut got = false;
        for (id, path) in self.doc.xrefs.iter().filter(|x| x.data.is_none()).map(|x| (x.id, x.path.clone())).collect::<Vec<_>>() {
            match self.links.xrefs.get(&path) {
                Some(Ok(d)) => {
                    let d = d.clone();
                    self.doc.set_xref_data(id, d);
                    got = true;
                }
                Some(Err(_)) => {}
                None => self.start_link(path, true),
            }
        }
        for i in 0..self.doc.clouds.len() {
            if self.doc.clouds[i].data.is_none() {
                let path = self.doc.clouds[i].path.clone();
                match self.links.clouds.get(&path) {
                    Some(Ok(d)) => {
                        self.doc.clouds[i].data = Some(d.clone());
                        got = true;
                    }
                    Some(Err(_)) => {}
                    None => self.start_link(path, false),
                }
            }
        }
        if got {
            // solo cambió lo que se ve, no el proyecto: no queda como modificado
            self.rev += 1;
            if std::mem::take(&mut self.links.zoom) {
                self.zoom_extents();
                self.view3d.refit();
            }
        }
        self.links.seen = self.rev;
    }

    fn start_link(&mut self, path: String, xref: bool) {
        if self.links.busy.contains(&path) {
            return;
        }
        let Some(file) = raster::find(&path) else {
            let e = "no se encontró el archivo. Póngalo en la carpeta del dibujo o cambie la ruta en su administrador".to_string();
            self.warn(format!("{path}: {e}"));
            if xref { self.links.xrefs.insert(path, Err(e)); } else { self.links.clouds.insert(path, Err(e)); }
            return;
        };
        self.links.busy.push(path.clone());
        let tx = self.links.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let r = if xref { Loaded::Xref(path, read_link(&file)) } else { Loaded::Cloud(path, read_cloud(&file)) };
            let _ = tx.send(r);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    /// Espera a que terminen las cargas (para el conector y las pruebas).
    pub fn wait_links(&mut self, secs: u64) {
        let t = std::time::Instant::now();
        loop {
            self.link_tasks();
            if self.links.busy.is_empty() || t.elapsed().as_secs() >= secs {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    fn reload(&mut self, path: &str, xref: bool) {
        if xref {
            self.links.xrefs.remove(path);
            self.doc.xrefs.iter_mut().filter(|x| x.path == path).for_each(|x| x.data = None);
        } else {
            self.links.clouds.remove(path);
            self.doc.clouds.iter_mut().filter(|x| x.path == path).for_each(|x| x.data = None);
        }
        self.rev += 1;
    }

    pub fn attach_xref(&mut self, p: PathBuf) {
        let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        self.checkpoint();
        self.links.zoom = self.doc.entities.is_empty();
        self.doc.add_xref(&name, &p.display().to_string(), Aff::id());
        self.changed();
        self.info(format!("Cargando la referencia {name}…"));
    }

    pub fn attach_cloud(&mut self, p: PathBuf) {
        let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        self.checkpoint();
        self.links.zoom = true;
        let id = self.doc.new_id();
        self.doc.clouds.push(cota_core::cloud::Cloud { id, name: name.clone(), path: p.display().to_string(), visible: true, color: CloudColor::Real, data: None });
        self.changed();
        self.info(format!("Cargando la nube {name}…"));
    }

    /// Inserta una imagen: en su sitio si trae archivo de mundo, o en el centro de la vista.
    pub fn attach_image(&mut self, p: PathBuf) {
        let path = p.display().to_string();
        let Some(r) = raster::load(&path) else { return self.error(format!("No se pudo leer la imagen {path}")) };
        let (pos, how) = match raster::world_file(&p, r.full) {
            Some(w) => (w, "en su sitio, según su archivo de georreferencia"),
            None => {
                let w = (600.0 / self.view.scale).max(1e-3);
                let h = w * r.full.1 as f64 / r.full.0 as f64;
                ((self.view.center.sub(P2::new(w / 2.0, h / 2.0)), P2::new(w, 0.0), P2::new(0.0, h)), "en el centro de la vista (no trae georreferencia: muévala y escálela)")
            }
        };
        self.checkpoint();
        self.doc.ensure_layer("IMAGENES", 8);
        let id = self.doc.new_id();
        // debajo de todo lo demás
        self.doc.entities.insert(0, Entity::new(id, "IMAGENES", None, Geometry::Image { path, p: pos.0, u: pos.1, v: pos.2 }));
        self.changed();
        self.selection = vec![ObjRef::Entity(id)];
        if how.starts_with("en su") {
            self.zoom_extents();
        }
        self.info(format!("Imagen puesta {how}"));
    }

    pub fn is_cloud(ext: &str) -> bool {
        ["las", "laz", "xyz", "asc", "pts"].contains(&ext)
    }

    pub fn is_image(ext: &str) -> bool {
        IMAGES.contains(&ext)
    }

    // ---------------- bloques ----------------
    fn picked(&self) -> Vec<u64> {
        self.selection.iter().filter_map(|o| if let ObjRef::Entity(i) = o { Some(*i) } else { None }).collect()
    }

    /// Punto base razonable para un bloque nuevo: la esquina inferior izquierda de lo designado.
    fn base_of(&self, ids: &[u64]) -> P2 {
        let mut b = BBox::empty();
        self.doc.entities.iter().filter(|e| ids.contains(&e.id)).for_each(|e| b.merge(&e.bbox()));
        if b.is_empty() { P2::default() } else { b.min }
    }

    pub fn make_block(&mut self, name: &str, base: Option<P2>) {
        let ids = self.picked();
        let base = base.unwrap_or_else(|| self.base_of(&ids));
        self.checkpoint();
        match self.doc.block_from(name, base, &ids) {
            Ok(id) => {
                self.changed();
                self.selection = vec![ObjRef::Entity(id)];
                self.info(format!("Bloque «{}» creado con {} objetos", name.trim(), ids.len()));
            }
            Err(e) => {
                self.undo.pop();
                self.error(e);
            }
        }
    }

    pub fn place_block(&mut self, name: &str, p: P2, s: [f64; 3], rot: f64) {
        self.checkpoint();
        match self.doc.insert_block(name, p, 0.0, s, rot) {
            Ok(id) => {
                self.changed();
                self.selection = vec![ObjRef::Entity(id)];
            }
            Err(e) => {
                self.undo.pop();
                self.error(e);
                self.tool = Tool::Select;
            }
        }
    }

    /// Abre en el dibujo el contenido de la inserción designada para modificarlo.
    pub fn edit_block(&mut self) {
        if self.block_edit.is_some() {
            return self.warn("Ya está editando un bloque: termine con GUARDARBLOQUE o CANCELARBLOQUE");
        }
        let ids = self.picked();
        let Some(e) = self.doc.entities.iter().find(|e| ids.contains(&e.id) && matches!(e.geom, Geometry::Insert(_))).cloned() else { return self.warn("Designe primero un bloque") };
        let Geometry::Insert(i) = &e.geom else { return };
        let xf = i.aff(e.z);
        let Some(def) = i.def.clone().filter(|_| xf.inverse().is_some()) else { return self.error(format!("El bloque «{}» no tiene definición", i.name)) };
        self.checkpoint();
        self.doc.entities.retain(|x| x.id != e.id);
        let others = self.doc.entities.iter().map(|x| x.id).collect();
        let mut new = Vec::new();
        for d in &def.entities {
            let mut x = d.affine(&xf);
            x.id = self.doc.new_id();
            new.push(ObjRef::Entity(x.id));
            self.doc.entities.push(x);
        }
        self.block_edit = Some(BlockEdit { name: i.name.clone(), insert: e.clone(), xf, others });
        self.changed();
        self.selection.clear();
        self.info(format!("Editando «{}»: cambie, borre o agregue objetos y escriba GUARDARBLOQUE (o CANCELARBLOQUE)", i.name));
    }

    pub fn end_block_edit(&mut self, save: bool) {
        let Some(b) = self.block_edit.take() else { return self.warn("No está editando ningún bloque") };
        self.checkpoint();
        let inv = b.xf.inverse().unwrap_or(Aff::id());
        let mine: Vec<Entity> = self.doc.entities.iter().filter(|e| !b.others.contains(&e.id)).cloned().collect();
        self.doc.entities.retain(|e| b.others.contains(&e.id));
        let mut back = b.insert.clone();
        if save {
            let (base, atts) = self.doc.block(&b.name).map(|d| (d.base, d.attdefs.clone())).unwrap_or_default();
            let n = mine.len();
            let ents = mine.iter().map(|e| Entity { id: 0, ..e.affine(&inv) }).collect();
            if let Err(e) = self.doc.define_block(&b.name, base, ents, atts) {
                // no se pierde lo hecho: vuelve a quedar abierto
                self.undo.pop();
                self.doc.entities.extend(mine);
                self.block_edit = Some(b);
                return self.error(e);
            }
            let k = self.doc.block_counts().get(&b.name.to_lowercase()).copied().unwrap_or(0) + 1;
            self.info(format!("Bloque «{}» guardado con {n} objetos; se actualizaron {k} inserciones", b.name));
        } else {
            self.info("Edición del bloque cancelada");
        }
        if let Geometry::Insert(i) = &mut back.geom {
            i.def = self.doc.block(&b.name).cloned();
        }
        let id = back.id;
        self.doc.entities.push(back);
        self.changed();
        self.selection = vec![ObjRef::Entity(id)];
    }

    /// Órdenes de este módulo. Devuelve false si `cmd` no es de aquí.
    pub fn refs_command(&mut self, cmd: &str, args: &[String]) -> bool {
        let num = |i: usize| args.get(i).and_then(|s| s.replace(',', ".").parse::<f64>().ok());
        let path = |s: &[String]| (!s.is_empty()).then(|| PathBuf::from(s.join(" ").trim_matches('"')));
        match cmd {
            "BLOQUE" | "BLOCK" | "BMAKE" => {
                if self.picked().is_empty() {
                    self.warn("Designe primero los objetos del bloque");
                } else if args.is_empty() {
                    self.refs.block_name.clear();
                    self.refs.new_block = true;
                } else {
                    self.make_block(&args.join(" "), None);
                }
            }
            "INSERTAR" | "INSERT" | "I" | "INSERTARBLOQUE" => {
                if self.refs.scale == [0.0; 3] {
                    self.refs.scale = [1.0; 3];
                }
                if args.is_empty() {
                    self.refs.blocks = true;
                } else if let Some(b) = self.doc.block(&args.join(" ")).cloned() {
                    self.set_tool(Tool::PlaceBlock { name: b.name.clone(), scale: [1.0; 3], rot: 0.0 });
                } else {
                    self.warn(format!("No hay un bloque «{}»", args.join(" ")));
                }
            }
            "EDITARBLOQUE" | "BEDIT" | "REFEDIT" | "BE" => self.edit_block(),
            "GUARDARBLOQUE" | "BCLOSE" | "REFCLOSE" => self.end_block_edit(true),
            "CANCELARBLOQUE" => self.end_block_edit(false),
            "BLOQUES" => self.refs.blocks = true,
            "REFX" | "XREF" | "XR" | "REFERENCIAS" | "EXTERNALREFERENCES" => self.refs.xrefs = true,
            "ENLAZARX" | "XATTACH" | "XA" | "ENLAZARREFX" => {
                if let Some(p) = path(args).or_else(|| rfd::FileDialog::new().add_filter("Dibujos", &["dwg", "dxf", "cota"]).pick_file()) {
                    self.attach_xref(p);
                }
            }
            "ENLAZARIMG" | "IMAGEATTACH" | "IMAGEN" | "ORTOFOTO" => {
                if let Some(p) = path(args).or_else(|| rfd::FileDialog::new().add_filter("Imágenes", &IMAGES).pick_file()) {
                    self.attach_image(p);
                }
            }
            "NUBEPUNTOS" | "POINTCLOUD" | "POINTCLOUDATTACH" | "ENLAZARNUBE" => {
                if let Some(p) = path(args).or_else(|| rfd::FileDialog::new().add_filter("Nubes de puntos", &["las", "laz", "xyz", "txt", "asc", "csv", "pts"]).pick_file()) {
                    self.attach_cloud(p);
                }
            }
            "NUBES" | "POINTCLOUDMANAGER" => self.refs.clouds = true,
            "NUBETERRENO" | "SURFACEFROMPOINTCLOUD" => match self.doc.clouds.first().map(|c| c.id) {
                Some(id) => self.cloud_surface(id, num(0).unwrap_or(1.0), num(1).unwrap_or(0.5), num(2).unwrap_or(20.0)),
                None => self.warn("Primero cargue una nube con NUBEPUNTOS"),
            },
            "TERRENOPLANO" => {
                let m = self.terrain_from_drawing();
                self.info(m);
            }
            "INTERSECCION" | "INTERSECTION" | "CREATEINTERSECTION" => {
                if self.refs.half == [0.0; 2] {
                    (self.refs.half, self.refs.radius, self.refs.crown) = ([3.5, 3.0], 8.0, 2.0);
                }
                self.refs.cross = true;
            }
            "GLORIETA" | "ROTONDA" | "ROUNDABOUT" => {
                if self.refs.dia == 0.0 {
                    let d = &mut self.refs;
                    (d.dia, d.ring, d.apron, d.leg_half, d.entry, d.exit, d.splitter) = (36.0, 7.0, 1.5, 3.5, 15.0, 18.0, 12.0);
                    if d.crown == 0.0 {
                        d.crown = 2.0;
                    }
                }
                self.refs.round = true;
            }
            "ALTURAOBJETO" | "THICKNESS" => match num(0) {
                Some(h) if h.is_finite() => {
                    let ids: std::collections::HashSet<u64> = self.picked().into_iter().collect();
                    if ids.is_empty() {
                        self.warn("Designe primero los objetos");
                        return true;
                    }
                    self.checkpoint();
                    self.doc.entities.iter_mut().filter(|e| ids.contains(&e.id)).for_each(|e| e.thick = h);
                    self.changed();
                    self.info(format!("{} objetos con altura {h:.2} m: se ven levantados en la vista 3D", ids.len()));
                }
                _ => self.warn("Escriba ALTURAOBJETO <metros> con los objetos designados"),
            },
            "ELEVAR" | "ELEV" => match num(0) {
                Some(z) if z.is_finite() => {
                    let ids: std::collections::HashSet<u64> = self.picked().into_iter().collect();
                    if ids.is_empty() {
                        self.warn("Designe primero los objetos");
                        return true;
                    }
                    self.checkpoint();
                    self.doc.entities.iter_mut().filter(|e| ids.contains(&e.id)).for_each(|e| e.set_elevation(z));
                    self.changed();
                    self.info(format!("{} objetos en la cota {z:.3}", ids.len()));
                }
                _ => self.warn("Escriba ELEVAR <cota> con los objetos designados"),
            },
            _ => return false,
        }
        true
    }

    pub fn cloud_surface(&mut self, id: u64, cell: f64, slope: f64, object: f64) {
        let name = self.doc.clouds.iter().find(|c| c.id == id).map(|c| format!("Terreno {}", c.name)).unwrap_or_default();
        self.checkpoint();
        match self.doc.surface_from_cloud(id, &name, cell, slope, object) {
            Ok((_, n)) => {
                self.changed();
                self.info(format!("Superficie «{name}» creada con {n} puntos de terreno"));
            }
            Err(e) => {
                self.undo.pop();
                self.error(e);
            }
        }
    }

    pub fn add_junction(&mut self, kind: Kind, crown: f64) {
        self.checkpoint();
        match self.doc.create_junction("", kind, crown, None) {
            Ok((_, m)) => {
                self.changed();
                self.info(m);
                self.refs.cross = false;
                self.refs.round = false;
            }
            Err(e) => {
                self.undo.pop();
                self.error(e);
            }
        }
    }
}

fn axis_combo(ui: &mut egui::Ui, id: &str, v: &mut Option<u64>, list: &[(u64, String)]) {
    if !list.iter().any(|a| Some(a.0) == *v) {
        *v = None;
    }
    let t = list.iter().find(|a| Some(a.0) == *v).map(|a| a.1.clone()).unwrap_or_else(|| "Elija…".into());
    egui::ComboBox::from_id_salt(id).width(190.0).selected_text(t).show_ui(ui, |ui| {
        for (i, n) in list {
            ui.selectable_value(v, Some(*i), n);
        }
    });
}

fn metres(ui: &mut egui::Ui, label: &str, v: &mut f64, r: std::ops::RangeInclusive<f64>) {
    ui.label(label);
    ui.add(egui::DragValue::new(v).range(r).speed(0.1).fixed_decimals(2).suffix(" m"));
    ui.end_row();
}

pub fn dialogs(app: &mut App, ctx: &egui::Context) {
    new_block(app, ctx);
    blocks(app, ctx);
    xrefs(app, ctx);
    clouds(app, ctx);
    junctions(app, ctx);
    if app.block_edit.is_some() {
        block_bar(app, ctx);
    }
}

fn new_block(app: &mut App, ctx: &egui::Context) {
    let mut open = app.refs.new_block;
    let mut go = false;
    egui::Window::new("Crear bloque").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
        ui.label(format!("Se unirán {} objetos.", app.selection.len()));
        ui.horizontal(|ui| {
            ui.label("Nombre");
            let r = ui.text_edit_singleline(&mut app.refs.block_name);
            if app.refs.block_name.is_empty() && !r.has_focus() {
                r.request_focus();
            }
            go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        });
        ui.label(RichText::new("El punto base queda en la esquina inferior izquierda.").color(theme::MUTED).size(12.0));
        go |= ui.add_enabled(!app.refs.block_name.trim().is_empty(), egui::Button::new("Crear bloque").fill(theme::PRIMARY)).clicked();
    });
    if go && !app.refs.block_name.trim().is_empty() {
        let n = app.refs.block_name.clone();
        app.make_block(&n, None);
        open = false;
    }
    app.refs.new_block = open;
}

/// Miniatura de un bloque.
fn thumb(ui: &mut egui::Ui, d: &Arc<cota_core::cad::BlockDef>, size: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(r, 3.0, theme::BG_CANVAS);
    let mut b = BBox::empty();
    d.entities.iter().for_each(|e| b.merge(&e.bbox()));
    if b.is_empty() {
        return;
    }
    let k = (size as f64 - 8.0) / b.width().max(b.height()).max(1e-9);
    let c = b.center();
    let f = |p: P2| r.center() + egui::vec2(((p.x - c.x) * k) as f32, (-(p.y - c.y) * k) as f32);
    let p = ui.painter().with_clip_rect(r);
    let mut n = 0;
    for e in &d.entities {
        for l in e.outline() {
            if l.len() > 1 {
                p.add(egui::Shape::line(l.iter().map(|q| f(*q)).collect(), egui::Stroke::new(1.0, theme::TEXT)));
            }
            n += l.len();
        }
        if n > 4000 {
            break;
        }
    }
}

fn blocks(app: &mut App, ctx: &egui::Context) {
    let mut open = app.refs.blocks;
    if !open {
        return;
    }
    if app.refs.scale == [0.0; 3] {
        app.refs.scale = [1.0; 3];
    }
    let mut act: Option<&str> = None;
    egui::Window::new("Bloques").open(&mut open).default_width(430.0).show(ctx, |ui| {
        let list = app.doc.blocks.clone();
        if list.is_empty() {
            ui.label("Este dibujo no tiene bloques.");
            ui.label(RichText::new("Designe objetos y escriba BLOQUE para crear uno, o abra un DWG que los traiga.").color(theme::MUTED));
            return;
        }
        let count = app.doc.block_counts();
        egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
            for b in &list {
                let sel = app.refs.pick.eq_ignore_ascii_case(&b.name);
                egui::Frame::default().fill(if sel { theme::HOVER } else { theme::PANEL }).inner_margin(4.0).corner_radius(3.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let r = ui.horizontal(|ui| {
                        thumb(ui, b, 40.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&b.name).strong());
                            let n = count.get(&b.name.to_lowercase()).copied().unwrap_or(0);
                            let mut t = format!("{} objetos · puesto {} {}", b.entities.len(), n, if n == 1 { "vez" } else { "veces" });
                            if !b.attdefs.is_empty() {
                                t += &format!(" · atributos: {}", b.attdefs.iter().map(|a| a.tag.as_str()).collect::<Vec<_>>().join(", "));
                            }
                            ui.label(RichText::new(t).color(theme::MUTED).size(12.0));
                        });
                    }).response;
                    if ui.interact(r.rect, ui.scope_id().with(&b.name), egui::Sense::click()).clicked() {
                        app.refs.pick = b.name.clone();
                    }
                });
            }
        });
        ui.separator();
        let ok = app.doc.block(&app.refs.pick).is_some();
        ui.horizontal(|ui| {
            ui.label("Escala");
            let mut s = app.refs.scale[0];
            if ui.add(egui::DragValue::new(&mut s).speed(0.05).range(0.0001..=100000.0)).changed() {
                app.refs.scale = [s; 3];
            }
            ui.label("Giro");
            ui.add(egui::DragValue::new(&mut app.refs.rot).speed(1.0).suffix("°"));
            if ui.add_enabled(ok, egui::Button::new("Insertar").fill(theme::PRIMARY)).clicked() {
                act = Some("ins");
            }
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(ok, egui::Button::new("Designar todos")).on_hover_text("Designa todas las inserciones de este bloque").clicked() {
                act = Some("all");
            }
            if ui.button("Quitar los que no se usan").clicked() {
                act = Some("purge");
            }
        });
        ui.collapsing("Agregar un atributo", |ui| {
            ui.label(RichText::new("Un dato que se escribe en cada inserción: número de poste, especie, cota…").color(theme::MUTED).size(12.0));
            egui::Grid::new("att").num_columns(2).show(ui, |ui| {
                ui.label("Etiqueta");
                ui.text_edit_singleline(&mut app.refs.att.tag);
                ui.end_row();
                ui.label("Valor inicial");
                ui.text_edit_singleline(&mut app.refs.att.default);
                ui.end_row();
                ui.label("Altura del texto");
                ui.add(egui::DragValue::new(&mut app.refs.att.h).speed(0.05).range(0.0..=1000.0));
                ui.end_row();
            });
            if ui.add_enabled(ok && !app.refs.att.tag.trim().is_empty(), egui::Button::new("Agregar atributo")).clicked() {
                act = Some("att");
            }
        });
    });
    app.refs.blocks = open;
    let name = app.refs.pick.clone();
    match act {
        Some("ins") => {
            let (s, r) = (app.refs.scale, app.refs.rot.to_radians());
            app.set_tool(Tool::PlaceBlock { name, scale: s, rot: r });
        }
        Some("all") => {
            app.selection = app.doc.entities.iter().filter(|e| matches!(&e.geom, Geometry::Insert(i) if i.name.eq_ignore_ascii_case(&name))).map(|e| ObjRef::Entity(e.id)).collect();
            app.info(format!("{} inserciones de «{name}»", app.selection.len()));
        }
        Some("purge") => {
            app.checkpoint();
            let g = app.doc.purge_blocks();
            if g.is_empty() {
                app.undo.pop();
                app.info("Todos los bloques están en uso");
            } else {
                app.changed();
                app.info(format!("Se quitaron {} bloques: {}", g.len(), g.join(", ")));
            }
        }
        Some("att") => app.add_attribute(&name),
        _ => {}
    }
}

impl App {
    fn add_attribute(&mut self, name: &str) {
        let Some(d) = self.doc.block(name).cloned() else { return };
        let mut a = self.refs.att.clone();
        a.tag = a.tag.trim().replace(' ', "_").to_uppercase();
        if d.attdefs.iter().any(|x| x.tag == a.tag) {
            return self.warn(format!("El bloque ya tiene el atributo {}", a.tag));
        }
        let mut b = BBox::empty();
        d.entities.iter().for_each(|e| b.merge(&e.bbox()));
        if !(a.h > 0.0) {
            a.h = (b.height().max(b.width()) * 0.15).max(0.01);
        }
        // a la derecha del dibujo, uno debajo de otro
        a.p = P2::new(b.max.x + a.h * 0.5, b.max.y - a.h * (1.0 + 1.6 * d.attdefs.len() as f64));
        a.prompt = a.tag.clone();
        self.checkpoint();
        let mut atts = d.attdefs.clone();
        atts.push(a.clone());
        if let Err(e) = self.doc.define_block(name, d.base, d.entities.clone(), atts) {
            self.undo.pop();
            return self.error(e);
        }
        // las inserciones que ya estaban reciben el dato con su valor inicial
        self.doc.entities.iter_mut().for_each(|e| {
            let z = e.z;
            if let Geometry::Insert(i) = &mut e.geom {
                if i.name.eq_ignore_ascii_case(name) {
                    let x = i.aff(z);
                    i.attribs.push(cota_core::blocks::attrib_of(&a, &x));
                }
            }
        });
        self.changed();
        self.refs.att = AttDef::default();
        self.info(format!("Atributo {} agregado a «{name}»", a.tag));
    }
}

fn block_bar(app: &mut App, ctx: &egui::Context) {
    let mut end = None;
    let name = app.block_edit.as_ref().map(|b| b.name.clone()).unwrap_or_default();
    egui::Area::new(egui::Id::unique("block_bar")).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 150.0)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).fill(theme::PANEL_DARK).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("Editando el bloque «{name}»"));
                if ui.add(egui::Button::new("Guardar bloque").fill(theme::PRIMARY)).clicked() {
                    end = Some(true);
                }
                if ui.button("Cancelar").clicked() {
                    end = Some(false);
                }
            });
        });
    });
    if let Some(s) = end {
        app.end_block_edit(s);
    }
}

fn xrefs(app: &mut App, ctx: &egui::Context) {
    let mut open = app.refs.xrefs;
    if !open {
        return;
    }
    let mut act: Option<(u64, &str)> = None;
    let mut vis: Option<(u64, bool)> = None;
    egui::Window::new("Referencias externas").open(&mut open).default_width(560.0).show(ctx, |ui| {
        if ui.button("Enlazar dibujo…").clicked() {
            act = Some((0, "add"));
        }
        ui.separator();
        if app.doc.xrefs.is_empty() {
            ui.label("No hay referencias. Enlace un DWG, DXF o .cota para verlo debajo de su dibujo sin copiarlo.");
        }
        for x in &app.doc.xrefs {
            ui.horizontal(|ui| {
                let mut v = x.visible;
                if ui.checkbox(&mut v, "").on_hover_text("Mostrar u ocultar").changed() {
                    vis = Some((x.id, v));
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&x.name).strong());
                        let (t, c) = match (&x.data, app.links.busy.contains(&x.path), app.links.xrefs.get(&x.path)) {
                            (Some(d), ..) => (format!("{} objetos", d.entities.len()), theme::OK),
                            (_, true, _) => ("Cargando…".into(), theme::ACCENT),
                            (_, _, Some(Err(e))) => (e.clone(), theme::WARN),
                            _ => ("Sin cargar".into(), theme::MUTED),
                        };
                        ui.label(RichText::new(t).color(c).size(12.0));
                    });
                    ui.label(RichText::new(&x.path).color(theme::MUTED).size(11.5));
                    ui.horizontal(|ui| {
                        for (k, t, tip) in [("re", "Volver a cargar", "Lee otra vez el archivo"), ("path", "Cambiar archivo…", "Si se movió o cambió de nombre"), ("bind", "Unir al dibujo", "La copia dentro del proyecto como un bloque"), ("del", "Quitar", "Deja de mostrarla; no borra el archivo")] {
                            if ui.add_enabled(k != "bind" || x.data.is_some(), egui::Button::new(t).small()).on_hover_text(tip).clicked() {
                                act = Some((x.id, k));
                            }
                        }
                    });
                });
            });
            ui.separator();
        }
    });
    app.refs.xrefs = open;
    if let Some((id, v)) = vis {
        app.checkpoint();
        if let Some(x) = app.doc.xrefs.iter_mut().find(|x| x.id == id) {
            x.visible = v;
        }
        app.changed();
    }
    let path = |app: &App, id| app.doc.xrefs.iter().find(|x| x.id == id).map(|x| x.path.clone()).unwrap_or_default();
    match act {
        Some((_, "add")) => {
            app.refs_command("ENLAZARX", &[]);
        }
        Some((id, "re")) => {
            let p = path(app, id);
            app.reload(&p, true);
        }
        Some((id, "path")) => {
            if let Some(p) = rfd::FileDialog::new().add_filter("Dibujos", &["dwg", "dxf", "cota"]).pick_file() {
                app.checkpoint();
                if let Some(x) = app.doc.xrefs.iter_mut().find(|x| x.id == id) {
                    (x.path, x.data) = (p.display().to_string(), None);
                }
                app.changed();
            }
        }
        Some((id, "bind")) => {
            app.checkpoint();
            match app.doc.bind_xref(id) {
                Ok(_) => {
                    app.changed();
                    app.info("Referencia unida al dibujo como bloque");
                }
                Err(e) => {
                    app.undo.pop();
                    app.error(e);
                }
            }
        }
        Some((id, "del")) => {
            app.checkpoint();
            app.doc.detach_xref(id);
            app.changed();
        }
        _ => {}
    }
}

fn clouds(app: &mut App, ctx: &egui::Context) {
    let mut open = app.refs.clouds;
    if !open {
        return;
    }
    if app.refs.cell == 0.0 {
        (app.refs.cell, app.refs.slope, app.refs.object) = (1.0, 0.5, 20.0);
    }
    let mut act: Option<(u64, &str)> = None;
    let mut look: Option<(u64, bool, CloudColor)> = None;
    egui::Window::new("Nubes de puntos").open(&mut open).default_width(520.0).show(ctx, |ui| {
        if ui.button("Cargar nube…").on_hover_text("LAS, LAZ, XYZ, TXT, ASC o PTS").clicked() {
            act = Some((0, "add"));
        }
        ui.separator();
        if app.doc.clouds.is_empty() {
            ui.label("Cargue una nube de escáner, dron o LiDAR para verla en 3D y sacar el terreno.");
        }
        for c in &app.doc.clouds {
            ui.horizontal(|ui| {
                let (mut v, mut m) = (c.visible, c.color);
                ui.checkbox(&mut v, "");
                ui.label(RichText::new(&c.name).strong());
                let (t, k) = match (&c.data, app.links.busy.contains(&c.path)) {
                    (Some(d), _) => (format!("{} puntos{}", d.total, if d.has_ground() { ", clasificada" } else { "" }), theme::OK),
                    (_, true) => ("Cargando…".into(), theme::ACCENT),
                    _ => ("Sin cargar".into(), theme::WARN),
                };
                ui.label(RichText::new(t).color(k).size(12.0));
                egui::ComboBox::from_id_salt(("cc", c.id)).selected_text(color_name(m)).show_ui(ui, |ui| {
                    for k in [CloudColor::Real, CloudColor::Height, CloudColor::Class, CloudColor::Intensity] {
                        ui.selectable_value(&mut m, k, color_name(k));
                    }
                });
                if (v, m) != (c.visible, c.color) {
                    look = Some((c.id, v, m));
                }
            });
            ui.label(RichText::new(&c.path).color(theme::MUTED).size(11.5));
            ui.horizontal(|ui| {
                if ui.add_enabled(c.data.is_some(), egui::Button::new("Crear terreno").fill(theme::PRIMARY)).clicked() {
                    act = Some((c.id, "tin"));
                }
                if ui.button("Volver a cargar").clicked() {
                    act = Some((c.id, "re"));
                }
                if ui.button("Quitar").clicked() {
                    act = Some((c.id, "del"));
                }
            });
            ui.separator();
        }
        if !app.doc.clouds.is_empty() {
            ui.label("Para crear el terreno");
            egui::Grid::new("cl").num_columns(2).show(ui, |ui| {
                let d = &mut app.refs;
                metres(ui, "Un punto cada", &mut d.cell, 0.05..=100.0);
                ui.label("Pendiente máxima del terreno");
                ui.add(egui::DragValue::new(&mut d.slope).range(0.05..=5.0).speed(0.05).custom_formatter(|v, _| format!("{:.0} %", v * 100.0)));
                ui.end_row();
                metres(ui, "Ancho de la construcción más grande", &mut d.object, 0.0..=300.0);
            });
            ui.label(RichText::new("Si la nube ya viene clasificada se usan sus puntos de terreno; si no, se quitan construcciones y árboles con estos valores.").color(theme::MUTED).size(12.0));
        }
    });
    app.refs.clouds = open;
    if let Some((id, v, m)) = look {
        app.checkpoint();
        if let Some(c) = app.doc.clouds.iter_mut().find(|c| c.id == id) {
            (c.visible, c.color) = (v, m);
        }
        app.changed();
    }
    match act {
        Some((_, "add")) => {
            app.refs_command("NUBEPUNTOS", &[]);
        }
        Some((id, "tin")) => {
            let (a, b, c) = (app.refs.cell, app.refs.slope, app.refs.object);
            app.cloud_surface(id, a, b, c);
        }
        Some((id, "re")) => {
            let p = app.doc.clouds.iter().find(|c| c.id == id).map(|c| c.path.clone()).unwrap_or_default();
            app.reload(&p, false);
        }
        Some((id, "del")) => {
            app.checkpoint();
            app.doc.clouds.retain(|c| c.id != id);
            app.changed();
        }
        _ => {}
    }
}

fn color_name(c: CloudColor) -> &'static str {
    match c {
        CloudColor::Real => "Color real",
        CloudColor::Height => "Por altura",
        CloudColor::Class => "Por clase",
        CloudColor::Intensity => "Por intensidad",
    }
}

fn junctions(app: &mut App, ctx: &egui::Context) {
    let axes: Vec<(u64, String)> = app.doc.alignments.iter().map(|a| (a.id, a.name.clone())).collect();
    let mut open = app.refs.cross;
    let mut go: Option<Kind> = None;
    egui::Window::new("Intersección").open(&mut open).resizable(false).show(ctx, |ui| {
        if axes.len() < 2 {
            ui.label("Se necesitan dos alineamientos que se crucen o se toquen.");
            return;
        }
        let d = &mut app.refs;
        egui::Grid::new("jx").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("Vía principal");
            axis_combo(ui, "ja", &mut d.a, &axes);
            ui.end_row();
            ui.label("Vía que llega");
            axis_combo(ui, "jb", &mut d.b, &axes);
            ui.end_row();
            metres(ui, "Media calzada de la principal", &mut d.half[0], 1.0..=40.0);
            metres(ui, "Media calzada de la que llega", &mut d.half[1], 1.0..=40.0);
            metres(ui, "Radio de las esquinas", &mut d.radius, 0.5..=200.0);
            ui.label("Bombeo");
            ui.add(egui::DragValue::new(&mut d.crown).range(0.0..=10.0).speed(0.1).suffix(" %"));
            ui.end_row();
        });
        ui.label(RichText::new("La principal conserva su rasante; la otra se empalma a su borde. Si luego mueve un eje, la intersección se recalcula.").color(theme::MUTED).size(12.0));
        if let (Some(a), Some(b)) = (d.a, d.b) {
            if ui.add_enabled(a != b, egui::Button::new("Crear intersección").fill(theme::PRIMARY)).clicked() {
                go = Some(Kind::Cross { a, b, half_a: d.half[0], half_b: d.half[1], radius: d.radius });
            }
        }
        listed(app, ui);
    });
    app.refs.cross = open;
    let mut open = app.refs.round;
    let mut pick = false;
    egui::Window::new("Glorieta").open(&mut open).resizable(false).show(ctx, |ui| {
        if axes.is_empty() {
            ui.label("Se necesitan alineamientos que pasen por el centro o terminen en él.");
            return;
        }
        let d = &mut app.refs;
        ui.label("Vías que llegan");
        for (id, n) in &axes {
            let mut on = d.legs.contains(id);
            if ui.checkbox(&mut on, n).changed() {
                if on { d.legs.push(*id) } else { d.legs.retain(|x| x != id) }
            }
        }
        d.legs.retain(|l| axes.iter().any(|a| a.0 == *l));
        // centro propuesto: el cruce de los dos primeros ejes
        if let ([a, b, ..], None) = (d.legs.as_slice(), d.center) {
            if let (Some(a), Some(b)) = (app.doc.alignment(*a), app.doc.alignment(*b)) {
                d.center = cota_core::junction::crossing(a, b, 5.0, None).map(|c| c.2);
            }
        }
        ui.horizontal(|ui| {
            ui.label("Centro");
            ui.label(RichText::new(d.center.map(|c| format!("E {:.2}  N {:.2}", c.x, c.y)).unwrap_or_else(|| "sin definir".into())).monospace());
            pick = ui.button("Señalar").clicked();
        });
        egui::Grid::new("gl").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            metres(ui, "Diámetro exterior", &mut d.dia, 10.0..=300.0);
            metres(ui, "Ancho del anillo", &mut d.ring, 3.0..=30.0);
            metres(ui, "Franja montable", &mut d.apron, 0.0..=10.0);
            metres(ui, "Media calzada de los ramales", &mut d.leg_half, 2.0..=20.0);
            metres(ui, "Radio de entrada", &mut d.entry, 4.0..=200.0);
            metres(ui, "Radio de salida", &mut d.exit, 4.0..=200.0);
            metres(ui, "Largo de las isletas separadoras", &mut d.splitter, 0.0..=100.0);
            ui.label("Pendiente del anillo hacia afuera");
            ui.add(egui::DragValue::new(&mut d.crown).range(0.0..=10.0).speed(0.1).suffix(" %"));
            ui.end_row();
        });
        if let Some(c) = d.center {
            if ui.add_enabled(!d.legs.is_empty(), egui::Button::new("Crear glorieta").fill(theme::PRIMARY)).clicked() {
                go = Some(Kind::Round { center: c, legs: d.legs.clone(), diameter: d.dia, ring: d.ring, apron: d.apron, half: d.leg_half, entry: d.entry, exit: d.exit, splitter: d.splitter });
            }
        }
        listed(app, ui);
    });
    app.refs.round = open;
    if pick {
        app.set_tool(Tool::JunctionCenter);
    }
    if let Some(k) = go {
        let c = app.refs.crown / 100.0;
        app.add_junction(k, c);
    }
}

/// Las que ya existen, con su botón para borrarlas completas.
fn listed(app: &mut App, ui: &mut egui::Ui) {
    if app.doc.junctions.is_empty() {
        return;
    }
    ui.separator();
    let mut del = None;
    for j in &app.doc.junctions {
        ui.horizontal(|ui| {
            ui.label(&j.name);
            if ui.small_button("Borrar").clicked() {
                del = Some(j.id);
            }
        });
    }
    if let Some(id) = del {
        app.checkpoint();
        app.doc.delete_junction(id);
        app.changed();
    }
}

// ---------------- etiquetas ----------------
use cota_core::labels::{self, Target};

#[derive(Default)]
pub struct LabelDlg {
    pub open: bool,
    pub kind: usize,
    pub text: String,
    loaded: Option<usize>,
}

/// Ventana de estilos: una plantilla por tipo de etiqueta, con sus campos y cómo queda.
pub fn label_styles(app: &mut App, ctx: &egui::Context) {
    let mut open = app.labels.open;
    if !open {
        return;
    }
    let mut save = None;
    egui::Window::new("Estilos de etiqueta").open(&mut open).default_width(520.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label("Etiqueta de");
            egui::ComboBox::from_id_salt("lk").width(210.0).selected_text(labels::KINDS[app.labels.kind].name).show_ui(ui, |ui| {
                for (i, k) in labels::KINDS.iter().enumerate() {
                    ui.selectable_value(&mut app.labels.kind, i, k.name);
                }
            });
        });
        let k = app.labels.kind;
        if app.labels.loaded != Some(k) {
            app.labels.text = app.doc.styles.get(k).to_string();
            app.labels.loaded = Some(k);
        }
        ui.add_space(4.0);
        ui.add(egui::TextEdit::singleline(&mut app.labels.text).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
        ui.label(RichText::new("Escriba el texto y ponga los datos entre llaves. «|» pasa al renglón siguiente y «:2» son los decimales.").color(theme::MUTED).size(12.0));
        ui.horizontal_wrapped(|ui| {
            for f in labels::KINDS[k].fields {
                if ui.small_button(format!("{{{f}}}")).clicked() {
                    app.labels.text += &format!("{{{f}}}");
                }
            }
        });
        ui.separator();
        let bad = labels::unknown(k, &app.labels.text);
        if bad.is_empty() {
            egui::Frame::default().fill(theme::BG_CANVAS).inner_margin(8.0).corner_radius(3.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for l in labels::fill(&app.labels.text, &sample) {
                    ui.label(RichText::new(l).monospace().color(theme::TEXT));
                }
            });
        } else {
            ui.label(RichText::new(format!("No existe {}: revise cómo está escrito", bad.join(", "))).color(theme::WARN));
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(bad.is_empty(), egui::Button::new("Aplicar").fill(theme::PRIMARY)).clicked() {
                save = Some(app.labels.text.trim().to_string());
            }
            if ui.button("Volver a la original").clicked() {
                app.labels.text = labels::KINDS[k].default.to_string();
                save = Some(String::new());
            }
        });
    });
    app.labels.open = open;
    if let Some(s) = save {
        let k = app.labels.kind;
        app.checkpoint();
        *app.doc.styles.slot(k) = if s == labels::KINDS[k].default { String::new() } else { s };
        app.changed();
        app.info(format!("Estilo de «{}» aplicado", labels::KINDS[k].name));
    }
    if !open {
        app.labels.loaded = None;
    }
}

/// Valores de muestra para ver cómo queda una plantilla.
fn sample(f: &str) -> Option<labels::Val> {
    use labels::Val::{Num, Text};
    Some(match f {
        "numero" => Text("125".into()),
        "cota" | "tapa" | "terreno" | "rasante" => Num(2548.376, 2),
        "fondo" | "batea_ini" => Num(2546.52, 2),
        "batea_fin" => Num(2546.1, 2),
        "descripcion" => Text("BORDE VIA".into()),
        "norte" => Num(2_070_125.418, 3),
        "este" => Num(4_880_310.225, 3),
        "nombre" => Text("P-12".into()),
        "tipo" => Text("Hidrante".into()),
        "profundidad" => Num(1.856, 2),
        "diametro" => Num(200.0, 0),
        "pulgadas" => Num(8.0, 1),
        "longitud" => Num(48.25, 1),
        "pendiente" => Num(1.85, 2),
        "material" => Text("PVC".into()),
        "demanda" => Num(1.2, 2),
        "superficie" => Text("Terreno".into()),
        "abscisa" => Text("K0+245.30".into()),
        "desplazamiento" => Num(4.25, 2),
        "lado" => Text("der.".into()),
        "eje" => Text("Vía principal".into()),
        "rumbo" => Text("N 45°12'30\" E".into()),
        "azimut" => Text("45°12'30\"".into()),
        "distancia" => Num(18.4, 2),
        "radio" => Num(25.0, 2),
        "delta" => Text("32°10'00\"".into()),
        "area" => Num(312.45, 2),
        "hectareas" => Num(0.0312, 4),
        "perimetro" => Num(72.8, 2),
        _ => return None,
    })
}

impl App {
    pub fn label_command(&mut self, cmd: &str, args: &[String]) -> bool {
        match cmd {
            "MAPA" | "GEOMAP" | "MAP" | "SATELITE" => self.map_command(args),
            "ESTILOETIQUETA" | "LABELSTYLE" | "ESTILOSETIQUETA" => {
                self.labels.open = true;
                self.labels.loaded = None;
            }
            "ETIQUETA" | "LABEL" | "ADDLABELS" => {
                let what = args.first().map(|s| s.to_uppercase()).unwrap_or_default();
                let k = match what.chars().next() {
                    Some('C') => 0,
                    Some('E' | 'S') => 1,
                    Some('L' | 'R') => 2,
                    Some('A') if what.starts_with("AB") => 1,
                    Some('A') => 3,
                    _ => {
                        self.info("ETIQUETA COTA (superficie) · ABSCISA (eje) · LINDERO (rumbo y distancia) · AREA");
                        return true;
                    }
                };
                self.start_tag(k);
            }
            _ => return false,
        }
        true
    }

    fn start_tag(&mut self, k: u8) {
        if k == 0 && !self.doc.surfaces.iter().any(|s| !s.tin.triangles.is_empty()) {
            return self.warn("No hay superficies para etiquetar");
        }
        if k == 1 && self.doc.alignments.is_empty() {
            return self.warn("No hay alineamientos");
        }
        self.set_tool(Tool::Tag { kind: k, at: None });
    }

    /// Clic con la herramienta de etiquetas. Devuelve si sigue activa.
    pub fn tag_click(&mut self, kind: u8, at: &mut Option<P2>, p: P2) -> bool {
        let tol = 8.0 / self.view.scale;
        let near = |app: &App| cota_core::project::pick(app.scene.query(&BBox { min: P2::new(p.x - tol, p.y - tol), max: P2::new(p.x + tol, p.y + tol) }).iter().map(|i| &app.prims[*i as usize]).filter(|x| matches!(x.owner, Some(ObjRef::Entity(_)))), p, tol);
        let (target, a) = match (kind, *at) {
            (0 | 1, None) => {
                *at = Some(p);
                self.info("Clic donde va el texto (el mismo punto para ponerlo al lado):");
                return true;
            }
            (0, Some(a)) => {
                let s = self.doc.surfaces.iter().rev().find(|s| s.tin.elevation_at(a).is_some()).map(|s| s.id);
                (s.map(|surface| Target::Spot { surface }), a)
            }
            (1, Some(a)) => {
                let best = self.dialogs.alignment.alignment.into_iter().chain(self.doc.alignments.iter().map(|x| x.id)).filter_map(|id| self.doc.alignment(id).and_then(|x| x.station_offset(a)).map(|s| (id, s.1.abs()))).min_by(|x, y| x.1.total_cmp(&y.1));
                (best.map(|b| Target::Station { alignment: b.0 }), a)
            }
            (2, _) => {
                let e = near(self).and_then(|o| if let ObjRef::Entity(i) = o { self.doc.nearest_segment(i, p).map(|s| (i, s)) } else { None });
                (e.map(|(entity, seg)| Target::Segment { entity, seg }), p)
            }
            _ => {
                // el contorno más pequeño que contiene el punto, o el que se tocó
                let inside = self.doc.entities.iter().filter(|e| self.doc.layer_visible(&e.layer)).filter_map(|e| crate::design_tools::closed_ring(&e.geom).map(|r| (e.id, r))).filter(|(_, r)| cota_core::geom::point_in_polygon(p, r)).map(|(i, r)| (i, cota_core::geom::polygon_area(&r).abs())).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
                (inside.map(|entity| Target::Area { entity }), p)
            }
        };
        *at = None;
        let Some(t) = target else {
            self.warn(match kind {
                0 => "El punto está fuera de las superficies",
                1 => "El punto no queda frente a ningún eje",
                2 => "Ahí no hay una línea",
                _ => "El punto no está dentro de un contorno cerrado",
            });
            return true;
        };
        self.checkpoint();
        match self.doc.add_tag(t, a, p) {
            Ok(_) => self.changed(),
            Err(e) => {
                self.undo.pop();
                self.warn(e);
            }
        }
        true
    }
}
