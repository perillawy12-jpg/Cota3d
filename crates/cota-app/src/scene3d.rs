//! Lo que se ve en la vista 3D: arma triángulos, líneas, puntos, imágenes y textos a partir de todo el
//! proyecto (superficies, dibujo, redes, ejes, nubes). No toca la tarjeta gráfica, así que se puede probar.
use cota_core::acis::tri_rings;
use cota_core::cad::{aci_rgb, Entity, Geometry};
use cota_core::geom::{BBox, P2, P3};
use cota_core::profile::ProfileKind;
use cota_core::surface::Tin;
use cota_core::Project;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tv {
    pub p: [f32; 3],
    pub n: [i8; 4],
    pub c: [u8; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lv {
    pub p: [f32; 3],
    pub c: [u8; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub surfaces: bool,
    pub drawing: bool,
    pub networks: bool,
    pub alignments: bool,
    pub clouds: bool,
    pub texts: bool,
    pub images: bool,
    pub wire: bool,
    /// Lo dibujado en cota 0 se pone sobre el terreno en vez de quedar miles de metros por debajo.
    pub drape: bool,
    /// Sin superficies en el proyecto, muestra el terreno que se deduce de las curvas del plano.
    pub relief: bool,
    /// Altura con que se levantan los contornos cerrados de una capa (manzanas, construcciones).
    pub lift: BTreeMap<String, f64>,
}

impl Default for Options {
    fn default() -> Self {
        Options { surfaces: true, drawing: true, networks: true, alignments: true, clouds: true, texts: true, images: true, wire: false, drape: true, relief: true, lift: BTreeMap::new() }
    }
}

pub struct Label {
    pub p: P3,
    pub h: f64,
    pub s: String,
    pub c: [u8; 3],
}

#[derive(Default)]
pub struct Model {
    /// Las posiciones van relativas a este punto (la cota va completa).
    pub origin: P2,
    pub tris: Vec<Tv>,
    /// Tuberías y cámaras: se ven también a través del terreno.
    pub under: Vec<Tv>,
    pub lines: Vec<Lv>,
    pub points: Vec<Lv>,
    pub images: Vec<(String, Vec<([f32; 3], [f32; 2])>)>,
    pub labels: Vec<Label>,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    /// Objetos planos (cota 0) que se pusieron sobre el terreno.
    pub draped: usize,
    pub objects: usize,
    pub cut: bool,
    /// Hay un terreno deducido de las curvas del plano.
    pub guessed: bool,
}

/// Tope de vértices de líneas y triángulos del dibujo.
const MAX_V: usize = 24_000_000;
const MAX_CLOUD: usize = 4_000_000;

/// Cota del terreno en cualquier punto: la superficie donde la hay y, fuera, la zona conocida más cercana.
pub struct Ground {
    tins: Vec<Arc<Tin>>,
    bb: BBox,
    n: usize,
    grid: Vec<f64>,
    /// Sale de las curvas del plano y no de una superficie del proyecto.
    guessed: bool,
}

impl Ground {
    fn new(tins: Vec<Arc<Tin>>) -> Option<Ground> {
        let mut bb = BBox::empty();
        tins.iter().for_each(|t| bb.merge(&t.bbox()));
        if bb.is_empty() {
            return None;
        }
        let n = 64usize;
        let (w, h) = (bb.width().max(1e-6), bb.height().max(1e-6));
        let mut sum = vec![(0.0, 0u32); n * n];
        for v in tins.iter().flat_map(|t| &t.vertices) {
            let (i, j) = ((((v.x - bb.min.x) / w * n as f64) as usize).min(n - 1), (((v.y - bb.min.y) / h * n as f64) as usize).min(n - 1));
            let c = &mut sum[j * n + i];
            *c = (c.0 + v.z, c.1 + 1);
        }
        let mut grid: Vec<f64> = sum.iter().map(|c| if c.1 > 0 { c.0 / c.1 as f64 } else { f64::NAN }).collect();
        // las celdas sin datos toman el promedio de sus vecinas, de adentro hacia afuera
        for _ in 0..2 * n {
            let prev = grid.clone();
            let mut left = false;
            for j in 0..n {
                for i in 0..n {
                    if prev[j * n + i].is_nan() {
                        let (mut s, mut k) = (0.0, 0);
                        for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                            let (a, b) = (i as i32 + di, j as i32 + dj);
                            if a >= 0 && b >= 0 && (a as usize) < n && (b as usize) < n && !prev[b as usize * n + a as usize].is_nan() {
                                s += prev[b as usize * n + a as usize];
                                k += 1;
                            }
                        }
                        if k > 0 { grid[j * n + i] = s / k as f64 } else { left = true }
                    }
                }
            }
            if !left {
                break;
            }
        }
        Some(Ground { tins, bb, n, grid, guessed: false })
    }
    pub fn z(&self, p: P2) -> f64 {
        if self.bb.contains(p) {
            if let Some(z) = self.tins.iter().find_map(|t| t.elevation_at(p)) {
                return z;
            }
        }
        let f = |v: f64, lo: f64, w: f64| (((v - lo) / w.max(1e-6) * self.n as f64).clamp(0.0, self.n as f64 - 1.0)) as usize;
        self.grid[f(p.y, self.bb.min.y, self.bb.height()) * self.n + f(p.x, self.bb.min.x, self.bb.width())]
    }
}

/// Terreno para apoyar la cartografía: las superficies del proyecto o, si no hay, las curvas de nivel y puntos
/// acotados del propio plano.
pub fn ground(doc: &Project) -> Option<Ground> {
    let skip: std::collections::HashSet<u64> = doc.junctions.iter().map(|j| j.surface).collect();
    let own: Vec<Arc<Tin>> = doc.surfaces.iter().filter(|s| !s.tin.triangles.is_empty() && !skip.contains(&s.id) && !s.name.starts_with("Rasante")).map(|s| Arc::new(s.tin.clone())).collect();
    if !own.is_empty() {
        return Ground::new(own);
    }
    let mut v: Vec<P3> = doc.points.iter().map(|p| p.p3()).filter(|p| p.z != 0.0).collect();
    let mut curves = 0;
    for e in doc.entities.iter() {
        match &e.geom {
            Geometry::Polyline { pts, elevation, closed } if *elevation != 0.0 && e.thick == 0.0 && (!closed || pts.len() > 12) => {
                curves += 1;
                v.extend(pts.iter().map(|p| p.with_z(*elevation)));
            }
            Geometry::Polyline3d { pts, .. } if pts.iter().all(|p| p.z != 0.0) => v.extend(pts.iter().copied()),
            Geometry::Point { p } if p.z != 0.0 => v.push(*p),
            _ => {}
        }
    }
    v.retain(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
    if (curves < 3 && v.len() < 20) || v.len() < 3 {
        return None;
    }
    let step = (v.len() / 60_000).max(1);
    let v: Vec<P3> = v.into_iter().step_by(step).collect();
    let (t, _) = Tin::build(&v, &[], None, 0.0);
    let mut g = (!t.triangles.is_empty()).then(|| Ground::new(vec![Arc::new(t)])).flatten()?;
    g.guessed = true;
    Some(g)
}

struct B<'a> {
    m: Model,
    g: Option<&'a Ground>,
    step: f64,
    o: Options,
}

fn dark(c: [u8; 3], k: f32) -> [u8; 3] {
    c.map(|v| (v as f32 * k) as u8)
}

impl B<'_> {
    fn f(&self, p: P3) -> [f32; 3] {
        [(p.x - self.m.origin.x) as f32, (p.y - self.m.origin.y) as f32, p.z as f32]
    }
    fn line(&mut self, a: P3, b: P3, c: [u8; 3]) {
        let c = [c[0], c[1], c[2], 255];
        let (a, b) = (self.f(a), self.f(b));
        self.m.lines.push(Lv { p: a, c });
        self.m.lines.push(Lv { p: b, c });
    }
    fn chain(&mut self, v: &[P3], closed: bool, c: [u8; 3]) {
        for w in v.windows(2) {
            self.line(w[0], w[1], c);
        }
        if closed && v.len() > 2 {
            self.line(v[v.len() - 1], v[0], c);
        }
    }
    fn tri(&mut self, t: [P3; 3], c: [u8; 3], under: bool) {
        let n = t[1].sub(t[0]).cross(t[2].sub(t[0]));
        let l = n.len();
        if !(l > 1e-14) {
            return;
        }
        let k = 127.0 / l;
        let n = [(n.x * k) as i8, (n.y * k) as i8, (n.z * k) as i8, 0];
        let v = t.map(|p| Tv { p: self.f(p), n, c: [c[0], c[1], c[2], 255] });
        if under { self.m.under.extend(v) } else { self.m.tris.extend(v) }
    }
    fn quad(&mut self, q: [P3; 4], c: [u8; 3], under: bool) {
        self.tri([q[0], q[1], q[2]], c, under);
        self.tri([q[0], q[2], q[3]], c, under);
    }
    fn poly(&mut self, r: &[P3], c: [u8; 3]) {
        for t in tri_rings(std::slice::from_ref(&r.to_vec())) {
            self.tri(t, c, false);
        }
    }
    /// Tubo o cámara de `n` lados entre dos puntos.
    fn tube(&mut self, a: P3, b: P3, r: f64, c: [u8; 3], under: bool, n: usize) {
        let d = b.sub(a);
        let l = d.len();
        if !(l > 1e-9) || !(r > 0.0) {
            return;
        }
        let d = P3::new(d.x / l, d.y / l, d.z / l);
        let h = if d.z.abs() > 0.9 { P3::new(1.0, 0.0, 0.0) } else { P3::new(0.0, 0.0, 1.0) };
        let u = d.cross(h);
        let k = u.len();
        let u = P3::new(u.x / k, u.y / k, u.z / k);
        let w = d.cross(u);
        let at = |p: P3, i: usize| {
            let (s, c) = (i as f64 / n as f64 * std::f64::consts::TAU).sin_cos();
            P3::new(p.x + (u.x * c + w.x * s) * r, p.y + (u.y * c + w.y * s) * r, p.z + (u.z * c + w.z * s) * r)
        };
        for i in 0..n {
            self.quad([at(a, i), at(b, i), at(b, i + 1), at(a, i + 1)], c, under);
            self.tri([b, at(b, i + 1), at(b, i)], c, under);
            self.tri([a, at(a, i), at(a, i + 1)], c, under);
        }
    }

    /// Pasa una línea plana a 3D: sobre el terreno (con puntos intermedios) si está en cota 0, o a su cota.
    fn raise(&mut self, v: &[P2], z: f64, closed: bool) -> (Vec<P3>, bool) {
        let Some(g) = self.g.filter(|_| z == 0.0 && self.o.drape) else { return (v.iter().map(|p| p.with_z(z)).collect(), false) };
        let mut out = Vec::with_capacity(v.len());
        let n = v.len();
        for i in 0..n {
            out.push(v[i].with_z(g.z(v[i])));
            if i + 1 < n || (closed && n > 2) {
                let b = v[(i + 1) % n];
                let k = ((v[i].dist(b) / self.step) as usize).min(400);
                out.extend((1..=k).map(|j| {
                    let p = v[i].lerp(b, j as f64 / (k + 1) as f64);
                    p.with_z(g.z(p))
                }));
            }
        }
        (out, true)
    }

    fn wall(&mut self, v: &[P3], closed: bool, h: f64, c: [u8; 3]) {
        let up = |p: P3| P3::new(p.x, p.y, p.z + h);
        let edge = dark(c, 0.55);
        let n = v.len();
        for i in 0..if closed { n } else { n - 1 } {
            let (a, b) = (v[i], v[(i + 1) % n]);
            self.quad([a, b, up(b), up(a)], c, false);
            self.line(up(a), up(b), edge);
            self.line(a, b, edge);
        }
        // las aristas verticales solo en los quiebres, para no rayar los muros curvos
        for i in 0..n {
            let (p, q, r) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
            let (a, b) = (q.xy().sub(p.xy()).norm(), r.xy().sub(q.xy()).norm());
            if a.dot(b) < 0.94 || (!closed && (i == 0 || i == n - 1)) {
                self.line(q, up(q), edge);
            }
        }
        if closed {
            let top: Vec<P3> = v.iter().map(|p| up(*p)).collect();
            self.poly(&top, c);
        }
    }

    /// Un objeto ya abierto (sin bloques) con su color.
    fn entity(&mut self, e: &Entity, c: [u8; 3]) {
        if self.m.lines.len() + self.m.tris.len() > MAX_V {
            self.m.cut = true;
            return;
        }
        self.m.objects += 1;
        let lift = self.o.lift.get(&e.layer).copied().filter(|h| *h > 0.0);
        match &e.geom {
            Geometry::Line { a, b } => {
                if e.thick != 0.0 {
                    self.wall(&[*a, *b], false, e.thick, c);
                } else if a.z == 0.0 && b.z == 0.0 {
                    let (v, d) = self.raise(&[a.xy(), b.xy()], 0.0, false);
                    self.m.draped += d as usize;
                    self.chain(&v, false, c);
                } else {
                    self.line(*a, *b, c);
                }
            }
            Geometry::Polyline { .. } | Geometry::Circle { .. } | Geometry::Arc { .. } => {
                let mut v = e.outline().into_iter().next().unwrap_or_default();
                let closed = v.len() > 3 && v[0].dist(v[v.len() - 1]) < 1e-9;
                if closed {
                    v.pop();
                }
                if v.len() < 2 {
                    return;
                }
                let z = e.base_z();
                let h = if e.thick != 0.0 { Some(e.thick) } else { lift.filter(|_| closed) };
                if let Some(h) = h {
                    // una construcción se apoya en el punto más bajo de su contorno
                    let base = match self.g.filter(|_| z == 0.0 && self.o.drape) {
                        Some(g) => {
                            self.m.draped += 1;
                            v.iter().map(|p| g.z(*p)).fold(f64::INFINITY, f64::min)
                        }
                        None => z,
                    };
                    let r: Vec<P3> = v.iter().map(|p| p.with_z(base)).collect();
                    self.wall(&r, closed, h, c);
                } else {
                    let (r, d) = self.raise(&v, z, closed);
                    self.m.draped += d as usize;
                    self.chain(&r, closed, c);
                }
            }
            Geometry::Polyline3d { pts, closed } => {
                if pts.iter().all(|p| p.z == 0.0) {
                    let f: Vec<P2> = pts.iter().map(|p| p.xy()).collect();
                    let (v, d) = self.raise(&f, 0.0, *closed);
                    self.m.draped += d as usize;
                    self.chain(&v, *closed, c);
                } else {
                    self.chain(pts, *closed, c);
                }
            }
            Geometry::Point { p } => {
                let z = if p.z == 0.0 { self.raise(&[p.xy()], 0.0, false).0[0].z } else { p.z };
                let q = self.f(P3::new(p.x, p.y, z));
                self.m.points.push(Lv { p: q, c: [c[0], c[1], c[2], 255] });
            }
            Geometry::Text { p, h, text, .. } => {
                if self.o.texts {
                    let z = if e.z == 0.0 { self.raise(&[*p], 0.0, false).0[0].z } else { e.z };
                    self.m.labels.push(Label { p: P3::new(p.x, p.y, z), h: *h, s: text.clone(), c });
                }
            }
            Geometry::Dim { .. } => {
                for l in e.outline() {
                    let (v, _) = self.raise(&l, e.z, false);
                    self.chain(&v, false, c);
                }
            }
            Geometry::Face3d { pts } => {
                let q = if pts.iter().all(|p| p.z == 0.0) {
                    let f: Vec<P2> = pts.iter().map(|p| p.xy()).collect();
                    let g = self.g.filter(|_| self.o.drape);
                    [0, 1, 2, 3].map(|i| f[i].with_z(g.map(|g| g.z(f[i])).unwrap_or(0.0)))
                } else {
                    *pts
                };
                self.tri([q[0], q[1], q[2]], c, false);
                if q[3] != q[2] {
                    self.tri([q[0], q[2], q[3]], c, false);
                }
                self.chain(&q, true, dark(c, 0.55));
            }
            Geometry::Hatch { loops, solid, angle, spacing, .. } => {
                if *solid {
                    let g = self.g.filter(|_| e.z == 0.0 && self.o.drape);
                    if e.thick != 0.0 {
                        for l in loops.iter().filter(|l| l.len() > 2) {
                            let r: Vec<P3> = l.iter().map(|p| p.with_z(e.z)).collect();
                            self.wall(&r, true, e.thick, c);
                        }
                        return;
                    }
                    for t in cota_core::cad::fill_triangles(loops) {
                        self.tri(t.map(|p| p.with_z(g.map(|g| g.z(p) + 0.05).unwrap_or(e.z))), c, false);
                    }
                } else {
                    for (a, b) in cota_core::cad::hatch_lines(loops, *angle, *spacing).into_iter().take(4000) {
                        let (v, _) = self.raise(&[a, b], e.z, false);
                        self.chain(&v, false, dark(c, 0.8));
                    }
                }
            }
            Geometry::Mesh { v, faces } => {
                let flat = v.iter().all(|p| p.z == 0.0);
                let g = self.g.filter(|_| flat && self.o.drape);
                let at = |i: u32| {
                    let p = v[i as usize];
                    g.map(|g| P3::new(p.x, p.y, g.z(p.xy()))).unwrap_or(p)
                };
                // aristas vivas: las que separan caras con distinta dirección
                let mut edges: HashMap<(u32, u32), (P3, bool)> = HashMap::new();
                for f in faces {
                    let r: Vec<P3> = f.iter().map(|i| at(*i)).collect();
                    for t in tri_rings(std::slice::from_ref(&r)) {
                        self.tri(t, c, false);
                    }
                    let n = cota_core::acis::newell(&r);
                    let l = n.len().max(1e-300);
                    let n = P3::new(n.x / l, n.y / l, n.z / l);
                    for k in 0..f.len() {
                        let (a, b) = (f[k].min(f[(k + 1) % f.len()]), f[k].max(f[(k + 1) % f.len()]));
                        edges.entry((a, b)).and_modify(|e| e.1 = e.0.dot(n).abs() < 0.94).or_insert((n, true));
                    }
                }
                for ((a, b), _) in edges.into_iter().filter(|e| e.1 .1) {
                    self.line(at(a), at(b), dark(c, 0.55));
                }
            }
            Geometry::Image { path, p, u, v } => {
                if !self.o.images {
                    return;
                }
                let g = self.g.filter(|_| e.z == 0.0 && self.o.drape);
                let n = if g.is_some() { 96 } else { 1 };
                let mut q = Vec::with_capacity(6 * n * n);
                let at = |i: usize, j: usize| {
                    let (s, t) = (i as f64 / n as f64, j as f64 / n as f64);
                    let w = p.add(u.scale(s)).add(v.scale(t));
                    (w.with_z(g.map(|g| g.z(w) + 0.02).unwrap_or(e.z)), [s as f32, 1.0 - t as f32])
                };
                for j in 0..n {
                    for i in 0..n {
                        for (a, b) in [(i, j), (i + 1, j), (i + 1, j + 1), (i, j), (i + 1, j + 1), (i, j + 1)] {
                            let (w, uv) = at(a, b);
                            q.push((self.f(w), uv));
                        }
                    }
                }
                let c4 = [at(0, 0).0, at(n, 0).0, at(n, n).0, at(0, n).0];
                self.chain(&c4, true, [120, 125, 135]);
                self.m.images.push((path.clone(), q));
            }
            Geometry::Insert(_) => {}
        }
    }

    /// Objeto del dibujo: abre los bloques y los apoya en el terreno si están en cota 0.
    fn drawn(&mut self, e: &Entity, look: &dyn Fn(&str) -> Option<u8>, fade: bool) {
        let paint = |c: Option<u8>, l: u8| {
            let c = aci_rgb(c.filter(|c| *c > 0).unwrap_or(l));
            if fade { c.map(|v| (v as u16 * 5 / 8 + 24) as u8) } else { c }
        };
        if look(&e.layer).is_none() {
            return;
        }
        if let Geometry::Insert(i) = &e.geom {
            let mut t = e.clone();
            if e.z == 0.0 && self.o.drape {
                if let Some(g) = self.g {
                    // el bloque sube entero: un árbol o un poste no se dobla con el terreno
                    t.z = g.z(i.p);
                    self.m.draped += 1;
                }
            }
            let mut v = Vec::new();
            t.flatten(&mut v);
            for x in &v {
                if let Some(l) = look(&x.layer) {
                    self.entity(x, paint(x.color, l));
                }
            }
        } else if let Some(l) = look(&e.layer) {
            self.entity(e, paint(e.color, l));
        }
    }
}

pub fn build(doc: &Project, o: &Options, focus: BBox) -> Model {
    let g = if o.drape { ground(doc) } else { None };
    // sin un terreno alto no hay nada que levantar
    let g = g.filter(|g| g.grid.iter().any(|z| z.abs() > 0.5));
    let mut bb = focus;
    bb.merge(&doc.cloud_extents());
    let bb = if bb.is_empty() { BBox { min: P2::default(), max: P2::new(1.0, 1.0) } } else { bb };
    let size = bb.width().max(bb.height()).max(1.0);
    let c = bb.center();
    let mut b = B { m: Model { origin: P2::new(c.x.round(), c.y.round()), ..Default::default() }, g: g.as_ref(), step: (size / 250.0).max(1.0), o: o.clone() };
    if o.surfaces {
        for s in &doc.surfaces {
            if !doc.layer_visible(&s.layer) {
                continue;
            }
            let st = s.tin.stats();
            let zr = (st.max_z - st.min_z).max(1e-6);
            let paved = s.name.starts_with("Rasante") || doc.junctions.iter().any(|j| j.surface == s.id);
            for i in 0..s.tin.triangles.len() {
                let mut t = s.tin.tri(i);
                let c = if paved { [150, 150, 158] } else { cota_core::surface::ramp(((t[0].z + t[1].z + t[2].z) / 3.0 - st.min_z) / zr) };
                if (t[1].xy().sub(t[0].xy())).cross(t[2].xy().sub(t[0].xy())) < 0.0 {
                    t.swap(1, 2);
                }
                b.tri(t, c, false);
                if o.wire {
                    b.chain(&t, true, dark(c, 0.6));
                }
            }
        }
    }
    if let Some(g) = b.g.filter(|g| g.guessed && o.relief && o.drawing) {
        // apagado, para que las líneas del plano resalten encima
        let (lo, hi) = g.tins[0].vertices.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, v| (a.0.min(v.z), a.1.max(v.z)));
        let t = g.tins[0].clone();
        for i in 0..t.triangles.len() {
            let mut q = t.tri(i);
            if (q[1].xy().sub(q[0].xy())).cross(q[2].xy().sub(q[0].xy())) < 0.0 {
                q.swap(1, 2);
            }
            let r = cota_core::surface::ramp(((q[0].z + q[1].z + q[2].z) / 3.0 - lo) / (hi - lo).max(1e-6));
            b.tri(q, [0, 1, 2].map(|k| (r[k] as f32 * 0.22 + [66.0, 74.0, 80.0][k]) as u8), false);
        }
    }
    let look = doc.layer_lookup();
    if o.drawing {
        for x in doc.xrefs.iter().filter(|x| x.visible) {
            let look = |n: &str| look(&format!("{}|{n}", x.name));
            for e in x.data.iter().flat_map(|d| &d.entities) {
                b.drawn(&e.affine(&x.place), &look, true);
            }
        }
        for e in &doc.entities {
            b.drawn(e, &look, false);
        }
        if doc.layer_visible("C-TOPO-PUNTOS") {
            for p in &doc.points {
                let q = p.p3();
                let q = b.f(q);
                b.m.points.push(Lv { p: q, c: [90, 230, 120, 255] });
            }
        }
    }
    let fat = (size / 1500.0).max(0.02);
    if o.networks {
        for n in &doc.pipe_networks {
            for p in &n.pipes {
                let (Some(s), Some(e)) = (n.structure(p.from), n.structure(p.to)) else { continue };
                b.tube(s.p.with_z(p.inv_start + p.diameter / 2.0), e.p.with_z(p.inv_end + p.diameter / 2.0), (p.diameter / 2.0).max(fat * 0.5), [70, 130, 255], true, 12);
            }
            for s in &n.structures {
                let inv = n.structure_invert(s.id).unwrap_or(s.rim - 1.5) - s.sump;
                b.tube(s.p.with_z(inv.min(s.rim - 0.1)), s.p.with_z(s.rim), (s.diameter / 2.0).max(fat), [170, 185, 235], true, 16);
            }
        }
        for n in &doc.pressure_networks {
            for p in &n.pipes {
                let (Some(s), Some(e)) = (n.node(p.from), n.node(p.to)) else { continue };
                b.tube(s.p.with_z(n.centerline_z(s, p.diameter)), e.p.with_z(n.centerline_z(e, p.diameter)), (p.diameter / 2.0).max(fat * 0.5), [40, 205, 225], true, 10);
            }
        }
    }
    if o.alignments {
        for a in &doc.alignments {
            let lay = doc.profiles.iter().find(|p| p.alignment_id == a.id && matches!(p.kind, ProfileKind::Layout { .. }));
            let prof = lay.or_else(|| doc.profiles.iter().find(|p| p.alignment_id == a.id));
            let step = (a.length() / 2000.0).max(1.0);
            let n = (a.length() / step).ceil().max(1.0) as usize;
            let v: Vec<P3> = (0..=n).filter_map(|i| {
                let s = a.start_station + a.length() * i as f64 / n as f64;
                let (q, _) = a.point_at(s, 0.0)?;
                let z = prof.and_then(|p| p.elevation_at(s)).or_else(|| b.g.map(|g| g.z(q)));
                Some(q.with_z(z.unwrap_or(0.0) + 0.05))
            }).collect();
            for w in v.windows(2) {
                b.tube(w[0], w[1], fat, [240, 80, 70], false, 5);
            }
        }
    }
    if o.clouds {
        let vis: Vec<_> = doc.clouds.iter().filter(|c| c.visible).filter_map(|c| c.data.as_ref().map(|d| (c, d))).collect();
        let total: usize = vis.iter().map(|c| c.1.pts.len()).sum();
        let step = (total / MAX_CLOUD).max(1);
        for (c, d) in vis {
            let off = [d.origin.x - b.m.origin.x, d.origin.y - b.m.origin.y, d.origin.z];
            for i in (0..d.pts.len()).step_by(step) {
                let (p, k) = (d.pts[i], d.color(i, c.color));
                b.m.points.push(Lv { p: [(p[0] as f64 + off[0]) as f32, (p[1] as f64 + off[1]) as f32, (p[2] as f64 + off[2]) as f32], c: [k[0], k[1], k[2], 255] });
            }
        }
    }
    let mut m = b.m;
    m.guessed = g.as_ref().is_some_and(|g| g.guessed);
    (m.lo, m.hi) = extents(&m);
    m
}

