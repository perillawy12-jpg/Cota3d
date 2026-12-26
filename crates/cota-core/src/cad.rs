//! Entidades CAD, capas, colores y primitivas de dibujo comunes (pantalla, PDF y DXF).
use crate::geom::{point_seg_dist, BBox, P2, P3};
use std::sync::Arc;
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
    /// Sombreado: contornos cerrados (regla par-impar, los interiores son islas). Sólido, o líneas
    /// paralelas a `angle` (radianes) cada `spacing` unidades; `cross` agrega la familia perpendicular.
    Hatch { loops: Vec<Vec<P2>>, solid: bool, angle: f64, spacing: f64, #[serde(default)] cross: bool },
    /// Malla de caras planas (edificios, terrenos, sólidos): cada cara es un polígono de índices.
    Mesh { v: Vec<P3>, faces: Vec<Vec<u32>> },
    /// Imagen ráster (ortofoto, escaneo): `u` y `v` son los lados completos, en unidades del dibujo.
    Image { path: String, p: P2, u: P2, v: P2 },
    /// Inserción de un bloque. La definición va aparte (`Project::blocks`) y aquí queda solo un puntero.
    Insert(Box<Insert>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Insert {
    pub name: String,
    pub p: P2,
    pub sx: f64,
    pub sy: f64,
    pub sz: f64,
    pub rot: f64,
    #[serde(default)]
    pub attribs: Vec<Attrib>,
    #[serde(skip)]
    pub def: Option<Arc<BlockDef>>,
}

/// Atributo de una inserción: el valor editable y dónde se escribe (coordenadas del dibujo).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attrib {
    pub tag: String,
    pub text: String,
    pub p: P2,
    pub h: f64,
    pub rot: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AttDef {
    pub tag: String,
    pub prompt: String,
    pub default: String,
    pub p: P2,
    pub h: f64,
    pub rot: f64,
}

/// Definición de bloque. Las entidades en la capa «0» toman la capa de la inserción, y el color 0
/// («PorBloque») toma su color.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockDef {
    pub name: String,
    pub base: P2,
    pub entities: Vec<Entity>,
    #[serde(default)]
    pub attdefs: Vec<AttDef>,
    /// Caja y número de objetos una vez abierto del todo: se calculan una vez (hay planos con miles de
    /// inserciones del mismo bloque, y archivos dañados con bloques dentro de bloques que no acaban).
    #[serde(skip)]
    cache: std::sync::OnceLock<(BBox, u64)>,
}

/// Tope de objetos al abrir una inserción.
pub const MAX_FLAT: u64 = 3_000_000;

impl BlockDef {
    pub fn new(name: &str, base: P2, entities: Vec<Entity>, attdefs: Vec<AttDef>) -> Self {
        BlockDef { name: name.into(), base, entities, attdefs, cache: Default::default() }
    }
    fn stats(&self) -> (BBox, u64) {
        *self.cache.get_or_init(|| {
            let (mut b, mut n) = (BBox::empty(), 0u64);
            for e in &self.entities {
                b.merge(&e.bbox());
                n = n.saturating_add(match &e.geom {
                    Geometry::Insert(i) => i.def.as_ref().map(|d| d.stats().1).unwrap_or(0) + i.attribs.len() as u64,
                    _ => 1,
                });
            }
            (b, n)
        })
    }
    /// Objetos simples que contiene, contando los de los bloques anidados.
    pub fn total(&self) -> u64 {
        self.stats().1
    }
    /// ¿Contiene, directa o indirectamente, una inserción de `name`?
    pub fn uses(&self, name: &str) -> bool {
        // cada definición se mira una vez: recorrer todas las copias sería exponencial
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![self];
        while let Some(d) = stack.pop() {
            for e in &d.entities {
                if let Geometry::Insert(i) = &e.geom {
                    if i.name.eq_ignore_ascii_case(name) {
                        return true;
                    }
                    if let Some(x) = i.def.as_deref().filter(|_| seen.insert(i.name.to_lowercase())) {
                        stack.push(x);
                    }
                }
            }
        }
        false
    }
}

/// Dos inserciones son iguales si se ven igual en el archivo; la definición se compara aparte, en la tabla.
impl PartialEq for Insert {
    fn eq(&self, o: &Self) -> bool {
        (&self.name, self.p, self.sx, self.sy, self.sz, self.rot, &self.attribs) == (&o.name, o.p, o.sx, o.sy, o.sz, o.rot, &o.attribs)
    }
}

impl Insert {
    pub fn aff(&self, z: f64) -> Aff {
        let base = self.def.as_ref().map(|d| d.base).unwrap_or_default();
        Aff::insert(self.p.with_z(z), base.with_z(0.0), self.sx, self.sy, self.sz, self.rot)
    }
    /// Caja de la definición transformada (cuatro esquinas), sin expandirla.
    fn corners(&self) -> Vec<P2> {
        let b = self.def.as_ref().map(|d| d.stats().0).unwrap_or(BBox::empty());
        if b.is_empty() {
            return vec![self.p];
        }
        let x = self.aff(0.0);
        [b.min, P2::new(b.max.x, b.min.y), b.max, P2::new(b.min.x, b.max.y)].iter().map(|q| x.p(*q)).collect()
    }
}

/// Transformación afín 2D (más escala y desplazamiento en Z) de una inserción de bloque.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aff {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
    pub sz: f64,
    pub oz: f64,
}

