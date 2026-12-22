//! Entidades CAD, capas, colores y primitivas de dibujo comunes (pantalla, PDF y DXF).
use crate::geom::{point_seg_dist, BBox, P2, P3};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub type Rgb = [u8; 3];

/// Color ACI (AutoCAD Color Index) → RGB aproximado.
pub fn aci_rgb(i: u8) -> Rgb {
    match i {
        1 => [255, 0, 0],
        2 => [255, 255, 0],
        3 => [0, 255, 0],
        4 => [0, 255, 255],
        5 => [0, 0, 255],
        6 => [255, 0, 255],
        7 | 0 => [255, 255, 255],
        8 => [128, 128, 128],
        9 => [192, 192, 192],
        250..=255 => {
            let v = [51u8, 91, 132, 173, 214, 255][(i - 250) as usize];
            [v, v, v]
        }
        _ => {
            let k = i as i32 - 10;
            let hue = (k / 10) as f64 * 15.0;
            let var = k % 10;
            let (v, s) = match var / 2 {
                0 => (1.0, 1.0),
                1 => (0.8, 1.0),
                2 => (0.6, 1.0),
                3 => (0.5, 1.0),
                _ => (0.3, 1.0),
            };
            let s = if var % 2 == 1 { s * 0.5 } else { s };
            hsv(hue, s, v)
        }
    }
}

fn hsv(h: f64, s: f64, v: f64) -> Rgb {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub color: u8,
    pub on: bool,
    pub frozen: bool,
    pub locked: bool,
    pub linetype: String,
    pub lineweight: f32,
    /// Etiquetas de Civil 3D exportadas a una escala de anotación fija (denominador): en las ventanas
    /// su texto se dibuja con altura de papel constante, como hace Civil 3D con sus etiquetas.
    #[serde(default)]
    pub label_scale: Option<f64>,
}

impl Layer {
    pub fn new(name: &str, color: u8) -> Self {
        Layer { name: name.into(), color, on: true, frozen: false, locked: false, linetype: "Continuous".into(), lineweight: 0.25, label_scale: None }
    }
    pub fn visible(&self) -> bool {
        self.on && !self.frozen
    }
}

