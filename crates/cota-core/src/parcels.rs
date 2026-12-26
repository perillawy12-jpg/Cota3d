//! Lotes: cuadro de linderos, rótulo de área y división por área.
use crate::cad::Geometry;
use crate::geom::{azimuth, bearing_text, polygon_area, P2};

fn clean(ring: &[P2]) -> Vec<P2> {
    let mut v = ring.to_vec();
    v.dedup_by(|a, b| a.dist(*b) < 1e-6);
    if v.len() > 1 && v[0].dist(v[v.len() - 1]) < 1e-6 {
        v.pop();
    }
    v
}

pub struct Boundary {
    pub from: usize,
    pub to: usize,
    pub bearing: String,
    pub dist: f64,
    pub p: P2,
}

/// Linderos en sentido horario empezando por el vértice más al norte (el más occidental si hay empate).
pub fn boundaries(ring: &[P2]) -> Vec<Boundary> {
    let mut v = clean(ring);
    if v.len() < 3 {
        return vec![];
    }
    if polygon_area(&v) > 0.0 {
        v.reverse();
    }
    let s = (0..v.len()).max_by(|a, b| v[*a].y.total_cmp(&v[*b].y).then(v[*b].x.total_cmp(&v[*a].x))).unwrap();
    v.rotate_left(s);
    let n = v.len();
    (0..n).map(|i| Boundary { from: i + 1, to: (i + 1) % n + 1, bearing: bearing_text(azimuth(v[i], v[(i + 1) % n])), dist: v[i].dist(v[(i + 1) % n]), p: v[i] }).collect()
}

/// «1 ha + 2345.67 m²» o «812.40 m²».
pub fn area_text(a: f64) -> String {
    let cm = (a.abs() * 100.0).round();
    let ha = (cm / 1e6).floor();
    if ha >= 1.0 {
        format!("{:.0} ha + {:.2} m²", ha, (cm - ha * 1e6) / 100.0)
    } else {
        format!("{:.2} m²", cm / 100.0)
    }
}

pub fn report(name: &str, ring: &[P2]) -> String {
    let b = boundaries(ring);
    let per: f64 = b.iter().map(|x| x.dist).sum();
    let mut s = format!("CUADRO DE LINDEROS — {}\nVértice,Norte,Este,Lindero,Rumbo,Distancia (m)\n", name);
    for x in &b {
        s += &format!("{},{:.3},{:.3},{}-{},{},{:.3}\n", x.from, x.p.y, x.p.x, x.from, x.to, x.bearing, x.dist);
    }
    s += &format!("Área: {} · Perímetro: {:.3} m\n", area_text(polygon_area(&clean(ring))), per);
    s
}

/// Tabla genérica dibujada (líneas y textos). `o` es la esquina superior izquierda.
pub fn table(title: &str, rows: &[Vec<String>], o: P2, h: f64) -> Vec<Geometry> {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 {
        return vec![];
    }
    let cw = 0.68 * h;
    let mut w: Vec<f64> = (0..cols).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|t| t.chars().count()).max().unwrap_or(1) as f64 * cw + 1.6 * h).collect();
    let mut total: f64 = w.iter().sum();
    let tw = title.chars().count() as f64 * cw * 1.2 + 2.0 * h;
    if tw > total {
        let k = tw / total;
        w.iter_mut().for_each(|x| *x *= k);
        total = tw;
    }
    let rh = 2.0 * h;
    let nr = rows.len() as f64 + 1.0;
    let ln = |a: P2, b: P2| Geometry::Line { a: a.with_z(0.0), b: b.with_z(0.0) };
    let mut out = Vec::new();
    for i in 0..=rows.len() + 1 {
        let y = o.y - rh * i as f64;
        out.push(ln(P2::new(o.x, y), P2::new(o.x + total, y)));
    }
    let bottom = o.y - rh * nr;
    let mut x = o.x;
    for c in 0..=cols {
        let top = if c == 0 || c == cols { o.y } else { o.y - rh };
        out.push(ln(P2::new(x, top), P2::new(x, bottom)));
        if c < cols {
            x += w[c];
        }
    }
    out.push(Geometry::Text { p: P2::new(o.x + h, o.y - 1.55 * h), h: 1.2 * h, rot: 0.0, text: title.into() });
    for (i, r) in rows.iter().enumerate() {
        let mut x = o.x;
        for (c, t) in r.iter().enumerate() {
            out.push(Geometry::Text { p: P2::new(x + 0.8 * h, o.y - rh * (i as f64 + 1.0) - 1.5 * h), h, rot: 0.0, text: t.clone() });
            x += w[c];
        }
    }
    out
}

