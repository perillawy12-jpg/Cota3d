//! Edición de geometría CAD: desfase, recortar, alargar, empalme, partir, unir, descomponer,
//! rectángulo y polígono (equivalentes a OFFSET, TRIM, EXTEND, FILLET, BREAK, JOIN, EXPLODE,
//! RECTANG y POLYGON de AutoCAD).
use crate::cad::{arc_points, Geometry};
use crate::geom::{seg_intersect, P2, P3};
use std::f64::consts::{PI, TAU};

/// Curva suave (spline cúbica natural, o periódica si es cerrada) que pasa por todos los puntos.
pub fn spline_through(p: &[P3], closed: bool, per_seg: usize) -> Vec<P3> {
    let mut v: Vec<P3> = p.to_vec();
    v.dedup_by(|a, b| a.dist(*b) < 1e-9);
    if v.len() < 3 {
        return v;
    }
    let real = v.len();
    if closed {
        // periódica: se resuelve con el lazo repetido y se toma la vuelta del medio
        if v[0].dist(v[real - 1]) < 1e-9 {
            v.pop();
        }
        let base = v.clone();
        v.extend(base.iter().copied());
        v.extend(base.iter().copied());
        v.push(base[0]);
    }
    let n = v.len();
    let mut t = vec![0.0; n];
    for i in 1..n {
        t[i] = t[i - 1] + v[i].dist(v[i - 1]).max(1e-12);
    }
    let solve = |f: &dyn Fn(usize) -> f64| -> Vec<f64> {
        // segundas derivadas (Thomas)
        let (mut m, mut c, mut d) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
        for i in 1..n - 1 {
            let (h0, h1) = (t[i] - t[i - 1], t[i + 1] - t[i]);
            let r = 6.0 * ((f(i + 1) - f(i)) / h1 - (f(i) - f(i - 1)) / h0);
            let den = 2.0 * (h0 + h1) - h0 * c[i - 1];
            c[i] = h1 / den;
            d[i] = (r - h0 * d[i - 1]) / den;
        }
        for i in (1..n - 1).rev() {
            m[i] = d[i] - c[i] * m[i + 1];
        }
        m
    };
    let m = [solve(&|i| v[i].x), solve(&|i| v[i].y), solve(&|i| v[i].z)];
    let range = if closed { (n - 1) / 3..2 * (n - 1) / 3 } else { 0..n - 1 };
    let mut out = vec![v[range.start]];
    for i in range {
        let h = t[i + 1] - t[i];
        for k in 1..=per_seg.max(1) {
            let b = k as f64 / per_seg.max(1) as f64;
            let a = 1.0 - b;
            let e = |p0: f64, p1: f64, m: &Vec<f64>| a * p0 + b * p1 + ((a * a * a - a) * m[i] + (b * b * b - b) * m[i + 1]) * h * h / 6.0;
            out.push(P3::new(e(v[i].x, v[i + 1].x, &m[0]), e(v[i].y, v[i + 1].y, &m[1]), e(v[i].z, v[i + 1].z, &m[2])));
        }
    }
    out
}

/// Vértices 2D de una geometría lineal abierta o cerrada (línea, polilínea, polilínea 3D).
fn linear_pts(g: &Geometry) -> Option<(Vec<P2>, bool)> {
    match g {
        Geometry::Line { a, b } => Some((vec![a.xy(), b.xy()], false)),
        Geometry::Polyline { pts, closed, .. } => Some((pts.clone(), *closed)),
        Geometry::Polyline3d { pts, closed } => Some((pts.iter().map(|p| p.xy()).collect(), *closed)),
        _ => None,
    }
}

fn rebuild(orig: &Geometry, pts: Vec<P2>) -> Geometry {
    match orig {
        Geometry::Line { a, b } if pts.len() == 2 => Geometry::Line { a: pts[0].with_z(a.z), b: pts[1].with_z(b.z) },
        Geometry::Polyline { elevation, .. } => Geometry::Polyline { pts, closed: false, elevation: *elevation },
        Geometry::Polyline3d { .. } => Geometry::Polyline3d { pts: pts.into_iter().map(|p| p.with_z(0.0)).collect(), closed: false },
        _ => {
            if pts.len() == 2 {
                Geometry::Line { a: pts[0].with_z(0.0), b: pts[1].with_z(0.0) }
            } else {
                Geometry::Polyline { pts, closed: false, elevation: 0.0 }
            }
        }
    }
}

/// Lado (+1 izquierda, −1 derecha) de `p` respecto a la polilínea, según el tramo más cercano.
fn side_of(pts: &[P2], p: P2) -> f64 {
    let mut best = (f64::INFINITY, 1.0);
    for w in pts.windows(2) {
        let (d, _) = crate::geom::point_seg_dist(p, w[0], w[1]);
        if d < best.0 {
            let cr = (w[1].x - w[0].x) * (p.y - w[0].y) - (w[1].y - w[0].y) * (p.x - w[0].x);
            best = (d, if cr >= 0.0 { 1.0 } else { -1.0 });
        }
    }
    best.1
}

