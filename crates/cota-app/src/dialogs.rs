//! Diálogos y paleta de propiedades.
use crate::app::{App, Tool};
use crate::theme;
use cota_core::cad::{aci_rgb, Geometry, ObjRef};
use cota_core::corridor::Subassembly;
use cota_core::geom::{station_text, P2};
use cota_core::pipes::{FittingKind, NetworkKind, StructureKind, COMMERCIAL_DIAMETERS};
use cota_core::points::{detect_format, parse_points, PointFormat};
use cota_core::profile::{ProfileKind, Pvi};
use cota_core::surface::AnalysisMode;
use egui::{Color32, RichText, Shape, Stroke};
use std::path::PathBuf;

#[derive(Default)]
pub struct ImportPoints {
    pub open: bool,
    pub path: Option<PathBuf>,
    pub text: String,
    pub fmt: Option<PointFormat>,
    pub make_surface: bool,
}
impl ImportPoints {
    pub fn pick(&mut self) {
        if let Some(p) = rfd::FileDialog::new().add_filter("Puntos", &["csv", "txt", "pnezd", "xyz"]).pick_file() {
            if let Ok(b) = std::fs::read(&p) {
                let t = cota_core::dxf::from_bytes(&b);
                self.open_with(p, t);
            }
        }
    }
    pub fn open_with(&mut self, p: PathBuf, text: String) {
        self.fmt = Some(detect_format(&text));
        self.path = Some(p);
        self.text = text;
        self.open = true;
        self.make_surface = true;
    }
}

#[derive(Default)]
pub struct CreateSurface {
    pub open: bool,
    pub name: String,
    pub groups: Vec<u64>,
    pub max_edge: f64,
    pub interval: f64,
}

#[derive(Default)]
pub struct SurfaceProps {
    pub open: bool,
    pub surface: Option<u64>,
    pub compare: Option<u64>,
    pub datum: f64,
    pub result: String,
}

#[derive(Default)]
pub struct AlignmentDlg {
    pub open: bool,
    pub alignment: Option<u64>,
}

#[derive(Default)]
pub struct ProfileDlg {
    pub open: bool,
    pub alignment: Option<u64>,
    pub surface: Option<u64>,
    pub profile: Option<u64>,
    pub spacing: f64,
    pub curve: f64,
    pub max_grade: f64,
}

#[derive(Default)]
pub struct AssemblyDlg {
    pub open: bool,
    pub assembly: Option<u64>,
}

#[derive(Default)]
pub struct CorridorDlg {
    pub open: bool,
    pub corridor: Option<u64>,
    pub name: String,
    pub alignment: Option<u64>,
    pub profile: Option<u64>,
    pub assembly: Option<u64>,
    pub target: Option<u64>,
    pub frequency: f64,
}

#[derive(Default)]
pub struct SectionsDlg {
    pub open: bool,
    pub group: Option<u64>,
    pub alignment: Option<u64>,
    pub ground: Option<u64>,
    pub corridor: Option<u64>,
    pub interval: f64,
    pub left: f64,
    pub right: f64,
}

#[derive(Default)]
pub struct NetworkDlg {
    pub open: bool,
    pub network: Option<u64>,
}

#[derive(Default)]
pub struct PressureDlg {
    pub open: bool,
    pub network: Option<u64>,
}

#[derive(Default)]
pub struct LayoutDlg {
    pub open: bool,
    pub layout: Option<u64>,
    pub name: String,
    pub paper: usize,
    pub scale: f64,
}

#[derive(Default)]
pub struct Hydro {
    pub l: f64,
    pub s: f64,
    pub c: f64,
    pub i: f64,
    pub a: f64,
}

#[derive(Default)]
pub struct Dialogs {
    pub import_points: ImportPoints,
    pub create_surface: CreateSurface,
    pub surface_props: SurfaceProps,
    pub alignment: AlignmentDlg,
    pub profile: ProfileDlg,
    pub assembly: AssemblyDlg,
    pub corridor: CorridorDlg,
    pub sections: SectionsDlg,
    pub network: NetworkDlg,
    pub pressure: PressureDlg,
    pub layout: LayoutDlg,
    pub layers: bool,
    pub points_table: bool,
    pub point_groups: bool,
    pub settings: bool,
    pub hydrology: bool,
    pub hydro: Hydro,
    pub dxf_to_surface: bool,
    pub dxf_surface: Option<u64>,
    pub report: Option<(String, String)>,
    pub new_layer: String,
    pub last_cp: Option<(String, f64)>,
    pub traverse: crate::edit_tools::TraverseDlg,
    pub grading: crate::design_tools::GradingDlg,
    pub sheets: crate::design_tools::SheetsDlg,
    pub osnap: bool,
}

impl Dialogs {
    /// Al cambiar de dibujo los identificadores guardados ya no significan nada.
    pub fn forget_objects(&mut self) {
        let keep = (std::mem::take(&mut self.hydro), std::mem::take(&mut self.report));
        *self = Dialogs { hydro: keep.0, report: keep.1, ..Default::default() };
    }
}

/// Punto de deshacer agrupado: varias ediciones seguidas del mismo campo cuentan como una.
fn cp(app: &mut App, ui: &egui::Ui, key: &str) {
    let now = ui.input(|i| i.time);
    let same = app.dialogs.last_cp.as_ref().map(|(k, t)| k == key && now - t < 2.0).unwrap_or(false);
    if !same {
        app.checkpoint();
    }
    app.dialogs.last_cp = Some((key.to_string(), now));
}

fn num(ui: &mut egui::Ui, v: &mut f64, speed: f64, dec: usize) -> bool {
    ui.add(egui::DragValue::new(v).speed(speed).max_decimals(dec).min_decimals(dec.min(2))).changed()
}

fn surface_combo(ui: &mut egui::Ui, app: &App, id: &str, sel: &mut Option<u64>, allow_none: bool) {
    let txt = sel.and_then(|s| app.doc.surface(s)).map(|s| s.name.clone()).unwrap_or_else(|| "(ninguna)".into());
    egui::ComboBox::from_id_salt(id).selected_text(txt).width(200.0).show_ui(ui, |ui| {
        if allow_none {
            ui.selectable_value(sel, None, "(ninguna)");
        }
        for s in &app.doc.surfaces {
            ui.selectable_value(sel, Some(s.id), &s.name);
        }
    });
}

fn alignment_combo(ui: &mut egui::Ui, app: &App, id: &str, sel: &mut Option<u64>) {
    if sel.is_none() || sel.and_then(|a| app.doc.alignment(a)).is_none() {
        *sel = app.doc.alignments.first().map(|a| a.id);
    }
    let txt = sel.and_then(|a| app.doc.alignment(a)).map(|a| a.name.clone()).unwrap_or_else(|| "(sin alineamientos)".into());
    egui::ComboBox::from_id_salt(id).selected_text(txt).width(200.0).show_ui(ui, |ui| {
        for a in &app.doc.alignments {
            ui.selectable_value(sel, Some(a.id), &a.name);
        }
    });
}

pub fn open_editor_for(app: &mut App, o: ObjRef) {
    match o {
        ObjRef::Surface(id) => {
            app.dialogs.surface_props.surface = Some(id);
            app.dialogs.surface_props.open = true;
        }
        ObjRef::Alignment(id) => {
            app.dialogs.alignment.alignment = Some(id);
            app.dialogs.alignment.open = true;
        }
        ObjRef::Corridor(id) => {
            app.dialogs.corridor.corridor = Some(id);
            app.dialogs.corridor.open = true;
        }
        ObjRef::Structure(n, _) | ObjRef::Pipe(n, _) => {
            app.dialogs.network.network = Some(n);
            app.dialogs.network.open = true;
        }
        ObjRef::PNode(n, _) | ObjRef::PPipe(n, _) => {
            app.dialogs.pressure.network = Some(n);
            app.dialogs.pressure.open = true;
        }
        ObjRef::ProfileView(id) => {
            if let Some(v) = app.doc.profile_views.iter().find(|v| v.id == id) {
                app.dialogs.profile.alignment = Some(v.alignment_id);
                app.dialogs.profile.open = true;
            }
        }
        ObjRef::SectionView(id) => {
            if let Some(v) = app.doc.section_views.iter().find(|v| v.id == id) {
                app.dialogs.sections.group = Some(v.sample_group_id);
                app.dialogs.sections.open = true;
            }
        }
        _ => {}
    }
}

// ======================= paleta de propiedades =======================

pub fn properties(app: &mut App, ui: &mut egui::Ui) {
    ui.label(RichText::new("Propiedades").strong().size(13.5));
    let kind = match app.selection.as_slice() {
        [] => "Sin selección".to_string(),
        [o] => match o {
            ObjRef::Entity(id) => app.doc.entities.iter().find(|e| e.id == *id).map(|e| e.geom.type_name().to_string()).unwrap_or_default(),
            ObjRef::Point(_) => "Punto COGO".into(),
            ObjRef::Surface(_) => "Superficie TIN".into(),
            ObjRef::Alignment(_) => "Alineamiento".into(),
            ObjRef::ProfileView(_) => "Vista de perfil".into(),
            ObjRef::Corridor(_) => "Obra lineal".into(),
            ObjRef::SectionView(_) => "Vistas de sección".into(),
            ObjRef::Structure(..) => "Estructura".into(),
            ObjRef::Pipe(..) => "Tubería".into(),
            ObjRef::PNode(..) => "Accesorio a presión".into(),
            ObjRef::PPipe(..) => "Tubería a presión".into(),
            ObjRef::Tag(_) => "Etiqueta".into(),
        },
        v => format!("Todo ({})", v.len()),
    };
    egui::Frame::default().fill(theme::PANEL_DARK).stroke(Stroke::new(1.0, theme::BORDER)).corner_radius(3).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(RichText::new(kind).size(13.0));
    });
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("props").show(ui, |ui| {
        if app.selection.is_empty() {
            ui.label(RichText::new(format!("Comando activo: {}", app.tool.name())).color(theme::MUTED));
            ui.add_space(6.0);
            ui.label(RichText::new("Opciones de trazado").strong());
            egui::Grid::new("tool_opts").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
                ui.label("Altura de texto");
                num(ui, &mut app.text_height, 0.1, 2);
                ui.end_row();
                ui.label("Texto");
                ui.text_edit_singleline(&mut app.text_value);
                ui.end_row();
                ui.label("Desc. punto COGO");
                ui.text_edit_singleline(&mut app.cogo_desc);
                ui.end_row();
                ui.label("Cota COGO sin superficie");
                num(ui, &mut app.cogo_elev, 0.1, 3);
                ui.end_row();
                ui.label("Radio de curvas (alin.)");
                num(ui, &mut app.alignment_radius, 1.0, 1);
                ui.end_row();
                ui.label("Diámetro de tubo (m)");
                num(ui, &mut app.pipe_diameter, 0.01, 3);
                ui.end_row();
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Resumen del proyecto").strong());
            ui.label(format!("{} puntos, {} superficies, {} alineamientos", app.doc.points.len(), app.doc.surfaces.len(), app.doc.alignments.len()));
            ui.label(format!("{} corredores, {} redes, {} entidades CAD", app.doc.corridors.len(), app.doc.pipe_networks.len() + app.doc.pressure_networks.len(), app.doc.entities.len()));
            return;
        }
        if app.selection.len() > 1 {
            ui.label(format!("{} objetos seleccionados", app.selection.len()));
            let layers: Vec<String> = app.doc.layers.iter().map(|l| l.name.clone()).collect();
            ui.horizontal(|ui| {
                ui.label("Pasar entidades a capa:");
                egui::ComboBox::from_id_salt("multi_layer").selected_text("…").show_ui(ui, |ui| {
                    for l in &layers {
                        if ui.selectable_label(false, l).clicked() {
                            app.checkpoint();
                            for o in app.selection.clone() {
                                if let ObjRef::Entity(id) = o {
                                    if let Some(e) = app.doc.entities.iter_mut().find(|e| e.id == id) {
                                        e.layer = l.clone();
                                    }
                                }
                            }
                            app.changed();
                        }
                    }
                });
            });
            if ui.button("Borrar selección").clicked() {
                app.delete_selection();
            }
            return;
        }
        let o = app.selection[0];
        match o {
            ObjRef::Entity(id) => entity_props(app, ui, id),
            ObjRef::Point(n) => point_props(app, ui, n),
            ObjRef::Surface(id) => {
                let Some(s) = app.doc.surface(id).cloned() else { return };
                ui.label(RichText::new(format!("Superficie TIN «{}»", s.name)).strong());
                let st = s.tin.stats();
                egui::Grid::new("sprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
                    for (k, v) in [
                        ("Puntos", st.points.to_string()),
                        ("Triángulos", st.triangles.to_string()),
                        ("Cota mínima", format!("{:.3}", st.min_z)),
                        ("Cota máxima", format!("{:.3}", st.max_z)),
                        ("Área 2D", format!("{:.2} m²", st.area_2d)),
                        ("Área 3D", format!("{:.2} m²", st.area_3d)),
                        ("Pendiente media", format!("{:.2} %", st.mean_slope * 100.0)),
                        ("Líneas de quiebre", s.definition.breaklines.len().to_string()),
                        ("Contorno", if s.definition.boundary.is_some() { "Sí".into() } else { "No".into() }),
                    ] {
                        ui.label(k);
                        ui.label(v);
                        ui.end_row();
                    }
                });
                if ui.button("Abrir propiedades de superficie…").clicked() {
                    open_editor_for(app, o);
                }
            }
            ObjRef::Alignment(id) => {
                let Some(a) = app.doc.alignment(id).cloned() else { return };
                ui.label(RichText::new(format!("Alineamiento «{}»", a.name)).strong());
                egui::Grid::new("aprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
                    ui.label("Longitud");
                    ui.label(format!("{:.3} m", a.length()));
                    ui.end_row();
                    ui.label("Abscisa inicial");
                    ui.label(station_text(a.start_station));
                    ui.end_row();
                    ui.label("Abscisa final");
                    ui.label(station_text(a.end_station()));
                    ui.end_row();
                    ui.label("PI / curvas");
                    ui.label(format!("{} / {}", a.pis.len(), a.curve_table().len()));
                    ui.end_row();
                    ui.label("Velocidad de diseño");
                    ui.label(format!("{:.0} km/h", a.design_speed));
                    ui.end_row();
                });
                for w in a.check() {
                    ui.label(RichText::new(w).color(theme::WARN).size(12.0));
                }
                if ui.button("Editar alineamiento…").clicked() {
                    open_editor_for(app, o);
                }
            }
            ObjRef::ProfileView(id) => {
                let Some(mut v) = app.doc.profile_views.iter().find(|v| v.id == id).cloned() else { return };
                ui.label(RichText::new(&v.name).strong());
                let before = v.clone();
                egui::Grid::new("pvprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
                    ui.label("Exageración vertical");
                    num(ui, &mut v.vexag, 0.5, 1);
                    ui.end_row();
                    ui.label("Cota base");
                    num(ui, &mut v.datum, 0.5, 2);
                    ui.end_row();
                    ui.label("Cota superior");
                    num(ui, &mut v.top, 0.5, 2);
                    ui.end_row();
                    ui.label("Cuadrícula horizontal (m)");
                    num(ui, &mut v.grid_h, 1.0, 1);
                    ui.end_row();
                    ui.label("Cuadrícula vertical (m)");
                    num(ui, &mut v.grid_v, 0.1, 2);
                    ui.end_row();
                });
                ui.label("Mostrar perfiles:");
                for p in app.doc.profiles.iter().filter(|p| p.alignment_id == v.alignment_id) {
                    let mut on = v.profile_ids.contains(&p.id);
                    if ui.checkbox(&mut on, &p.name).changed() {
                        if on {
                            v.profile_ids.push(p.id);
                        } else {
                            v.profile_ids.retain(|x| *x != p.id);
                        }
                    }
                }
                ui.label("Mostrar redes:");
                for n in &app.doc.pipe_networks {
                    let mut on = v.pipe_network_ids.contains(&n.id);
                    if ui.checkbox(&mut on, &n.name).changed() {
                        if on {
                            v.pipe_network_ids.push(n.id);
                        } else {
                            v.pipe_network_ids.retain(|x| *x != n.id);
                        }
                    }
                }
                for n in &app.doc.pressure_networks {
                    let mut on = v.pressure_network_ids.contains(&n.id);
                    if ui.checkbox(&mut on, &n.name).changed() {
                        if on {
                            v.pressure_network_ids.push(n.id);
                        } else {
                            v.pressure_network_ids.retain(|x| *x != n.id);
                        }
                    }
                }
                if ui.button("Ajustar cotas automáticamente").clicked() {
                    app.doc.fit_profile_view(&mut v);
                }
                if v != before {
                    cp(app, ui, &format!("pv{}", id));
                    if let Some(x) = app.doc.profile_views.iter_mut().find(|x| x.id == id) {
                        *x = v;
                    }
                    app.changed();
                }
            }
            ObjRef::Corridor(id) => {
                let Some(c) = app.doc.corridors.iter().find(|c| c.id == id).cloned() else { return };
                ui.label(RichText::new(format!("Corredor «{}»", c.name)).strong());
                ui.label(format!("{} secciones, de {} a {}", c.sections.len(), station_text(c.start), station_text(c.end)));
                for w in c.warnings.iter().take(10) {
                    ui.label(RichText::new(w).color(theme::WARN).size(12.0));
                }
                if ui.button("Editar corredor…").clicked() {
                    open_editor_for(app, o);
                }
            }
            ObjRef::SectionView(_) => {
                ui.label("Vistas de sección");
                if ui.button("Abrir secciones y volúmenes…").clicked() {
                    open_editor_for(app, o);
                }
            }
            ObjRef::Structure(nid, sid) => structure_props(app, ui, nid, sid),
            ObjRef::Pipe(nid, pid) => pipe_props(app, ui, nid, pid),
            ObjRef::PNode(nid, sid) => pnode_props(app, ui, nid, sid),
            ObjRef::PPipe(nid, pid) => ppipe_props(app, ui, nid, pid),
            ObjRef::Tag(id) => tag_props(app, ui, id),
        }
    });
}

