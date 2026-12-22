//! Documento del proyecto: todos los objetos, operaciones, renderizado a primitivas, planos y archivos.
use crate::alignment::Alignment;
use crate::cad::{aci_rgb, default_layers, entity_prims, Align, Entity, Geometry, Layer, ObjRef, Prim, PrimKind, Rgb};
use crate::corridor::{Assembly, Corridor};
use crate::geom::{station_text, BBox, P2, P3};
use crate::pdf::{write_pdf, Page};
use crate::pipes::{PipeNetwork, PressureNetwork};
use crate::points::{CogoPoint, PointGroup};
use crate::profile::{auto_layout, Profile, ProfileKind, Pvi};
use crate::sections::SampleLineGroup;
use crate::surface::{ramp, tri_slope, AnalysisMode, Surface, Tin};
use serde::{Deserialize, Serialize};

pub const FILE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub coordinate_system: String,
    /// Altura del texto impreso (mm).
    pub text_height_mm: f64,
    /// Escala de anotación (1:N) para tamaños de texto en el modelo.
    pub annotation_scale: f64,
    pub label_points: bool,
    pub point_label_elev: bool,
    pub point_label_desc: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            coordinate_system: "MAGNA-SIRGAS / Origen Nacional (EPSG:9377)".into(),
            text_height_mm: 2.5,
            annotation_scale: 500.0,
            label_points: true,
            point_label_elev: true,
            point_label_desc: true,
        }
    }
}

