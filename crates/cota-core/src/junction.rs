//! Intersecciones y glorietas: bordes con sus radios, cotas que empalman las dos rasantes y superficie.
use crate::alignment::Alignment;
use crate::cad::{Entity, Geometry};
use crate::geom::{P2, P3};
use crate::project::Project;
use crate::surface::{Surface, Tin};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    /// Cruce o empalme en T de dos ejes. El primero manda en las cotas.
    Cross { a: u64, b: u64, half_a: f64, half_b: f64, radius: f64 },
    /// Glorieta sobre los ejes que pasan o terminan en ella.
    Round { center: P2, legs: Vec<u64>, diameter: f64, ring: f64, apron: f64, half: f64, entry: f64, exit: f64, splitter: f64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Junction {
    pub id: u64,
    pub name: String,
    pub kind: Kind,
    /// Bombeo de la calzada (m/m).
    pub crown: f64,
    pub surface: u64,
    pub entities: Vec<u64>,
}

#[derive(Debug, Default)]
pub struct Built {
    pub outline: Vec<P3>,
    /// Arcos de esquina: centro, radio y sus puntos.
    pub returns: Vec<(P2, f64, Vec<P3>)>,
    pub islands: Vec<Vec<P3>>,
    pub centers: Vec<Vec<P3>>,
    pub breaks: Vec<Vec<P3>>,
    pub holes_z: Vec<P3>,
    pub warnings: Vec<String>,
    pub area: f64,
}

/// Cota de la rasante de un eje.
pub type Zf<'a> = dyn Fn(f64) -> Option<f64> + 'a;

struct Leg<'a> {
    al: &'a Alignment,
    z: &'a Zf<'a>,
    /// Sentido en que las abscisas se alejan del cruce, y abscisa del cruce.
    dir: f64,
    s0: f64,
    half: f64,
    primary: bool,
    ang: f64,
}

impl Leg<'_> {
    fn room(&self) -> f64 {
        if self.dir > 0.0 { self.al.end_station() - self.s0 } else { self.s0 - self.al.start_station }
    }
    /// Punto a `d` del cruce y a `left` a la izquierda, mirando hacia afuera. Más allá del extremo el eje
    /// sigue derecho: en una T el ramal suele empezar un poco antes o después del borde de la otra vía.
    fn at(&self, d: f64, left: f64) -> Option<P2> {
        let s = self.s0 + self.dir * d;
        let c = s.clamp(self.al.start_station, self.al.end_station());
        // en el alineamiento el desplazamiento positivo es a la derecha del avance
        let (p, az) = self.al.point_at(c, -left * self.dir)?;
        Some(p.add(P2::new(az.sin(), az.cos()).scale(s - c)))
    }
    fn coord(&self, p: P2) -> Option<(f64, f64)> {
        let inside = self.al.station_offset_tol(p, 1e-6).map(|(s, o)| ((s - self.s0) * self.dir, -o * self.dir));
        let ends = [(self.al.start_station, -1.0), (self.al.end_station(), 1.0)].into_iter().filter_map(|(s, sg)| {
            let (q, az) = self.al.point_at(s, 0.0)?;
            let t = P2::new(az.sin(), az.cos());
            let v = p.sub(q);
            (v.dot(t) * sg > 0.0).then(|| ((s + v.dot(t) - self.s0) * self.dir, t.cross(v) * self.dir))
        });
        ends.chain(inside).min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
    }
}