/// DESFASE: copia paralela a distancia `d` hacia el lado donde está `side`.
pub fn offset(g: &Geometry, d: f64, side: P2) -> Option<Geometry> {
    match g {
        Geometry::Circle { c, r } => {
            let out = side.dist(*c) > *r;
            let nr = if out { r + d } else { r - d };
            (nr > 0.0).then_some(Geometry::Circle { c: *c, r: nr })
        }
        Geometry::Arc { c, r, a0, a1 } => {
            let out = side.dist(*c) > *r;
            let nr = if out { r + d } else { r - d };
            (nr > 0.0).then_some(Geometry::Arc { c: *c, r: nr, a0: *a0, a1: *a1 })
        }
        _ => {
            let (pts, closed) = linear_pts(g)?;
            let mut src = pts.clone();
            if closed {
                src.push(pts[0]);
            }
            let s = side_of(&src, side);
            let o = if closed { crate::geom::offset_ring(&pts, s * d) } else { crate::geom::offset_polyline(&pts, s * d) };
            // un desfase interior mayor que la figura la voltearía: no hay resultado válido
            if closed && crate::geom::polygon_area(&o) * crate::geom::polygon_area(&pts) <= 0.0 {
                return None;
            }
            match g {
                Geometry::Line { a, b } => Some(Geometry::Line { a: o[0].with_z(a.z), b: o[1].with_z(b.z) }),
                Geometry::Polyline { elevation, .. } => Some(Geometry::Polyline { pts: o, closed, elevation: *elevation }),
                Geometry::Polyline3d { pts: p3, .. } => Some(Geometry::Polyline3d { pts: o.iter().zip(p3.iter()).map(|(q, z)| q.with_z(z.z)).collect(), closed }),
                _ => None,
            }
        }
    }
}

/// Segmentos 2D de cualquier geometría (para usarla como arista de corte o contorno).
pub fn segments(g: &Geometry) -> Vec<(P2, P2)> {
    let mut out = Vec::new();
    let pl: Vec<Vec<P2>> = match g {
        Geometry::Circle { c, r } => vec![arc_points(*c, *r, 0.0, TAU, 96)],
        Geometry::Arc { c, r, a0, a1 } => {
            let mut e = *a1;
            while e <= *a0 {
                e += TAU;
            }
            vec![arc_points(*c, *r, *a0, e, 64)]
        }
        Geometry::Text { .. } | Geometry::Point { .. } | Geometry::Dim { .. } => vec![],
        Geometry::Hatch { loops, .. } => loops.iter().filter(|l| l.len() > 2).map(|l| l.iter().copied().chain(std::iter::once(l[0])).collect()).collect(),
        Geometry::Mesh { .. } | Geometry::Face3d { .. } => crate::cad::Entity::new(0, "0", None, g.clone()).outline(),
        Geometry::Insert(_) => {
            let mut flat = Vec::new();
            crate::cad::Entity::new(0, "0", None, g.clone()).flatten(&mut flat);
            return flat.iter().flat_map(|e| segments(&e.geom)).collect();
        }
        _ => match linear_pts(g) {
            Some((mut p, closed)) => {
                if closed && p.len() > 2 {
                    p.push(p[0]);
                }
                vec![p]
            }
            None => vec![],
        },
    };
    for p in pl {
        for w in p.windows(2) {
            out.push((w[0], w[1]));
        }
    }
    out
}

/// Parámetro acumulado (distancia a lo largo) de las intersecciones de la polilínea con los cortes.
fn cut_params(pts: &[P2], cutters: &[(P2, P2)]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let len = w[0].dist(w[1]);
        for (c, d) in cutters {
            if let Some((t, u)) = seg_intersect(w[0], w[1], *c, *d) {
                if (-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u) {
                    out.push(acc + t * len);
                }
            }
        }
        acc += len;
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    out
}

fn total_len(pts: &[P2]) -> f64 {
    pts.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// Distancia a lo largo de la polilínea del punto más cercano a `p`.
pub fn param_of(pts: &[P2], p: P2) -> f64 {
    let mut best = (f64::INFINITY, 0.0);
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let (d, t) = crate::geom::point_seg_dist(p, w[0], w[1]);
        let len = w[0].dist(w[1]);
        if d < best.0 {
            best = (d, acc + t * len);
        }
        acc += len;
    }
    best.1
}

/// Tramo de la polilínea entre dos distancias a lo largo.
pub fn sub_polyline(pts: &[P2], s0: f64, s1: f64) -> Vec<P2> {
    let mut out = Vec::new();
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let len = w[0].dist(w[1]);
        let (a, b) = (acc, acc + len);
        if b >= s0 && a <= s1 && len > 0.0 {
            let t0 = ((s0 - a) / len).clamp(0.0, 1.0);
            let t1 = ((s1 - a) / len).clamp(0.0, 1.0);
            let p0 = w[0].lerp(w[1], t0);
            let p1 = w[0].lerp(w[1], t1);
            if out.last().map(|q: &P2| q.dist(p0) > 1e-9).unwrap_or(true) {
                out.push(p0);
            }
            out.push(p1);
        }
        acc = b;
    }
    out.dedup_by(|a, b| a.dist(*b) < 1e-9);
    out
}

