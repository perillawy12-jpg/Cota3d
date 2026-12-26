//! Alineamientos horizontales por PI con curvas circulares.
//! Convención de desplazamientos: positivo a la DERECHA del sentido de avance (como Civil 3D).
use crate::geom::{azimuth, bearing_text, deg_to_dms, point_seg_dist, signed_angle, station_text, P2};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pi {
    pub p: P2,
    /// Radio de la curva en este PI (ignorado en el primero y el último). 0 = sin curva.
    pub radius: f64,
    /// Longitud de la espiral (clotoide) de entrada y de salida. 0 = curva circular simple.
    #[serde(default)]
    pub spiral_in: f64,
    #[serde(default)]
    pub spiral_out: f64,
}

/// Curva que cabe de verdad en un PI (ver `Alignment::fitted`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fit {
    r: f64,
    ls1: f64,
    ls2: f64,
}

/// Punto de una clotoide que arranca en el origen hacia +x con curvatura `k0` y termina con `k1` en `len`.
/// Devuelve (x, y, giro) en `s`.
fn clothoid(k0: f64, k1: f64, len: f64, s: f64) -> (f64, f64, f64) {
    // cuadratura de Gauss de 5 puntos en 4 tramos: error < 1e-12 para giros de hasta ~2 rad
    const X: [f64; 5] = [0.0, 0.538_469_310_105_683, -0.538_469_310_105_683, 0.906_179_845_938_664, -0.906_179_845_938_664];
    const W: [f64; 5] = [0.568_888_888_888_889, 0.478_628_670_499_366, 0.478_628_670_499_366, 0.236_926_885_056_189, 0.236_926_885_056_189];
    let th = |u: f64| k0 * u + (k1 - k0) * u * u / (2.0 * len);
    let (mut x, mut y) = (0.0, 0.0);
    let h = s / 4.0;
    for i in 0..4 {
        let m = (i as f64 + 0.5) * h;
        for (n, w) in X.iter().zip(&W) {
            let t = th(m + n * h / 2.0);
            x += w * t.cos() * h / 2.0;
            y += w * t.sin() * h / 2.0;
        }
    }
    (x, y, th(s))
}

