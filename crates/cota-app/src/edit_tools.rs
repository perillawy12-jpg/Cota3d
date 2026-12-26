//! Herramientas de edición y consulta al estilo AutoCAD/Civil 3D: desfase, recortar, alargar, empalme,
//! partir, rectángulo, polígono, matriz polar, ID, encuadre, gota de agua, comandos transparentes
//! y poligonal topográfica.
use crate::app::{App, Tool};
use crate::theme;
use cota_core::cad::{Entity, Geometry, ObjRef};
use cota_core::edit;
use cota_core::geom::{BBox, P2, P3};
use egui::RichText;

/// Máximo de objetos que crea una matriz.
const MAX_COPIES: f64 = 200_000.0;

impl App {
    /// Entidad CAD bajo el cursor (tolerancia de 8 px).
    pub fn pick_entity(&self, p: P2) -> Option<u64> {
        let tol = 8.0 / self.view.scale.max(1e-9);
        let mut best: Option<(f64, u64)> = None;
        for e in &self.doc.entities {
            if self.doc.layer(&e.layer).map(|l| !l.visible()).unwrap_or(false) {
                continue;
            }
            let bb = e.bbox();
            if p.x < bb.min.x - tol || p.x > bb.max.x + tol || p.y < bb.min.y - tol || p.y > bb.max.y + tol {
                continue;
            }
            let d = e.hit_distance(p);
            if d <= tol && best.map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, e.id));
            }
        }
        best.map(|b| b.1)
    }

    /// Segmentos de todas las entidades visibles (aristas de corte/contorno), salvo `except`.
    fn edge_segments(&self, except: u64, near: Option<BBox>) -> Vec<(P2, P2)> {
        let mut v = Vec::new();
        for e in &self.doc.entities {
            if e.id == except || self.doc.layer(&e.layer).map(|l| !l.visible()).unwrap_or(false) {
                continue;
            }
            if let Some(nb) = &near {
                if !e.bbox().intersects(nb) {
                    continue;
                }
            }
            v.extend(edit::segments(&e.geom));
        }
        v
    }

    fn entity(&self, id: u64) -> Option<&Entity> {
        self.doc.entities.iter().find(|e| e.id == id)
    }

    /// Sustituye una entidad por otras geometrías con su misma capa y color.
    fn replace_entity(&mut self, id: u64, geoms: Vec<Geometry>) {
        let Some(idx) = self.doc.entities.iter().position(|e| e.id == id) else { return };
        let old = self.doc.entities.remove(idx);
        for g in geoms {
            let nid = self.doc.new_id();
            self.doc.entities.push(Entity { id: nid, layer: old.layer.clone(), color: old.color, geom: g, z: old.z, thick: old.thick });
        }
        self.selection.retain(|o| *o != ObjRef::Entity(id));
    }

    fn add_like(&mut self, like: u64, g: Geometry) -> u64 {
        let (layer, color, z, thick) = self.entity(like).map(|e| (e.layer.clone(), e.color, e.z, e.thick)).unwrap_or((self.doc.current_layer.clone(), None, 0.0, 0.0));
        let nid = self.doc.new_id();
        self.doc.entities.push(Entity { id: nid, layer, color, geom: g, z, thick });
        nid
    }

    /// Clic de las herramientas de este módulo. Devuelve si la herramienta sigue activa.
    pub fn edit_tool_point(&mut self, tool: &mut Tool, p: P2) -> bool {
        match tool {
            Tool::Rect(pts) => {
                pts.push(p);
                if pts.len() == 2 {
                    self.checkpoint();
                    self.doc.add_entity(edit::rectangle(pts[0], pts[1]));
                    self.changed();
                    return false;
                }
                true
            }
            Tool::Polygon { n, inscribed, center } => {
                if let Some(c) = *center {
                    self.checkpoint();
                    self.doc.add_entity(edit::polygon(c, *n, p, *inscribed));
                    self.changed();
                    false
                } else {
                    *center = Some(p);
                    true
                }
            }
            Tool::Offset { dist, src } => {
                match *src {
                    None => match self.pick_entity(p) {
                        Some(id) => *src = Some(id),
                        None => self.warn("Designe una línea, polilínea, círculo o arco"),
                    },
                    Some(id) => {
                        let g = self.entity(id).map(|e| e.geom.clone());
                        if let Some(ng) = g.and_then(|g| edit::offset(&g, *dist, p)) {
                            self.checkpoint();
                            self.add_like(id, ng);
                            self.changed();
                        } else {
                            self.warn("No se puede desfasar ese objeto a esa distancia");
                        }
                        *src = None;
                    }
                }
                true
            }
            Tool::Trim | Tool::Extend => {
                let trim = matches!(tool, Tool::Trim);
                let Some(id) = self.pick_entity(p) else {
                    self.warn("Designe el objeto (del lado que quiere recortar o el extremo que quiere alargar)");
                    return true;
                };
                let g = self.entity(id).unwrap().geom.clone();
                if trim {
                    let mut bb = self.entity(id).unwrap().bbox();
                    let m = 1e-6;
                    bb.min = P2::new(bb.min.x - m, bb.min.y - m);
                    bb.max = P2::new(bb.max.x + m, bb.max.y + m);
                    let cut = self.edge_segments(id, Some(bb));
                    match edit::trim(&g, &cut, p) {
                        Some(pieces) => {
                            self.checkpoint();
                            self.replace_entity(id, pieces);
                            self.changed();
                        }
                        None => self.warn("El objeto no cruza ninguna arista de corte"),
                    }
                } else {
                    let cut = self.edge_segments(id, None);
                    match edit::extend(&g, &cut, p) {
                        Some(ng) => {
                            self.checkpoint();
                            if let Some(e) = self.doc.entities.iter_mut().find(|e| e.id == id) {
                                e.geom = ng;
                            }
                            self.changed();
                        }
                        None => self.warn("No hay contorno en esa dirección (solo líneas y polilíneas abiertas)"),
                    }
                }
                true
            }
            Tool::Fillet { r, first } => {
                let Some(id) = self.pick_entity(p) else {
                    self.warn("Designe una línea");
                    return true;
                };
                let seg = |g: &Geometry| match g {
                    Geometry::Line { a, b } => Some((a.xy(), b.xy())),
                    _ => None,
                };
                let Some(s2) = self.entity(id).and_then(|e| seg(&e.geom)) else {
                    self.warn("EMPALME trabaja con líneas (descomponga las polilíneas con DESCOMPONER)");
                    return true;
                };
                match *first {
                    None => {
                        *first = Some((id, p));
                        true
                    }
                    Some((id1, p1)) => {
                        let Some(s1) = self.entity(id1).and_then(|e| seg(&e.geom)) else { return false };
                        match edit::fillet(s1, p1, s2, p, *r) {
                            Some((a, b, arc)) => {
                                self.checkpoint();
                                for (eid, (u, v)) in [(id1, a), (id, b)] {
                                    if let Some(e) = self.doc.entities.iter_mut().find(|e| e.id == eid) {
                                        if let Geometry::Line { a: ga, b: gb } = &mut e.geom {
                                            *ga = u.with_z(ga.z);
                                            *gb = v.with_z(gb.z);
                                        }
                                    }
                                }
                                if let Some(g) = arc {
                                    self.add_like(id1, g);
                                }
                                self.changed();
                            }
                            None => self.warn("Las líneas son paralelas o el radio es demasiado grande"),
                        }
                        false
                    }
                }
            }
            Tool::Break => {
                let Some(id) = self.pick_entity(p) else {
                    self.warn("Designe una línea o polilínea abierta");
                    return true;
                };
                let g = self.entity(id).unwrap().geom.clone();
                match edit::break_at(&g, p) {
                    Some((a, b)) => {
                        self.checkpoint();
                        self.replace_entity(id, vec![a, b]);
                        self.changed();
                        self.info("Objeto partido en dos");
                    }
                    None => self.warn("Solo líneas y polilíneas abiertas, y no en un extremo"),
                }
                true
            }
            Tool::ArrayPolar { n, total } => {
                let ids: Vec<u64> = self.selection.iter().filter_map(|o| if let ObjRef::Entity(i) = o { Some(*i) } else { None }).collect();
                if *n as f64 * ids.len() as f64 > MAX_COPIES {
                    self.warn(format!("Demasiadas copias: el máximo es {:.0}", MAX_COPIES));
                    return false;
                }
                let angs = edit::array_polar(*n, total.to_radians());
                self.checkpoint();
                for id in &ids {
                    for a in &angs {
                        if let Some(mut e) = self.entity(*id).cloned() {
                            let (sn, cs) = a.sin_cos();
                            e.transform(&|q: P2| {
                                let d = q.sub(p);
                                P2::new(p.x + d.x * cs - d.y * sn, p.y + d.x * sn + d.y * cs)
                            }, *a, 1.0);
                            e.id = self.doc.new_id();
                            self.doc.entities.push(e);
                        }
                    }
                }
                self.changed();
                self.info(format!("Matriz polar: {} copias", ids.len() * angs.len()));
                false
            }
            Tool::IdPoint => {
                let z = self.ground_z(p);
                self.log.push((theme::ACCENT, format!("E = {:.3}   N = {:.3}{}", p.x, p.y, z.map(|z| format!("   Z (superficie) = {:.3}", z)).unwrap_or_default())));
                false
            }
            Tool::Pan(a) => {
                if let Some(a0) = *a {
                    self.view.center = self.view.center.sub(p.sub(a0));
                    false
                } else {
                    *a = Some(p);
                    true
                }
            }
            Tool::WaterDrop => {
                let mut made = false;
                for s in self.doc.surfaces.clone().iter() {
                    let path = s.tin.water_drop(p, 0.5);
                    if path.len() >= 2 {
                        self.checkpoint();
                        self.doc.ensure_layer("C-HIDR-GOTA", 5);
                        let nid = self.doc.new_id();
                        let (z0, z1) = (path[0].z, path.last().unwrap().z);
                        let len: f64 = path.windows(2).map(|w| w[0].xy().dist(w[1].xy())).sum();
                        self.doc.entities.push(Entity { id: nid, layer: "C-HIDR-GOTA".into(), color: None, geom: Geometry::Polyline3d { pts: path, closed: false }, z: 0.0, thick: 0.0 });
                        self.log.push((theme::ACCENT, format!("{}: recorrido {:.1} m, de {:.2} a {:.2} (desnivel {:.2} m)", s.name, len, z0, z1, z0 - z1)));
                        made = true;
                        break;
                    }
                }
                if made {
                    self.changed();
                } else {
                    self.warn("El punto está fuera de la superficie o en un punto bajo");
                }
                true
            }
            _ => false,
        }
    }

    /// Une la selección en polilíneas.
    pub fn join_selection(&mut self) {
        let ids: Vec<u64> = self.selection.iter().filter_map(|o| if let ObjRef::Entity(i) = o { Some(*i) } else { None }).collect();
        let gs: Vec<Geometry> = ids.iter().filter_map(|i| self.entity(*i)).filter(|e| matches!(e.geom, Geometry::Line { .. } | Geometry::Polyline { closed: false, .. })).map(|e| e.geom.clone()).collect();
        if gs.len() < 2 {
            self.warn("Seleccione al menos dos líneas o polilíneas abiertas que se toquen");
            return;
        }
        let first = ids[0];
        let joined = edit::join(&gs, 1e-4);
        self.checkpoint();
        let layer_like = first;
        let mut new_ids = Vec::new();
        for g in joined {
            new_ids.push(self.add_like(layer_like, g));
        }
        let joinable: Vec<u64> = ids.iter().copied().filter(|i| self.entity(*i).map(|e| matches!(e.geom, Geometry::Line { .. } | Geometry::Polyline { closed: false, .. })).unwrap_or(false)).collect();
        self.doc.entities.retain(|e| !joinable.contains(&e.id));
        self.selection = new_ids.iter().map(|i| ObjRef::Entity(*i)).collect();
        self.changed();
        self.info(format!("{} objetos unidos en {} polilínea(s)", joinable.len(), new_ids.len()));
    }

    pub fn explode_selection(&mut self) {
        let ids: Vec<u64> = self.selection.iter().filter_map(|o| if let ObjRef::Entity(i) = o { Some(*i) } else { None }).collect();
        let mut n = 0;
        self.checkpoint();
        for id in ids {
            if let Some(v) = self.doc.explode_insert(id) {
                n += v.len();
                continue;
            }
            let g = self.entity(id).map(|e| e.geom.clone());
            if let Some(parts) = g.as_ref().and_then(edit::explode) {
                n += parts.len();
                self.replace_entity(id, parts);
            }
        }
        self.changed();
        self.info(format!("Descompuesto en {} objetos", n));
    }

    pub fn array_rect_selection(&mut self, rows: usize, cols: usize, dx: f64, dy: f64) {
        let ids: Vec<u64> = self.selection.iter().filter_map(|o| if let ObjRef::Entity(i) = o { Some(*i) } else { None }).collect();
        if ids.is_empty() {
            self.warn("Seleccione primero los objetos");
            return;
        }
        // tope: una matriz mal escrita (MATRIZ 1e9) agotaba la memoria y cerraba el programa
        if (rows as f64) * (cols as f64) * ids.len() as f64 > MAX_COPIES || rows == 0 || cols == 0 {
            self.warn(format!("La matriz {}×{} no es válida: el máximo es {:.0} copias en total", rows, cols, MAX_COPIES));
            return;
        }
        let offs = edit::array_rect(rows, cols, dx, dy);
        self.checkpoint();
        for id in &ids {
            for o in &offs {
                if let Some(mut e) = self.entity(*id).cloned() {
                    let o = *o;
                    e.transform(&|q: P2| q.add(o), 0.0, 1.0);
                    e.id = self.doc.new_id();
                    self.doc.entities.push(e);
                }
            }
        }
        self.changed();
        self.info(format!("Matriz rectangular {}×{}: {} copias", rows, cols, ids.len() * offs.len()));
    }

    pub fn list_selection(&mut self) {
        if self.selection.is_empty() {
            self.warn("Seleccione objetos para LISTAR");
            return;
        }
        let sel = self.selection.clone();
        for o in sel.iter().take(30) {
            let line = match o {
                ObjRef::Entity(id) => self.entity(*id).map(|e| {
                    let bb = e.bbox();
                    let extra = match &e.geom {
                        Geometry::Line { a, b } => format!("long. {:.3} m, azimut {}", a.xy().dist(b.xy()), cota_core::geom::bearing_text(cota_core::geom::azimuth(a.xy(), b.xy()))),
                        Geometry::Polyline { pts, closed, .. } => {
                            let mut v = pts.clone();
                            if *closed {
                                v.push(pts[0]);
                            }
                            let area = if *closed { format!(", área {:.3} m²", cota_core::geom::polygon_area(pts).abs()) } else { String::new() };
                            format!("{} vértices, long. {:.3} m{}", pts.len(), cota_core::geom::polyline_length(&v), area)
                        }
                        Geometry::Circle { r, .. } => format!("radio {:.3}, área {:.3} m²", r, std::f64::consts::PI * r * r),
                        Geometry::Text { text, h, .. } => format!("«{}», altura {:.2}", text, h),
                        _ => format!("long. {:.3}", e.length()),
                    };
                    format!("{} · capa {} · {} · caja E {:.2}–{:.2} N {:.2}–{:.2}", e.geom.type_name(), e.layer, extra, bb.min.x, bb.max.x, bb.min.y, bb.max.y)
                }),
                other => Some(format!("{:?}", other)),
            };
            if let Some(l) = line {
                self.log.push((theme::ACCENT, l));
            }
        }
    }

    /// Borra capas sin objetos (salvo la actual y la 0).
    pub fn purge_layers(&mut self) {
        let used: std::collections::HashSet<String> = self.doc.entities.iter().map(|e| e.layer.clone()).collect();
        let cur = self.doc.current_layer.clone();
        let defaults: Vec<String> = cota_core::cad::default_layers().into_iter().map(|l| l.name).collect();
        let before = self.doc.layers.len();
        self.checkpoint();
        self.doc.layers.retain(|l| used.contains(&l.name) || l.name == cur || l.name == "0" || defaults.contains(&l.name));
        let n = before - self.doc.layers.len();
        self.changed();
        self.info(format!("PURGAR: {} capas vacías eliminadas", n));
    }

    pub fn make_figures(&mut self, codes: &[String]) {
        let codes: Vec<String> = if codes.is_empty() { cota_core::survey::description_codes(&self.doc.points).into_iter().filter(|(_, n)| *n >= 2).map(|(c, _)| c).collect() } else { codes.iter().map(|c| c.to_uppercase()).collect() };
        let figs = cota_core::survey::figures_from_codes(&self.doc.points, &codes);
        if figs.is_empty() {
            self.warn("No hay códigos con 2 o más puntos (la primera palabra de la descripción es el código)");
            return;
        }
        self.checkpoint();
        for (code, pts, closed) in &figs {
            let layer = format!("V-FIG-{}", code);
            self.doc.ensure_layer(&layer, 4);
            let nid = self.doc.new_id();
            self.doc.entities.push(Entity { id: nid, layer, color: None, geom: Geometry::Polyline3d { pts: pts.clone(), closed: *closed }, z: 0.0, thick: 0.0 });
        }
        self.changed();
        self.info(format!("{} figuras creadas por código ({}) en capas V-FIG-*", figs.len(), codes.join(", ")));
    }

    pub fn rail_cant(&mut self, v: f64, gauge: f64) {
        let Some(a) = self.doc.alignments.first().cloned() else {
            self.warn("Cree primero un alineamiento");
            return;
        };
        let rows = cota_core::rail::cant_table(&a, v, gauge, 150.0, 1.5, 5.0);
        let txt = cota_core::rail::cant_report(&a, &rows, v, gauge) + "\nPeralte aplicado ≈ 2/3 del de equilibrio, máximo 150 mm, redondeado a 5 mm; rampa 1.5 mm/m.\n";
        self.dialogs.report = Some(("Peralte ferroviario".into(), txt));
    }

    pub fn rail_lines(&mut self, gauge: f64) {
        let Some(a) = self.doc.alignments.first().cloned() else {
            self.warn("Cree primero un alineamiento");
            return;
        };
        let lines = cota_core::rail::rail_lines(&a, gauge, 2.0);
        self.checkpoint();
        self.doc.ensure_layer("C-RAIL-RIEL", 8);
        self.doc.ensure_layer("C-RAIL-EJE", 1);
        for (i, l) in lines.into_iter().enumerate() {
            let layer = if i == 1 { "C-RAIL-EJE" } else { "C-RAIL-RIEL" };
            let nid = self.doc.new_id();
            self.doc.entities.push(Entity { id: nid, layer: layer.into(), color: None, geom: Geometry::Polyline { pts: l, closed: false, elevation: 0.0 }, z: 0.0, thick: 0.0 });
        }
        self.changed();
        self.info(format!("Líneas de riel de «{}» (trocha {:.0} mm)", a.name, gauge));
    }
}