/// Cruce de dos ejes: abscisas y punto. En una T acepta que el segundo termine a menos de `tol` del primero.
pub fn crossing(a: &Alignment, b: &Alignment, tol: f64, near: Option<P2>) -> Option<(f64, f64, P2)> {
    let (la, lb) = (a.length(), b.length());
    let stepb = (lb / 400.0).clamp(0.5, 10.0);
    let f = |s: f64| b.point_at(s, 0.0).and_then(|(p, _)| a.station_offset(p).map(|(sa, o)| (sa, o, p)));
    let mut best: Option<(f64, f64, f64, P2)> = None;
    let mut put = |sa: f64, sb: f64, p: P2, cost: f64| {
        let c = near.map(|n| n.dist(p)).unwrap_or(cost);
        if best.map(|x| c < x.0).unwrap_or(true) {
            best = Some((c, sa, sb, p));
        }
    };
    let n = (lb / stepb).ceil() as usize;
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..=n {
        let s = (b.start_station + i as f64 * stepb).min(b.end_station());
        let cur = f(s).map(|v| (s, v.1));
        if let (Some((s0, o0)), Some((s1, o1))) = (prev, cur) {
            if o0 == 0.0 || o0 * o1 < 0.0 {
                let (mut lo, mut hi, flo) = (s0, s1, o0);
                for _ in 0..60 {
                    let m = (lo + hi) / 2.0;
                    match f(m) {
                        Some(v) if v.1 * flo > 0.0 => lo = m,
                        _ => hi = m,
                    }
                }
                if let Some((sa, o, p)) = f((lo + hi) / 2.0) {
                    if o.abs() < 1e-6 * (1.0 + la) {
                        put(sa, (lo + hi) / 2.0, p, 0.0);
                    }
                }
            }
        }
        prev = cur;
    }
    // empalme en T: un extremo de b cerca de a
    for s in [b.start_station, b.end_station()] {
        if let Some((sa, o, p)) = f(s) {
            if o.abs() <= tol {
                put(sa, s, a.point_at(sa, 0.0).map(|x| x.0).unwrap_or(p), 1.0 + o.abs());
            }
        }
    }
    best.map(|b| (b.1, b.2, b.3))
}

/// Resuelve f(p) = 0 para dos distancias con signo (Newton con derivadas numéricas).
fn solve(mut p: P2, f: &dyn Fn(P2) -> Option<(f64, f64)>) -> Option<P2> {
    for _ in 0..60 {
        let (u, v) = f(p)?;
        if u.abs().max(v.abs()) < 1e-10 {
            return Some(p);
        }
        let h = 1e-3;
        let (ux, vx) = f(p.add(P2::new(h, 0.0)))?;
        let (uy, vy) = f(p.add(P2::new(0.0, h)))?;
        let (a, b, c, d) = ((ux - u) / h, (uy - u) / h, (vx - v) / h, (vy - v) / h);
        let det = a * d - b * c;
        if det.abs() < 1e-9 {
            return None;
        }
        let s = P2::new((d * u - b * v) / det, (a * v - c * u) / det);
        let k = (50.0 / s.len()).min(1.0);
        p = p.sub(s.scale(k));
        if s.len() < 1e-9 {
            break;
        }
    }
    f(p).filter(|r| r.0.abs().max(r.1.abs()) < 1e-4).map(|_| p)
}

fn arc_between(c: P2, p: P2, q: P2) -> Vec<P2> {
    let (a, mut b) = (p.sub(c), q.sub(c));
    let (a0, a1, r) = (a.y.atan2(a.x), b.y.atan2(b.x), a.len());
    b = q;
    let mut d = (a1 - a0) % TAU;
    if d > PI {
        d -= TAU;
    } else if d < -PI {
        d += TAU;
    }
    // cuerdas que se apartan del arco menos de 2 mm
    let n = ((d.abs() / (2.0 * (1.0 - 0.002 / r.max(0.01)).max(0.0).acos()).max(0.01)).ceil() as usize).clamp(8, 200);
    let mut v: Vec<P2> = (0..=n).map(|i| {
        let t = a0 + d * i as f64 / n as f64;
        c.add(P2::new(t.cos(), t.sin()).scale(r))
    }).collect();
    v[0] = p;
    v[n] = b;
    v
}

fn legs_at<'a>(al: &'a Alignment, z: &'a Zf<'a>, s: f64, half: f64, primary: bool, min: f64) -> Vec<Leg<'a>> {
    let mut out = Vec::new();
    for dir in [1.0, -1.0] {
        let mut l = Leg { al, z, dir, s0: s, half, primary, ang: 0.0 };
        if l.room() > min {
            if let (Some(p), Some(q)) = (l.at(0.0, 0.0), l.at((min * 0.5).max(0.5), 0.0)) {
                l.ang = q.sub(p).y.atan2(q.sub(p).x);
                out.push(l);
            }
        }
    }
    out
}

fn sample(d0: f64, d1: f64) -> Vec<f64> {
    let n = (((d1 - d0).abs() / 2.0).ceil() as usize).max(1);
    (0..=n).map(|i| d0 + (d1 - d0) * i as f64 / n as f64).collect()
}