fn layer_combo(ui: &mut egui::Ui, app: &App, id: &str, layer: &mut String) {
    egui::ComboBox::from_id_salt(id).selected_text(layer.clone()).show_ui(ui, |ui| {
        for l in &app.doc.layers {
            ui.selectable_value(layer, l.name.clone(), &l.name);
        }
    });
}

fn entity_props(app: &mut App, ui: &mut egui::Ui, id: u64) {
    let Some(mut e) = app.doc.entities.iter().find(|e| e.id == id).cloned() else { return };
    let before = e.clone();
    ui.label(RichText::new(e.geom.type_name()).strong());
    egui::Grid::new("eprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
        ui.label("Capa");
        layer_combo(ui, app, "elayer", &mut e.layer);
        ui.end_row();
        ui.label("Color (ACI)");
        ui.horizontal(|ui| {
            let mut bylayer = e.color.is_none();
            if ui.checkbox(&mut bylayer, "PorCapa").changed() {
                e.color = if bylayer { None } else { Some(7) };
            }
            if let Some(c) = &mut e.color {
                ui.add(egui::DragValue::new(c).range(1..=255));
                let rgb = aci_rgb(*c);
                let (r, p) = ui.allocate_painter(egui::vec2(16.0, 16.0), egui::Sense::hover());
                p.rect_filled(r.rect, 2.0, theme::rgb(rgb));
            }
        });
        ui.end_row();
        match &mut e.geom {
            Geometry::Text { h, rot, text, p } => {
                ui.label("Contenido");
                ui.text_edit_singleline(text);
                ui.end_row();
                ui.label("Altura");
                num(ui, h, 0.1, 2);
                ui.end_row();
                ui.label("Rotación (°)");
                let mut d = rot.to_degrees();
                if num(ui, &mut d, 1.0, 2) {
                    *rot = d.to_radians();
                }
                ui.end_row();
                ui.label("Este / Norte");
                ui.horizontal(|ui| {
                    num(ui, &mut p.x, 0.1, 3);
                    num(ui, &mut p.y, 0.1, 3);
                });
                ui.end_row();
            }
            Geometry::Circle { c, r } => {
                ui.label("Centro");
                ui.horizontal(|ui| {
                    num(ui, &mut c.x, 0.1, 3);
                    num(ui, &mut c.y, 0.1, 3);
                });
                ui.end_row();
                ui.label("Radio");
                num(ui, r, 0.1, 3);
                ui.end_row();
            }
            Geometry::Polyline { elevation, closed, pts } => {
                ui.label("Vértices");
                ui.label(pts.len().to_string());
                ui.end_row();
                ui.label("Cerrada");
                ui.checkbox(closed, "");
                ui.end_row();
                ui.label("Elevación");
                num(ui, elevation, 0.1, 3);
                ui.end_row();
                if *closed {
                    ui.label("Área");
                    ui.label(format!("{:.3} m²", cota_core::geom::polygon_area(pts).abs()));
                    ui.end_row();
                }
            }
            Geometry::Line { a, b } => {
                ui.label("Inicio");
                ui.horizontal(|ui| {
                    num(ui, &mut a.x, 0.1, 3);
                    num(ui, &mut a.y, 0.1, 3);
                });
                ui.end_row();
                ui.label("Fin");
                ui.horizontal(|ui| {
                    num(ui, &mut b.x, 0.1, 3);
                    num(ui, &mut b.y, 0.1, 3);
                });
                ui.end_row();
                ui.label("Rumbo");
                ui.label(cota_core::geom::bearing_text(cota_core::geom::azimuth(a.xy(), b.xy())));
                ui.end_row();
            }
            Geometry::Hatch { loops, solid, angle, spacing, cross } => {
                ui.label("Relleno sólido");
                ui.checkbox(solid, "");
                ui.end_row();
                if !*solid {
                    ui.label("Ángulo (°)");
                    let mut d = angle.to_degrees();
                    if num(ui, &mut d, 1.0, 1) {
                        *angle = d.to_radians();
                    }
                    ui.end_row();
                    ui.label("Separación (m)");
                    num(ui, spacing, 0.05, 3);
                    *spacing = spacing.max(1e-4);
                    ui.end_row();
                    ui.label("Cruzado");
                    ui.checkbox(cross, "");
                    ui.end_row();
                }
                ui.label("Área");
                let a: f64 = cota_core::cad::fill_triangles(loops).iter().map(|t| cota_core::geom::polygon_area(t).abs()).sum();
                ui.label(format!("{:.3} m²", a));
                ui.end_row();
            }
            Geometry::Arc { r, a0, a1, .. } => {
                ui.label("Radio");
                num(ui, r, 0.1, 3);
                *r = r.max(1e-6);
                ui.end_row();
                ui.label("Ángulo");
                ui.label(format!("{:.4}°", (*a1 - *a0).rem_euclid(std::f64::consts::TAU).to_degrees()));
                ui.end_row();
            }
            Geometry::Point { p } => {
                ui.label("E / N / Z");
                ui.horizontal(|ui| {
                    num(ui, &mut p.x, 0.1, 3);
                    num(ui, &mut p.y, 0.1, 3);
                    num(ui, &mut p.z, 0.1, 3);
                });
                ui.end_row();
            }
            Geometry::Insert(i) => {
                ui.label("Nombre");
                ui.label(&i.name);
                ui.end_row();
                ui.label("Este / Norte");
                ui.horizontal(|ui| {
                    let q = i.p;
                    num(ui, &mut i.p.x, 0.1, 3);
                    num(ui, &mut i.p.y, 0.1, 3);
                    let d = i.p.sub(q);
                    i.attribs.iter_mut().for_each(|a| a.p = a.p.add(d));
                });
                ui.end_row();
                ui.label("Escala X / Y / Z");
                ui.horizontal(|ui| {
                    for s in [&mut i.sx, &mut i.sy, &mut i.sz] {
                        let old = *s;
                        num(ui, s, 0.05, 3);
                        if s.abs() < 1e-6 {
                            *s = old;
                        }
                    }
                });
                ui.end_row();
                ui.label("Giro (°)");
                let mut d = i.rot.to_degrees();
                if num(ui, &mut d, 1.0, 2) {
                    i.rot = d.to_radians();
                }
                ui.end_row();
                for a in &mut i.attribs {
                    ui.label(&a.tag);
                    ui.text_edit_singleline(&mut a.text);
                    ui.end_row();
                }
            }
            Geometry::Image { path, u, v, .. } => {
                ui.label("Archivo");
                ui.label(path.replace('\\', "/").rsplit('/').next().unwrap_or("").to_string()).on_hover_text(path.as_str());
                ui.end_row();
                ui.label("Ancho × alto");
                ui.label(format!("{:.2} × {:.2} m", u.len(), v.len()));
                ui.end_row();
            }
            Geometry::Mesh { v, faces } => {
                ui.label("Vértices / caras");
                ui.label(format!("{} / {}", v.len(), faces.len()));
                ui.end_row();
                ui.label("Cotas");
                let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, p| (a.0.min(p.z), a.1.max(p.z)));
                ui.label(format!("{lo:.2} a {hi:.2}"));
                ui.end_row();
            }
            _ => {}
        }
        if matches!(e.geom, Geometry::Circle { .. } | Geometry::Arc { .. } | Geometry::Text { .. } | Geometry::Hatch { .. } | Geometry::Insert(_) | Geometry::Image { .. }) {
            ui.label("Cota");
            num(ui, &mut e.z, 0.1, 3);
            ui.end_row();
        }
        if matches!(e.geom, Geometry::Line { .. } | Geometry::Polyline { .. } | Geometry::Circle { .. } | Geometry::Arc { .. }) {
            ui.label("Altura de objeto");
            num(ui, &mut e.thick, 0.1, 2);
            ui.end_row();
        }
        if !matches!(e.geom, Geometry::Insert(_) | Geometry::Image { .. } | Geometry::Mesh { .. } | Geometry::Text { .. } | Geometry::Point { .. }) {
            ui.label("Longitud");
            ui.label(format!("{:.3} m", e.length()));
            ui.end_row();
        }
    });
    if e != before {
        cp(app, ui, &format!("e{}", id));
        if let Some(x) = app.doc.entities.iter_mut().find(|x| x.id == id) {
            *x = e;
        }
        app.changed();
    }
}

fn tag_props(app: &mut App, ui: &mut egui::Ui, id: u64) {
    let Some(t) = app.doc.tags.iter().find(|t| t.id == id).cloned() else { return };
    use cota_core::labels::Target;
    let k = match t.target {
        Target::Spot { .. } => 5,
        Target::Station { .. } => 6,
        Target::Segment { .. } => 7,
        Target::Area { .. } => 8,
    };
    ui.label(RichText::new(cota_core::labels::KINDS[k].name).strong());
    for l in app.doc.tag_lines(&t).unwrap_or_else(|| vec!["Lo que anotaba ya no existe".into()]) {
        ui.label(RichText::new(l).monospace());
    }
    ui.add_space(6.0);
    ui.label("Texto solo para esta etiqueta");
    let mut s = t.style.clone();
    if ui.add(egui::TextEdit::singleline(&mut s).hint_text(app.doc.styles.get(k)).desired_width(f32::INFINITY)).changed() {
        cp(app, ui, &format!("tag{id}"));
        if let Some(x) = app.doc.tags.iter_mut().find(|x| x.id == id) {
            x.style = s;
        }
        app.changed();
    }
    ui.label(RichText::new(format!("Datos: {}", cota_core::labels::KINDS[k].fields.iter().map(|f| format!("{{{f}}}")).collect::<Vec<_>>().join(" "))).color(theme::MUTED).size(11.5));
    if ui.button("Cambiar el estilo de todas…").clicked() {
        app.labels.kind = k;
        app.labels.open = true;
    }
}

fn point_props(app: &mut App, ui: &mut egui::Ui, n: u32) {
    let Some(mut p) = app.doc.points.iter().find(|p| p.number == n).cloned() else { return };
    let before = p.clone();
    ui.label(RichText::new(format!("Punto COGO {}", n)).strong());
    egui::Grid::new("ptprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
        ui.label("Norte");
        num(ui, &mut p.northing, 0.01, 3);
        ui.end_row();
        ui.label("Este");
        num(ui, &mut p.easting, 0.01, 3);
        ui.end_row();
        ui.label("Cota");
        num(ui, &mut p.elevation, 0.01, 3);
        ui.end_row();
        ui.label("Descripción");
        ui.text_edit_singleline(&mut p.desc);
        ui.end_row();
    });
    if p != before {
        cp(app, ui, &format!("pt{}", n));
        if let Some(x) = app.doc.points.iter_mut().find(|x| x.number == n) {
            *x = p;
        }
        app.changed();
    }
    ui.label(RichText::new("Las superficies que usan este punto se actualizan con Editar > Recalcular todo.").color(theme::MUTED).size(11.0));
}

fn structure_props(app: &mut App, ui: &mut egui::Ui, nid: u64, sid: u64) {
    let Some(net) = app.doc.pipe_networks.iter().find(|n| n.id == nid) else { return };
    let Some(mut s) = net.structure(sid).cloned() else { return };
    let inv = net.structure_invert(sid);
    let before = s.clone();
    ui.label(RichText::new(format!("Estructura {} ({})", s.name, net.name)).strong());
    egui::Grid::new("stprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
        ui.label("Nombre");
        ui.text_edit_singleline(&mut s.name);
        ui.end_row();
        ui.label("Tipo");
        egui::ComboBox::from_id_salt("stkind").selected_text(s.kind.label()).show_ui(ui, |ui| {
            for k in [StructureKind::Manhole, StructureKind::Inlet, StructureKind::Junction, StructureKind::Outfall] {
                ui.selectable_value(&mut s.kind, k, k.label());
            }
        });
        ui.end_row();
        ui.label("Cota de tapa");
        ui.horizontal(|ui| {
            num(ui, &mut s.rim, 0.01, 3);
            ui.checkbox(&mut s.rim_locked, "fija");
        });
        ui.end_row();
        ui.label("Cota de fondo");
        ui.label(inv.map(|z| format!("{:.3}  (prof. {:.2} m)", z, s.rim - z)).unwrap_or_else(|| "-".into()));
        ui.end_row();
        ui.label("Diámetro interior (m)");
        num(ui, &mut s.diameter, 0.05, 2);
        ui.end_row();
        ui.label("Cámara bajo batea (m)");
        num(ui, &mut s.sump, 0.05, 2);
        ui.end_row();
        ui.label("Caudal de aporte (L/s)");
        num(ui, &mut s.inflow, 0.1, 2);
        ui.end_row();
        ui.label("Área aferente (ha)");
        num(ui, &mut s.area_ha, 0.01, 3);
        ui.end_row();
        ui.label("Coef. escorrentía C");
        num(ui, &mut s.runoff_c, 0.01, 2);
        ui.end_row();
        ui.label("Este / Norte");
        ui.horizontal(|ui| {
            num(ui, &mut s.p.x, 0.1, 3);
            num(ui, &mut s.p.y, 0.1, 3);
        });
        ui.end_row();
    });
    if s != before {
        cp(app, ui, &format!("st{}", sid));
        if let Some(n) = app.doc.pipe_networks.iter_mut().find(|n| n.id == nid) {
            if let Some(x) = n.structures.iter_mut().find(|x| x.id == sid) {
                *x = s;
            }
        }
        app.doc.refresh_network(nid);
        app.changed();
    }
}

