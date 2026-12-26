//! Lectura y escritura DXF (ASCII). Escritura en formato R12 (AC1009), que abre cualquier versión
//! de AutoCAD/Civil 3D; lectura de R12 a 2018+ (LINE, LWPOLYLINE, POLYLINE, CIRCLE, ARC, POINT, TEXT, MTEXT, 3DFACE).
use crate::cad::{Aff, Aff as Xf, AttDef, Attrib, BlockDef, Insert};
use std::sync::Arc;
use crate::cad::{Entity, Geometry, Layer, PaperViewport, Prim, PrimKind};
use crate::geom::{P2, P3};
use std::collections::HashMap;
use std::fmt::Write as _;

const CP1252_HI: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
    'ž', 'Ÿ',
];

fn cp1252_byte(c: char) -> Option<u8> {
    let u = c as u32;
    if u < 0x80 || (0xA0..=0xFF).contains(&u) {
        return Some(u as u8);
    }
    CP1252_HI.iter().position(|x| *x == c).map(|i| 0x80 + i as u8)
}

/// Convierte texto a bytes Windows-1252 (los caracteres del español son compatibles).
pub fn to_cp1252(s: &str) -> Vec<u8> {
    s.chars().map(|c| cp1252_byte(c).unwrap_or(b'?')).collect()
}

/// UTF-8 si es válido; si no, Windows-1252 (DXF anteriores a 2007, colectoras y Excel).
pub fn from_bytes(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| if (0x80..0xA0).contains(&c) { CP1252_HI[c as usize - 0x80] } else { c as char }).collect(),
    }
}

/// Texto listo para un DXF: sin saltos de línea (romperían el par código/valor) y con \U+XXXX para lo
/// que no existe en Windows-1252 (≥, ², Δ…).
fn dxf_text(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\n' | '\r' | '\t' => o.push(' '),
            c if (c as u32) < 32 => {}
            c if cp1252_byte(c).is_some() => o.push(c),
            c if (c as u32) < 0x10000 => {
                let _ = write!(o, "\\U+{:04X}", c as u32);
            }
            _ => o.push('?'),
        }
    }
    o
}

/// Nombre de capa válido para AutoCAD.
fn dxf_name(s: &str) -> String {
    let t: String = dxf_text(s).chars().map(|c| if "<>/\\\":;?*|=`,".contains(c) { '_' } else { c }).collect();
    let t = t.trim();
    if t.is_empty() { "0".into() } else { t.into() }
}

/// Códigos especiales de texto de AutoCAD: %%c %%d %%p %%nnn, subrayados y \U+XXXX.
fn decode_special(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut o = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '%' && i + 2 < c.len() && c[i + 1] == '%' {
            match c[i + 2].to_ascii_lowercase() {
                'c' => o.push('Ø'),
                'd' => o.push('°'),
                'p' => o.push('±'),
                'u' | 'o' | 'k' => {}
                '%' => o.push('%'),
                x if x.is_ascii_digit() && i + 4 < c.len() && c[i + 3].is_ascii_digit() && c[i + 4].is_ascii_digit() => {
                    let n: u32 = c[i + 2..i + 5].iter().collect::<String>().parse().unwrap_or(63);
                    o.push_str(&from_bytes(&[n.min(255) as u8]));
                    i += 5;
                    continue;
                }
                x => {
                    o.push_str("%%");
                    o.push(x);
                }
            }
            i += 3;
            continue;
        }
        if c[i] == '\\' && i + 6 < c.len() && c[i + 1].eq_ignore_ascii_case(&'u') && c[i + 2] == '+' {
            let hex: String = c[i + 3..i + 7].iter().collect();
            if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                o.push(ch);
                i += 7;
                continue;
            }
        }
        if c[i] == '^' && i + 1 < c.len() && matches!(c[i + 1], 'I' | 'J' | 'M') {
            o.push(if c[i + 1] == 'J' { '\n' } else { ' ' });
            i += 2;
            continue;
        }
        o.push(c[i]);
        i += 1;
    }
    o
}

/// Ancho aproximado de un texto en unidades de su altura (el mismo criterio que usa la vista).
fn text_w(s: &str, h: f64) -> f64 {
    s.chars().count() as f64 * h * 0.62
}

struct W {
    s: String,
}
impl W {
    fn g(&mut self, code: i32, v: impl std::fmt::Display) {
        let _ = write!(self.s, "{:>3}\r\n{}\r\n", code, v);
    }
    fn f(&mut self, code: i32, v: f64) {
        let _ = write!(self.s, "{:>3}\r\n{:.6}\r\n", code, v);
    }
}

fn nearest_aci(c: [u8; 3]) -> u8 {
    let mut best = (7u8, i64::MAX);
    for i in 1..=255u8 {
        let a = crate::cad::aci_rgb(i);
        let d = (a[0] as i64 - c[0] as i64).pow(2) + (a[1] as i64 - c[1] as i64).pow(2) + (a[2] as i64 - c[2] as i64).pow(2);
        if d < best.1 {
            best = (i, d);
        }
    }
    best.0
}

/// Escribe un DXF R12 con las entidades CAD y las primitivas de los objetos civiles.
pub fn write_dxf(layers: &[Layer], entities: &[Entity], civil: &[Prim], faces: &[(String, [P3; 3])]) -> Vec<u8> {
    let mut w = W { s: String::new() };
    w.g(0, "SECTION");
    w.g(2, "HEADER");
    w.g(9, "$ACADVER");
    w.g(1, "AC1009");
    w.g(9, "$DWGCODEPAGE");
    w.g(3, "ANSI_1252");
    w.g(9, "$INSUNITS");
    w.g(70, 6);
    w.g(0, "ENDSEC");
    // tablas
    let mut all_layers: Vec<Layer> = layers.to_vec();
    let mut known: std::collections::HashSet<String> = all_layers.iter().map(|l| l.name.clone()).collect();
    let mut ensure = |name: &str| {
        if !known.contains(name) {
            known.insert(name.to_string());
            all_layers.push(Layer::new(name, 7));
        }
    };
    // bloques que se usan, con los anidados primero (cada BLOCK solo puede nombrar a los anteriores)
    let mut defs: Vec<Arc<BlockDef>> = Vec::new();
    fn gather(e: &Entity, defs: &mut Vec<Arc<BlockDef>>, depth: usize) {
        if let Geometry::Insert(i) = &e.geom {
            if let Some(d) = i.def.as_ref().filter(|d| depth < 32 && !defs.iter().any(|x| x.name.eq_ignore_ascii_case(&d.name))) {
                d.entities.iter().for_each(|e| gather(e, defs, depth + 1));
                defs.push(d.clone());
            }
        }
    }
    entities.iter().for_each(|e| gather(e, &mut defs, 0));
    for e in entities.iter().chain(defs.iter().flat_map(|d| &d.entities)) {
        ensure(&e.layer);
    }
    for p in civil {
        ensure(&p.layer);
    }
    for f in faces {
        ensure(&f.0);
    }
    w.g(0, "SECTION");
    w.g(2, "TABLES");
    w.g(0, "TABLE");
    w.g(2, "LTYPE");
    w.g(70, 1);
    w.g(0, "LTYPE");
    w.g(2, "CONTINUOUS");
    w.g(70, 0);
    w.g(3, "Solid line");
    w.g(72, 65);
    w.g(73, 0);
    w.f(40, 0.0);
    w.g(0, "ENDTAB");
    w.g(0, "TABLE");
    w.g(2, "LAYER");
    w.g(70, all_layers.len());
    for l in &all_layers {
        w.g(0, "LAYER");
        w.g(2, dxf_name(&l.name));
        w.g(70, (l.frozen as i32) | ((l.locked as i32) << 2));
        let c = l.color.max(1) as i32;
        w.g(62, if l.on { c } else { -c });
        w.g(6, "CONTINUOUS");
    }
    w.g(0, "ENDTAB");
    w.g(0, "TABLE");
    w.g(2, "STYLE");
    w.g(70, 1);
    w.g(0, "STYLE");
    w.g(2, "STANDARD");
    w.g(70, 0);
    w.f(40, 0.0);
    w.f(41, 1.0);
    w.f(50, 0.0);
    w.g(71, 0);
    w.f(42, 2.5);
    w.g(3, "txt");
    w.g(4, "");
    w.g(0, "ENDTAB");
    w.g(0, "ENDSEC");
    if !defs.is_empty() {
        w.g(0, "SECTION");
        w.g(2, "BLOCKS");
        for d in &defs {
            let n = block_name(&d.name);
            w.g(0, "BLOCK");
            w.g(8, "0");
            w.g(2, &n);
            w.g(70, if d.attdefs.is_empty() { 0 } else { 2 });
            w.f(10, d.base.x);
            w.f(20, d.base.y);
            w.f(30, 0.0);
            w.g(3, &n);
            d.entities.iter().for_each(|e| write_entity(&mut w, e));
            for a in &d.attdefs {
                w.g(0, "ATTDEF");
                w.g(8, "0");
                w.f(10, a.p.x);
                w.f(20, a.p.y);
                w.f(30, 0.0);
                w.f(40, a.h);
                w.g(1, dxf_text(&a.default));
                w.f(50, a.rot.to_degrees());
                w.g(3, dxf_text(&a.prompt));
                w.g(2, attr_tag(&a.tag));
                w.g(70, 0);
            }
            w.g(0, "ENDBLK");
            w.g(8, "0");
        }
        w.g(0, "ENDSEC");
    }
    w.g(0, "SECTION");
    w.g(2, "ENTITIES");
    entities.iter().for_each(|e| write_entity(&mut w, e));
    let mut aci: HashMap<[u8; 3], u8> = HashMap::new();
    for p in civil {
        let c = *aci.entry(p.color).or_insert_with(|| nearest_aci(p.color));
        write_prim(&mut w, p, Some(c));
    }
    for (layer, t) in faces {
        w.g(0, "3DFACE");
        w.g(8, dxf_name(layer));
        for (i, p) in [t[0], t[1], t[2], t[2]].iter().enumerate() {
            w.f(10 + i as i32, p.x);
            w.f(20 + i as i32, p.y);
            w.f(30 + i as i32, p.z);
        }
    }
    w.g(0, "ENDSEC");
    w.g(0, "EOF");
    to_cp1252(&w.s)
}

/// Nombre de bloque: como el de una capa, sin el asterisco de los anónimos (no se pueden crear a mano).
fn block_name(s: &str) -> String {
    let n = dxf_name(s);
    if n == "0" { "BLOQUE".into() } else { n }
}

/// Etiqueta de atributo: sin espacios y en mayúsculas.
fn attr_tag(s: &str) -> String {
    let t: String = dxf_text(s.trim()).chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect::<String>().to_uppercase();
    if t.is_empty() { "ATRIBUTO".into() } else { t }
}

