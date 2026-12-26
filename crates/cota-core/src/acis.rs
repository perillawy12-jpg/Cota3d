//! Lector de sólidos ACIS (3DSOLID, BODY, REGION de AutoCAD) en sus dos presentaciones: texto SAT cifrado
//! (DXF 2000 a 2010) y binario SAB (2013 en adelante). Las caras planas salen exactas; de las curvas se
//! reconocen las regladas entre dos arcos (cilindros y conos: tanques, columnas, redondeos).

use crate::cad::Geometry;
use crate::geom::{P2, P3};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ptr(i64),
    Num(f64),
    Str(String),
    /// En binario «invertido» y «directo» son booleanos.
    Bool(bool),
}

#[derive(Debug, Clone, Default)]
struct Node {
    name: String,
    t: Vec<Tok>,
}

impl Node {
    fn ptrs(&self) -> impl Iterator<Item = i64> + '_ {
        self.t.iter().filter_map(|t| if let Tok::Ptr(i) = t { Some(*i) } else { None })
    }
    fn reversed(&self) -> bool {
        self.t.iter().rev().find_map(|t| match t {
            Tok::Bool(b) => Some(*b),
            Tok::Str(s) if s == "forward" => Some(false),
            Tok::Str(s) if s == "reversed" => Some(true),
            _ => None,
        }).unwrap_or(false)
    }
    /// El primer sentido anotado (en COEDGE va justo después de la arista).
    fn first_reversed(&self) -> bool {
        self.t.iter().find_map(|t| match t {
            Tok::Bool(b) => Some(*b),
            Tok::Str(s) if s == "forward" => Some(false),
            Tok::Str(s) if s == "reversed" => Some(true),
            _ => None,
        }).unwrap_or(false)
    }
    /// La serie más larga de números seguidos: ahí están las coordenadas, sin importar la versión.
    fn nums(&self) -> Vec<f64> {
        let (mut best, mut cur): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
        for t in &self.t {
            if let Tok::Num(v) = t {
                cur.push(*v);
            } else {
                if cur.len() > best.len() {
                    best = std::mem::take(&mut cur);
                }
                cur.clear();
            }
        }
        if cur.len() > best.len() { cur } else { best }
    }
}

/// Descifra una línea de SAT como la guarda AutoCAD en el DXF.
fn decode(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut skip = false;
    for c in line.bytes() {
        if std::mem::take(&mut skip) {
            continue;
        }
        match c {
            b' ' => out.push(' '),
            b'@' => out.push('_'),
            b'_' => out.push('@'),
            0x41..=0x5E => {
                out.push((0x41 + (0x5E - c)) as char);
                skip = c == 0x5E;
            }
            _ => out.push((c ^ 0x5F) as char),
        }
    }
    out
}

fn parse_sat(lines: &[String]) -> Vec<Node> {
    let plain = lines.iter().any(|l| l.contains("body") && l.contains('$'));
    let txt: String = lines.iter().map(|l| if plain { l.clone() } else { decode(l) }).collect::<Vec<_>>().join("\n");
    // tres renglones de encabezado y luego registros que terminan en «#»
    let mut off = 0;
    for _ in 0..3 {
        off += txt[off..].find('\n').map(|i| i + 1).unwrap_or(0);
    }
    let mut out = Vec::new();
    for rec in txt[off..].split('#') {
        let mut it = rec.split_whitespace();
        let Some(mut name) = it.next() else { continue };
        // algunos archivos numeran los registros: «-12 face …»
        if name.starts_with('-') && name[1..].parse::<i64>().is_ok() {
            name = it.next().unwrap_or("");
        }
        if name.starts_with("End-of") {
            break;
        }
        let t = it.map(|w| {
            if let Some(p) = w.strip_prefix('$').and_then(|p| p.parse().ok()) {
                Tok::Ptr(p)
            } else if let Some(v) = w.parse::<f64>().ok().filter(|v| v.is_finite()) {
                Tok::Num(v)
            } else {
                Tok::Str(w.to_string())
            }
        }).collect();
        out.push(Node { name: name.to_string(), t });
    }
    out
}