/// RECORTAR: quita de `g` el tramo entre cortes que contiene el punto `pick`.
/// Devuelve las piezas que quedan (vacío si se borra completo); None si no hay cortes.
pub fn trim(g: &Geometry, cutters: &[(P2, P2)], pick: P2) -> Option<Vec<Geometry>> {
    match g {
        Geometry::Circle { c, r } => {
            // cortes en ángulos; se quita el arco que contiene el pick
            let poly = arc_points(*c, *r, 0.0, TAU, 360);
            let mut angs: Vec<f64> = cut_params(&poly, cutters).iter().map(|s| s / r).collect();
            if angs.len() < 2 {
                return None;
            }
            angs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let pa = (pick.y - c.y).atan2(pick.x - c.x).rem_euclid(TAU);
            let n = angs.len();
            for i in 0..n {
                let (s, e) = (angs[i], if i + 1 < n { angs[i + 1] } else { angs[0] + TAU });
                let pa2 = if pa < s { pa + TAU } else { pa };
                if pa2 >= s && pa2 <= e {
                    // queda el arco complementario
                    return Some(vec![Geometry::Arc { c: *c, r: *r, a0: e.rem_euclid(TAU), a1: s.rem_euclid(TAU) }]);
                }
            }
            None
        }
        Geometry::Arc { c, r, a0, a1 } => {
            let mut e = *a1;
            while e <= *a0 {
                e += TAU;
            }
            let poly = arc_points(*c, *r, *a0, e, 256);
            let cuts = cut_params(&poly, cutters);
            if cuts.is_empty() {
                return None;
            }
            let span = e - a0;
            let len = span * r;
            let s = param_of(&poly, pick);
            let mut prev = 0.0;
            let mut bounds = cuts.clone();
            bounds.push(len);
            for b in bounds {
                if s >= prev && s <= b {
                    let mut out = Vec::new();
                    if prev > 1e-6 {
                        out.push(Geometry::Arc { c: *c, r: *r, a0: *a0, a1: a0 + prev / r });
                    }
                    if b < len - 1e-6 {
                        out.push(Geometry::Arc { c: *c, r: *r, a0: a0 + b / r, a1: *a1 });
                    }
                    return Some(out);
                }
                prev = b;
            }
            None
        }
        _ => {
            let (mut pts, closed) = linear_pts(g)?;
            if closed {
                pts.push(pts[0]);
            }
            let cuts = cut_params(&pts, cutters);
            let len = total_len(&pts);
            let inner: Vec<f64> = cuts.into_iter().filter(|s| *s > 1e-7 && *s < len - 1e-7).collect();
            if inner.is_empty() {
                return None;
            }
            let s = param_of(&pts, pick);
            let mut bounds = vec![0.0];
            bounds.extend(inner.iter().copied());
            bounds.push(len);
            let i = bounds.windows(2).position(|w| s >= w[0] && s <= w[1])?;
            let (cut0, cut1) = (bounds[i], bounds[i + 1]);
            let mut out = Vec::new();
            if closed {
                // una polilínea cerrada se abre: queda el resto en una sola pieza
                let rest_a = sub_polyline(&pts, cut1, len);
                let rest_b = sub_polyline(&pts, 0.0, cut0);
                let mut rest = rest_a;
                for q in rest_b {
                    if rest.last().map(|l| l.dist(q) > 1e-9).unwrap_or(true) {
                        rest.push(q);
                    }
                }
                if rest.len() >= 2 {
                    out.push(rebuild(g, rest));
                }
            } else {
                if cut0 > 1e-7 {
                    out.push(rebuild(g, sub_polyline(&pts, 0.0, cut0)));
                }
                if cut1 < len - 1e-7 {
                    out.push(rebuild(g, sub_polyline(&pts, cut1, len)));
                }
            }
            Some(out)
        }
    }
}

/// ALARGAR: prolonga el extremo de `g` más cercano a `pick` hasta el contorno más próximo.
pub fn extend(g: &Geometry, bounds: &[(P2, P2)], pick: P2) -> Option<Geometry> {
    let (mut pts, closed) = linear_pts(g)?;
    if closed || pts.len() < 2 {
        return None;
    }
    let n = pts.len();
    let at_end = pick.dist(pts[n - 1]) < pick.dist(pts[0]);
    let (a, b) = if at_end { (pts[n - 2], pts[n - 1]) } else { (pts[1], pts[0]) };
    let dir = b.sub(a);
    let l = dir.len();
    if l <= 0.0 {
        return None;
    }
    let far = b.add(dir.scale(1e6 / l));
    let mut best: Option<f64> = None;
    for (c, d) in bounds {
        if let Some((t, u)) = seg_intersect(b, far, *c, *d) {
            if t > 1e-12 && (-1e-9..=1.0 + 1e-9).contains(&u) && best.map(|x| t < x).unwrap_or(true) {
                best = Some(t);
            }
        }
    }
    let t = best?;
    let np = b.lerp(far, t);
    if at_end {
        pts[n - 1] = np;
    } else {
        pts[0] = np;
    }
    Some(rebuild(g, pts))
}