impl Aff {
    pub fn id() -> Self {
        Aff { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0, sz: 1.0, oz: 0.0 }
    }
    pub fn p(&self, q: P2) -> P2 {
        P2::new(self.a * q.x + self.c * q.y + self.e, self.b * q.x + self.d * q.y + self.f)
    }
    pub fn p3(&self, q: P3) -> P3 {
        let r = self.p(q.xy());
        P3::new(r.x, r.y, q.z * self.sz + self.oz)
    }
    pub fn det(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }
    pub fn scale(&self) -> f64 {
        self.det().abs().sqrt()
    }
    /// ¿Conserva las formas? (giro, traslación, escala igual en X y Y, con o sin reflejo)
    pub fn uniform(&self) -> bool {
        let sx = self.a.hypot(self.b);
        let sy = self.c.hypot(self.d);
        let m = sx.max(sy).max(1e-12);
        (sx - sy).abs() < 1e-9 * m && (self.a * self.c + self.b * self.d).abs() < 1e-9 * m * m
    }
    /// Dirección (radianes) de un ángulo después de la transformación.
    pub fn dir(&self, ang: f64) -> f64 {
        let v = P2::new(ang.cos(), ang.sin());
        (self.b * v.x + self.d * v.y).atan2(self.a * v.x + self.c * v.y)
    }
    /// self ∘ o (primero o, luego self)
    pub fn then_parent(&self, parent: &Aff) -> Aff {
        Aff {
            a: parent.a * self.a + parent.c * self.b,
            b: parent.b * self.a + parent.d * self.b,
            c: parent.a * self.c + parent.c * self.d,
            d: parent.b * self.c + parent.d * self.d,
            e: parent.a * self.e + parent.c * self.f + parent.e,
            f: parent.b * self.e + parent.d * self.f + parent.f,
            sz: self.sz * parent.sz,
            oz: self.oz * parent.sz + parent.oz,
        }
    }
    pub fn inverse(&self) -> Option<Aff> {
        let d = self.det();
        if d.abs() < 1e-300 || self.sz == 0.0 {
            return None;
        }
        let (a, b, c, dd) = (self.d / d, -self.b / d, -self.c / d, self.a / d);
        Some(Aff { a, b, c, d: dd, e: -(a * self.e + c * self.f), f: -(b * self.e + dd * self.f), sz: 1.0 / self.sz, oz: -self.oz / self.sz })
    }
    pub fn insert(ins: P3, base: P3, sx: f64, sy: f64, sz: f64, rot: f64) -> Aff {
        let (s, c) = rot.sin_cos();
        let (a, b, cc, d) = (c * sx, s * sx, -s * sy, c * sy);
        Aff { a, b, c: cc, d, e: ins.x - (a * base.x + cc * base.y), f: ins.y - (b * base.x + d * base.y), sz, oz: ins.z - sz * base.z }
    }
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
            Geometry::Hatch { .. } => "Sombreado",
            Geometry::Mesh { .. } => "Malla 3D",
            Geometry::Image { .. } => "Imagen",
            Geometry::Insert(_) => "Bloque",
        }
    }

    /// ¿Todas las coordenadas son números finitos? Un NaN rompe el archivo, el PDF y la vista.
    pub fn is_finite(&self) -> bool {
        let f2 = |p: &P2| p.x.is_finite() && p.y.is_finite();
        let f3 = |p: &P3| f2(&p.xy()) && p.z.is_finite();
        match self {
            Geometry::Line { a, b } => f3(a) && f3(b),
            Geometry::Polyline { pts, elevation, .. } => elevation.is_finite() && pts.iter().all(f2),
            Geometry::Polyline3d { pts, .. } => pts.iter().all(f3),
            Geometry::Circle { c, r } => f2(c) && r.is_finite(),
            Geometry::Arc { c, r, a0, a1 } => f2(c) && r.is_finite() && a0.is_finite() && a1.is_finite(),
            Geometry::Point { p } => f3(p),
            Geometry::Text { p, h, rot, .. } => f2(p) && h.is_finite() && rot.is_finite(),
            Geometry::Dim { a, b, loc, h } => f2(a) && f2(b) && f2(loc) && h.is_finite(),
            Geometry::Face3d { pts } => pts.iter().all(f3),
            Geometry::Hatch { loops, angle, spacing, .. } => angle.is_finite() && spacing.is_finite() && loops.iter().flatten().all(f2),
            // un índice fuera de rango haría caer el programa al dibujar
            Geometry::Mesh { v, faces } => v.iter().all(f3) && faces.iter().flatten().all(|i| (*i as usize) < v.len()),
            Geometry::Image { p, u, v, .. } => f2(p) && f2(u) && f2(v),
            Geometry::Insert(i) => f2(&i.p) && [i.sx, i.sy, i.sz, i.rot].iter().all(|x| x.is_finite()) && i.attribs.iter().all(|a| f2(&a.p) && a.h.is_finite() && a.rot.is_finite()),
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
    /// Cota de los objetos planos (círculo, arco, texto, sombreado, bloque, imagen). Las polilíneas tienen
    /// su propia elevación y las líneas la llevan en cada punto.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub z: f64,
    /// Altura de objeto: levanta paredes desde la base (edificios de un plano de ciudad).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub thick: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Entity {
    /// Pone todo el objeto en una cota.
    pub fn set_elevation(&mut self, z: f64) {
        match &mut self.geom {
            Geometry::Line { a, b } => (a.z, b.z) = (z, z),
            Geometry::Polyline { elevation, .. } => *elevation = z,
            Geometry::Polyline3d { pts, .. } => pts.iter_mut().for_each(|p| p.z = z),
            Geometry::Point { p } => p.z = z,
            Geometry::Face3d { pts } => pts.iter_mut().for_each(|p| p.z = z),
            Geometry::Mesh { v, .. } => {
                // un sólido no se aplasta: sube o baja completo hasta apoyar su base
                let lo = v.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
                v.iter_mut().for_each(|p| p.z += z - lo);
            }
            _ => self.z = z,
        }
    }
}

/// Aristas sin repetir de una malla.
pub fn mesh_edges(faces: &[Vec<u32>]) -> Vec<(u32, u32)> {
    let mut e: Vec<(u32, u32)> = faces.iter().flat_map(|f| (0..f.len()).map(move |i| (f[i], f[(i + 1) % f.len()]))).filter(|e| e.0 != e.1).map(|(a, b)| (a.min(b), a.max(b))).collect();
    e.sort_unstable();
    e.dedup();
    e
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
            Geometry::Hatch { loops, .. } => loops.iter().flatten().copied().collect(),
            Geometry::Mesh { v, .. } => v.iter().take(500).map(|p| p.xy()).collect(),
            Geometry::Image { p, u, v, .. } => vec![*p, p.add(*u), p.add(*u).add(*v), p.add(*v)],
            Geometry::Insert(i) => vec![i.p],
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
            Geometry::Hatch { loops, .. } => loops
                .iter()
                .filter(|l| !l.is_empty())
                .map(|l| l.iter().copied().chain(std::iter::once(l[0])).collect())
                .collect(),
            Geometry::Mesh { v, faces } => mesh_edges(faces).into_iter().map(|(a, b)| vec![v[a as usize].xy(), v[b as usize].xy()]).collect(),
            Geometry::Image { p, u, v, .. } => vec![vec![*p, p.add(*u), p.add(*u).add(*v), p.add(*v), *p]],
            Geometry::Insert(i) => {
                let mut f = Vec::new();
                self.flatten(&mut f);
                if f.is_empty() {
                    // sin contenido, o demasiado para abrirlo: su caja
                    let c = i.corners();
                    return vec![c.iter().copied().chain(c.first().copied()).collect()];
                }
                f.iter().flat_map(|e| e.outline()).collect()
            }
        }
    }

    /// Altura de base del objeto.
    pub fn base_z(&self) -> f64 {
        match &self.geom {
            Geometry::Polyline { elevation, .. } => *elevation,
            _ => self.z,
        }
    }

    pub fn new(id: u64, layer: &str, color: Option<u8>, geom: Geometry) -> Entity {
        Entity { id, layer: layer.into(), color, geom, z: 0.0, thick: 0.0 }
    }

    /// Contenido de una inserción, ya transformado (un nivel; los bloques anidados quedan como inserciones).
    pub fn instance(&self) -> Vec<Entity> {
        let Geometry::Insert(i) = &self.geom else { return vec![] };
        let x = i.aff(self.z);
        let mut out: Vec<Entity> = Vec::new();
        for e in i.def.iter().flat_map(|d| &d.entities) {
            let mut e = e.affine(&x);
            e.id = self.id;
            if e.layer == "0" {
                e.layer = self.layer.clone();
            }
            if e.color == Some(0) {
                e.color = self.color;
            }
            out.push(e);
        }
        for a in i.attribs.iter().filter(|a| !a.text.trim().is_empty()) {
            out.push(Entity { z: self.z, ..Entity::new(self.id, &self.layer, self.color, Geometry::Text { p: a.p, h: a.h, rot: a.rot, text: a.text.clone() }) });
        }
        out
    }

    /// Todas las entidades simples que representa: una inserción se abre hasta el fondo.
    pub fn flatten(&self, out: &mut Vec<Entity>) {
        match &self.geom {
            Geometry::Insert(i) if i.def.as_ref().map(|d| d.total() > MAX_FLAT).unwrap_or(false) => {}
            _ => self.flatten_n(out, 0),
        }
    }
    fn flatten_n(&self, out: &mut Vec<Entity>, depth: usize) {
        if !matches!(self.geom, Geometry::Insert(_)) {
            out.push(self.clone());
        } else if depth < 24 {
            self.instance().iter().for_each(|e| e.flatten_n(out, depth + 1));
        }
    }

    /// Copia transformada por una matriz cualquiera. Lo que no conserva la forma (un círculo con escalas
    /// distintas en X y Y) pasa a polilínea.
    pub fn affine(&self, x: &Aff) -> Entity {
        let mut e = self.clone();
        let z = |v: f64| v * x.sz + x.oz;
        e.z = z(self.z);
        e.thick = self.thick * x.sz;
        let base = self.z;
        let curve = |pts: Vec<P2>, closed: bool| Geometry::Polyline { pts: pts.into_iter().map(|p| x.p(p)).collect(), closed, elevation: z(base) };
        e.geom = match &self.geom {
            Geometry::Line { a, b } => Geometry::Line { a: x.p3(*a), b: x.p3(*b) },
            Geometry::Polyline { pts, closed, elevation } => Geometry::Polyline { pts: pts.iter().map(|p| x.p(*p)).collect(), closed: *closed, elevation: z(*elevation) },
            Geometry::Polyline3d { pts, closed } => Geometry::Polyline3d { pts: pts.iter().map(|p| x.p3(*p)).collect(), closed: *closed },
            Geometry::Circle { c, r } if x.uniform() => Geometry::Circle { c: x.p(*c), r: r * x.scale() },
            Geometry::Circle { c, r } => {
                let mut p = arc_points(*c, *r, 0.0, 2.0 * PI, 64);
                p.pop();
                curve(p, true)
            }
            Geometry::Arc { c, r, a0, a1 } if x.uniform() => {
                let (b0, b1) = if x.det() < 0.0 { (x.dir(*a1), x.dir(*a0)) } else { (x.dir(*a0), x.dir(*a1)) };
                Geometry::Arc { c: x.p(*c), r: r * x.scale(), a0: b0, a1: b1 }
            }
            Geometry::Arc { c, r, a0, a1 } => curve(arc_points(*c, *r, *a0, *a1, 48), false),
            Geometry::Point { p } => Geometry::Point { p: x.p3(*p) },
            Geometry::Text { p, h, rot, text } => Geometry::Text { p: x.p(*p), h: h * x.c.hypot(x.d), rot: x.dir(*rot), text: text.clone() },
            Geometry::Dim { a, b, loc, h } => Geometry::Dim { a: x.p(*a), b: x.p(*b), loc: x.p(*loc), h: h * x.scale() },
            Geometry::Face3d { pts } => Geometry::Face3d { pts: pts.map(|p| x.p3(p)) },
            Geometry::Hatch { loops, solid, angle, spacing, cross } => Geometry::Hatch { loops: loops.iter().map(|l| l.iter().map(|p| x.p(*p)).collect()).collect(), solid: *solid, angle: x.dir(*angle), spacing: (spacing * x.scale()).max(1e-9), cross: *cross },
            Geometry::Mesh { v, faces } => Geometry::Mesh { v: v.iter().map(|p| x.p3(*p)).collect(), faces: faces.clone() },
            Geometry::Image { path, p, u, v } => Geometry::Image { path: path.clone(), p: x.p(*p), u: x.p(p.add(*u)).sub(x.p(*p)), v: x.p(p.add(*v)).sub(x.p(*p)) },
            Geometry::Insert(i) => {
                let mut i = i.clone();
                let sg = if x.det() < 0.0 { -1.0 } else { 1.0 };
                // con escalas distintas dentro de otro bloque girado aparece sesgo: no cabe en una inserción y
                // se aproxima con las longitudes de los ejes (AutoCAD descompone ese caso)
                let (ex, ey) = (P2::new(i.rot.cos(), i.rot.sin()), P2::new(-i.rot.sin(), i.rot.cos()));
                let l = |v: P2| P2::new(x.a * v.x + x.c * v.y, x.b * v.x + x.d * v.y).len();
                let (kx, ky) = (l(ex), l(ey));
                i.rot = x.dir(i.rot);
                i.p = x.p(i.p);
                (i.sx, i.sy, i.sz) = (i.sx * kx, i.sy * ky * sg, i.sz * x.sz);
                for a in &mut i.attribs {
                    (a.p, a.h, a.rot) = (x.p(a.p), a.h * x.c.hypot(x.d), x.dir(a.rot));
                }
                Geometry::Insert(i)
            }
        };
        if let Geometry::Polyline { .. } = e.geom {
            e.z = 0.0;
        }
        e
    }

    pub fn bbox(&self) -> BBox {
        let mut b = BBox::empty();
        match &self.geom {
            Geometry::Mesh { v, .. } => return BBox::from_points(v.iter().map(|p| p.xy())),
            Geometry::Insert(i) => {
                let mut b = BBox::from_points(i.corners());
                b.merge(&BBox::from_points(i.attribs.iter().filter(|a| !a.text.is_empty()).map(|a| a.p)));
                return b;
            }
            _ => {}
        }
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
        if let Geometry::Text { .. } | Geometry::Image { .. } = self.geom {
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
            Geometry::Hatch { loops, angle, spacing, .. } => {
                loops.iter_mut().flatten().for_each(|p| *p = f(*p));
                *angle += rot;
                *spacing *= scale;
            }
            Geometry::Mesh { v, .. } => v.iter_mut().for_each(|p| *p = t3(*p)),
            Geometry::Image { p, u, v, .. } => {
                let (o, a, b) = (f(*p), f(p.add(*u)), f(p.add(*v)));
                (*p, *u, *v) = (o, a.sub(o), b.sub(o));
            }
            Geometry::Insert(i) => {
                let (o, ux) = (f(i.p), f(i.p.add(P2::new(i.rot.cos(), i.rot.sin()))));
                let uy = f(i.p.add(P2::new(-i.rot.sin(), i.rot.cos())));
                let (dx, dy) = (ux.sub(o), uy.sub(o));
                let mirror = dx.cross(dy) < 0.0;
                i.p = o;
                // el giro se lee de la propia función: así sirve igual para girar, escalar o reflejar
                i.rot = dx.y.atan2(dx.x);
                i.sx *= dx.len();
                i.sy *= dy.len() * if mirror { -1.0 } else { 1.0 };
                i.sz *= scale;
                for a in &mut i.attribs {
                    let d = f(a.p.add(P2::new(a.rot.cos(), a.rot.sin())));
                    a.p = f(a.p);
                    let d = d.sub(a.p);
                    // reflejado, el texto se lee igual que antes
                    a.rot = if mirror { a.rot } else { d.y.atan2(d.x) };
                    a.h *= d.len();
                }
            }
        }
        if scale != 1.0 {
            self.thick *= scale;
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
    /// Qué se ve: en una hoja planta-perfil, la planta no debe mostrar los perfiles dibujados al lado, ni la
    /// ventana de perfil otra cosa que su vista.
    #[serde(default)]
    pub show: ViewShow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ViewShow {
    #[default]
    All,
    Plan,
    Profile(u64),
}

impl ViewShow {
    pub fn admits(&self, p: &Prim) -> bool {
        match self {
            ViewShow::All => true,
            ViewShow::Plan => !matches!(p.owner, Some(ObjRef::ProfileView(_) | ObjRef::SectionView(_))),
            ViewShow::Profile(id) => p.owner == Some(ObjRef::ProfileView(*id)),
        }
    }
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
    Tag(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PrimKind {
    /// Imagen: esquinas inferior izquierda, inferior derecha, superior derecha y superior izquierda.
    Image { path: String, quad: [P2; 4] },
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
            PrimKind::Image { quad, .. } => BBox::from_points(*quad),
            PrimKind::Text { p, h, s, rot, align } => {
                // caja del texto girado: un rótulo vertical ocupa a lo alto, no a lo ancho
                let w = s.chars().count() as f64 * h * 0.62;
                let x0 = match align {
                    Align::Left => 0.0,
                    Align::Center => -w / 2.0,
                    Align::Right => -w,
                };
                let c = |x: f64, y: f64| p.add(P2::new(x, y).rotate(*rot));
                BBox::from_points([c(x0, -0.3 * h), c(x0 + w, -0.3 * h), c(x0 + w, 1.1 * h), c(x0, 1.1 * h)])
            }
            PrimKind::Tri { pts } => BBox::from_points(pts.iter().copied()),
            PrimKind::Circle { c, r } => BBox::from_points([P2::new(c.x - r, c.y - r), P2::new(c.x + r, c.y + r)]),
            PrimKind::Marker { p } => BBox::from_points([*p]),
        }
    }
}

pub fn entity_prims(e: &Entity, layer_color: u8) -> Vec<Prim> {
    entity_prims_with(e, &|_| Some(layer_color))
}

/// Primitivas de una entidad. `layer` da el color de una capa, o None si está apagada (dentro de un bloque
/// cada objeto puede estar en su propia capa).
pub fn entity_prims_with(e: &Entity, layer: &dyn Fn(&str) -> Option<u8>) -> Vec<Prim> {
    if let Geometry::Insert(_) = &e.geom {
        let mut flat = Vec::new();
        e.flatten(&mut flat);
        if flat.is_empty() {
            let Some(c) = layer(&e.layer) else { return vec![] };
            return e.outline().into_iter().filter(|l| l.len() > 2).map(|l| Prim::poly(l, aci_rgb(c), &e.layer, Some(ObjRef::Entity(e.id)))).collect();
        }
        return flat.iter().filter(|x| !matches!(x.geom, Geometry::Insert(_))).flat_map(|x| entity_prims_with(x, layer)).collect();
    }
    let Some(layer_color) = layer(&e.layer) else { return vec![] };
    let color = aci_rgb(e.color.filter(|c| *c > 0).unwrap_or(layer_color));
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
        Geometry::Hatch { loops, solid, angle, spacing, cross } => {
            if *solid {
                for t in fill_triangles(loops) {
                    out.push(Prim { kind: PrimKind::Tri { pts: t }, color, width: 1.0, layer: e.layer.clone(), owner, z: None });
                }
            } else {
                let fam = if *cross { 2 } else { 1 };
                for k in 0..fam {
                    for (a, b) in hatch_lines(loops, *angle + k as f64 * PI / 2.0, *spacing) {
                        out.push(Prim::line(a, b, color, &e.layer, owner).width(0.6));
                    }
                }
            }
        }
        Geometry::Image { path, p, u, v } => {
            out.push(Prim { kind: PrimKind::Image { path: path.clone(), quad: [*p, p.add(*u), p.add(*u).add(*v), p.add(*v)] }, color, width: 1.0, layer: e.layer.clone(), owner, z: Some(e.z) });
        }
        _ => {
            for pl in e.outline() {
                out.push(Prim::poly(pl, color, &e.layer, owner));
            }
        }
    }
    if e.z != 0.0 {
        out.iter_mut().filter(|p| p.z.is_none()).for_each(|p| p.z = Some(e.z));
    }
    out
}

/// Triángulos que rellenan los contornos (regla par-impar, respeta islas).
pub fn fill_triangles(loops: &[Vec<P2>]) -> Vec<[P2; 3]> {
    // el triangulador puede rendirse con contornos que se cruzan casi alineados
    [true, false].into_iter().find_map(|split| std::panic::catch_unwind(|| fill_with(loops, split)).ok()).unwrap_or_default()
}

fn fill_with(loops: &[Vec<P2>], split: bool) -> Vec<[P2; 3]> {
    use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
    let Some(o) = loops.iter().flatten().next().copied() else { return vec![] };
    if loops.len() == 1 && loops[0].len() == 3 {
        return vec![[loops[0][0], loops[0][1], loops[0][2]]];
    }
    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
    for l in loops {
        let h: Vec<_> = l.iter().filter_map(|p| cdt.insert(Point2::new(p.x - o.x, p.y - o.y)).ok()).collect();
        for i in 0..h.len() {
            let (a, b) = (h[i], h[(i + 1) % h.len()]);
            if a != b && split {
                cdt.add_constraint_and_split(a, b, |q| q);
            } else if a != b && cdt.can_add_constraint(a, b) {
                cdt.add_constraint(a, b);
            }
        }
    }
    let local: Vec<Vec<P2>> = loops.iter().map(|l| l.iter().map(|p| p.sub(o)).collect()).collect();
    cdt.inner_faces()
        .filter_map(|f| {
            let v = f.vertices().map(|v| P2::new(v.position().x, v.position().y));
            let c = P2::new((v[0].x + v[1].x + v[2].x) / 3.0, (v[0].y + v[1].y + v[2].y) / 3.0);
            let inside = local.iter().filter(|l| crate::geom::point_in_polygon(c, l)).count() % 2 == 1;
            inside.then(|| v.map(|p| p.add(o)))
        })
        .collect()
}

/// Líneas de un patrón de sombreado recortadas por los contornos (par-impar).
pub fn hatch_lines(loops: &[Vec<P2>], angle: f64, spacing: f64) -> Vec<(P2, P2)> {
    let Some(o) = loops.iter().flatten().next().copied() else { return vec![] };
    let l: Vec<Vec<P2>> = loops.iter().map(|l| l.iter().map(|p| p.sub(o).rotate(-angle)).collect()).collect();
    let bb = BBox::from_points(l.iter().flatten().copied());
    if bb.is_empty() || !(spacing > 0.0) || !bb.height().is_finite() {
        return vec![];
    }
    // un patrón demasiado denso se aclara en vez de generar millones de líneas
    let step = spacing * (bb.height() / spacing / 1500.0).ceil().max(1.0);
    let mut out = Vec::new();
    let mut k = (bb.min.y / step).floor();
    while k * step <= bb.max.y {
        let y = k * step + step * 1e-6;
        let mut xs: Vec<f64> = Vec::new();
        for lp in &l {
            for i in 0..lp.len() {
                let (a, b) = (lp[i], lp[(i + 1) % lp.len()]);
                if (a.y > y) != (b.y > y) {
                    xs.push(a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y));
                }
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for w in xs.chunks_exact(2) {
            if w[1] - w[0] > 1e-9 {
                out.push((P2::new(w[0], y).rotate(angle).add(o), P2::new(w[1], y).rotate(angle).add(o)));
            }
        }
        k += 1.0;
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
        let e = Entity { id: 1, layer: "0".into(), color: None, geom: Geometry::Line { a: P3::new(0., 0., 0.), b: P3::new(10., 0., 0.) }, z: 0.0, thick: 0.0 };
        assert!((e.hit_distance(P2::new(5.0, 2.0)) - 2.0).abs() < 1e-12);
        assert!((e.length() - 10.0).abs() < 1e-12);
    }
}