/// Malla como POLYLINE poliface (hasta 32 767 vértices) o como caras sueltas si no cabe.
fn write_mesh(w: &mut W, l: &str, col: Option<u8>, v: &[P3], faces: &[Vec<u32>]) {
    // caras de más de cuatro lados: triángulos, con las aristas interiores marcadas como invisibles (negativas)
    let mut idx: Vec<[i64; 4]> = Vec::new();
    let mut extra: Vec<[P3; 3]> = Vec::new();
    for f in faces {
        if f.iter().any(|i| *i as usize >= v.len()) || f.len() < 3 {
            continue;
        }
        if f.len() <= 4 {
            let g = |i: usize| f.get(i).map(|x| *x as i64 + 1).unwrap_or(0);
            idx.push([g(0), g(1), g(2), g(3)]);
            continue;
        }
        let ring: Vec<P3> = f.iter().map(|i| v[*i as usize]).collect();
        for t in crate::acis::tri_rings(std::slice::from_ref(&ring)) {
            let k: Option<Vec<usize>> = t.iter().map(|p| ring.iter().position(|q| q == p)).collect();
            match k {
                Some(k) => {
                    let e = |a: usize, b: usize| {
                        let (i, j) = (k[a], k[b]);
                        let edge = (i + 1) % f.len() == j || (j + 1) % f.len() == i;
                        (f[i] as i64 + 1) * if edge { 1 } else { -1 }
                    };
                    idx.push([e(0, 1), e(1, 2), e(2, 0), 0]);
                }
                None => extra.push(t),
            }
        }
    }
    let face = |w: &mut W, q: [P3; 4]| {
        w.g(0, "3DFACE");
        w.g(8, l);
        if let Some(c) = col {
            w.g(62, c);
        }
        for (i, p) in q.iter().enumerate() {
            w.f(10 + i as i32, p.x);
            w.f(20 + i as i32, p.y);
            w.f(30 + i as i32, p.z);
        }
    };
    if v.len() > 32_000 || idx.len() > 32_000 {
        for q in &idx {
            let g = |i: usize| v[(if q[i] == 0 { q[2] } else { q[i] }).unsigned_abs() as usize - 1];
            face(w, [g(0), g(1), g(2), g(3)]);
        }
    } else if !idx.is_empty() {
        w.g(0, "POLYLINE");
        w.g(8, l);
        if let Some(c) = col {
            w.g(62, c);
        }
        w.g(66, 1);
        w.f(10, 0.0);
        w.f(20, 0.0);
        w.f(30, 0.0);
        w.g(70, 64);
        w.g(71, v.len());
        w.g(72, idx.len());
        for p in v {
            w.g(0, "VERTEX");
            w.g(8, l);
            w.f(10, p.x);
            w.f(20, p.y);
            w.f(30, p.z);
            w.g(70, 192);
        }
        for q in &idx {
            w.g(0, "VERTEX");
            w.g(8, l);
            w.f(10, 0.0);
            w.f(20, 0.0);
            w.f(30, 0.0);
            w.g(70, 128);
            for (i, k) in q.iter().enumerate().filter(|k| *k.1 != 0) {
                w.g(71 + i as i32, *k);
            }
        }
        w.g(0, "SEQEND");
        w.g(8, l);
    }
    for t in extra {
        face(w, [t[0], t[1], t[2], t[2]]);
    }
}

fn write_entity(w: &mut W, e: &Entity) {
    let color = |w: &mut W, c: Option<u8>| {
        if let Some(c) = c {
            w.g(62, c);
        }
        if e.thick != 0.0 {
            w.f(39, e.thick);
        }
    };
    let polyline = |w: &mut W, layer: &str, col: Option<u8>, pts: &[P3], closed: bool, is3d: bool| {
        w.g(0, "POLYLINE");
        w.g(8, layer);
        color(w, col);
        w.g(66, 1);
        w.f(10, 0.0);
        w.f(20, 0.0);
        w.f(30, if is3d { 0.0 } else { pts.first().map(|p| p.z).unwrap_or(0.0) });
        w.g(70, (if closed { 1 } else { 0 }) | (if is3d { 8 } else { 0 }));
        for p in pts {
            w.g(0, "VERTEX");
            w.g(8, layer);
            w.f(10, p.x);
            w.f(20, p.y);
            w.f(30, p.z);
            w.g(70, if is3d { 32 } else { 0 });
        }
        w.g(0, "SEQEND");
        w.g(8, layer);
    };
    if !e.geom.is_finite() {
        return;
    }
    {
        let ln = dxf_name(&e.layer);
        let l = ln.as_str();
        match &e.geom {
            Geometry::Line { a, b } => {
                w.g(0, "LINE");
                w.g(8, l);
                color(w, e.color);
                w.f(10, a.x);
                w.f(20, a.y);
                w.f(30, a.z);
                w.f(11, b.x);
                w.f(21, b.y);
                w.f(31, b.z);
            }
            Geometry::Polyline { pts, closed, elevation } => {
                let p3: Vec<P3> = pts.iter().map(|p| p.with_z(*elevation)).collect();
                polyline(w, l, e.color, &p3, *closed, false);
            }
            Geometry::Polyline3d { pts, closed } => polyline(w, l, e.color, pts, *closed, true),
            Geometry::Circle { c, r } => {
                w.g(0, "CIRCLE");
                w.g(8, l);
                color(w, e.color);
                w.f(10, c.x);
                w.f(20, c.y);
                w.f(30, e.z);
                w.f(40, *r);
            }
            Geometry::Arc { c, r, a0, a1 } => {
                w.g(0, "ARC");
                w.g(8, l);
                color(w, e.color);
                w.f(10, c.x);
                w.f(20, c.y);
                w.f(30, e.z);
                w.f(40, *r);
                w.f(50, a0.to_degrees());
                w.f(51, a1.to_degrees());
            }
            Geometry::Point { p } => {
                w.g(0, "POINT");
                w.g(8, l);
                color(w, e.color);
                w.f(10, p.x);
                w.f(20, p.y);
                w.f(30, p.z);
            }
            Geometry::Text { p, h, rot, text } => {
                // TEXT es de una línea: un texto con saltos se escribe como varios, uno bajo otro
                let down = P2::new(rot.sin(), -rot.cos()).scale(h * 1.6);
                for (i, line) in text.lines().enumerate().filter(|(_, t)| !t.trim().is_empty()) {
                    let q = p.add(down.scale(i as f64));
                    w.g(0, "TEXT");
                    w.g(8, l);
                    color(w, e.color);
                    w.f(10, q.x);
                    w.f(20, q.y);
                    w.f(30, e.z);
                    w.f(40, *h);
                    w.g(1, dxf_text(line));
                    w.f(50, rot.to_degrees());
                }
            }
            Geometry::Hatch { .. } => {
                // R12 no tiene HATCH: sólido → SOLID, patrón → líneas
                for pr in crate::cad::entity_prims(e, 7) {
                    write_prim(w, &pr, e.color);
                }
            }
            Geometry::Dim { .. } => {
                // se exporta como geometría explotada (líneas + texto)
                for pr in crate::cad::entity_prims(e, 7) {
                    write_prim(w, &pr, e.color);
                }
            }
            Geometry::Image { .. } => {
                // R12 no tiene IMAGE: queda el marco
                for l0 in e.outline() {
                    polyline(w, l, e.color, &l0[..4].iter().map(|p| p.with_z(e.z)).collect::<Vec<_>>(), true, false);
                }
            }
            Geometry::Mesh { v, faces } => write_mesh(w, l, e.color, v, faces),
            Geometry::Insert(i) => {
                let Some(d) = &i.def else { return };
                w.g(0, "INSERT");
                w.g(8, l);
                color(w, e.color);
                if !i.attribs.is_empty() {
                    w.g(66, 1);
                }
                w.g(2, block_name(&d.name));
                w.f(10, i.p.x);
                w.f(20, i.p.y);
                w.f(30, e.z);
                w.f(41, i.sx);
                w.f(42, i.sy);
                w.f(43, i.sz);
                w.f(50, i.rot.to_degrees());
                for a in &i.attribs {
                    w.g(0, "ATTRIB");
                    w.g(8, l);
                    w.f(10, a.p.x);
                    w.f(20, a.p.y);
                    w.f(30, e.z);
                    w.f(40, a.h);
                    w.g(1, dxf_text(&a.text));
                    w.g(2, attr_tag(&a.tag));
                    w.g(70, 0);
                    w.f(50, a.rot.to_degrees());
                }
                if !i.attribs.is_empty() {
                    w.g(0, "SEQEND");
                    w.g(8, l);
                }
            }
            Geometry::Face3d { pts } => {
                w.g(0, "3DFACE");
                w.g(8, l);
                color(w, e.color);
                for (i, p) in pts.iter().enumerate() {
                    w.f(10 + i as i32, p.x);
                    w.f(20 + i as i32, p.y);
                    w.f(30 + i as i32, p.z);
                }
            }
        }
    }
}

fn write_prim(w: &mut W, p: &Prim, col: Option<u8>) {
    let ln = dxf_name(&p.layer);
    let l = ln.as_str();
    let color = |w: &mut W| {
        if let Some(c) = col {
            w.g(62, c);
        }
    };
    match &p.kind {
        PrimKind::Poly { pts, closed } => {
            if pts.len() == 2 {
                w.g(0, "LINE");
                w.g(8, l);
                color(w);
                let z = p.z.unwrap_or(0.0);
                w.f(10, pts[0].x);
                w.f(20, pts[0].y);
                w.f(30, z);
                w.f(11, pts[1].x);
                w.f(21, pts[1].y);
                w.f(31, z);
            } else if pts.len() > 2 {
                w.g(0, "POLYLINE");
                w.g(8, l);
                color(w);
                w.g(66, 1);
                w.f(10, 0.0);
                w.f(20, 0.0);
                w.f(30, p.z.unwrap_or(0.0));
                w.g(70, if *closed { 1 } else { 0 });
                for q in pts {
                    w.g(0, "VERTEX");
                    w.g(8, l);
                    w.f(10, q.x);
                    w.f(20, q.y);
                    w.f(30, p.z.unwrap_or(0.0));
                }
                w.g(0, "SEQEND");
                w.g(8, l);
            }
        }
        PrimKind::Text { p: q, h, rot, s, align } => {
            w.g(0, "TEXT");
            w.g(8, l);
            color(w);
            w.f(10, q.x);
            w.f(20, q.y);
            w.f(30, p.z.unwrap_or(0.0));
            w.f(40, *h);
            w.g(1, dxf_text(s));
            w.f(50, rot.to_degrees());
            let a = match align {
                crate::cad::Align::Left => 0,
                crate::cad::Align::Center => 1,
                crate::cad::Align::Right => 2,
            };
            if a != 0 {
                w.g(72, a);
                w.f(11, q.x);
                w.f(21, q.y);
                w.f(31, 0.0);
            }
        }
        PrimKind::Circle { c, r } => {
            w.g(0, "CIRCLE");
            w.g(8, l);
            color(w);
            w.f(10, c.x);
            w.f(20, c.y);
            w.f(40, *r);
        }
        PrimKind::Marker { p: q } => {
            w.g(0, "POINT");
            w.g(8, l);
            color(w);
            w.f(10, q.x);
            w.f(20, q.y);
            w.f(30, p.z.unwrap_or(0.0));
        }
        PrimKind::Tri { pts } => {
            w.g(0, "SOLID");
            w.g(8, l);
            color(w);
            for (i, q) in [pts[0], pts[1], pts[2], pts[2]].iter().enumerate() {
                w.f(10 + i as i32, q.x);
                w.f(20 + i as i32, q.y);
                w.f(30 + i as i32, p.z.unwrap_or(0.0));
            }
        }
        PrimKind::Image { .. } => {}
    }
}