/// Intersección de las rectas infinitas AB y CD.
fn line_inter(a: P2, b: P2, c: P2, d: P2) -> Option<P2> {
    let r = b.sub(a);
    let s = d.sub(c);
    let den = r.x * s.y - r.y * s.x;
    if den.abs() < 1e-12 {
        return None;
    }
    let t = ((c.x - a.x) * s.y - (c.y - a.y) * s.x) / den;
    Some(a.add(r.scale(t)))
}

/// EMPALME de dos líneas con radio `r` (r = 0 → esquina). `pa`/`pb` indican el lado que se conserva.
/// Devuelve (línea1, línea2, arco opcional).
pub fn fillet(l1: (P2, P2), pa: P2, l2: (P2, P2), pb: P2, r: f64) -> Option<((P2, P2), (P2, P2), Option<Geometry>)> {
    let x = line_inter(l1.0, l1.1, l2.0, l2.1)?;
    // se conserva el extremo que queda del lado del clic respecto a la intersección
    let keep = |l: (P2, P2), p: P2| if p.sub(x).dot(l.1.sub(l.0)) > 0.0 { l.1 } else { l.0 };
    let keep1 = keep(l1, pa);
    let keep2 = keep(l2, pb);
    let u1 = keep1.sub(x).norm();
    let u2 = keep2.sub(x).norm();
    if r <= 0.0 {
        return Some(((keep1, x), (x, keep2), None));
    }
    let cosang = u1.dot(u2).clamp(-1.0, 1.0);
    let ang = cosang.acos();
    if ang < 1e-6 || (PI - ang) < 1e-6 {
        return None;
    }
    let t = r / (ang / 2.0).tan();
    if t > keep1.dist(x) + 1e-9 || t > keep2.dist(x) + 1e-9 {
        return None;
    }
    let p1 = x.add(u1.scale(t));
    let p2 = x.add(u2.scale(t));
    let bis = u1.add(u2).norm();
    let c = x.add(bis.scale(r / (ang / 2.0).sin()));
    let mut a0 = (p1.y - c.y).atan2(p1.x - c.x);
    let mut a1 = (p2.y - c.y).atan2(p2.x - c.x);
    // arco antihorario corto
    let mut sweep = (a1 - a0).rem_euclid(TAU);
    if sweep > PI {
        std::mem::swap(&mut a0, &mut a1);
        sweep = TAU - sweep;
    }
    let _ = sweep;
    Some(((keep1, p1), (p2, keep2), Some(Geometry::Arc { c, r, a0, a1 })))
}

/// PARTIR en un punto: divide líneas y polilínea abiertas en dos.
pub fn break_at(g: &Geometry, p: P2) -> Option<(Geometry, Geometry)> {
    let (pts, closed) = linear_pts(g)?;
    if closed {
        return None;
    }
    let len = total_len(&pts);
    let s = param_of(&pts, p);
    if s < 1e-6 || s > len - 1e-6 {
        return None;
    }
    Some((rebuild(g, sub_polyline(&pts, 0.0, s)), rebuild(g, sub_polyline(&pts, s, len))))
}

/// DESCOMPONER: polilíneas en líneas; caras 3D en sus aristas.
pub fn explode(g: &Geometry) -> Option<Vec<Geometry>> {
    match g {
        Geometry::Polyline { pts, closed, elevation } => {
            let mut v = pts.clone();
            if *closed {
                v.push(pts[0]);
            }
            Some(v.windows(2).map(|w| Geometry::Line { a: w[0].with_z(*elevation), b: w[1].with_z(*elevation) }).collect())
        }
        Geometry::Polyline3d { pts, closed } => {
            let mut v = pts.clone();
            if *closed {
                v.push(pts[0]);
            }
            Some(v.windows(2).map(|w| Geometry::Line { a: w[0], b: w[1] }).collect())
        }
        Geometry::Hatch { loops, .. } => Some(loops.iter().filter(|l| l.len() > 1).map(|l| Geometry::Polyline { pts: l.clone(), closed: true, elevation: 0.0 }).collect()),
        Geometry::Face3d { pts } => Some((0..4).map(|i| Geometry::Line { a: pts[i], b: pts[(i + 1) % 4] }).filter(|g| matches!(g, Geometry::Line { a, b } if a.dist(*b) > 0.0)).collect()),
        Geometry::Mesh { v, faces } => Some(faces.iter().flat_map(|f| {
            let r: Vec<P3> = f.iter().filter_map(|i| v.get(*i as usize).copied()).collect();
            match r.len() {
                3 => vec![Geometry::Face3d { pts: [r[0], r[1], r[2], r[2]] }],
                4 => vec![Geometry::Face3d { pts: [r[0], r[1], r[2], r[3]] }],
                _ => crate::acis::tri_rings(&[r]).into_iter().map(|t| Geometry::Face3d { pts: [t[0], t[1], t[2], t[2]] }).collect(),
            }
        }).collect()),
        _ => None,
    }
}