fn pipe_props(app: &mut App, ui: &mut egui::Ui, nid: u64, pid: u64) {
    let Some(net) = app.doc.pipe_networks.iter().find(|n| n.id == nid) else { return };
    let Some(mut p) = net.pipes.iter().find(|p| p.id == pid).cloned() else { return };
    let res = net.analyze().into_iter().find(|r| r.pipe_id == pid);
    let before = p.clone();
    ui.label(RichText::new(format!("Tubo {} ({})", p.name, net.name)).strong());
    egui::Grid::new("pprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
        ui.label("Nombre");
        ui.text_edit_singleline(&mut p.name);
        ui.end_row();
        ui.label("Diámetro");
        egui::ComboBox::from_id_salt("pdiam").selected_text(format!("{:.0} mm", p.diameter * 1000.0)).show_ui(ui, |ui| {
            for d in COMMERCIAL_DIAMETERS {
                ui.selectable_value(&mut p.diameter, d, format!("{:.0} mm", d * 1000.0));
            }
        });
        ui.end_row();
        ui.label("Material");
        ui.text_edit_singleline(&mut p.material);
        ui.end_row();
        ui.label("n de Manning");
        num(ui, &mut p.manning_n, 0.001, 3);
        ui.end_row();
        ui.label("Bateas fijas");
        ui.checkbox(&mut p.inverts_locked, "");
        ui.end_row();
        ui.label("Batea inicio");
        num(ui, &mut p.inv_start, 0.01, 3);
        ui.end_row();
        ui.label("Batea fin");
        num(ui, &mut p.inv_end, 0.01, 3);
        ui.end_row();
    });
    if let Some(r) = res {
        ui.separator();
        egui::Grid::new("pres").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
            for (k, v) in [
                ("Longitud", format!("{:.2} m", r.length)),
                ("Pendiente", format!("{:.3} %", r.slope * 100.0)),
                ("Q diseño", format!("{:.2} L/s", r.q_design)),
                ("Q tubo lleno", format!("{:.2} L/s", r.q_full)),
                ("V tubo lleno", format!("{:.2} m/s", r.v_full)),
                ("y/D", format!("{:.2}", r.depth_ratio)),
                ("V real", format!("{:.2} m/s", r.velocity)),
                ("Cobertura ini./fin", format!("{:.2} / {:.2} m", r.cover_start, r.cover_end)),
            ] {
                ui.label(k);
                ui.label(v);
                ui.end_row();
            }
        });
        if r.issues.is_empty() {
            ui.label(RichText::new("Cumple las reglas de diseño").color(theme::OK));
        }
        for i in r.issues {
            ui.label(RichText::new(i).color(theme::ERROR).size(12.0));
        }
    }
    if p != before {
        cp(app, ui, &format!("pp{}", pid));
        if p.inv_start != before.inv_start || p.inv_end != before.inv_end {
            p.inverts_locked = true;
        }
        if let Some(n) = app.doc.pipe_networks.iter_mut().find(|n| n.id == nid) {
            if let Some(x) = n.pipes.iter_mut().find(|x| x.id == pid) {
                *x = p;
            }
        }
        app.doc.refresh_network(nid);
        app.changed();
    }
}

fn pnode_props(app: &mut App, ui: &mut egui::Ui, nid: u64, sid: u64) {
    let Some(net) = app.doc.pressure_networks.iter().find(|n| n.id == nid) else { return };
    let Some(mut s) = net.node(sid).cloned() else { return };
    let res = net.analyze();
    let before = s.clone();
    ui.label(RichText::new(format!("Nudo {} ({})", s.name, net.name)).strong());
    egui::Grid::new("pnprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
        ui.label("Nombre");
        ui.text_edit_singleline(&mut s.name);
        ui.end_row();
        ui.label("Tipo");
        egui::ComboBox::from_id_salt("pnkind").selected_text(s.kind.label()).show_ui(ui, |ui| {
            for k in FittingKind::ALL {
                ui.selectable_value(&mut s.kind, k, k.label());
            }
        });
        ui.end_row();
        ui.label("Cota terreno");
        num(ui, &mut s.ground, 0.01, 3);
        ui.end_row();
        if s.kind == FittingKind::Source {
            ui.label("Cota piezométrica (m)");
            num(ui, &mut s.head, 0.1, 2);
        } else {
            ui.label("Demanda (L/s)");
            num(ui, &mut s.demand, 0.05, 2);
        }
        ui.end_row();
    });
    if let Some(np) = res.node_pressure.iter().find(|x| x.0 == sid) {
        ui.label(format!("Cota piezométrica {:.2} m — presión {:.2} m.c.a.", np.1, np.2));
    }
    if s != before {
        cp(app, ui, &format!("pn{}", sid));
        if let Some(n) = app.doc.pressure_networks.iter_mut().find(|n| n.id == nid) {
            if let Some(x) = n.nodes.iter_mut().find(|x| x.id == sid) {
                *x = s;
            }
        }
        app.changed();
    }
}

fn ppipe_props(app: &mut App, ui: &mut egui::Ui, nid: u64, pid: u64) {
    let Some(net) = app.doc.pressure_networks.iter().find(|n| n.id == nid) else { return };
    let Some(mut p) = net.pipes.iter().find(|p| p.id == pid).cloned() else { return };
    let res = net.analyze();
    let before = p.clone();
    ui.label(RichText::new(format!("Tubo a presión {} ({})", p.name, net.name)).strong());
    egui::Grid::new("ppprops").striped(true).min_col_width(110.0).num_columns(2).show(ui, |ui| {
        ui.label("Diámetro (m)");
        num(ui, &mut p.diameter, 0.005, 3);
        ui.end_row();
        ui.label("Material");
        ui.text_edit_singleline(&mut p.material);
        ui.end_row();
        ui.label("C Hazen-Williams");
        num(ui, &mut p.hazen_c, 1.0, 0);
        ui.end_row();
    });
    if let Some(f) = res.pipe_flows.iter().find(|x| x.0 == pid) {
        ui.label(format!("Q {:.2} L/s — V {:.2} m/s — hf {:.3} m", f.1, f.2, f.3));
    }
    if p != before {
        cp(app, ui, &format!("ppp{}", pid));
        if let Some(n) = app.doc.pressure_networks.iter_mut().find(|n| n.id == nid) {
            if let Some(x) = n.pipes.iter_mut().find(|x| x.id == pid) {
                *x = p;
            }
        }
        app.changed();
    }
}

// ======================= ventanas =======================

pub fn show_all(app: &mut App, ctx: &egui::Context) {
    import_points(app, ctx);
    create_surface(app, ctx);
    surface_props(app, ctx);
    alignment_dlg(app, ctx);
    profile_dlg(app, ctx);
    assembly_dlg(app, ctx);
    corridor_dlg(app, ctx);
    sections_dlg(app, ctx);
    network_dlg(app, ctx);
    pressure_dlg(app, ctx);
    layout_dlg(app, ctx);
    layers_dlg(app, ctx);
    points_table(app, ctx);
    point_groups(app, ctx);
    settings_dlg(app, ctx);
    hydrology_dlg(app, ctx);
    dxf_to_surface(app, ctx);
    crate::design_tools::show(app, ctx);
    report_dlg(app, ctx);
    crate::edit_tools::traverse_dlg(app, ctx);
}

fn win(title: &str) -> egui::Window<'_> {
    // sobre el lienzo, no encima de la cinta
    egui::Window::new(title).collapsible(true).resizable(true).default_pos(egui::pos2(330.0, 190.0))
}

fn import_points(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.import_points.open;
    win("Importar puntos").open(&mut open).default_width(560.0).show(ctx, |ui| {
        let d = &mut app.dialogs.import_points;
        ui.label(format!("Archivo: {}", d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()));
        let mut fmt = d.fmt.unwrap_or(PointFormat::PNEZD);
        egui::ComboBox::from_label("Formato").selected_text(fmt.label()).show_ui(ui, |ui| {
            for f in PointFormat::ALL {
                ui.selectable_value(&mut fmt, f, f.label());
            }
        });
        d.fmt = Some(fmt);
        let (pts, rep) = parse_points(&d.text, fmt, &app.doc.points);
        ui.label(format!("Vista previa: {} puntos válidos, {} líneas omitidas, {} renumerados", rep.imported, rep.skipped_lines.len(), rep.renumbered));
        egui::Grid::new("prev").striped(true).show(ui, |ui| {
            for h in ["Punto", "Norte", "Este", "Cota", "Descripción"] {
                ui.label(RichText::new(h).strong());
            }
            ui.end_row();
            for p in pts.iter().take(8) {
                ui.label(p.number.to_string());
                ui.label(format!("{:.3}", p.northing));
                ui.label(format!("{:.3}", p.easting));
                ui.label(format!("{:.3}", p.elevation));
                ui.label(&p.desc);
                ui.end_row();
            }
        });
        for (l, s) in rep.skipped_lines.iter().take(3) {
            ui.label(RichText::new(format!("Línea {} omitida: {}", l, s)).color(theme::WARN).size(11.0));
        }
        let mut make = d.make_surface;
        ui.checkbox(&mut make, "Crear una superficie TIN con estos puntos");
        d.make_surface = make;
        let name = d.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Puntos".into());
        if ui.add_enabled(!pts.is_empty(), egui::Button::new(RichText::new("Importar").strong())).clicked() {
            app.checkpoint();
            let nums: Vec<u32> = pts.iter().map(|p| p.number).collect();
            let n = pts.len();
            app.doc.add_points(pts);
            let gid = app.doc.new_id();
            let ranges = compress_ranges(&nums);
            app.doc.point_groups.push(cota_core::points::PointGroup { id: gid, name: name.clone(), numbers: ranges, descs: String::new(), all: false, color: 3 });
            if make {
                let sid = app.doc.create_surface(&format!("TN - {}", name), vec![gid]);
                app.dialogs.surface_props.surface = Some(sid);
            }
            app.changed();
            app.info(format!("{} puntos importados en el grupo «{}»", n, name));
            app.zoom_extents();
            app.dialogs.import_points.open = false;
        }
    });
    if !open {
        app.dialogs.import_points.open = false;
    }
}

fn compress_ranges(nums: &[u32]) -> String {
    let mut v = nums.to_vec();
    v.sort();
    v.dedup();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        out.push(if i == j { v[i].to_string() } else { format!("{}-{}", v[i], v[j]) });
        i = j + 1;
    }
    out.join(",")
}

fn create_surface(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.create_surface.open;
    win("Crear superficie TIN").open(&mut open).show(ctx, |ui| {
        let d = &mut app.dialogs.create_surface;
        if d.name.is_empty() {
            d.name = format!("Superficie {}", app.doc.surfaces.len() + 1);
            d.interval = 1.0;
            if d.groups.is_empty() {
                d.groups = app.doc.point_groups.first().map(|g| vec![g.id]).unwrap_or_default();
            }
        }
        egui::Grid::new("cs").num_columns(2).show(ui, |ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut d.name);
            ui.end_row();
            ui.label("Intervalo de curvas (m)");
            num(ui, &mut d.interval, 0.1, 2);
            ui.end_row();
            ui.label("Lado máximo de triángulo (0 = sin límite)");
            num(ui, &mut d.max_edge, 1.0, 1);
            ui.end_row();
        });
        ui.label(RichText::new("Grupos de puntos").strong());
        for g in &app.doc.point_groups {
            let mut on = d.groups.contains(&g.id);
            if ui.checkbox(&mut on, format!("{} ({} puntos)", g.name, g.select(&app.doc.points).len())).changed() {
                if on {
                    d.groups.push(g.id);
                } else {
                    d.groups.retain(|x| *x != g.id);
                }
            }
        }
        if ui.button(RichText::new("Crear superficie").strong()).clicked() {
            let (name, groups, me, iv) = (d.name.clone(), d.groups.clone(), d.max_edge, d.interval);
            app.checkpoint();
            let id = app.doc.create_surface(&name, groups);
            if let Some(s) = app.doc.surfaces.iter_mut().find(|s| s.id == id) {
                s.definition.max_edge = me;
                s.style.minor_interval = iv.max(0.01);
            }
            for m in app.doc.rebuild_surface(id) {
                app.warn(m);
            }
            let st = app.doc.surface(id).map(|s| s.tin.stats()).unwrap_or_default();
            app.info(format!("Superficie «{}» creada: {} triángulos, cotas {:.2}–{:.2}", name, st.triangles, st.min_z, st.max_z));
            app.changed();
            app.dialogs.create_surface.name.clear();
            app.dialogs.create_surface.open = false;
            app.dialogs.surface_props.surface = Some(id);
            app.zoom_extents();
        }
    });
    if !open {
        app.dialogs.create_surface.open = false;
    }
}

