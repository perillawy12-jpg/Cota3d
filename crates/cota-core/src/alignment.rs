//! Alineamientos horizontales por PI con curvas circulares.
//! Convención de desplazamientos: positivo a la DERECHA del sentido de avance (como Civil 3D).
use crate::geom::{azimuth, bearing_text, deg_to_dms, point_seg_dist, signed_angle, station_text, P2};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pi {
    pub p: P2,
    /// Radio de la curva en este PI (ignorado en el primero y el último). 0 = sin curva.
    pub radius: f64,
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
}

impl Element {
    pub fn sta(&self) -> f64 {
        match self {
            Element::Line { sta, .. } | Element::Arc { sta, .. } => *sta,
        }
    }
    pub fn len(&self) -> f64 {
        match self {
            Element::Line { len, .. } | Element::Arc { len, .. } => *len,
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
            pis: pts.iter().map(|p| Pi { p: *p, radius }).collect(),
            design_speed: 40.0,
            e_max: 0.08,
            label_major: 100.0,
            label_minor: 20.0,
        }
    }

    /// Calcula la secuencia de elementos (rectas y arcos).
    pub fn elements(&self) -> Vec<Element> {
        let n = self.pis.len();
        let mut els = Vec::new();
        if n < 2 {
            return els;
        }
        let mut cur = self.pis[0].p;
        let mut sta = self.start_station;
        for i in 1..n {
            let pi = self.pis[i].p;
            if i == n - 1 {
                let len = cur.dist(pi);
                if len > 1e-9 {
                    els.push(Element::Line { start: cur, end: pi, sta, len });
                }
                break;
            }
            let prev = self.pis[i - 1].p;
            let next = self.pis[i + 1].p;
            let din = pi.sub(prev).norm();
            let dout = next.sub(pi).norm();
            let delta = signed_angle(azimuth(pi, next) - azimuth(prev, pi)); // + = giro derecha (azimut horario)
            let r = self.pis[i].radius;
            if r <= 0.0 || delta.abs() < 1e-9 {
                let len = cur.dist(pi);
                if len > 1e-9 {
                    els.push(Element::Line { start: cur, end: pi, sta, len });
                    sta += len;
                }
                cur = pi;
                continue;
            }
            let t = r * (delta.abs() / 2.0).tan();
            let pc = pi.sub(din.scale(t));
            let pt = pi.add(dout.scale(t));
            let len = cur.dist(pc);
            if len > 1e-9 && din.dot(pc.sub(cur)) > 0.0 {
                els.push(Element::Line { start: cur, end: pc, sta, len });
                sta += len;
            }
            // giro a la derecha (delta>0 en azimut) = horario en coordenadas cartesianas
            let rot = if delta > 0.0 { -1.0 } else { 1.0 };
            let normal = if rot > 0.0 { din.perp() } else { din.perp().scale(-1.0) };
            let center = pc.add(normal.scale(r));
            let lc = r * delta.abs();
            els.push(Element::Arc { start: pc, end: pt, center, radius: r, rot, sta, len: lc, pi_index: i });
            sta += lc;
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

    /// Abscisa y desplazamiento de un punto (el más cercano al eje).
    pub fn station_offset(&self, p: P2) -> Option<(f64, f64)> {
        let mut best: Option<(f64, f64, f64)> = None; // dist, sta, off
        for el in self.elements() {
            match el {
                Element::Line { start, end, sta, len } => {
                    let (d, t) = point_seg_dist(p, start, end);
                    let dir = end.sub(start).norm();
                    let side = dir.cross(p.sub(start));
                    let off = if side > 0.0 { -d } else { d };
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
                    let s = da * radius;
                    if s <= len + 1e-9 {
                        let rc = p.dist(center);
                        let d = (rc - radius).abs();
                        // izquierda del avance = hacia el centro si rot>0
                        let off = if rot > 0.0 { rc - radius } else { radius - rc };
                        if best.map(|b| d < b.0).unwrap_or(true) {
                            best = Some((d, sta + s, off));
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
                Element::Arc { len, .. } => {
                    let n = ((len / arc_step).ceil() as usize).max(2);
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
        for el in &els {
            if let Element::Arc { radius, rot, sta, len, pi_index, start, end, .. } = *el {
                let delta = len / radius;
                let t = radius * (delta / 2.0).tan();
                rows.push(CurveRow {
                    pi_index,
                    pi: self.pis[pi_index].p,
                    delta_deg: delta.to_degrees(),
                    direction: if rot > 0.0 { "Izquierda".into() } else { "Derecha".into() },
                    radius,
                    tangent: t,
                    length: len,
                    external: radius * (1.0 / (delta / 2.0).cos() - 1.0),
                    chord: start.dist(end),
                    mid_ordinate: radius * (1.0 - (delta / 2.0).cos()),
                    sta_pc: sta,
                    sta_pi: sta + t,
                    sta_pt: sta + len,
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
        let mut tangents = vec![0.0; n];
        for i in 1..n.saturating_sub(1) {
            let r = self.pis[i].radius;
            let (prev, pi, next) = (self.pis[i - 1].p, self.pis[i].p, self.pis[i + 1].p);
            let delta = signed_angle(azimuth(pi, next) - azimuth(prev, pi)).abs();
            if r > 0.0 {
                tangents[i] = r * (delta / 2.0).tan();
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
        for i in 0..n.saturating_sub(1) {
            let l = self.pis[i].p.dist(self.pis[i + 1].p);
            if tangents[i] + tangents[i + 1] > l + 1e-6 {
                w.push(format!(
                    "Tramo PI {}–PI {}: las curvas se traslapan (T1 + T2 = {:.2} m > {:.2} m de tangente)",
                    i,
                    i + 1,
                    tangents[i] + tangents[i + 1],
                    l
                ));
            }
        }
        w
    }

    /// Informe de abscisas cada `step` m.
    pub fn station_report(&self, step: f64) -> String {
        let mut s = String::from("Abscisa,Este,Norte,Rumbo\n");
        let mut st = (self.start_station / step).ceil() * step;
        let end = self.end_station();
        let mut list = vec![self.start_station];
        while st < end - 1e-6 {
            if st > self.start_station + 1e-6 {
                list.push(st);
            }
            st += step;
        }
        for r in self.curve_table() {
            list.extend([r.sta_pc, r.sta_pt]);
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
        let mut s = String::from("PI,Este PI,Norte PI,Delta,Sentido,Radio,Tangente,Longitud,Externa,Cuerda,Abs PC,Abs PI,Abs PT\n");
        for r in self.curve_table() {
            s += &format!(
                "{},{:.3},{:.3},{},{},{:.2},{:.3},{:.3},{:.3},{:.3},{},{},{}\n",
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
                station_text(r.sta_pt)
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