fn parse_sab(d: &[u8]) -> Option<Vec<Node>> {
    let mut i = [&b"ACIS BinaryFile"[..], b"ASM BinaryFile4", b"ASM BinaryFile8"].iter().find(|s| d.starts_with(s))?.len();
    let wide = d.starts_with(b"ASM BinaryFile8");
    i += if wide { 32 } else { 16 };
    let int = |i: usize| -> Option<i64> { if wide { Some(i64::from_le_bytes(d.get(i..i + 8)?.try_into().ok()?)) } else { Some(i32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as i64) } };
    let dbl = |i: usize| -> Option<f64> { Some(f64::from_le_bytes(d.get(i..i + 8)?.try_into().ok()?)) };
    let isz = if wide { 8 } else { 4 };
    let (mut out, mut cur, mut name, mut named): (Vec<Node>, Node, Vec<String>, bool) = (vec![], Node::default(), vec![], false);
    let mut header = 6; // tres cadenas y tres números antes del primer registro
    while i < d.len() {
        let tag = d[i];
        i += 1;
        let tok = match tag {
            4 => { i += isz; Some(Tok::Num(int(i - isz)? as f64)) }
            6 | 0x17 => { i += 8; Some(Tok::Num(dbl(i - 8)?)) }
            7 | 0x0D | 0x0E => {
                let n = *d.get(i)? as usize;
                let s = String::from_utf8_lossy(d.get(i + 1..i + 1 + n)?).into_owned();
                i += 1 + n;
                if tag == 7 {
                    Some(Tok::Str(s))
                } else {
                    name.push(s);
                    if tag == 0x0D {
                        let full = std::mem::take(&mut name).join("-");
                        if !named {
                            cur.name = full;
                            named = true;
                        } else {
                            cur.t.push(Tok::Str(full));
                        }
                    }
                    None
                }
            }
            8 => { let n = u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?) as usize; i += 2 + n; Some(Tok::Str(String::new())) }
            9 | 0x12 => { let n = u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize; i = i.checked_add(4 + n)?;
                // la matriz de TRANSFORM viene escrita como texto dentro del binario
                let t = String::from_utf8_lossy(d.get(i - n..i)?).into_owned();
                cur.t.extend(t.split_whitespace().map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite()).map(Tok::Num).unwrap_or(Tok::Str(w.to_string()))));
                None
            }
            0x0A => Some(Tok::Bool(true)),
            0x0B => Some(Tok::Bool(false)),
            0x0C => { i += isz; Some(Tok::Ptr(int(i - isz)?)) }
            0x0F | 0x10 => Some(Tok::Str(String::new())),
            0x11 => {
                if cur.name.starts_with("End-of") {
                    return Some(out);
                }
                out.push(std::mem::take(&mut cur));
                named = false;
                continue;
            }
            0x13 | 0x14 => {
                for k in 0..3 {
                    cur.t.push(Tok::Num(dbl(i + 8 * k)?));
                }
                i += 24;
                None
            }
            0x15 => { i += isz; Some(Tok::Str(String::new())) }
            _ => break,
        };
        if let Some(t) = tok {
            if header > 0 && !named {
                header -= 1;
            } else {
                cur.t.push(t);
            }
        }
    }
    Some(out)
}

const SEG: usize = 24;

struct Body {
    n: Vec<Node>,
}