/// Tangentes (T1, T2) de una curva con espirales; con espirales nulas es R·tan(Δ/2).
fn tangents(f: Fit, delta: f64) -> (f64, f64) {
    let shift = |l: f64| {
        if l <= 0.0 {
            return (0.0, 0.0);
        }
        let (x, y, th) = clothoid(0.0, 1.0 / f.r, l, l);
        (x - f.r * th.sin(), y - f.r * (1.0 - th.cos()))
    };
    let ((k1, p1), (k2, p2)) = (shift(f.ls1), shift(f.ls2));
    let (sd, cd) = delta.sin_cos();
    (k1 + (f.r + p2 - (f.r + p1) * cd) / sd, k2 + (f.r + p1 - (f.r + p2) * cd) / sd)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alignment {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub layer: String,
    pub start_station: f64,
    pub pis: Vec<Pi>,
    /// Velocidad de diseño en km/h (para chequeos).
    pub design_speed: f64,
    /// Peralte máximo (m/m) para el chequeo de radio mínimo.
    pub e_max: f64,
    pub label_major: f64,
    pub label_minor: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    Line { start: P2, end: P2, sta: f64, len: f64 },
    /// `rot` = +1 antihorario (izquierda), -1 horario (derecha)
    Arc { start: P2, end: P2, center: P2, radius: f64, rot: f64, sta: f64, len: f64, pi_index: usize },
    /// Clotoide: la curvatura varía linealmente de `k0` a `k1` (1/m, siempre ≥ 0; el lado lo da `rot`).
    Spiral { start: P2, end: P2, az0: f64, k0: f64, k1: f64, rot: f64, sta: f64, len: f64, pi_index: usize },
}

impl Element {
    pub fn sta(&self) -> f64 {
        match self {
            Element::Line { sta, .. } | Element::Arc { sta, .. } | Element::Spiral { sta, .. } => *sta,
        }
    }
    pub fn len(&self) -> f64 {
        match self {
            Element::Line { len, .. } | Element::Arc { len, .. } | Element::Spiral { len, .. } => *len,
        }
    }
    pub fn start(&self) -> P2 {
        match self {
            Element::Line { start, .. } | Element::Arc { start, .. } | Element::Spiral { start, .. } => *start,
        }
    }
    pub fn end(&self) -> P2 {
        match self {
            Element::Line { end, .. } | Element::Arc { end, .. } | Element::Spiral { end, .. } => *end,
        }
    }
    /// Punto y azimut a una distancia `s` desde el inicio del elemento.
    pub fn eval(&self, s: f64) -> (P2, f64) {
        match *self {
            Element::Line { start, end, len, .. } => {
                let t = if len > 0.0 { s / len } else { 0.0 };
                (start.lerp(end, t), azimuth(start, end))
            }
            Element::Arc { start, center, radius, rot, .. } => {
                let a0 = (start.y - center.y).atan2(start.x - center.x);
                let a = a0 + rot * s / radius;
                let p = P2::new(center.x + radius * a.cos(), center.y + radius * a.sin());
                // tangente: radial rotado 90° en el sentido de giro
                let rad = P2::new(a.cos(), a.sin());
                let tan = if rot > 0.0 { rad.perp() } else { rad.perp().scale(-1.0) };
                (p, azimuth(P2::new(0.0, 0.0), tan))
            }
            Element::Spiral { start, az0, k0, k1, rot, len, .. } => {
                let (x, y, th) = clothoid(k0, k1, len, s);
                let fwd = P2::new(az0.sin(), az0.cos());
                let side = fwd.perp().scale(rot); // hacia el centro de la curva
                (start.add(fwd.scale(x)).add(side.scale(y)), (az0 - rot * th).rem_euclid(2.0 * PI))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurveRow {
    pub pi_index: usize,
    pub pi: P2,
    pub delta_deg: f64,
    pub direction: String,
    pub radius: f64,
    pub tangent: f64,
    pub length: f64,
    pub external: f64,
    pub chord: f64,
    pub mid_ordinate: f64,
    pub sta_pc: f64,
    pub sta_pi: f64,
    pub sta_pt: f64,
    /// Longitudes de espiral y abscisas TE / ET (iguales a PC / PT si no hay espirales).
    pub spiral_in: f64,
    pub spiral_out: f64,
    pub sta_te: f64,
    pub sta_et: f64,
}

/// Coeficiente de fricción lateral máximo por velocidad (km/h), valores típicos INVIAS/AASHTO.
pub fn f_max(v: f64) -> f64 {
    let t = [
        (20.0, 0.35),
        (30.0, 0.28),
        (40.0, 0.23),
        (50.0, 0.19),
        (60.0, 0.17),
        (70.0, 0.15),
        (80.0, 0.14),
        (90.0, 0.13),
        (100.0, 0.12),
        (110.0, 0.11),
        (120.0, 0.09),
        (130.0, 0.08),
    ];
    crate::geom::interp_xy(&t, v.clamp(20.0, 130.0)).unwrap_or(0.15)
}

/// Longitud mínima de espiral (m): la mayor entre variación de aceleración centrífuga, transición del
/// peralte y percepción estética (criterios del Manual de Diseño Geométrico, INVIAS 2008).
/// `lane` es el ancho que gira alrededor del eje.
pub fn min_spiral(v: f64, r: f64, e: f64, lane: f64) -> f64 {
    if r <= 0.0 {
        return 0.0;
    }
    // variación máxima de la aceleración centrífuga J (m/s³) por velocidad
    let j = crate::geom::interp_xy(&[(30.0, 0.7), (60.0, 0.7), (70.0, 0.6), (80.0, 0.5), (100.0, 0.45), (120.0, 0.4)], v.clamp(30.0, 120.0)).unwrap_or(0.5);
    let dyn_l = (v / (46.656 * j) * (v * v / r - 127.0 * e)).max(0.0);
    let trans = lane * e / max_ramp(v);
    // A ≥ R/3 y disloque ≥ 0.25 m
    dyn_l.max(trans).max(r / 9.0).max((6.0 * r).sqrt())
}

/// Pendiente relativa máxima del borde respecto al eje (m/m) por velocidad, INVIAS 2008.
pub fn max_ramp(v: f64) -> f64 {
    crate::geom::interp_xy(&[(20.0, 1.35), (30.0, 1.28), (40.0, 0.96), (50.0, 0.77), (60.0, 0.60), (70.0, 0.55), (80.0, 0.50), (90.0, 0.47), (100.0, 0.44), (110.0, 0.41), (120.0, 0.38), (130.0, 0.35)], v.clamp(20.0, 130.0)).unwrap_or(0.6) / 100.0
}

/// Radio mínimo R = V² / (127 (e + f)).
pub fn min_radius(v: f64, e: f64) -> f64 {
    v * v / (127.0 * (e + f_max(v)))
}

impl Alignment {
    pub fn new(id: u64, name: &str, pts: &[P2], radius: f64) -> Self {
        Alignment {
            id,
            name: name.into(),
            description: String::new(),
            layer: "C-ROAD-ALIN".into(),
            start_station: 0.0,
            pis: pts.iter().map(|p| Pi { p: *p, radius, ..Default::default() }).collect(),
            design_speed: 40.0,
            e_max: 0.08,
            label_major: 100.0,
            label_minor: 20.0,
        }
    }

    /// Radio que de verdad se usa en cada PI: el pedido, o el mayor que cabe si las tangentes de curvas
    /// vecinas se traslapan. 0 = sin curva (PI repetido, extremo o giro de casi 180°).
    pub fn effective_radii(&self) -> Vec<f64> {
        self.fitted().iter().map(|f| f.r).collect()
    }

    /// Radio y espirales que caben en cada PI. La espiral se acorta si por sí sola gira más que Δ, y todo
    /// el conjunto se reduce a escala (la geometría es semejante) si no cabe entre los PI vecinos.
    fn fitted(&self) -> Vec<Fit> {
        let n = self.pis.len();
        let mut f = vec![Fit::default(); n];
        if n < 3 {
            return f;
        }
        let pos = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
        let seq = self.distinct();
        let mut tan = vec![(0.0, 0.0); n];
        for w in seq.windows(3) {
            let (i, pi) = (w[1], &self.pis[w[1]]);
            let (a, b, c) = (self.pis[w[0]].p, pi.p, self.pis[w[2]].p);
            let delta = signed_angle(azimuth(b, c) - azimuth(a, b)).abs();
            let r = pos(pi.radius);
            if r <= 1e-6 || delta < 1e-9 || delta > PI - 0.01 {
                continue;
            }
            let (mut l1, mut l2) = (pos(pi.spiral_in), pos(pi.spiral_out));
            let th = (l1 + l2) / (2.0 * r);
            if th > delta {
                (l1, l2) = (l1 * delta / th, l2 * delta / th);
            }
            f[i] = Fit { r, ls1: l1, ls2: l2 };
            tan[i] = tangents(f[i], delta);
        }
        let mut k = vec![1.0f64; n];
        for w in seq.windows(2) {
            let l = self.pis[w[0]].p.dist(self.pis[w[1]].p);
            let t = tan[w[0]].1 + tan[w[1]].0;
            // milésima de milímetro de tolerancia: curvas compuestas importadas encajan justo
            if t > l + 1e-6 {
                k[w[0]] = k[w[0]].min(l / t);
                k[w[1]] = k[w[1]].min(l / t);
            }
        }
        f.iter().zip(&k).map(|(f, k)| Fit { r: f.r * k, ls1: f.ls1 * k, ls2: f.ls2 * k }).collect()
    }

    /// Índices de los PI sin los repetidos consecutivos.
    fn distinct(&self) -> Vec<usize> {
        let mut v: Vec<usize> = Vec::new();
        for (i, p) in self.pis.iter().enumerate() {
            if v.last().map(|j| self.pis[*j].p.dist(p.p) > 1e-6).unwrap_or(true) {
                v.push(i);
            }
        }
        v
    }

    /// Calcula la secuencia de elementos (rectas y arcos). Siempre es continua: ver `effective_radii`.
    pub fn elements(&self) -> Vec<Element> {
        let seq = self.distinct();
        let n = seq.len();
        let mut els = Vec::new();
        if n < 2 {
            return els;
        }
        let fits = self.fitted();
        let mut cur = self.pis[seq[0]].p;
        let mut sta = self.start_station;
        for k in 1..n {
            let i = seq[k];
            let pi = self.pis[i].p;
            if k == n - 1 {
                let len = cur.dist(pi);
                if len > 1e-9 {
                    els.push(Element::Line { start: cur, end: pi, sta, len });
                }
                break;
            }
            let prev = self.pis[seq[k - 1]].p;
            let next = self.pis[seq[k + 1]].p;
            let din = pi.sub(prev).norm();
            let dout = next.sub(pi).norm();
            let delta = signed_angle(azimuth(pi, next) - azimuth(prev, pi)); // + = giro derecha (azimut horario)
            let f = fits[i];
            let r = f.r;
            if r <= 1e-6 || delta.abs() < 1e-9 {
                let len = cur.dist(pi);
                if len > 1e-9 {
                    els.push(Element::Line { start: cur, end: pi, sta, len });
                    sta += len;
                }
                cur = pi;
                continue;
            }
            let (t1, t2) = tangents(f, delta.abs());
            let ts = pi.sub(din.scale(t1));
            let st = pi.add(dout.scale(t2));
            let len = cur.dist(ts);
            if len > 1e-7 && din.dot(ts.sub(cur)) > 0.0 {
                els.push(Element::Line { start: cur, end: ts, sta, len });
                sta += len;
            }
            // giro a la derecha (delta>0 en azimut) = horario en coordenadas cartesianas
            let rot = if delta > 0.0 { -1.0 } else { 1.0 };
            let (mut pc, mut az) = (ts, azimuth(P2::default(), din));
            if f.ls1 > 1e-9 {
                let mut e = Element::Spiral { start: ts, end: ts, az0: az, k0: 0.0, k1: 1.0 / r, rot, sta, len: f.ls1, pi_index: i };
                let (q, a) = e.eval(f.ls1);
                if let Element::Spiral { end, .. } = &mut e {
                    *end = q;
                }
                els.push(e);
                sta += f.ls1;
                (pc, az) = (q, a);
            }
            let center = pc.add(P2::new(az.sin(), az.cos()).perp().scale(rot * r));
            let dc = (delta.abs() - (f.ls1 + f.ls2) / (2.0 * r)).max(0.0);
            // PT: extremo exacto de la espiral de salida recorrida al revés desde ST
            let pt = if f.ls2 > 1e-9 {
                let (x, y, _) = clothoid(0.0, 1.0 / r, f.ls2, f.ls2);
                st.sub(dout.scale(x)).add(dout.perp().scale(rot * y))
            } else {
                st
            };
            let lc = r * dc;
            if lc > 1e-9 {
                els.push(Element::Arc { start: pc, end: pt, center, radius: r, rot, sta, len: lc, pi_index: i });
                sta += lc;
            }
            if f.ls2 > 1e-9 {
                let az0 = azimuth(P2::default(), dout) + rot * f.ls2 / (2.0 * r);
                els.push(Element::Spiral { start: pt, end: st, az0, k0: 1.0 / r, k1: 0.0, rot, sta, len: f.ls2, pi_index: i });
                sta += f.ls2;
            }
            let pt = st;
            cur = pt;
        }
        els
    }

    pub fn length(&self) -> f64 {
        self.elements().iter().map(|e| e.len()).sum()
    }

    pub fn end_station(&self) -> f64 {
        self.start_station + self.length()
    }

    /// Punto a una abscisa y desplazamiento (+ derecha). Devuelve (punto, azimut).
    pub fn point_at(&self, station: f64, offset: f64) -> Option<(P2, f64)> {
        let els = self.elements();
        let last = els.last()?;
        let end = last.sta() + last.len();
        if station < self.start_station - 1e-6 || station > end + 1e-6 {
            return None;
        }
        let st = station.clamp(self.start_station, end);
        let el = els.iter().find(|e| st <= e.sta() + e.len() + 1e-9).unwrap_or(last);
        let (p, az) = el.eval(st - el.sta());
        let right = P2::new(az.cos(), -az.sin()); // derecha del rumbo (az desde el norte)
        Some((p.add(right.scale(offset)), az))
    }

    /// Abscisa y desplazamiento de un punto (el más cercano al eje). None si el punto queda antes del
    /// inicio o después del final: ahí no hay perpendicular al eje.
    pub fn station_offset(&self, p: P2) -> Option<(f64, f64)> {
        self.station_offset_tol(p, 1e-6)
    }

    /// Igual, aceptando puntos hasta `tol` m más allá de los extremos (p. ej. un pozo junto al K0+000).
    pub fn station_offset_tol(&self, p: P2, tol: f64) -> Option<(f64, f64)> {
        let mut best: Option<(f64, f64, f64)> = None; // dist, sta, off
        let els = self.elements();
        let last = els.len().wrapping_sub(1);
        for (i, el) in els.into_iter().enumerate() {
            // la holgura vale solo en los extremos del eje: dentro, prolongar una curva daría abscisas falsas
            let end_tol = tol;
            let tol = if i == 0 || i == last { tol } else { tol.min(1e-6) };
            match el {
                Element::Line { start, end, sta, len } => {
                    let tol = end_tol;
                    let dir = end.sub(start).norm();
                    let along = p.sub(start).dot(dir);
                    if (i == 0 && along < -tol) || (i == last && along > len + tol) {
                        continue;
                    }
                    let (d, t) = point_seg_dist(p, start, end);
                    let side = dir.cross(p.sub(start));
                    // más allá del extremo la distancia que cuenta es la perpendicular al eje prolongado
                    let out = (i == 0 && along < 0.0) || (i == last && along > len);
                    let off = if out { -side } else if side > 0.0 { -d } else { d };
                    if best.map(|b| d < b.0).unwrap_or(true) {
                        best = Some((d, sta + t * len, off));
                    }
                }
                Element::Arc { start, center, radius, rot, sta, len, .. } => {
                    let a0 = (start.y - center.y).atan2(start.x - center.x);
                    let ap = (p.y - center.y).atan2(p.x - center.x);
                    let mut da = (ap - a0) * rot;
                    while da < -1e-9 {
                        da += 2.0 * PI;
                    }
                    let mut s = da * radius;
                    // un pelo antes del PC se lee como casi una vuelta completa
                    if 2.0 * PI * radius - s <= tol {
                        s = 0.0;
                    }
                    if s <= len + tol.max(1e-9) {
                        let rc = p.dist(center);
                        let d = (rc - radius).abs();
                        // izquierda del avance = hacia el centro si rot>0
                        let off = if rot > 0.0 { rc - radius } else { radius - rc };
                        if best.map(|b| d < b.0).unwrap_or(true) {
                            best = Some((d, sta + s.min(len), off));
                        }
                    }
                }
                Element::Spiral { sta, len, .. } => {
                    // f(s) = (p − c(s))·t(s): cero donde el radio vector es perpendicular al eje
                    let g = |s: f64| {
                        let (c, az) = el.eval(s);
                        p.sub(c).dot(P2::new(az.sin(), az.cos()))
                    };
                    let mut cand: Vec<f64> = Vec::new();
                    let n = 12;
                    let mut g0 = g(0.0);
                    if g0.abs() <= tol.max(1e-9) {
                        cand.push(0.0);
                    }
                    for i in 0..n {
                        let (mut a, mut b) = (len * i as f64 / n as f64, len * (i + 1) as f64 / n as f64);
                        let g1 = g(b);
                        if (g0 > 0.0) != (g1 > 0.0) {
                            let pos = g0 > 0.0;
                            for _ in 0..48 {
                                let m = 0.5 * (a + b);
                                if (g(m) > 0.0) == pos {
                                    a = m;
                                } else {
                                    b = m;
                                }
                            }
                            cand.push(0.5 * (a + b));
                        }
                        g0 = g1;
                    }
                    if g0.abs() <= tol.max(1e-9) {
                        cand.push(len);
                    }
                    for s in cand {
                        let (c, az) = el.eval(s);
                        let d = p.dist(c);
                        let side = P2::new(az.sin(), az.cos()).cross(p.sub(c));
                        if best.map(|b| d < b.0).unwrap_or(true) {
                            best = Some((d, sta + s, if side > 0.0 { -d } else { d }));
                        }
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Polilínea de dibujo con un paso máximo en las curvas.
    pub fn polyline(&self, arc_step: f64) -> Vec<P2> {
        let mut pts = Vec::new();
        for el in self.elements() {
            match el {
                Element::Line { start, end, .. } => {
                    if pts.is_empty() {
                        pts.push(start);
                    }
                    pts.push(end);
                }
                Element::Arc { len, .. } | Element::Spiral { len, .. } => {
                    let n = ((len / arc_step.max(1e-3)).ceil() as usize).clamp(2, 5000);
                    for k in 0..=n {
                        let (p, _) = el.eval(len * k as f64 / n as f64);
                        if k == 0 && !pts.is_empty() {
                            continue;
                        }
                        pts.push(p);
                    }
                }
            }
        }
        pts
    }

    pub fn curve_table(&self) -> Vec<CurveRow> {
        let mut rows = Vec::new();
        let els = self.elements();
        let fits = self.fitted();
        for el in &els {
            if let Element::Arc { radius, rot, sta, len, pi_index, start, end, center } = *el {
                let f = fits[pi_index];
                let arc = len / radius;
                let delta = arc + (f.ls1 + f.ls2) / (2.0 * radius);
                let (t, _) = tangents(f, delta);
                // externa: del PI al arco, medida hacia el centro
                let external = self.pis[pi_index].p.dist(center) - radius;
                rows.push(CurveRow {
                    pi_index,
                    pi: self.pis[pi_index].p,
                    delta_deg: delta.to_degrees(),
                    direction: if rot > 0.0 { "Izquierda".into() } else { "Derecha".into() },
                    radius,
                    tangent: t,
                    length: len,
                    external,
                    chord: start.dist(end),
                    mid_ordinate: radius * (1.0 - (arc / 2.0).cos()),
                    sta_pc: sta,
                    sta_pi: sta - f.ls1 + t,
                    sta_pt: sta + len,
                    spiral_in: f.ls1,
                    spiral_out: f.ls2,
                    sta_te: sta - f.ls1,
                    sta_et: sta + len + f.ls2,
                });
            }
        }
        rows
    }

    /// Advertencias de diseño: radios menores al mínimo, curvas que se traslapan.
    pub fn check(&self) -> Vec<String> {
        let mut w = Vec::new();
        let rmin = min_radius(self.design_speed, self.e_max);
        let n = self.pis.len();
        let mut tans = vec![0.0; n];
        for i in 1..n.saturating_sub(1) {
            let r = self.pis[i].radius;
            let (prev, pi, next) = (self.pis[i - 1].p, self.pis[i].p, self.pis[i + 1].p);
            let delta = signed_angle(azimuth(pi, next) - azimuth(prev, pi)).abs();
            if r > 0.0 {
                tans[i] = r * (delta / 2.0).tan();
                if r + 1e-9 < rmin {
                    w.push(format!(
                        "PI {}: radio {:.2} m menor que el mínimo {:.2} m para {:.0} km/h (e = {:.0} %)",
                        i,
                        r,
                        rmin,
                        self.design_speed,
                        self.e_max * 100.0
                    ));
                }
            }
        }
        for (i, r) in self.effective_radii().iter().enumerate() {
            let pedido = self.pis[i].radius;
            if i > 0 && i + 1 < n && pedido > 0.0 && *r < pedido - 1e-6 {
                w.push(if *r <= 1e-6 {
                    format!("PI {}: no se puede trazar la curva (PI repetido o el eje se devuelve); queda en ángulo", i)
                } else {
                    format!("PI {}: el radio {:.2} m no cabe entre los PI vecinos; se dibuja con {:.2} m", i, pedido, r)
                });
            }
        }
        for i in 0..n.saturating_sub(1) {
            let l = self.pis[i].p.dist(self.pis[i + 1].p);
            if tans[i] + tans[i + 1] > l + 1e-6 {
                w.push(format!(
                    "Tramo PI {}–PI {}: las curvas se traslapan (T1 + T2 = {:.2} m > {:.2} m de tangente)",
                    i,
                    i + 1,
                    tans[i] + tans[i + 1],
                    l
                ));
            }
        }
        w
    }

    /// Informe de abscisas cada `step` m.
    pub fn station_report(&self, step: f64) -> String {
        let step = if step.is_finite() && step >= 0.01 { step } else { 20.0 };
        let mut s = String::from("Abscisa,Este,Norte,Rumbo\n");
        let mut st = (self.start_station / step).ceil() * step;
        let end = self.end_station();
        let step = step.max((end - self.start_station) / 200_000.0);
        let mut list = vec![self.start_station];
        while st < end - 1e-6 {
            if st > self.start_station + 1e-6 {
                list.push(st);
            }
            st += step;
        }
        for r in self.curve_table() {
            list.extend([r.sta_te, r.sta_pc, r.sta_pt, r.sta_et]);
        }
        list.push(end);
        list.sort_by(|a, b| a.partial_cmp(b).unwrap());
        list.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        for st in list {
            if let Some((p, az)) = self.point_at(st, 0.0) {
                s += &format!("{},{:.3},{:.3},{}\n", station_text(st), p.x, p.y, bearing_text(az));
            }
        }
        s
    }

    pub fn curve_report(&self) -> String {
        let mut s = String::from("PI,Este PI,Norte PI,Delta,Sentido,Radio,Tangente,Longitud,Externa,Cuerda,Abs PC,Abs PI,Abs PT,Espiral entrada,Espiral salida,Abs TE,Abs ET\n");
        for r in self.curve_table() {
            s += &format!(
                "{},{:.3},{:.3},{},{},{:.2},{:.3},{:.3},{:.3},{:.3},{},{},{},{:.2},{:.2},{},{}\n",
                r.pi_index,
                r.pi.x,
                r.pi.y,
                deg_to_dms(r.delta_deg),
                r.direction,
                r.radius,
                r.tangent,
                r.length,
                r.external,
                r.chord,
                station_text(r.sta_pc),
                station_text(r.sta_pi),
                station_text(r.sta_pt),
                r.spiral_in,
                r.spiral_out,
                station_text(r.sta_te),
                station_text(r.sta_et)
            );
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Alignment {
        // recta al norte 100 m, giro 90° a la derecha, recta al este 100 m
        Alignment::new(1, "Eje 1", &[P2::new(0.0, 0.0), P2::new(0.0, 100.0), P2::new(100.0, 100.0)], 30.0)
    }

    #[test]
    fn curve_geometry() {
        let a = sample();
        let els = a.elements();
        assert_eq!(els.len(), 3);
        let t = a.curve_table();
        assert!((t[0].tangent - 30.0).abs() < 1e-9);
        assert!((t[0].length - 30.0 * PI / 2.0).abs() < 1e-9);
        assert_eq!(t[0].direction, "Derecha");
        let total = 70.0 + 30.0 * PI / 2.0 + 70.0;
        assert!((a.length() - total).abs() < 1e-9);
    }

    #[test]
    fn point_and_station_roundtrip() {
        let a = sample();
        let (p, az) = a.point_at(50.0, 5.0).unwrap();
        assert!((p.x - 5.0).abs() < 1e-9 && (p.y - 50.0).abs() < 1e-9); // 5 m a la derecha (este)
        assert!(az.abs() < 1e-9);
        for st in [10.0, 80.0, 95.0, 150.0] {
            for off in [-3.0, 0.0, 4.5] {
                let (q, _) = a.point_at(st, off).unwrap();
                let (s2, o2) = a.station_offset(q).unwrap();
                assert!((s2 - st).abs() < 1e-6 && (o2 - off).abs() < 1e-6, "st {st} off {off} -> {s2} {o2}");
            }
        }
    }

    #[test]
    fn checks_flag_small_radius() {
        let mut a = sample();
        a.design_speed = 60.0;
        assert!(!a.check().is_empty());
        assert!((min_radius(60.0, 0.08) - 113.4).abs() < 0.5);
    }
}