/// Capas estándar de la plantilla (nombres propios de la oficina).
pub fn default_layers() -> Vec<Layer> {
    vec![
        Layer::new("0", 7),
        Layer::new("C-TOPO", 8),
        Layer::new("C-TOPO-MAYOR", 32),
        Layer::new("C-TOPO-MENOR", 252),
        Layer::new("C-TOPO-PUNTOS", 3),
        Layer::new("C-ROAD-ALIN", 1),
        Layer::new("C-ROAD-PERF", 4),
        Layer::new("C-ROAD-CORR", 30),
        Layer::new("C-ROAD-SECC", 6),
        Layer::new("C-SSWR", 5),
        Layer::new("C-STRM", 150),
        Layer::new("C-WATR", 140),
        Layer::new("C-ANNO", 2),
        Layer::new("C-DIM", 2),
        Layer::new("DEFPOINTS", 7),
    ]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Geometry {
    Line { a: P3, b: P3 },
    Polyline { pts: Vec<P2>, closed: bool, elevation: f64 },
    Polyline3d { pts: Vec<P3>, closed: bool },
    Circle { c: P2, r: f64 },
    /// Ángulos en radianes, antihorario desde el eje X.
    Arc { c: P2, r: f64, a0: f64, a1: f64 },
    Point { p: P3 },
    Text { p: P2, h: f64, rot: f64, text: String },
    Dim { a: P2, b: P2, loc: P2, h: f64 },
    Face3d { pts: [P3; 4] },
}

impl Geometry {
    pub fn type_name(&self) -> &'static str {
        match self {
            Geometry::Line { .. } => "Línea",
            Geometry::Polyline { .. } => "Polilínea",
            Geometry::Polyline3d { .. } => "Polilínea 3D",
            Geometry::Circle { .. } => "Círculo",
            Geometry::Arc { .. } => "Arco",
            Geometry::Point { .. } => "Punto",
            Geometry::Text { .. } => "Texto",
            Geometry::Dim { .. } => "Cota",
            Geometry::Face3d { .. } => "Cara 3D",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub id: u64,
    pub layer: String,
    /// None = PorCapa.
    pub color: Option<u8>,
    pub geom: Geometry,
}

pub fn arc_points(c: P2, r: f64, a0: f64, a1: f64, seg: usize) -> Vec<P2> {
    let mut sweep = a1 - a0;
    while sweep <= 0.0 {
        sweep += 2.0 * PI;
    }
    let n = seg.max(2);
    (0..=n).map(|k| {
        let a = a0 + sweep * k as f64 / n as f64;
        P2::new(c.x + r * a.cos(), c.y + r * a.sin())
    }).collect()
}

impl Entity {
    /// Vértices de "agarre" para referencias a objetos (extremos, centro, nodos).
    pub fn snap_points(&self) -> Vec<P2> {
        match &self.geom {
            Geometry::Line { a, b } => vec![a.xy(), b.xy(), a.xy().lerp(b.xy(), 0.5)],
            Geometry::Polyline { pts, .. } => {
                let mut v = pts.clone();
                for w in pts.windows(2) {
                    v.push(w[0].lerp(w[1], 0.5));
                }
                v
            }
            Geometry::Polyline3d { pts, .. } => pts.iter().map(|p| p.xy()).collect(),
            Geometry::Circle { c, r } => vec![*c, P2::new(c.x + r, c.y), P2::new(c.x - r, c.y), P2::new(c.x, c.y + r), P2::new(c.x, c.y - r)],
            Geometry::Arc { c, r, a0, a1 } => {
                let p = arc_points(*c, *r, *a0, *a1, 2);
                vec![*c, p[0], p[1], p[2]]
            }
            Geometry::Point { p } => vec![p.xy()],
            Geometry::Text { p, .. } => vec![*p],
            Geometry::Dim { a, b, .. } => vec![*a, *b],
            Geometry::Face3d { pts } => pts.iter().map(|p| p.xy()).collect(),
        }
    }

    pub fn outline(&self) -> Vec<Vec<P2>> {
        match &self.geom {
            Geometry::Line { a, b } => vec![vec![a.xy(), b.xy()]],
            Geometry::Polyline { pts, closed, .. } => {
                let mut v = pts.clone();
                if *closed && !v.is_empty() {
                    v.push(v[0]);
                }
                vec![v]
            }
            Geometry::Polyline3d { pts, closed } => {
                let mut v: Vec<P2> = pts.iter().map(|p| p.xy()).collect();
                if *closed && !v.is_empty() {
                    v.push(v[0]);
                }
                vec![v]
            }
            Geometry::Circle { c, r } => vec![arc_points(*c, *r, 0.0, 2.0 * PI, 64)],
            Geometry::Arc { c, r, a0, a1 } => vec![arc_points(*c, *r, *a0, *a1, 48)],
            Geometry::Point { p } => vec![vec![p.xy()]],
            Geometry::Text { p, h, rot, text } => {
                let w = text.chars().count() as f64 * h * 0.62;
                let d = P2::new(rot.cos(), rot.sin());
                let up = d.perp();
                vec![vec![*p, p.add(d.scale(w)), p.add(d.scale(w)).add(up.scale(*h)), p.add(up.scale(*h)), *p]]
            }
            Geometry::Dim { a, b, loc, .. } => {
                let (da, db) = dim_line(*a, *b, *loc);
                vec![vec![*a, da], vec![*b, db], vec![da, db]]
            }
            Geometry::Face3d { pts } => vec![vec![pts[0].xy(), pts[1].xy(), pts[2].xy(), pts[3].xy(), pts[0].xy()]],
        }
    }

    pub fn bbox(&self) -> BBox {
        let mut b = BBox::empty();
        for pl in self.outline() {
            for p in pl {
                b.add(p);
            }
        }
        b
    }

    /// Distancia del punto a la entidad (para selección).
    pub fn hit_distance(&self, p: P2) -> f64 {
        let mut best = f64::INFINITY;
        if let Geometry::Text { .. } = self.geom {
            let b = self.bbox();
            if b.contains(p) {
                return 0.0;
            }
        }
        for pl in self.outline() {
            if pl.len() == 1 {
                best = best.min(pl[0].dist(p));
            }
            for w in pl.windows(2) {
                best = best.min(point_seg_dist(p, w[0], w[1]).0);
            }
        }
        best
    }

    pub fn transform(&mut self, f: &dyn Fn(P2) -> P2, rot: f64, scale: f64) {
        let t3 = |p: P3| {
            let q = f(p.xy());
            P3::new(q.x, q.y, p.z)
        };
        match &mut self.geom {
            Geometry::Line { a, b } => {
                *a = t3(*a);
                *b = t3(*b);
            }
            Geometry::Polyline { pts, .. } => pts.iter_mut().for_each(|p| *p = f(*p)),
            Geometry::Polyline3d { pts, .. } => pts.iter_mut().for_each(|p| *p = t3(*p)),
            Geometry::Circle { c, r } => {
                *c = f(*c);
                *r *= scale;
            }
            Geometry::Arc { c, r, a0, a1 } => {
                *c = f(*c);
                *r *= scale;
                *a0 += rot;
                *a1 += rot;
            }
            Geometry::Point { p } => *p = t3(*p),
            Geometry::Text { p, h, rot: r, .. } => {
                *p = f(*p);
                *h *= scale;
                *r += rot;
            }
            Geometry::Dim { a, b, loc, h } => {
                *a = f(*a);
                *b = f(*b);
                *loc = f(*loc);
                *h *= scale;
            }
            Geometry::Face3d { pts } => pts.iter_mut().for_each(|p| *p = t3(*p)),
        }
    }

    pub fn length(&self) -> f64 {
        self.outline().iter().map(|pl| crate::geom::polyline_length(pl)).sum()
    }
}

/// Extremos de la línea de cota alineada.
pub fn dim_line(a: P2, b: P2, loc: P2) -> (P2, P2) {
    let d = b.sub(a).norm();
    let n = d.perp();
    let off = loc.sub(a).dot(n);
    (a.add(n.scale(off)), b.add(n.scale(off)))
}

/// Ventana (viewport) de una presentación importada: posición en el papel (mm) y vista del modelo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaperViewport {
    pub center: P2,
    pub w: f64,
    pub h: f64,
    pub view_center: P2,
    pub view_height: f64,
    /// Giro de la vista (radianes).
    pub twist: f64,
}

impl PaperViewport {
    /// mm de papel por unidad de modelo.
    pub fn k(&self) -> f64 {
        if self.view_height > 0.0 {
            self.h / self.view_height
        } else {
            1.0
        }
    }
    /// Modelo → papel.
    pub fn to_paper(&self, m: P2) -> P2 {
        let k = self.k();
        let d = m.sub(self.view_center).rotate(self.twist);
        P2::new(self.center.x + d.x * k, self.center.y + d.y * k)
    }
    /// Caja del modelo visible en la ventana.
    pub fn model_window(&self) -> BBox {
        let k = self.k();
        let (hw, hh) = (self.w / k / 2.0, self.h / k / 2.0);
        let r = hw.hypot(hh);
        if self.twist.abs() > 1e-9 {
            BBox::from_points([P2::new(self.view_center.x - r, self.view_center.y - r), P2::new(self.view_center.x + r, self.view_center.y + r)])
        } else {
            BBox::from_points([P2::new(self.view_center.x - hw, self.view_center.y - hh), P2::new(self.view_center.x + hw, self.view_center.y + hh)])
        }
    }
    pub fn scale_den(&self) -> f64 {
        1000.0 / self.k()
    }
}

/// Espacio papel importado de un DWG/DXF: hoja, entidades del papel (cajetín, notas) y ventanas.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PaperSpace {
    pub sheet_min: P2,
    pub sheet_max: P2,
    pub entities: Vec<Entity>,
    pub viewports: Vec<PaperViewport>,
}

