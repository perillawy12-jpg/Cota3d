//! Herramientas agregadas en la segunda ronda: sombreado, elipse, spline, chaflán, estirar, alinear, nube,
//! directriz, explanaciones, lotes, cuencas, tablas en el dibujo y hojas planta-perfil.
use crate::app::{App, Tool};
use crate::theme;
use cota_core::cad::{Entity, Geometry, ObjRef};
use cota_core::edit;
use cota_core::geom::{point_in_polygon, polygon_area, BBox, P2};
use egui::RichText;

#[derive(Default)]
pub struct GradingDlg {
    pub open: bool,
    pub name: String,
    pub z: f64,
    pub cut: f64,
    pub fill: f64,
    pub width: f64,
    pub factor: f64,
    pub ground: Option<u64>,
    pub pad: Option<u64>,
}

#[derive(Default)]
pub struct SheetsDlg {
    pub open: bool,
    pub alignment: Option<u64>,
    pub paper: usize,
    pub scale: f64,
    pub overlap: f64,
}

/// Contorno cerrado de una entidad, si lo tiene.
pub fn closed_ring(g: &Geometry) -> Option<Vec<P2>> {
    match g {
        Geometry::Polyline { pts, closed, .. } if pts.len() >= 3 && (*closed || pts[0].dist(pts[pts.len() - 1]) < 1e-6) => Some(pts.clone()),
        Geometry::Polyline3d { pts, closed } if pts.len() >= 3 && (*closed || pts[0].xy().dist(pts[pts.len() - 1].xy()) < 1e-6) => Some(pts.iter().map(|p| p.xy()).collect()),
        Geometry::Circle { c, r } => Some((0..96).map(|k| (k as f64 / 96.0 * std::f64::consts::TAU).sin_cos()).map(|(s, co)| P2::new(c.x + r * co, c.y + r * s)).collect()),
        Geometry::Hatch { loops, .. } => loops.first().cloned(),
        _ => None,
    }
}

impl App {
    fn put(&mut self, g: Geometry, layer: Option<&str>) -> u64 {
        let layer = layer.map(|s| s.to_string()).unwrap_or_else(|| self.doc.current_layer.clone());
        let id = self.doc.new_id();
        self.doc.entities.push(Entity { id, layer, color: None, geom: g, z: 0.0, thick: 0.0 });
        id
    }

    fn selected_entities(&self) -> Vec<u64> {
        self.selection.iter().filter_map(|o| if let ObjRef::Entity(i) = o { Some(*i) } else { None }).collect()
    }

    /// Contornos cerrados de la selección: (id, anillo).
    pub fn selected_rings(&self) -> Vec<(u64, Vec<P2>)> {
        let ids: std::collections::HashSet<u64> = self.selected_entities().into_iter().collect();
        self.doc.entities.iter().filter(|e| ids.contains(&e.id)).filter_map(|e| closed_ring(&e.geom).map(|r| (e.id, r))).collect()
    }

    fn hatch_geom(&self, loops: Vec<Vec<P2>>) -> Geometry {
        let h = &self.hatch;
        Geometry::Hatch { loops, solid: h.solid, angle: h.angle.to_radians(), spacing: h.spacing.max(1e-6), cross: h.cross }
    }