fn surface_props(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.surface_props.open;
    win("Propiedades de superficie").open(&mut open).default_width(460.0).show(ctx, |ui| {
        let mut sel = app.dialogs.surface_props.surface.or(app.doc.surfaces.first().map(|s| s.id));
        surface_combo(ui, app, "sp_s", &mut sel, false);
        app.dialogs.surface_props.surface = sel;
        let Some(sid) = sel else {
            ui.label("No hay superficies");
            return;
        };
        let Some(mut s) = app.doc.surface(sid).cloned() else { return };
        let before = (s.name.clone(), s.style.clone(), s.definition.max_edge);
        ui.separator();
        egui::Grid::new("spg").num_columns(2).show(ui, |ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut s.name);
            ui.end_row();
            ui.label("Intervalo menor (m)");
            num(ui, &mut s.style.minor_interval, 0.1, 2);
            ui.end_row();
            ui.label("Mayor cada (curvas)");
            ui.add(egui::DragValue::new(&mut s.style.major_every).range(1..=50));
            ui.end_row();
            ui.label("Lado máximo (m)");
            num(ui, &mut s.definition.max_edge, 1.0, 1);
            ui.end_row();
            ui.label("Mostrar");
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut s.style.show_contours, "Curvas");
                ui.checkbox(&mut s.style.label_contours, "Etiquetas");
                ui.checkbox(&mut s.style.show_triangles, "Triángulos");
                ui.checkbox(&mut s.style.show_points, "Puntos");
                ui.checkbox(&mut s.style.show_border, "Borde");
            });
            ui.end_row();
            ui.label("Análisis");
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.style.analysis, AnalysisMode::None, "Ninguno");
                ui.radio_value(&mut s.style.analysis, AnalysisMode::Elevations, "Elevaciones");
                ui.radio_value(&mut s.style.analysis, AnalysisMode::Slopes, "Pendientes");
            });
            ui.end_row();
        });
        if s.style.analysis == AnalysisMode::Slopes {
            ui.horizontal(|ui| {
                for (k, l) in [(0.0, "0–5 %"), (0.2, "5–10"), (0.4, "10–20"), (0.6, "20–35"), (0.8, "35–50"), (1.0, ">50")] {
                    let c = cota_core::surface::ramp(k);
                    ui.label(RichText::new("##").color(theme::rgb(c)));
                    ui.label(l);
                }
            });
        }
        let changed = before != (s.name.clone(), s.style.clone(), s.definition.max_edge);
        let st = s.tin.stats();
        ui.separator();
        ui.label(RichText::new("Estadísticas").strong());
        ui.label(format!("{} puntos, {} triángulos", st.points, st.triangles));
        ui.label(format!("Cota mín. {:.3}  máx. {:.3}  media {:.3}", st.min_z, st.max_z, st.mean_z));
        ui.label(format!("Área 2D {:.2} m² ({:.4} ha)   Área 3D {:.2} m²", st.area_2d, st.area_2d / 1e4, st.area_3d));
        ui.label(format!("Pendiente mín. {:.2} %  máx. {:.2} %  media {:.2} %", st.min_slope * 100.0, st.max_slope * 100.0, st.mean_slope * 100.0));
        ui.label(format!("Definición: {} grupos, {} puntos adicionales, {} líneas de quiebre, contorno: {}", s.definition.point_group_ids.len(), s.definition.extra_points.len(), s.definition.breaklines.len(), if s.definition.boundary.is_some() { "sí" } else { "no" }));
        ui.horizontal(|ui| {
            if ui.button("Agregar línea de quiebre").clicked() {
                app.tool = Tool::Breakline { surface: sid, pts: vec![] };
            }
            if ui.button("Dibujar contorno").clicked() {
                app.tool = Tool::Boundary { surface: sid, pts: vec![] };
            }
            if ui.button("Quitar contorno").clicked() {
                app.checkpoint();
                if let Some(x) = app.doc.surfaces.iter_mut().find(|x| x.id == sid) {
                    x.definition.boundary = None;
                }
                app.doc.rebuild_surface(sid);
                app.changed();
            }
            if ui.button("Quitar quiebres").clicked() {
                app.checkpoint();
                if let Some(x) = app.doc.surfaces.iter_mut().find(|x| x.id == sid) {
                    x.definition.breaklines.clear();
                }
                app.doc.rebuild_surface(sid);
                app.changed();
            }
        });
        if ui.button("Extraer curvas de nivel como polilíneas CAD").clicked() {
            app.checkpoint();
            let cs = s.tin.contours(s.style.minor_interval, s.style.major_every);
            let n = cs.len();
            for c in cs {
                let layer = if c.major { "C-TOPO-MAYOR" } else { "C-TOPO-MENOR" };
                let id = app.doc.new_id();
                app.doc.entities.push(cota_core::cad::Entity { id, layer: layer.into(), color: None, geom: Geometry::Polyline { pts: c.pts, closed: c.closed, elevation: c.elevation }, z: 0.0, thick: 0.0 });
            }
            app.changed();
            app.info(format!("{} curvas extraídas como polilíneas a su cota", n));
        }
        ui.separator();
        ui.label(RichText::new("Volúmenes").strong());
        ui.horizontal(|ui| {
            ui.label("Comparar con:");
            let mut c = app.dialogs.surface_props.compare;
            surface_combo(ui, app, "sp_c", &mut c, true);
            app.dialogs.surface_props.compare = c;
            if ui.button("Calcular").clicked() {
                if let Some(cid) = c {
                    if let Some(o) = app.doc.surface(cid) {
                        let v = s.tin.volume_vs(&o.tin);
                        app.dialogs.surface_props.result = format!("Base «{}» vs comparación «{}»:\nCorte {:.2} m³   Relleno {:.2} m³   Neto {:.2} m³ ({})\nÁrea común {:.2} m²", s.name, o.name, v.cut, v.fill, v.net.abs(), if v.net >= 0.0 { "relleno" } else { "corte" }, v.area);
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Contra cota fija:");
            num(ui, &mut app.dialogs.surface_props.datum, 0.1, 2);
            if ui.button("Calcular").clicked() {
                let v = s.tin.volume_vs_elevation(app.dialogs.surface_props.datum);
                app.dialogs.surface_props.result = format!("Plataforma a cota {:.2}:\nCorte {:.2} m³   Relleno {:.2} m³   Neto {:.2} m³", app.dialogs.surface_props.datum, v.cut, v.fill, v.net);
            }
        });
        if !app.dialogs.surface_props.result.is_empty() {
            ui.label(RichText::new(&app.dialogs.surface_props.result).color(theme::ACCENT).monospace());
        }
        if changed {
            cp(app, ui, &format!("sp{}", sid));
            let rebuild = s.definition.max_edge != before.2;
            if let Some(x) = app.doc.surfaces.iter_mut().find(|x| x.id == sid) {
                x.name = s.name.clone();
                x.style = s.style.clone();
                x.definition.max_edge = s.definition.max_edge;
            }
            if rebuild {
                app.doc.rebuild_surface(sid);
            }
            app.changed();
        }
    });
    if !open {
        app.dialogs.surface_props.open = false;
    }
}

fn alignment_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.alignment.open;
    win("Editar alineamiento").open(&mut open).default_width(560.0).show(ctx, |ui| {
        let mut sel = app.dialogs.alignment.alignment;
        alignment_combo(ui, app, "al_s", &mut sel);
        app.dialogs.alignment.alignment = sel;
        let Some(aid) = sel else {
            ui.label("Trace un alineamiento con Vías > Alineamiento.");
            return;
        };
        let Some(mut a) = app.doc.alignment(aid).cloned() else { return };
        let before = a.clone();
        egui::Grid::new("alg").num_columns(4).show(ui, |ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut a.name);
            ui.label("Abscisa inicial");
            num(ui, &mut a.start_station, 1.0, 2);
            ui.end_row();
            ui.label("Velocidad (km/h)");
            num(ui, &mut a.design_speed, 5.0, 0);
            ui.label("Peralte máx. (%)");
            let mut e = a.e_max * 100.0;
            if num(ui, &mut e, 0.5, 1) {
                a.e_max = e / 100.0;
            }
            ui.end_row();
            ui.label("Etiqueta mayor (m)");
            num(ui, &mut a.label_major, 10.0, 0);
            ui.label("Etiqueta menor (m)");
            num(ui, &mut a.label_minor, 5.0, 0);
            ui.end_row();
        });
        ui.label(format!("Radio mínimo para {:.0} km/h y e = {:.0} %: {:.1} m   |   Longitud {:.3} m", a.design_speed, a.e_max * 100.0, cota_core::alignment::min_radius(a.design_speed, a.e_max), a.length()));
        ui.separator();
        ui.label(RichText::new("Puntos de intersección (PI)").strong());
        let mut del = None;
        let mut ins = None;
        egui::ScrollArea::vertical().max_height(220.0).id_salt("pis").show(ui, |ui| {
            egui::Grid::new("pig").striped(true).num_columns(7).show(ui, |ui| {
                for h in ["PI", "Este", "Norte", "Radio", "Espiral ent.", "Espiral sal.", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                let n = a.pis.len();
                for (i, pi) in a.pis.iter_mut().enumerate() {
                    ui.label(i.to_string());
                    num(ui, &mut pi.p.x, 0.1, 3);
                    num(ui, &mut pi.p.y, 0.1, 3);
                    if i > 0 && i + 1 < n {
                        num(ui, &mut pi.radius, 1.0, 2);
                        num(ui, &mut pi.spiral_in, 1.0, 2);
                        num(ui, &mut pi.spiral_out, 1.0, 2);
                        (pi.radius, pi.spiral_in, pi.spiral_out) = (pi.radius.max(0.0), pi.spiral_in.max(0.0), pi.spiral_out.max(0.0));
                    } else {
                        for _ in 0..3 {
                            ui.label("-");
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui.small_button("+").on_hover_text("Insertar PI después").clicked() {
                            ins = Some(i);
                        }
                        if n > 2 && ui.small_button("x").on_hover_text("Borrar PI").clicked() {
                            del = Some(i);
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if let Some(i) = del {
            a.pis.remove(i);
        }
        if let Some(i) = ins {
            let p = if i + 1 < a.pis.len() { a.pis[i].p.lerp(a.pis[i + 1].p, 0.5) } else { a.pis[i].p.add(P2::new(20.0, 0.0)) };
            a.pis.insert(i + 1, cota_core::alignment::Pi { p, radius: app.alignment_radius, ..Default::default() });
        }
        let checks = a.check();
        if checks.is_empty() {
            ui.label(RichText::new("OK: El alineamiento cumple los chequeos de radio y tangencia").color(theme::OK));
        }
        for w in &checks {
            ui.label(RichText::new(w).color(theme::WARN));
        }
        ui.horizontal(|ui| {
            if ui.button("Espirales mínimas").on_hover_text("Pone en cada curva la longitud mínima de transición para la velocidad de diseño (criterios INVIAS; valores típicos, verifíquelos con el manual vigente)").clicked() {
                let e_max = a.e_max;
                let v = a.design_speed;
                for pi in a.pis.iter_mut().filter(|p| p.radius > 0.0) {
                    let l = cota_core::alignment::min_spiral(v, pi.radius, cota_core::peralte::design_e(pi.radius, v, e_max), 3.65);
                    let l = (l / 5.0).ceil() * 5.0;
                    (pi.spiral_in, pi.spiral_out) = (l, l);
                }
            }
            if ui.button("Tabla de curvas").clicked() {
                app.dialogs.report = Some((format!("Curvas — {}", a.name), a.curve_report()));
            }
            if ui.button("Informe de abscisas cada 10 m").clicked() {
                app.dialogs.report = Some((format!("Abscisas — {}", a.name), a.station_report(10.0)));
            }
            if ui.button("Consultar abscisa").clicked() {
                app.tool = Tool::StationOffset(aid);
            }
        });
        if a != before {
            cp(app, ui, &format!("al{}", aid));
            if let Some(x) = app.doc.alignments.iter_mut().find(|x| x.id == aid) {
                *x = a;
            }
            // perfiles, corredores y secciones que dependen del eje
            app.doc.refresh_alignment(aid);
            app.changed();
        }
    });
    if !open {
        app.dialogs.alignment.open = false;
    }
}

fn profile_plot(ui: &mut egui::Ui, app: &App, aid: u64, highlight: Option<u64>) {
    let h = 200.0;
    let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), h), egui::Sense::hover());
    let r = resp.rect;
    painter.rect_filled(r, 4.0, theme::BG_CANVAS);
    let profs: Vec<_> = app.doc.profiles.iter().filter(|p| p.alignment_id == aid).collect();
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut s0 = f64::INFINITY;
    let mut s1 = f64::NEG_INFINITY;
    for p in &profs {
        for (s, z) in p.polyline(5.0) {
            lo = lo.min(z);
            hi = hi.max(z);
            s0 = s0.min(s);
            s1 = s1.max(s);
        }
    }
    if !lo.is_finite() || s1 <= s0 {
        painter.text(r.center(), egui::Align2::CENTER_CENTER, "Sin perfiles", egui::FontId::proportional(13.0), theme::MUTED);
        return;
    }
    let pad = (hi - lo).max(1.0) * 0.1;
    let (lo, hi) = (lo - pad, hi + pad);
    let tx = |s: f64| r.left() + 40.0 + ((s - s0) / (s1 - s0)) as f32 * (r.width() - 50.0);
    let ty = |z: f64| r.bottom() - 18.0 - ((z - lo) / (hi - lo)) as f32 * (r.height() - 28.0);
    for k in 0..=4 {
        let z = lo + (hi - lo) * k as f64 / 4.0;
        painter.line_segment([egui::pos2(tx(s0), ty(z)), egui::pos2(tx(s1), ty(z))], Stroke::new(0.5, theme::BORDER));
        painter.text(egui::pos2(r.left() + 2.0, ty(z)), egui::Align2::LEFT_CENTER, format!("{:.1}", z), egui::FontId::proportional(10.0), theme::MUTED);
        let s = s0 + (s1 - s0) * k as f64 / 4.0;
        painter.text(egui::pos2(tx(s), r.bottom() - 2.0), egui::Align2::CENTER_BOTTOM, station_text(s), egui::FontId::proportional(10.0), theme::MUTED);
    }
    for p in profs {
        let pts: Vec<egui::Pos2> = p.polyline(2.0).iter().map(|(s, z)| egui::pos2(tx(*s), ty(*z))).collect();
        let w = if Some(p.id) == highlight { 2.5 } else { 1.3 };
        painter.add(Shape::line(pts, Stroke::new(w, theme::rgb(aci_rgb(p.color)))));
        if let ProfileKind::Layout { pvis } = &p.kind {
            for v in pvis {
                painter.circle_stroke(egui::pos2(tx(v.station), ty(v.elevation)), 3.5, Stroke::new(1.0, theme::rgb(aci_rgb(p.color))));
            }
        }
    }
}

fn profile_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.profile.open;
    win("Perfiles longitudinales").open(&mut open).default_width(640.0).show(ctx, |ui| {
        if app.dialogs.profile.spacing == 0.0 {
            app.dialogs.profile.spacing = 80.0;
            app.dialogs.profile.curve = 40.0;
            app.dialogs.profile.max_grade = 10.0;
        }
        let mut sel = app.dialogs.profile.alignment;
        ui.horizontal(|ui| {
            ui.label("Alineamiento:");
            alignment_combo(ui, app, "pr_a", &mut sel);
        });
        app.dialogs.profile.alignment = sel;
        let Some(aid) = sel else {
            ui.label("Primero cree un alineamiento.");
            return;
        };
        ui.horizontal(|ui| {
            ui.label("Superficie:");
            let mut s = app.dialogs.profile.surface.or(app.doc.surfaces.first().map(|s| s.id));
            surface_combo(ui, app, "pr_s", &mut s, false);
            app.dialogs.profile.surface = s;
            if ui.button("Crear perfil de terreno").clicked() {
                if let Some(sid) = s {
                    app.checkpoint();
                    if let Some(id) = app.doc.create_surface_profile(aid, sid) {
                        app.dialogs.profile.profile = Some(id);
                    }
                    app.changed();
                }
            }
        });
        let ground = app.doc.profiles.iter().find(|p| p.alignment_id == aid && matches!(p.kind, ProfileKind::Surface { .. })).map(|p| p.id);
        ui.horizontal(|ui| {
            ui.label("Rasante automática: PVI cada");
            num(ui, &mut app.dialogs.profile.spacing, 5.0, 0);
            ui.label("m, curvas de");
            num(ui, &mut app.dialogs.profile.curve, 5.0, 0);
            ui.label("m");
            if ui.add_enabled(ground.is_some(), egui::Button::new("Crear rasante")).clicked() {
                app.checkpoint();
                let (sp, cv) = (app.dialogs.profile.spacing, app.dialogs.profile.curve);
                if let Some(id) = app.doc.auto_layout_profile(aid, ground.unwrap(), sp, cv) {
                    app.dialogs.profile.profile = Some(id);
                }
                app.changed();
            }
            if ui.button("Rasante vacía").clicked() {
                app.checkpoint();
                let a = app.doc.alignment(aid).unwrap().clone();
                let z0 = ground.and_then(|g| app.doc.profile(g)).and_then(|g| g.elevation_at(a.start_station)).unwrap_or(0.0);
                let z1 = ground.and_then(|g| app.doc.profile(g)).and_then(|g| g.elevation_at(a.end_station())).unwrap_or(0.0);
                let id = app.doc.create_layout_profile(aid, "Rasante", vec![Pvi { station: a.start_station, elevation: z0, curve_length: 0.0 }, Pvi { station: a.end_station(), elevation: z1, curve_length: 0.0 }]);
                app.dialogs.profile.profile = Some(id);
                app.changed();
            }
        });
        profile_plot(ui, app, aid, app.dialogs.profile.profile);
        ui.horizontal(|ui| {
            if ui.button("Ubicar vista de perfil en el dibujo").clicked() {
                app.set_tool(Tool::PlaceProfileView(aid));
            }
            ui.label("Pendiente máx. (%)");
            num(ui, &mut app.dialogs.profile.max_grade, 0.5, 1);
        });
        ui.separator();
        let layouts: Vec<(u64, String)> = app.doc.profiles.iter().filter(|p| p.alignment_id == aid && matches!(p.kind, ProfileKind::Layout { .. })).map(|p| (p.id, p.name.clone())).collect();
        if layouts.is_empty() {
            ui.label("No hay rasantes para editar.");
            return;
        }
        let mut psel = app.dialogs.profile.profile.filter(|p| layouts.iter().any(|l| l.0 == *p)).or(layouts.first().map(|l| l.0));
        egui::ComboBox::from_label("Rasante a editar").selected_text(layouts.iter().find(|l| Some(l.0) == psel).map(|l| l.1.clone()).unwrap_or_default()).show_ui(ui, |ui| {
            for (id, n) in &layouts {
                ui.selectable_value(&mut psel, Some(*id), n);
            }
        });
        app.dialogs.profile.profile = psel;
        let Some(pid) = psel else { return };
        let Some(mut p) = app.doc.profile(pid).cloned() else { return };
        let before = p.clone();
        ui.horizontal(|ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut p.name);
            ui.label("Color ACI");
            ui.add(egui::DragValue::new(&mut p.color).range(1..=255));
        });
        let table = p.pvi_table();
        let mut del = None;
        let mut ins = None;
        if let ProfileKind::Layout { pvis } = &mut p.kind {
            egui::ScrollArea::vertical().max_height(220.0).id_salt("pvis").show(ui, |ui| {
                egui::Grid::new("pvig").striped(true).num_columns(8).show(ui, |ui| {
                    for h in ["PVI", "Abscisa", "Cota", "Long. curva", "Pend. sal. %", "K", "Tipo", ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    let n = pvis.len();
                    for (i, v) in pvis.iter_mut().enumerate() {
                        ui.label(i.to_string());
                        num(ui, &mut v.station, 1.0, 2);
                        num(ui, &mut v.elevation, 0.05, 3);
                        if i > 0 && i + 1 < n {
                            num(ui, &mut v.curve_length, 1.0, 1);
                        } else {
                            ui.label("-");
                        }
                        let r = table.get(i);
                        ui.label(r.map(|r| if r.grade_out.is_finite() { format!("{:+.2}", r.grade_out) } else { "-".into() }).unwrap_or_default());
                        ui.label(r.map(|r| if r.k > 0.0 { format!("{:.1}", r.k) } else { "-".into() }).unwrap_or_default());
                        ui.label(r.map(|r| r.kind.clone()).unwrap_or_default());
                        ui.horizontal(|ui| {
                            if i + 1 < n && ui.small_button("+").clicked() {
                                ins = Some(i);
                            }
                            if n > 2 && ui.small_button("x").clicked() {
                                del = Some(i);
                            }
                        });
                        ui.end_row();
                    }
                });
            });
            if let Some(i) = del {
                pvis.remove(i);
            }
            if let Some(i) = ins {
                let st = (pvis[i].station + pvis[i + 1].station) / 2.0;
                let z = (pvis[i].elevation + pvis[i + 1].elevation) / 2.0;
                pvis.insert(i + 1, Pvi { station: st, elevation: z, curve_length: 0.0 });
            }
            pvis.sort_by(|a, b| a.station.partial_cmp(&b.station).unwrap());
        }
        let speed = app.doc.alignment(aid).map(|a| a.design_speed).unwrap_or(40.0);
        let checks = p.check(speed, app.dialogs.profile.max_grade);
        if checks.is_empty() {
            ui.label(RichText::new(format!("OK: Cumple K mínimos para {:.0} km/h y pendiente máxima", speed)).color(theme::ACCENT));
        }
        for w in checks {
            ui.label(RichText::new(w).color(theme::WARN));
        }
        if ui.button("Informe de PVI").clicked() {
            app.dialogs.report = Some((format!("PVI — {}", p.name), p.pvi_report()));
        }
        if p != before {
            cp(app, ui, &format!("prof{}", pid));
            if let Some(x) = app.doc.profiles.iter_mut().find(|x| x.id == pid) {
                *x = p;
            }
            app.changed();
        }
    });
    if !open {
        app.dialogs.profile.open = false;
    }
}

fn sub_editor(ui: &mut egui::Ui, s: &mut Subassembly, id: String) -> bool {
    let mut ch = false;
    ui.push_id(id, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(s.kind_name()).strong());
            let pct = |ui: &mut egui::Ui, v: &mut f64| {
                let mut p = *v * 100.0;
                let c = ui.add(egui::DragValue::new(&mut p).speed(0.1).suffix(" %").max_decimals(2)).changed();
                if c {
                    *v = p / 100.0;
                }
                c
            };
            match s {
                Subassembly::Lane { width, slope, pave_depth } => {
                    ui.label("ancho");
                    ch |= num(ui, width, 0.05, 2);
                    ui.label("pend.");
                    ch |= pct(ui, slope);
                    ui.label("pavimento");
                    ch |= num(ui, pave_depth, 0.01, 2);
                }
                Subassembly::Shoulder { width, slope } | Subassembly::Sidewalk { width, slope } => {
                    ui.label("ancho");
                    ch |= num(ui, width, 0.05, 2);
                    ui.label("pend.");
                    ch |= pct(ui, slope);
                }
                Subassembly::Curb { height, width } => {
                    ui.label("altura");
                    ch |= num(ui, height, 0.01, 2);
                    ui.label("ancho");
                    ch |= num(ui, width, 0.01, 2);
                }
                Subassembly::Ditch { fore_slope, depth, bottom, back_slope, only_in_cut } => {
                    ui.label("talud int. H:1");
                    ch |= num(ui, fore_slope, 0.1, 2);
                    ui.label("prof.");
                    ch |= num(ui, depth, 0.05, 2);
                    ui.label("fondo");
                    ch |= num(ui, bottom, 0.05, 2);
                    ui.label("talud ext. H:1");
                    ch |= num(ui, back_slope, 0.1, 2);
                    ch |= ui.checkbox(only_in_cut, "solo en corte").changed();
                }
                Subassembly::Daylight { cut_slope, fill_slope, max_width } => {
                    ui.label("corte H:1");
                    ch |= num(ui, cut_slope, 0.05, 2);
                    ui.label("relleno H:1");
                    ch |= num(ui, fill_slope, 0.05, 2);
                    ui.label("ancho máx.");
                    ch |= num(ui, max_width, 1.0, 0);
                }
            }
        });
    });
    ch
}

