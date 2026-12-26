//! Estilos de etiqueta: plantillas con campos («{nombre} Ø{diametro:0}») y etiquetas sueltas que se
//! recalculan solas cuando cambia aquello que anotan.
use crate::cad::{aci_rgb, Align, Geometry, ObjRef, Prim};
use crate::geom::{azimuth, bearing_text, polygon_area, station_text, P2};
use crate::project::Project;
use serde::{Deserialize, Serialize};

/// Plantillas del dibujo. Vacía = la etiqueta de siempre.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Styles {
    pub point: String,
    pub structure: String,
    pub pipe: String,
    pub node: String,
    pub ppipe: String,
    pub spot: String,
    pub station: String,
    pub segment: String,
    pub area: String,
}

pub struct KindInfo {
    pub name: &'static str,
    pub default: &'static str,
    pub fields: &'static [&'static str],
}

pub const KINDS: [KindInfo; 9] = [
    KindInfo { name: "Puntos", default: "{numero}|{cota:2}|{descripcion}", fields: &["numero", "cota", "descripcion", "norte", "este"] },
    KindInfo { name: "Pozos y sumideros", default: "{nombre}|T {tapa:2} / F {fondo:2}", fields: &["nombre", "tapa", "fondo", "profundidad", "diametro", "norte", "este"] },
    KindInfo { name: "Tubería por gravedad", default: "{nombre} Ø{diametro:0} L={longitud:1} S={pendiente:2}%", fields: &["nombre", "diametro", "pulgadas", "longitud", "pendiente", "material", "batea_ini", "batea_fin"] },
    KindInfo { name: "Nodos a presión", default: "{nombre} ({tipo})", fields: &["nombre", "tipo", "terreno", "demanda", "norte", "este"] },
    KindInfo { name: "Tubería a presión", default: "{nombre} Ø{diametro:0} {material}", fields: &["nombre", "diametro", "pulgadas", "longitud", "material"] },
    KindInfo { name: "Cota de superficie", default: "{cota:2}", fields: &["cota", "pendiente", "superficie", "norte", "este"] },
    KindInfo { name: "Abscisa y desplazamiento", default: "{abscisa}|{desplazamiento:2} {lado}", fields: &["abscisa", "desplazamiento", "lado", "eje", "rasante", "norte", "este"] },
    KindInfo { name: "Lindero", default: "{rumbo}|{distancia:2} m", fields: &["rumbo", "azimut", "distancia", "radio", "delta"] },
    KindInfo { name: "Área", default: "A = {area:2} m²", fields: &["area", "hectareas", "perimetro"] },
];

impl Styles {
    pub fn get(&self, k: usize) -> &str {
        let s = [&self.point, &self.structure, &self.pipe, &self.node, &self.ppipe, &self.spot, &self.station, &self.segment, &self.area][k];
        if s.trim().is_empty() { KINDS[k].default } else { s }
    }
    pub fn slot(&mut self, k: usize) -> &mut String {
        match k {
            0 => &mut self.point,
            1 => &mut self.structure,
            2 => &mut self.pipe,
            3 => &mut self.node,
            4 => &mut self.ppipe,
            5 => &mut self.spot,
            6 => &mut self.station,
            7 => &mut self.segment,
            _ => &mut self.area,
        }
    }
    pub fn custom(&self, k: usize) -> bool {
        let s = [&self.point, &self.structure, &self.pipe, &self.node, &self.ppipe, &self.spot, &self.station, &self.segment, &self.area][k];
        !s.trim().is_empty()
    }
}

pub enum Val {
    Num(f64, usize),
    Text(String),
}