#[derive(Debug, Default)]
pub struct DxfImport {
    pub layers: Vec<Layer>,
    pub entities: Vec<Geometry>,
    pub entity_layers: Vec<(String, Option<u8>)>,
    /// Cota y altura de objeto (código 39) de cada entidad.
    pub entity_z: Vec<(f64, f64)>,
    /// Referencias externas del dibujo: nombre, ruta y cada colocación.
    pub xrefs: Vec<ImportedXref>,
    /// Caras curvas de sólidos que no se pudieron representar.
    pub curved_faces: usize,
    /// Ubicación geográfica del dibujo.
    pub geo: Option<crate::crs::GeoData>,
    pub skipped: HashMap<String, usize>,
    /// Objetos de Civil 3D u otras aplicaciones que vienen como proxies (sin geometría legible).
    pub proxies: usize,
    pub blocks_expanded: usize,
    /// Se llegó al límite de objetos y el dibujo quedó incompleto.
    pub truncated: bool,
    /// Presentaciones (espacio papel) con sus entidades y ventanas.
    pub layouts: Vec<ImportedLayout>,
    /// Capas con etiquetas de Civil 3D explotadas y la escala de anotación inferida.
    pub label_layers: Vec<String>,
    pub label_scale: f64,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ImportedXref {
    pub name: String,
    pub path: String,
    pub places: Vec<Aff>,
}

#[derive(Debug, Default, Clone)]
pub struct ImportedLayout {
    pub name: String,
    pub order: i64,
    pub sheet_min: P2,
    pub sheet_max: P2,
    pub entities: Vec<(Geometry, String, Option<u8>)>,
    pub viewports: Vec<PaperViewport>,
}

/// Quita el formato de un MTEXT y conserva el texto. Los códigos con argumento (\f \H \C \p …) terminan en
/// «;»; los interruptores (\L \l \O \o \K \k) no; \S es una fracción y su contenido sí se lee.
fn strip_mtext(s: &str) -> String {
    let mut out = String::new();
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '\\' if i + 1 < c.len() => {
                let k = c[i + 1];
                i += 2;
                match k {
                    'P' | 'N' | 'X' => out.push('\n'),
                    '~' => out.push(' '),
                    '\\' | '{' | '}' => out.push(k),
                    'L' | 'l' | 'O' | 'o' | 'K' | 'k' => {}
                    'U' | 'u' if i < c.len() && c[i] == '+' => {
                        out.push_str("\\U");
                    }
                    'S' => {
                        while i < c.len() && c[i] != ';' {
                            match c[i] {
                                '^' | '#' => {
                                    out.push('/');
                                    // «+0.5^ -0.2»: el espacio tras ^ solo separa
                                    if i + 1 < c.len() && c[i + 1] == ' ' {
                                        i += 1;
                                    }
                                }
                                '\\' => {}
                                x => out.push(x),
                            }
                            i += 1;
                        }
                        i += 1;
                    }
                    'A' | 'a' | 'B' | 'b' | 'C' | 'c' | 'F' | 'f' | 'H' | 'h' | 'p' | 'Q' | 'q' | 'T' | 't' | 'W' | 'w' => {
                        // si no hay «;» cerca no era un código: no tragarse el resto del texto
                        match c[i..].iter().position(|x| *x == ';' || *x == '\\' && !matches!(k, 'f' | 'F')) {
                            Some(n) if c[i + n] == ';' => i += n + 1,
                            _ => {}
                        }
                    }
                    x => out.push(x),
                }
            }
            '{' | '}' => i += 1,
            x => {
                out.push(x);
                i += 1;
            }
        }
    }
    decode_special(&out)
}