pub fn boundary_table(name: &str, ring: &[P2], o: P2, h: f64) -> Vec<Geometry> {
    let mut rows = vec![["Vértice", "Norte", "Este", "Lindero", "Rumbo", "Distancia"].map(String::from).to_vec()];
    for b in boundaries(ring) {
        rows.push(vec![b.from.to_string(), format!("{:.3}", b.p.y), format!("{:.3}", b.p.x), format!("{}-{}", b.from, b.to), b.bearing, format!("{:.2}", b.dist)]);
    }
    rows.push(vec!["Área".into(), area_text(polygon_area(&clean(ring)))]);
    table(&format!("CUADRO DE LINDEROS {}", name), &rows, o, h)
}

/// Punto interior donde rotular (centro del tramo interior más largo a media altura o cerca).
pub fn label_point(ring: &[P2]) -> P2 {
    let v = clean(ring);
    let bb = crate::geom::BBox::from_points(v.iter().copied());
    let mut best = (0.0, v.first().copied().unwrap_or_default());
    for k in 1..16 {
        let y = bb.min.y + bb.height() * (k as f64 / 16.0 + 0.003);
        let mut xs: Vec<f64> = (0..v.len()).filter_map(|i| {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            ((a.y > y) != (b.y > y)).then(|| a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y))
        }).collect();
        xs.sort_by(|a, b| a.total_cmp(b));
        // se prefiere la franja central
        let w = 1.0 - (k as f64 / 16.0 - 0.5).abs();
        for c in xs.chunks_exact(2) {
            if (c[1] - c[0]) * w > best.0 {
                best = ((c[1] - c[0]) * w, P2::new(0.5 * (c[0] + c[1]), y));
            }
        }
    }
    best.1
}

/// Divide un lote en dos: el primero tiene el área pedida. La línea divisoria es paralela a `dir` y avanza
/// desde el lado del punto `side`. Error si el corte no deja dos piezas simples.
pub fn split_by_area(ring: &[P2], dir: P2, side: P2, area: f64) -> Result<(Vec<P2>, Vec<P2>), String> {
    let v = clean(ring);
    let total = polygon_area(&v).abs();
    if !(area > 0.0 && area < total) {
        return Err(format!("El área debe estar entre 0 y {:.2} m²", total));
    }
    let o = v[0];
    let mut nrm = dir.norm().perp();
    let c = P2::new(v.iter().map(|p| p.x - o.x).sum::<f64>() / v.len() as f64 + o.x, v.iter().map(|p| p.y - o.y).sum::<f64>() / v.len() as f64 + o.y);
    if side.sub(c).dot(nrm) > 0.0 {
        nrm = nrm.scale(-1.0);
    }
    let q = |p: P2| p.sub(o).dot(nrm);
    let clip = |t: f64, keep_low: bool| -> Vec<P2> {
        let mut out: Vec<P2> = Vec::new();
        for i in 0..v.len() {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            let (qa, qb) = (q(a) - t, q(b) - t);
            let ina = if keep_low { qa <= 0.0 } else { qa >= 0.0 };
            if ina {
                out.push(a);
            }
            if (qa < 0.0 && qb > 0.0) || (qa > 0.0 && qb < 0.0) {
                out.push(a.lerp(b, qa / (qa - qb)));
            }
        }
        out.dedup_by(|a, b| a.dist(*b) < 1e-9);
        out
    };
    let (mut lo, mut hi) = v.iter().map(|p| q(*p)).fold((f64::INFINITY, f64::NEG_INFINITY), |a, x| (a.0.min(x), a.1.max(x)));
    for _ in 0..80 {
        let m = 0.5 * (lo + hi);
        if polygon_area(&clip(m, true)).abs() < area {
            lo = m;
        } else {
            hi = m;
        }
    }
    let t = 0.5 * (lo + hi);
    let crossings = (0..v.len()).filter(|i| (q(v[*i]) > t) != (q(v[(*i + 1) % v.len()]) > t)).count();
    if crossings != 2 {
        return Err("Con esa dirección la línea corta el lote en más de dos partes; pruebe otro lado de referencia".into());
    }
    Ok((clip(t, true), clip(t, false)))
}