    /// SOMBREADO [SOLIDO|ANSI31|ANSI37|RED] [separación] [ángulo]
    pub fn cmd_hatch(&mut self, args: &[String]) {
        let mut nums = Vec::new();
        for a in args {
            match a.to_uppercase().as_str() {
                "SOLIDO" | "SÓLIDO" | "SOLID" => self.hatch.solid = true,
                "ANSI31" | "LINEAS" | "LÍNEAS" => (self.hatch.solid, self.hatch.cross, self.hatch.angle) = (false, false, 45.0),
                "ANSI37" | "CRUZADO" => (self.hatch.solid, self.hatch.cross, self.hatch.angle) = (false, true, 45.0),
                "RED" | "NET" | "CUADRICULA" => (self.hatch.solid, self.hatch.cross, self.hatch.angle) = (false, true, 0.0),
                x => nums.extend(x.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())),
            }
        }
        if let Some(s) = nums.first().filter(|s| **s > 0.0) {
            self.hatch.spacing = *s;
        }
        if let Some(a) = nums.get(1) {
            self.hatch.angle = *a;
        }
        let rings = self.selected_rings();
        if rings.is_empty() {
            self.set_tool(Tool::Hatch);
            return;
        }
        self.checkpoint();
        let g = self.hatch_geom(rings.into_iter().map(|r| r.1).collect());
        let id = self.put(g, None);
        self.selection = vec![ObjRef::Entity(id)];
        self.changed();
        self.info("Sombreado creado con los contornos designados (los interiores quedan como islas)");
    }

    /// El contorno cerrado más pequeño que rodea a `p`, y las islas que tiene adentro.
    fn hatch_at(&self, p: P2) -> Option<Vec<Vec<P2>>> {
        let vis = |l: &str| self.doc.layer(l).map(|l| l.visible()).unwrap_or(true);
        let rings: Vec<Vec<P2>> = self.doc.entities.iter().filter(|e| !matches!(e.geom, Geometry::Hatch { .. }) && vis(&e.layer)).filter_map(|e| closed_ring(&e.geom)).collect();
        let outer = rings.iter().filter(|r| point_in_polygon(p, r)).min_by(|a, b| polygon_area(a).abs().total_cmp(&polygon_area(b).abs()))?;
        let a = polygon_area(outer).abs();
        let mut loops = vec![outer.clone()];
        loops.extend(rings.iter().filter(|r| polygon_area(r).abs() < a - 1e-9 && r.iter().all(|q| point_in_polygon(*q, outer))).cloned());
        Some(loops)
    }

    /// Clic de las herramientas de este módulo. Devuelve si la herramienta sigue activa.
    pub fn design_tool_point(&mut self, tool: &mut Tool, p: P2) -> bool {
        match tool {
            Tool::Hatch => {
                match self.hatch_at(p) {
                    Some(l) => {
                        self.checkpoint();
                        let n = l.len() - 1;
                        let g = self.hatch_geom(l);
                        self.put(g, None);
                        self.changed();
                        self.info(format!("Sombreado creado{}", if n > 0 { format!(" con {n} isla(s)") } else { String::new() }));
                    }
                    None => self.warn("Ese punto no está dentro de una polilínea cerrada o un círculo. Una las líneas con UNIR y ciérrelas."),
                }
                true
            }
            Tool::Ellipse(v) => {
                v.push(p);
                if v.len() == 3 {
                    let other = {
                        let d = v[1].sub(v[0]).norm();
                        p.sub(v[0]).cross(d).abs()
                    };
                    if v[0].dist(v[1]) < 1e-9 || other < 1e-9 {
                        self.warn("Los dos semiejes deben ser mayores que cero");
                    } else {
                        self.checkpoint();
                        self.put(edit::ellipse(v[0], v[1], other), None);
                        self.changed();
                    }
                    return false;
                }
                true
            }
            Tool::Spline(v) | Tool::Leader(v) => {
                v.push(p);
                true
            }
            Tool::Cloud(v) => {
                v.push(p);
                if v.len() == 2 {
                    let Geometry::Polyline { pts, .. } = edit::rectangle(v[0], v[1]) else { return false };
                    let per: f64 = (0..4).map(|i| pts[i].dist(pts[(i + 1) % 4])).sum();
                    if per < 1e-6 {
                        self.warn("El rectángulo no tiene tamaño");
                        return false;
                    }
                    // festones hacia afuera de ~3 textos de largo
                    let step = (self.doc.settings.th() * 3.0).clamp(per / 400.0, per / 12.0);
                    let mut out: Vec<P2> = Vec::new();
                    let ccw = polygon_area(&pts) > 0.0;
                    for i in 0..4 {
                        let (a, b) = (pts[i], pts[(i + 1) % 4]);
                        let n = (a.dist(b) / step).round().max(1.0) as usize;
                        for k in 0..n {
                            let (s, e) = (a.lerp(b, k as f64 / n as f64), a.lerp(b, (k + 1) as f64 / n as f64));
                            let (m, h) = (s.lerp(e, 0.5), e.sub(s).scale(0.5));
                            let nr = if ccw { h.perp().scale(-1.0) } else { h.perp() };
                            out.extend((0..8).map(|j| {
                                let t = std::f64::consts::PI * (1.0 - j as f64 / 8.0);
                                m.add(h.scale(t.cos())).add(nr.scale(t.sin()))
                            }));
                        }
                    }
                    self.checkpoint();
                    self.put(Geometry::Polyline { pts: out, closed: true, elevation: 0.0 }, None);
                    self.changed();
                    return false;
                }
                true
            }
            Tool::Chamfer { d1, d2, first } => {
                let Some(id) = self.pick_entity(p) else {
                    self.warn("Designe una línea");
                    return true;
                };
                let seg = |a: &App, i: u64| a.doc.entities.iter().find(|e| e.id == i).and_then(|e| if let Geometry::Line { a, b } = &e.geom { Some((a.xy(), b.xy())) } else { None });
                let Some(s2) = seg(self, id) else {
                    self.warn("CHAFLAN trabaja con líneas (descomponga las polilíneas con DESCOMPONER)");
                    return true;
                };
                let Some((id1, p1)) = *first else {
                    *first = Some((id, p));
                    return true;
                };
                let Some(s1) = seg(self, id1) else { return false };
                match edit::chamfer(s1, p1, s2, p, *d1, *d2) {
                    Some((a, b, cut)) if id != id1 => {
                        self.checkpoint();
                        for (eid, (u, v)) in [(id1, a), (id, b)] {
                            if let Some(Geometry::Line { a, b }) = self.doc.entities.iter_mut().find(|e| e.id == eid).map(|e| &mut e.geom) {
                                (*a, *b) = (u.with_z(a.z), v.with_z(b.z));
                            }
                        }
                        if let Some((u, v)) = cut {
                            let layer = self.doc.entities.iter().find(|e| e.id == id1).map(|e| e.layer.clone());
                            self.put(Geometry::Line { a: u.with_z(0.0), b: v.with_z(0.0) }, layer.as_deref());
                        }
                        self.changed();
                    }
                    _ => self.warn("Las líneas son paralelas o las distancias del chaflán no caben"),
                }
                false
            }
            Tool::Stretch(v) => {
                v.push(p);
                if v.len() < 4 {
                    return true;
                }
                let win = BBox::from_points([v[0], v[1]]);
                let d = v[3].sub(v[2]);
                let locked: std::collections::HashSet<String> = self.doc.layers.iter().filter(|l| l.locked || !l.visible()).map(|l| l.name.clone()).collect();
                self.checkpoint();
                let mut n = 0;
                for e in self.doc.entities.iter_mut().filter(|e| !locked.contains(&e.layer)) {
                    if e.bbox().intersects(&win) && edit::stretch(&mut e.geom, &win, d) {
                        n += 1;
                    }
                }
                self.changed();
                self.info(format!("{n} objeto(s) estirados"));
                false
            }
            Tool::AlignObjs(v) => {
                v.push(p);
                if v.len() < 4 {
                    return true;
                }
                let (s1, t1, s2, t2) = (v[0], v[1], v[2], v[3]);
                let (a, b) = (s2.sub(s1), t2.sub(t1));
                if a.len() < 1e-9 || b.len() < 1e-9 {
                    self.warn("Los puntos de origen (o los de destino) coinciden");
                    return false;
                }
                let rot = a.cross(b).atan2(a.dot(b));
                let n = self.transform_selection(&|q| q.sub(s1).rotate(rot).add(t1), rot, 1.0, false);
                self.info(format!("{n} objeto(s) alineados (giro {:.4}°). Distancia origen {:.3} m, destino {:.3} m.", rot.to_degrees(), a.len(), b.len()));
                false
            }
            Tool::Catchment => {
                let Some((name, tin)) = self.doc.surfaces.iter().find(|s| !s.name.starts_with("Rasante") && s.tin.elevation_at(p).is_some()).map(|s| (s.name.clone(), s.tin.clone())) else {
                    self.warn("El punto está fuera de la superficie");
                    return true;
                };
                match cota_core::cuenca::catchment(&tin, p, 500) {
                    Ok(c) => {
                        self.checkpoint();
                        self.doc.ensure_layer("C-HIDR-CUENCA", 4);
                        self.doc.ensure_layer("C-HIDR-CAUCE", 5);
                        self.put(Geometry::Polyline { pts: c.ring, closed: true, elevation: 0.0 }, Some("C-HIDR-CUENCA"));
                        self.put(Geometry::Polyline3d { pts: c.longest, closed: false }, Some("C-HIDR-CAUCE"));
                        self.changed();
                        self.dialogs.hydro.a = c.area / 10_000.0;
                        self.log.push((theme::ACCENT, format!("Cuenca sobre «{}»: {:.4} ha, recorrido más largo {:.1} m con pendiente media {:.2} %, Tc Kirpich {:.1} min (malla de {:.2} m). El área quedó en HIDROLOGIA.", name, c.area / 10_000.0, c.length, c.slope * 100.0, c.tc_kirpich, c.cell)));
                        if c.open {
                            self.warn("La cuenca toca el borde de la superficie: el área real puede ser mayor. Amplíe el levantamiento o use un modelo de elevación.");
                        }
                    }
                    Err(e) => self.warn(e),
                }
                true
            }
            Tool::PlaceTable(rows) => {
                let (title, rows) = std::mem::take(rows);
                let h = self.doc.settings.th();
                self.checkpoint();
                self.doc.ensure_layer("C-ANNO-TABL", 7);
                for g in cota_core::parcels::table(&title, &rows, p, h) {
                    self.put(g, Some("C-ANNO-TABL"));
                }
                self.changed();
                self.info("Tabla insertada");
                false
            }
            Tool::PlaceBlock { name, scale, rot } => {
                let (n, s, r) = (name.clone(), *scale, *rot);
                self.place_block(&n, p, s, r);
                self.doc.block(&n).is_some()
            }
            Tool::MapPoint => {
                self.tiles.pt = p;
                self.tiles.locate = true;
                false
            }
            Tool::JunctionCenter => {
                self.refs.center = Some(p);
                self.refs.round = true;
                false
            }
            Tool::Tag { kind, at } => {
                let k = *kind;
                self.tag_click(k, at, p)
            }
            Tool::SplitParcel { id, area, pts } => {
                pts.push(p);
                if pts.len() < 3 {
                    return true;
                }
                let Some(e) = self.doc.entities.iter().find(|e| e.id == *id).cloned() else { return false };
                let Some(ring) = closed_ring(&e.geom) else { return false };
                match cota_core::parcels::split_by_area(&ring, pts[2].sub(pts[1]), pts[0], *area) {
                    Ok((a, b)) => {
                        self.checkpoint();
                        self.doc.entities.retain(|x| x.id != e.id);
                        let ids = [a, b].map(|r| {
                            let i = self.put(Geometry::Polyline { pts: r, closed: true, elevation: 0.0 }, Some(&e.layer));
                            ObjRef::Entity(i)
                        });
                        self.selection = ids.to_vec();
                        self.changed();
                        let t = polygon_area(&ring).abs();
                        self.info(format!("Lote dividido: {} y {}", cota_core::parcels::area_text(*area), cota_core::parcels::area_text(t - *area)));
                    }
                    Err(e) => self.warn(e),
                }
                false
            }
            _ => false,
        }
    }

    /// Enter en una herramienta de este módulo.
    pub fn finish_design_tool(&mut self, tool: Tool) {
        match tool {
            Tool::Spline(v) if v.len() >= 2 => {
                self.checkpoint();
                let p3: Vec<_> = v.iter().map(|p| p.with_z(0.0)).collect();
                let pts = edit::spline_through(&p3, false, 12).iter().map(|p| p.xy()).collect();
                self.put(Geometry::Polyline { pts, closed: false, elevation: 0.0 }, None);
                self.changed();
            }
            Tool::Leader(v) if v.len() >= 2 => {
                self.checkpoint();
                let h = self.doc.settings.th();
                let (tip, d) = (v[0], v[1].sub(v[0]).norm());
                let b = tip.add(d.scale(h * 1.2));
                let n = d.perp().scale(h * 0.22);
                self.put(Geometry::Hatch { loops: vec![vec![tip, b.add(n), b.sub(n)]], solid: true, angle: 0.0, spacing: 1.0, cross: false }, None);
                let last = v[v.len() - 1];
                let right = last.x >= v[v.len() - 2].x;
                let t = self.text_value.clone();
                let end = last.add(P2::new(if right { h } else { -h }, 0.0));
                let mut line = v.clone();
                line.push(end);
                self.put(Geometry::Polyline { pts: line, closed: false, elevation: 0.0 }, None);
                let w = t.chars().count() as f64 * h * 0.62;
                self.put(Geometry::Text { p: P2::new(if right { end.x + h * 0.4 } else { end.x - h * 0.4 - w }, end.y - h * 0.5), h, rot: 0.0, text: t }, None);
                self.changed();
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ lotes

    /// LOTE [nombre]: rotula área y nombre, y abre el cuadro de linderos.
    pub fn cmd_parcel(&mut self, name: &str) {
        let rings = self.selected_rings();
        if rings.is_empty() {
            return self.warn("Seleccione primero el contorno cerrado de uno o varios lotes");
        }
        self.checkpoint();
        self.doc.ensure_layer("C-PROP-ROTULO", 7);
        let h = self.doc.settings.th();
        let mut rep = String::new();
        let n = rings.len();
        for (i, (_, r)) in rings.iter().enumerate() {
            let name = match (name.trim(), n) {
                ("", 1) => "Lote".to_string(),
                ("", _) => format!("Lote {}", i + 1),
                (x, 1) => x.to_string(),
                (x, _) => format!("{x} {}", i + 1),
            };
            let area = cota_core::parcels::area_text(polygon_area(r));
            let c = cota_core::parcels::label_point(r);
            for (k, t) in [(0.0, &name), (1.0, &area)] {
                let w = t.chars().count() as f64 * h * 0.62;
                self.put(Geometry::Text { p: P2::new(c.x - w / 2.0, c.y - k * h * 1.6), h, rot: 0.0, text: t.clone() }, Some("C-PROP-ROTULO"));
            }
            for b in cota_core::parcels::boundaries(r) {
                let q = b.p;
                self.put(Geometry::Text { p: P2::new(q.x + h * 0.4, q.y + h * 0.4), h: h * 0.8, rot: 0.0, text: b.from.to_string() }, Some("C-PROP-ROTULO"));
            }
            rep += &cota_core::parcels::report(&name, r);
            rep.push('\n');
        }
        self.changed();
        self.dialogs.report = Some(("Cuadro de linderos".into(), rep));
        self.info("Lotes rotulados. TABLALINDEROS dibuja el cuadro en el plano.");
    }

    pub fn cmd_split_parcel(&mut self, area: Option<f64>) {
        let rings = self.selected_rings();
        match (rings.first(), area) {
            (Some((id, r)), Some(a)) if a > 0.0 && a < polygon_area(r).abs() => {
                let id = *id;
                self.set_tool(Tool::SplitParcel { id, area: a, pts: vec![] });
            }
            (Some((_, r)), _) => {
                let t = polygon_area(r).abs();
                self.warn(format!("Escriba el área del primer lote en m²: DIVIDIRLOTE <área>. El lote mide {:.2} m².", t));
            }
            _ => self.warn("Seleccione primero el contorno cerrado del lote"),
        }
    }

    // ------------------------------------------------------------ tablas en el dibujo

    /// Datos de una tabla para insertarla en el dibujo.
    pub fn table_rows(&mut self, kind: &str) -> Result<(String, Vec<Vec<String>>), String> {
        let st = cota_core::geom::station_text;
        let row = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let al = self.dialogs.alignment.alignment.and_then(|i| self.doc.alignment(i)).or(self.doc.alignments.first()).cloned();
        match kind {
            "CURVAS" => {
                let a = al.ok_or("No hay alineamientos")?;
                let t = a.curve_table();
                if t.is_empty() {
                    return Err("El alineamiento no tiene curvas".into());
                }
                let sp = t.iter().any(|c| c.spiral_in + c.spiral_out > 0.0);
                let mut head = row(&["PI", "Delta", "Sentido", "Radio", "Tangente", "Longitud", "PC", "PT", "Norte PI", "Este PI"]);
                if sp {
                    head.extend(row(&["Le ent.", "Le sal.", "TE", "ET"]));
                }
                let mut rows = vec![head];
                for c in t {
                    let mut r = vec![c.pi_index.to_string(), cota_core::geom::deg_to_dms(c.delta_deg), c.direction.clone(), format!("{:.2}", c.radius), format!("{:.2}", c.tangent), format!("{:.2}", c.length), st(c.sta_pc), st(c.sta_pt), format!("{:.3}", c.pi.y), format!("{:.3}", c.pi.x)];
                    if sp {
                        r.extend([format!("{:.2}", c.spiral_in), format!("{:.2}", c.spiral_out), st(c.sta_te), st(c.sta_et)]);
                    }
                    rows.push(r);
                }
                Ok((format!("ELEMENTOS DE CURVA — {}", a.name), rows))
            }
            "PUNTOS" => {
                let sel: Vec<u32> = self.selection.iter().filter_map(|o| if let ObjRef::Point(n) = o { Some(*n) } else { None }).collect();
                let mut rows = vec![row(&["Punto", "Norte", "Este", "Cota", "Descripción"])];
                rows.extend(self.doc.points.iter().filter(|p| sel.is_empty() || sel.contains(&p.number)).take(500).map(|p| vec![p.number.to_string(), format!("{:.3}", p.northing), format!("{:.3}", p.easting), format!("{:.3}", p.elevation), p.desc.clone()]));
                if rows.len() == 1 {
                    return Err("No hay puntos".into());
                }
                Ok(("CUADRO DE COORDENADAS".into(), rows))
            }
            "TUBOS" => {
                let n = self.dialogs.network.network.and_then(|i| self.doc.pipe_networks.iter().find(|n| n.id == i)).or(self.doc.pipe_networks.first()).ok_or("No hay redes por gravedad")?;
                let mut rows = vec![row(&["Tubo", "De", "A", "Longitud", "Diámetro", "Material", "Pendiente", "Batea inicio", "Batea fin"])];
                for p in &n.pipes {
                    let nm = |i| n.structure(i).map(|s| s.name.clone()).unwrap_or_default();
                    let l = n.pipe_length(p);
                    rows.push(vec![p.name.clone(), nm(p.from), nm(p.to), format!("{:.2}", l), format!("{:.0} mm", p.diameter * 1000.0), p.material.clone(), if l > 0.0 { format!("{:.2} %", (p.inv_start - p.inv_end) / l * 100.0) } else { "-".into() }, format!("{:.3}", p.inv_start), format!("{:.3}", p.inv_end)]);
                }
                Ok((format!("CUADRO DE TUBERÍAS — {}", n.name), rows))
            }
            "POZOS" => {
                let n = self.dialogs.network.network.and_then(|i| self.doc.pipe_networks.iter().find(|n| n.id == i)).or(self.doc.pipe_networks.first()).ok_or("No hay redes por gravedad")?;
                let mut rows = vec![row(&["Pozo", "Norte", "Este", "Cota tapa", "Cota fondo", "Profundidad"])];
                for s in &n.structures {
                    let f = n.structure_invert(s.id).unwrap_or(s.rim);
                    rows.push(vec![s.name.clone(), format!("{:.3}", s.p.y), format!("{:.3}", s.p.x), format!("{:.3}", s.rim), format!("{:.3}", f), format!("{:.2}", s.rim - f)]);
                }
                Ok((format!("CUADRO DE POZOS — {}", n.name), rows))
            }
            "LINDEROS" => {
                let rings = self.selected_rings();
                let (_, r) = rings.first().ok_or("Seleccione primero el contorno cerrado del lote")?;
                let mut rows = vec![row(&["Vértice", "Norte", "Este", "Lindero", "Rumbo", "Distancia"])];
                for b in cota_core::parcels::boundaries(r) {
                    rows.push(vec![b.from.to_string(), format!("{:.3}", b.p.y), format!("{:.3}", b.p.x), format!("{}-{}", b.from, b.to), b.bearing, format!("{:.2}", b.dist)]);
                }
                rows.push(vec!["Área".into(), cota_core::parcels::area_text(polygon_area(r))]);
                Ok(("CUADRO DE LINDEROS".into(), rows))
            }
            _ => Err("INSERTARTABLA CURVAS | PUNTOS | TUBOS | POZOS | LINDEROS".into()),
        }
    }

    pub fn cmd_table(&mut self, kind: &str) {
        match self.table_rows(&kind.to_uppercase()) {
            Ok(t) => self.set_tool(Tool::PlaceTable(t)),
            Err(e) => self.warn(e),
        }
    }

    // ------------------------------------------------------------ peralte y espirales

    pub fn cmd_superelevation(&mut self) {
        let Some(i) = self.doc.corridors.iter().position(|c| Some(c.id) == self.dialogs.corridor.corridor).or(if self.doc.corridors.is_empty() { None } else { Some(0) }) else {
            return self.warn("Cree primero un corredor (comando CORREDOR)");
        };
        let c = self.doc.corridors[i].clone();
        let Some(al) = self.doc.alignment(c.alignment_id).cloned() else { return };
        let (crown, lane) = self.lane_of(c.assembly_id);
        self.checkpoint();
        let se = cota_core::peralte::Superelevation::compute(&al, crown, lane);
        let rep = se.report(&al);
        self.doc.corridors[i].superelevation = Some(se);
        self.doc.rebuild_corridor(c.id);
        self.doc.refresh_alignment(al.id);
        self.changed();
        self.dialogs.report = Some((format!("Peralte — {}", c.name), rep));
        self.info("Peralte aplicado al corredor. Se edita en CORREDOR.");
    }

    /// (bombeo, ancho de calzada a un lado) de un ensamblaje.
    pub fn lane_of(&self, asm: u64) -> (f64, f64) {
        use cota_core::corridor::Subassembly as S;
        let lanes: Vec<(f64, f64)> = self.doc.assemblies.iter().find(|a| a.id == asm).map(|a| a.right.iter().filter_map(|s| if let S::Lane { width, slope, .. } = s { Some((*width, *slope)) } else { None }).collect()).unwrap_or_default();
        let w: f64 = lanes.iter().map(|l| l.0).sum();
        (lanes.first().map(|l| l.1.abs()).filter(|b| *b > 0.0).unwrap_or(0.02), if w > 0.0 { w } else { 3.5 })
    }
}

// ---------------------------------------------------------------- ventanas

fn num(ui: &mut egui::Ui, v: &mut f64, speed: f64, dec: usize) -> bool {
    ui.add(egui::DragValue::new(v).speed(speed).fixed_decimals(dec)).changed()
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    grading(app, ctx);
    sheets(app, ctx);
    if app.dialogs.osnap {
        let mut open = true;
        egui::Window::new("Referencias a objetos").default_pos(egui::pos2(330.0, 520.0)).open(&mut open).resizable(false).show(ctx, |ui| {
            ui.checkbox(&mut app.snap, "Activar (F3)");
            ui.separator();
            for k in crate::snap::Kind::ALL {
                let mut on = app.snaps.has(k);
                if ui.add_enabled(app.snap, egui::Checkbox::new(&mut on, k.label())).changed() {
                    app.snaps.set(k, on);
                }
            }
        });
        app.dialogs.osnap = open;
    }
}

fn grading(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.grading.open {
        return;
    }
    if app.dialogs.grading.cut == 0.0 {
        app.dialogs.grading = GradingDlg { open: true, cut: 1.0, fill: 1.5, width: 60.0, factor: 1.0, ..Default::default() };
    }
    let mut open = true;
    egui::Window::new("Explanación").default_pos(egui::pos2(330.0, 190.0)).open(&mut open).default_width(430.0).show(ctx, |ui| {
        let ring = app.selected_rings().into_iter().next();
        let d = &mut app.dialogs.grading;
        if let Some((id, _)) = &ring {
            if d.pad != Some(*id) {
                d.pad = Some(*id);
                // punto de partida: la cota de la polilínea o la del terreno en el centro
                let c = cota_core::parcels::label_point(&ring.as_ref().unwrap().1);
                let e = app.doc.entities.iter().find(|e| e.id == *id).and_then(|e| if let Geometry::Polyline { elevation, .. } = e.geom { Some(elevation) } else { None }).unwrap_or(0.0);
                d.z = if e != 0.0 { e } else { app.doc.surfaces.iter().find_map(|s| s.tin.elevation_at(c)).unwrap_or(0.0) };
                d.z = (d.z * 1000.0).round() / 1000.0;
            }
        }
        let pad: Option<Vec<P2>> = d.pad.and_then(|i| app.doc.entities.iter().find(|e| e.id == i)).and_then(|e| closed_ring(&e.geom));
        match &pad {
            Some(r) => ui.label(format!("Plataforma: contorno de {} vértices, {}", r.len(), cota_core::parcels::area_text(polygon_area(r)))),
            None => ui.label(RichText::new("Seleccione en el dibujo el contorno cerrado de la plataforma.").color(theme::WARN)),
        };
        if d.ground.map(|g| app.doc.surface(g).is_none()).unwrap_or(true) {
            d.ground = app.doc.surfaces.first().map(|s| s.id);
        }
        ui.add_space(4.0);
        egui::Grid::new("gr").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("Nombre");
            ui.add(egui::TextEdit::singleline(&mut d.name).hint_text("Explanación 1"));
            ui.end_row();
            ui.label("Terreno");
            egui::ComboBox::from_id_salt("gr_s").selected_text(d.ground.and_then(|g| app.doc.surface(g)).map(|s| s.name.clone()).unwrap_or("(sin superficie)".into())).show_ui(ui, |ui| {
                for s in &app.doc.surfaces {
                    ui.selectable_value(&mut d.ground, Some(s.id), &s.name);
                }
            });
            ui.end_row();
            ui.label("Cota de la plataforma (m)");
            num(ui, &mut d.z, 0.05, 3);
            ui.end_row();
            ui.label("Talud de corte (H:1V)");
            num(ui, &mut d.cut, 0.05, 2);
            ui.end_row();
            ui.label("Talud de relleno (H:1V)");
            num(ui, &mut d.fill, 0.05, 2);
            ui.end_row();
            ui.label("Ancho máximo de talud (m)");
            num(ui, &mut d.width, 1.0, 0);
            ui.end_row();
            ui.label("Relleno por m³ de corte").on_hover_text("Metros cúbicos de relleno que rinde cada metro cúbico cortado en banco (compactación y desperdicio)");
            num(ui, &mut d.factor, 0.01, 2);
            ui.end_row();
        });
        d.cut = d.cut.clamp(0.01, 50.0);
        d.fill = d.fill.clamp(0.01, 50.0);
        d.width = d.width.clamp(1.0, 2000.0);
        d.factor = d.factor.clamp(0.1, 3.0);
        ui.add_space(8.0);
        let ready = pad.is_some() && d.ground.is_some();
        let (z, cut, fill, width, factor, ground, name) = (d.z, d.cut, d.fill, d.width, d.factor, d.ground, d.name.clone());
        ui.horizontal(|ui| {
            if ui.add_enabled(ready, egui::Button::new(RichText::new("Crear explanación").strong().color(egui::Color32::WHITE)).fill(theme::PRIMARY)).clicked() {
                app.checkpoint();
                match app.doc.create_grading(&name, pad.as_ref().unwrap(), z, cut, fill, width, ground.unwrap()) {
                    Ok(m) => {
                        app.info(m);
                        app.changed();
                    }
                    Err(e) => {
                        app.undo.pop();
                        app.warn(e);
                    }
                }
            }
            if ui.add_enabled(ready, egui::Button::new("Buscar cota que compensa")).on_hover_text("Cota en la que el corte alcanza justo para el relleno").clicked() {
                let t = app.doc.surface(ground.unwrap()).map(|s| s.tin.clone()).unwrap();
                match cota_core::grading::balance(pad.as_ref().unwrap(), cut, fill, width, factor, &t) {
                    Ok(z) => {
                        app.dialogs.grading.z = (z * 1000.0).round() / 1000.0;
                        app.info(format!("Cota de compensación: {:.3} m", z));
                    }
                    Err(e) => app.warn(e),
                }
            }
        });
    });
    app.dialogs.grading.open = open;
}

