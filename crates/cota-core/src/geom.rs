//! Geometría básica 2D/3D usada por todo el núcleo.
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P2 {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl P2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn dist(self, o: P2) -> f64 {
        (self.x - o.x).hypot(self.y - o.y)
    }
    pub fn sub(self, o: P2) -> P2 {
        P2::new(self.x - o.x, self.y - o.y)
    }
    pub fn add(self, o: P2) -> P2 {
        P2::new(self.x + o.x, self.y + o.y)
    }
    pub fn scale(self, k: f64) -> P2 {
        P2::new(self.x * k, self.y * k)
    }
    pub fn dot(self, o: P2) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: P2) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn norm(self) -> P2 {
        let l = self.len();
        if l < 1e-15 {
            P2::new(0.0, 0.0)
        } else {
            self.scale(1.0 / l)
        }
    }
    /// Perpendicular a la izquierda.
    pub fn perp(self) -> P2 {
        P2::new(-self.y, self.x)
    }
    pub fn lerp(self, o: P2, t: f64) -> P2 {
        P2::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
    pub fn rotate(self, ang: f64) -> P2 {
        let (s, c) = ang.sin_cos();
        P2::new(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn with_z(self, z: f64) -> P3 {
        P3 { x: self.x, y: self.y, z }
    }
}

impl P3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
    pub fn xy(self) -> P2 {
        P2::new(self.x, self.y)
    }
    pub fn sub(self, o: P3) -> P3 {
        P3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn dot(self, o: P3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: P3) -> P3 {
        P3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn len(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
    pub fn dist(self, o: P3) -> f64 {
        self.sub(o).len()
    }
}

/// Caja envolvente 2D.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BBox {
    pub min: P2,
    pub max: P2,
}

impl BBox {
    pub fn empty() -> Self {
        BBox {
            min: P2::new(f64::INFINITY, f64::INFINITY),
            max: P2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x
    }
    pub fn add(&mut self, p: P2) {
        self.min.x = self.min.x.min(p.x);
        self.min.y = self.min.y.min(p.y);
        self.max.x = self.max.x.max(p.x);
        self.max.y = self.max.y.max(p.y);
    }
    pub fn merge(&mut self, o: &BBox) {
        if !o.is_empty() {
            self.add(o.min);
            self.add(o.max);
        }
    }
    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }
    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }
    pub fn center(&self) -> P2 {
        self.min.lerp(self.max, 0.5)
    }
    pub fn contains(&self, p: P2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
    pub fn intersects(&self, o: &BBox) -> bool {
        !(o.min.x > self.max.x || o.max.x < self.min.x || o.min.y > self.max.y || o.max.y < self.min.y)
    }
    pub fn from_points<I: IntoIterator<Item = P2>>(it: I) -> Self {
        let mut b = BBox::empty();
        for p in it {
            b.add(p);
        }
        b
    }
}

/// Azimut (desde el norte, horario) en radianes, rango [0, 2π).
pub fn azimuth(a: P2, b: P2) -> f64 {
    let ang = (b.x - a.x).atan2(b.y - a.y);
    norm_angle(ang)
}

pub fn norm_angle(a: f64) -> f64 {
    let mut r = a % (2.0 * PI);
    if r < 0.0 {
        r += 2.0 * PI;
    }
    r
}

/// Ángulo con signo en (-π, π].
pub fn signed_angle(a: f64) -> f64 {
    let mut r = norm_angle(a);
    if r > PI {
        r -= 2.0 * PI;
    }
    r
}

/// Grados decimales → texto grados-minutos-segundos.
pub fn deg_to_dms(deg: f64) -> String {
    let neg = deg < 0.0;
    let d = deg.abs();
    let mut g = d.floor();
    let mut m = ((d - g) * 60.0).floor();
    let mut s = ((d - g) * 60.0 - m) * 60.0;
    if s >= 59.995 {
        s = 0.0;
        m += 1.0;
    }
    if m >= 60.0 {
        m = 0.0;
        g += 1.0;
    }
    format!("{}{}°{:02}'{:05.2}\"", if neg { "-" } else { "" }, g as i64, m as i64, s)
}

/// Rumbo topográfico (N 45°00'00" E) desde azimut en radianes.
pub fn bearing_text(az: f64) -> String {
    let d = norm_angle(az).to_degrees();
    let (ns, ew, ang) = if d <= 90.0 {
        ("N", "E", d)
    } else if d <= 180.0 {
        ("S", "E", 180.0 - d)
    } else if d <= 270.0 {
        ("S", "W", d - 180.0)
    } else {
        ("N", "W", 360.0 - d)
    };
    format!("{} {} {}", ns, deg_to_dms(ang), ew)
}

/// Abscisa al estilo colombiano: K0+125.40. Redondea al centímetro ANTES de separar los kilómetros
/// (999.998 es K1+000.00, no K0+999.99).
pub fn station_text(st: f64) -> String {
    let cm = (st.abs() * 100.0).round();
    let neg = st < 0.0 && cm > 0.0;
    let k = (cm / 100_000.0).floor();
    format!("{}K{}+{:06.2}", if neg { "-" } else { "" }, k as i64, (cm - k * 100_000.0) / 100.0)
}

/// Decimales necesarios para escribir múltiplos de `step` sin mentir (0.5 → 1, 0.25 → 2, 2 → 0).
pub fn decimals_for(step: f64) -> usize {
    (0..4).find(|d| {
        let v = step.abs() * 10f64.powi(*d as i32);
        (v - v.round()).abs() < 1e-6
    }).unwrap_or(4)
}

/// Distancia mínima de un punto a un segmento y parámetro t.
pub fn point_seg_dist(p: P2, a: P2, b: P2) -> (f64, f64) {
    let ab = b.sub(a);
    let l2 = ab.dot(ab);
    if l2 < 1e-20 {
        return (p.dist(a), 0.0);
    }
    let t = (p.sub(a).dot(ab) / l2).clamp(0.0, 1.0);
    (p.dist(a.add(ab.scale(t))), t)
}

/// Intersección de segmentos [a,b] y [c,d]; devuelve (t, u) si se cruzan.
pub fn seg_intersect(a: P2, b: P2, c: P2, d: P2) -> Option<(f64, f64)> {
    let r = b.sub(a);
    let s = d.sub(c);
    let den = r.cross(s);
    if den.abs() < 1e-14 {
        return None;
    }
    let qp = c.sub(a);
    let t = qp.cross(s) / den;
    let u = qp.cross(r) / den;
    if (-1e-12..=1.0 + 1e-12).contains(&t) && (-1e-12..=1.0 + 1e-12).contains(&u) {
        Some((t, u))
    } else {
        None
    }
}

/// Intersección de rectas infinitas a+t*r y c+u*s.
pub fn line_intersect(a: P2, r: P2, c: P2, s: P2) -> Option<P2> {
    let den = r.cross(s);
    if den.abs() < 1e-14 {
        return None;
    }
    let t = c.sub(a).cross(s) / den;
    Some(a.add(r.scale(t)))
}

/// Área firmada de un polígono (positiva si es antihorario).
pub fn polygon_area(pts: &[P2]) -> f64 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    // relativo al primer vértice: con coordenadas de millones (MAGNA-SIRGAS) los productos cruzados
    // directos pierden varios cm² por cancelación
    let o = pts[0];
    let mut a = 0.0;
    for i in 1..n - 1 {
        a += pts[i].sub(o).cross(pts[i + 1].sub(o));
    }
    a * 0.5
}

pub fn point_in_polygon(p: P2, poly: &[P2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (pi, pj) = (poly[i], poly[j]);
        if (pi.y > p.y) != (pj.y > p.y) {
            let x = pj.x + (p.y - pj.y) * (pi.x - pj.x) / (pi.y - pj.y);
            if p.x < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

pub fn polyline_length(pts: &[P2]) -> f64 {
    pts.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// Interpolación lineal en una tabla (x creciente). Fuera de rango devuelve None.
pub fn interp_xy(table: &[(f64, f64)], x: f64) -> Option<f64> {
    if table.is_empty() {
        return None;
    }
    if x < table[0].0 - 1e-9 || x > table[table.len() - 1].0 + 1e-9 {
        return None;
    }
    if table.len() == 1 {
        return Some(table[0].1);
    }
    let i = match table.binary_search_by(|p| p.0.partial_cmp(&x).unwrap_or(std::cmp::Ordering::Less)) {
        Ok(i) => return Some(table[i].1),
        Err(i) => i,
    };
    let i = i.clamp(1, table.len() - 1);
    let (x0, y0) = table[i - 1];
    let (x1, y1) = table[i];
    if (x1 - x0).abs() < 1e-12 {
        return Some(y0);
    }
    Some(y0 + (y1 - y0) * (x - x0) / (x1 - x0))
}

/// Integral de (top - bottom) en x, separando corte (top bajo... ) — devuelve (positivo, negativo).
/// `a` y `b` son polilíneas en x creciente. Calcula ∫ max(a-b,0) y ∫ max(b-a,0) en el rango común.
pub fn area_between(a: &[(f64, f64)], b: &[(f64, f64)]) -> (f64, f64) {
    if a.len() < 2 || b.len() < 2 {
        return (0.0, 0.0);
    }
    let lo = a[0].0.max(b[0].0);
    let hi = a[a.len() - 1].0.min(b[b.len() - 1].0);
    if hi <= lo {
        return (0.0, 0.0);
    }
    let mut xs: Vec<f64> = a.iter().chain(b.iter()).map(|p| p.0).filter(|x| *x >= lo && *x <= hi).collect();
    xs.push(lo);
    xs.push(hi);
    xs.sort_by(|p, q| p.partial_cmp(q).unwrap());
    xs.dedup_by(|p, q| (*p - *q).abs() < 1e-9);
    let (mut pos, mut neg) = (0.0, 0.0);
    for w in xs.windows(2) {
        let (x0, x1) = (w[0], w[1]);
        let d0 = interp_xy(a, x0).unwrap_or(0.0) - interp_xy(b, x0).unwrap_or(0.0);
        let d1 = interp_xy(a, x1).unwrap_or(0.0) - interp_xy(b, x1).unwrap_or(0.0);
        let dx = x1 - x0;
        if d0 >= 0.0 && d1 >= 0.0 {
            pos += (d0 + d1) * 0.5 * dx;
        } else if d0 <= 0.0 && d1 <= 0.0 {
            neg += -(d0 + d1) * 0.5 * dx;
        } else {
            // cruce dentro del tramo
            let xc = dx * d0.abs() / (d0.abs() + d1.abs());
            if d0 > 0.0 {
                pos += d0 * xc * 0.5;
                neg += -d1 * (dx - xc) * 0.5;
            } else {
                neg += -d0 * xc * 0.5;
                pos += d1 * (dx - xc) * 0.5;
            }
        }
    }
    (pos, neg)
}

/// Offset de una polilínea abierta (positivo a la izquierda).
pub fn offset_polyline(pts: &[P2], d: f64) -> Vec<P2> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        if i == 0 {
            let dir = pts[1].sub(pts[0]).norm();
            out.push(pts[0].add(dir.perp().scale(d)));
        } else if i == n - 1 {
            let dir = pts[n - 1].sub(pts[n - 2]).norm();
            out.push(pts[n - 1].add(dir.perp().scale(d)));
        } else {
            let d1 = pts[i].sub(pts[i - 1]).norm();
            let d2 = pts[i + 1].sub(pts[i]).norm();
            let a = pts[i - 1].add(d1.perp().scale(d));
            let c = pts[i].add(d2.perp().scale(d));
            match line_intersect(a, d1, c, d2) {
                Some(p) if p.dist(pts[i]) < d.abs() * 10.0 => out.push(p),
                _ => out.push(pts[i].add(d1.perp().scale(d))),
            }
        }
    }
    out
}

/// Offset de un polígono cerrado (sin repetir el primer vértice); todas las esquinas se resuelven a inglete.
pub fn offset_ring(pts: &[P2], d: f64) -> Vec<P2> {
    let n = pts.len();
    if n < 3 {
        return offset_polyline(pts, d);
    }
    (0..n)
        .map(|i| {
            let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let (d1, d2) = (b.sub(a).norm(), c.sub(b).norm());
            match line_intersect(a.add(d1.perp().scale(d)), d1, b.add(d2.perp().scale(d)), d2) {
                Some(p) if p.dist(b) < d.abs() * 10.0 => p,
                _ => b.add(d1.perp().scale(d)),
            }
        })
        .collect()
}

/// Distancia mínima exacta entre dos segmentos 3D.
pub fn seg_seg_dist3(p1: P3, q1: P3, p2: P3, q2: P3) -> f64 {
    let dot = |a: P3, b: P3| a.x * b.x + a.y * b.y + a.z * b.z;
    let (d1, d2, r) = (q1.sub(p1), q2.sub(p2), p1.sub(p2));
    let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    let (s, t);
    if a <= 1e-18 && e <= 1e-18 {
        return p1.dist(p2);
    }
    if a <= 1e-18 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = dot(d1, r);
        if e <= 1e-18 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = dot(d1, d2);
            let den = a * e - b * b;
            let mut ss = if den > 1e-14 * a * e { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
            let mut tt = (b * ss + f) / e;
            if tt < 0.0 {
                tt = 0.0;
                ss = (-c / a).clamp(0.0, 1.0);
            } else if tt > 1.0 {
                tt = 1.0;
                ss = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = ss;
            t = tt;
        }
    }
    let at = |p: P3, d: P3, k: f64| P3::new(p.x + d.x * k, p.y + d.y * k, p.z + d.z * k);
    at(p1, d1, s).dist(at(p2, d2, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn azimuth_and_bearing() {
        let a = P2::new(0.0, 0.0);
        assert!((azimuth(a, P2::new(1.0, 1.0)).to_degrees() - 45.0).abs() < 1e-9);
        assert!((azimuth(a, P2::new(-1.0, 0.0)).to_degrees() - 270.0).abs() < 1e-9);
        assert_eq!(bearing_text(45f64.to_radians()), "N 45°00'00.00\" E");
    }

    #[test]
    fn station_format() {
        assert_eq!(station_text(1125.4), "K1+125.40");
        assert_eq!(station_text(0.0), "K0+000.00");
    }

    #[test]
    fn area_between_works() {
        let a = vec![(0.0, 1.0), (10.0, 1.0)];
        let b = vec![(0.0, 0.0), (10.0, 2.0)];
        let (p, n) = area_between(&a, &b);
        assert!((p - 2.5).abs() < 1e-9 && (n - 2.5).abs() < 1e-9);
        assert!((polygon_area(&[P2::new(0., 0.), P2::new(2., 0.), P2::new(2., 2.), P2::new(0., 2.)]) - 4.0).abs() < 1e-12);
    }
}