/// UNIR: encadena líneas y polilíneas abiertas que se tocan (tolerancia `tol`) en polilíneas.
pub fn join(gs: &[Geometry], tol: f64) -> Vec<Geometry> {
    let mut pieces: Vec<Vec<P2>> = gs.iter().filter_map(|g| linear_pts(g).filter(|(_, c)| !c).map(|(p, _)| p)).collect();
    let mut out = Vec::new();
    while let Some(mut chain) = pieces.pop() {
        loop {
            let mut grew = false;
            let mut i = 0;
            while i < pieces.len() {
                let p = &pieces[i];
                let (h, t) = (chain[0], *chain.last().unwrap());
                let (ph, pt) = (p[0], *p.last().unwrap());
                let mut p = pieces.swap_remove(i);
                if t.dist(ph) <= tol {
                    chain.extend(p.drain(1..));
                } else if t.dist(pt) <= tol {
                    p.reverse();
                    chain.extend(p.drain(1..));
                } else if h.dist(pt) <= tol {
                    p.extend(chain.drain(1..));
                    chain = p;
                } else if h.dist(ph) <= tol {
                    p.reverse();
                    p.extend(chain.drain(1..));
                    chain = p;
                } else {
                    pieces.push(p);
                    let last = pieces.len() - 1;
                    pieces.swap(i, last);
                    i += 1;
                    continue;
                }
                grew = true;
            }
            if !grew {
                break;
            }
        }
        let closed = chain.len() > 3 && chain[0].dist(*chain.last().unwrap()) <= tol;
        if closed {
            chain.pop();
        }
        out.push(Geometry::Polyline { pts: chain, closed, elevation: 0.0 });
    }
    out
}

pub fn rectangle(a: P2, b: P2) -> Geometry {
    Geometry::Polyline { pts: vec![a, P2::new(b.x, a.y), b, P2::new(a.x, b.y)], closed: true, elevation: 0.0 }
}

/// Polígono regular de `n` lados con centro `c`; `v` es un vértice (inscrito) o el punto medio de un lado (circunscrito).
pub fn polygon(c: P2, n: usize, v: P2, inscribed: bool) -> Geometry {
    let n = n.clamp(3, 1024);
    let half = PI / n as f64;
    let (r, a0) = if inscribed {
        (c.dist(v), (v.y - c.y).atan2(v.x - c.x))
    } else {
        (c.dist(v) / half.cos(), (v.y - c.y).atan2(v.x - c.x) + half)
    };
    let pts = (0..n).map(|i| {
        let a = a0 + TAU * i as f64 / n as f64;
        P2::new(c.x + r * a.cos(), c.y + r * a.sin())
    }).collect();
    Geometry::Polyline { pts, closed: true, elevation: 0.0 }
}

/// Copias de una matriz rectangular: desplazamientos (sin incluir el original).
pub fn array_rect(rows: usize, cols: usize, dx: f64, dy: f64) -> Vec<P2> {
    let mut v = Vec::new();
    for r in 0..rows.max(1) {
        for c in 0..cols.max(1) {
            if r == 0 && c == 0 {
                continue;
            }
            v.push(P2::new(c as f64 * dx, r as f64 * dy));
        }
    }
    v
}

/// Ángulos de una matriz polar de `n` elementos repartidos en `total` radianes (sin el original).
pub fn array_polar(n: usize, total: f64) -> Vec<f64> {
    let n = n.max(2);
    let full = (total.abs() - TAU).abs() < 1e-9;
    let step = if full { total / n as f64 } else { total / (n - 1) as f64 };
    (1..n).map(|i| step * i as f64).collect()
}

/// Elipse por centro, extremo de un semieje y longitud del otro, como polilínea cerrada.
pub fn ellipse(c: P2, axis: P2, other: f64) -> Geometry {
    let m = axis.sub(c);
    let n = m.norm().perp().scale(other);
    let pts = (0..72)
        .map(|k| {
            let (s, co) = (std::f64::consts::TAU * k as f64 / 72.0).sin_cos();
            c.add(m.scale(co)).add(n.scale(s))
        })
        .collect();
    Geometry::Polyline { pts, closed: true, elevation: 0.0 }
}