/// Intersección a nivel de dos ejes.
#[allow(clippy::too_many_arguments)]
pub fn cross(a: &Alignment, za: &Zf, b: &Alignment, zb: &Zf, half_a: f64, half_b: f64, radius: f64, crown: f64, near: Option<P2>) -> Result<Built, String> {
    if !(half_a > 0.0 && half_b > 0.0 && radius > 0.0 && radius < 500.0) {
        return Err("Los anchos y el radio deben ser mayores que cero".into());
    }
    let (sa, sb, p0) = crossing(a, b, half_a + 1.0, near).ok_or("Los dos ejes no se cruzan ni se tocan")?;
    let mut legs = legs_at(a, za, sa, half_a, true, half_b + 0.5);
    legs.extend(legs_at(b, zb, sb, half_b, false, half_a + 0.5));
    if legs.len() < 3 {
        return Err("En ese punto los ejes no forman una intersección (se necesitan al menos tres ramales)".into());
    }
    legs.sort_by(|x, y| x.ang.total_cmp(&y.ang));
    let n = legs.len();
    let mut out = Built::default();
    // esquina entre cada ramal y el siguiente en sentido contrario al reloj
    let mut corner: Vec<Option<(P2, f64, f64)>> = Vec::new();
    for i in 0..n {
        let (l, m) = (&legs[i], &legs[(i + 1) % n]);
        if std::ptr::eq(l.al, m.al) {
            corner.push(None);
            continue;
        }
        let turn = (m.ang - l.ang).rem_euclid(TAU);
        if !(15f64.to_radians()..165f64.to_radians()).contains(&turn) {
            return Err(format!("Dos ramales forman un ángulo de {:.0}°: muy cerrado para redondear la esquina", turn.to_degrees().min(360.0 - turn.to_degrees())));
        }
        let f = |p: P2| Some((l.coord(p)?.1 - (l.half + radius), m.coord(p)?.1 + (m.half + radius)));
        // aproximación con los ejes rectos
        let (u, v) = (P2::new(l.ang.cos(), l.ang.sin()), P2::new(m.ang.cos(), m.ang.sin()));
        let s = u.cross(v);
        let g = p0.add(u.scale((m.half + radius) / s)).add(v.scale((l.half + radius) / s));
        let c = solve(g, &f).ok_or("No se pudo ubicar el radio de una esquina: los ejes se curvan demasiado cerca del cruce")?;
        let (dl, dm) = (l.coord(c).unwrap().0, m.coord(c).unwrap().0);
        if dl > l.room() - 1e-6 || dm > m.room() - 1e-6 {
            return Err(format!("El radio de {radius:.1} m no cabe: un ramal termina a {:.1} m del cruce y necesita {:.1} m", l.room().min(m.room()), dl.max(dm)));
        }
        corner.push(Some((c, dl, dm)));
    }
    // fin de cada ramal: donde empieza el radio más lejano de sus dos esquinas
    let end: Vec<f64> = (0..n).map(|i| {
        let left = corner[i].map(|c| c.1).unwrap_or(0.0);
        let right = corner[(i + n - 1) % n].map(|c| c.2).unwrap_or(0.0);
        left.max(right)
    }).collect();
    let miss = std::cell::Cell::new(false);
    let zp = |l: &Leg, d: f64| (l.z)(l.s0 + l.dir * d).unwrap_or_else(|| {
        miss.set(true);
        0.0
    });
    let prim = |p: P2| {
        let l = legs.iter().find(|l| l.primary).unwrap();
        let (d, o) = l.coord(p).unwrap_or((0.0, 0.0));
        zp(l, d) - crown * o.abs()
    };
    // el ramal secundario arranca en el borde del principal y se va pegando a su propia rasante
    let edge: Vec<f64> = (0..n).map(|i| {
        let l = &legs[i];
        let (mut d, mut hi) = (0.0, end[i]);
        for _ in 0..50 {
            let m = (d + hi) / 2.0;
            let o = l.at(m, 0.0).and_then(|p| legs.iter().find(|x| x.primary).unwrap().coord(p)).map(|c| c.1.abs()).unwrap_or(0.0);
            if o < half_a { d = m } else { hi = m }
        }
        d
    }).collect();
    let zleg = |i: usize, d: f64, left: f64| {
        let l = &legs[i];
        let own = zp(l, d);
        if l.primary {
            return own - crown * left.abs();
        }
        let e = edge[i];
        let k = ((end[i] - d) / (end[i] - e).max(1e-6)).clamp(0.0, 1.0);
        let gap = prim(l.at(e, 0.0).unwrap_or(p0)) - zp(l, e);
        // en la boca no hay bombeo propio: allí manda el borde de la vía principal
        own + gap * k - crown * left.abs() * (1.0 - k)
    };
    let mut ring: Vec<P3> = Vec::new();
    for i in 0..n {
        let l = &legs[i];
        let j = (i + n - 1) % n;
        // borde derecho hacia afuera
        let start = corner[j].map(|c| c.2).unwrap_or(0.0);
        for d in sample(start, end[i]) {
            ring.push(l.at(d, -l.half).ok_or("Ramal muy corto")?.with_z(zleg(i, d, l.half)));
        }
        // borde izquierdo de vuelta
        let stop = corner[i].map(|c| c.1).unwrap_or(0.0);
        for d in sample(end[i], stop) {
            ring.push(l.at(d, l.half).ok_or("Ramal muy corto")?.with_z(zleg(i, d, l.half)));
        }
        if let Some((c, dl, dm)) = corner[i] {
            let m = &legs[(i + 1) % n];
            let (p, q) = (l.at(dl, l.half).unwrap(), m.at(dm, -m.half).unwrap());
            let (z0, z1) = (zleg(i, dl, l.half), zleg((i + 1) % n, dm, m.half));
            let v = arc_between(c, p, q);
            let k = v.len() - 1;
            let v: Vec<P3> = v.into_iter().enumerate().map(|(t, p)| p.with_z(z0 + (z1 - z0) * t as f64 / k as f64)).collect();
            ring.extend(&v[1..k]);
            out.returns.push((c, radius, v));
        }
    }
    ring.dedup_by(|x, y| x.xy().dist(y.xy()) < 1e-4);
    if ring[0].xy().dist(ring[ring.len() - 1].xy()) < 1e-4 {
        ring.pop();
    }
    for i in 0..n {
        let from = if legs[i].primary { 0.0 } else { edge[i] };
        out.centers.push(sample(from, end[i]).into_iter().filter_map(|d| legs[i].at(d, 0.0).map(|p| p.with_z(zleg(i, d, 0.0)))).collect());
        if !legs[i].primary {
            // borde del principal cruzando la boca del ramal: ahí quiebra la pendiente
            let gap = prim(legs[i].at(edge[i], 0.0).unwrap_or(p0)) - zp(&legs[i], edge[i]);
            if gap.abs() > 0.05 {
                out.warnings.push(format!("la rasante de «{}» queda {:.2} m {} del borde de «{}»; se empalmó en {:.1} m", legs[i].al.name, gap.abs(), if gap > 0.0 { "por debajo" } else { "por encima" }, a.name, end[i] - edge[i]));
            }
        }
    }
    let pl = legs.iter().find(|l| l.primary).unwrap();
    for side in [half_a, -half_a] {
        let hits: Vec<f64> = legs.iter().filter(|l| !l.primary).filter_map(|l| {
            let g = P2::new(l.ang.cos(), l.ang.sin());
            let u = pl.at(1.0, 0.0)?.sub(pl.at(0.0, 0.0)?);
            (u.cross(g) * side > 0.0).then_some(())
        }).map(|_| 0.0).collect();
        if !hits.is_empty() {
            let ext: Vec<f64> = legs.iter().zip(&end).filter(|(l, _)| l.primary).map(|(l, e)| l.dir * pl.dir * e).collect();
            let (lo, hi) = (ext.iter().copied().fold(0.0, f64::min), ext.iter().copied().fold(0.0, f64::max));
            // un poco adentro del borde para no repetir vértices del contorno
            out.breaks.push(sample(lo, hi).into_iter().filter_map(|d| pl.at(d, side * 0.999).map(|p| p.with_z(prim(p)))).collect());
        }
    }
    if miss.get() {
        out.warnings.push("a uno de los ejes le falta rasante en el cruce y se usó cota 0 allí".into());
    }
    out.area = area(&ring);
    out.outline = ring;
    Ok(out)
}