fn assembly_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.assembly.open;
    win("Ensamblaje (sección típica)").open(&mut open).default_width(640.0).show(ctx, |ui| {
        let mut sel = app.dialogs.assembly.assembly.filter(|a| app.doc.assemblies.iter().any(|x| x.id == *a)).or(app.doc.assemblies.first().map(|a| a.id));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("asm").selected_text(sel.and_then(|s| app.doc.assemblies.iter().find(|a| a.id == s)).map(|a| a.name.clone()).unwrap_or_default()).show_ui(ui, |ui| {
                for a in &app.doc.assemblies {
                    ui.selectable_value(&mut sel, Some(a.id), &a.name);
                }
            });
            if ui.button("Nuevo (rural)").clicked() {
                app.checkpoint();
                let id = app.doc.new_id();
                let mut a = cota_core::corridor::Assembly::rural(id);
                a.name = format!("Ensamblaje {}", app.doc.assemblies.len() + 1);
                app.doc.assemblies.push(a);
                sel = Some(id);
                app.changed();
            }
            if ui.button("Nuevo (urbano)").clicked() {
                app.checkpoint();
                let id = app.doc.new_id();
                let mut a = cota_core::corridor::Assembly::urban(id);
                a.name = format!("Ensamblaje {}", app.doc.assemblies.len() + 1);
                app.doc.assemblies.push(a);
                sel = Some(id);
                app.changed();
            }
        });
        app.dialogs.assembly.assembly = sel;
        let Some(aid) = sel else { return };
        let Some(mut a) = app.doc.assemblies.iter().find(|x| x.id == aid).cloned() else { return };
        let before = a.clone();
        ui.horizontal(|ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut a.name);
            if ui.button("Copiar derecha → izquierda").clicked() {
                a.left = a.right.clone();
            }
        });
        for (side_name, is_left) in [("Lado izquierdo", true), ("Lado derecho", false)] {
            ui.separator();
            ui.label(RichText::new(side_name).strong());
            let list = if is_left { &mut a.left } else { &mut a.right };
            let mut del = None;
            let mut up = None;
            for (i, s) in list.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if ui.small_button("^").clicked() && i > 0 {
                        up = Some(i);
                    }
                    if ui.small_button("x").clicked() {
                        del = Some(i);
                    }
                    sub_editor(ui, s, format!("{}{}", side_name, i));
                });
            }
            if let Some(i) = del {
                list.remove(i);
            }
            if let Some(i) = up {
                list.swap(i, i - 1);
            }
            ui.horizontal(|ui| {
                ui.label("Agregar:");
                for s in Subassembly::catalog() {
                    if ui.small_button(s.kind_name()).clicked() {
                        list.push(s);
                    }
                }
            });
        }
        // vista previa
        ui.separator();
        let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), 150.0), egui::Sense::hover());
        let r = resp.rect;
        painter.rect_filled(r, 4.0, theme::BG_CANVAS);
        let g = |off: f64| Some(-1.5 + 0.12 * off);
        let (rp, _) = cota_core::corridor::build_side(&a.right, 0.0, 1.0, &g, "D");
        let (lp, _) = cota_core::corridor::build_side(&a.left, 0.0, -1.0, &g, "I");
        let mut pts: Vec<(f64, f64)> = lp.iter().rev().map(|p| (p.off, p.z)).collect();
        pts.push((0.0, 0.0));
        pts.extend(rp.iter().map(|p| (p.off, p.z)));
        let wmax = pts.iter().map(|p| p.0.abs()).fold(5.0, f64::max) * 1.1;
        let sc = (r.width() as f64 / (2.0 * wmax)).min(r.height() as f64 / 8.0);
        let tp = |p: (f64, f64)| egui::pos2(r.center().x + (p.0 * sc) as f32, r.center().y - (p.1 * sc) as f32);
        let gl: Vec<egui::Pos2> = (-20..=20).map(|k| k as f64 * wmax / 20.0).map(|o| tp((o, g(o).unwrap()))).collect();
        painter.add(Shape::line(gl, Stroke::new(1.0, Color32::from_rgb(90, 200, 90))));
        painter.add(Shape::line(pts.iter().map(|p| tp(*p)).collect(), Stroke::new(2.0, theme::ERROR)));
        painter.line_segment([tp((0.0, -3.0)), tp((0.0, 2.0))], Stroke::new(0.5, theme::MUTED));
        painter.text(r.left_top() + egui::vec2(6.0, 4.0), egui::Align2::LEFT_TOP, "Vista previa sobre terreno inclinado (verde)", egui::FontId::proportional(11.0), theme::MUTED);
        if a != before {
            cp(app, ui, &format!("asm{}", aid));
            if let Some(x) = app.doc.assemblies.iter_mut().find(|x| x.id == aid) {
                *x = a;
            }
            let cids: Vec<u64> = app.doc.corridors.iter().filter(|c| c.assembly_id == aid).map(|c| c.id).collect();
            for c in cids {
                app.doc.rebuild_corridor(c);
            }
            app.changed();
        }
    });
    if !open {
        app.dialogs.assembly.open = false;
    }
}

