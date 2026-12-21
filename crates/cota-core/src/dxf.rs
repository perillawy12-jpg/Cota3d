//! Lectura y escritura DXF (ASCII). Escritura en formato R12 (AC1009), que abre cualquier versión
//! de AutoCAD/Civil 3D; lectura de R12 a 2018+ (LINE, LWPOLYLINE, POLYLINE, CIRCLE, ARC, POINT, TEXT, MTEXT, 3DFACE).
use crate::cad::{Entity, Geometry, Layer, Prim, PrimKind};
use crate::geom::{P2, P3};
use std::collections::HashMap;
use std::fmt::Write as _;

/// Convierte texto a bytes Windows-1252 (los caracteres del español son compatibles).
pub fn to_cp1252(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| {
            let u = c as u32;
            if u < 0x80 || (0xA0..=0xFF).contains(&u) {
                u as u8
            } else {
                match c {
                    '€' => 0x80,
                    '‘' => 0x91,
                    '’' => 0x92,
                    '“' => 0x93,
                    '”' => 0x94,
                    '–' => 0x96,
                    '—' => 0x97,
                    _ => b'?',
                }
            }
        })
        .collect()
}

pub fn from_bytes(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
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
    let mut ensure = |name: &str| {
        if !all_layers.iter().any(|l| l.name == name) {
            all_layers.push(Layer::new(name, 7));
        }
    };
    for e in entities {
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
        w.g(2, &l.name);
        w.g(70, if l.frozen { 1 } else { 0 });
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
    w.g(0, "SECTION");
    w.g(2, "ENTITIES");
    let color = |w: &mut W, c: Option<u8>| {
        if let Some(c) = c {
            w.g(62, c);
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
    for e in entities {
        let l = e.layer.as_str();
        match &e.geom {
            Geometry::Line { a, b } => {
                w.g(0, "LINE");
                w.g(8, l);
                color(&mut w, e.color);
                w.f(10, a.x);
                w.f(20, a.y);
                w.f(30, a.z);
                w.f(11, b.x);
                w.f(21, b.y);
                w.f(31, b.z);
            }
            Geometry::Polyline { pts, closed, elevation } => {
                let p3: Vec<P3> = pts.iter().map(|p| p.with_z(*elevation)).collect();
                polyline(&mut w, l, e.color, &p3, *closed, false);
            }
            Geometry::Polyline3d { pts, closed } => polyline(&mut w, l, e.color, pts, *closed, true),
            Geometry::Circle { c, r } => {
                w.g(0, "CIRCLE");
                w.g(8, l);
                color(&mut w, e.color);
                w.f(10, c.x);
                w.f(20, c.y);
                w.f(40, *r);
            }
            Geometry::Arc { c, r, a0, a1 } => {
                w.g(0, "ARC");
                w.g(8, l);
                color(&mut w, e.color);
                w.f(10, c.x);
                w.f(20, c.y);
                w.f(40, *r);
                w.f(50, a0.to_degrees());
                w.f(51, a1.to_degrees());
            }
            Geometry::Point { p } => {
                w.g(0, "POINT");
                w.g(8, l);
                color(&mut w, e.color);
                w.f(10, p.x);
                w.f(20, p.y);
                w.f(30, p.z);
            }
            Geometry::Text { p, h, rot, text } => {
                w.g(0, "TEXT");
                w.g(8, l);
                color(&mut w, e.color);
                w.f(10, p.x);
                w.f(20, p.y);
                w.f(40, *h);
                w.g(1, text);
                w.f(50, rot.to_degrees());
            }
            Geometry::Dim { .. } => {
                // se exporta como geometría explotada (líneas + texto)
                for pr in crate::cad::entity_prims(e, 7) {
                    write_prim(&mut w, &pr, e.color);
                }
            }
            Geometry::Face3d { pts } => {
                w.g(0, "3DFACE");
                w.g(8, l);
                color(&mut w, e.color);
                for (i, p) in pts.iter().enumerate() {
                    w.f(10 + i as i32, p.x);
                    w.f(20 + i as i32, p.y);
                    w.f(30 + i as i32, p.z);
                }
            }
        }
    }
    for p in civil {
        let c = Some(nearest_aci(p.color));
        write_prim(&mut w, p, c);
    }
    for (layer, t) in faces {
        w.g(0, "3DFACE");
        w.g(8, layer);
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

fn write_prim(w: &mut W, p: &Prim, col: Option<u8>) {
    let l = p.layer.as_str();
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
            w.f(30, 0.0);
            w.f(40, *h);
            w.g(1, s);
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
        PrimKind::Tri { .. } => {}
    }
}

#[derive(Debug, Default)]
pub struct DxfImport {
    pub layers: Vec<Layer>,
    pub entities: Vec<Geometry>,
    pub entity_layers: Vec<(String, Option<u8>)>,
    pub skipped: HashMap<String, usize>,
}

fn strip_mtext(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('P') | Some('p') => out.push('\n'),
                Some('~') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                Some(_) => {
                    // código de formato hasta ';'
                    for d in chars.by_ref() {
                        if d == ';' {
                            break;
                        }
                    }
                }
                None => {}
            },
            '{' | '}' => {}
            _ => out.push(c),
        }
    }
    out
}

/// Lee un DXF ASCII.
pub fn read_dxf(bytes: &[u8]) -> Result<DxfImport, String> {
    let text = from_bytes(bytes);
    if text.starts_with("AutoCAD Binary DXF") {
        return Err("DXF binario no soportado; guárdelo como DXF ASCII".into());
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut pairs: Vec<(i32, String)> = Vec::with_capacity(lines.len() / 2);
    let mut i = 0;
    while i + 1 < lines.len() {
        let code = lines[i].trim().parse::<i32>().map_err(|_| format!("código de grupo inválido en la línea {}", i + 1))?;
        pairs.push((code, lines[i + 1].trim_end_matches('\r').to_string()));
        i += 2;
    }
    let mut out = DxfImport::default();
    let mut section = String::new();
    let mut k = 0;
    let n = pairs.len();
    let fnum = |s: &str| s.trim().parse::<f64>().unwrap_or(0.0);
    while k < n {
        let (c, v) = (&pairs[k].0, pairs[k].1.trim().to_string());
        if *c == 0 && v == "SECTION" {
            if k + 1 < n && pairs[k + 1].0 == 2 {
                section = pairs[k + 1].1.trim().to_string();
            }
            k += 2;
            continue;
        }
        if *c == 0 && v == "ENDSEC" {
            section.clear();
            k += 1;
            continue;
        }
        if *c != 0 {
            k += 1;
            continue;
        }
        // registro: desde k hasta el siguiente código 0
        let mut end = k + 1;
        while end < n && pairs[end].0 != 0 {
            end += 1;
        }
        let rec = &pairs[k + 1..end];
        let get = |code: i32| rec.iter().find(|p| p.0 == code).map(|p| p.1.trim().to_string());
        let getf = |code: i32| get(code).map(|s| fnum(&s)).unwrap_or(0.0);
        let layer = get(8).unwrap_or_else(|| "0".into());
        let color = get(62).and_then(|s| s.trim().parse::<i32>().ok()).filter(|c| *c > 0 && *c < 256).map(|c| c as u8);
        if section == "TABLES" && v == "LAYER" {
            if let Some(name) = get(2) {
                let col = get(62).and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(7);
                let mut l = Layer::new(&name, col.unsigned_abs().clamp(1, 255) as u8);
                l.on = col >= 0;
                l.frozen = get(70).map(|s| fnum(&s) as i32 & 1 == 1).unwrap_or(false);
                out.layers.push(l);
            }
            k = end;
            continue;
        }
        if section != "ENTITIES" {
            k = end;
            continue;
        }
        let mut push = |g: Geometry| {
            out.entities.push(g);
            out.entity_layers.push((layer.clone(), color));
        };
        match v.as_str() {
            "LINE" => push(Geometry::Line { a: P3::new(getf(10), getf(20), getf(30)), b: P3::new(getf(11), getf(21), getf(31)) }),
            "POINT" => push(Geometry::Point { p: P3::new(getf(10), getf(20), getf(30)) }),
            "CIRCLE" => push(Geometry::Circle { c: P2::new(getf(10), getf(20)), r: getf(40) }),
            "ARC" => push(Geometry::Arc { c: P2::new(getf(10), getf(20)), r: getf(40), a0: getf(50).to_radians(), a1: getf(51).to_radians() }),
            "TEXT" => {
                let al = get(72).map(|s| fnum(&s) as i32).unwrap_or(0);
                let p = if al != 0 && get(11).is_some() { P2::new(getf(11), getf(21)) } else { P2::new(getf(10), getf(20)) };
                push(Geometry::Text { p, h: getf(40).max(0.01), rot: getf(50).to_radians(), text: get(1).unwrap_or_default() })
            }
            "MTEXT" => {
                let mut t = String::new();
                for p in rec.iter().filter(|p| p.0 == 3 || p.0 == 1) {
                    t += &p.1;
                }
                let rot = if get(50).is_some() { getf(50).to_radians() } else { getf(21).atan2(getf(11)) };
                let s = strip_mtext(&t);
                let first = s.lines().next().unwrap_or("").to_string();
                push(Geometry::Text { p: P2::new(getf(10), getf(20)), h: getf(40).max(0.01), rot, text: first })
            }
            "LWPOLYLINE" => {
                let xs: Vec<f64> = rec.iter().filter(|p| p.0 == 10).map(|p| fnum(&p.1)).collect();
                let ys: Vec<f64> = rec.iter().filter(|p| p.0 == 20).map(|p| fnum(&p.1)).collect();
                let flags = get(70).map(|s| fnum(&s) as i32).unwrap_or(0);
                let pts: Vec<P2> = xs.iter().zip(ys.iter()).map(|(x, y)| P2::new(*x, *y)).collect();
                push(Geometry::Polyline { pts, closed: flags & 1 == 1, elevation: getf(38) })
            }
            "3DFACE" => push(Geometry::Face3d {
                pts: [
                    P3::new(getf(10), getf(20), getf(30)),
                    P3::new(getf(11), getf(21), getf(31)),
                    P3::new(getf(12), getf(22), getf(32)),
                    P3::new(getf(13), getf(23), getf(33)),
                ],
            }),
            "POLYLINE" => {
                let flags = get(70).map(|s| fnum(&s) as i32).unwrap_or(0);
                let elev = getf(30);
                let mut verts = Vec::new();
                let mut j = end;
                while j < n {
                    if pairs[j].0 == 0 && pairs[j].1.trim() == "VERTEX" {
                        let mut e2 = j + 1;
                        while e2 < n && pairs[e2].0 != 0 {
                            e2 += 1;
                        }
                        let vr = &pairs[j + 1..e2];
                        let vg = |code: i32| vr.iter().find(|p| p.0 == code).map(|p| fnum(&p.1)).unwrap_or(0.0);
                        let vflags = vr.iter().find(|p| p.0 == 70).map(|p| fnum(&p.1) as i32).unwrap_or(0);
                        if vflags & 128 == 0 || vflags & 64 != 0 {
                            verts.push(P3::new(vg(10), vg(20), vg(30)));
                        }
                        j = e2;
                    } else if pairs[j].0 == 0 && pairs[j].1.trim() == "SEQEND" {
                        j += 1;
                        while j < n && pairs[j].0 != 0 {
                            j += 1;
                        }
                        break;
                    } else {
                        break;
                    }
                }
                if flags & 64 != 0 || flags & 16 != 0 {
                    *out.skipped.entry("POLYLINE (malla)".into()).or_insert(0) += 1;
                } else if flags & 8 != 0 {
                    push(Geometry::Polyline3d { pts: verts, closed: flags & 1 == 1 });
                } else {
                    push(Geometry::Polyline { pts: verts.iter().map(|p| p.xy()).collect(), closed: flags & 1 == 1, elevation: if verts.is_empty() { elev } else { verts[0].z.max(elev) } });
                }
                k = j;
                continue;
            }
            "SEQEND" | "VERTEX" => {}
            other => {
                *out.skipped.entry(other.to_string()).or_insert(0) += 1;
            }
        }
        k = end;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let ents = vec![
            Entity { id: 1, layer: "EJES".into(), color: Some(1), geom: Geometry::Line { a: P3::new(0., 0., 0.), b: P3::new(10., 5., 2.) } },
            Entity { id: 2, layer: "0".into(), color: None, geom: Geometry::Polyline { pts: vec![P2::new(0., 0.), P2::new(5., 0.), P2::new(5., 5.)], closed: true, elevation: 12.5 } },
            Entity { id: 3, layer: "0".into(), color: None, geom: Geometry::Text { p: P2::new(1., 1.), h: 2.0, rot: 0.0, text: "Cañería Nº 3".into() } },
            Entity { id: 4, layer: "0".into(), color: None, geom: Geometry::Polyline3d { pts: vec![P3::new(0., 0., 1.), P3::new(1., 1., 2.)], closed: false } },
            Entity { id: 5, layer: "0".into(), color: None, geom: Geometry::Arc { c: P2::new(0., 0.), r: 3.0, a0: 0.0, a1: 1.0 } },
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
    fn reads_lwpolyline_and_mtext() {
        let s = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nA\n90\n2\n70\n0\n10\n1.0\n20\n2.0\n10\n3.0\n20\n4.0\n0\nMTEXT\n8\nB\n10\n0\n20\n0\n40\n1.5\n1\n{\\fArial|b0;Hola}\\PMundo\n0\nENDSEC\n0\nEOF\n";
        let imp = read_dxf(s.as_bytes()).unwrap();
        assert_eq!(imp.entities.len(), 2);
        match &imp.entities[1] {
            Geometry::Text { text, .. } => assert_eq!(text, "Hola"),
            g => panic!("{:?}", g),
        }
    }
}