impl Body {
    fn follow(&self, i: usize, kind: &str, nth: usize) -> Option<usize> {
        self.n[i].ptrs().filter_map(|p| usize::try_from(p).ok()).filter(|p| self.n.get(*p).map(|n| n.name == kind || n.name.strip_suffix(kind).is_some_and(|r| r.ends_with('-'))).unwrap_or(false)).nth(nth)
    }
    fn vertex(&self, i: usize) -> Option<P3> {
        let v = self.n[self.follow(i, "point", 0)?].nums();
        let k = v.len().checked_sub(3)?;
        Some(P3::new(v[k], v[k + 1], v[k + 2]))
    }
    /// Puntos de una arista en el sentido de la arista, y si es curva.
    fn edge(&self, e: usize) -> Option<(Vec<P3>, bool)> {
        let a = self.vertex(self.follow(e, "vertex", 0)?)?;
        let b = self.vertex(self.follow(e, "vertex", 1).or(self.follow(e, "vertex", 0))?)?;
        let Some(c) = self.follow(e, "curve", 0) else { return Some((vec![a, b], false)) };
        let cn = &self.n[c];
        if !cn.name.starts_with("ellipse") {
            return Some((vec![a, b], !cn.name.starts_with("straight")));
        }
        let v = cn.nums();
        if v.len() < 10 {
            return Some((vec![a, b], true));
        }
        let (o, mut n, m) = (P3::new(v[0], v[1], v[2]), P3::new(v[3], v[4], v[5]), P3::new(v[6], v[7], v[8]));
        if self.n[e].reversed() {
            n = P3::new(-n.x, -n.y, -n.z);
        }
        let q = n.cross(m); // eje menor, del tamaño del mayor
        let r2 = m.dot(m).max(1e-300);
        let ratio = if v[9].abs() > 1e-12 { v[9] } else { 1.0 };
        let ang = |p: P3| {
            let d = p.sub(o);
            (d.dot(q) / (r2 * ratio)).atan2(d.dot(m) / r2)
        };
        let (a0, mut a1) = (ang(a), ang(b));
        let closed = a.dist(b) < 1e-9 * (1.0 + r2.sqrt());
        if closed {
            a1 = a0 + std::f64::consts::TAU;
        }
        while a1 <= a0 + 1e-9 {
            a1 += std::f64::consts::TAU;
        }
        let k = (((a1 - a0) / std::f64::consts::TAU * SEG as f64).ceil() as usize).max(2);
        Some(((0..=k).map(|j| {
            let t = a0 + (a1 - a0) * j as f64 / k as f64;
            let (s, c) = t.sin_cos();
            P3::new(o.x + m.x * c + q.x * ratio * s, o.y + m.y * c + q.y * ratio * s, o.z + m.z * c + q.z * ratio * s)
        }).collect(), true))
    }
    /// Contorno: puntos de cada arista en el orden de recorrido, y las aristas curvas aparte.
    fn ring(&self, l: usize) -> Option<(Vec<P3>, Vec<(usize, Vec<P3>)>)> {
        let first = self.follow(l, "coedge", 0)?;
        let (mut c, mut pts, mut curves) = (first, Vec::<P3>::new(), Vec::new());
        for _ in 0..100_000 {
            let e = self.follow(c, "edge", 0)?;
            let (mut v, curved) = self.edge(e)?;
            if self.n[c].first_reversed() {
                v.reverse();
            }
            if curved {
                curves.push((e, v.clone()));
            }
            v.pop();
            pts.extend(v);
            c = self.follow(c, "coedge", 0)?;
            if c == first {
                return Some((pts, curves));
            }
        }
        None
    }
    fn transform(&self) -> impl Fn(P3) -> P3 {
        let t = self.n.iter().position(|n| n.name == "body").and_then(|b| self.follow(b, "transform", 0)).map(|t| self.n[t].nums()).filter(|v| v.len() >= 13).map(|v| v[v.len() - 13..].to_vec());
        move |p: P3| match &t {
            // vector fila × matriz; el último número es la escala (delante puede venir el número de registro)
            Some(v) => {
                let s = if v[12] > 0.0 { v[12] } else { 1.0 };
                let g = |k: usize| (p.x * v[k] + p.y * v[3 + k] + p.z * v[6 + k]) * s + v[9 + k];
                P3::new(g(0), g(1), g(2))
            }
            None => p,
        }
    }
}