fn corridor_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.corridor.open;
    win("Corredores").open(&mut open).default_width(520.0).show(ctx, |ui| {
        ui.label(RichText::new("Nuevo corredor").strong());
        if app.dialogs.corridor.frequency == 0.0 {
            app.dialogs.corridor.frequency = 10.0;
            app.dialogs.corridor.name = "Corredor".into();
        }
        let mut al = app.dialogs.corridor.alignment;
        let mut prof = app.dialogs.corridor.profile;
        let mut asm = app.dialogs.corridor.assembly.or(app.doc.assemblies.first().map(|a| a.id));
        let mut tgt = app.dialogs.corridor.target.or(app.doc.surfaces.first().map(|s| s.id));
        egui::Grid::new("cg").num_columns(2).show(ui, |ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut app.dialogs.corridor.name);
            ui.end_row();
            ui.label("Alineamiento");
            alignment_combo(ui, app, "c_a", &mut al);
            ui.end_row();
            ui.label("Rasante");
            let lays: Vec<(u64, String)> = app.doc.profiles.iter().filter(|p| Some(p.alignment_id) == al && matches!(p.kind, ProfileKind::Layout { .. })).map(|p| (p.id, p.name.clone())).collect();
            if prof.map(|p| !lays.iter().any(|l| l.0 == p)).unwrap_or(true) {
                prof = lays.first().map(|l| l.0);
            }
            egui::ComboBox::from_id_salt("c_p").selected_text(lays.iter().find(|l| Some(l.0) == prof).map(|l| l.1.clone()).unwrap_or("(cree una rasante)".into())).show_ui(ui, |ui| {
                for (id, n) in &lays {
                    ui.selectable_value(&mut prof, Some(*id), n);
                }
            });
            ui.end_row();
            ui.label("Ensamblaje");
            egui::ComboBox::from_id_salt("c_as").selected_text(asm.and_then(|s| app.doc.assemblies.iter().find(|a| a.id == s)).map(|a| a.name.clone()).unwrap_or_default()).show_ui(ui, |ui| {
                for a in &app.doc.assemblies {
                    ui.selectable_value(&mut asm, Some(a.id), &a.name);
                }
            });
            ui.end_row();
            ui.label("Superficie objetivo (taludes)");
            surface_combo(ui, app, "c_t", &mut tgt, true);
            ui.end_row();
            ui.label("Frecuencia (m)");
            num(ui, &mut app.dialogs.corridor.frequency, 1.0, 1);
            ui.end_row();
        });
        app.dialogs.corridor.alignment = al;
        app.dialogs.corridor.profile = prof;
        app.dialogs.corridor.assembly = asm;
        app.dialogs.corridor.target = tgt;
        if ui.add_enabled(al.is_some() && prof.is_some() && asm.is_some(), egui::Button::new(RichText::new("Crear corredor").strong())).clicked() {
            app.checkpoint();
            let name = app.dialogs.corridor.name.clone();
            let f = app.dialogs.corridor.frequency;
            if let Some(id) = app.doc.create_corridor(&name, al.unwrap(), prof.unwrap(), asm.unwrap(), tgt, f) {
                app.dialogs.corridor.corridor = Some(id);
                let n = app.doc.corridors.iter().find(|c| c.id == id).map(|c| (c.sections.len(), c.warnings.clone())).unwrap();
                app.info(format!("Corredor «{}» creado con {} secciones", name, n.0));
                for w in n.1.iter().take(5) {
                    app.warn(w.clone());
                }
            }
            app.changed();
        }
        ui.separator();
        ui.label(RichText::new("Corredores existentes").strong());
        let list: Vec<(u64, String, usize)> = app.doc.corridors.iter().map(|c| (c.id, c.name.clone(), c.sections.len())).collect();
        for (id, name, n) in list {
            ui.horizontal(|ui| {
                ui.label(format!("{} ({} secciones)", name, n));
                if ui.button("Reconstruir").clicked() {
                    app.checkpoint();
                    for w in app.doc.rebuild_corridor(id).into_iter().take(5) {
                        app.warn(w);
                    }
                    app.changed();
                }
                if ui.button("Superficie de rasante").clicked() {
                    app.checkpoint();
                    if let Some(s) = app.doc.corridor_surface(id) {
                        app.info(format!("Superficie «{}» creada", app.doc.surface(s).map(|s| s.name.clone()).unwrap_or_default()));
                    }
                    app.changed();
                }
                if ui.button("Secciones…").clicked() {
                    app.dialogs.sections.corridor = Some(id);
                    app.dialogs.sections.alignment = app.doc.corridors.iter().find(|c| c.id == id).map(|c| c.alignment_id);
                    app.dialogs.sections.open = true;
                }
            });
            if let Some(c) = app.doc.corridors.iter().find(|c| c.id == id).cloned() {
                let mut freq = c.frequency;
                let (mut s0, mut s1) = (c.start, c.end);
                ui.horizontal(|ui| {
                    ui.label("Frecuencia");
                    let a = num(ui, &mut freq, 1.0, 1);
                    ui.label("Desde");
                    let b = num(ui, &mut s0, 1.0, 1);
                    ui.label("Hasta");
                    let d = num(ui, &mut s1, 1.0, 1);
                    if a || b || d {
                        cp(app, ui, &format!("cor{}", id));
                        if let Some(x) = app.doc.corridors.iter_mut().find(|x| x.id == id) {
                            x.frequency = freq.max(1.0);
                            x.start = s0;
                            x.end = s1;
                        }
                        app.doc.rebuild_corridor(id);
                        app.changed();
                    }
                });
                let mut on = c.superelevation.is_some();
                if ui.checkbox(&mut on, "Peralte en las curvas").on_hover_text("Gira los carriles alrededor del eje según la velocidad y el peralte máximo del alineamiento").changed() {
                    app.checkpoint();
                    let (crown, lane) = app.lane_of(c.assembly_id);
                    let se = if on { app.doc.alignment(c.alignment_id).map(|a| cota_core::peralte::Superelevation::compute(a, crown, lane)) } else { None };
                    if let Some(x) = app.doc.corridors.iter_mut().find(|x| x.id == id) {
                        x.superelevation = se;
                    }
                    app.doc.rebuild_corridor(id);
                    app.doc.refresh_alignment(c.alignment_id);
                    app.changed();
                }
                if let Some(mut se) = c.superelevation.clone() {
                    let old = se.clone();
                    egui::Grid::new(("se", id)).striped(true).num_columns(5).show(ui, |ui| {
                        for h in ["Curva", "Giro", "Radio", "e (%)", "Peralte pleno entre"] {
                            ui.label(RichText::new(h).strong().size(11.5));
                        }
                        ui.end_row();
                        for k in &mut se.curves {
                            ui.label(format!("PI {}", k.pi_index));
                            ui.label(if k.rot > 0.0 { "Izquierda" } else { "Derecha" });
                            ui.label(format!("{:.1}", k.radius));
                            let mut e = k.e * 100.0;
                            if ui.add(egui::DragValue::new(&mut e).speed(0.1).fixed_decimals(1).range(0.0..=15.0)).changed() {
                                k.e = e / 100.0;
                            }
                            ui.label(format!("{} y {}", station_text(k.full_in), station_text(k.full_out)));
                            ui.end_row();
                        }
                    });
                    if se != old {
                        cp(app, ui, &format!("se{}", id));
                        if let Some(x) = app.doc.corridors.iter_mut().find(|x| x.id == id) {
                            x.superelevation = Some(se);
                        }
                        app.doc.rebuild_corridor(id);
                        app.changed();
                    }
                    if ui.small_button("Informe de peralte").clicked() {
                        if let (Some(a), Some(x)) = (app.doc.alignment(c.alignment_id), app.doc.corridors.iter().find(|x| x.id == id).and_then(|x| x.superelevation.clone())) {
                            app.dialogs.report = Some((format!("Peralte — {}", c.name), x.report(a)));
                        }
                    }
                }
                for w in c.warnings.iter().take(4) {
                    ui.label(RichText::new(w).color(theme::WARN).size(11.0));
                }
            }
        }
    });
    if !open {
        app.dialogs.corridor.open = false;
    }
}

fn sections_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.sections.open;
    win("Secciones transversales y volúmenes").open(&mut open).default_width(700.0).show(ctx, |ui| {
        if app.dialogs.sections.interval == 0.0 {
            app.dialogs.sections.interval = 20.0;
            app.dialogs.sections.left = 25.0;
            app.dialogs.sections.right = 25.0;
        }
        ui.label(RichText::new("Nuevo grupo de líneas de muestreo").strong());
        let mut al = app.dialogs.sections.alignment;
        let mut gr = app.dialogs.sections.ground.or(app.doc.surfaces.first().map(|s| s.id));
        let mut co = app.dialogs.sections.corridor;
        egui::Grid::new("sg").num_columns(4).show(ui, |ui| {
            ui.label("Alineamiento");
            alignment_combo(ui, app, "s_a", &mut al);
            ui.label("Terreno");
            surface_combo(ui, app, "s_g", &mut gr, true);
            ui.end_row();
            ui.label("Corredor");
            egui::ComboBox::from_id_salt("s_c").selected_text(co.and_then(|c| app.doc.corridors.iter().find(|x| x.id == c)).map(|c| c.name.clone()).unwrap_or("(ninguno)".into())).show_ui(ui, |ui| {
                ui.selectable_value(&mut co, None, "(ninguno)");
                for c in app.doc.corridors.iter().filter(|c| Some(c.alignment_id) == al) {
                    ui.selectable_value(&mut co, Some(c.id), &c.name);
                }
            });
            ui.label("Intervalo (m)");
            num(ui, &mut app.dialogs.sections.interval, 1.0, 1);
            ui.end_row();
            ui.label("Ancho izq. (m)");
            num(ui, &mut app.dialogs.sections.left, 1.0, 1);
            ui.label("Ancho der. (m)");
            num(ui, &mut app.dialogs.sections.right, 1.0, 1);
            ui.end_row();
        });
        app.dialogs.sections.alignment = al;
        app.dialogs.sections.ground = gr;
        app.dialogs.sections.corridor = co;
        if ui.add_enabled(al.is_some(), egui::Button::new(RichText::new("Crear secciones").strong())).clicked() {
            app.checkpoint();
            let d = &app.dialogs.sections;
            let (iv, l, r) = (d.interval, d.left, d.right);
            if let Some(id) = app.doc.create_sample_group(al.unwrap(), gr, co, iv, l, r) {
                app.dialogs.sections.group = Some(id);
            }
            app.changed();
        }
        ui.separator();
        let groups: Vec<(u64, String)> = app.doc.sample_groups.iter().map(|g| (g.id, g.name.clone())).collect();
        if groups.is_empty() {
            return;
        }
        let mut gsel = app.dialogs.sections.group.filter(|g| groups.iter().any(|x| x.0 == *g)).or(groups.first().map(|g| g.0));
        egui::ComboBox::from_label("Grupo de secciones").selected_text(groups.iter().find(|g| Some(g.0) == gsel).map(|g| g.1.clone()).unwrap_or_default()).show_ui(ui, |ui| {
            for (id, n) in &groups {
                ui.selectable_value(&mut gsel, Some(*id), n);
            }
        });
        app.dialogs.sections.group = gsel;
        let Some(gid) = gsel else { return };
        let Some(g) = app.doc.sample_groups.iter().find(|g| g.id == gid).cloned() else { return };
        let (mut ff, mut cf) = (g.fill_factor, g.cut_factor);
        ui.horizontal(|ui| {
            ui.label("Factor de relleno (compactación)");
            let a = num(ui, &mut ff, 0.01, 2);
            ui.label("Factor de corte");
            let b = num(ui, &mut cf, 0.01, 2);
            if a || b {
                cp(app, ui, &format!("sg{}", gid));
                if let Some(x) = app.doc.sample_groups.iter_mut().find(|x| x.id == gid) {
                    x.fill_factor = ff;
                    x.cut_factor = cf;
                }
                app.changed();
            }
            if ui.button("Recalcular").clicked() {
                app.checkpoint();
                app.doc.rebuild_sample_group(gid);
                app.changed();
            }
            if ui.button("Ubicar vistas de sección").clicked() {
                app.set_tool(Tool::PlaceSectionViews(gid));
            }
            if ui.button("Informe CSV").clicked() {
                app.dialogs.report = Some((format!("Volúmenes — {}", g.name), g.volume_report()));
            }
        });
        let vols = g.volumes();
        if let Some(last) = vols.last() {
            ui.label(RichText::new(format!("TOTAL: corte {:.2} m³   relleno {:.2} m³   relleno compactado ×{:.2} = {:.2} m³   balance {:.2} m³", last.cum_cut, last.cum_fill, g.fill_factor, last.cum_fill * g.fill_factor, last.mass)).color(theme::ACCENT).strong());
        }
        // diagrama de masas
        let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), 140.0), egui::Sense::hover());
        let r = resp.rect;
        painter.rect_filled(r, 4.0, theme::BG_CANVAS);
        if vols.len() >= 2 {
            let s0 = vols[0].station;
            let s1 = vols[vols.len() - 1].station;
            let mlo = vols.iter().map(|v| v.mass).fold(0.0, f64::min);
            let mhi = vols.iter().map(|v| v.mass).fold(0.0, f64::max);
            let span = (mhi - mlo).max(1.0);
            let tx = |s: f64| r.left() + 50.0 + ((s - s0) / (s1 - s0).max(1e-9)) as f32 * (r.width() - 60.0);
            let ty = |m: f64| r.bottom() - 10.0 - ((m - mlo) / span) as f32 * (r.height() - 25.0);
            painter.line_segment([egui::pos2(tx(s0), ty(0.0)), egui::pos2(tx(s1), ty(0.0))], Stroke::new(0.8, theme::MUTED));
            painter.add(Shape::line(vols.iter().map(|v| egui::pos2(tx(v.station), ty(v.mass))).collect(), Stroke::new(2.0, theme::WARN)));
            painter.text(r.left_top() + egui::vec2(6.0, 4.0), egui::Align2::LEFT_TOP, format!("Diagrama de masas (m³): {:.0} … {:.0}", mlo, mhi), egui::FontId::proportional(11.0), theme::MUTED);
        }
        egui::ScrollArea::vertical().max_height(220.0).id_salt("vols").show(ui, |ui| {
            egui::Grid::new("vg").striped(true).num_columns(7).show(ui, |ui| {
                for h in ["Abscisa", "A. corte", "A. relleno", "V. corte", "V. relleno", "Acum. corte", "Acum. relleno"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for v in &vols {
                    ui.label(station_text(v.station));
                    ui.label(format!("{:.2}", v.cut_area));
                    ui.label(format!("{:.2}", v.fill_area));
                    ui.label(format!("{:.2}", v.cut_vol));
                    ui.label(format!("{:.2}", v.fill_vol));
                    ui.label(format!("{:.2}", v.cum_cut));
                    ui.label(format!("{:.2}", v.cum_fill));
                    ui.end_row();
                }
            });
        });
    });
    if !open {
        app.dialogs.sections.open = false;
    }
}