fn area(r: &[P3]) -> f64 {
    let o = r.first().map(|p| p.xy()).unwrap_or_default();
    (0..r.len()).map(|i| r[i].xy().sub(o).cross(r[(i + 1) % r.len()].xy().sub(o))).sum::<f64>() / 2.0
}

pub struct RoundSpec {
    pub center: P2,
    pub diameter: f64,
    pub ring: f64,
    pub apron: f64,
    pub half: f64,
    pub entry: f64,
    pub exit: f64,
    pub splitter: f64,
    pub crown: f64,
}

/// Glorieta. Si los radios pedidos no caben entre dos ramales se reducen lo necesario y se avisa.
pub fn round(axes: &[(&Alignment, &Zf)], s: &RoundSpec) -> Result<Built, String> {
    let mut k = 1.0;
    loop {
        let t = RoundSpec { entry: s.entry * k, exit: s.exit * k, ..*s };
        match round_exact(axes, &t) {
            Err(e) if e.contains("muy juntos") && s.entry.min(s.exit) * k * 0.95 >= 4.0 => k *= 0.95,
            Ok(mut b) => {
                if k < 1.0 {
                    b.warnings.push(format!("con ese diámetro no cabían los radios pedidos: quedaron en {:.1} m de entrada y {:.1} m de salida", t.entry, t.exit));
                }
                return Ok(b);
            }
            e => return e,
        }
    }
}