/// Chaflán de dos líneas: distancias `d1` y `d2` desde la esquina. Se conserva el lado señalado de cada una.
#[allow(clippy::type_complexity)]
pub fn chamfer(l1: (P2, P2), pa: P2, l2: (P2, P2), pb: P2, d1: f64, d2: f64) -> Option<((P2, P2), (P2, P2), Option<(P2, P2)>)> {
    let x = line_inter(l1.0, l1.1, l2.0, l2.1)?;
    let keep = |l: (P2, P2), p: P2| {
        // extremo más lejano de la esquina en la dirección señalada
        let dir = p.sub(x);
        if l.0.sub(x).dot(dir) > l.1.sub(x).dot(dir) { l.0 } else { l.1 }
    };
    let (e1, e2) = (keep(l1, pa), keep(l2, pb));
    if e1.dist(x) <= d1 || e2.dist(x) <= d2 {
        return None;
    }
    let (a, b) = (x.add(e1.sub(x).norm().scale(d1)), x.add(e2.sub(x).norm().scale(d2)));
    Some(((e1, a), (e2, b), (a.dist(b) > 1e-9).then_some((a, b))))
}

/// Estirar: mueve solo los vértices que caen dentro de la ventana.
pub fn stretch(g: &mut Geometry, win: &crate::geom::BBox, d: P2) -> bool {
    let mut hit = false;
    let mut f2 = |p: &mut P2| {
        if win.contains(*p) {
            *p = p.add(d);
            hit = true;
        }
    };
    match g {
        Geometry::Polyline { pts, .. } => pts.iter_mut().for_each(&mut f2),
        Geometry::Hatch { loops, .. } => loops.iter_mut().flatten().for_each(&mut f2),
        Geometry::Circle { c, .. } | Geometry::Arc { c, .. } => f2(c),
        Geometry::Text { p, .. } => f2(p),
        Geometry::Dim { a, b, loc, .. } => [a, b, loc].into_iter().for_each(f2),
        Geometry::Line { a, b } => {
            for p in [a, b] {
                let mut q = p.xy();
                f2(&mut q);
                *p = q.with_z(p.z);
            }
        }
        Geometry::Point { p } => {
            let mut q = p.xy();
            f2(&mut q);
            *p = q.with_z(p.z);
        }
        Geometry::Polyline3d { pts, .. } => pts.iter_mut().for_each(|p| {
            let mut q = p.xy();
            f2(&mut q);
            *p = q.with_z(p.z);
        }),
        Geometry::Face3d { pts } => pts.iter_mut().for_each(|p| {
            let mut q = p.xy();
            f2(&mut q);
            *p = q.with_z(p.z);
        }),
        Geometry::Mesh { v, .. } => v.iter_mut().for_each(|p| {
            let mut q = p.xy();
            f2(&mut q);
            *p = q.with_z(p.z);
        }),
        Geometry::Image { p, .. } => f2(p),
        // un bloque se mueve entero si su punto de inserción cae en la ventana
        Geometry::Insert(i) => {
            let q = i.p;
            f2(&mut i.p);
            let m = i.p.sub(q);
            i.attribs.iter_mut().for_each(|a| a.p = a.p.add(m));
        }
    }
    hit
}

/// Puntos de control (pinzamientos) de un objeto y qué pasa al arrastrar cada uno.
pub fn grips(g: &Geometry) -> Vec<P2> {
    match g {
        Geometry::Line { a, b } => vec![a.xy(), b.xy(), a.xy().lerp(b.xy(), 0.5)],
        Geometry::Polyline { pts, .. } => pts.clone(),
        Geometry::Polyline3d { pts, .. } => pts.iter().map(|p| p.xy()).collect(),
        Geometry::Circle { c, r } => vec![*c, c.add(P2::new(*r, 0.0)), c.add(P2::new(0.0, *r)), c.add(P2::new(-r, 0.0)), c.add(P2::new(0.0, -r))],
        Geometry::Arc { c, r, a0, a1 } => {
            let mut e = *a1;
            while e < *a0 {
                e += std::f64::consts::TAU;
            }
            [*a0, e, (a0 + e) / 2.0].iter().map(|a| c.add(P2::new(a.cos(), a.sin()).scale(*r))).collect()
        }
        Geometry::Point { p } => vec![p.xy()],
        Geometry::Text { p, .. } => vec![*p],
        Geometry::Dim { a, b, loc, .. } => vec![*a, *b, *loc],
        Geometry::Face3d { pts } => pts.iter().map(|p| p.xy()).collect(),
        Geometry::Hatch { loops, .. } => loops.iter().flatten().copied().collect(),
        // demasiados vértices estorban: la malla se toma por el primero
        Geometry::Mesh { v, .. } => v.first().map(|p| p.xy()).into_iter().collect(),
        Geometry::Image { p, u, v, .. } => vec![*p, p.add(*u), p.add(*u).add(*v), p.add(*v)],
        Geometry::Insert(i) => std::iter::once(i.p).chain(i.attribs.iter().filter(|a| !a.text.is_empty()).map(|a| a.p)).collect(),
    }
}