fn network_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.network.open;
    win("Red por gravedad (alcantarillado)").open(&mut open).default_width(760.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Nueva red sanitaria").clicked() {
                let id = app.new_gravity_network(NetworkKind::Sanitary);
                app.dialogs.network.network = Some(id);
            }
            if ui.button("Nueva red pluvial").clicked() {
                let id = app.new_gravity_network(NetworkKind::Storm);
                app.dialogs.network.network = Some(id);
            }
        });
        let nets: Vec<(u64, String)> = app.doc.pipe_networks.iter().map(|n| (n.id, n.name.clone())).collect();
        if nets.is_empty() {
            ui.label("Cree una red para empezar.");
            return;
        }
        let mut sel = app.dialogs.network.network.filter(|n| nets.iter().any(|x| x.0 == *n)).or(nets.first().map(|n| n.0));
        egui::ComboBox::from_label("Red").selected_text(nets.iter().find(|n| Some(n.0) == sel).map(|n| n.1.clone()).unwrap_or_default()).show_ui(ui, |ui| {
            for (id, n) in &nets {
                ui.selectable_value(&mut sel, Some(*id), n);
            }
        });
        app.dialogs.network.network = sel;
        let Some(nid) = sel else { return };
        let Some(mut net) = app.doc.pipe_networks.iter().find(|n| n.id == nid).cloned() else { return };
        let before = net.clone();
        ui.horizontal(|ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut net.name);
            ui.label("Superficie");
            let mut s = net.surface_id;
            surface_combo(ui, app, "n_s", &mut s, true);
            net.surface_id = s;
        });
        ui.horizontal(|ui| {
            ui.label("Trazar:");
            egui::ComboBox::from_id_salt("n_kind").selected_text(app.structure_kind.label()).show_ui(ui, |ui| {
                for k in [StructureKind::Manhole, StructureKind::Inlet, StructureKind::Junction, StructureKind::Outfall] {
                    ui.selectable_value(&mut app.structure_kind, k, k.label());
                }
            });
            egui::ComboBox::from_id_salt("n_d").selected_text(format!("Ø {:.0} mm", app.pipe_diameter * 1000.0)).show_ui(ui, |ui| {
                for d in COMMERCIAL_DIAMETERS {
                    ui.selectable_value(&mut app.pipe_diameter, d, format!("{:.0} mm", d * 1000.0));
                }
            });
            if ui.button(RichText::new("+ Trazar en el dibujo").strong()).clicked() {
                app.set_tool(Tool::Structure { net: nid, last: None });
            }
        });
        egui::CollapsingHeader::new("Reglas de diseño (RAS 0330, editables)").default_open(false).show(ui, |ui| {
            let r = &mut net.rules;
            egui::Grid::new("rules").num_columns(4).show(ui, |ui| {
                ui.label("Cobertura mín. (m)");
                num(ui, &mut r.min_cover, 0.05, 2);
                ui.label("Cobertura máx. (m)");
                num(ui, &mut r.max_cover, 0.1, 2);
                ui.end_row();
                ui.label("Pendiente mín. (%)");
                let mut a = r.min_slope * 100.0;
                if num(ui, &mut a, 0.05, 2) {
                    r.min_slope = a / 100.0;
                }
                ui.label("Pendiente máx. (%)");
                let mut b = r.max_slope * 100.0;
                if num(ui, &mut b, 0.5, 2) {
                    r.max_slope = b / 100.0;
                }
                ui.end_row();
                ui.label("Diámetro mín. (m)");
                num(ui, &mut r.min_diameter, 0.01, 3);
                ui.label("Caída en pozo (m)");
                num(ui, &mut r.drop_in_structure, 0.01, 2);
                ui.end_row();
                ui.label("Velocidad mín. (m/s)");
                num(ui, &mut r.min_velocity, 0.05, 2);
                ui.label("Velocidad máx. (m/s)");
                num(ui, &mut r.max_velocity, 0.1, 2);
                ui.end_row();
                ui.label("y/D máx.");
                num(ui, &mut r.max_depth_ratio, 0.01, 2);
                ui.label("Intensidad lluvia (mm/h)");
                num(ui, &mut r.rain_intensity, 1.0, 1);
                ui.end_row();
            });
        });
        ui.horizontal(|ui| {
            if ui.button("Cotas de tapa desde superficie + bateas automáticas").clicked() {
                if let Some(t) = net.surface_id.and_then(|s| app.doc.surface(s)).map(|s| s.tin.clone()) {
                    net.rims_from_surface(&t);
                }
                for p in &mut net.pipes {
                    p.inverts_locked = false;
                }
                net.auto_inverts();
            }
            if ui.button("Dimensionar diámetros").clicked() {
                net.size_pipes(&COMMERCIAL_DIAMETERS);
            }
            if ui.button("Informe hidráulico").clicked() {
                app.dialogs.report = Some((format!("Red {}", net.name), net.report()));
            }
        });
        let res = net.analyze();
        let bad = res.iter().filter(|r| !r.issues.is_empty()).count();
        ui.label(if bad == 0 { RichText::new(format!("OK: Los {} tubos cumplen las reglas", res.len())).color(theme::OK) } else { RichText::new(format!("Atención: {} de {} tubos no cumplen (ver tabla)", bad, res.len())).color(theme::WARN) });
        egui::ScrollArea::vertical().max_height(260.0).id_salt("ntab").show(ui, |ui| {
            egui::Grid::new("pipes_t").striped(true).num_columns(10).show(ui, |ui| {
                for h in ["Tubo", "De → a", "L (m)", "Ø mm", "Batea ini.", "Batea fin", "S %", "Q L/s", "y/D", "Estado"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (p, r) in net.pipes.iter().zip(res.iter()) {
                    let nm = |id| net.structure(id).map(|s| s.name.clone()).unwrap_or_default();
                    ui.label(&p.name);
                    ui.label(format!("{} → {}", nm(p.from), nm(p.to)));
                    ui.label(format!("{:.2}", r.length));
                    ui.label(format!("{:.0}", p.diameter * 1000.0));
                    ui.label(format!("{:.3}", p.inv_start));
                    ui.label(format!("{:.3}", p.inv_end));
                    ui.label(format!("{:.2}", r.slope * 100.0));
                    ui.label(format!("{:.2}", r.q_design));
                    ui.label(format!("{:.2}", r.depth_ratio));
                    if r.issues.is_empty() {
                        ui.label(RichText::new("Cumple").color(theme::OK));
                    } else {
                        ui.label(RichText::new("No cumple").color(theme::ERROR)).on_hover_text(r.issues.join("\n"));
                    }
                    ui.end_row();
                }
            });
        });
        ui.horizontal(|ui| {
            if ui.button("Invertir sentido del tubo seleccionado").clicked() {
                for o in &app.selection {
                    if let ObjRef::Pipe(n, p) = o {
                        if *n == nid {
                            if let Some(x) = net.pipes.iter_mut().find(|x| x.id == *p) {
                                std::mem::swap(&mut x.from, &mut x.to);
                                x.inverts_locked = false;
                            }
                        }
                    }
                }
                net.auto_inverts();
            }
        });
        if net != before {
            cp(app, ui, &format!("net{}", nid));
            if let Some(x) = app.doc.pipe_networks.iter_mut().find(|x| x.id == nid) {
                *x = net;
            }
            app.changed();
        }
    });
    if !open {
        app.dialogs.network.open = false;
    }
}

fn pressure_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.pressure.open;
    win("Red a presión (acueducto)").open(&mut open).default_width(680.0).show(ctx, |ui| {
        if ui.button("Nueva red a presión").clicked() {
            let id = app.new_pressure_network();
            app.dialogs.pressure.network = Some(id);
        }
        let nets: Vec<(u64, String)> = app.doc.pressure_networks.iter().map(|n| (n.id, n.name.clone())).collect();
        if nets.is_empty() {
            return;
        }
        let mut sel = app.dialogs.pressure.network.filter(|n| nets.iter().any(|x| x.0 == *n)).or(nets.first().map(|n| n.0));
        egui::ComboBox::from_label("Red").selected_text(nets.iter().find(|n| Some(n.0) == sel).map(|n| n.1.clone()).unwrap_or_default()).show_ui(ui, |ui| {
            for (id, n) in &nets {
                ui.selectable_value(&mut sel, Some(*id), n);
            }
        });
        app.dialogs.pressure.network = sel;
        let Some(nid) = sel else { return };
        let Some(mut net) = app.doc.pressure_networks.iter().find(|n| n.id == nid).cloned() else { return };
        let before = net.clone();
        egui::Grid::new("pg").num_columns(4).show(ui, |ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut net.name);
            ui.label("Superficie");
            let mut s = net.surface_id;
            surface_combo(ui, app, "pn_s", &mut s, true);
            net.surface_id = s;
            ui.end_row();
            ui.label("Cobertura (m)");
            num(ui, &mut net.cover, 0.05, 2);
            ui.label("Presión mín./máx. (m.c.a.)");
            ui.horizontal(|ui| {
                num(ui, &mut net.min_pressure, 1.0, 1);
                num(ui, &mut net.max_pressure, 1.0, 1);
            });
            ui.end_row();
        });
        ui.horizontal(|ui| {
            ui.label("Trazar:");
            egui::ComboBox::from_id_salt("pn_kind").selected_text(app.fitting_kind.label()).show_ui(ui, |ui| {
                for k in FittingKind::ALL {
                    ui.selectable_value(&mut app.fitting_kind, k, k.label());
                }
            });
            ui.label("Ø (m)");
            num(ui, &mut app.pipe_diameter, 0.005, 3);
            if ui.button(RichText::new("+ Trazar en el dibujo").strong()).clicked() {
                app.set_tool(Tool::PressureNode { net: nid, last: None });
            }
            if ui.button("Cotas desde superficie").clicked() {
                if let Some(t) = net.surface_id.and_then(|s| app.doc.surface(s)).map(|s| s.tin.clone()) {
                    net.grounds_from_surface(&t);
                }
            }
            if ui.button("Informe").clicked() {
                app.dialogs.report = Some((format!("Red a presión {}", net.name), net.report()));
            }
        });
        let res = net.analyze();
        for i in res.issues.iter().take(8) {
            ui.label(RichText::new(i).color(theme::WARN));
        }
        if let Some(t) = net.surface_id.and_then(|s| app.doc.surface(s)) {
            for w in net.check_cover(&t.tin).iter().take(5) {
                ui.label(RichText::new(w).color(theme::WARN));
            }
        }
        egui::ScrollArea::vertical().max_height(240.0).id_salt("pnt").show(ui, |ui| {
            egui::Grid::new("pnodes").striped(true).num_columns(6).show(ui, |ui| {
                for h in ["Nudo", "Tipo", "Terreno", "Demanda / H", "Piezom.", "Presión"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for n in &mut net.nodes {
                    ui.label(&n.name);
                    ui.label(n.kind.label());
                    ui.label(format!("{:.2}", n.ground));
                    if n.kind == FittingKind::Source {
                        num(ui, &mut n.head, 0.5, 2);
                    } else {
                        num(ui, &mut n.demand, 0.05, 2);
                    }
                    let np = res.node_pressure.iter().find(|x| x.0 == n.id);
                    ui.label(np.map(|x| format!("{:.2}", x.1)).unwrap_or_default());
                    ui.label(np.map(|x| format!("{:.2}", x.2)).unwrap_or_default());
                    ui.end_row();
                }
            });
        });
        if net != before {
            cp(app, ui, &format!("pnet{}", nid));
            if let Some(x) = app.doc.pressure_networks.iter_mut().find(|x| x.id == nid) {
                *x = net;
            }
            app.changed();
        }
    });
    if !open {
        app.dialogs.pressure.open = false;
    }
}

fn layout_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.layout.open;
    win("Presentaciones y planos PDF").open(&mut open).default_width(720.0).show(ctx, |ui| {
        if app.dialogs.layout.scale == 0.0 {
            app.dialogs.layout.scale = 500.0;
            app.dialogs.layout.paper = 1;
            app.dialogs.layout.name = "Planta".into();
        }
        ui.label(RichText::new("Nueva presentación (centrada en la vista actual)").strong());
        ui.horizontal(|ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut app.dialogs.layout.name);
            egui::ComboBox::from_id_salt("paper").selected_text(cota_core::project::PAPERS[app.dialogs.layout.paper].0).show_ui(ui, |ui| {
                for (i, p) in cota_core::project::PAPERS.iter().enumerate() {
                    ui.selectable_value(&mut app.dialogs.layout.paper, i, p.0);
                }
            });
            ui.label("Escala 1:");
            num(ui, &mut app.dialogs.layout.scale, 50.0, 0);
            if ui.button(RichText::new("Crear").strong()).clicked() {
                app.checkpoint();
                let (n, p, s) = (app.dialogs.layout.name.clone(), app.dialogs.layout.paper, app.dialogs.layout.scale);
                let id = app.doc.create_layout(&n, p, s, app.view.center);
                app.dialogs.layout.layout = Some(id);
                app.changed();
            }
        });
        ui.separator();
        let lays: Vec<(u64, String)> = app.doc.layouts.iter().map(|l| (l.id, l.name.clone())).collect();
        if lays.is_empty() {
            return;
        }
        let mut sel = app.dialogs.layout.layout.filter(|l| lays.iter().any(|x| x.0 == *l)).or(lays.first().map(|l| l.0));
        ui.horizontal(|ui| {
            egui::ComboBox::from_label("Presentación").selected_text(lays.iter().find(|l| Some(l.0) == sel).map(|l| l.1.clone()).unwrap_or_default()).show_ui(ui, |ui| {
                for (id, n) in &lays {
                    ui.selectable_value(&mut sel, Some(*id), n);
                }
            });
            if ui.button("Exportar esta a PDF").clicked() {
                if let Some(id) = sel {
                    let b = app.doc.export_pdf(&[id]);
                    let n = format!("{}.pdf", lays.iter().find(|l| l.0 == id).map(|l| l.1.clone()).unwrap_or_default());
                    app.save_bytes(&n, ("PDF", "pdf"), &b);
                }
            }
            if ui.button("Exportar todas (un PDF)").clicked() {
                let ids: Vec<u64> = lays.iter().map(|l| l.0).collect();
                let b = app.doc.export_pdf(&ids);
                let n = format!("{} - planos.pdf", app.doc.name);
                app.save_bytes(&n, ("PDF", "pdf"), &b);
            }
            if ui.button("Borrar").clicked() {
                if let Some(id) = sel {
                    app.checkpoint();
                    app.doc.layouts.retain(|l| l.id != id);
                    app.changed();
                    sel = None;
                }
            }
        });
        app.dialogs.layout.layout = sel;
        let Some(lid) = sel else { return };
        let Some(mut l) = app.doc.layouts.iter().find(|l| l.id == lid).cloned() else { return };
        let before = l.clone();
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            egui::Grid::new("tb").num_columns(2).show(ui, |ui| {
                ui.label("Nombre");
                ui.text_edit_singleline(&mut l.name);
                ui.end_row();
                ui.label("Escala 1:");
                num(ui, &mut l.scale, 50.0, 0);
                ui.end_row();
                ui.label("Centro E / N");
                ui.horizontal(|ui| {
                    num(ui, &mut l.center.x, 1.0, 1);
                    num(ui, &mut l.center.y, 1.0, 1);
                });
                ui.end_row();
                for (k, v) in [
                    ("Empresa", &mut l.title.company),
                    ("Proyecto", &mut l.title.project),
                    ("Contenido", &mut l.title.sheet_title),
                    ("Localización", &mut l.title.location),
                    ("Dibujó", &mut l.title.drawn),
                    ("Revisó", &mut l.title.checked),
                    ("Fecha", &mut l.title.date),
                    ("Plano N.º", &mut l.title.sheet_number),
                ] {
                    ui.label(k);
                    ui.text_edit_singleline(v);
                    ui.end_row();
                }
            });
            ui.label("Notas");
            ui.text_edit_multiline(&mut l.title.notes);
            ui.label(RichText::new("Ventanas adicionales (detalles, perfiles…)").strong());
            let mut del = None;
            for (i, v) in l.viewports.iter_mut().enumerate() {
                ui.push_id(("vp", i), |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut v.title).desired_width(90.0).hint_text("Título"));
                        ui.label("1:");
                        num(ui, &mut v.scale, 50.0, 0);
                        if ui.small_button("x").clicked() {
                            del = Some(i);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("x,y,an,al (mm)");
                        num(ui, &mut v.x, 1.0, 0);
                        num(ui, &mut v.y, 1.0, 0);
                        num(ui, &mut v.w, 1.0, 0);
                        num(ui, &mut v.h, 1.0, 0);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Centro E/N");
                        num(ui, &mut v.center.x, 1.0, 1);
                        num(ui, &mut v.center.y, 1.0, 1);
                        if ui.small_button("Vista actual").clicked() {
                            v.center = app.view.center;
                        }
                    });
                });
            }
            if let Some(i) = del {
                l.viewports.remove(i);
            }
            if ui.button("+ Agregar ventana (centrada en la vista actual)").clicked() {
                let (vx, vy, vw, vh) = l.viewport_mm();
                l.viewports.push(cota_core::project::Viewport { x: vx + vw * 0.62, y: vy + 12.0, w: vw * 0.34, h: vh * 0.34, scale: l.scale / 2.0, center: app.view.center, title: "Detalle".into() });
            }
            if ui.button("Centrar en la vista actual").clicked() {
                l.center = app.view.center;
            }
        });
        // vista previa del plano
        let ui2 = ui;
        let avail = ui2.available_width();
        let ratio = (l.paper_h / l.paper_w) as f32;
        let (resp, painter) = ui2.allocate_painter(egui::vec2(avail, avail * ratio), egui::Sense::hover());
        let r = resp.rect;
        painter.rect_filled(r, 0.0, Color32::WHITE);
        let k = r.width() as f64 / l.paper_w;
        let to = |x: f64, y: f64| egui::pos2(r.left() + (x * k) as f32, r.bottom() - (y * k) as f32);
        let (vx, vy, vw, vh) = l.viewport_mm();
        let win_m = l.model_window();
        let mk = 1000.0 / l.scale;
        app.refresh_cache();
        let clip = egui::Rect::from_two_pos(to(vx, vy), to(vx + vw, vy + vh));
        let pp = painter.with_clip_rect(clip);
        for pr in &app.prims {
            if !pr.bbox().intersects(&win_m) {
                continue;
            }
            if let cota_core::cad::PrimKind::Poly { pts, .. } = &pr.kind {
                let lum = pr.color[0] as u32 + pr.color[1] as u32 + pr.color[2] as u32;
                let c = if lum > 600 { Color32::BLACK } else { theme::rgb(pr.color) };
                let v: Vec<egui::Pos2> = pts.iter().map(|p| to(vx + (p.x - win_m.min.x) * mk, vy + (p.y - win_m.min.y) * mk)).collect();
                pp.add(Shape::line(v, Stroke::new(0.6, c)));
            }
        }
        painter.add(Shape::closed_line(vec![to(vx, vy), to(vx + vw, vy), to(vx + vw, vy + vh), to(vx, vy + vh)], Stroke::new(1.0, Color32::BLACK)));
        for v in &l.viewports {
            let r2 = egui::Rect::from_two_pos(to(v.x, v.y), to(v.x + v.w, v.y + v.h));
            painter.rect_filled(r2, 0.0, Color32::from_rgb(235, 240, 245));
            painter.add(Shape::closed_line(vec![r2.left_top(), r2.right_top(), r2.right_bottom(), r2.left_bottom()], Stroke::new(1.0, Color32::DARK_BLUE)));
            painter.text(r2.center(), egui::Align2::CENTER_CENTER, format!("{} 1:{:.0}", v.title, v.scale), egui::FontId::proportional(10.0), Color32::DARK_BLUE);
        }
        painter.add(Shape::closed_line(vec![to(10.0, 10.0), to(l.paper_w - 10.0, 10.0), to(l.paper_w - 10.0, l.paper_h - 10.0), to(10.0, l.paper_h - 10.0)], Stroke::new(1.0, Color32::BLACK)));
        painter.text(to(vx + vw + 3.0, 20.0), egui::Align2::LEFT_BOTTOM, format!("{}\n1:{:.0}", l.title.sheet_title, l.scale), egui::FontId::proportional(10.0), Color32::BLACK);
        if l != before {
            cp(app, ui2, &format!("lay{}", lid));
            if let Some(x) = app.doc.layouts.iter_mut().find(|x| x.id == lid) {
                *x = l;
            }
            app.dirty = true;
        }
    });
    if !open {
        app.dialogs.layout.open = false;
    }
}