/// Glorieta: calzada anular, entradas y salidas con sus radios, isleta central e isletas separadoras.
fn round_exact(axes: &[(&Alignment, &Zf)], s: &RoundSpec) -> Result<Built, String> {
    let ri = s.diameter / 2.0;
    let r0 = ri - s.ring;
    if !(s.diameter > 0.0 && s.ring > 0.0 && s.half > 0.0 && s.entry > 0.0 && s.exit > 0.0 && s.apron >= 0.0 && s.splitter >= 0.0) {
        return Err("Las medidas de la glorieta deben ser mayores que cero".into());
    }
    if r0 - s.apron <= 0.5 {
        return Err(format!("Con {:.1} m de diámetro y {:.1} m de calzada no queda isleta central", s.diameter, s.ring + s.apron));
    }
    let c = s.center;
    let mut legs: Vec<Leg> = Vec::new();
    for (al, z) in axes {
        let Some((st, o)) = al.station_offset_tol(c, ri) else { return Err(format!("«{}» no llega al centro de la glorieta", al.name)) };
        if o.abs() > r0 {
            return Err(format!("«{}» pasa a {:.1} m del centro: debe entrar hacia la isleta central", al.name, o.abs()));
        }
        legs.extend(legs_at(al, *z, st, s.half, false, ri + 1.0));
    }
    if legs.len() < 2 {
        return Err("La glorieta necesita al menos dos ramales".into());
    }
    let mut out = Built::default();
    // corte de cada lado del ramal con el anillo: (centro del radio, punto en el anillo, distancia sobre el ramal)
    type Side = (P2, P2, f64);
    let mut sides: Vec<(Side, Side)> = Vec::new();
    for l in &mut legs {
        let q = l.at(ri, 0.0).ok_or("Ramal muy corto")?;
        l.ang = q.sub(c).y.atan2(q.sub(c).x);
        let u = q.sub(c).norm();
        let one = |left: f64, r: f64| -> Result<Side, String> {
            let f = |p: P2| Some((p.dist(c) - ri - r, l.coord(p)?.1 * left - (s.half + r)));
            let off = s.half + r;
            let g = c.add(u.scale(((ri + r).powi(2) - off * off).max(1.0).sqrt())).add(u.perp().scale(left * off));
            let k = solve(g, &f).ok_or_else(|| format!("No se pudo ubicar el radio de {r:.1} m en «{}»", l.al.name))?;
            let d = l.coord(k).unwrap().0;
            if d > l.room() {
                return Err(format!("«{}» es muy corto: termina a {:.1} m del centro y necesita {:.1} m", l.al.name, l.room(), d));
            }
            Ok((k, c.add(k.sub(c).norm().scale(ri)), d))
        };
        // circulación por la derecha: mirando hacia afuera, a la derecha sale y a la izquierda entra
        sides.push((one(-1.0, s.exit)?, one(1.0, s.entry)?));
    }
    let mut ord: Vec<usize> = (0..legs.len()).collect();
    ord.sort_by(|a, b| legs[*a].ang.total_cmp(&legs[*b].ang));
    let n = ord.len();
    let angle = |p: P2| p.sub(c).y.atan2(p.sub(c).x);
    // plano que mejor ajusta las cotas de los ramales en el borde del anillo
    let miss = std::cell::Cell::new(false);
    let zp = |l: &Leg, d: f64| (l.z)(l.s0 + l.dir * d).unwrap_or_else(|| {
        miss.set(true);
        0.0
    });
    let pts: Vec<P3> = legs.iter().filter_map(|l| l.at(ri, 0.0).map(|p| p.sub(c).with_z(zp(l, ri)))).collect();
    let plane = fit_plane(&pts);
    let zring = |p: P2| {
        let d = p.sub(c);
        plane[0] * d.x + plane[1] * d.y + plane[2] + s.crown * (ri - d.len())
    };
    let end: Vec<f64> = sides.iter().map(|(a, b)| a.2.max(b.2).max(if s.splitter > 0.0 { ri + s.splitter } else { 0.0 })).collect();
    for (l, e) in legs.iter().zip(&end) {
        if *e > l.room() {
            return Err(format!("La isleta separadora no cabe en «{}»: acórtela o alargue el eje", l.al.name));
        }
    }
    let zleg = |i: usize, d: f64, left: f64| {
        let l = &legs[i];
        let p = l.at(d, 0.0).unwrap_or(c);
        let k = ((end[i] - d) / (end[i] - ri).max(1e-6)).clamp(0.0, 1.0);
        zp(l, d) + (zring(l.at(ri, 0.0).unwrap_or(p)) - zp(l, ri)) * k - s.crown * left.abs() * (1.0 - k)
    };
    let mut ring: Vec<P3> = Vec::new();
    for t in 0..n {
        let i = ord[t];
        let l = &legs[i];
        let (ex, en) = &sides[i];
        let v = arc_between(ex.0, ex.1, l.at(ex.2, -s.half).unwrap());
        let (z0, z1, k) = (zring(ex.1), zleg(i, ex.2, s.half), v.len() - 1);
        let v: Vec<P3> = v.into_iter().enumerate().map(|(j, p)| p.with_z(z0 + (z1 - z0) * j as f64 / k as f64)).collect();
        ring.extend(&v);
        out.returns.push((ex.0, s.exit, v));
        ring.extend(sample(ex.2, end[i]).into_iter().filter_map(|d| l.at(d, -s.half).map(|p| p.with_z(zleg(i, d, s.half)))));
        ring.extend(sample(end[i], en.2).into_iter().filter_map(|d| l.at(d, s.half).map(|p| p.with_z(zleg(i, d, s.half)))));
        let v = arc_between(en.0, l.at(en.2, s.half).unwrap(), en.1);
        let (z0, z1, k) = (zleg(i, en.2, s.half), zring(en.1), v.len() - 1);
        let v: Vec<P3> = v.into_iter().enumerate().map(|(j, p)| p.with_z(z0 + (z1 - z0) * j as f64 / k as f64)).collect();
        ring.extend(&v);
        out.returns.push((en.0, s.entry, v));
        // arco del anillo hasta la salida del siguiente ramal
        let m = ord[(t + 1) % n];
        let (a0, a1) = (angle(en.1), angle(sides[m].0 .1));
        let d = (a1 - a0).rem_euclid(TAU);
        let gap = (legs[m].ang - l.ang).rem_euclid(TAU);
        let gap = if gap < 1e-9 { TAU } else { gap };
        if d > gap {
            return Err(format!("Los ramales de «{}» y «{}» quedan muy juntos: use un diámetro mayor o radios menores", l.al.name, legs[m].al.name));
        }
        let k = ((d * ri / 1.0).ceil() as usize).max(1);
        ring.extend((1..k).map(|j| {
            let t = a0 + d * j as f64 / k as f64;
            let p = c.add(P2::new(t.cos(), t.sin()).scale(ri));
            p.with_z(zring(p))
        }));
        // isleta separadora: del borde del anillo a la punta, con holgura para no estrechar el carril
        if s.splitter > 0.0 {
            let w = (s.half * 0.5).min(2.5);
            let near = ri + 1.0;
            let poly: Vec<P3> = [(near, -w), (near, w), (end[i], 0.0)].iter().filter_map(|(d, o)| l.at(*d, *o).map(|p| p.with_z(zleg(i, *d, *o) + 0.15))).collect();
            out.islands.push(poly);
        }
        out.centers.push(sample(ri, end[i]).into_iter().filter_map(|d| l.at(d, 0.0).map(|p| p.with_z(zleg(i, d, 0.0)))).collect());
    }
    ring.dedup_by(|x, y| x.xy().dist(y.xy()) < 1e-4);
    if ring[0].xy().dist(ring[ring.len() - 1].xy()) < 1e-4 {
        ring.pop();
    }
    let circ = |r: f64, dz: f64| -> Vec<P3> {
        let k = ((TAU * r / 1.0).ceil() as usize).clamp(24, 200);
        (0..k).map(|j| {
            let t = TAU * j as f64 / k as f64;
            let p = c.add(P2::new(t.cos(), t.sin()).scale(r));
            p.with_z(zring(p) + dz)
        }).collect()
    };
    out.breaks.push(circ(r0, 0.0));
    if s.apron > 0.0 {
        out.breaks.push(circ(r0 - s.apron, 0.0));
    }
    out.islands.push(circ(r0 - s.apron, 0.15));
    out.holes_z.push(c.with_z(zring(c)));
    if miss.get() {
        out.warnings.push("a uno de los ramales le falta rasante y se usó cota 0 allí".into());
    }
    for (l, p) in legs.iter().zip(&pts) {
        let e = plane[0] * p.x + plane[1] * p.y + plane[2] - p.z;
        if e.abs() > 0.05 {
            out.warnings.push(format!("la rasante de «{}» llega {:.2} m {} del anillo", l.al.name, e.abs(), if e > 0.0 { "por debajo" } else { "por encima" }));
        }
    }
    out.area = area(&ring) - PI * (r0 - s.apron).powi(2);
    out.outline = ring;
    Ok(out)
}

