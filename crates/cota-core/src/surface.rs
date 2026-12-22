//! Superficies TIN: triangulación, curvas de nivel, consultas, análisis y volúmenes.
use crate::geom::{point_in_polygon, BBox, P2, P3};
use serde::{Deserialize, Serialize};
use spade::{ConstrainedDelaunayTriangulation, HasPosition, Point2, Triangulation};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
struct V {
    p: Point2<f64>,
    z: f64,
}
impl HasPosition for V {
    type Scalar = f64;
    fn position(&self) -> Point2<f64> {
        self.p
    }
}

/// Definición editable de la superficie (lo que el usuario agrega).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SurfaceDefinition {
    pub point_group_ids: Vec<u64>,
    /// Puntos sueltos agregados (p. ej. desde un corredor o curvas de nivel).
    pub extra_points: Vec<P3>,
    pub breaklines: Vec<Vec<P3>>,
    /// Contorno exterior: los triángulos fuera se descartan.
    pub boundary: Option<Vec<P2>>,
    /// Longitud máxima de lado de triángulo (0 = sin límite).
    pub max_edge: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceStyle {
    pub minor_interval: f64,
    pub major_every: u32,
    pub show_triangles: bool,
    pub show_points: bool,
    pub show_contours: bool,
    pub show_border: bool,
    pub analysis: AnalysisMode,
    pub label_contours: bool,
}

