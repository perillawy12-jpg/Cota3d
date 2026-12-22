//! Lectura y escritura DXF (ASCII). Escritura en formato R12 (AC1009), que abre cualquier versión
//! de AutoCAD/Civil 3D; lectura de R12 a 2018+ (LINE, LWPOLYLINE, POLYLINE, CIRCLE, ARC, POINT, TEXT, MTEXT, 3DFACE).
use crate::cad::{Entity, Geometry, Layer, PaperViewport, Prim, PrimKind};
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
    /// Objetos de Civil 3D u otras aplicaciones que vienen como proxies (sin geometría legible).
    pub proxies: usize,
    pub blocks_expanded: usize,
    /// Presentaciones (espacio papel) con sus entidades y ventanas.
    pub layouts: Vec<ImportedLayout>,
    /// Capas con etiquetas de Civil 3D explotadas y la escala de anotación inferida.
    pub label_layers: Vec<String>,
    pub label_scale: f64,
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
        self.get(code).and_then(|s| s.parse().ok()).unwrap_or(0.0)
    }
    fn fo(&self, code: i32, def: f64) -> f64 {
        self.get(code).and_then(|s| s.parse().ok()).unwrap_or(def)
    }
    fn i(&self, code: i32) -> i64 {
        self.get(code).and_then(|s| s.parse::<f64>().ok()).map(|v| v as i64).unwrap_or(0)
    }
}

fn pf(p: &Pairs, code: i32) -> f64 {
    p.iter().find(|x| x.0 == code).and_then(|x| x.1.trim().parse().ok()).unwrap_or(0.0)
}

struct Block {
    base: P3,
    recs: Vec<Rec>,
}

/// Transformación afín 2D (más escala y desplazamiento en Z) de una inserción de bloque.
#[derive(Clone, Copy, Debug)]
struct Xf {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
    sz: f64,
    oz: f64,
}