/// Plano z = a·x + b·y + c por mínimos cuadrados. Con puntos alineados solo inclina en esa dirección.
fn fit_plane(p: &[P3]) -> [f64; 3] {
    let n = p.len() as f64;
    let m = p.iter().fold(P3::new(0.0, 0.0, 0.0), |a, q| P3::new(a.x + q.x / n, a.y + q.y / n, a.z + q.z / n));
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for q in p {
        let d = q.sub(m);
        xx += d.x * d.x;
        xy += d.x * d.y;
        yy += d.y * d.y;
        xz += d.x * d.z;
        yz += d.y * d.z;
    }
    let det = xx * yy - xy * xy;
    let (a, b) = if det > 1e-6 * (xx + yy).powi(2) {
        ((xz * yy - yz * xy) / det, (yz * xx - xz * xy) / det)
    } else {
        let t = (xx + yy).max(1e-12);
        (xz / t, yz / t)
    };
    [a, b, m.z - a * m.x - b * m.y]
}

impl Project {
    /// Rasante de diseño de un eje; si no tiene, el perfil del terreno.
    fn grade_line(&self, aid: u64) -> impl Fn(f64) -> Option<f64> + '_ {
        let of = |design: bool| self.profiles.iter().find(move |p| p.alignment_id == aid && matches!(p.kind, crate::profile::ProfileKind::Layout { .. }) == design);
        let p = of(true).or(of(false));
        move |s| p.and_then(|p| p.elevation_at(s))
    }

    fn junction_shape(&self, k: &Kind, crown: f64, near: Option<P2>) -> Result<Built, String> {
        let al = |id: u64| self.alignment(id).ok_or_else(|| "Falta uno de los alineamientos".to_string());
        match k {
            Kind::Cross { a, b, half_a, half_b, radius } => {
                if a == b {
                    return Err("Elija dos alineamientos distintos".into());
                }
                cross(al(*a)?, &self.grade_line(*a), al(*b)?, &self.grade_line(*b), *half_a, *half_b, *radius, crown, near)
            }
            Kind::Round { center, legs, diameter, ring, apron, half, entry, exit, splitter } => {
                let zs: Vec<Box<dyn Fn(f64) -> Option<f64> + '_>> = legs.iter().map(|l| Box::new(self.grade_line(*l)) as Box<dyn Fn(f64) -> Option<f64> + '_>).collect();
                let mut axes: Vec<(&Alignment, &Zf)> = Vec::new();
                for (l, z) in legs.iter().zip(&zs) {
                    axes.push((al(*l)?, z.as_ref()));
                }
                round(&axes, &RoundSpec { center: *center, diameter: *diameter, ring: *ring, apron: *apron, half: *half, entry: *entry, exit: *exit, splitter: *splitter, crown })
            }
        }
    }

    pub fn create_junction(&mut self, name: &str, kind: Kind, crown: f64, near: Option<P2>) -> Result<(u64, String), String> {
        let b = self.junction_shape(&kind, crown, near)?;
        let round = matches!(kind, Kind::Round { .. });
        let base = if round { "Glorieta" } else { "Intersección" };
        let name = if name.trim().is_empty() { format!("{base} {}", self.junctions.iter().filter(|j| j.name.starts_with(base)).count() + 1) } else { name.trim().to_string() };
        let (id, sid) = (self.new_id(), self.new_id());
        let mut s = Surface::new(sid, &name);
        s.style.show_contours = false;
        s.style.show_border = false;
        self.surfaces.push(s);
        self.junctions.push(Junction { id, name: name.clone(), kind, crown, surface: sid, entities: vec![] });
        let msg = format!("{name}: {:.1} m² de calzada", b.area) + &b.warnings.iter().map(|w| format!(". Aviso: {w}")).collect::<String>();
        self.place_junction(id, b);
        Ok((id, msg))
    }

    fn place_junction(&mut self, id: u64, b: Built) {
        let Some(k) = self.junctions.iter().position(|j| j.id == id) else { return };
        let old: std::collections::HashSet<u64> = self.junctions[k].entities.iter().copied().collect();
        self.entities.retain(|e| !old.contains(&e.id));
        for (l, c) in [("C-INTE-BORDE", 2), ("C-INTE-ISLETA", 3), ("C-INTE-EJE", 1), ("C-INTE-TEXTO", 7)] {
            self.ensure_layer(l, c);
        }
        let th = self.settings.th();
        let mut ids = Vec::new();
        let mut add = |g: Geometry, l: &str, z: f64| {
            let id = self.new_id();
            ids.push(id);
            self.entities.push(Entity { z, ..Entity::new(id, l, None, g) });
        };
        add(Geometry::Polyline3d { pts: b.outline.clone(), closed: true }, "C-INTE-BORDE", 0.0);
        for i in &b.islands {
            add(Geometry::Polyline3d { pts: i.clone(), closed: true }, "C-INTE-ISLETA", 0.0);
        }
        for i in &b.centers {
            add(Geometry::Polyline3d { pts: i.clone(), closed: false }, "C-INTE-EJE", 0.0);
        }
        for (c, r, v) in &b.returns {
            let m = v[v.len() / 2];
            let d = c.sub(m.xy()).norm();
            add(Geometry::Text { p: m.xy().add(d.scale(th * 1.5)), h: th * 0.8, rot: 0.0, text: format!("R={r:.2}") }, "C-INTE-TEXTO", m.z);
        }
        self.junctions[k].entities = ids;
        let sid = self.junctions[k].surface;
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.id == sid) {
            let mut lines: Vec<Vec<P3>> = vec![b.outline.iter().copied().chain(b.outline.first().copied()).collect()];
            lines.extend(b.centers.iter().cloned());
            lines.extend(b.breaks.iter().map(|v| v.to_vec()));
            s.definition.breaklines = lines;
            s.definition.extra_points = b.holes_z.clone();
            s.definition.boundary = Some(b.outline.iter().map(|p| p.xy()).collect());
            s.tin = Tin::build(&s.definition.extra_points, &s.definition.breaklines, s.definition.boundary.as_deref(), 0.0).0;
        }
    }

    /// Recalcula las intersecciones que usan un eje (al cambiar su trazado o su rasante).
    pub fn refresh_junctions(&mut self, aid: Option<u64>) -> Vec<String> {
        let mut msgs = Vec::new();
        for j in self.junctions.clone() {
            let uses = match &j.kind {
                Kind::Cross { a, b, .. } => aid.map(|x| x == *a || x == *b),
                Kind::Round { legs, .. } => aid.map(|x| legs.contains(&x)),
            }.unwrap_or(true);
            if !uses {
                continue;
            }
            // cerca de donde estaba, por si los ejes se cruzan más de una vez
            let near = self.entities.iter().find(|e| j.entities.first() == Some(&e.id)).map(|e| e.bbox().center());
            match self.junction_shape(&j.kind, j.crown, near) {
                Ok(b) => {
                    msgs.extend(b.warnings.iter().map(|w| format!("{}: {w}", j.name)));
                    self.place_junction(j.id, b);
                }
                Err(e) => msgs.push(format!("{} quedó sin actualizar: {e}", j.name)),
            }
        }
        msgs
    }

    pub fn delete_junction(&mut self, id: u64) {
        if let Some(k) = self.junctions.iter().position(|j| j.id == id) {
            let j = self.junctions.remove(k);
            self.entities.retain(|e| !j.entities.contains(&e.id));
            self.surfaces.retain(|s| s.id != j.surface);
        }
    }
}