/// Qué anota una etiqueta suelta.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    /// Cota de una superficie en el punto señalado.
    Spot { surface: u64 },
    /// Abscisa y desplazamiento respecto a un eje.
    Station { alignment: u64 },
    /// Tramo `seg` de una línea o polilínea.
    Segment { entity: u64, seg: usize },
    /// Área de un contorno.
    Area { entity: u64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    pub id: u64,
    pub target: Target,
    /// Lo que se anota y dónde se escribe (si están separados se une con una línea).
    pub at: P2,
    pub text: P2,
    /// Plantilla propia; vacía = la del estilo.
    #[serde(default)]
    pub style: String,
}

/// Renglones de una plantilla: «|» o salto de línea separa renglones; un renglón cuyos campos quedaron
/// todos vacíos no se escribe. Un campo desconocido se deja a la vista para que se note el error.
pub fn fill(t: &str, get: &dyn Fn(&str) -> Option<Val>) -> Vec<String> {
    let mut out = Vec::new();
    for line in t.split(['|', '\n']) {
        let (mut s, mut rest, mut fields, mut full) = (String::new(), line, 0, 0);
        while let Some(i) = rest.find('{') {
            s += &rest[..i];
            let Some(j) = rest[i..].find('}').map(|j| i + j) else {
                s += &rest[i..];
                rest = "";
                break;
            };
            let (name, dec) = match rest[i + 1..j].split_once(':') {
                Some((n, d)) => (n.trim(), d.trim().parse::<usize>().ok().map(|d| d.min(9))),
                None => (rest[i + 1..j].trim(), None),
            };
            match get(&name.to_lowercase()) {
                Some(v) => {
                    let v = match v {
                        Val::Num(x, d) if x.is_finite() => {
                            let t = format!("{x:.*}", dec.unwrap_or(d));
                            // «-0.00» se lee como un error
                            if t.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') { t.trim_start_matches('-').to_string() } else { t }
                        }
                        Val::Num(..) => String::new(),
                        Val::Text(t) => t,
                    };
                    fields += 1;
                    full += !v.trim().is_empty() as usize;
                    s += &v;
                }
                None => {
                    fields += 1;
                    full += 1;
                    s += &rest[i..=j];
                }
            }
            rest = &rest[j + 1..];
        }
        s += rest;
        if !s.trim().is_empty() && (fields == 0 || full > 0) {
            out.push(s);
        }
    }
    out
}

/// Campos de la plantilla que no existen para ese tipo de etiqueta.
pub fn unknown(k: usize, t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i..].find('}') else {
            v.push(rest[i..].to_string());
            break;
        };
        let n = rest[i + 1..i + j].split(':').next().unwrap_or("").trim().to_lowercase();
        if !KINDS[k].fields.contains(&n.as_str()) {
            v.push(n);
        }
        rest = &rest[i + j + 1..];
    }
    v
}

/// Tramo de una entidad: extremos y, si es arco, radio y ángulo.
fn segment(g: &Geometry, seg: usize) -> Option<(P2, P2, Option<(f64, f64)>)> {
    match g {
        Geometry::Line { a, b } => Some((a.xy(), b.xy(), None)),
        Geometry::Polyline { pts, closed, .. } => {
            let n = pts.len();
            (seg + 1 < n || (*closed && seg < n)).then(|| (pts[seg], pts[(seg + 1) % n], None))
        }
        Geometry::Polyline3d { pts, closed } => {
            let n = pts.len();
            (seg + 1 < n || (*closed && seg < n)).then(|| (pts[seg].xy(), pts[(seg + 1) % n].xy(), None))
        }
        Geometry::Arc { c, r, a0, a1 } => {
            let d = (a1 - a0).rem_euclid(std::f64::consts::TAU);
            let p = |a: f64| c.add(P2::new(a.cos(), a.sin()).scale(*r));
            Some((p(*a0), p(*a1), Some((*r, d))))
        }
        _ => None,
    }
}