/// Comandos transparentes de Civil 3D al pedir un punto:
/// 'NE norte este · 'BD rumbo distancia · 'ZD azimut distancia · 'AD ángulo distancia (desde el tramo anterior)
/// · 'SO abscisa desplazamiento (primer alineamiento) · 'PN número de punto · 'PD distancia (sobre la dirección anterior).
pub fn transparent_point(app: &App, input: &str, last: Option<P2>, prev: Option<P2>) -> Option<Result<P2, String>> {
    let s = input.trim().trim_start_matches('\'');
    let mut it = s.split_whitespace();
    let code = it.next()?.to_uppercase();
    let rest: Vec<&str> = it.collect();
    let num = |i: usize| rest.get(i).and_then(|x| x.replace(',', ".").parse::<f64>().ok());
    let need_last = || last.ok_or_else(|| "Este comando transparente necesita un punto anterior".to_string());
    let r = match code.as_str() {
        "NE" => match (num(0), num(1)) {
            (Some(n), Some(e)) => Ok(P2::new(e, n)),
            _ => Err("'NE norte este".into()),
        },
        "BD" | "ZD" => {
            let az = rest.first().and_then(|x| if code == "BD" { cota_core::survey::parse_azimuth(x) } else { cota_core::survey::parse_angle(x) });
            match (az, num(1)) {
                (Some(az), Some(d)) => need_last().map(|l| cota_core::survey::polar(l, az, d)),
                _ => Err(format!("'{} {} distancia", code, if code == "BD" { "N45-30-00E" } else { "azimut" })),
            }
        }
        "AD" => match (rest.first().and_then(|x| cota_core::survey::parse_angle(x)), num(1)) {
            (Some(a), Some(d)) => need_last().and_then(|l| {
                let p0 = prev.ok_or_else(|| "'AD necesita dos puntos anteriores".to_string())?;
                let az = cota_core::survey::azimuth(p0, l) + a;
                Ok(cota_core::survey::polar(l, az, d))
            }),
            _ => Err("'AD ángulo distancia".into()),
        },
        "PD" => match num(0) {
            Some(d) => need_last().and_then(|l| {
                let p0 = prev.ok_or_else(|| "'PD necesita dos puntos anteriores".to_string())?;
                Ok(cota_core::survey::polar(l, cota_core::survey::azimuth(p0, l), d))
            }),
            None => Err("'PD distancia".into()),
        },
        "SO" => match (rest.first().and_then(|x| parse_station(x)), num(1)) {
            (Some(st), off) => match app.doc.alignments.first() {
                Some(a) => a.point_at(st, off.unwrap_or(0.0)).map(|x| x.0).ok_or_else(|| "Abscisa fuera del alineamiento".into()),
                None => Err("No hay alineamientos".into()),
            },
            _ => Err("'SO abscisa desplazamiento (ej. 'SO 0+120 3.5)".into()),
        },
        "PN" => match num(0) {
            Some(n) => app.doc.points.iter().find(|p| p.number as f64 == n).map(|p| P2::new(p.easting, p.northing)).ok_or_else(|| format!("No existe el punto {}", n)),
            None => Err("'PN número".into()),
        },
        _ => return None,
    };
    Some(r)
}