/// Lleva el pinzamiento `i` de un objeto al punto `p`.
pub fn move_grip(g: &mut Geometry, i: usize, p: P2) {
    match g {
        Geometry::Line { a, b } => match i {
            0 => *a = p.with_z(a.z),
            1 => *b = p.with_z(b.z),
            _ => {
                let d = p.sub(a.xy().lerp(b.xy(), 0.5));
                *a = a.xy().add(d).with_z(a.z);
                *b = b.xy().add(d).with_z(b.z);
            }
        },
        Geometry::Polyline { pts, .. } => {
            if let Some(q) = pts.get_mut(i) {
                *q = p;
            }
        }
        Geometry::Polyline3d { pts, .. } => {
            if let Some(q) = pts.get_mut(i) {
                *q = p.with_z(q.z);
            }
        }
        Geometry::Circle { c, r } => {
            if i == 0 {
                *c = p;
            } else {
                *r = c.dist(p).max(1e-6);
            }
        }
        Geometry::Arc { c, r, a0, a1 } => {
            // los otros dos puntos quedan fijos: el arco pasa por los tres
            let q = grips(&Geometry::Arc { c: *c, r: *r, a0: *a0, a1: *a1 });
            let (s, e, m) = match i {
                0 => (p, q[1], q[2]),
                1 => (q[0], p, q[2]),
                _ => (q[0], q[1], p),
            };
            if let Some(Geometry::Arc { c: c2, r: r2, a0: b0, a1: b1 }) = arc_3p(s, m, e) {
                (*c, *r, *a0, *a1) = (c2, r2, b0, b1);
            }
        }
        Geometry::Point { p: q } => *q = p.with_z(q.z),
        Geometry::Text { p: q, .. } => *q = p,
        Geometry::Dim { a, b, loc, .. } => match i {
            0 => *a = p,
            1 => *b = p,
            _ => *loc = p,
        },
        Geometry::Face3d { pts } => {
            if let Some(q) = pts.get_mut(i) {
                *q = p.with_z(q.z);
            }
        }
        Geometry::Hatch { loops, .. } => {
            if let Some(q) = loops.iter_mut().flatten().nth(i) {
                *q = p;
            }
        }
        Geometry::Mesh { v, .. } => {
            if let Some(d) = v.first().map(|q| p.sub(q.xy())) {
                v.iter_mut().for_each(|q| *q = q.xy().add(d).with_z(q.z));
            }
        }
        Geometry::Image { p: o, u, v, .. } => {
            // la esquina 0 mueve; las otras cambian el tamaño sin deformar, con la opuesta fija
            let c = [*o, o.add(*u), o.add(*u).add(*v), o.add(*v)];
            if i == 0 {
                *o = p;
            } else if i < 4 {
                let k = c[(i + 2) % 4];
                let (d0, d1) = (c[i].dist(k), p.dist(k));
                if d0 > 0.0 && d1 > 1e-9 {
                    let s = d1 / d0;
                    *o = k.add(o.sub(k).scale(s));
                    (*u, *v) = (u.scale(s), v.scale(s));
                }
            }
        }
        Geometry::Insert(ins) => {
            if i == 0 {
                let d = p.sub(ins.p);
                ins.p = p;
                ins.attribs.iter_mut().for_each(|a| a.p = a.p.add(d));
            } else if let Some(a) = ins.attribs.iter_mut().filter(|a| !a.text.is_empty()).nth(i - 1) {
                a.p = p;
            }
        }
    }
}

/// Arco que pasa por tres puntos. Se calcula respecto al primero: con coordenadas de 7 cifras
/// (MAGNA-SIRGAS) elevarlas al cuadrado perdía milímetros.
pub fn arc_3p(a: P2, b: P2, c: P2) -> Option<Geometry> {
    let (u, v) = (b.sub(a), c.sub(a));
    let d = 2.0 * u.cross(v);
    if d.abs() < 1e-12 * u.len().max(1e-9) * v.len().max(1e-9) {
        return None;
    }
    let (u2, v2) = (u.dot(u), v.dot(v));
    let ctr = P2::new((v.y * u2 - u.y * v2) / d, (u.x * v2 - v.x * u2) / d);
    let r = ctr.len();
    let ang = |p: P2| (p.y - ctr.y).atan2(p.x - ctr.x);
    let (s, e) = (ang(P2::default()), ang(v));
    // antihorario si b queda a la derecha de a→c
    let (a0, a1) = if d > 0.0 { (s, e) } else { (e, s) };
    let a1 = if a1 < a0 { a1 + std::f64::consts::TAU } else { a1 };
    Some(Geometry::Arc { c: a.add(ctr), r, a0, a1 })
}