/// Solo los objetos elegidos, para resaltarlos encima.
pub fn build_selection(doc: &Project, ids: &std::collections::HashSet<u64>, o: &Options, origin: P2, color: [u8; 3]) -> Model {
    let g = if o.drape { ground(doc) } else { None }.filter(|g| g.grid.iter().any(|z| z.abs() > 0.5));
    let mut b = B { m: Model { origin, ..Default::default() }, g: g.as_ref(), step: 5.0, o: Options { texts: true, ..o.clone() } };
    for e in doc.entities.iter().filter(|e| ids.contains(&e.id)) {
        let mut e = e.clone();
        e.color = None;
        b.drawn(&e, &|_| Some(7), false);
    }
    let mut m = b.m;
    m.lines.iter_mut().for_each(|v| v.c = [color[0], color[1], color[2], 255]);
    m.tris.iter_mut().for_each(|v| v.c = [color[0], color[1], color[2], 255]);
    m
}

/// Límites sin dejarse llevar por objetos perdidos lejos del resto.
fn extents(m: &Model) -> ([f64; 3], [f64; 3]) {
    let n = m.tris.len() + m.under.len() + m.lines.len() + m.points.len() + m.labels.len() + m.images.len() * 6;
    let all = || {
        m.tris.iter().chain(&m.under).map(|v| v.p).chain(m.lines.iter().chain(&m.points).map(|v| v.p))
            .chain(m.images.iter().flat_map(|i| i.1.iter().map(|v| v.0)))
            .chain(m.labels.iter().map(|l| [(l.p.x - m.origin.x) as f32, (l.p.y - m.origin.y) as f32, l.p.z as f32]))
    };
    if n == 0 {
        return ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    }
    let step = (n / 50_000).max(1);
    let mut ax: [Vec<f32>; 3] = Default::default();
    for p in all().step_by(step) {
        (0..3).for_each(|k| ax[k].push(p[k]));
    }
    let mut zone = [(f32::NEG_INFINITY, f32::INFINITY); 3];
    for k in 0..3 {
        ax[k].retain(|v| v.is_finite());
        ax[k].sort_by(|a, b| a.total_cmp(b));
        let l = ax[k].len();
        if l > 40 {
            let (a, b) = (ax[k][l / 100], ax[k][l - 1 - l / 100]);
            let pad = ((b - a) * 0.75).max(1.0);
            zone[k] = (a - pad, b + pad);
        }
    }
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in all() {
        if (0..3).all(|k| p[k] >= zone[k].0 && p[k] <= zone[k].1) {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k] as f64);
                hi[k] = hi[k].max(p[k] as f64);
            }
        }
    }
    (lo, hi)
}

impl Model {
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty() && self.under.is_empty() && self.lines.is_empty() && self.points.is_empty() && self.images.is_empty() && self.labels.is_empty()
    }
}

/// Capas con contornos cerrados en cota 0 y cuántos: candidatas a levantarse como construcciones.
pub fn liftable(doc: &Project) -> Vec<(String, usize)> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for e in doc.entities.iter().filter(|e| e.thick == 0.0) {
        if let Geometry::Polyline { pts, closed, .. } = &e.geom {
            if pts.len() > 2 && (*closed || pts[0].dist(pts[pts.len() - 1]) < 1e-6) {
                *m.entry(e.layer.clone()).or_default() += 1;
            }
        }
    }
    let mut v: Vec<(String, usize)> = m.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v
}