impl Default for SurfaceStyle {
    fn default() -> Self {
        SurfaceStyle {
            minor_interval: 1.0,
            major_every: 5,
            show_triangles: false,
            show_points: false,
            show_contours: true,
            show_border: true,
            analysis: AnalysisMode::None,
            label_contours: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnalysisMode {
    None,
    Elevations,
    Slopes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub layer: String,
    pub definition: SurfaceDefinition,
    pub style: SurfaceStyle,
    pub tin: Tin,
}

/// La red triangulada ya calculada.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tin {
    pub vertices: Vec<P3>,
    pub triangles: Vec<[u32; 3]>,
    #[serde(skip)]
    index: Option<GridIndex>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct GridIndex {
    origin: P2,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<u32>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contour {
    pub elevation: f64,
    pub major: bool,
    pub closed: bool,
    pub pts: Vec<P2>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SurfaceStats {
    pub points: usize,
    pub triangles: usize,
    pub min_z: f64,
    pub max_z: f64,
    pub mean_z: f64,
    pub area_2d: f64,
    pub area_3d: f64,
    pub min_slope: f64,
    pub max_slope: f64,
    pub mean_slope: f64,
    pub bbox: Option<BBox>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VolumeResult {
    pub cut: f64,
    pub fill: f64,
    pub net: f64,
    pub area: f64,
}

pub struct BuildReport {
    pub duplicates: usize,
    pub breaklines_added: usize,
    pub warnings: Vec<String>,
}

impl Tin {
    /// Triangula puntos (con líneas de quiebre opcionales).
    pub fn build(points: &[P3], breaklines: &[Vec<P3>], boundary: Option<&[P2]>, max_edge: f64) -> (Tin, BuildReport) {
        let mut cdt: ConstrainedDelaunayTriangulation<V> = ConstrainedDelaunayTriangulation::new();
        let mut rep = BuildReport { duplicates: 0, breaklines_added: 0, warnings: vec![] };
        let mut seen: HashMap<(i64, i64), ()> = HashMap::new();
        for p in points {
            if !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite() {
                continue;
            }
            let key = ((p.x * 1000.0).round() as i64, (p.y * 1000.0).round() as i64);
            if seen.insert(key, ()).is_some() {
                rep.duplicates += 1;
                continue;
            }
            let _ = cdt.insert(V { p: Point2::new(p.x, p.y), z: p.z });
        }
        for bl in breaklines {
            if bl.len() < 2 {
                continue;
            }
            let mut handles = Vec::new();
            for p in bl {
                if let Ok(h) = cdt.insert(V { p: Point2::new(p.x, p.y), z: p.z }) {
                    handles.push(h);
                }
            }
            for (i, w) in handles.windows(2).enumerate() {
                if w[0] == w[1] {
                    continue;
                }
                let (a, b) = (bl[i], bl[(i + 1).min(bl.len() - 1)]);
                let ctor = move |q: Point2<f64>| {
                    let l = (b.x - a.x).hypot(b.y - a.y);
                    let t = if l < 1e-12 { 0.0 } else { ((q.x - a.x).hypot(q.y - a.y) / l).clamp(0.0, 1.0) };
                    V { p: q, z: a.z + (b.z - a.z) * t }
                };
                cdt.add_constraint_and_split(w[0], w[1], ctor);
            }
            rep.breaklines_added += 1;
        }
        let mut vertices = Vec::with_capacity(cdt.num_vertices());
        let mut map = vec![0u32; cdt.num_vertices()];
        for v in cdt.vertices() {
            map[v.fix().index()] = vertices.len() as u32;
            let d = v.data();
            vertices.push(P3::new(d.p.x, d.p.y, d.z));
        }
        let mut triangles = Vec::with_capacity(cdt.num_inner_faces());
        for f in cdt.inner_faces() {
            let vs = f.vertices();
            let t = [map[vs[0].fix().index()], map[vs[1].fix().index()], map[vs[2].fix().index()]];
            let (a, b, c) = (vertices[t[0] as usize], vertices[t[1] as usize], vertices[t[2] as usize]);
            if max_edge > 0.0 && (a.xy().dist(b.xy()) > max_edge || b.xy().dist(c.xy()) > max_edge || c.xy().dist(a.xy()) > max_edge) {
                continue;
            }
            if let Some(bd) = boundary {
                let cen = P2::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0);
                if !point_in_polygon(cen, bd) {
                    continue;
                }
            }
            triangles.push(t);
        }
        if vertices.len() < 3 {
            rep.warnings.push("Se necesitan al menos 3 puntos no colineales para crear la superficie.".into());
        }
        let mut tin = Tin { vertices, triangles, index: None };
        tin.rebuild_index();
        (tin, rep)
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// Crea una TIN a partir de vértices y triángulos ya calculados.
    pub fn from_parts(vertices: Vec<P3>, triangles: Vec<[u32; 3]>) -> Tin {
        let mut t = Tin { vertices, triangles, index: None };
        t.rebuild_index();
        t
    }

    pub fn tri(&self, i: usize) -> [P3; 3] {
        let t = self.triangles[i];
        [self.vertices[t[0] as usize], self.vertices[t[1] as usize], self.vertices[t[2] as usize]]
    }

    pub fn bbox(&self) -> BBox {
        BBox::from_points(self.vertices.iter().map(|v| v.xy()))
    }

    pub fn rebuild_index(&mut self) {
        if self.triangles.is_empty() {
            self.index = None;
            return;
        }
        let bb = self.bbox();
        let n = self.triangles.len().max(1);
        let target = (n as f64 / 2.0).sqrt().ceil().max(1.0);
        let cell = (bb.width().max(bb.height()) / target).max(1e-6);
        let nx = ((bb.width() / cell).ceil() as usize).max(1);
        let ny = ((bb.height() / cell).ceil() as usize).max(1);
        let mut cells = vec![Vec::new(); nx * ny];
        for (i, _) in self.triangles.iter().enumerate() {
            let tb = BBox::from_points(self.tri(i).iter().map(|p| p.xy()));
            let x0 = (((tb.min.x - bb.min.x) / cell).floor() as usize).min(nx - 1);
            let x1 = (((tb.max.x - bb.min.x) / cell).floor() as usize).min(nx - 1);
            let y0 = (((tb.min.y - bb.min.y) / cell).floor() as usize).min(ny - 1);
            let y1 = (((tb.max.y - bb.min.y) / cell).floor() as usize).min(ny - 1);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    cells[y * nx + x].push(i as u32);
                }
            }
        }
        self.index = Some(GridIndex { origin: bb.min, cell, nx, ny, cells });
    }

    fn ensure_index(&self) -> Option<&GridIndex> {
        self.index.as_ref()
    }

    /// Triángulo que contiene el punto.
    pub fn find_triangle(&self, p: P2) -> Option<usize> {
        let idx = self.ensure_index()?;
        let tol = idx.cell * 1e-9;
        let fx = (p.x - idx.origin.x) / idx.cell;
        let fy = (p.y - idx.origin.y) / idx.cell;
        if fx < -tol || fy < -tol || fx > idx.nx as f64 + tol || fy > idx.ny as f64 + tol {
            return None;
        }
        let cx = (fx.floor().max(0.0) as usize).min(idx.nx - 1) as f64;
        let cy = (fy.floor().max(0.0) as usize).min(idx.ny - 1) as f64;
        for &ti in &idx.cells[cy as usize * idx.nx + cx as usize] {
            let [a, b, c] = self.tri(ti as usize);
            if bary(p, a.xy(), b.xy(), c.xy()).is_some() {
                return Some(ti as usize);
            }
        }
        None
    }

    pub fn elevation_at(&self, p: P2) -> Option<f64> {
        let ti = self.find_triangle(p)?;
        let [a, b, c] = self.tri(ti);
        let (u, v, w) = bary(p, a.xy(), b.xy(), c.xy())?;
        Some(u * a.z + v * b.z + w * c.z)
    }

    /// Pendiente (m/m) y azimut de la dirección de bajada en el punto.
    pub fn slope_at(&self, p: P2) -> Option<(f64, f64)> {
        let ti = self.find_triangle(p)?;
        Some(tri_slope(self.tri(ti)))
    }

    /// Gota de agua: trayectoria de máxima pendiente desde `p` hasta un punto bajo o el borde.
    pub fn water_drop(&self, p: P2, step: f64) -> Vec<P3> {
        let mut out = Vec::new();
        let Some(z0) = self.elevation_at(p) else { return out };
        out.push(P3::new(p.x, p.y, z0));
        let mut cur = p;
        let mut z = z0;
        for _ in 0..20000 {
            let Some((sl, az)) = self.slope_at(cur) else { break };
            if sl < 1e-6 {
                break;
            }
            let d = crate::geom::P2::new(az.sin(), az.cos());
            let nxt = cur.add(d.scale(step));
            let Some(nz) = self.elevation_at(nxt) else { break };
            if nz >= z - 1e-9 {
                break;
            }
            out.push(P3::new(nxt.x, nxt.y, nz));
            cur = nxt;
            z = nz;
        }
        out
    }

    /// Muestrea la superficie a lo largo de una polilínea cada `step` m (incluye vértices).
    pub fn sample_along(&self, pts: &[P2], step: f64) -> Vec<(f64, Option<f64>)> {
        let mut out = Vec::new();
        let mut acc = 0.0;
        for w in pts.windows(2) {
            let l = w[0].dist(w[1]);
            let n = ((l / step).ceil() as usize).max(1);
            for k in 0..n {
                let t = k as f64 / n as f64;
                out.push((acc + l * t, self.elevation_at(w[0].lerp(w[1], t))));
            }
            acc += l;
        }
        if let Some(last) = pts.last() {
            out.push((acc, self.elevation_at(*last)));
        }
        out
    }

    pub fn stats(&self) -> SurfaceStats {
        let mut s = SurfaceStats { points: self.vertices.len(), triangles: self.triangles.len(), ..Default::default() };
        if self.vertices.is_empty() {
            return s;
        }
        s.min_z = f64::INFINITY;
        s.max_z = f64::NEG_INFINITY;
        let mut used = vec![false; self.vertices.len()];
        for t in &self.triangles {
            for &i in t {
                used[i as usize] = true;
            }
        }
        let mut n = 0.0;
        let mut sum = 0.0;
        for (i, v) in self.vertices.iter().enumerate() {
            if used[i] {
                s.min_z = s.min_z.min(v.z);
                s.max_z = s.max_z.max(v.z);
                sum += v.z;
                n += 1.0;
            }
        }
        s.mean_z = if n > 0.0 { sum / n } else { 0.0 };
        s.min_slope = f64::INFINITY;
        let mut wslope = 0.0;
        for i in 0..self.triangles.len() {
            let tr = self.tri(i);
            let a2 = tri_area2d(tr);
            s.area_2d += a2;
            s.area_3d += tr[1].sub(tr[0]).cross(tr[2].sub(tr[0])).len() * 0.5;
            let sl = tri_slope(tr).0;
            s.min_slope = s.min_slope.min(sl);
            s.max_slope = s.max_slope.max(sl);
            wslope += sl * a2;
        }
        s.mean_slope = if s.area_2d > 0.0 { wslope / s.area_2d } else { 0.0 };
        if !s.min_slope.is_finite() {
            s.min_slope = 0.0;
        }
        if !s.min_z.is_finite() {
            s.min_z = 0.0;
            s.max_z = 0.0;
        }
        s.bbox = Some(self.bbox());
        s
    }

    /// Curvas de nivel cada `interval`, mayores cada `major_every` intervalos.
    pub fn contours(&self, interval: f64, major_every: u32) -> Vec<Contour> {
        if self.triangles.is_empty() || interval <= 0.0 {
            return vec![];
        }
        let st = self.stats();
        let first = (st.min_z / interval).ceil() as i64;
        let last = (st.max_z / interval).floor() as i64;
        if last - first > 20_000 {
            return vec![];
        }
        // Agrupar triángulos por nivel para no recorrer todos en cada cota.
        let mut by_level: HashMap<i64, Vec<usize>> = HashMap::new();
        for i in 0..self.triangles.len() {
            let tr = self.tri(i);
            let lo = tr.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
            let hi = tr.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
            let a = (lo / interval).ceil() as i64;
            let b = (hi / interval).floor() as i64;
            for k in a.max(first)..=b.min(last) {
                by_level.entry(k).or_default().push(i);
            }
        }
        let mut out = Vec::new();
        let mut levels: Vec<_> = by_level.keys().copied().collect();
        levels.sort();
        for k in levels {
            let z = k as f64 * interval;
            let tris = &by_level[&k];
            let major = major_every > 0 && k.rem_euclid(major_every as i64) == 0;
            for pl in self.contour_level(z, tris) {
                out.push(Contour { elevation: z, major, closed: pl.1, pts: pl.0 });
            }
        }
        out
    }

    fn contour_level(&self, z: f64, tris: &[usize]) -> Vec<(Vec<P2>, bool)> {
        // Cada segmento une dos aristas (identificadas por par de vértices ordenado).
        type EK = (u32, u32);
        let eps = 1e-9;
        let hz = |i: u32| {
            let v = self.vertices[i as usize].z;
            if (v - z).abs() < eps {
                z + eps
            } else {
                v
            }
        };
        let cross_pt = |a: u32, b: u32| -> P2 {
            let (pa, pb) = (self.vertices[a as usize], self.vertices[b as usize]);
            let (za, zb) = (hz(a), hz(b));
            let t = (z - za) / (zb - za);
            pa.xy().lerp(pb.xy(), t)
        };
        let key = |a: u32, b: u32| -> EK { if a < b { (a, b) } else { (b, a) } };
        let mut adj: HashMap<EK, Vec<EK>> = HashMap::new();
        let mut pos: HashMap<EK, P2> = HashMap::new();
        for &ti in tris {
            let t = self.triangles[ti];
            let mut hits: Vec<EK> = Vec::with_capacity(2);
            for e in 0..3 {
                let (a, b) = (t[e], t[(e + 1) % 3]);
                let (za, zb) = (hz(a), hz(b));
                if (za < z) != (zb < z) {
                    let k = key(a, b);
                    pos.entry(k).or_insert_with(|| cross_pt(k.0, k.1));
                    hits.push(k);
                }
            }
            if hits.len() == 2 {
                adj.entry(hits[0]).or_default().push(hits[1]);
                adj.entry(hits[1]).or_default().push(hits[0]);
            }
        }
        let mut visited: HashMap<EK, bool> = HashMap::new();
        let mut result = Vec::new();
        // Primero cadenas abiertas (extremos con grado 1), luego anillos.
        let mut starts: Vec<EK> = adj.iter().filter(|(_, v)| v.len() == 1).map(|(k, _)| *k).collect();
        starts.sort();
        let mut rest: Vec<EK> = adj.keys().copied().collect();
        rest.sort();
        starts.extend(rest);
        for s in starts {
            if visited.contains_key(&s) {
                continue;
            }
            let mut chain = vec![s];
            visited.insert(s, true);
            let mut cur = s;
            loop {
                let next = adj.get(&cur).and_then(|ns| ns.iter().find(|n| !visited.contains_key(n)).copied());
                match next {
                    Some(n) => {
                        visited.insert(n, true);
                        chain.push(n);
                        cur = n;
                    }
                    None => break,
                }
            }
            let closed = chain.len() > 2 && adj.get(&cur).map(|ns| ns.contains(&s)).unwrap_or(false);
            let mut pts: Vec<P2> = chain.iter().map(|k| pos[k]).collect();
            if closed {
                pts.push(pts[0]);
            }
            if pts.len() >= 2 {
                result.push((pts, closed));
            }
        }
        result
    }

    /// Bordes exteriores (aristas que pertenecen a un solo triángulo).
    pub fn border_edges(&self) -> Vec<(P2, P2)> {
        let mut count: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &self.triangles {
            for e in 0..3 {
                let (a, b) = (t[e], t[(e + 1) % 3]);
                *count.entry(if a < b { (a, b) } else { (b, a) }).or_insert(0) += 1;
            }
        }
        count
            .into_iter()
            .filter(|(_, c)| *c == 1)
            .map(|((a, b), _)| (self.vertices[a as usize].xy(), self.vertices[b as usize].xy()))
            .collect()
    }

    /// Volumen respecto a otra superficie (self = base/existente, other = comparación/diseño).
    /// Corte = donde el diseño está por debajo del existente.
    pub fn volume_vs(&self, other: &Tin) -> VolumeResult {
        let mut pts: Vec<P3> = Vec::new();
        for v in &self.vertices {
            if let Some(z2) = other.elevation_at(v.xy()) {
                pts.push(P3::new(v.x, v.y, z2 - v.z));
            }
        }
        for v in &other.vertices {
            if let Some(z1) = self.elevation_at(v.xy()) {
                pts.push(P3::new(v.x, v.y, v.z - z1));
            }
        }
        // Densificar con una malla para captar cruces de aristas.
        let bb = {
            let mut b = self.bbox();
            let o = other.bbox();
            b = BBox { min: P2::new(b.min.x.max(o.min.x), b.min.y.max(o.min.y)), max: P2::new(b.max.x.min(o.max.x), b.max.y.min(o.max.y)) };
            b
        };
        if bb.width() > 0.0 && bb.height() > 0.0 {
            let n = 120.0;
            let step = (bb.width().max(bb.height()) / n).max(0.25);
            let mut y = bb.min.y;
            while y <= bb.max.y {
                let mut x = bb.min.x;
                while x <= bb.max.x {
                    let p = P2::new(x, y);
                    if let (Some(a), Some(b)) = (self.elevation_at(p), other.elevation_at(p)) {
                        pts.push(P3::new(x, y, b - a));
                    }
                    x += step;
                }
                y += step;
            }
        }
        let (diff, _) = Tin::build(&pts, &[], None, 0.0);
        let mut r = VolumeResult::default();
        for i in 0..diff.triangles.len() {
            let tr = diff.tri(i);
            let cen = P2::new((tr[0].x + tr[1].x + tr[2].x) / 3.0, (tr[0].y + tr[1].y + tr[2].y) / 3.0);
            if self.find_triangle(cen).is_none() || other.find_triangle(cen).is_none() {
                continue;
            }
            let (f, c) = prism_split(tri_area2d(tr), tr[0].z, tr[1].z, tr[2].z);
            r.fill += f;
            r.cut += c;
            r.area += tri_area2d(tr);
        }
        r.net = r.fill - r.cut;
        r
    }

    /// Volumen respecto a una cota fija (relleno = superficie bajo la cota hasta la cota).
    pub fn volume_vs_elevation(&self, datum: f64) -> VolumeResult {
        let mut r = VolumeResult::default();
        for i in 0..self.triangles.len() {
            let tr = self.tri(i);
            let a = tri_area2d(tr);
            let (f, c) = prism_split(a, datum - tr[0].z, datum - tr[1].z, datum - tr[2].z);
            r.fill += f;
            r.cut += c;
            r.area += a;
        }
        r.net = r.fill - r.cut;
        r
    }
}

impl Surface {
    pub fn new(id: u64, name: &str) -> Self {
        Surface {
            id,
            name: name.into(),
            description: String::new(),
            layer: "C-TOPO".into(),
            definition: SurfaceDefinition::default(),
            style: SurfaceStyle::default(),
            tin: Tin::default(),
        }
    }
}

pub fn tri_area2d(t: [P3; 3]) -> f64 {
    ((t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y)).abs() * 0.5
}

/// Pendiente (m/m) y azimut de máxima bajada.
pub fn tri_slope(t: [P3; 3]) -> (f64, f64) {
    let n = t[1].sub(t[0]).cross(t[2].sub(t[0]));
    if n.z.abs() < 1e-15 {
        return (0.0, 0.0);
    }
    let gx = -n.x / n.z;
    let gy = -n.y / n.z;
    let slope = gx.hypot(gy);
    let dir = crate::geom::azimuth(P2::new(0.0, 0.0), P2::new(-gx, -gy));
    (slope, dir)
}

/// Coordenadas baricéntricas si el punto está dentro (con tolerancia).
pub fn bary(p: P2, a: P2, b: P2, c: P2) -> Option<(f64, f64, f64)> {
    let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
    if d.abs() < 1e-18 {
        return None;
    }
    let u = ((b.y - c.y) * (p.x - c.x) + (c.x - b.x) * (p.y - c.y)) / d;
    let v = ((c.y - a.y) * (p.x - c.x) + (a.x - c.x) * (p.y - c.y)) / d;
    let w = 1.0 - u - v;
    let e = -1e-9;
    if u >= e && v >= e && w >= e {
        Some((u, v, w))
    } else {
        None
    }
}

/// Integra una función lineal sobre un triángulo separando la parte positiva (relleno) y negativa (corte).
pub fn prism_split(area: f64, d0: f64, d1: f64, d2: f64) -> (f64, f64) {
    let net = area * (d0 + d1 + d2) / 3.0;
    let pos_part = |d: [f64; 3]| -> f64 {
        // volumen positivo de una función lineal en el triángulo
        let np = d.iter().filter(|v| **v > 0.0).count();
        let nn = d.iter().filter(|v| **v < 0.0).count();
        if nn == 0 {
            return area * (d[0] + d[1] + d[2]) / 3.0;
        }
        match np {
            0 => 0.0,
            3 => area * (d[0] + d[1] + d[2]) / 3.0,
            1 => {
                let (i, _) = d.iter().enumerate().find(|(_, v)| **v > 0.0).unwrap();
                let a = d[i];
                let b = d[(i + 1) % 3];
                let c = d[(i + 2) % 3];
                let f = (a / (a - b)) * (a / (a - c));
                area * f * a / 3.0
            }
            _ => {
                // dos positivos: positivo = neto - negativo
                let neg = [-d[0], -d[1], -d[2]];
                let (i, _) = neg.iter().enumerate().find(|(_, v)| **v > 0.0).unwrap();
                let a = neg[i];
                let b = neg[(i + 1) % 3];
                let c = neg[(i + 2) % 3];
                let f = (a / (a - b)) * (a / (a - c));
                let negv = area * f * a / 3.0;
                area * (d[0] + d[1] + d[2]) / 3.0 + negv
            }
        }
    };
    let pos = pos_part([d0, d1, d2]);
    let neg = pos - net;
    (pos, neg.max(0.0))
}

/// Color (r,g,b) para análisis de elevación o pendiente, t en [0,1].
pub fn ramp(t: f64) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let stops: [(f64, [f64; 3]); 5] = [
        (0.0, [40.0, 90.0, 200.0]),
        (0.25, [40.0, 180.0, 190.0]),
        (0.5, [90.0, 190.0, 90.0]),
        (0.75, [230.0, 200.0, 60.0]),
        (1.0, [210.0, 70.0, 50.0]),
    ];
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let k = (t - w[0].0) / (w[1].0 - w[0].0);
            let c: Vec<u8> = (0..3).map(|i| (w[0].1[i] + (w[1].1[i] - w[0].1[i]) * k) as u8).collect();
            return [c[0], c[1], c[2]];
        }
    }
    [210, 70, 50]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(n: usize, f: impl Fn(f64, f64) -> f64) -> Vec<P3> {
        let mut v = vec![];
        for i in 0..=n {
            for j in 0..=n {
                let (x, y) = (i as f64 * 10.0, j as f64 * 10.0);
                v.push(P3::new(x, y, f(x, y)));
            }
        }
        v
    }

    #[test]
    fn tin_elevation_and_slope_on_plane() {
        let (tin, rep) = Tin::build(&plane(10, |x, _| 100.0 + 0.05 * x), &[], None, 0.0);
        assert_eq!(rep.duplicates, 0);
        assert_eq!(tin.triangles.len(), 200);
        let z = tin.elevation_at(P2::new(33.0, 47.0)).unwrap();
        assert!((z - 101.65).abs() < 1e-9);
        let (s, dir) = tin.slope_at(P2::new(33.0, 47.0)).unwrap();
        assert!((s - 0.05).abs() < 1e-9);
        assert!((dir.to_degrees() - 270.0).abs() < 1e-6);
        let st = tin.stats();
        assert!((st.area_2d - 10000.0).abs() < 1e-6);
    }

    #[test]
    fn contours_on_plane_are_straight_lines() {
        let (tin, _) = Tin::build(&plane(10, |x, _| 100.0 + 0.05 * x), &[], None, 0.0);
        let cs = tin.contours(1.0, 5);
        // cotas 100..105 → 100 y 105 coinciden con bordes; esperamos 101..104 completas
        let levels: Vec<f64> = cs.iter().map(|c| c.elevation).collect();
        assert!(levels.contains(&101.0) && levels.contains(&104.0));
        let c101 = cs.iter().find(|c| c.elevation == 101.0).unwrap();
        assert!(c101.pts.iter().all(|p| (p.x - 20.0).abs() < 1e-6));
        assert!((crate::geom::polyline_length(&c101.pts) - 100.0).abs() < 1e-6);
        assert!(cs.iter().any(|c| c.major));
    }

    #[test]
    fn volume_between_parallel_planes_and_datum() {
        let (a, _) = Tin::build(&plane(10, |_, _| 100.0), &[], None, 0.0);
        let (b, _) = Tin::build(&plane(10, |_, _| 102.0), &[], None, 0.0);
        let v = a.volume_vs(&b);
        assert!((v.fill - 20000.0).abs() < 1.0, "{:?}", v);
        assert!(v.cut < 1.0);
        let (c, _) = Tin::build(&plane(10, |x, _| 100.0 + 0.02 * x), &[], None, 0.0);
        let vd = c.volume_vs_elevation(101.0);
        // plano de 100 a 102: mitad bajo 101 (relleno 2500) y mitad encima (corte 2500)
        assert!((vd.fill - 2500.0).abs() < 1e-6 && (vd.cut - 2500.0).abs() < 1e-6, "{:?}", vd);
    }

    #[test]
    fn breakline_is_respected() {
        let pts = vec![P3::new(0., 0., 0.), P3::new(10., 0., 0.), P3::new(10., 10., 0.), P3::new(0., 10., 0.)];
        let bl = vec![vec![P3::new(0., 5., 3.), P3::new(10., 5., 3.)]];
        let (tin, rep) = Tin::build(&pts, &bl, None, 0.0);
        assert_eq!(rep.breaklines_added, 1);
        let z = tin.elevation_at(P2::new(2.5, 5.0)).unwrap();
        assert!((z - 3.0).abs() < 1e-6, "z={z}");
    }
}