/// Parte en renglones un MTEXT que tiene ancho de columna.
fn wrap(line: &str, max_chars: usize) -> Vec<String> {
    if max_chars < 4 || line.chars().count() <= max_chars {
        return vec![line.to_string()];
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in line.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > max_chars {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

type Pairs = Vec<(i32, String)>;

/// Un registro DXF con sus subregistros (vértices de POLYLINE, atributos de INSERT).
#[derive(Debug, Clone, Default)]
struct Rec {
    kind: String,
    pairs: Pairs,
    verts: Vec<Pairs>,
    attribs: Vec<Pairs>,
}

impl Rec {
    fn get(&self, code: i32) -> Option<&str> {
        self.pairs.iter().find(|p| p.0 == code).map(|p| p.1.trim())
    }
    fn f(&self, code: i32) -> f64 {
        self.fo(code, 0.0)
    }
    fn fo(&self, code: i32, def: f64) -> f64 {
        self.get(code).and_then(|s| s.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(def)
    }
    /// Sistema de coordenadas del objeto (algoritmo del eje arbitrario de AutoCAD): lo dibujado con normal
    /// (0,0,-1) —típico tras un MIRROR3D o en bloques reflejados— viene con la X invertida.
    fn ocs(&self, elev: f64) -> Option<Xf> {
        let n = P3::new(self.fo(210, 0.0), self.fo(220, 0.0), self.fo(230, 1.0));
        let l = n.len();
        if l < 1e-9 || (n.z / l > 1.0 - 1e-9) {
            return None;
        }
        let n = P3::new(n.x / l, n.y / l, n.z / l);
        let unit = |v: P3| {
            let k = v.len().max(1e-12);
            P3::new(v.x / k, v.y / k, v.z / k)
        };
        let ax = unit(if n.x.abs() < 1.0 / 64.0 && n.y.abs() < 1.0 / 64.0 { P3::new(0.0, 1.0, 0.0).cross(n) } else { P3::new(0.0, 0.0, 1.0).cross(n) });
        let ay = unit(n.cross(ax));
        Some(Xf { a: ax.x, b: ax.y, c: ay.x, d: ay.y, e: elev * n.x, f: elev * n.y, sz: n.z, oz: 0.0 })
    }
    fn i(&self, code: i32) -> i64 {
        self.get(code).and_then(|s| s.parse::<f64>().ok()).map(|v| v as i64).unwrap_or(0)
    }
}

fn pf(p: &Pairs, code: i32) -> f64 {
    p.iter().find(|x| x.0 == code).and_then(|x| x.1.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0)
}

#[derive(Default)]
struct Block {
    name: String,
    base: P3,
    recs: Vec<Rec>,
    /// Ruta, si es una referencia externa.
    xref: Option<String>,
}

/// Puntos de un segmento con abultamiento (bulge) de polilínea.
fn bulge_points(p1: P2, p2: P2, bulge: f64) -> Vec<P2> {
    if bulge.abs() < 1e-9 {
        return vec![p2];
    }
    let theta = 4.0 * bulge.atan();
    let chord = p1.dist(p2);
    if chord < 1e-12 {
        return vec![p2];
    }
    let r = chord / (2.0 * (theta / 2.0).sin());
    let mid = p1.lerp(p2, 0.5);
    let dir = p2.sub(p1).norm();
    let h = r * (theta / 2.0).cos();
    let center = mid.add(dir.perp().scale(h));
    let a0 = (p1.y - center.y).atan2(p1.x - center.x);
    let n = ((theta.abs() / (std::f64::consts::PI / 24.0)).ceil() as usize).max(2);
    (1..=n).map(|k| {
        let a = a0 + theta * k as f64 / n as f64;
        P2::new(center.x + r.abs() * a.cos(), center.y + r.abs() * a.sin())
    }).collect()
}

/// Evaluación de B-spline (de Boor) para curvas SPLINE.
fn bspline(ctrl: &[P3], knots: &[f64], degree: usize, samples: usize) -> Vec<P3> {
    let n = ctrl.len();
    if n < 2 || knots.len() < n + degree + 1 || degree == 0 {
        return ctrl.to_vec();
    }
    let (t0, t1) = (knots[degree], knots[n]);
    let mut out = Vec::with_capacity(samples + 1);
    for s in 0..=samples {
        let t = t0 + (t1 - t0) * s as f64 / samples as f64;
        let mut k = degree;
        while k < n - 1 && t >= knots[k + 1] {
            k += 1;
        }
        let mut d: Vec<P3> = (0..=degree).map(|j| ctrl[(j + k - degree).min(n - 1)]).collect();
        for r in 1..=degree {
            for j in (r..=degree).rev() {
                let i = j + k - degree;
                let den = knots[i + degree - r + 1] - knots[i];
                let alpha = if den.abs() < 1e-12 { 0.0 } else { (t - knots[i]) / den };
                let (pa, pb) = (d[j - 1], d[j]);
                d[j] = P3::new(pa.x + (pb.x - pa.x) * alpha, pa.y + (pb.y - pa.y) * alpha, pa.z + (pb.z - pa.z) * alpha);
            }
        }
        out.push(d[degree]);
    }
    out
}

struct Ctx<'a> {
    blocks: &'a HashMap<String, Block>,
    out: &'a mut DxfImport,
    /// Profundidad dentro de bloques anónimos *U (objetos de Civil 3D explotados).
    anon: usize,
    text_stats: HashMap<String, (usize, usize, Vec<f64>)>,
    /// Bloques abiertos en este momento: uno que se contiene a sí mismo no se vuelve a expandir.
    stack: Vec<String>,
    /// Cota y altura del objeto que se está leyendo.
    z: f64,
    thick: f64,
    /// Conservar los bloques como inserciones (espacio modelo) en vez de abrirlos (presentaciones).
    keep: bool,
    defs: HashMap<String, Option<Arc<BlockDef>>>,
    images: &'a HashMap<String, String>,
    solids: &'a HashMap<String, Vec<u8>>,
}

/// Definición de un bloque como entidades propias. None si no existe, es recursivo o debe abrirse
/// (los objetos de Civil 3D explotados, cuyo nombre no significa nada).
fn block_def(ctx: &mut Ctx, key: &str) -> Option<Arc<BlockDef>> {
    if let Some(d) = ctx.defs.get(key) {
        return d.clone();
    }
    let blk = ctx.blocks.get(key)?;
    if key.starts_with("AECOBJEXPLODE") || blk.xref.is_some() || ctx.stack.len() > 32 || ctx.stack.iter().any(|s| s == key) {
        return None;
    }
    ctx.stack.push(key.to_string());
    let (n0, sz, st) = (ctx.out.entities.len(), (ctx.z, ctx.thick), std::mem::take(&mut ctx.text_stats));
    let mut atts = Vec::new();
    for r in &blk.recs {
        if r.kind == "ATTDEF" && r.i(70) & 2 == 0 {
            let (p, h, rot) = text_place(r, &decode_special(r.get(1).unwrap_or("")));
            atts.push(AttDef { tag: r.get(2).unwrap_or("").into(), prompt: decode_special(r.get(3).unwrap_or("")), default: decode_special(r.get(1).unwrap_or("")), p, h, rot });
        } else {
            convert(ctx, r, &Xf::id(), None, Some(0), 1);
        }
    }
    let g = ctx.out.entities.split_off(n0);
    let l = ctx.out.entity_layers.split_off(n0);
    let z = ctx.out.entity_z.split_off(n0);
    let ents = g.into_iter().zip(l).zip(z).filter(|((g, _), _)| g.is_finite()).map(|((geom, (layer, color)), (z, thick))| Entity { id: 0, layer, color, geom, z, thick }).collect();
    ctx.stack.pop();
    (ctx.z, ctx.thick, ctx.text_stats) = (sz.0, sz.1, st);
    let d = Some(Arc::new(BlockDef::new(&blk.name, blk.base.xy(), ents, atts)));
    ctx.defs.insert(key.to_string(), d.clone());
    d
}

/// Inicio, altura y giro de un TEXT/ATTRIB/ATTDEF en las coordenadas de su bloque.
fn text_place(r: &Rec, text: &str) -> (P2, f64, f64) {
    let h0 = r.fo(40, 1.0).max(0.001);
    let rot = r.f(50).to_radians();
    // 10/20 es el inicio de la línea base que calculó AutoCAD, también en textos centrados o a la
    // derecha. Si el archivo no lo trae (o repite el punto de alineación) se estima con el ancho.
    let (p10, p11) = (P2::new(r.f(10), r.f(20)), P2::new(r.f(11), r.f(21)));
    let aligned = (r.i(72) != 0 || r.i(73) != 0) && r.get(11).is_some();
    let p = if aligned && (p10.dist(p11) < 1e-9 || (p10.x == 0.0 && p10.y == 0.0)) {
        let k = match r.i(72) {
            1 | 4 => 0.5,
            2 => 1.0,
            _ => 0.0,
        };
        let dy = match (r.i(73), r.i(72)) {
            (3, _) => 1.0,
            (2, _) | (0, 4) => 0.5,
            _ => 0.0,
        };
        p11.sub(P2::new(rot.cos(), rot.sin()).scale(text_w(text, h0) * k)).sub(P2::new(-rot.sin(), rot.cos()).scale(h0 * dy))
    } else {
        p10
    };
    (p, h0, rot)
}

fn emit(ctx: &mut Ctx, g: Geometry, layer: &str, color: Option<u8>) {
    if let Geometry::Text { h, .. } = &g {
        let st = ctx.text_stats.entry(layer.to_string()).or_insert((0, 0, Vec::new()));
        st.1 += 1;
        if ctx.anon > 0 {
            st.0 += 1;
            if st.2.len() < 2000 {
                st.2.push(*h);
            }
        }
    }
    if ctx.out.entities.len() < 3_000_000 {
        ctx.out.entities.push(g);
        ctx.out.entity_layers.push((layer.to_string(), color));
        ctx.out.entity_z.push((ctx.z, ctx.thick));
    } else {
        ctx.out.truncated = true;
    }
}

/// Convierte un registro en entidades, aplicando la transformación del bloque que lo contiene.
fn convert(ctx: &mut Ctx, r: &Rec, xf: &Xf, parent_layer: Option<&str>, parent_color: Option<u8>, depth: usize) {
    // invisibles: los estados apagados de un bloque dinámico vienen así
    if r.i(60) == 1 || ctx.out.truncated {
        return;
    }
    let with_ocs;
    let xf = match r.kind.as_str() {
        "CIRCLE" | "ARC" | "TEXT" | "ATTRIB" | "LWPOLYLINE" | "SOLID" | "TRACE" | "INSERT" | "HATCH" => match r.ocs(r.fo(38, r.f(30))) {
            Some(o) => {
                with_ocs = o.then_parent(xf);
                &with_ocs
            }
            None => xf,
        },
        "POLYLINE" if r.i(70) & (8 | 16 | 64) == 0 => match r.ocs(r.f(30)) {
            Some(o) => {
                with_ocs = o.then_parent(xf);
                &with_ocs
            }
            None => xf,
        },
        _ => xf,
    };
    let raw_layer = r.get(8).unwrap_or("0").to_string();
    let layer = match (raw_layer.as_str(), parent_layer) {
        ("0", Some(pl)) => pl.to_string(),
        _ => raw_layer,
    };
    let color = match r.get(62).and_then(|s| s.parse::<i32>().ok()) {
        Some(0) => parent_color,
        Some(c) if c > 0 && c < 256 => Some(c as u8),
        _ => None,
    };
    ctx.thick = if matches!(r.kind.as_str(), "LINE" | "CIRCLE" | "ARC" | "LWPOLYLINE" | "POLYLINE" | "SOLID" | "TRACE" | "POINT") { r.f(39) * xf.sz } else { 0.0 };
    ctx.z = if matches!(r.kind.as_str(), "CIRCLE" | "ARC" | "TEXT" | "MTEXT" | "ATTRIB" | "ATTDEF" | "HATCH" | "SOLID" | "TRACE" | "IMAGE" | "WIPEOUT") { r.f(30) * xf.sz + xf.oz } else { 0.0 };
    let p3 = |cx: i32| P3::new(r.f(cx), r.f(cx + 10), r.f(cx + 20));
    let poly = |ctx: &mut Ctx, pts: Vec<P2>, closed: bool, z: f64| {
        let pts: Vec<P2> = pts.into_iter().map(|q| xf.p(q)).collect();
        if pts.len() >= 2 {
            emit(ctx, Geometry::Polyline { pts, closed, elevation: z * xf.sz + xf.oz }, &layer, color);
        }
    };
    match r.kind.as_str() {
        "LINE" => emit(ctx, Geometry::Line { a: xf.p3(p3(10)), b: xf.p3(p3(11)) }, &layer, color),
        "POINT" => emit(ctx, Geometry::Point { p: xf.p3(p3(10)) }, &layer, color),
        "CIRCLE" => {
            let c = P2::new(r.f(10), r.f(20));
            let rad = r.f(40);
            if xf.uniform() {
                emit(ctx, Geometry::Circle { c: xf.p(c), r: rad * xf.scale() }, &layer, color);
            } else {
                let mut pts = crate::cad::arc_points(c, rad, 0.0, std::f64::consts::TAU, 64);
                pts.pop();
                poly(ctx, pts, true, r.f(30));
            }
        }
        "ARC" => {
            let c = P2::new(r.f(10), r.f(20));
            let (rad, a0, a1) = (r.f(40), r.f(50).to_radians(), r.f(51).to_radians());
            if xf.uniform() {
                // con reflejo el sentido se invierte: el arco va del final al inicio
                let (b0, b1) = if xf.det() < 0.0 { (xf.dir(a1), xf.dir(a0)) } else { (xf.dir(a0), xf.dir(a1)) };
                emit(ctx, Geometry::Arc { c: xf.p(c), r: rad * xf.scale(), a0: b0, a1: b1 }, &layer, color);
            } else {
                poly(ctx, crate::cad::arc_points(c, rad, a0, a1, 48), false, r.f(30));
            }
        }
        "ELLIPSE" => {
            let c = P2::new(r.f(10), r.f(20));
            let m = P2::new(r.f(11), r.f(21));
            let ratio = r.fo(40, 1.0);
            let (t0, mut t1) = (r.f(41), r.fo(42, std::f64::consts::TAU));
            if t1 <= t0 {
                t1 += std::f64::consts::TAU;
            }
            // el eje menor es normal × eje mayor: con normal hacia abajo se recorre al revés
            let minor = m.perp().scale(ratio * r.fo(230, 1.0).signum());
            let n = 72;
            let pts: Vec<P2> = (0..=n).map(|k| {
                let t = t0 + (t1 - t0) * k as f64 / n as f64;
                c.add(m.scale(t.cos())).add(minor.scale(t.sin()))
            }).collect();
            let closed = (t1 - t0 - std::f64::consts::TAU).abs() < 1e-6;
            poly(ctx, pts, closed, r.f(30));
        }
        "TEXT" | "ATTRIB" | "ATTDEF" => {
            if (r.kind == "ATTDEF" && r.i(70) & 2 == 0) || (r.kind == "ATTRIB" && r.i(70) & 1 == 1) {
                return;
            }
            let text = decode_special(r.get(1).unwrap_or(""));
            if text.trim().is_empty() {
                return;
            }
            let (p, h0, rot) = text_place(r, &text);
            emit(ctx, Geometry::Text { p: xf.p(p), h: h0 * xf.c.hypot(xf.d), rot: xf.dir(rot), text }, &layer, color);
        }
        "MTEXT" => {
            let mut t = String::new();
            for p in r.pairs.iter().filter(|p| p.0 == 3) {
                t += &p.1;
            }
            if let Some(last) = r.pairs.iter().find(|p| p.0 == 1) {
                t += &last.1;
            }
            let rot = if r.get(11).is_some() { r.f(21).atan2(r.f(11)) } else { r.f(50).to_radians() };
            let h = r.fo(40, 1.0).max(0.001);
            let max_chars = if r.f(41) > 0.0 { (r.f(41) * 1.1 / (h * 0.62)) as usize } else { 0 };
            let lines: Vec<String> = strip_mtext(&t).lines().flat_map(|l| wrap(l.trim_end(), max_chars)).take(500).collect();
            let att = r.i(71).clamp(1, 9) - 1; // 0..8: fila arriba/medio/abajo × izquierda/centro/derecha
            emit_lines(ctx, xf, &lines, P2::new(r.f(10), r.f(20)), h, rot, (att % 3, att / 3), &layer, color);
        }
        "LEADER" => {
            let v: Vec<P2> = collect_pts(&r.pairs, 10).iter().map(|q| q.xy()).collect();
            arrow(ctx, xf, &v, r.fo(40, 2.5), &layer, color);
        }
        "MULTILEADER" | "MLEADER" => {
            // CONTEXT_DATA{ … 304 texto, 12/22 posición, 41 altura … LEADER{ … LEADER_LINE{ 10/20 … } } }
            let (mut in_ctx, mut in_line, mut in_leader) = (false, false, false);
            let (mut txt, mut at, mut h, mut dir) = (String::new(), P2::default(), 0.0, P2::new(1.0, 0.0));
            let mut dogleg = P2::default();
            let mut lines: Vec<Vec<P2>> = Vec::new();
            for (c, v) in &r.pairs {
                let t = v.trim();
                let x: f64 = t.parse().unwrap_or(0.0);
                match (*c, t) {
                    (300, "CONTEXT_DATA{") => in_ctx = true,
                    (301, "}") => in_ctx = false,
                    (302, "LEADER{") => in_leader = true,
                    (303, "}") => in_leader = false,
                    (304, "LEADER_LINE{") => {
                        in_line = true;
                        lines.push(vec![]);
                    }
                    (305, "}") => {
                        in_line = false;
                        if let Some(l) = lines.last_mut() {
                            l.push(dogleg);
                        }
                    }
                    (304, _) if in_ctx && !in_line => txt = strip_mtext(v),
                    (10, _) if in_line => lines.last_mut().unwrap().push(P2::new(x, 0.0)),
                    (20, _) if in_line => {
                        if let Some(p) = lines.last_mut().and_then(|l| l.last_mut()) {
                            p.y = x;
                        }
                    }
                    (10, _) if in_leader => dogleg.x = x,
                    (20, _) if in_leader => dogleg.y = x,
                    (12, _) if in_ctx && !in_leader => at.x = x,
                    (22, _) if in_ctx && !in_leader => at.y = x,
                    (13, _) if in_ctx && !in_leader => dir.x = x,
                    (23, _) if in_ctx && !in_leader => dir.y = x,
                    (41, _) if in_ctx && !in_leader && h == 0.0 => h = x,
                    _ => {}
                }
            }
            let h = if h > 0.0 { h } else { 2.5 };
            for l in &lines {
                arrow(ctx, xf, l, h, &layer, color);
            }
            let tl: Vec<String> = txt.lines().map(|s| s.to_string()).collect();
            emit_lines(ctx, xf, &tl, at, h, dir.y.atan2(dir.x), (0, 0), &layer, color);
        }
        "HATCH" => {
            let (loops, solid, angle, spacing, cross) = read_hatch(&r.pairs);
            let loops: Vec<Vec<P2>> = loops.into_iter().filter(|l| l.len() >= 3).map(|l| l.into_iter().map(|p| xf.p(p)).collect()).collect();
            if loops.is_empty() {
                *ctx.out.skipped.entry("HATCH sin contorno".into()).or_insert(0) += 1;
                return;
            }
            emit(ctx, Geometry::Hatch { loops, solid, angle: xf.dir(angle), spacing: (spacing * xf.scale()).max(1e-6), cross }, &layer, color);
        }
        "LWPOLYLINE" => {
            let flags = r.i(70);
            let mut verts: Vec<(P2, f64)> = Vec::new();
            for (c, v) in &r.pairs {
                let val: f64 = v.trim().parse().unwrap_or(0.0);
                match c {
                    10 => verts.push((P2::new(val, 0.0), 0.0)),
                    20 => {
                        if let Some(l) = verts.last_mut() {
                            l.0.y = val;
                        }
                    }
                    42 => {
                        if let Some(l) = verts.last_mut() {
                            l.1 = val;
                        }
                    }
                    _ => {}
                }
            }
            let closed = flags & 1 == 1;
            let pts = expand_bulges(&verts, closed);
            let closing_arc = closed && verts.last().map(|v| v.1.abs() > 1e-9).unwrap_or(false);
            poly(ctx, pts, closed && !closing_arc, r.f(38));
        }
        "POLYLINE" => {
            let flags = r.i(70);
            if flags & 64 != 0 {
                // malla poliface: vértices y caras
                let vs: Vec<P3> = r.verts.iter().filter(|v| (pf(v, 70) as i64) & 64 != 0).map(|v| P3::new(pf(v, 10), pf(v, 20), pf(v, 30))).collect();
                let mut faces: Vec<Vec<u32>> = Vec::new();
                let mut hidden: Vec<(u32, u32)> = Vec::new();
                for f in r.verts.iter().filter(|v| (pf(v, 70) as i64) & 128 != 0 && (pf(v, 70) as i64) & 64 == 0) {
                    let k: Vec<i64> = [71, 72, 73, 74].iter().map(|c| pf(f, *c) as i64).filter(|i| *i != 0 && i.unsigned_abs() as usize <= vs.len()).collect();
                    let g = |i: usize| k[i % k.len()].unsigned_abs() as u32 - 1;
                    hidden.extend((0..k.len()).filter(|i| k[*i] < 0).map(|i| (g(i), g(i + 1))));
                    faces.push((0..k.len()).map(g).collect());
                }
                let faces = join_hidden(faces, &hidden);
                emit_mesh(ctx, xf, vs, faces, &layer, color);
                return;
            }
            if flags & 16 != 0 {
                // malla poligonal M×N; suavizada (4) trae además la rejilla de control (16), que no se dibuja
                let smooth = flags & 4 != 0;
                let vs: Vec<P3> = r.verts.iter().filter(|v| !smooth || (pf(v, 70) as i64) & 16 == 0).map(|v| P3::new(pf(v, 10), pf(v, 20), pf(v, 30))).collect();
                let (m, n) = if smooth { (r.i(73), r.i(74)) } else { (r.i(71), r.i(72)) };
                let (m, n) = (m.max(0) as usize, n.max(0) as usize);
                if m < 2 || n < 2 || m.checked_mul(n) != Some(vs.len()) {
                    *ctx.out.skipped.entry("POLYLINE (malla incompleta)".into()).or_insert(0) += 1;
                    return;
                }
                let (cm, cn) = (flags & 1 == 1, flags & 32 != 0);
                let mut faces = Vec::new();
                for i in 0..if cm { m } else { m - 1 } {
                    for j in 0..if cn { n } else { n - 1 } {
                        let id = |a: usize, b: usize| ((a % m) * n + b % n) as u32;
                        faces.push(vec![id(i, j), id(i, j + 1), id(i + 1, j + 1), id(i + 1, j)]);
                    }
                }
                emit_mesh(ctx, xf, vs, faces, &layer, color);
                return;
            }
            let vs: Vec<&Pairs> = r.verts.iter().filter(|v| (pf(v, 70) as i64) & 16 == 0).collect();
            if flags & 8 != 0 {
                let pts: Vec<P3> = vs.iter().map(|v| xf.p3(P3::new(pf(v, 10), pf(v, 20), pf(v, 30)))).collect();
                if pts.len() >= 2 {
                    emit(ctx, Geometry::Polyline3d { pts, closed: flags & 1 == 1 }, &layer, color);
                }
            } else {
                let verts: Vec<(P2, f64)> = vs.iter().map(|v| (P2::new(pf(v, 10), pf(v, 20)), pf(v, 42))).collect();
                let z = vs.first().map(|v| pf(v, 30)).unwrap_or(r.f(30));
                let closed = flags & 1 == 1;
                let pts = expand_bulges(&verts, closed);
                let closing_arc = closed && verts.last().map(|v| v.1.abs() > 1e-9).unwrap_or(false);
                poly(ctx, pts, closed && !closing_arc, z);
            }
        }
        "SPLINE" => {
            let fit: Vec<P3> = collect_pts(&r.pairs, 11);
            let ctrl: Vec<P3> = collect_pts(&r.pairs, 10);
            let knots: Vec<f64> = r.pairs.iter().filter(|p| p.0 == 40).filter_map(|p| p.1.trim().parse().ok()).collect();
            let deg = r.i(71).max(1) as usize;
            let pts = if !ctrl.is_empty() && knots.len() >= ctrl.len() + deg + 1 {
                let w: Vec<f64> = r.pairs.iter().filter(|p| p.0 == 41).filter_map(|p| p.1.trim().parse().ok()).collect();
                let n = (ctrl.len() * 8).clamp(16, 400);
                if w.len() == ctrl.len() && w.iter().all(|w| *w > 0.0) && w.iter().any(|x| (x - w[0]).abs() > 1e-9) {
                    // racional: se evalúan por separado los puntos ponderados y los pesos
                    let num: Vec<P3> = ctrl.iter().zip(&w).map(|(p, w)| P3::new(p.x * w, p.y * w, p.z * w)).collect();
                    let den: Vec<P3> = w.iter().map(|w| P3::new(*w, 0.0, 0.0)).collect();
                    bspline(&num, &knots, deg, n).iter().zip(bspline(&den, &knots, deg, n)).map(|(a, b)| P3::new(a.x / b.x, a.y / b.x, a.z / b.x)).collect()
                } else {
                    bspline(&ctrl, &knots, deg, n)
                }
            } else {
                crate::edit::spline_through(&fit, r.i(70) & 1 == 1, 12)
            };
            let pts3: Vec<P3> = pts.iter().map(|q| xf.p3(*q)).collect();
            if pts3.len() >= 2 {
                let flat = pts3.iter().all(|q| (q.z - pts3[0].z).abs() < 1e-9);
                if flat {
                    emit(ctx, Geometry::Polyline { pts: pts3.iter().map(|q| q.xy()).collect(), closed: r.i(70) & 1 == 1, elevation: pts3[0].z }, &layer, color);
                } else {
                    emit(ctx, Geometry::Polyline3d { pts: pts3, closed: r.i(70) & 1 == 1 }, &layer, color);
                }
            }
        }
        "3DFACE" | "SOLID" | "TRACE" => {
            let q = [p3(10), p3(11), p3(12), if r.get(13).is_some() { p3(13) } else { p3(12) }];
            if r.kind == "3DFACE" {
                emit(ctx, Geometry::Face3d { pts: [xf.p3(q[0]), xf.p3(q[1]), xf.p3(q[2]), xf.p3(q[3])] }, &layer, color);
            } else {
                // SOLID es un relleno y usa el orden 1-2-4-3
                let mut l: Vec<P2> = [q[0], q[1], q[3], q[2]].iter().map(|p| xf.p(p.xy())).collect();
                l.dedup_by(|a, b| a.dist(*b) < 1e-9);
                if l.len() >= 3 {
                    emit(ctx, Geometry::Hatch { loops: vec![l], solid: true, angle: 0.0, spacing: 1.0, cross: false }, &layer, color);
                }
            }
        }
        "INSERT" | "DIMENSION" => {
            let name = r.get(2).unwrap_or("").to_uppercase();
            if r.kind == "INSERT" {
                if let Some(blk) = ctx.blocks.get(&name).filter(|b| b.xref.is_some()) {
                    let ins = Xf::insert(P3::new(r.f(10), r.f(20), r.f(30)), blk.base, r.fo(41, 1.0), r.fo(42, 1.0), r.fo(43, 1.0), r.f(50).to_radians()).then_parent(xf);
                    let path = blk.xref.clone().unwrap_or_default();
                    match ctx.out.xrefs.iter_mut().find(|x| x.name == blk.name) {
                        Some(x) => x.places.push(ins),
                        None => ctx.out.xrefs.push(ImportedXref { name: blk.name.clone(), path, places: vec![ins] }),
                    }
                    return;
                }
                if ctx.keep {
                    if let Some(def) = block_def(ctx, &name) {
                        insert_objects(ctx, r, xf, def, &layer, color);
                        return;
                    }
                }
            }
            let Some(blk) = ctx.blocks.get(&name) else {
                if r.kind == "INSERT" {
                    *ctx.out.skipped.entry("INSERT sin bloque".into()).or_insert(0) += 1;
                }
                return;
            };
            if depth > 32 || ctx.stack.contains(&name) {
                *ctx.out.skipped.entry("INSERT recursivo".into()).or_insert(0) += 1;
                return;
            }
            ctx.stack.push(name.clone());
            // en DIMENSION los códigos 70 y 71 son el tipo de cota y la alineación, no una matriz: leerlos como
            // filas y columnas dibujaba cada cota más de cien veces
            let (cols, rows) = if r.kind == "INSERT" { (r.i(70).max(1), r.i(71).max(1)) } else { (1, 1) };
            let (dc, dr) = (r.f(44), r.f(45));
            for ci in 0..cols.min(1000) {
                for ri in 0..rows.min(1000) {
                    let local = if r.kind == "DIMENSION" {
                        Xf::id()
                    } else {
                        let rot = r.f(50).to_radians();
                        let off = P2::new(dc * ci as f64, dr * ri as f64).rotate(rot);
                        let ins = P3::new(r.f(10) + off.x, r.f(20) + off.y, r.f(30));
                        Xf::insert(ins, blk.base, r.fo(41, 1.0), r.fo(42, 1.0), r.fo(43, 1.0), rot)
                    };
                    let total = local.then_parent(xf);
                    ctx.out.blocks_expanded += 1;
                    let recs = &blk.recs;
                    let anon = name.starts_with("AECOBJEXPLODE");
                    if anon {
                        ctx.anon += 1;
                    }
                    for sub in recs {
                        convert(ctx, sub, &total, Some(&layer), color.or(parent_color), depth + 1);
                    }
                    if anon {
                        ctx.anon -= 1;
                    }
                }
            }
            ctx.stack.pop();
            for a in &r.attribs {
                let ar = Rec { kind: "ATTRIB".into(), pairs: a.clone(), ..Default::default() };
                convert(ctx, &ar, xf, Some(&layer), color, depth + 1);
            }
        }
        "MESH" => {
            // 92 vértices, luego 93 con la lista de caras: cuántos índices y cuáles, seguidos
            let vs = collect_pts(&r.pairs, 10);
            let mut faces: Vec<Vec<u32>> = Vec::new();
            if let Some(i) = r.pairs.iter().position(|p| p.0 == 93) {
                let l: Vec<i64> = r.pairs[i + 1..].iter().take_while(|p| p.0 == 90).map(|p| p.1.trim().parse().unwrap_or(-1)).collect();
                let mut k = 0;
                while k < l.len() {
                    let n = l[k].max(0) as usize;
                    let f: Vec<u32> = l[k + 1..].iter().take(n).filter(|v| **v >= 0 && (**v as usize) < vs.len()).map(|v| *v as u32).collect();
                    if f.len() == n {
                        faces.push(f);
                    }
                    k += n + 1;
                }
            }
            emit_mesh(ctx, xf, vs, faces, &layer, color);
        }
        "3DSOLID" | "BODY" | "REGION" | "SURFACE" | "EXTRUDEDSURFACE" | "PLANESURFACE" | "LOFTEDSURFACE" | "REVOLVEDSURFACE" | "SWEPTSURFACE" => {
            let mut lines: Vec<String> = Vec::new();
            for (c, v) in &r.pairs {
                match c {
                    1 => lines.push(v.clone()),
                    3 => {
                        if let Some(l) = lines.last_mut() {
                            l.push_str(v);
                        }
                    }
                    _ => {}
                }
            }
            let sab = r.get(5).and_then(|h| ctx.solids.get(&h.to_uppercase()));
            match crate::acis::to_mesh(&lines, sab.map(|v| v.as_slice())) {
                Some((Geometry::Mesh { v, faces }, lost)) => {
                    ctx.out.curved_faces += lost;
                    emit_mesh(ctx, xf, v, faces, &layer, color);
                }
                _ => *ctx.out.skipped.entry(format!("{} sin caras legibles", r.kind)).or_insert(0) += 1,
            }
        }
        "IMAGE" => {
            let path = r.get(340).and_then(|h| ctx.images.get(&h.to_uppercase())).cloned().unwrap_or_default();
            let (a, b) = (p3(11).xy().scale(r.f(13)), p3(12).xy().scale(r.f(23)));
            let o = P2::new(r.f(10), r.f(20));
            if path.is_empty() || a.cross(b).abs() < 1e-18 {
                *ctx.out.skipped.entry("IMAGE sin archivo".into()).or_insert(0) += 1;
                return;
            }
            let q = xf.p(o);
            emit(ctx, Geometry::Image { path, p: q, u: xf.p(o.add(a)).sub(q), v: xf.p(o.add(b)).sub(q) }, &layer, color);
        }
        "ACAD_PROXY_ENTITY" => ctx.out.proxies += 1,
        "SEQEND" | "VERTEX" | "VIEWPORT" | "ENDBLK" => {}
        other => {
            if other.starts_with("AECC_") || other.starts_with("AEC_") {
                ctx.out.proxies += 1;
            } else {
                *ctx.out.skipped.entry(other.to_string()).or_insert(0) += 1;
            }
        }
    }
}

fn emit_mesh(ctx: &mut Ctx, xf: &Xf, v: Vec<P3>, mut faces: Vec<Vec<u32>>, layer: &str, color: Option<u8>) {
    for f in &mut faces {
        f.dedup();
        if f.len() > 1 && f.first() == f.last() {
            f.pop();
        }
    }
    faces.retain(|f| f.len() >= 3);
    if !faces.is_empty() {
        emit(ctx, Geometry::Mesh { v: v.into_iter().map(|p| xf.p3(p)).collect(), faces }, layer, color);
    }
}

/// Une las caras separadas solo por aristas invisibles: así una cara de muchos lados, que en el DXF viene en
/// triángulos, vuelve a ser una y no se ven sus diagonales.
fn join_hidden(faces: Vec<Vec<u32>>, hidden: &[(u32, u32)]) -> Vec<Vec<u32>> {
    if hidden.is_empty() {
        return faces;
    }
    let hid: std::collections::HashSet<(u32, u32)> = hidden.iter().flat_map(|(a, b)| [(*a, *b), (*b, *a)]).collect();
    let mut owner: HashMap<(u32, u32), usize> = HashMap::new();
    let mut root: Vec<usize> = (0..faces.len()).collect();
    fn find(r: &mut [usize], mut i: usize) -> usize {
        while r[i] != i {
            r[i] = r[r[i]];
            i = r[i];
        }
        i
    }
    let sides = |f: &[u32]| (0..f.len()).map(|i| (f[i], f[(i + 1) % f.len()])).collect::<Vec<_>>();
    for (i, f) in faces.iter().enumerate() {
        for (a, b) in sides(f).into_iter().filter(|e| hid.contains(e)) {
            owner.insert((a, b), i);
            if let Some(j) = owner.get(&(b, a)).copied() {
                let (x, y) = (find(&mut root, i), find(&mut root, j));
                root[x] = y;
            }
        }
    }
    let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for i in 0..faces.len() {
        groups.entry(find(&mut root, i)).or_default().push(i);
    }
    let mut out = Vec::new();
    for g in groups.into_values() {
        if g.len() > 1 {
            // contorno: los lados que no se repiten al revés dentro del grupo
            let all: std::collections::HashSet<(u32, u32)> = g.iter().flat_map(|i| sides(&faces[*i])).collect();
            let rim: HashMap<u32, u32> = all.iter().filter(|e| !all.contains(&(e.1, e.0))).copied().collect();
            let n = all.iter().filter(|e| !all.contains(&(e.1, e.0))).count();
            let first = faces[g[0]].iter().copied().find(|v| rim.contains_key(v));
            if let Some(f0) = first {
                let mut ring = vec![f0];
                while let Some(nx) = rim.get(ring.last().unwrap()).copied().filter(|x| *x != f0 && ring.len() <= n) {
                    ring.push(nx);
                }
                if ring.len() == n {
                    out.push(ring);
                    continue;
                }
            }
        }
        out.extend(g.into_iter().map(|i| faces[i].clone()));
    }
    out
}

/// Coloca un INSERT (o su matriz de filas y columnas) como objetos «bloque» con sus atributos.
fn insert_objects(ctx: &mut Ctx, r: &Rec, xf: &Xf, def: Arc<BlockDef>, layer: &str, color: Option<u8>) {
    let rot = r.f(50).to_radians();
    let atts: Vec<Attrib> = r.attribs.iter().filter_map(|a| {
        let a = Rec { kind: "ATTRIB".into(), pairs: a.clone(), ..Default::default() };
        let text = decode_special(a.get(1).unwrap_or(""));
        let o = a.ocs(a.f(30)).map(|o| o.then_parent(&Xf::id())).unwrap_or(Xf::id());
        // el atributo viene en coordenadas del dibujo, no del bloque; xf ya trae el sistema del INSERT
        let base = if r.ocs(0.0).is_some() { *xf } else { o.then_parent(xf) };
        let (p, h, ar) = text_place(&a, &text);
        (a.i(70) & 1 == 0).then(|| Attrib { tag: a.get(2).unwrap_or("").into(), text, p: base.p(p), h: h * base.c.hypot(base.d), rot: base.dir(ar) })
    }).collect();
    let (cols, rows) = (r.i(70).clamp(1, 1000), r.i(71).clamp(1, 1000));
    for ci in 0..cols {
        for ri in 0..rows {
            let off = P2::new(r.f(44) * ci as f64, r.f(45) * ri as f64).rotate(rot);
            let mut i = Insert { name: def.name.clone(), p: P2::new(r.f(10) + off.x, r.f(20) + off.y), sx: r.fo(41, 1.0), sy: r.fo(42, 1.0), sz: r.fo(43, 1.0), rot, attribs: vec![], def: Some(def.clone()) };
            // escala cero: AutoCAD la trata como 1
            for s in [&mut i.sx, &mut i.sy, &mut i.sz] {
                if *s == 0.0 {
                    *s = 1.0;
                }
            }
            let e = Entity { z: r.f(30), ..Entity::new(0, layer, color, Geometry::Insert(Box::new(i))) }.affine(xf);
            let Geometry::Insert(mut i) = e.geom else { return };
            if (ci, ri) == (0, 0) {
                i.attribs = atts.clone();
            }
            ctx.z = e.z;
            emit(ctx, Geometry::Insert(i), layer, color);
        }
    }
}

/// Renglones de texto con alineación horizontal (0 izq, 1 centro, 2 der) y vertical (0 arriba, 1 medio, 2 abajo).
#[allow(clippy::too_many_arguments)]
fn emit_lines(ctx: &mut Ctx, xf: &Xf, lines: &[String], base: P2, h: f64, rot: f64, att: (i64, i64), layer: &str, color: Option<u8>) {
    let (right, down) = (P2::new(rot.cos(), rot.sin()), P2::new(rot.sin(), -rot.cos()));
    let total = h + 1.6 * h * lines.len().saturating_sub(1) as f64;
    let top = match att.1 {
        1 => -total / 2.0,
        2 => -total,
        _ => 0.0,
    };
    for (i, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let dx = -text_w(line, h) * att.0 as f64 / 2.0;
        let p = base.add(down.scale(top + h * (1.0 + 1.6 * i as f64))).add(right.scale(dx));
        emit(ctx, Geometry::Text { p: xf.p(p), h: h * xf.c.hypot(xf.d), rot: xf.dir(rot), text: line.clone() }, layer, color);
    }
}

/// Línea de directriz con flecha en el primer punto.
fn arrow(ctx: &mut Ctx, xf: &Xf, v: &[P2], size: f64, layer: &str, color: Option<u8>) {
    if v.len() < 2 {
        return;
    }
    let pts: Vec<P2> = v.iter().map(|p| xf.p(*p)).collect();
    let d = pts[1].sub(pts[0]).norm();
    let s = (size * xf.scale()).min(pts[0].dist(pts[1]) * 0.5);
    let b = pts[0].add(d.scale(s));
    let n = d.perp().scale(s / 6.0);
    if s > 0.0 {
        emit(ctx, Geometry::Hatch { loops: vec![vec![pts[0], b.add(n), b.sub(n)]], solid: true, angle: 0.0, spacing: 1.0, cross: false }, layer, color);
    }
    emit(ctx, Geometry::Polyline { pts, closed: false, elevation: 0.0 }, layer, color);
}

/// Contornos y patrón de un HATCH: (contornos, sólido, ángulo, separación, cruzado).
fn read_hatch(p: &Pairs) -> (Vec<Vec<P2>>, bool, f64, f64, bool) {
    use std::f64::consts::TAU;
    let num = |i: usize| p.get(i).and_then(|x| x.1.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0);
    let find = |from: usize, code: i32| (from..p.len()).find(|i| p[*i].0 == code);
    let solid = find(0, 70).map(|i| num(i) as i64 == 1).unwrap_or(true);
    let mut loops: Vec<Vec<P2>> = Vec::new();
    let Some(mut i) = find(0, 91) else { return (loops, solid, 0.0, 1.0, false) };
    let n_loops = num(i) as usize;
    i += 1;
    for _ in 0..n_loops.min(100_000) {
        let Some(j) = find(i, 92) else { break };
        let flags = num(j) as i64;
        i = j + 1;
        if flags & 2 != 0 {
            let Some(j) = find(i, 93) else { break };
            let closed = (i..j).any(|k| p[k].0 == 73 && num(k) != 0.0) || !(i..j).any(|k| p[k].0 == 73);
            let n = num(j) as usize;
            i = j + 1;
            let mut v: Vec<(P2, f64)> = Vec::new();
            while i < p.len() && matches!(p[i].0, 10 | 20 | 42) {
                match p[i].0 {
                    10 if v.len() < n => v.push((P2::new(num(i), 0.0), 0.0)),
                    20 => {
                        if let Some(l) = v.last_mut() {
                            l.0.y = num(i);
                        }
                    }
                    42 => {
                        if let Some(l) = v.last_mut() {
                            l.1 = num(i);
                        }
                    }
                    _ => break,
                }
                i += 1;
            }
            loops.push(expand_bulges(&v, closed));
        } else {
            let Some(j) = find(i, 93) else { break };
            let n = num(j) as usize;
            i = j + 1;
            let mut pts: Vec<P2> = Vec::new();
            for _ in 0..n.min(1_000_000) {
                if i >= p.len() || p[i].0 != 72 {
                    break;
                }
                let kind = num(i) as i64;
                // los datos del borde llegan hasta el siguiente 72, o hasta el 97 que cierra el contorno
                let mut e = i + 1;
                while e < p.len() && !matches!(p[e].0, 72 | 92 | 97 | 75) {
                    e += 1;
                }
                let g = |c: i32| (i + 1..e).find(|k| p[*k].0 == c).map(&num).unwrap_or(0.0);
                let ccw = g(73) != 0.0;
                let sweep = |a0: f64, a1: f64| {
                    let (a0, mut a1) = if ccw { (a0, a1) } else { (-a0, -a1) };
                    let s = if ccw { 1.0 } else { -1.0 };
                    while (a1 - a0) * s <= 1e-9 {
                        a1 += s * TAU;
                    }
                    (a0, a1)
                };
                match kind {
                    1 => pts.extend([P2::new(g(10), g(20)), P2::new(g(11), g(21))]),
                    2 => {
                        let (c, r) = (P2::new(g(10), g(20)), g(40));
                        let (a0, a1) = sweep(g(50).to_radians(), g(51).to_radians());
                        let m = (((a1 - a0).abs() / 0.13).ceil() as usize).max(2);
                        pts.extend((0..=m).map(|k| {
                            let a = a0 + (a1 - a0) * k as f64 / m as f64;
                            c.add(P2::new(a.cos(), a.sin()).scale(r))
                        }));
                    }
                    3 => {
                        let (c, mj, ratio) = (P2::new(g(10), g(20)), P2::new(g(11), g(21)), g(40));
                        let (a0, a1) = sweep(g(50).to_radians(), g(51).to_radians());
                        pts.extend((0..=48).map(|k| {
                            let a = a0 + (a1 - a0) * k as f64 / 48.0;
                            c.add(mj.scale(a.cos())).add(mj.perp().scale(ratio * a.sin()))
                        }));
                    }
                    4 => {
                        let sub: Pairs = p[i + 1..e].to_vec();
                        let knots: Vec<f64> = sub.iter().filter(|x| x.0 == 40).filter_map(|x| x.1.trim().parse().ok()).collect();
                        let ctrl = collect_pts(&sub, 10);
                        let n = (ctrl.len() * 6).clamp(12, 300);
                        pts.extend(bspline(&ctrl, &knots, (g(94) as usize).max(1), n).iter().map(|q| q.xy()));
                    }
                    _ => {}
                }
                i = e;
                // un borde spline trae su propio 97 (puntos de ajuste) antes del siguiente 72
                if kind == 4 && i < p.len() && p[i].0 == 97 && (i + 1..p.len()).take_while(|k| !matches!(p[*k].0, 92 | 75)).any(|k| p[k].0 == 72) {
                    while i < p.len() && p[i].0 != 72 {
                        i += 1;
                    }
                }
            }
            pts.dedup_by(|a, b| a.dist(*b) < 1e-9);
            if pts.len() > 1 && pts[0].dist(pts[pts.len() - 1]) < 1e-9 {
                pts.pop();
            }
            loops.push(pts);
        }
    }
    // líneas que definen el patrón
    let (mut angle, mut spacing, mut cross) = (0.0, 1.0, false);
    if let Some(j) = find(i, 78) {
        let mut fam: Vec<(f64, f64)> = Vec::new();
        let mut k = j + 1;
        while k < p.len() && fam.len() < 8 {
            if p[k].0 == 53 {
                let a = num(k).to_radians();
                let g = |c: i32| (k + 1..p.len()).take_while(|m| p[*m].0 != 53).find(|m| p[*m].0 == c).map(&num).unwrap_or(0.0);
                let off = P2::new(g(45), g(46));
                fam.push((a, off.dot(P2::new(-a.sin(), a.cos())).abs()));
            }
            k += 1;
        }
        fam.retain(|f| f.1 > 1e-9);
        if let Some(f) = fam.first() {
            (angle, spacing) = *f;
            cross = fam.iter().any(|g| ((g.0 - f.0).rem_euclid(std::f64::consts::PI) - std::f64::consts::FRAC_PI_2).abs() < 0.3);
        }
    }
    (loops, solid, angle, spacing, cross)
}

fn collect_pts(pairs: &Pairs, base: i32) -> Vec<P3> {
    let mut out: Vec<P3> = Vec::new();
    for (c, v) in pairs {
        let val: f64 = v.trim().parse().unwrap_or(0.0);
        if *c == base {
            out.push(P3::new(val, 0.0, 0.0));
        } else if *c == base + 10 {
            if let Some(l) = out.last_mut() {
                l.y = val;
            }
        } else if *c == base + 20 {
            if let Some(l) = out.last_mut() {
                l.z = val;
            }
        }
    }
    out
}

fn expand_bulges(verts: &[(P2, f64)], closed: bool) -> Vec<P2> {
    let mut pts = Vec::new();
    if verts.is_empty() {
        return pts;
    }
    pts.push(verts[0].0);
    let n = verts.len();
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let (p1, b) = verts[i];
        let p2 = verts[(i + 1) % n].0;
        // el tramo de cierre recto no repite el primer vértice (la polilínea ya es cerrada)
        if closed && i == n - 1 && b.abs() < 1e-9 {
            break;
        }
        pts.extend(bulge_points(p1, p2, b));
    }
    pts
}

/// Lee un DXF ASCII (R12 a 2018+), incluidos bloques, atributos, polilíneas con arcos, splines y mallas.
pub fn read_dxf(bytes: &[u8]) -> Result<DxfImport, String> {
    read_dxf_with(bytes, false)
}

/// Igual, y con `keep` las inserciones de bloque quedan como objetos en vez de abrirse.
pub fn read_dxf_with(bytes: &[u8], keep: bool) -> Result<DxfImport, String> {
    let text = from_bytes(bytes);
    if text.starts_with("AutoCAD Binary DXF") {
        return Err("DXF binario no soportado; guárdelo como DXF ASCII".into());
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut pairs: Pairs = Vec::with_capacity(lines.len() / 2);
    let mut i = 0;
    while i + 1 < lines.len() {
        let code = lines[i].trim().parse::<i32>().map_err(|_| format!("código de grupo inválido en la línea {}", i + 1))?;
        pairs.push((code, lines[i + 1].trim_end_matches('\r').to_string()));
        i += 2;
    }
    // 1) agrupar en registros por sección
    let mut out = DxfImport::default();
    let mut blocks: HashMap<String, Block> = HashMap::new();
    let mut entities: Vec<Rec> = Vec::new();
    let mut block_records: HashMap<String, String> = HashMap::new(); // handle → nombre
    let mut layout_recs: Vec<Rec> = Vec::new();
    let mut images: HashMap<String, String> = HashMap::new();
    let mut solids: HashMap<String, Vec<u8>> = HashMap::new();
    let mut section = String::new();
    let mut cur_block: Option<(String, Block)> = None;
    let mut k = 0;
    let n = pairs.len();
    while k < n {
        if pairs[k].0 != 0 {
            k += 1;
            continue;
        }
        let kind = pairs[k].1.trim().to_string();
        let mut end = k + 1;
        while end < n && pairs[end].0 != 0 {
            end += 1;
        }
        let body: Pairs = pairs[k + 1..end].to_vec();
        k = end;
        match kind.as_str() {
            "SECTION" => {
                section = body.iter().find(|p| p.0 == 2).map(|p| p.1.trim().to_string()).unwrap_or_default();
                continue;
            }
            "ENDSEC" => {
                section.clear();
                continue;
            }
            "EOF" => break,
            _ => {}
        }
        if section == "TABLES" && kind == "LAYER" {
            let rec = Rec { kind: kind.clone(), pairs: body, ..Default::default() };
            if let Some(name) = rec.get(2) {
                let col = rec.i(62);
                let mut l = Layer::new(name, (col.unsigned_abs() as u8).clamp(1, 255));
                l.on = col >= 0;
                l.frozen = rec.i(70) & 1 == 1;
                l.locked = rec.i(70) & 4 == 4;
                out.layers.push(l);
            }
            continue;
        }
        if section == "TABLES" && kind == "BLOCK_RECORD" {
            let rec = Rec { kind: kind.clone(), pairs: body, ..Default::default() };
            if let (Some(h), Some(n)) = (rec.get(5), rec.get(2)) {
                block_records.insert(h.to_uppercase(), n.to_string());
            }
            continue;
        }
        if section == "OBJECTS" && kind == "LAYOUT" {
            layout_recs.push(Rec { kind: kind.clone(), pairs: body, ..Default::default() });
            continue;
        }
        if section == "OBJECTS" && kind == "GEODATA" {
            let rec = Rec { kind: kind.clone(), pairs: body, ..Default::default() };
            // la definición viene en trozos: 303 los primeros y 301 el último
            let def: String = rec.pairs.iter().filter(|p| matches!(p.0, 301 | 303)).map(|p| p.1.as_str()).collect();
            out.geo = Some(crate::crs::GeoData { def, kind: rec.i(70), design: P2::new(rec.f(10), rec.f(20)), reference: P2::new(rec.f(11), rec.f(21)), north: P2::new(rec.fo(12, 0.0), rec.fo(22, 1.0)), scale: rec.fo(40, 1.0) });
            continue;
        }
        if section == "OBJECTS" && kind == "IMAGEDEF" {
            let rec = Rec { kind: kind.clone(), pairs: body, ..Default::default() };
            if let (Some(h), Some(p)) = (rec.get(5), rec.get(1)) {
                images.insert(h.to_uppercase(), decode_special(p));
            }
            continue;
        }
        if section == "ACDSDATA" && kind == "ACDSRECORD" {
            // sólidos en binario: 320 es el objeto dueño y cada 310 un trozo en hexadecimal
            if let Some(h) = body.iter().find(|p| p.0 == 320) {
                let mut d: Vec<u8> = Vec::new();
                for (_, v) in body.iter().filter(|p| p.0 == 310) {
                    let b = v.trim().as_bytes();
                    d.extend(b.chunks_exact(2).filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()));
                }
                if d.starts_with(b"A") {
                    solids.insert(h.1.trim().to_uppercase(), d);
                }
            }
            continue;
        }
        if section != "ENTITIES" && section != "BLOCKS" {
            continue;
        }
        if section == "BLOCKS" && kind == "BLOCK" {
            let rec = Rec { kind: kind.clone(), pairs: body, ..Default::default() };
            let name = rec.get(2).unwrap_or("").to_string();
            let path = rec.get(1).unwrap_or("").to_string();
            let xref = (rec.i(70) & 4 != 0 && !path.is_empty()).then_some(path);
            cur_block = Some((name.clone(), Block { name, base: P3::new(rec.f(10), rec.f(20), rec.f(30)), recs: vec![], xref }));
            continue;
        }
        if section == "BLOCKS" && kind == "ENDBLK" {
            if let Some((name, b)) = cur_block.take() {
                blocks.insert(name.to_uppercase(), b);
            }
            continue;
        }
        let rec = Rec { kind: kind.clone(), pairs: body, ..Default::default() };
        let target: &mut Vec<Rec> = match (&mut cur_block, section.as_str()) {
            (Some((_, b)), "BLOCKS") => &mut b.recs,
            (_, "ENTITIES") => &mut entities,
            _ => continue,
        };
        match kind.as_str() {
            "VERTEX" => {
                if let Some(last) = target.last_mut() {
                    if last.kind == "POLYLINE" {
                        last.verts.push(rec.pairs);
                    }
                }
            }
            "ATTRIB" => {
                if let Some(last) = target.last_mut() {
                    if last.kind == "INSERT" {
                        last.attribs.push(rec.pairs);
                    }
                }
            }
            "SEQEND" => {}
            _ => target.push(rec),
        }
    }
    // 2) convertir las entidades del espacio modelo (las de espacio papel, código 67 = 1, van a su presentación)
    let mut ctx = Ctx { blocks: &blocks, out: &mut out, anon: 0, text_stats: HashMap::new(), stack: vec![], z: 0.0, thick: 0.0, keep, defs: HashMap::new(), images: &images, solids: &solids };
    let mut active_paper: Vec<Rec> = Vec::new();
    for r in &entities {
        if r.i(67) == 1 {
            active_paper.push(r.clone());
            continue;
        }
        convert(&mut ctx, r, &Xf::id(), None, None, 0);
    }
    // capas de etiquetas de Civil 3D: casi todos sus textos vienen de objetos explotados (*U)
    let mut heights = Vec::new();
    for (layer, (anon, total, hs)) in &ctx.text_stats {
        if *total >= 3 && *anon as f64 >= 0.9 * *total as f64 {
            if std::env::var("COTA_DEBUG").is_ok() {
                let mut v = hs.clone();
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                eprintln!("{} n={} mediana={:.3}", layer, total, v.get(v.len() / 2).copied().unwrap_or(0.0));
            }
            ctx.out.label_layers.push(layer.clone());
            heights.extend(hs.iter().copied().filter(|h| *h > 0.0));
        }
    }
    if !heights.is_empty() {
        heights.sort_by(|a, b| a.partial_cmp(b).unwrap());
        // las etiquetas principales (percentil 90) suelen imprimirse a ~2.5 mm: de ahí la escala de exportación
        let p90 = heights[(heights.len() * 9 / 10).min(heights.len() - 1)];
        let raw = p90 * 1000.0 / 2.5;
        let std = [100.0, 200.0, 250.0, 500.0, 750.0, 1000.0, 1250.0, 1500.0, 2000.0, 2500.0, 5000.0, 10000.0];
        ctx.out.label_scale = std.iter().copied().min_by(|a, b| ((a / raw).ln().abs()).partial_cmp(&(b / raw).ln().abs()).unwrap()).unwrap();
    }
    ctx.text_stats.clear();
    ctx.keep = false;
    // 3) presentaciones
    for lr in &layout_recs {
        let name = lr.pairs.iter().filter(|p| p.0 == 1).map(|p| p.1.trim().to_string()).last().unwrap_or_default();
        if name.eq_ignore_ascii_case("Model") || name.is_empty() {
            continue;
        }
        let handle = lr.pairs.iter().filter(|p| p.0 == 330).map(|p| p.1.trim().to_uppercase()).last().unwrap_or_default();
        let Some(bname) = block_records.get(&handle).cloned() else { continue };
        let mut recs: Vec<Rec> = blocks.get(&bname.to_uppercase()).map(|b| b.recs.clone()).unwrap_or_default();
        if bname.eq_ignore_ascii_case("*Paper_Space") {
            recs.extend(active_paper.iter().cloned());
        }
        // unidades del papel: 0 = pulgadas, 1 = mm
        let unit = if lr.i(72) == 0 { 25.4 } else { 1.0 };
        let (mut pw, mut ph) = (lr.f(44), lr.f(45));
        if lr.i(73) % 2 == 1 {
            std::mem::swap(&mut pw, &mut ph);
        }
        let (ml, mb) = if lr.i(73) % 2 == 1 { (lr.f(41), lr.f(40)) } else { (lr.f(40), lr.f(41)) };
        let xf = if unit != 1.0 { Xf { a: unit, b: 0.0, c: 0.0, d: unit, e: 0.0, f: 0.0, sz: unit, oz: 0.0 } } else { Xf::id() };
        let mut lay = ImportedLayout { name, order: lr.i(71), sheet_min: P2::new(-ml, -mb), sheet_max: P2::new(pw - ml, ph - mb), ..Default::default() };
        let start = ctx.out.entities.len();
        let mut seen_vp = false;
        for r in &recs {
            if r.kind == "VIEWPORT" {
                // la primera ventana (id 1) es la hoja misma; las demás son ventanas al modelo
                let first = !seen_vp;
                seen_vp = true;
                if first || r.i(69) == 1 || r.i(68) < 0 {
                    continue;
                }
                let (w, h) = (r.f(40) * unit, r.f(41) * unit);
                if w <= 0.0 || h <= 0.0 || r.f(45) <= 0.0 {
                    continue;
                }
                let twist = r.f(51).to_radians();
                // centro de la vista en DCS (origen en el punto objetivo, girado por la torsión)
                let dcs = P2::new(r.f(12), r.f(22)).rotate(-twist);
                lay.viewports.push(PaperViewport {
                    center: P2::new(r.f(10) * unit, r.f(20) * unit),
                    w,
                    h,
                    view_center: P2::new(r.f(17) + dcs.x, r.f(27) + dcs.y),
                    view_height: r.f(45),
                    twist, show: Default::default() });
                continue;
            }
            convert(&mut ctx, r, &xf, None, None, 0);
        }
        let geoms = ctx.out.entities.split_off(start);
        let lays = ctx.out.entity_layers.split_off(start);
        ctx.out.entity_z.truncate(start);
        lay.entities = geoms.into_iter().zip(lays).map(|(g, (l, c))| (g, l, c)).collect();
        // si la hoja no tiene tamaño, usar la extensión de lo dibujado
        if pw <= 0.0 || ph <= 0.0 {
            let mut bb = crate::geom::BBox::empty();
            for (g, _, _) in &lay.entities {
                let e = Entity { id: 0, layer: String::new(), color: None, geom: g.clone(), z: 0.0, thick: 0.0 };
                bb.merge(&e.bbox());
            }
            if !bb.is_empty() {
                lay.sheet_min = bb.min;
                lay.sheet_max = bb.max;
            }
        }
        ctx.out.layouts.push(lay);
    }
    out.layouts.sort_by_key(|l| l.order);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let ents = vec![
            Entity { id: 1, layer: "EJES".into(), color: Some(1), geom: Geometry::Line { a: P3::new(0., 0., 0.), b: P3::new(10., 5., 2.) }, z: 0.0, thick: 0.0 },
            Entity { id: 2, layer: "0".into(), color: None, geom: Geometry::Polyline { pts: vec![P2::new(0., 0.), P2::new(5., 0.), P2::new(5., 5.)], closed: true, elevation: 12.5 }, z: 0.0, thick: 0.0 },
            Entity { id: 3, layer: "0".into(), color: None, geom: Geometry::Text { p: P2::new(1., 1.), h: 2.0, rot: 0.0, text: "Cañería Nº 3".into() }, z: 0.0, thick: 0.0 },
            Entity { id: 4, layer: "0".into(), color: None, geom: Geometry::Polyline3d { pts: vec![P3::new(0., 0., 1.), P3::new(1., 1., 2.)], closed: false }, z: 0.0, thick: 0.0 },
            Entity { id: 5, layer: "0".into(), color: None, geom: Geometry::Arc { c: P2::new(0., 0.), r: 3.0, a0: 0.0, a1: 1.0 }, z: 0.0, thick: 0.0 },
        ];
        let bytes = write_dxf(&crate::cad::default_layers(), &ents, &[], &[]);
        let imp = read_dxf(&bytes).unwrap();
        assert_eq!(imp.entities.len(), 5);
        assert!(imp.layers.iter().any(|l| l.name == "EJES"));
        assert_eq!(imp.entities[0], ents[0].geom);
        match &imp.entities[1] {
            Geometry::Polyline { pts, closed, elevation } => {
                assert_eq!(pts.len(), 3);
                assert!(*closed);
                assert!((elevation - 12.5).abs() < 1e-9);
            }
            g => panic!("{:?}", g),
        }
        match &imp.entities[2] {
            Geometry::Text { text, .. } => assert_eq!(text, "Cañería Nº 3"),
            g => panic!("{:?}", g),
        }
        assert!(matches!(imp.entities[3], Geometry::Polyline3d { .. }));
    }

    #[test]
    fn blocks_bulges_and_paper_space() {
        let s = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n8\n0\n2\nPOZO\n70\n0\n10\n0\n20\n0\n30\n0\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n1.0\n0\nLINE\n8\nFIJA\n10\n0\n20\n0\n11\n2\n21\n0\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\nREDES\n2\nPOZO\n10\n100\n20\n50\n41\n2\n42\n2\n50\n90\n0\nLWPOLYLINE\n8\nA\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1.0\n10\n2\n20\n0\n0\nLINE\n8\nPAPEL\n67\n1\n10\n0\n20\n0\n11\n1\n21\n1\n0\nENDSEC\n0\nEOF\n";
        let imp = read_dxf(s.as_bytes()).unwrap();
        // círculo y línea del bloque + polilínea; la línea de papel se omite
        assert_eq!(imp.entities.len(), 3, "{:?}", imp.entities);
        match &imp.entities[0] {
            Geometry::Circle { c, r } => {
                assert!((c.x - 100.0).abs() < 1e-9 && (c.y - 50.0).abs() < 1e-9 && (r - 2.0).abs() < 1e-9);
            }
            g => panic!("{:?}", g),
        }
        assert_eq!(imp.entity_layers[0].0, "REDES"); // capa 0 hereda la del INSERT
        assert_eq!(imp.entity_layers[1].0, "FIJA");
        match &imp.entities[1] {
            Geometry::Line { b, .. } => assert!((b.x - 100.0).abs() < 1e-9 && (b.y - 54.0).abs() < 1e-9, "{:?}", b), // rotado 90° y escalado ×2
            g => panic!("{:?}", g),
        }
        match &imp.entities[2] {
            Geometry::Polyline { pts, .. } => {
                // semicírculo de radio 1: el punto medio llega a y = -1 (bulge 1 = 180° antihorario)
                assert!(pts.len() > 5);
                let miny = pts.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
                assert!((miny + 1.0).abs() < 0.02, "{}", miny);
            }
            g => panic!("{:?}", g),
        }
    }

    #[test]
    fn imports_layouts_with_viewports() {
        let s = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nBLOCK_RECORD\n0\nBLOCK_RECORD\n5\n1F\n2\n*Model_Space\n0\nBLOCK_RECORD\n5\nAA\n2\n*Paper_Space\n0\nBLOCK_RECORD\n5\nBB\n2\n*Paper_Space0\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\n*Paper_Space0\n10\n0\n20\n0\n0\nLINE\n8\nCAJETIN\n10\n0\n20\n0\n11\n100\n21\n0\n0\nVIEWPORT\n8\n0\n69\n1\n0\nVIEWPORT\n8\nVP\n68\n1\n69\n2\n10\n50\n20\n40\n40\n80\n41\n60\n12\n1000\n22\n2000\n45\n600\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nM\n10\n0\n20\n0\n11\n1\n21\n1\n0\nTEXT\n8\nNOTA\n67\n1\n10\n5\n20\n5\n40\n3\n1\nHoja activa\n0\nENDSEC\n0\nSECTION\n2\nOBJECTS\n0\nLAYOUT\n1\n\n44\n420\n45\n297\n72\n1\n73\n0\n1\nPlano 1\n71\n1\n330\n1A\n330\nBB\n0\nLAYOUT\n1\n\n44\n297\n45\n210\n72\n1\n73\n0\n1\nPlano 2\n71\n2\n330\n1A\n330\nAA\n0\nLAYOUT\n1\nModel\n71\n0\n330\n1F\n0\nENDSEC\n0\nEOF\n";
        let imp = read_dxf(s.as_bytes()).unwrap();
        assert_eq!(imp.entities.len(), 1, "solo la línea del modelo");
        assert_eq!(imp.layouts.len(), 2);
        let l1 = &imp.layouts[0];
        assert_eq!(l1.name, "Plano 1");
        assert_eq!(l1.entities.len(), 1);
        assert_eq!(l1.viewports.len(), 1);
        let vp = &l1.viewports[0];
        assert!((vp.k() - 0.1).abs() < 1e-12 && (vp.scale_den() - 10000.0).abs() < 1e-6);
        assert!(vp.to_paper(P2::new(1000.0, 2000.0)).dist(P2::new(50.0, 40.0)) < 1e-9);
        assert!((l1.sheet_max.x - 420.0).abs() < 1e-9);
        let l2 = &imp.layouts[1];
        assert_eq!(l2.name, "Plano 2");
        assert!(matches!(&l2.entities[0].0, Geometry::Text { text, .. } if text == "Hoja activa"));
    }

    #[test]
    fn reads_lwpolyline_and_mtext() {
        let s = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nA\n90\n2\n70\n0\n10\n1.0\n20\n2.0\n10\n3.0\n20\n4.0\n0\nMTEXT\n8\nB\n10\n0\n20\n0\n40\n1.5\n1\n{\\fArial|b0;Hola}\\PMundo\n0\nENDSEC\n0\nEOF\n";
        let imp = read_dxf(s.as_bytes()).unwrap();
        // el MTEXT de dos párrafos da un texto por línea
        assert_eq!(imp.entities.len(), 3);
        match (&imp.entities[1], &imp.entities[2]) {
            (Geometry::Text { text: a, .. }, Geometry::Text { text: b, .. }) => assert_eq!((a.as_str(), b.as_str()), ("Hola", "Mundo")),
            g => panic!("{:?}", g),
        }
    }
}