/// Malla de un sólido y cuántas caras curvas no se pudieron representar.
pub fn to_mesh(sat: &[String], sab: Option<&[u8]>) -> Option<(Geometry, usize)> {
    let nodes = match sab {
        Some(d) => parse_sab(d)?,
        None => parse_sat(sat),
    };
    let b = Body { n: nodes };
    let tf = b.transform();
    let (mut v, mut faces, mut lost): (Vec<P3>, Vec<Vec<u32>>, usize) = (vec![], vec![], 0);
    let mut idx: HashMap<[i64; 3], u32> = HashMap::new();
    let mut add = |p: P3| {
        let p = tf(p);
        *idx.entry([(p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64, (p.z * 1e6).round() as i64]).or_insert_with(|| {
            v.push(p);
            v.len() as u32 - 1
        })
    };
    for f in 0..b.n.len() {
        if b.n[f].name != "face" {
            continue;
        }
        let mut rings = Vec::new();
        let mut curves: Vec<(usize, Vec<P3>)> = Vec::new();
        let mut l = b.follow(f, "loop", 0);
        while let Some(i) = l {
            if let Some((r, c)) = b.ring(i) {
                rings.push(r);
                curves.extend(c);
            }
            l = b.follow(i, "loop", 0).filter(|_| rings.len() < 10_000);
        }
        let plane = b.follow(f, "surface", 0).map(|s| b.n[s].name.starts_with("plane")).unwrap_or(curves.is_empty());
        if plane {
            rings.retain(|r| r.len() >= 3);
            match rings.len() {
                0 => lost += 1,
                1 => faces.push(rings[0].iter().map(|p| add(*p)).collect()),
                // con huecos: triángulos calculados sobre el plano de la cara
                _ => tri_rings(&rings).into_iter().for_each(|t| faces.push(t.iter().map(|p| add(*p)).collect())),
            }
        } else {
            curves.sort_by_key(|c| c.0);
            curves.dedup_by_key(|c| c.0);
            if curves.len() != 2 {
                lost += 1;
                continue;
            }
            let (a, mut c) = (curves[0].1.clone(), curves[1].1.clone());
            let closed = a[0].dist(a[a.len() - 1]) < 1e-9 && c[0].dist(c[c.len() - 1]) < 1e-9;
            if closed {
                c.pop();
                let k = (0..c.len()).min_by(|i, j| a[0].dist(c[*i]).total_cmp(&a[0].dist(c[*j]))).unwrap_or(0);
                c.rotate_left(k);
                c.push(c[0]);
            }
            let q = a.len() / 4;
            let far = |c: &[P3]| if closed { a[q].dist(c[c.len() / 4]) } else { a[0].dist(c[0]) + a[a.len() - 1].dist(c[c.len() - 1]) };
            let mut rev = c.clone();
            rev.reverse();
            if far(&rev) < far(&c) {
                c = rev;
            }
            let m = a.len().max(c.len()) - 1;
            let at = |v: &[P3], k: usize| v[(k * (v.len() - 1) + m / 2) / m];
            for k in 0..m {
                let mut q: Vec<u32> = [at(&a, k), at(&a, k + 1), at(&c, k + 1), at(&c, k)].iter().map(|p| add(*p)).collect();
                q.dedup();
                if q.len() >= 3 {
                    faces.push(q);
                }
            }
        }
    }
    (!faces.is_empty()).then_some((Geometry::Mesh { v, faces }, lost))
}

/// Normal de un polígono 3D (Newell); su longitud es el doble del área.
pub fn newell(p: &[P3]) -> P3 {
    let Some(o) = p.first() else { return P3::new(0.0, 0.0, 0.0) };
    let mut n = P3::new(0.0, 0.0, 0.0);
    for i in 0..p.len() {
        let (a, b) = (p[i].sub(*o), p[(i + 1) % p.len()].sub(*o));
        let c = a.cross(b);
        n = P3::new(n.x + c.x, n.y + c.y, n.z + c.z);
    }
    n
}

/// Triángulos de un polígono 3D casi plano, con huecos.
pub fn tri_rings(rings: &[Vec<P3>]) -> Vec<[P3; 3]> {
    let Some(r0) = rings.iter().max_by(|a, b| newell(a).len().total_cmp(&newell(b).len())) else { return vec![] };
    if rings.len() == 1 && r0.len() == 3 {
        return vec![[r0[0], r0[1], r0[2]]];
    }
    let n = newell(r0);
    if rings.len() == 1 && r0.len() == 4 {
        // caso más común: un cuadrilátero convexo se parte por una diagonal
        let t = |a: usize, b: usize, c: usize| r0[b].sub(r0[a]).cross(r0[c].sub(r0[a])).dot(n);
        if t(0, 1, 2) >= 0.0 && t(0, 2, 3) >= 0.0 && t(1, 2, 3) >= 0.0 && t(3, 0, 1) >= 0.0 {
            return vec![[r0[0], r0[1], r0[2]], [r0[0], r0[2], r0[3]]];
        }
    }
    let l = n.len();
    if l < 1e-14 {
        return vec![];
    }
    let n = P3::new(n.x / l, n.y / l, n.z / l);
    let o = r0[0];
    let t = if n.z.abs() > 0.9 { P3::new(1.0, 0.0, 0.0) } else { P3::new(0.0, 0.0, 1.0) };
    let u = t.cross(n);
    let k = u.len();
    let u = P3::new(u.x / k, u.y / k, u.z / k);
    let w = n.cross(u);
    let mut back: HashMap<[u64; 2], P3> = HashMap::new();
    let flat: Vec<Vec<P2>> = rings.iter().map(|r| r.iter().map(|p| {
        let d = p.sub(o);
        let q = P2::new(d.dot(u), d.dot(w));
        back.insert([q.x.to_bits(), q.y.to_bits()], *p);
        q
    }).collect()).collect();
    crate::cad::fill_triangles(&flat).into_iter().map(|t| t.map(|q| back.get(&[q.x.to_bits(), q.y.to_bits()]).copied().unwrap_or_else(|| P3::new(o.x + u.x * q.x + w.x * q.y, o.y + u.y * q.x + w.y * q.y, o.z + u.z * q.x + w.z * q.y)))).collect()
}