fn sheets(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.sheets.open {
        return;
    }
    if app.dialogs.sheets.scale == 0.0 {
        app.dialogs.sheets = SheetsDlg { open: true, alignment: None, paper: 1, scale: 1000.0, overlap: 20.0 };
    }
    let mut open = true;
    egui::Window::new("Hojas planta-perfil").default_pos(egui::pos2(330.0, 190.0)).open(&mut open).default_width(400.0).show(ctx, |ui| {
        let d = &mut app.dialogs.sheets;
        if d.alignment.map(|a| app.doc.alignment(a).is_none()).unwrap_or(true) {
            d.alignment = app.doc.alignments.first().map(|a| a.id);
        }
        let Some(al) = d.alignment.and_then(|a| app.doc.alignment(a)) else {
            ui.label("Cree primero un alineamiento y su vista de perfil.");
            return;
        };
        egui::Grid::new("sh").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("Alineamiento");
            egui::ComboBox::from_id_salt("sh_a").selected_text(&al.name).show_ui(ui, |ui| {
                for a in &app.doc.alignments {
                    ui.selectable_value(&mut d.alignment, Some(a.id), &a.name);
                }
            });
            ui.end_row();
            ui.label("Papel");
            egui::ComboBox::from_id_salt("sh_p").selected_text(cota_core::project::PAPERS[d.paper].0).show_ui(ui, |ui| {
                for (i, p) in cota_core::project::PAPERS.iter().enumerate() {
                    ui.selectable_value(&mut d.paper, i, p.0);
                }
            });
            ui.end_row();
            ui.label("Escala horizontal 1:");
            num(ui, &mut d.scale, 50.0, 0);
            ui.end_row();
            ui.label("Traslape entre hojas (m)");
            num(ui, &mut d.overlap, 1.0, 0);
            ui.end_row();
        });
        d.scale = d.scale.clamp(10.0, 100_000.0);
        d.overlap = d.overlap.max(0.0);
        let (a, p, s, o) = (al.id, d.paper, d.scale, d.overlap);
        ui.add_space(8.0);
        if ui.add(egui::Button::new(RichText::new("Crear hojas").strong().color(egui::Color32::WHITE)).fill(theme::PRIMARY)).clicked() {
            app.make_sheets(a, p, s, o);
        }
        ui.label(RichText::new("Si ya existen, se actualizan. Quedan como presentaciones y se exportan en PLANO.").color(theme::MUTED).size(12.0));
    });
    app.dialogs.sheets.open = open;
}

impl App {
    pub fn make_sheets(&mut self, al: u64, paper: usize, scale: f64, overlap: f64) {
        self.checkpoint();
        match self.doc.create_plan_profile_sheets(al, paper, scale, overlap) {
            Ok((ids, warns)) => {
                self.changed();
                warns.into_iter().for_each(|w| self.warn(w));
                self.active_layout = ids.first().copied();
                self.paper_fit = true;
                self.info(format!("{} hoja(s) planta-perfil listas", ids.len()));
            }
            Err(e) => {
                self.undo.pop();
                self.warn(e);
            }
        }
    }
}