impl Settings {
    /// Altura de texto en unidades de modelo (m).
    pub fn th(&self) -> f64 {
        self.text_height_mm * self.annotation_scale / 1000.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProfileView {
    pub id: u64,
    pub name: String,
    pub alignment_id: u64,
    pub origin: P2,
    pub vexag: f64,
    /// Cota de la línea base (0 = automática).
    pub datum: f64,
    pub top: f64,
    pub grid_h: f64,
    pub grid_v: f64,
    pub profile_ids: Vec<u64>,
    pub pipe_network_ids: Vec<u64>,
    pub pressure_network_ids: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionViewGroup {
    pub id: u64,
    pub name: String,
    pub sample_group_id: u64,
    pub origin: P2,
    pub rows: usize,
    pub gap: f64,
    pub vexag: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TitleBlock {
    pub company: String,
    pub project: String,
    pub sheet_title: String,
    pub sheet_number: String,
    pub drawn: String,
    pub checked: String,
    pub date: String,
    pub location: String,
    pub notes: String,
}

impl Default for TitleBlock {
    fn default() -> Self {
        TitleBlock {
            company: "Empresa".into(),
            project: "Proyecto".into(),
            sheet_title: "Planta general".into(),
            sheet_number: "1 de 1".into(),
            drawn: String::new(),
            checked: String::new(),
            date: String::new(),
            location: String::new(),
            notes: String::new(),
        }
    }
}

/// Ventana adicional dentro de una presentación (posición y tamaño en mm sobre el papel).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub scale: f64,
    pub center: P2,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub id: u64,
    pub name: String,
    pub paper: String,
    pub paper_w: f64,
    pub paper_h: f64,
    pub scale: f64,
    pub center: P2,
    pub title: TitleBlock,
    #[serde(default)]
    pub viewports: Vec<Viewport>,
    /// Espacio papel importado de un DWG/DXF (si existe, la hoja se dibuja tal cual, sin cajetín generado).
    #[serde(default)]
    pub paper_space: Option<crate::cad::PaperSpace>,
}

pub const PAPERS: [(&str, f64, f64); 7] = [
    ("A0 horizontal", 1189.0, 841.0),
    ("A1 horizontal", 841.0, 594.0),
    ("A2 horizontal", 594.0, 420.0),
    ("A3 horizontal", 420.0, 297.0),
    ("A4 horizontal", 297.0, 210.0),
    ("Carta horizontal", 279.4, 215.9),
    ("Pliego 100x70", 1000.0, 700.0),
];

impl Layout {
    /// Zona de dibujo (mm): (x, y, ancho, alto). El cajetín ocupa una franja a la derecha.
    pub fn viewport_mm(&self) -> (f64, f64, f64, f64) {
        let strip = (self.paper_w * 0.2).clamp(55.0, 90.0);
        let m = 10.0;
        (m + 10.0, m, self.paper_w - 2.0 * m - 10.0 - strip, self.paper_h - 2.0 * m)
    }
    /// Extensión del modelo que cabe en la ventana.
    pub fn model_window(&self) -> BBox {
        let (_, _, w, h) = self.viewport_mm();
        let k = 1000.0 / self.scale; // mm por m
        let (mw, mh) = (w / k, h / k);
        BBox { min: P2::new(self.center.x - mw / 2.0, self.center.y - mh / 2.0), max: P2::new(self.center.x + mw / 2.0, self.center.y + mh / 2.0) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub settings: Settings,
    pub layers: Vec<Layer>,
    pub current_layer: String,
    pub entities: Vec<Entity>,
    pub points: Vec<CogoPoint>,
    pub point_groups: Vec<PointGroup>,
    pub surfaces: Vec<Surface>,
    pub alignments: Vec<Alignment>,
    pub profiles: Vec<Profile>,
    pub profile_views: Vec<ProfileView>,
    pub assemblies: Vec<Assembly>,
    pub corridors: Vec<Corridor>,
    pub sample_groups: Vec<SampleLineGroup>,
    pub section_views: Vec<SectionViewGroup>,
    pub pipe_networks: Vec<PipeNetwork>,
    pub pressure_networks: Vec<PressureNetwork>,
    pub layouts: Vec<Layout>,
    pub next_id: u64,
}

impl Default for Project {
    fn default() -> Self {
        Self::new("Proyecto sin título")
    }
}

impl Project {
    pub fn new(name: &str) -> Self {
        let mut p = Project {
            version: FILE_VERSION,
            name: name.into(),
            settings: Settings::default(),
            layers: default_layers(),
            current_layer: "0".into(),
            entities: vec![],
            points: vec![],
            point_groups: vec![],
            surfaces: vec![],
            alignments: vec![],
            profiles: vec![],
            profile_views: vec![],
            assemblies: vec![],
            corridors: vec![],
            sample_groups: vec![],
            section_views: vec![],
            pipe_networks: vec![],
            pressure_networks: vec![],
            layouts: vec![],
            next_id: 1,
        };
        let id = p.new_id();
        p.point_groups.push(PointGroup::all_points(id));
        let a1 = p.new_id();
        p.assemblies.push(Assembly::rural(a1));
        let a2 = p.new_id();
        p.assemblies.push(Assembly::urban(a2));
        p
    }

    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    // ---------------- archivos ----------------
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
    pub fn from_json(s: &str) -> Result<Project, String> {
        let mut p: Project = serde_json::from_str(s).map_err(|e| format!("Archivo de proyecto inválido: {e}"))?;
        for sf in &mut p.surfaces {
            sf.tin.rebuild_index();
        }
        Ok(p)
    }

    // ---------------- capas ----------------
    pub fn layer(&self, name: &str) -> Option<&Layer> {
        self.layers.iter().find(|l| l.name == name)
    }
    pub fn ensure_layer(&mut self, name: &str, color: u8) {
        if self.layer(name).is_none() {
            self.layers.push(Layer::new(name, color));
        }
    }
    pub fn layer_visible(&self, name: &str) -> bool {
        self.layer(name).map(|l| l.visible()).unwrap_or(true)
    }
    pub fn layer_color(&self, name: &str) -> u8 {
        self.layer(name).map(|l| l.color).unwrap_or(7)
    }

    // ---------------- entidades ----------------
    pub fn add_entity(&mut self, geom: Geometry) -> u64 {
        let id = self.new_id();
        let layer = self.current_layer.clone();
        self.entities.push(Entity { id, layer, color: None, geom });
        id
    }

    // ---------------- puntos ----------------
    pub fn add_points(&mut self, pts: Vec<CogoPoint>) {
        self.points.extend(pts);
        self.points.sort_by_key(|p| p.number);
    }
    pub fn next_point_number(&self) -> u32 {
        self.points.iter().map(|p| p.number).max().unwrap_or(0) + 1
    }
    pub fn group_points(&self, gid: u64) -> Vec<P3> {
        self.point_groups.iter().find(|g| g.id == gid).map(|g| g.select(&self.points).into_iter().map(|p| p.p3()).collect()).unwrap_or_default()
    }

    // ---------------- superficies ----------------
    pub fn surface(&self, id: u64) -> Option<&Surface> {
        self.surfaces.iter().find(|s| s.id == id)
    }
    pub fn create_surface(&mut self, name: &str, groups: Vec<u64>) -> u64 {
        let id = self.new_id();
        let mut s = Surface::new(id, name);
        s.definition.point_group_ids = groups;
        self.surfaces.push(s);
        self.rebuild_surface(id);
        id
    }
    /// Recalcula la TIN de una superficie; devuelve mensajes.
    pub fn rebuild_surface(&mut self, id: u64) -> Vec<String> {
        let Some(idx) = self.surfaces.iter().position(|s| s.id == id) else { return vec![] };
        let def = self.surfaces[idx].definition.clone();
        let mut pts: Vec<P3> = Vec::new();
        for g in &def.point_group_ids {
            pts.extend(self.group_points(*g));
        }
        pts.extend(def.extra_points.iter().copied());
        let (tin, rep) = Tin::build(&pts, &def.breaklines, def.boundary.as_deref(), def.max_edge);
        self.surfaces[idx].tin = tin;
        let mut msgs = rep.warnings;
        if rep.duplicates > 0 {
            msgs.push(format!("Se ignoraron {} puntos duplicados", rep.duplicates));
        }
        // dependientes: perfiles de superficie, redes y corredores
        self.refresh_surface_dependents(id);
        msgs
    }
    pub fn refresh_surface_dependents(&mut self, sid: u64) {
        let pids: Vec<u64> = self.profiles.iter().filter(|p| matches!(p.kind, ProfileKind::Surface { surface_id, .. } if surface_id == sid)).map(|p| p.id).collect();
        for pid in pids {
            self.resample_surface_profile(pid);
        }
    }

    // ---------------- alineamientos y perfiles ----------------
    pub fn alignment(&self, id: u64) -> Option<&Alignment> {
        self.alignments.iter().find(|a| a.id == id)
    }
    pub fn profile(&self, id: u64) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }
    pub fn create_alignment(&mut self, name: &str, pts: &[P2], radius: f64) -> u64 {
        let id = self.new_id();
        self.alignments.push(Alignment::new(id, name, pts, radius));
        id
    }
    pub fn create_surface_profile(&mut self, alignment_id: u64, surface_id: u64) -> Option<u64> {
        let sname = self.surface(surface_id)?.name.clone();
        let id = self.new_id();
        self.profiles.push(Profile { id, name: format!("Terreno - {}", sname), alignment_id, kind: ProfileKind::Surface { surface_id, samples: vec![] }, color: 3 });
        self.resample_surface_profile(id);
        Some(id)
    }
    pub fn resample_surface_profile(&mut self, pid: u64) {
        let Some(pi) = self.profiles.iter().position(|p| p.id == pid) else { return };
        let (aid, sid) = match &self.profiles[pi].kind {
            ProfileKind::Surface { surface_id, .. } => (self.profiles[pi].alignment_id, *surface_id),
            _ => return,
        };
        let (Some(al), Some(sf)) = (self.alignment(aid), self.surface(sid)) else { return };
        let len = al.length();
        let step = (len / 400.0).clamp(1.0, 10.0);
        let mut samples = Vec::new();
        let mut st = al.start_station;
        let end = al.end_station();
        let mut sts = Vec::new();
        while st < end {
            sts.push(st);
            st += step;
        }
        sts.push(end);
        for s in sts {
            if let Some((p, _)) = al.point_at(s, 0.0) {
                if let Some(z) = sf.tin.elevation_at(p) {
                    samples.push((s, z));
                }
            }
        }
        if let ProfileKind::Surface { samples: sm, .. } = &mut self.profiles[pi].kind {
            *sm = samples;
        }
    }
    pub fn create_layout_profile(&mut self, alignment_id: u64, name: &str, pvis: Vec<Pvi>) -> u64 {
        let id = self.new_id();
        self.profiles.push(Profile { id, name: name.into(), alignment_id, kind: ProfileKind::Layout { pvis }, color: 1 });
        id
    }
    /// Rasante automática que sigue un perfil de terreno.
    pub fn auto_layout_profile(&mut self, alignment_id: u64, ground_profile: u64, spacing: f64, curve: f64) -> Option<u64> {
        let g = self.profile(ground_profile)?.polyline(5.0);
        let pvis = auto_layout(&g, spacing, curve);
        if pvis.len() < 2 {
            return None;
        }
        Some(self.create_layout_profile(alignment_id, "Rasante de diseño", pvis))
    }
    pub fn create_profile_view(&mut self, alignment_id: u64, origin: P2) -> Option<u64> {
        let profile_ids: Vec<u64> = self.profiles.iter().filter(|p| p.alignment_id == alignment_id).map(|p| p.id).collect();
        let name = format!("Vista de perfil - {}", self.alignment(alignment_id)?.name);
        let id = self.new_id();
        let mut pv = ProfileView { id, name, alignment_id, origin, vexag: 10.0, datum: 0.0, top: 0.0, grid_h: 20.0, grid_v: 1.0, profile_ids, pipe_network_ids: vec![], pressure_network_ids: vec![] };
        self.fit_profile_view(&mut pv);
        self.profile_views.push(pv);
        Some(id)
    }
    pub fn fit_profile_view(&self, pv: &mut ProfileView) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for pid in &pv.profile_ids {
            if let Some(p) = self.profile(*pid) {
                for (_, z) in p.polyline(5.0) {
                    lo = lo.min(z);
                    hi = hi.max(z);
                }
            }
        }
        for nid in &pv.pipe_network_ids {
            if let Some(n) = self.pipe_networks.iter().find(|n| n.id == *nid) {
                for p in &n.pipes {
                    lo = lo.min(p.inv_start.min(p.inv_end));
                }
                for s in &n.structures {
                    hi = hi.max(s.rim);
                }
            }
        }
        if !lo.is_finite() {
            lo = 0.0;
            hi = 10.0;
        }
        let range = (hi - lo).max(1.0);
        pv.grid_v = nice_step(range / 8.0);
        pv.datum = ((lo - range * 0.1) / pv.grid_v).floor() * pv.grid_v;
        pv.top = ((hi + range * 0.1) / pv.grid_v).ceil() * pv.grid_v;
        if let Some(al) = self.alignment(pv.alignment_id) {
            pv.grid_h = nice_step(al.length() / 12.0).max(5.0);
        }
    }

    // ---------------- corredores y secciones ----------------
    pub fn create_corridor(&mut self, name: &str, alignment_id: u64, profile_id: u64, assembly_id: u64, target: Option<u64>, frequency: f64) -> Option<u64> {
        let al = self.alignment(alignment_id)?;
        let (s0, s1) = (al.start_station, al.end_station());
        let id = self.new_id();
        self.corridors.push(Corridor {
            id,
            name: name.into(),
            layer: "C-ROAD-CORR".into(),
            alignment_id,
            profile_id,
            assembly_id,
            target_surface_id: target,
            start: s0,
            end: s1,
            frequency,
            sections: vec![],
            warnings: vec![],
        });
        self.rebuild_corridor(id);
        Some(id)
    }
    pub fn rebuild_corridor(&mut self, id: u64) -> Vec<String> {
        let Some(ci) = self.corridors.iter().position(|c| c.id == id) else { return vec![] };
        let c = self.corridors[ci].clone();
        let (Some(al), Some(pr), Some(asm)) = (self.alignment(c.alignment_id).cloned(), self.profile(c.profile_id).cloned(), self.assemblies.iter().find(|a| a.id == c.assembly_id).cloned()) else {
            return vec!["Faltan el alineamiento, la rasante o el ensamblaje del corredor".into()];
        };
        let tin = c.target_surface_id.and_then(|s| self.surface(s)).map(|s| s.tin.clone());
        self.corridors[ci].rebuild(&al, &pr, &asm, tin.as_ref());
        self.corridors[ci].warnings.clone()
    }
    /// Crea (o actualiza) la superficie de rasante terminada del corredor.
    pub fn corridor_surface(&mut self, cid: u64) -> Option<u64> {
        let c = self.corridors.iter().find(|c| c.id == cid)?.clone();
        let al = self.alignment(c.alignment_id)?.clone();
        let tin = c.top_surface(&al);
        let name = format!("Rasante - {}", c.name);
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.name == name) {
            s.tin = tin;
            return Some(s.id);
        }
        let id = self.new_id();
        let mut s = Surface::new(id, &name);
        s.layer = "C-ROAD-CORR".into();
        s.style.minor_interval = 0.5;
        s.style.show_contours = false;
        s.style.show_triangles = false;
        s.style.show_border = false;
        s.tin = tin;
        self.surfaces.push(s);
        Some(id)
    }
    pub fn create_sample_group(&mut self, alignment_id: u64, ground: Option<u64>, corridor: Option<u64>, interval: f64, lw: f64, rw: f64) -> Option<u64> {
        let id = self.new_id();
        let name = format!("Secciones - {}", self.alignment(alignment_id)?.name);
        self.sample_groups.push(SampleLineGroup { id, name, alignment_id, ground_surface_id: ground, corridor_id: corridor, left_width: lw, right_width: rw, interval, fill_factor: 1.25, cut_factor: 1.0, sections: vec![] });
        self.rebuild_sample_group(id);
        Some(id)
    }
    pub fn rebuild_sample_group(&mut self, id: u64) {
        let Some(gi) = self.sample_groups.iter().position(|g| g.id == id) else { return };
        let g = self.sample_groups[gi].clone();
        let Some(al) = self.alignment(g.alignment_id).cloned() else { return };
        let tin = g.ground_surface_id.and_then(|s| self.surface(s)).map(|s| s.tin.clone());
        let cor = g.corridor_id.and_then(|c| self.corridors.iter().find(|x| x.id == c)).cloned();
        self.sample_groups[gi].rebuild(&al, tin.as_ref(), cor.as_ref());
    }
    pub fn create_section_views(&mut self, sample_group_id: u64, origin: P2) -> u64 {
        let id = self.new_id();
        let name = self.sample_groups.iter().find(|g| g.id == sample_group_id).map(|g| format!("Vistas de sección - {}", g.name)).unwrap_or_default();
        self.section_views.push(SectionViewGroup { id, name, sample_group_id, origin, rows: 5, gap: 8.0, vexag: 1.0 });
        id
    }

    /// Recalcula todo lo dinámico en orden (superficies → perfiles → corredores → secciones).
    pub fn rebuild_all(&mut self) -> Vec<String> {
        let mut msgs = vec![];
        let sids: Vec<u64> = self.surfaces.iter().filter(|s| !s.definition.point_group_ids.is_empty() || !s.definition.extra_points.is_empty()).map(|s| s.id).collect();
        for s in sids {
            msgs.extend(self.rebuild_surface(s));
        }
        let cids: Vec<u64> = self.corridors.iter().map(|c| c.id).collect();
        for c in cids {
            msgs.extend(self.rebuild_corridor(c));
        }
        let gids: Vec<u64> = self.sample_groups.iter().map(|g| g.id).collect();
        for g in gids {
            self.rebuild_sample_group(g);
        }
        msgs
    }

    // ---------------- redes ----------------
    pub fn refresh_network(&mut self, nid: u64) {
        let Some(ni) = self.pipe_networks.iter().position(|n| n.id == nid) else { return };
        if let Some(sid) = self.pipe_networks[ni].surface_id {
            if let Some(t) = self.surface(sid).map(|s| s.tin.clone()) {
                self.pipe_networks[ni].rims_from_surface(&t);
            }
        }
        self.pipe_networks[ni].auto_inverts();
    }
    pub fn refresh_pressure(&mut self, nid: u64) {
        let Some(ni) = self.pressure_networks.iter().position(|n| n.id == nid) else { return };
        if let Some(sid) = self.pressure_networks[ni].surface_id {
            if let Some(t) = self.surface(sid).map(|s| s.tin.clone()) {
                self.pressure_networks[ni].grounds_from_surface(&t);
            }
        }
    }

    // ---------------- borrar con dependencias ----------------
    pub fn dependents_of(&self, r: ObjRef) -> Vec<String> {
        let mut v = vec![];
        match r {
            ObjRef::Surface(id) => {
                for p in &self.profiles {
                    if matches!(p.kind, ProfileKind::Surface { surface_id, .. } if surface_id == id) {
                        v.push(format!("perfil «{}»", p.name));
                    }
                }
                for c in &self.corridors {
                    if c.target_surface_id == Some(id) {
                        v.push(format!("corredor «{}»", c.name));
                    }
                }
            }
            ObjRef::Alignment(id) => {
                for p in &self.profiles {
                    if p.alignment_id == id {
                        v.push(format!("perfil «{}»", p.name));
                    }
                }
                for c in &self.corridors {
                    if c.alignment_id == id {
                        v.push(format!("corredor «{}»", c.name));
                    }
                }
            }
            _ => {}
        }
        v
    }

    pub fn delete(&mut self, r: ObjRef) -> Result<(), String> {
        let deps = self.dependents_of(r);
        if !deps.is_empty() {
            return Err(format!("No se puede borrar: lo usan {}", deps.join(", ")));
        }
        match r {
            ObjRef::Entity(id) => self.entities.retain(|e| e.id != id),
            ObjRef::Point(n) => self.points.retain(|p| p.number != n),
            ObjRef::Surface(id) => self.surfaces.retain(|s| s.id != id),
            ObjRef::Alignment(id) => {
                self.alignments.retain(|a| a.id != id);
                self.profile_views.retain(|v| v.alignment_id != id);
                self.sample_groups.retain(|g| g.alignment_id != id);
            }
            ObjRef::ProfileView(id) => self.profile_views.retain(|v| v.id != id),
            ObjRef::Corridor(id) => self.corridors.retain(|c| c.id != id),
            ObjRef::SectionView(id) => self.section_views.retain(|v| v.id != id),
            ObjRef::Structure(n, s) => {
                if let Some(net) = self.pipe_networks.iter_mut().find(|x| x.id == n) {
                    net.structures.retain(|x| x.id != s);
                    net.pipes.retain(|p| p.from != s && p.to != s);
                }
            }
            ObjRef::Pipe(n, p) => {
                if let Some(net) = self.pipe_networks.iter_mut().find(|x| x.id == n) {
                    net.pipes.retain(|x| x.id != p);
                }
            }
            ObjRef::PNode(n, s) => {
                if let Some(net) = self.pressure_networks.iter_mut().find(|x| x.id == n) {
                    net.nodes.retain(|x| x.id != s);
                    net.pipes.retain(|p| p.from != s && p.to != s);
                }
            }
            ObjRef::PPipe(n, p) => {
                if let Some(net) = self.pressure_networks.iter_mut().find(|x| x.id == n) {
                    net.pipes.retain(|x| x.id != p);
                }
            }
        }
        Ok(())
    }

    // ---------------- render ----------------
    pub fn render(&self) -> Vec<Prim> {
        let mut out = Vec::new();
        for s in &self.surfaces {
            if self.layer_visible(&s.layer) {
                out.extend(self.render_surface(s));
            }
        }
        if self.layer_visible("C-TOPO-PUNTOS") {
            out.extend(self.render_points());
        }
        for c in &self.corridors {
            if self.layer_visible(&c.layer) {
                out.extend(self.render_corridor(c));
            }
        }
        for a in &self.alignments {
            if self.layer_visible(&a.layer) {
                out.extend(self.render_alignment(a));
            }
        }
        for n in &self.pipe_networks {
            if self.layer_visible(&n.layer) {
                out.extend(self.render_network(n));
            }
        }
        for n in &self.pressure_networks {
            if self.layer_visible(&n.layer) {
                out.extend(self.render_pressure(n));
            }
        }
        if self.layer_visible("C-ROAD-PERF") {
            for v in &self.profile_views {
                out.extend(self.render_profile_view(v));
            }
        }
        if self.layer_visible("C-ROAD-SECC") {
            for v in &self.section_views {
                out.extend(self.render_section_views(v));
            }
        }
        for e in &self.entities {
            if let Some(l) = self.layer(&e.layer) {
                if !l.visible() {
                    continue;
                }
            }
            out.extend(entity_prims(e, self.layer_color(&e.layer)));
        }
        out
    }

    pub fn extents(&self) -> BBox {
        let mut b = BBox::empty();
        for p in self.render() {
            b.merge(&p.bbox());
        }
        b
    }

    fn render_points(&self) -> Vec<Prim> {
        let th = self.settings.th() * 0.8;
        let col = aci_rgb(self.layer_color("C-TOPO-PUNTOS"));
        let mut out = Vec::with_capacity(self.points.len() * 2);
        for p in &self.points {
            let o = Some(ObjRef::Point(p.number));
            out.push(Prim { kind: PrimKind::Marker { p: p.xy() }, color: col, width: 1.0, layer: "C-TOPO-PUNTOS".into(), owner: o, z: Some(p.elevation) });
            if self.settings.label_points {
                let base = p.xy().add(P2::new(th * 0.6, th * 0.3));
                out.push(Prim::text(base, th, 0.0, p.number.to_string(), col, Align::Left, "C-TOPO-PUNTOS", o));
                let mut dy = 0.0;
                if self.settings.point_label_elev {
                    dy -= th * 1.3;
                    out.push(Prim::text(base.add(P2::new(0.0, dy)), th, 0.0, format!("{:.2}", p.elevation), col, Align::Left, "C-TOPO-PUNTOS", o));
                }
                if self.settings.point_label_desc && !p.desc.is_empty() {
                    dy -= th * 1.3;
                    out.push(Prim::text(base.add(P2::new(0.0, dy)), th, 0.0, p.desc.clone(), col, Align::Left, "C-TOPO-PUNTOS", o));
                }
            }
        }
        out
    }

    fn render_surface(&self, s: &Surface) -> Vec<Prim> {
        let o = Some(ObjRef::Surface(s.id));
        let mut out = Vec::new();
        let tin = &s.tin;
        if tin.is_empty() {
            return out;
        }
        match s.style.analysis {
            AnalysisMode::Elevations => {
                let st = tin.stats();
                let r = (st.max_z - st.min_z).max(1e-9);
                for i in 0..tin.triangles.len() {
                    let t = tin.tri(i);
                    let z = (t[0].z + t[1].z + t[2].z) / 3.0;
                    out.push(Prim { kind: PrimKind::Tri { pts: [t[0].xy(), t[1].xy(), t[2].xy()] }, color: ramp((z - st.min_z) / r), width: 1.0, layer: s.layer.clone(), owner: o, z: None });
                }
            }
            AnalysisMode::Slopes => {
                for i in 0..tin.triangles.len() {
                    let t = tin.tri(i);
                    let sl = tri_slope(t).0;
                    // rangos: 0-5, 5-10, 10-20, 20-35, 35-50, >50 %
                    let k = match sl * 100.0 {
                        x if x < 5.0 => 0.0,
                        x if x < 10.0 => 0.2,
                        x if x < 20.0 => 0.4,
                        x if x < 35.0 => 0.6,
                        x if x < 50.0 => 0.8,
                        _ => 1.0,
                    };
                    out.push(Prim { kind: PrimKind::Tri { pts: [t[0].xy(), t[1].xy(), t[2].xy()] }, color: ramp(k), width: 1.0, layer: s.layer.clone(), owner: o, z: None });
                }
            }
            AnalysisMode::None => {}
        }
        if s.style.show_triangles {
            let col = [90, 100, 115];
            let mut seen = std::collections::HashSet::new();
            for t in &tin.triangles {
                for e in 0..3 {
                    let (a, b) = (t[e], t[(e + 1) % 3]);
                    if seen.insert(if a < b { (a, b) } else { (b, a) }) {
                        out.push(Prim::line(tin.vertices[a as usize].xy(), tin.vertices[b as usize].xy(), col, &s.layer, o));
                    }
                }
            }
        }
        if s.style.show_border {
            for (a, b) in tin.border_edges() {
                out.push(Prim::line(a, b, aci_rgb(self.layer_color(&s.layer)), &s.layer, o).width(1.5));
            }
        }
        if s.style.show_points {
            for v in &tin.vertices {
                out.push(Prim { kind: PrimKind::Marker { p: v.xy() }, color: [200, 200, 200], width: 1.0, layer: s.layer.clone(), owner: o, z: Some(v.z) });
            }
        }
        if s.style.show_contours {
            let th = self.settings.th() * 0.8;
            let major_col = aci_rgb(self.layer_color("C-TOPO-MAYOR"));
            let minor_col = aci_rgb(self.layer_color("C-TOPO-MENOR"));
            for c in tin.contours(s.style.minor_interval, s.style.major_every) {
                let (layer, col, w) = if c.major { ("C-TOPO-MAYOR", major_col, 1.6) } else { ("C-TOPO-MENOR", minor_col, 0.8) };
                if !self.layer_visible(layer) {
                    continue;
                }
                if s.style.label_contours && c.major {
                    let len = crate::geom::polyline_length(&c.pts);
                    let spacing = th * 60.0;
                    let n = (len / spacing).floor() as usize;
                    let mut acc = 0.0;
                    let mut next = spacing / 2.0;
                    let mut k = 0;
                    for wnd in c.pts.windows(2) {
                        let l = wnd[0].dist(wnd[1]);
                        while next <= acc + l && k <= n {
                            let t = (next - acc) / l.max(1e-12);
                            let p = wnd[0].lerp(wnd[1], t);
                            let mut ang = (wnd[1].y - wnd[0].y).atan2(wnd[1].x - wnd[0].x);
                            if ang.abs() > std::f64::consts::FRAC_PI_2 {
                                ang += std::f64::consts::PI;
                            }
                            let off = P2::new(-ang.sin(), ang.cos()).scale(-th / 2.0);
                            out.push(Prim::text(p.add(off), th, ang, format!("{:.0}", c.elevation), col, Align::Center, layer, o));
                            next += spacing;
                            k += 1;
                        }
                        acc += l;
                    }
                }
                out.push(Prim { kind: PrimKind::Poly { pts: c.pts, closed: false }, color: col, width: w, layer: layer.into(), owner: o, z: Some(c.elevation) });
            }
        }
        out
    }

    fn render_alignment(&self, a: &Alignment) -> Vec<Prim> {
        let o = Some(ObjRef::Alignment(a.id));
        let col = aci_rgb(self.layer_color(&a.layer));
        let th = self.settings.th();
        let mut out = vec![Prim::poly(a.polyline(1.0), col, &a.layer, o).width(2.0)];
        let end = a.end_station();
        let mut st = (a.start_station / a.label_minor).ceil() * a.label_minor;
        while st <= end + 1e-6 {
            if let Some((p, az)) = a.point_at(st, 0.0) {
                let right = P2::new(az.cos(), -az.sin());
                let major = ((st / a.label_major).round() * a.label_major - st).abs() < 1e-6;
                let tick = if major { th * 1.2 } else { th * 0.6 };
                out.push(Prim::line(p.sub(right.scale(tick)), p.add(right.scale(tick)), col, &a.layer, o));
                if major {
                    let ang = std::f64::consts::FRAC_PI_2 - az - std::f64::consts::FRAC_PI_2; // texto perpendicular al eje
                    let base = p.add(right.scale(tick * 1.3));
                    out.push(Prim::text(base, th, ang, station_text(st), col, Align::Left, &a.layer, o));
                }
            }
            st += a.label_minor;
        }
        for r in a.curve_table() {
            for (s, lbl) in [(r.sta_pc, "PC"), (r.sta_pt, "PT")] {
                if let Some((p, az)) = a.point_at(s, 0.0) {
                    let left = P2::new(-az.cos(), az.sin());
                    out.push(Prim::line(p, p.add(left.scale(th * 1.5)), col, &a.layer, o));
                    out.push(Prim::text(p.add(left.scale(th * 2.0)), th * 0.8, 0.0, format!("{} {}", lbl, station_text(s)), col, Align::Center, &a.layer, o));
                }
            }
            out.push(Prim { kind: PrimKind::Circle { c: r.pi, r: th * 0.4 }, color: col, width: 1.0, layer: a.layer.clone(), owner: o, z: None });
            out.push(Prim::text(r.pi.add(P2::new(th, th)), th * 0.8, 0.0, format!("PI{} R={:.0} Δ={:.1}°", r.pi_index, r.radius, r.delta_deg), col, Align::Left, &a.layer, o));
        }
        if let Some((p, _)) = a.point_at(a.start_station, 0.0) {
            out.push(Prim::text(p.add(P2::new(th, -th * 2.0)), th * 1.2, 0.0, a.name.clone(), col, Align::Left, &a.layer, o));
        }
        out
    }

    fn render_corridor(&self, c: &Corridor) -> Vec<Prim> {
        let o = Some(ObjRef::Corridor(c.id));
        let Some(al) = self.alignment(c.alignment_id) else { return vec![] };
        let col = aci_rgb(self.layer_color(&c.layer));
        let mut out = Vec::new();
        for (code, pts) in c.feature_lines(al) {
            let w = if code.starts_with("BC") || code.starts_with("CB") { 1.2 } else { 0.8 };
            let color = if code.starts_with('D') { [170, 130, 90] } else { col };
            out.push(Prim::poly(pts.iter().map(|p| p.xy()).collect(), color, &c.layer, o).width(w));
        }
        for s in &c.sections {
            let p3 = c.section_3d(al, s);
            if p3.len() >= 2 {
                out.push(Prim::line(p3[0].0.xy(), p3[p3.len() - 1].0.xy(), [110, 110, 110], &c.layer, o).width(0.5));
            }
        }
        out
    }

    fn render_network(&self, n: &crate::pipes::PipeNetwork) -> Vec<Prim> {
        let col = aci_rgb(self.layer_color(&n.layer));
        let th = self.settings.th() * 0.8;
        let mut out = Vec::new();
        let res = n.analyze();
        for (p, r) in n.pipes.iter().zip(res.iter()) {
            let (Some(a), Some(b)) = (n.structure(p.from), n.structure(p.to)) else { continue };
            let o = Some(ObjRef::Pipe(n.id, p.id));
            let bad = !r.issues.is_empty();
            let c = if bad { [229, 83, 75] } else { col };
            out.push(Prim::line(a.p, b.p, c, &n.layer, o).width(2.5));
            // flecha de flujo
            let mid = a.p.lerp(b.p, 0.5);
            let d = b.p.sub(a.p).norm();
            let ah = th * 0.9;
            out.push(Prim::poly(vec![mid.sub(d.scale(ah)).add(d.perp().scale(ah * 0.5)), mid, mid.sub(d.scale(ah)).sub(d.perp().scale(ah * 0.5))], c, &n.layer, o));
            let mut ang = d.y.atan2(d.x);
            if ang.abs() > std::f64::consts::FRAC_PI_2 {
                ang += std::f64::consts::PI;
            }
            let up = P2::new(-ang.sin(), ang.cos());
            out.push(Prim::text(mid.add(up.scale(th * 0.6)), th, ang, format!("{} Ø{:.0} L={:.1} S={:.2}%", p.name, p.diameter * 1000.0, r.length, r.slope * 100.0), c, Align::Center, &n.layer, o));
        }
        for s in &n.structures {
            let o = Some(ObjRef::Structure(n.id, s.id));
            let r = (s.diameter / 2.0).max(th * 0.5);
            out.push(Prim { kind: PrimKind::Circle { c: s.p, r }, color: col, width: 1.5, layer: n.layer.clone(), owner: o, z: Some(s.rim) });
            if s.kind == crate::pipes::StructureKind::Inlet {
                out.push(Prim { kind: PrimKind::Poly { pts: vec![s.p.add(P2::new(-r, -r)), s.p.add(P2::new(r, -r)), s.p.add(P2::new(r, r)), s.p.add(P2::new(-r, r))], closed: true }, color: col, width: 1.0, layer: n.layer.clone(), owner: o, z: None });
            }
            let inv = n.structure_invert(s.id).unwrap_or(s.rim);
            out.push(Prim::text(s.p.add(P2::new(r * 1.3, r * 0.3)), th, 0.0, s.name.clone(), col, Align::Left, &n.layer, o));
            out.push(Prim::text(s.p.add(P2::new(r * 1.3, -th * 1.1)), th * 0.8, 0.0, format!("T {:.2} / F {:.2}", s.rim, inv), col, Align::Left, &n.layer, o));
        }
        out
    }

    fn render_pressure(&self, n: &crate::pipes::PressureNetwork) -> Vec<Prim> {
        let col = aci_rgb(self.layer_color(&n.layer));
        let th = self.settings.th() * 0.8;
        let mut out = Vec::new();
        for p in &n.pipes {
            let (Some(a), Some(b)) = (n.node(p.from), n.node(p.to)) else { continue };
            let o = Some(ObjRef::PPipe(n.id, p.id));
            out.push(Prim::line(a.p, b.p, col, &n.layer, o).width(2.0));
            let mid = a.p.lerp(b.p, 0.5);
            let d = b.p.sub(a.p).norm();
            let mut ang = d.y.atan2(d.x);
            if ang.abs() > std::f64::consts::FRAC_PI_2 {
                ang += std::f64::consts::PI;
            }
            out.push(Prim::text(mid.add(P2::new(-ang.sin(), ang.cos()).scale(th * 0.6)), th, ang, format!("{} Ø{:.0} {}", p.name, p.diameter * 1000.0, p.material), col, Align::Center, &n.layer, o));
        }
        for nd in &n.nodes {
            let o = Some(ObjRef::PNode(n.id, nd.id));
            let r = th * 0.6;
            let shape = match nd.kind {
                crate::pipes::FittingKind::Source => PrimKind::Poly { pts: vec![nd.p.add(P2::new(-r * 2.0, -r * 2.0)), nd.p.add(P2::new(r * 2.0, -r * 2.0)), nd.p.add(P2::new(r * 2.0, r * 2.0)), nd.p.add(P2::new(-r * 2.0, r * 2.0))], closed: true },
                crate::pipes::FittingKind::Valve => PrimKind::Poly { pts: vec![nd.p.add(P2::new(-r, -r)), nd.p.add(P2::new(r, r)), nd.p.add(P2::new(r, -r)), nd.p.add(P2::new(-r, r))], closed: true },
                crate::pipes::FittingKind::Hydrant => PrimKind::Poly { pts: vec![nd.p.add(P2::new(0.0, r * 1.5)), nd.p.add(P2::new(r * 1.3, -r)), nd.p.add(P2::new(-r * 1.3, -r))], closed: true },
                _ => PrimKind::Circle { c: nd.p, r: r * 0.6 },
            };
            out.push(Prim { kind: shape, color: col, width: 1.5, layer: n.layer.clone(), owner: o, z: Some(nd.ground) });
            out.push(Prim::text(nd.p.add(P2::new(r * 2.0, r)), th * 0.8, 0.0, format!("{} ({})", nd.name, nd.kind.label()), col, Align::Left, &n.layer, o));
        }
        out
    }

    pub fn render_profile_view(&self, v: &ProfileView) -> Vec<Prim> {
        let o = Some(ObjRef::ProfileView(v.id));
        let layer = "C-ROAD-PERF";
        let Some(al) = self.alignment(v.alignment_id) else { return vec![] };
        let (s0, s1) = (al.start_station, al.end_station());
        let th = self.settings.th();
        let grid = [70, 78, 90];
        let frame = aci_rgb(self.layer_color(layer));
        let tx = |s: f64| v.origin.x + (s - s0);
        let ty = |z: f64| v.origin.y + (z - v.datum) * v.vexag;
        let mut out = Vec::new();
        let (x0, x1, y0, y1) = (tx(s0), tx(s1), ty(v.datum), ty(v.top));
        // cuadrícula
        let gh = v.grid_h.max(1.0);
        let mut s = (s0 / gh).ceil() * gh;
        while s <= s1 + 1e-6 {
            out.push(Prim::line(P2::new(tx(s), y0), P2::new(tx(s), y1), grid, layer, o).width(0.5));
            out.push(Prim::text(P2::new(tx(s), y0 - th * 1.6), th * 0.8, 0.0, station_text(s), frame, Align::Center, layer, o));
            s += gh;
        }
        let gv = v.grid_v.max(0.01);
        let mut z = v.datum;
        while z <= v.top + 1e-6 {
            out.push(Prim::line(P2::new(x0, ty(z)), P2::new(x1, ty(z)), grid, layer, o).width(0.5));
            out.push(Prim::text(P2::new(x0 - th * 0.6, ty(z) - th * 0.4), th * 0.8, 0.0, format!("{:.2}", z), frame, Align::Right, layer, o));
            out.push(Prim::text(P2::new(x1 + th * 0.6, ty(z) - th * 0.4), th * 0.8, 0.0, format!("{:.2}", z), frame, Align::Left, layer, o));
            z += gv;
        }
        out.push(Prim { kind: PrimKind::Poly { pts: vec![P2::new(x0, y0), P2::new(x1, y0), P2::new(x1, y1), P2::new(x0, y1)], closed: true }, color: frame, width: 1.5, layer: layer.into(), owner: o, z: None });
        out.push(Prim::text(P2::new((x0 + x1) / 2.0, y1 + th * 1.5), th * 1.4, 0.0, format!("{} (Exag. vertical {:.0}x)", v.name, v.vexag), frame, Align::Center, layer, o));
        // perfiles
        for pid in &v.profile_ids {
            let Some(p) = self.profile(*pid) else { continue };
            let col = aci_rgb(p.color);
            let pts: Vec<P2> = p.polyline(2.0).iter().map(|(s, z)| P2::new(tx(*s), ty(*z))).collect();
            out.push(Prim::poly(pts, col, layer, o).width(if matches!(p.kind, ProfileKind::Layout { .. }) { 2.0 } else { 1.4 }));
            if let ProfileKind::Layout { .. } = &p.kind {
                for r in p.pvi_table() {
                    let q = P2::new(tx(r.station), ty(r.elevation));
                    out.push(Prim { kind: PrimKind::Circle { c: q, r: th * 0.35 }, color: col, width: 1.0, layer: layer.into(), owner: o, z: None });
                    let mut lbl = format!("PVI {} {:.2}", station_text(r.station), r.elevation);
                    if r.curve_length > 0.0 {
                        lbl += &format!(" L={:.0} K={:.1}", r.curve_length, r.k);
                    }
                    out.push(Prim::text(q.add(P2::new(0.0, th * 1.2)), th * 0.7, std::f64::consts::FRAC_PI_2, lbl, col, Align::Left, layer, o));
                    if r.grade_out.is_finite() {
                        out.push(Prim::text(q.add(P2::new(th * 2.0, -th * 1.2)), th * 0.7, 0.0, format!("{:+.2} %", r.grade_out), col, Align::Left, layer, o));
                    }
                }
            }
        }
        // redes por gravedad proyectadas al eje
        for nid in &v.pipe_network_ids {
            let Some(n) = self.pipe_networks.iter().find(|n| n.id == *nid) else { continue };
            let col = aci_rgb(self.layer_color(&n.layer));
            let sta = |p: P2| al.station_offset(p).map(|x| x.0);
            for pp in &n.pipes {
                let (Some(a), Some(b)) = (n.structure(pp.from), n.structure(pp.to)) else { continue };
                let (Some(sa), Some(sb)) = (sta(a.p), sta(b.p)) else { continue };
                let d = pp.diameter;
                out.push(Prim::line(P2::new(tx(sa), ty(pp.inv_start)), P2::new(tx(sb), ty(pp.inv_end)), col, layer, o).width(1.2));
                out.push(Prim::line(P2::new(tx(sa), ty(pp.inv_start + d)), P2::new(tx(sb), ty(pp.inv_end + d)), col, layer, o).width(1.2));
            }
            for st in &n.structures {
                let Some(s) = sta(st.p) else { continue };
                let inv = n.structure_invert(st.id).unwrap_or(st.rim - 1.5);
                let w = st.diameter / 2.0;
                out.push(Prim { kind: PrimKind::Poly { pts: vec![P2::new(tx(s - w), ty(inv)), P2::new(tx(s + w), ty(inv)), P2::new(tx(s + w), ty(st.rim)), P2::new(tx(s - w), ty(st.rim))], closed: true }, color: col, width: 1.2, layer: layer.into(), owner: o, z: None });
                out.push(Prim::text(P2::new(tx(s), ty(st.rim) + th), th * 0.7, std::f64::consts::FRAC_PI_2, format!("{} T{:.2} F{:.2}", st.name, st.rim, inv), col, Align::Left, layer, o));
            }
        }
        for nid in &v.pressure_network_ids {
            let Some(n) = self.pressure_networks.iter().find(|n| n.id == *nid) else { continue };
            let col = aci_rgb(self.layer_color(&n.layer));
            for pp in &n.pipes {
                let (Some(a), Some(b)) = (n.node(pp.from), n.node(pp.to)) else { continue };
                let (Some((sa, _)), Some((sb, _))) = (al.station_offset(a.p), al.station_offset(b.p)) else { continue };
                out.push(Prim::line(P2::new(tx(sa), ty(n.centerline_z(a, pp.diameter))), P2::new(tx(sb), ty(n.centerline_z(b, pp.diameter))), col, layer, o).width(1.6));
            }
        }
        out
    }

    pub fn render_section_views(&self, v: &SectionViewGroup) -> Vec<Prim> {
        let o = Some(ObjRef::SectionView(v.id));
        let layer = "C-ROAD-SECC";
        let Some(g) = self.sample_groups.iter().find(|g| g.id == v.sample_group_id) else { return vec![] };
        let th = self.settings.th() * 0.8;
        let frame = aci_rgb(self.layer_color(layer));
        let w = g.left_width + g.right_width;
        // altura de cada vista según el rango de cotas
        let mut out = Vec::new();
        let mut col_x = v.origin.x;
        let mut row = 0usize;
        let mut y = v.origin.y;
        let mut col_max_h: f64 = 0.0;
        for s in &g.sections {
            let zs: Vec<f64> = s.ground.iter().chain(s.design.iter()).map(|p| p.1).collect();
            if zs.is_empty() {
                continue;
            }
            let lo = zs.iter().cloned().fold(f64::INFINITY, f64::min);
            let hi = zs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let step = nice_step(((hi - lo).max(2.0)) / 4.0);
            let datum = (lo / step).floor() * step - step;
            let top = (hi / step).ceil() * step + step;
            let h = (top - datum) * v.vexag;
            col_max_h = col_max_h.max(h);
            let ox = col_x + g.left_width;
            let tx = |off: f64| ox + off;
            let ty = |z: f64| y + (z - datum) * v.vexag;
            // marco y cuadrícula
            let mut zz = datum;
            while zz <= top + 1e-6 {
                out.push(Prim::line(P2::new(tx(-g.left_width), ty(zz)), P2::new(tx(g.right_width), ty(zz)), [70, 78, 90], layer, o).width(0.4));
                out.push(Prim::text(P2::new(tx(-g.left_width) - th * 0.4, ty(zz) - th * 0.4), th * 0.7, 0.0, format!("{:.1}", zz), frame, Align::Right, layer, o));
                zz += step;
            }
            let gx = nice_step(w / 8.0);
            let mut xx = -(g.left_width / gx).floor() * gx;
            while xx <= g.right_width + 1e-6 {
                out.push(Prim::line(P2::new(tx(xx), ty(datum)), P2::new(tx(xx), ty(top)), [70, 78, 90], layer, o).width(0.4));
                out.push(Prim::text(P2::new(tx(xx), ty(datum) - th * 1.3), th * 0.6, 0.0, format!("{:.0}", xx), frame, Align::Center, layer, o));
                xx += gx;
            }
            out.push(Prim { kind: PrimKind::Poly { pts: vec![P2::new(tx(-g.left_width), ty(datum)), P2::new(tx(g.right_width), ty(datum)), P2::new(tx(g.right_width), ty(top)), P2::new(tx(-g.left_width), ty(top))], closed: true }, color: frame, width: 1.0, layer: layer.into(), owner: o, z: None });
            out.push(Prim::line(P2::new(tx(0.0), ty(datum)), P2::new(tx(0.0), ty(top)), [150, 150, 150], layer, o).width(0.6));
            out.push(Prim::poly(s.ground.iter().map(|(a, b)| P2::new(tx(*a), ty(*b))).collect(), [90, 200, 90], layer, o).width(1.4));
            if s.design.len() >= 2 {
                out.push(Prim::poly(s.design.iter().map(|(a, b)| P2::new(tx(*a), ty(*b))).collect(), [230, 80, 70], layer, o).width(1.8));
            }
            out.push(Prim::text(P2::new(tx(0.0), ty(top) + th * 0.6), th, 0.0, station_text(s.station), frame, Align::Center, layer, o));
            out.push(Prim::text(P2::new(tx(0.0), ty(datum) - th * 2.8), th * 0.7, 0.0, format!("Corte {:.2} m²   Relleno {:.2} m²", s.cut_area, s.fill_area), frame, Align::Center, layer, o));
            // siguiente posición (columnas de abajo hacia arriba)
            row += 1;
            y += h + v.gap + th * 5.0;
            if row >= v.rows.max(1) {
                row = 0;
                y = v.origin.y;
                col_x += w + v.gap + th * 6.0;
                col_max_h = 0.0;
            }
        }
        let _ = col_max_h;
        out
    }

    // ---------------- planos ----------------
    pub fn create_layout(&mut self, name: &str, paper: usize, scale: f64, center: P2) -> u64 {
        let id = self.new_id();
        let (pn, w, h) = PAPERS[paper.min(PAPERS.len() - 1)];
        let mut title = TitleBlock::default();
        title.project = self.name.clone();
        title.sheet_title = name.into();
        self.layouts.push(Layout { id, name: name.into(), paper: pn.into(), paper_w: w, paper_h: h, scale, center, title, viewports: vec![], paper_space: None });
        id
    }

    fn plot_viewport(&self, pg: &mut Page, prims: &[Prim], vp: (f64, f64, f64, f64), scale: f64, center: P2) {
        let (vx, vy, vw, vh) = vp;
        let k = 1000.0 / scale;
        let (mw, mh) = (vw / k, vh / k);
        let win = BBox { min: P2::new(center.x - mw / 2.0, center.y - mh / 2.0), max: P2::new(center.x + mw / 2.0, center.y + mh / 2.0) };
        let map = |p: P2| (vx + (p.x - win.min.x) * k, vy + (p.y - win.min.y) * k);
        plot_mapped(pg, prims, Some(vp), &win, &map, k, 0.0, &self.label_scales());
    }

    /// Capas de etiquetas de Civil 3D → escala con la que se exportaron.
    pub fn label_scales(&self) -> std::collections::HashMap<String, f64> {
        self.layers.iter().filter_map(|l| l.label_scale.map(|s| (l.name.clone(), s))).collect()
    }

    /// Primitivas (en mm de papel) de las entidades del espacio papel importado.
    pub fn paper_prims(&self, l: &Layout) -> Vec<Prim> {
        let Some(ps) = &l.paper_space else { return vec![] };
        let mut out = Vec::new();
        for e in &ps.entities {
            let lc = match self.layer(&e.layer) {
                Some(ly) if !ly.visible() => continue,
                Some(ly) => ly.color,
                None => 7,
            };
            out.extend(crate::cad::entity_prims(e, lc));
        }
        out
    }

    fn plot_imported(&self, l: &Layout, prims: &[Prim]) -> Page {
        let mut pg = Page::new(l.paper_w, l.paper_h);
        let ps = l.paper_space.as_ref().unwrap();
        let labels = self.label_scales();
        for v in &ps.viewports {
            let rect = (v.center.x - v.w / 2.0, v.center.y - v.h / 2.0, v.w, v.h);
            let win = v.model_window();
            let map = |p: P2| {
                let q = v.to_paper(p);
                (q.x, q.y)
            };
            plot_mapped(&mut pg, prims, Some(rect), &win, &map, v.k(), v.twist, &labels);
        }
        let paper = self.paper_prims(l);
        let all = BBox { min: P2::new(-1e9, -1e9), max: P2::new(1e9, 1e9) };
        plot_mapped(&mut pg, &paper, None, &all, &|p: P2| (p.x, p.y), 1.0, 0.0, &Default::default());
        pg
    }

    pub fn plot_layout(&self, l: &Layout, prims: &[Prim]) -> Page {
        if l.paper_space.is_some() {
            return self.plot_imported(l, prims);
        }
        let mut pg = Page::new(l.paper_w, l.paper_h);
        let black = [0, 0, 0];
        let (vx, vy, vw, vh) = l.viewport_mm();
        self.plot_viewport(&mut pg, prims, (vx, vy, vw, vh), l.scale, l.center);
        for v in &l.viewports {
            pg.fill([255, 255, 255]);
            pg.fill_rect(v.x, v.y, v.w, v.h);
            self.plot_viewport(&mut pg, prims, (v.x, v.y, v.w, v.h), v.scale, v.center);
            pg.stroke(black, 0.35);
            pg.rect(v.x, v.y, v.w, v.h);
            if !v.title.is_empty() {
                pg.text(v.x + v.w / 2.0, v.y - 5.0, 3.0, 0.0, &format!("{}  ESC. 1:{:.0}", v.title, v.scale), 1, black);
            }
        }
        // marco y cajetín
        pg.stroke(black, 0.5);
        pg.rect(vx, vy, vw, vh);
        pg.rect(10.0, 10.0, l.paper_w - 20.0, l.paper_h - 20.0);
        let sx = vx + vw;
        let sw = l.paper_w - 10.0 - sx;
        let t = &l.title;
        let rows: [(&str, &str); 9] = [
            ("EMPRESA", &t.company),
            ("PROYECTO", &t.project),
            ("CONTENIDO", &t.sheet_title),
            ("LOCALIZACIÓN", &t.location),
            ("DIBUJÓ", &t.drawn),
            ("REVISÓ", &t.checked),
            ("FECHA", &t.date),
            ("ESCALA", &format!("1:{:.0}", l.scale)),
            ("PLANO", &t.sheet_number),
        ];
        let rh = 14.0;
        let mut y = 10.0;
        for (lbl, val) in rows.iter().rev() {
            pg.stroke(black, 0.3);
            pg.rect(sx, y, sw, rh);
            pg.text(sx + 2.0, y + rh - 4.0, 1.8, 0.0, lbl, 0, [90, 90, 90]);
            let max_chars = ((sw - 4.0) / 2.0) as usize;
            let v: String = val.chars().take(max_chars.max(8)).collect();
            pg.text(sx + 2.0, y + 3.0, 2.8, 0.0, &v, 0, black);
            y += rh;
        }
        // notas y sistema de coordenadas
        pg.text(sx + 2.0, y + 6.0, 2.0, 0.0, &self.settings.coordinate_system, 0, black);
        if !t.notes.is_empty() {
            for (i, line) in t.notes.lines().take(20).enumerate() {
                pg.text(sx + 2.0, l.paper_h - 25.0 - i as f64 * 4.0, 2.0, 0.0, line, 0, black);
            }
        }
        // flecha del norte
        let (nx, ny) = (sx + sw / 2.0, l.paper_h - 25.0 - if t.notes.is_empty() { 0.0 } else { 90.0 });
        pg.fill(black);
        pg.fill_poly(&[(nx, ny + 10.0), (nx - 4.0, ny - 4.0), (nx, ny)]);
        pg.stroke(black, 0.3);
        pg.polyline(&[(nx, ny + 10.0), (nx + 4.0, ny - 4.0), (nx, ny)], false);
        pg.text(nx, ny + 12.0, 3.5, 0.0, "N", 1, black);
        // barra de escala (en metros redondos)
        let k = 1000.0 / l.scale;
        let target_m = nice_step(vw * 0.25 / k);
        let bar = target_m * k;
        let (bx, by) = (vx + 5.0, vy + 5.0);
        for i in 0..4 {
            let x = bx + bar / 4.0 * i as f64;
            if i % 2 == 0 {
                pg.fill(black);
                pg.fill_rect(x, by, bar / 4.0, 1.5);
            } else {
                pg.stroke(black, 0.2);
                pg.rect(x, by, bar / 4.0, 1.5);
            }
        }
        pg.text(bx, by + 3.0, 2.0, 0.0, "0", 1, black);
        pg.text(bx + bar, by + 3.0, 2.0, 0.0, &format!("{} m", target_m), 1, black);
        pg
    }

    pub fn export_pdf(&self, layout_ids: &[u64]) -> Vec<u8> {
        let prims = self.render();
        let pages: Vec<Page> = layout_ids.iter().filter_map(|id| self.layouts.iter().find(|l| l.id == *id)).map(|l| self.plot_layout(l, &prims)).collect();
        write_pdf(&pages, &self.name)
    }

    pub fn export_dxf(&self, include_tin_faces: bool) -> Vec<u8> {
        let civil: Vec<Prim> = self.render().into_iter().filter(|p| !matches!(p.owner, Some(ObjRef::Entity(_))) && !matches!(p.kind, PrimKind::Tri { .. })).collect();
        let mut faces = Vec::new();
        if include_tin_faces {
            for s in &self.surfaces {
                for i in 0..s.tin.triangles.len() {
                    faces.push((format!("{}-TIN", s.layer), s.tin.tri(i)));
                }
            }
        }
        // agrega curvas de nivel como polilíneas a su cota (ya vienen con z en las primitivas)
        crate::dxf::write_dxf(&self.layers, &self.entities, &civil, &faces)
    }

    pub fn import_dxf(&mut self, bytes: &[u8]) -> Result<String, String> {
        let imp = crate::dxf::read_dxf(bytes)?;
        for l in &imp.layers {
            if self.layer(&l.name).is_none() {
                self.layers.push(l.clone());
            }
        }
        for ln in &imp.label_layers {
            self.ensure_layer(ln, 7);
            if let Some(ly) = self.layers.iter_mut().find(|l| &l.name == ln) {
                ly.label_scale = Some(imp.label_scale);
            }
        }
        let n = imp.entities.len();
        for (g, (layer, color)) in imp.entities.into_iter().zip(imp.entity_layers.into_iter()) {
            self.ensure_layer(&layer, 7);
            let id = self.new_id();
            self.entities.push(Entity { id, layer, color, geom: g });
        }
        let mut nl = 0;
        for il in imp.layouts {
            if il.entities.is_empty() && il.viewports.is_empty() {
                continue;
            }
            let o = il.sheet_min;
            let (w, h) = ((il.sheet_max.x - o.x).max(10.0), (il.sheet_max.y - o.y).max(10.0));
            let mut ents = Vec::new();
            for (g, layer, color) in il.entities {
                self.ensure_layer(&layer, 7);
                let id = self.new_id();
                let mut e = Entity { id, layer, color, geom: g };
                e.transform(&|p: P2| P2::new(p.x - o.x, p.y - o.y), 0.0, 1.0);
                ents.push(e);
            }
            let vps: Vec<crate::cad::PaperViewport> = il.viewports.into_iter().map(|mut v| {
                v.center = P2::new(v.center.x - o.x, v.center.y - o.y);
                v
            }).collect();
            let mut name = il.name.clone();
            let mut i = 2;
            while self.layouts.iter().any(|l| l.name == name) {
                name = format!("{} ({})", il.name, i);
                i += 1;
            }
            let id = self.new_id();
            let main = vps.iter().max_by(|a, b| (a.w * a.h).partial_cmp(&(b.w * b.h)).unwrap());
            let (scale, center) = main.map(|v| (v.scale_den(), v.view_center)).unwrap_or((1000.0, P2::new(0.0, 0.0)));
            let mut title = TitleBlock::default();
            title.project = self.name.clone();
            title.sheet_title = name.clone();
            self.layouts.push(Layout {
                id,
                name,
                paper: format!("{:.0} × {:.0} mm (importado)", w, h),
                paper_w: w,
                paper_h: h,
                scale,
                center,
                title,
                viewports: vec![],
                paper_space: Some(crate::cad::PaperSpace { sheet_min: P2::new(0.0, 0.0), sheet_max: P2::new(w, h), entities: ents, viewports: vps }),
            });
            nl += 1;
        }
        let mut msg = format!("Se importaron {} entidades", n);
        if nl > 0 {
            msg += &format!(" y {} presentaciones", nl);
        }
        if imp.blocks_expanded > 0 {
            msg += &format!(" ({} inserciones de bloque expandidas)", imp.blocks_expanded);
        }
        if imp.proxies > 0 {
            msg += &format!(". {} objetos de Civil 3D (superficies, alineamientos…) no traen geometría legible: expórtelos desde Civil 3D a LandXML, o use EXPORTTOAUTOCAD antes de abrir el DWG", imp.proxies);
        }
        if !imp.skipped.is_empty() {
            let s: Vec<String> = imp.skipped.iter().map(|(k, v)| format!("{} ×{}", k, v)).collect();
            msg += &format!(" (omitidas: {})", s.join(", "));
        }
        Ok(msg)
    }

    /// Convierte puntos y polilíneas 3D seleccionadas del DXF en datos de superficie.
    pub fn entities_to_surface_data(&mut self, sid: u64, ids: &[u64]) -> usize {
        let mut pts = Vec::new();
        let mut breaks = Vec::new();
        for e in self.entities.iter().filter(|e| ids.contains(&e.id)) {
            match &e.geom {
                Geometry::Point { p } => pts.push(*p),
                Geometry::Polyline3d { pts: v, .. } => breaks.push(v.clone()),
                Geometry::Polyline { pts: v, elevation, .. } => pts.extend(v.iter().map(|p| p.with_z(*elevation))),
                Geometry::Line { a, b } => breaks.push(vec![*a, *b]),
                Geometry::Face3d { pts: f } => pts.extend(f.iter().copied()),
                Geometry::Text { p, text, .. } => {
                    if let Ok(z) = text.trim().replace(',', ".").parse::<f64>() {
                        pts.push(p.with_z(z));
                    }
                }
                _ => {}
            }
        }
        let n = pts.len() + breaks.len();
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.id == sid) {
            s.definition.extra_points.extend(pts);
            s.definition.breaklines.extend(breaks);
        }
        self.rebuild_surface(sid);
        n
    }

    pub fn export_landxml(&self) -> String {
        let set = crate::landxml::ExportSet {
            project_name: &self.name,
            points: &self.points,
            surfaces: self.surfaces.iter().collect(),
            alignments: self.alignments.iter().map(|a| (a, self.profiles.iter().filter(|p| p.alignment_id == a.id).collect())).collect(),
            networks: self.pipe_networks.iter().collect(),
        };
        crate::landxml::write(&set)
    }

    pub fn import_landxml(&mut self, xml: &str) -> Result<String, String> {
        let imp = crate::landxml::read(xml)?;
        let mut parts = vec![];
        if !imp.points.is_empty() {
            let (pts, rep) = renumber(&imp.points, &self.points);
            parts.push(format!("{} puntos{}", pts.len(), if rep > 0 { format!(" ({} renumerados)", rep) } else { String::new() }));
            self.add_points(pts);
        }
        for (name, tin) in imp.surfaces {
            let id = self.new_id();
            let mut s = Surface::new(id, &name);
            s.definition.extra_points = tin.vertices.clone();
            s.tin = tin;
            self.surfaces.push(s);
            parts.push(format!("superficie «{}»", name));
        }
        for (mut al, layouts, surfs) in imp.alignments {
            let id = self.new_id();
            al.id = id;
            parts.push(format!("alineamiento «{}»", al.name));
            self.alignments.push(al);
            for (n, pvis) in layouts {
                self.create_layout_profile(id, &n, pvis);
            }
            for (n, samples) in surfs {
                let pid = self.new_id();
                self.profiles.push(Profile { id: pid, name: n, alignment_id: id, kind: ProfileKind::Surface { surface_id: 0, samples }, color: 3 });
            }
        }
        for mut net in imp.networks {
            net.id = self.new_id();
            parts.push(format!("red «{}»", net.name));
            self.pipe_networks.push(net);
        }
        Ok(if parts.is_empty() { "El archivo no tenía objetos compatibles".into() } else { format!("Importado: {}", parts.join(", ")) })
    }

    /// Informe general de cantidades del proyecto.
    pub fn quantities_report(&self) -> String {
        let mut s = format!("INFORME DE CANTIDADES - {}\n\n", self.name);
        for sf in &self.surfaces {
            let st = sf.tin.stats();
            s += &format!(
                "Superficie {}: {} puntos, {} triángulos, cota {:.2}–{:.2}, área 2D {:.2} m², área 3D {:.2} m², pendiente media {:.1} %\n",
                sf.name, st.points, st.triangles, st.min_z, st.max_z, st.area_2d, st.area_3d, st.mean_slope * 100.0
            );
        }
        for a in &self.alignments {
            s += &format!("Alineamiento {}: longitud {:.2} m, {} curvas\n", a.name, a.length(), a.curve_table().len());
        }
        for g in &self.sample_groups {
            if let Some(last) = g.volumes().last() {
                s += &format!("Movimiento de tierras {}: corte {:.2} m³, relleno {:.2} m³ (factor relleno {:.2})\n", g.name, last.cum_cut, last.cum_fill, g.fill_factor);
            }
        }
        for n in &self.pipe_networks {
            let total: f64 = n.pipes.iter().map(|p| n.pipe_length(p)).sum();
            s += &format!("Red {} ({}): {} estructuras, {} tubos, {:.2} m de tubería\n", n.name, n.kind.label(), n.structures.len(), n.pipes.len(), total);
            let mut by_d: std::collections::BTreeMap<i64, f64> = Default::default();
            for p in &n.pipes {
                *by_d.entry((p.diameter * 1000.0).round() as i64).or_insert(0.0) += n.pipe_length(p);
            }
            for (d, l) in by_d {
                s += &format!("    Ø{} mm: {:.2} m\n", d, l);
            }
        }
        for n in &self.pressure_networks {
            let total: f64 = n.pipes.iter().map(|p| n.pipe_len(p)).sum();
            s += &format!("Red a presión {}: {} nudos, {} tubos, {:.2} m\n", n.name, n.nodes.len(), n.pipes.len(), total);
        }
        s
    }
}

fn renumber(new: &[CogoPoint], existing: &[CogoPoint]) -> (Vec<CogoPoint>, usize) {
    let mut used: std::collections::HashSet<u32> = existing.iter().map(|p| p.number).collect();
    let mut next = existing.iter().map(|p| p.number).max().unwrap_or(0) + 1;
    let mut n = 0;
    let out = new
        .iter()
        .map(|p| {
            let mut q = p.clone();
            if used.contains(&q.number) {
                while used.contains(&next) {
                    next += 1;
                }
                q.number = next;
                n += 1;
            }
            used.insert(q.number);
            q
        })
        .collect();
    (out, n)
}

/// Paso "redondo" (1, 2, 5 × 10^n) cercano a x.
pub fn nice_step(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 1.0;
    }
    let e = 10f64.powf(x.log10().floor());
    let m = x / e;
    let k = if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    };
    k * e
}