impl Xf {
    fn id() -> Self {
        Xf { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0, sz: 1.0, oz: 0.0 }
    }
    fn p(&self, q: P2) -> P2 {
        P2::new(self.a * q.x + self.c * q.y + self.e, self.b * q.x + self.d * q.y + self.f)
    }
    fn p3(&self, q: P3) -> P3 {
        let r = self.p(q.xy());
        P3::new(r.x, r.y, q.z * self.sz + self.oz)
    }
    fn det(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }
    fn scale(&self) -> f64 {
        self.det().abs().sqrt()
    }
    fn rot(&self) -> f64 {
        self.b.atan2(self.a)
    }
    fn uniform(&self) -> bool {
        let sx = self.a.hypot(self.b);
        let sy = self.c.hypot(self.d);
        (sx - sy).abs() < 1e-9 * sx.max(1.0) && self.det() > 0.0
    }
    /// self ∘ o (primero o, luego self)
    fn then_parent(&self, parent: &Xf) -> Xf {
        Xf {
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
    fn insert(ins: P3, base: P3, sx: f64, sy: f64, sz: f64, rot: f64) -> Xf {
        let (s, c) = rot.sin_cos();
        let (a, b, cc, d) = (c * sx, s * sx, -s * sy, c * sy);
        Xf { a, b, c: cc, d, e: ins.x - (a * base.x + cc * base.y), f: ins.y - (b * base.x + d * base.y), sz, oz: ins.z - sz * base.z }
    }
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
    }
}

/// Convierte un registro en entidades, aplicando la transformación del bloque que lo contiene.
fn convert(ctx: &mut Ctx, r: &Rec, xf: &Xf, parent_layer: Option<&str>, parent_color: Option<u8>, depth: usize) {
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
                emit(ctx, Geometry::Arc { c: xf.p(c), r: rad * xf.scale(), a0: a0 + xf.rot(), a1: a1 + xf.rot() }, &layer, color);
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
            let minor = m.perp().scale(ratio);
            let n = 72;
            let pts: Vec<P2> = (0..=n).map(|k| {
                let t = t0 + (t1 - t0) * k as f64 / n as f64;
                c.add(m.scale(t.cos())).add(minor.scale(t.sin()))
            }).collect();
            let closed = (t1 - t0 - std::f64::consts::TAU).abs() < 1e-6;
            poly(ctx, pts, closed, r.f(30));
        }
        "TEXT" | "ATTRIB" | "ATTDEF" => {
            if r.kind == "ATTDEF" || (r.kind == "ATTRIB" && r.i(70) & 1 == 1) {
                return;
            }
            let al = r.i(72) != 0 || r.i(73) != 0;
            let p = if al && r.get(11).is_some() { P2::new(r.f(11), r.f(21)) } else { P2::new(r.f(10), r.f(20)) };
            let text = r.get(1).unwrap_or("").replace("%%c", "Ø").replace("%%C", "Ø").replace("%%d", "°").replace("%%D", "°").replace("%%p", "±");
            if !text.trim().is_empty() {
                let h = r.fo(40, 1.0).max(0.001) * xf.c.hypot(xf.d);
                emit(ctx, Geometry::Text { p: xf.p(p), h, rot: r.f(50).to_radians() + xf.rot(), text }, &layer, color);
            }
        }
        "MTEXT" => {
            let mut t = String::new();
            for p in r.pairs.iter().filter(|p| p.0 == 3) {
                t += &p.1;
            }
            if let Some(last) = r.get(1) {
                t += last;
            }
            let rot = if r.get(50).is_some() { r.f(50).to_radians() } else if r.get(11).is_some() { r.f(21).atan2(r.f(11)) } else { 0.0 };
            let h = r.fo(40, 1.0).max(0.001);
            let base = P2::new(r.f(10), r.f(20));
            let down = P2::new(rot.sin(), -rot.cos());
            for (i, line) in strip_mtext(&t).lines().enumerate().take(200) {
                if line.trim().is_empty() {
                    continue;
                }
                let p = base.add(down.scale(h * (1.0 + 1.6 * i as f64)));
                emit(ctx, Geometry::Text { p: xf.p(p), h: h * xf.c.hypot(xf.d), rot: rot + xf.rot(), text: line.to_string() }, &layer, color);
            }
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
                for f in r.verts.iter().filter(|v| (pf(v, 70) as i64) & 128 != 0 && (pf(v, 70) as i64) & 64 == 0) {
                    let idx: Vec<usize> = [71, 72, 73, 74].iter().map(|c| pf(f, *c).abs() as usize).filter(|i| *i > 0 && *i <= vs.len()).collect();
                    if idx.len() >= 3 {
                        let q = [vs[idx[0] - 1], vs[idx[1] - 1], vs[idx[2] - 1], vs[*idx.get(3).unwrap_or(&idx[2]) - 1]];
                        emit(ctx, Geometry::Face3d { pts: [xf.p3(q[0]), xf.p3(q[1]), xf.p3(q[2]), xf.p3(q[3])] }, &layer, color);
                    }
                }
                return;
            }
            if flags & 16 != 0 {
                *ctx.out.skipped.entry("POLYLINE (malla poligonal)".into()).or_insert(0) += 1;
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
            let pts = if !ctrl.is_empty() && knots.len() >= ctrl.len() + deg + 1 { bspline(&ctrl, &knots, deg, (ctrl.len() * 8).clamp(16, 400)) } else { fit };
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
                // SOLID usa el orden 1-2-4-3
                poly(ctx, vec![q[0].xy(), q[1].xy(), q[3].xy(), q[2].xy()], true, q[0].z);
            }
        }
        "INSERT" | "DIMENSION" => {
            let name = r.get(2).unwrap_or("").to_string();
            let Some(blk) = ctx.blocks.get(&name) else {
                if r.kind == "INSERT" {
                    *ctx.out.skipped.entry("INSERT sin bloque".into()).or_insert(0) += 1;
                }
                return;
            };
            if depth > 16 {
                return;
            }
            let (cols, rows) = (r.i(70).max(1), r.i(71).max(1));
            let (dc, dr) = (r.f(44), r.f(45));
            for ci in 0..cols.min(100) {
                for ri in 0..rows.min(100) {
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
                    let anon = name.starts_with("AecObjExplode");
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
            for a in &r.attribs {
                let ar = Rec { kind: "ATTRIB".into(), pairs: a.clone(), ..Default::default() };
                convert(ctx, &ar, xf, Some(&layer), color, depth + 1);
            }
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
        if section != "ENTITIES" && section != "BLOCKS" {
            continue;
        }
        if section == "BLOCKS" && kind == "BLOCK" {
            let rec = Rec { kind: kind.clone(), pairs: body, ..Default::default() };
            let name = rec.get(2).unwrap_or("").to_string();
            cur_block = Some((name, Block { base: P3::new(rec.f(10), rec.f(20), rec.f(30)), recs: vec![] }));
            continue;
        }
        if section == "BLOCKS" && kind == "ENDBLK" {
            if let Some((name, b)) = cur_block.take() {
                blocks.insert(name, b);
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
    let mut ctx = Ctx { blocks: &blocks, out: &mut out, anon: 0, text_stats: HashMap::new() };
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
    // 3) presentaciones
    for lr in &layout_recs {
        let name = lr.pairs.iter().filter(|p| p.0 == 1).map(|p| p.1.trim().to_string()).last().unwrap_or_default();
        if name.eq_ignore_ascii_case("Model") || name.is_empty() {
            continue;
        }
        let handle = lr.pairs.iter().filter(|p| p.0 == 330).map(|p| p.1.trim().to_uppercase()).last().unwrap_or_default();
        let Some(bname) = block_records.get(&handle).cloned() else { continue };
        let mut recs: Vec<Rec> = blocks.get(&bname).map(|b| b.recs.clone()).unwrap_or_default();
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
                    twist,
                });
                continue;
            }
            convert(&mut ctx, r, &xf, None, None, 0);
        }
        let geoms = ctx.out.entities.split_off(start);
        let lays = ctx.out.entity_layers.split_off(start);
        lay.entities = geoms.into_iter().zip(lays).map(|(g, (l, c))| (g, l, c)).collect();
        // si la hoja no tiene tamaño, usar la extensión de lo dibujado
        if pw <= 0.0 || ph <= 0.0 {
            let mut bb = crate::geom::BBox::empty();
            for (g, _, _) in &lay.entities {
                let e = Entity { id: 0, layer: String::new(), color: None, geom: g.clone() };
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