// ------------------ Primitivas de dibujo ------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObjRef {
    Entity(u64),
    Point(u32),
    Surface(u64),
    Alignment(u64),
    ProfileView(u64),
    Corridor(u64),
    SectionView(u64),
    Structure(u64, u64),
    Pipe(u64, u64),
    PNode(u64, u64),
    PPipe(u64, u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PrimKind {
    Poly { pts: Vec<P2>, closed: bool },
    Text { p: P2, h: f64, rot: f64, s: String, align: Align },
    Tri { pts: [P2; 3] },
    Circle { c: P2, r: f64 },
    /// Símbolo de punto (X) de tamaño fijo en pantalla.
    Marker { p: P2 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prim {
    pub kind: PrimKind,
    pub color: Rgb,
    pub width: f32,
    pub layer: String,
    pub owner: Option<ObjRef>,
    /// cota (para exportar en 3D: puntos y polilíneas a cota)
    pub z: Option<f64>,
}

impl Prim {
    pub fn poly(pts: Vec<P2>, color: Rgb, layer: &str, owner: Option<ObjRef>) -> Self {
        Prim { kind: PrimKind::Poly { pts, closed: false }, color, width: 1.0, layer: layer.into(), owner, z: None }
    }
    pub fn line(a: P2, b: P2, color: Rgb, layer: &str, owner: Option<ObjRef>) -> Self {
        Prim::poly(vec![a, b], color, layer, owner)
    }
    pub fn text(p: P2, h: f64, rot: f64, s: impl Into<String>, color: Rgb, align: Align, layer: &str, owner: Option<ObjRef>) -> Self {
        Prim { kind: PrimKind::Text { p, h, rot, s: s.into(), align }, color, width: 1.0, layer: layer.into(), owner, z: None }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    pub fn at_z(mut self, z: f64) -> Self {
        self.z = Some(z);
        self
    }
    pub fn bbox(&self) -> BBox {
        match &self.kind {
            PrimKind::Poly { pts, .. } => BBox::from_points(pts.iter().copied()),
            PrimKind::Text { p, h, s, .. } => {
                let w = s.chars().count() as f64 * h * 0.62;
                BBox::from_points([*p, P2::new(p.x + w, p.y + h), P2::new(p.x - w, p.y - h)])
            }
            PrimKind::Tri { pts } => BBox::from_points(pts.iter().copied()),
            PrimKind::Circle { c, r } => BBox::from_points([P2::new(c.x - r, c.y - r), P2::new(c.x + r, c.y + r)]),
            PrimKind::Marker { p } => BBox::from_points([*p]),
        }
    }
}

pub fn entity_prims(e: &Entity, layer_color: u8) -> Vec<Prim> {
    let color = aci_rgb(e.color.unwrap_or(layer_color));
    let owner = Some(ObjRef::Entity(e.id));
    let mut out = Vec::new();
    match &e.geom {
        Geometry::Text { p, h, rot, text } => {
            out.push(Prim::text(*p, *h, *rot, text.clone(), color, Align::Left, &e.layer, owner));
        }
        Geometry::Point { p } => {
            out.push(Prim { kind: PrimKind::Marker { p: p.xy() }, color, width: 1.0, layer: e.layer.clone(), owner, z: Some(p.z) });
        }
        Geometry::Circle { c, r } => out.push(Prim { kind: PrimKind::Circle { c: *c, r: *r }, color, width: 1.0, layer: e.layer.clone(), owner, z: None }),
        Geometry::Dim { a, b, loc, h } => {
            for pl in e.outline() {
                out.push(Prim::poly(pl, color, &e.layer, owner));
            }
            let (da, db) = dim_line(*a, *b, *loc);
            let mid = da.lerp(db, 0.5);
            let mut ang = (db.y - da.y).atan2(db.x - da.x);
            if ang > PI / 2.0 + 1e-9 || ang < -PI / 2.0 {
                ang += PI;
            }
            let up = P2::new(-ang.sin(), ang.cos()).scale(h * 0.4);
            out.push(Prim::text(mid.add(up), *h, ang, format!("{:.2}", a.dist(*b)), color, Align::Center, &e.layer, owner));
            // flechas (ticks oblicuos)
            for q in [da, db] {
                let t = P2::new((ang + PI / 4.0).cos(), (ang + PI / 4.0).sin()).scale(h * 0.5);
                out.push(Prim::line(q.sub(t), q.add(t), color, &e.layer, owner));
            }
        }
        Geometry::Polyline { elevation, .. } => {
            for pl in e.outline() {
                out.push(Prim::poly(pl, color, &e.layer, owner).at_z(*elevation));
            }
        }
        _ => {
            for pl in e.outline() {
                out.push(Prim::poly(pl, color, &e.layer, owner));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aci_basics() {
        assert_eq!(aci_rgb(1), [255, 0, 0]);
        assert_eq!(aci_rgb(7), [255, 255, 255]);
        let _ = aci_rgb(32);
        let e = Entity { id: 1, layer: "0".into(), color: None, geom: Geometry::Line { a: P3::new(0., 0., 0.), b: P3::new(10., 0., 0.) } };
        assert!((e.hit_distance(P2::new(5.0, 2.0)) - 2.0).abs() < 1e-12);
        assert!((e.length() - 10.0).abs() < 1e-12);
    }
}