/// Primitiva más cercana a un punto (para selección).
pub fn pick(prims: &[Prim], p: P2, tol: f64) -> Option<ObjRef> {
    let mut best: Option<(f64, ObjRef, u8)> = None;
    for pr in prims {
        let Some(o) = pr.owner else { continue };
        let prio = match o {
            ObjRef::Point(_) | ObjRef::Structure(..) | ObjRef::PNode(..) => 0,
            ObjRef::Pipe(..) | ObjRef::PPipe(..) | ObjRef::Entity(_) => 1,
            ObjRef::Alignment(_) | ObjRef::Corridor(_) => 2,
            _ => 3,
        };
        let d = match &pr.kind {
            PrimKind::Poly { pts, closed } => {
                let mut d = f64::INFINITY;
                for w in pts.windows(2) {
                    d = d.min(crate::geom::point_seg_dist(p, w[0], w[1]).0);
                }
                if *closed && pts.len() > 2 {
                    d = d.min(crate::geom::point_seg_dist(p, pts[pts.len() - 1], pts[0]).0);
                }
                d
            }
            PrimKind::Marker { p: q } => q.dist(p),
            PrimKind::Circle { c, r } => (c.dist(p) - r).abs().min(if c.dist(p) < *r { 0.0 } else { f64::INFINITY }),
            PrimKind::Text { .. } => {
                if pr.bbox().contains(p) {
                    tol * 0.9
                } else {
                    f64::INFINITY
                }
            }
            PrimKind::Tri { .. } => continue,
        };
        if d <= tol {
            let better = match best {
                None => true,
                Some((bd, _, bp)) => prio < bp || (prio == bp && d < bd),
            };
            if better {
                best = Some((d, o, prio));
            }
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::points::parse_points;

    /// Flujo completo: puntos → superficie → alineamiento → perfiles → corredor → secciones → plano.
    #[test]
    fn end_to_end_road() {
        let mut pr = Project::new("Prueba vía");
        let mut txt = String::new();
        let mut n = 1;
        for i in 0..=20 {
            for j in 0..=20 {
                let (e, nn) = (1000.0 + i as f64 * 10.0, 2000.0 + j as f64 * 10.0);
                let z = 2600.0 + 0.04 * (e - 1000.0) + 3.0 * ((nn - 2000.0) / 40.0).sin();
                txt += &format!("{},{},{},{},TN\n", n, nn, e, z);
                n += 1;
            }
        }
        let (pts, rep) = parse_points(&txt, crate::points::PointFormat::PNEZD, &[]);
        assert_eq!(rep.imported, 441);
        pr.add_points(pts);
        let g = pr.point_groups[0].id;
        let sid = pr.create_surface("TN", vec![g]);
        assert_eq!(pr.surface(sid).unwrap().tin.triangles.len(), 800);
        let aid = pr.create_alignment("Eje", &[P2::new(1020.0, 2020.0), P2::new(1100.0, 2100.0), P2::new(1180.0, 2060.0)], 40.0);
        let gp = pr.create_surface_profile(aid, sid).unwrap();
        let lp = pr.auto_layout_profile(aid, gp, 40.0, 30.0).unwrap();
        let asm = pr.assemblies[0].id;
        let cid = pr.create_corridor("Corredor", aid, lp, asm, Some(sid), 10.0).unwrap();
        let c = pr.corridors.iter().find(|c| c.id == cid).unwrap();
        assert!(c.sections.len() > 10);
        let rs = pr.corridor_surface(cid).unwrap();
        assert!(!pr.surface(rs).unwrap().tin.is_empty());
        let sg = pr.create_sample_group(aid, Some(sid), Some(cid), 20.0, 20.0, 20.0).unwrap();
        let g = pr.sample_groups.iter().find(|g| g.id == sg).unwrap();
        assert!(g.sections.len() > 5);
        let total = g.volumes().last().unwrap().clone();
        assert!(total.cum_cut + total.cum_fill > 0.0);
        pr.create_profile_view(aid, P2::new(1300.0, 2000.0)).unwrap();
        pr.create_section_views(sg, P2::new(1300.0, 2200.0));
        let ext = pr.extents();
        let lid = pr.create_layout("Planta", 1, 1000.0, ext.center());
        let pdf = pr.export_pdf(&[lid]);
        assert!(pdf.len() > 10_000);
        let dxf = pr.export_dxf(true);
        assert!(crate::dxf::read_dxf(&dxf).unwrap().entities.len() > 1000);
        let xml = pr.export_landxml();
        let mut p2 = Project::new("Reimport");
        let msg = p2.import_landxml(&xml).unwrap();
        assert!(msg.contains("alineamiento"));
        // guardar y abrir
        let js = pr.to_json();
        let back = Project::from_json(&js).unwrap();
        assert_eq!(back.surfaces[0].tin.triangles.len(), 800);
        assert!(back.surface(sid).unwrap().tin.elevation_at(P2::new(1050.0, 2050.0)).is_some());
    }

    #[test]
    fn nice_steps() {
        assert_eq!(nice_step(0.7), 0.5);
        assert_eq!(nice_step(23.0), 20.0);
        assert_eq!(nice_step(4.0), 5.0);
    }
}


/// Color de impresión: blanco y colores muy claros en negro; grises oscuros (pensados para fondo negro) en gris claro.
pub fn print_color(c: Rgb) -> Rgb {
    let lum = 0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64;
    let grey = (c[0] as i32 - c[1] as i32).abs() < 25 && (c[1] as i32 - c[2] as i32).abs() < 25;
    if lum > 200.0 {
        [0, 0, 0]
    } else if grey && lum < 120.0 {
        [185, 185, 185]
    } else {
        [(c[0] as f64 * 0.8) as u8, (c[1] as f64 * 0.8) as u8, (c[2] as f64 * 0.8) as u8]
    }
}

/// Dibuja primitivas en una página con una transformación modelo→papel cualquiera (k = mm por unidad).
fn plot_mapped(pg: &mut Page, prims: &[Prim], clip: Option<(f64, f64, f64, f64)>, win: &BBox, map: &dyn Fn(P2) -> (f64, f64), k: f64, rot_off: f64, labels: &std::collections::HashMap<String, f64>) {
    if let Some((x, y, w, h)) = clip {
        pg.clip_begin(x, y, w, h);
    }
    for p in prims {
        if !p.bbox().intersects(win) {
            continue;
        }
        let c = print_color(p.color);
        match &p.kind {
            PrimKind::Tri { pts } => {
                pg.fill(p.color);
                pg.fill_poly(&[map(pts[0]), map(pts[1]), map(pts[2])]);
            }
            PrimKind::Poly { pts, closed } => {
                pg.stroke(c, 0.13 * p.width as f64);
                let v: Vec<(f64, f64)> = pts.iter().map(|q| map(*q)).collect();
                pg.polyline(&v, *closed);
            }
            PrimKind::Circle { c: cc, r } => {
                pg.stroke(c, 0.13 * p.width as f64);
                let v: Vec<(f64, f64)> = crate::cad::arc_points(*cc, *r, 0.0, std::f64::consts::TAU, 36).into_iter().map(map).collect();
                pg.polyline(&v, true);
            }
            PrimKind::Marker { p: q } => {
                pg.stroke(c, 0.13);
                let (x, y) = map(*q);
                let s = 0.8;
                pg.line((x - s, y - s), (x + s, y + s));
                pg.line((x - s, y + s), (x + s, y - s));
            }
            PrimKind::Text { p: q, h, rot, s, align } => {
                let (x, y) = map(*q);
                let (hh, ang, al) = label_text(*h, k, *rot + rot_off, *align, labels.get(&p.layer).copied());
                let a = match al {
                    Align::Left => 0,
                    Align::Center => 1,
                    Align::Right => 2,
                };
                pg.text(x, y, hh, ang, s, a, c);
            }
        }
    }
    if clip.is_some() {
        pg.clip_end();
    }
}

/// Altura y giro en papel de un texto. Las etiquetas de Civil 3D (capas con escala de etiqueta) conservan
/// su tamaño impreso y se voltean para leerse de izquierda a derecha, como en Civil 3D.
pub fn label_text(h: f64, k: f64, ang: f64, align: Align, label_scale: Option<f64>) -> (f64, f64, Align) {
    let Some(ls) = label_scale else { return (h * k, ang, align) };
    let hh = h * 1000.0 / ls;
    let mut a = ang.rem_euclid(std::f64::consts::TAU);
    let mut al = align;
    if a > std::f64::consts::FRAC_PI_2 + 0.02 && a < 1.5 * std::f64::consts::PI - 0.02 {
        a -= std::f64::consts::PI;
        al = match align {
            Align::Left => Align::Right,
            Align::Right => Align::Left,
            Align::Center => Align::Center,
        };
    }
    (hh, a, al)
}