/// "0+120.5" o "120.5" → 120.5
pub fn parse_station(s: &str) -> Option<f64> {
    let t = s.trim().replace(',', ".");
    if let Some((k, m)) = t.split_once('+') {
        Some(k.parse::<f64>().ok()? * 1000.0 + m.parse::<f64>().ok()?)
    } else {
        t.parse().ok()
    }
}

#[derive(Default)]
pub struct TraverseDlg {
    pub open: bool,
    pub start: String,
    pub legs: String,
    pub close_mode: usize,
    pub close_pt: String,
    pub desc: String,
}

fn parse_start(app: &App, s: &str) -> Option<P3> {
    let t = s.trim();
    if let Some(n) = t.strip_prefix('#').or_else(|| t.strip_prefix("PN")) {
        let n: u32 = n.trim().parse().ok()?;
        return app.doc.points.iter().find(|p| p.number == n).map(|p| P3::new(p.easting, p.northing, p.elevation));
    }
    let v: Vec<f64> = t.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    match v.len() {
        2 => Some(P3::new(v[0], v[1], 0.0)),
        n if n >= 3 => Some(P3::new(v[0], v[1], v[2])),
        _ => None,
    }
}

pub fn traverse_dlg(app: &mut App, ctx: &egui::Context) {
    let mut open = app.dialogs.traverse.open;
    if !open {
        return;
    }
    if app.dialogs.traverse.legs.is_empty() && app.dialogs.traverse.start.is_empty() {
        let d = &mut app.dialogs.traverse;
        d.start = "1000 2000 100".into();
        d.legs = "N45-00-00E 50.00\nS60-30-00E 42.15\n200.5 38.70\nN80-10-00W 61.32".into();
        d.desc = "POL".into();
    }
    // cálculo fuera del préstamo mutable
    let d = &app.dialogs.traverse;
    let start = parse_start(app, &d.start);
    let mut legs = Vec::new();
    let mut bad = Vec::new();
    for (i, line) in d.legs.lines().enumerate() {
        let w: Vec<&str> = line.split_whitespace().collect();
        if w.is_empty() {
            continue;
        }
        let az = w.first().and_then(|x| cota_core::survey::parse_azimuth(x));
        let dist = w.get(1).and_then(|x| x.replace(',', ".").parse::<f64>().ok());
        let dz = w.get(2).and_then(|x| x.replace(',', ".").parse::<f64>().ok()).unwrap_or(0.0);
        match (az, dist) {
            (Some(azimuth), Some(distance)) => legs.push(cota_core::survey::Leg { azimuth, distance, dz }),
            _ => bad.push(i + 1),
        }
    }
    let close = match d.close_mode {
        1 => start,
        2 => parse_start(app, &d.close_pt),
        _ => None,
    };
    let res = start.map(|s| cota_core::survey::traverse(s, &legs, close));
    let mut create = false;
    egui::Window::new("Poligonal (editor de travesías)").open(&mut open).default_width(560.0).resizable(true).show(ctx, |ui| {
        let d = &mut app.dialogs.traverse;
        ui.label("Punto de arranque: «E N [Z]» o «#número» de un punto COGO");
        ui.text_edit_singleline(&mut d.start);
        ui.label("Tramos, uno por línea: rumbo (N45-30-00E) o azimut (123-27-30 / 123.4575), distancia y desnivel opcional");
        ui.add(egui::TextEdit::multiline(&mut d.legs).desired_rows(8).code_editor().desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            ui.label("Cierre:");
            ui.radio_value(&mut d.close_mode, 0, "abierta");
            ui.radio_value(&mut d.close_mode, 1, "cerrada (vuelve al arranque)");
            ui.radio_value(&mut d.close_mode, 2, "a un punto conocido");
        });
        if d.close_mode == 2 {
            ui.horizontal(|ui| {
                ui.label("Punto de llegada (E N [Z] o #n):");
                ui.text_edit_singleline(&mut d.close_pt);
            });
        }
        ui.horizontal(|ui| {
            ui.label("Descripción de los puntos:");
            ui.text_edit_singleline(&mut d.desc);
        });
        ui.separator();
        if !bad.is_empty() {
            ui.colored_label(theme::WARN, format!("Líneas sin leer: {:?}", bad));
        }
        match &res {
            None => {
                ui.colored_label(theme::WARN, "Punto de arranque no válido");
            }
            Some(r) => {
                ui.label(RichText::new(format!("{} tramos · longitud {:.3} m", legs.len(), r.length)).strong());
                if close.is_some() {
                    let lin = r.misclosure.len();
                    ui.label(RichText::new(format!("Error de cierre: ΔE {:.4}  ΔN {:.4}  lineal {:.4} m  ·  precisión 1:{:.0}", r.misclosure.x, r.misclosure.y, lin, r.precision.min(9_999_999.0))).color(if r.precision >= 5000.0 { theme::ACCENT } else { theme::WARN }));
                    ui.label(RichText::new("Ajuste por el método de la brújula (Bowditch)").color(theme::MUTED).size(11.0));
                }
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    egui::Grid::new("trv").striped(true).show(ui, |ui| {
                        ui.label("Est.");
                        ui.label("Este");
                        ui.label("Norte");
                        ui.label("Cota");
                        ui.end_row();
                        for (i, p) in r.adjusted.iter().enumerate() {
                            ui.label(format!("{}", i));
                            ui.label(format!("{:.3}", p.x));
                            ui.label(format!("{:.3}", p.y));
                            ui.label(format!("{:.3}", p.z));
                            ui.end_row();
                        }
                    });
                });
                if ui.button("Crear puntos COGO y polilínea").clicked() {
                    create = true;
                }
            }
        }
    });
    if create {
        if let Some(r) = res {
            app.checkpoint();
            let desc = app.dialogs.traverse.desc.clone();
            let mut n = app.doc.next_point_number();
            let mut pts = Vec::new();
            for p in &r.adjusted {
                pts.push(cota_core::points::CogoPoint { number: n, northing: p.y, easting: p.x, elevation: p.z, desc: desc.clone() });
                n += 1;
            }
            app.doc.add_points(pts);
            app.doc.ensure_layer("V-POLIGONAL", 6);
            let nid = app.doc.new_id();
            app.doc.entities.push(Entity { id: nid, layer: "V-POLIGONAL".into(), color: None, geom: Geometry::Polyline3d { pts: r.adjusted.clone(), closed: false }, z: 0.0, thick: 0.0 });
            app.changed();
            app.info(format!("Poligonal creada: {} puntos", r.adjusted.len()));
        }
    }
    app.dialogs.traverse.open = open;
}