impl Project {
    /// Etiqueta nueva sobre un objeto o superficie. `p` es donde se hizo clic.
    pub fn add_tag(&mut self, target: Target, at: P2, text: P2) -> Result<u64, String> {
        let t = Tag { id: 0, target, at, text, style: String::new() };
        if self.tag_lines(&t).is_none() {
            return Err(match &t.target {
                Target::Spot { .. } => "El punto está fuera de la superficie",
                Target::Station { .. } => "El punto no queda frente al eje",
                _ => "Ese objeto no se puede etiquetar",
            }.into());
        }
        let id = self.new_id();
        self.ensure_layer("C-ANNO-ETIQ", 2);
        self.tags.push(Tag { id, ..t });
        Ok(id)
    }

    /// Tramo de una entidad más cercano a un punto.
    pub fn nearest_segment(&self, entity: u64, p: P2) -> Option<usize> {
        let e = self.entities.iter().find(|e| e.id == entity)?;
        (0..100_000).map_while(|i| segment(&e.geom, i).filter(|_| i == 0 || !matches!(e.geom, Geometry::Line { .. } | Geometry::Arc { .. })).map(|s| (i, crate::geom::point_seg_dist(p, s.0, s.1).0))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }

    /// Texto actual de una etiqueta. None si lo que anotaba ya no existe.
    pub fn tag_lines(&self, t: &Tag) -> Option<Vec<String>> {
        let st = |k: usize| if t.style.trim().is_empty() { self.styles.get(k).to_string() } else { t.style.clone() };
        let xy = |f: &str| match f {
            "norte" => Some(Val::Num(t.at.y, 3)),
            "este" => Some(Val::Num(t.at.x, 3)),
            _ => None,
        };
        match &t.target {
            Target::Spot { surface } => {
                let s = self.surface(*surface)?;
                let z = s.tin.elevation_at(t.at)?;
                Some(fill(&st(5), &|f| match f {
                    "cota" => Some(Val::Num(z, 2)),
                    "pendiente" => Some(Val::Num(s.tin.slope_at(t.at).map(|x| x.0 * 100.0).unwrap_or(0.0), 1)),
                    "superficie" => Some(Val::Text(s.name.clone())),
                    f => xy(f),
                }))
            }
            Target::Station { alignment } => {
                let a = self.alignment(*alignment)?;
                let (sta, off) = a.station_offset(t.at)?;
                Some(fill(&st(6), &|f| match f {
                    "abscisa" => Some(Val::Text(station_text(sta))),
                    "desplazamiento" => Some(Val::Num(off.abs(), 2)),
                    "lado" => Some(Val::Text(if off.abs() < 5e-4 { "eje" } else if off > 0.0 { "der." } else { "izq." }.into())),
                    "eje" => Some(Val::Text(a.name.clone())),
                    "rasante" => {
                        let of = |d: bool| self.profiles.iter().find(|p| p.alignment_id == a.id && matches!(p.kind, crate::profile::ProfileKind::Layout { .. }) == d);
                        Some(of(true).or(of(false)).and_then(|p| p.elevation_at(sta)).map(|z| Val::Num(z, 2)).unwrap_or(Val::Text(String::new())))
                    }
                    f => xy(f),
                }))
            }
            Target::Segment { entity, seg } => {
                let e = self.entities.iter().find(|e| e.id == *entity)?;
                let (a, b, arc) = segment(&e.geom, *seg)?;
                let az = azimuth(a, b);
                Some(fill(&st(7), &|f| match f {
                    "rumbo" => Some(Val::Text(bearing_text(az))),
                    "azimut" => Some(Val::Text(crate::geom::deg_to_dms(az.to_degrees().rem_euclid(360.0)))),
                    "distancia" => Some(Val::Num(arc.map(|(r, d)| r * d).unwrap_or(a.dist(b)), 2)),
                    "radio" => Some(arc.map(|x| Val::Num(x.0, 2)).unwrap_or(Val::Text(String::new()))),
                    "delta" => Some(arc.map(|x| Val::Text(crate::geom::deg_to_dms(x.1.to_degrees()))).unwrap_or(Val::Text(String::new()))),
                    _ => None,
                }))
            }
            Target::Area { entity } => {
                let e = self.entities.iter().find(|e| e.id == *entity)?;
                let ring: Vec<P2> = match &e.geom {
                    Geometry::Polyline { pts, closed, .. } if *closed || pts.first()?.dist(*pts.last()?) < 1e-6 => pts.clone(),
                    Geometry::Polyline3d { pts, closed: true } => pts.iter().map(|p| p.xy()).collect(),
                    Geometry::Circle { .. } => vec![],
                    Geometry::Hatch { loops, .. } => loops.first()?.clone(),
                    _ => return None,
                };
                let (area, per) = match &e.geom {
                    Geometry::Circle { r, .. } => (std::f64::consts::PI * r * r, std::f64::consts::TAU * r),
                    _ => (polygon_area(&ring).abs(), (0..ring.len()).map(|i| ring[i].dist(ring[(i + 1) % ring.len()])).sum()),
                };
                Some(fill(&st(8), &|f| match f {
                    "area" => Some(Val::Num(area, 2)),
                    "hectareas" => Some(Val::Num(area / 10_000.0, 4)),
                    "perimetro" => Some(Val::Num(per, 2)),
                    _ => None,
                }))
            }
        }
    }

    pub fn render_tags(&self) -> Vec<Prim> {
        let layer = "C-ANNO-ETIQ";
        if self.tags.is_empty() || !self.layer_visible(layer) {
            return vec![];
        }
        let col = aci_rgb(self.layer_color(layer));
        let th = self.settings.th() * 0.8;
        let mut out = Vec::new();
        for t in &self.tags {
            let o = Some(ObjRef::Tag(t.id));
            let Some(lines) = self.tag_lines(t) else {
                out.push(Prim::text(t.text, th, 0.0, "????".to_string(), [240, 96, 88], Align::Left, layer, o));
                continue;
            };
            // el lindero se escribe a lo largo de su tramo mientras no se haya movido
            if let Target::Segment { entity, seg } = &t.target {
                if t.text.dist(t.at) < 1e-9 {
                    if let Some((a, b, _)) = self.entities.iter().find(|e| e.id == *entity).and_then(|e| segment(&e.geom, *seg)) {
                        let mut ang = (b.y - a.y).atan2(b.x - a.x);
                        if ang > std::f64::consts::FRAC_PI_2 + 1e-9 || ang <= -std::f64::consts::FRAC_PI_2 {
                            ang += std::f64::consts::PI;
                        }
                        let up = P2::new(-ang.sin(), ang.cos());
                        let mid = a.lerp(b, 0.5);
                        for (i, l) in lines.iter().enumerate() {
                            // el primer renglón encima de la línea y los demás debajo
                            let d = if i == 0 { th * 0.5 } else { -th * (1.4 + 1.4 * (i as f64 - 1.0)) };
                            out.push(Prim::text(mid.add(up.scale(d)), th, ang, l.clone(), col, Align::Center, layer, o));
                        }
                        continue;
                    }
                }
            }
            let far = t.at.dist(t.text) > th * 0.5;
            if far {
                out.push(Prim::line(t.at, t.text, col, layer, o));
            }
            if !matches!(t.target, Target::Area { .. }) {
                let k = th * 0.35;
                out.push(Prim::line(t.at.add(P2::new(-k, 0.0)), t.at.add(P2::new(k, 0.0)), col, layer, o));
                out.push(Prim::line(t.at.add(P2::new(0.0, -k)), t.at.add(P2::new(0.0, k)), col, layer, o));
            }
            let left = far && t.text.x < t.at.x;
            for (i, l) in lines.iter().enumerate() {
                let p = t.text.add(P2::new(if left { -th * 0.4 } else { th * 0.4 }, th * 0.25 - th * 1.35 * i as f64));
                out.push(Prim::text(p, th, 0.0, l.clone(), col, if left { Align::Right } else { Align::Left }, layer, o));
            }
        }
        out
    }
}