#[allow(dead_code)]
fn _p3(p: P2) -> P3 {
    p.with_z(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(x0: f64, y0: f64, x1: f64, y1: f64) -> Geometry {
        Geometry::Line { a: P3::new(x0, y0, 0.0), b: P3::new(x1, y1, 0.0) }
    }

    #[test]
    fn offset_line_and_circle() {
        let g = offset(&line(0., 0., 10., 0.), 2.0, P2::new(5.0, 3.0)).unwrap();
        assert!(matches!(g, Geometry::Line { a, b } if (a.y - 2.0).abs() < 1e-9 && (b.y - 2.0).abs() < 1e-9));
        let g = offset(&line(0., 0., 10., 0.), 2.0, P2::new(5.0, -3.0)).unwrap();
        assert!(matches!(g, Geometry::Line { a, .. } if (a.y + 2.0).abs() < 1e-9));
        let c = offset(&Geometry::Circle { c: P2::new(0., 0.), r: 5.0 }, 1.0, P2::new(0.0, 1.0)).unwrap();
        assert!(matches!(c, Geometry::Circle { r, .. } if (r - 4.0).abs() < 1e-9));
    }

    #[test]
    fn trim_middle_and_end() {
        let g = line(0., 0., 10., 0.);
        let cut = segments(&line(3., -1., 3., 1.)).into_iter().chain(segments(&line(7., -1., 7., 1.))).collect::<Vec<_>>();
        let r = trim(&g, &cut, P2::new(5.0, 0.1)).unwrap();
        assert_eq!(r.len(), 2);
        assert!(matches!(&r[0], Geometry::Line { b, .. } if (b.x - 3.0).abs() < 1e-9));
        assert!(matches!(&r[1], Geometry::Line { a, .. } if (a.x - 7.0).abs() < 1e-9));
        let r = trim(&g, &cut, P2::new(9.0, 0.0)).unwrap();
        assert_eq!(r.len(), 1);
        assert!(trim(&g, &[], P2::new(1.0, 0.0)).is_none());
        // círculo cortado por una línea: queda un arco
        let c = Geometry::Circle { c: P2::new(0., 0.), r: 5.0 };
        let r = trim(&c, &segments(&line(-10., 0., 10., 0.)), P2::new(0.0, 5.0)).unwrap();
        assert!(matches!(r[0], Geometry::Arc { .. }));
    }

    #[test]
    fn extend_to_boundary() {
        let g = line(0., 0., 5., 0.);
        let b = segments(&line(9., -3., 9., 3.));
        let e = extend(&g, &b, P2::new(4.9, 0.0)).unwrap();
        assert!(matches!(e, Geometry::Line { b, .. } if (b.x - 9.0).abs() < 1e-6));
        assert!(extend(&g, &b, P2::new(0.1, 0.0)).is_none(), "hacia atrás no hay contorno");
    }

    #[test]
    fn fillet_right_angle() {
        let (a, b, arc) = fillet((P2::new(0., 0.), P2::new(10., 0.)), P2::new(8.0, 0.0), (P2::new(12., 2.), P2::new(12., 10.)), P2::new(12.0, 8.0), 2.0).unwrap();
        assert!((a.1.x - 10.0).abs() < 1e-9, "{:?}", a);
        assert!((b.0.y - 2.0).abs() < 1e-9, "{:?}", b);
        assert!(matches!(arc, Some(Geometry::Arc { c, r, .. }) if (c.x - 10.0).abs() < 1e-9 && (c.y - 2.0).abs() < 1e-9 && (r - 2.0).abs() < 1e-12));
        let (a, b, arc) = fillet((P2::new(0., 0.), P2::new(10., 0.)), P2::new(1.0, 0.0), (P2::new(12., 2.), P2::new(12., 10.)), P2::new(12.0, 8.0), 0.0).unwrap();
        assert!(arc.is_none() && a.1.dist(P2::new(12.0, 0.0)) < 1e-9 && b.0.dist(P2::new(12.0, 0.0)) < 1e-9);
    }

    #[test]
    fn join_explode_break() {
        let gs = vec![line(0., 0., 1., 0.), line(2., 1., 1., 0.), line(2., 1., 3., 1.)];
        let j = join(&gs, 1e-6);
        assert_eq!(j.len(), 1);
        assert!(matches!(&j[0], Geometry::Polyline { pts, .. } if pts.len() == 4));
        let e = explode(&j[0]).unwrap();
        assert_eq!(e.len(), 3);
        let (p, q) = break_at(&line(0., 0., 10., 0.), P2::new(4.0, 0.2)).unwrap();
        assert!(matches!(p, Geometry::Line { b, .. } if (b.x - 4.0).abs() < 1e-9));
        assert!(matches!(q, Geometry::Line { a, .. } if (a.x - 4.0).abs() < 1e-9));
    }

    #[test]
    fn shapes_and_arrays() {
        let p = polygon(P2::new(0., 0.), 6, P2::new(10., 0.), true);
        assert!(matches!(&p, Geometry::Polyline { pts, closed: true, .. } if pts.len() == 6 && (pts[0].x - 10.0).abs() < 1e-9));
        let q = polygon(P2::new(0., 0.), 4, P2::new(5., 0.), false);
        assert!(matches!(&q, Geometry::Polyline { pts, .. } if (pts[0].dist(P2::new(0.,0.)) - 5.0 * 2f64.sqrt()).abs() < 1e-9));
        assert_eq!(array_rect(2, 3, 5.0, 4.0).len(), 5);
        let a = array_polar(4, TAU);
        assert!((a[0] - PI / 2.0).abs() < 1e-12 && a.len() == 3);
    }
}