fn layers_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.layers;
    win("Administrador de capas").open(&mut open).default_width(520.0).show(ctx, |ui| {
        let before = app.doc.layers.clone();
        let mut cur = app.doc.current_layer.clone();
        let mut del = None;
        egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
            egui::Grid::new("layers").striped(true).num_columns(7).show(ui, |ui| {
                for h in ["Actual", "Nombre", "Encendida", "Inutilizada", "Bloqueada", "Color", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for (i, l) in app.doc.layers.iter_mut().enumerate() {
                    ui.radio_value(&mut cur, l.name.clone(), "");
                    ui.label(&l.name);
                    ui.checkbox(&mut l.on, "");
                    ui.checkbox(&mut l.frozen, "");
                    ui.checkbox(&mut l.locked, "");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut l.color).range(1..=255));
                        let (r, p) = ui.allocate_painter(egui::vec2(16.0, 16.0), egui::Sense::hover());
                        p.rect_filled(r.rect, 2.0, theme::rgb(aci_rgb(l.color)));
                    });
                    if l.name != "0" && ui.small_button("x").clicked() {
                        del = Some(i);
                    } else if l.name == "0" {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut app.dialogs.new_layer);
            if ui.button("Nueva capa").clicked() && !app.dialogs.new_layer.trim().is_empty() {
                let n = app.dialogs.new_layer.trim().to_string();
                app.doc.ensure_layer(&n, 7);
                app.dialogs.new_layer.clear();
            }
        });
        if let Some(i) = del {
            let name = app.doc.layers[i].name.clone();
            if app.doc.entities.iter().any(|e| e.layer == name) {
                app.warn(format!("La capa «{}» tiene entidades; muévalas antes de borrarla", name));
            } else {
                app.doc.layers.remove(i);
            }
        }
        app.doc.current_layer = cur;
        if app.doc.layers != before {
            let after = app.doc.layers.clone();
            app.doc.layers = before;
            cp(app, ui, "layers");
            app.doc.layers = after;
            app.changed();
        }
    });
    app.dialogs.layers = open;
}

fn points_table(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.points_table;
    win("Editor de puntos").open(&mut open).default_size([620.0, 460.0]).show(ctx, |ui| {
        ui.label(format!("{} puntos", app.doc.points.len()));
        let mut edited: Option<(usize, cota_core::points::CogoPoint)> = None;
        let mut del = None;
        let row_h = 22.0;
        let n = app.doc.points.len();
        egui::ScrollArea::vertical().id_salt("pt_rows").show_rows(ui, row_h, n, |ui, range| {
            egui::Grid::new("pt_grid").striped(true).num_columns(6).show(ui, |ui| {
                for i in range {
                    let mut p = app.doc.points[i].clone();
                    let b = p.clone();
                    ui.label(p.number.to_string());
                    num(ui, &mut p.northing, 0.01, 3);
                    num(ui, &mut p.easting, 0.01, 3);
                    num(ui, &mut p.elevation, 0.01, 3);
                    ui.add(egui::TextEdit::singleline(&mut p.desc).desired_width(120.0));
                    if ui.small_button("x").clicked() {
                        del = Some(i);
                    }
                    ui.end_row();
                    if p != b {
                        edited = Some((i, p));
                    }
                }
            });
        });
        if let Some((i, p)) = edited {
            cp(app, ui, &format!("ptt{}", i));
            app.doc.points[i] = p;
            app.changed();
        }
        if let Some(i) = del {
            app.checkpoint();
            app.doc.points.remove(i);
            app.changed();
        }
        if ui.button("Recalcular superficies con los cambios").clicked() {
            app.checkpoint();
            for m in app.doc.rebuild_all() {
                app.warn(m);
            }
            app.changed();
        }
    });
    app.dialogs.points_table = open;
}

fn point_groups(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.point_groups;
    win("Grupos de puntos").open(&mut open).default_width(520.0).show(ctx, |ui| {
        let before = app.doc.point_groups.clone();
        let mut del = None;
        for (i, g) in app.doc.point_groups.iter_mut().enumerate() {
            ui.push_id(g.id, |ui| {
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut g.name);
                    ui.checkbox(&mut g.all, "Todos");
                    if i > 0 && ui.small_button("x").clicked() {
                        del = Some(i);
                    }
                });
                if !g.all {
                    ui.horizontal(|ui| {
                        ui.label("Números");
                        ui.add(egui::TextEdit::singleline(&mut g.numbers).hint_text("1-100,205"));
                        ui.label("Descripciones");
                        ui.add(egui::TextEdit::singleline(&mut g.descs).hint_text("TN,POZ*"));
                    });
                }
                ui.label(RichText::new(format!("{} puntos", g.select(&app.doc.points).len())).color(theme::MUTED));
                ui.separator();
            });
        }
        if let Some(i) = del {
            app.doc.point_groups.remove(i);
        }
        if ui.button("Nuevo grupo").clicked() {
            let id = app.doc.new_id();
            app.doc.point_groups.push(cota_core::points::PointGroup { id, name: format!("Grupo {}", app.doc.point_groups.len() + 1), numbers: String::new(), descs: String::new(), all: false, color: 3 });
        }
        if app.doc.point_groups != before {
            let after = app.doc.point_groups.clone();
            app.doc.point_groups = before;
            cp(app, ui, "groups");
            app.doc.point_groups = after;
            app.changed();
        }
        if ui.button("Recalcular superficies").clicked() {
            app.checkpoint();
            app.doc.rebuild_all();
            app.changed();
        }
    });
    app.dialogs.point_groups = open;
}

fn settings_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.settings;
    win("Configuración del dibujo").open(&mut open).show(ctx, |ui| {
        let before = (app.doc.name.clone(), app.doc.settings.clone());
        let s = &mut app.doc.settings;
        egui::Grid::new("set").num_columns(2).show(ui, |ui| {
            ui.label("Nombre del proyecto");
            ui.text_edit_singleline(&mut app.doc.name);
            ui.end_row();
            ui.label("Sistema de coordenadas");
            ui.text_edit_singleline(&mut s.coordinate_system);
            ui.end_row();
            ui.label("Altura de texto impreso (mm)");
            num(ui, &mut s.text_height_mm, 0.1, 2);
            ui.end_row();
            ui.label("Escala de anotación 1:");
            num(ui, &mut s.annotation_scale, 50.0, 0);
            ui.end_row();
            ui.label("Etiquetas de puntos");
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.label_points, "Número");
                ui.checkbox(&mut s.point_label_elev, "Cota");
                ui.checkbox(&mut s.point_label_desc, "Descripción");
            });
            ui.end_row();
        });
        ui.label(RichText::new(format!("Altura de texto en el modelo: {:.2} m", s.th())).color(theme::MUTED));
        if (app.doc.name.clone(), app.doc.settings.clone()) != before {
            let after = (app.doc.name.clone(), app.doc.settings.clone());
            app.doc.name = before.0;
            app.doc.settings = before.1;
            cp(app, ui, "settings");
            app.doc.name = after.0;
            app.doc.settings = after.1;
            app.changed();
        }
    });
    app.dialogs.settings = open;
}

fn hydrology_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.hydrology;
    win("Hidrología: método racional").open(&mut open).show(ctx, |ui| {
        let h = &mut app.dialogs.hydro;
        if h.l == 0.0 {
            *h = Hydro { l: 300.0, s: 0.02, c: 0.7, i: 80.0, a: 1.0 };
        }
        egui::Grid::new("hy").num_columns(2).show(ui, |ui| {
            ui.label("Longitud del cauce L (m)");
            num(ui, &mut h.l, 5.0, 1);
            ui.end_row();
            ui.label("Pendiente S (m/m)");
            num(ui, &mut h.s, 0.001, 4);
            ui.end_row();
            ui.label("Coeficiente de escorrentía C");
            num(ui, &mut h.c, 0.01, 2);
            ui.end_row();
            ui.label("Intensidad i (mm/h)");
            num(ui, &mut h.i, 1.0, 1);
            ui.end_row();
            ui.label("Área A (ha)");
            num(ui, &mut h.a, 0.05, 3);
            ui.end_row();
        });
        let tk = cota_core::pipes::tc_kirpich(h.l, h.s);
        let tf = cota_core::pipes::tc_faa(h.l, h.s, h.c);
        let q = cota_core::pipes::rational_q(h.c, h.i, h.a);
        ui.separator();
        ui.label(RichText::new(format!("Tc Kirpich = {:.2} min", tk)).strong());
        ui.label(RichText::new(format!("Tc FAA = {:.2} min", tf)).strong());
        ui.label(RichText::new(format!("Q = C·i·A/0.36 = {:.2} L/s ({:.4} m³/s)", q, q / 1000.0)).color(theme::ACCENT).strong());
        ui.label(RichText::new("La intensidad debe salir de la curva IDF de la estación aplicable para el Tc calculado.").color(theme::MUTED).size(11.0));
    });
    app.dialogs.hydrology = open;
}

fn dxf_to_surface(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.dxf_to_surface;
    win("Agregar entidades a una superficie").open(&mut open).show(ctx, |ui| {
        ui.label("Seleccione en el dibujo puntos, polilíneas 3D, polilíneas a cota, caras 3D o textos de cota (importados de DXF).");
        let ids: Vec<u64> = app.selection.iter().filter_map(|o| if let ObjRef::Entity(id) = o { Some(*id) } else { None }).collect();
        ui.label(format!("{} entidades seleccionadas", ids.len()));
        let mut s = app.dialogs.dxf_surface.or(app.doc.surfaces.first().map(|s| s.id));
        ui.horizontal(|ui| {
            ui.label("Superficie destino:");
            surface_combo(ui, app, "dx_s", &mut s, false);
            if ui.button("Nueva superficie vacía").clicked() {
                app.checkpoint();
                let id = app.doc.create_surface(&format!("Superficie {}", app.doc.surfaces.len() + 1), vec![]);
                s = Some(id);
                app.changed();
            }
        });
        app.dialogs.dxf_surface = s;
        if ui.add_enabled(!ids.is_empty() && s.is_some(), egui::Button::new("Agregar a la superficie")).clicked() {
            app.checkpoint();
            let n = app.doc.entities_to_surface_data(s.unwrap(), &ids);
            app.changed();
            app.info(format!("{} elementos agregados a la superficie", n));
        }
    });
    app.dialogs.dxf_to_surface = open;
}

fn report_dlg(app: &mut App, ctx: &egui::Context) {
    let Some((title, text)) = app.dialogs.report.clone() else { return };
    let mut open = true;
    let mut save = false;
    win(&title).id(egui::Id::unique("report_win")).open(&mut open).default_size([720.0, 420.0]).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Copiar").clicked() {
                ui.ctx().copy_text(text.clone());
            }
            if ui.button("Guardar como CSV/TXT…").clicked() {
                save = true;
            }
        });
        egui::ScrollArea::both().show(ui, |ui| {
            // las filas separadas por comas se muestran como tabla; lo demás, como texto sin partir renglones
            let lines: Vec<&str> = text.lines().collect();
            let row = |l: &str| l.matches(',').count() >= 2 && !l.contains(", ");
            let mut i = 0;
            while i < lines.len() {
                let j = (i..lines.len()).find(|k| row(lines[*k]) != row(lines[i])).unwrap_or(lines.len());
                if row(lines[i]) {
                    egui::Grid::new(("rep_grid", i)).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                        for (k, l) in lines[i..j].iter().enumerate() {
                            for c in l.split(',') {
                                if k == 0 {
                                    ui.label(RichText::new(c).strong());
                                } else {
                                    ui.label(RichText::new(c).monospace().size(12.0));
                                }
                            }
                            ui.end_row();
                        }
                    });
                } else {
                    ui.add(egui::Label::new(RichText::new(lines[i..j].join("\n")).monospace()).extend());
                }
                i = j;
            }
        });
    });
    if save {
        let ext = if text.lines().next().map(|l| l.contains(',')).unwrap_or(false) { "csv" } else { "txt" };
        app.save_bytes(&format!("{}.{}", title.replace(['/', '\\', ':'], "-"), ext), ("Informe", ext), text.as_bytes());
    }
    if !open {
        app.dialogs.report = None;
    }
}
