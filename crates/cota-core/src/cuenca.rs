//! Cuenca aportante a un punto, sobre una malla de la superficie (relleno de depresiones + D8).
use crate::geom::{polygon_area, P2, P3};
use crate::surface::Tin;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

pub struct Catchment {
    pub outlet: P2,
    pub ring: Vec<P2>,
    /// Área (m²).
    pub area: f64,
    /// Recorrido más largo del agua, de aguas arriba a la salida.
    pub longest: Vec<P3>,
    pub length: f64,
    /// Pendiente media del recorrido (m/m).
    pub slope: f64,
    /// Tiempo de concentración de Kirpich (min).
    pub tc_kirpich: f64,
    pub cell: f64,
    /// La cuenca llega al borde de la superficie: el área real puede ser mayor.
    pub open: bool,
}

struct Q(f64, usize);
impl PartialEq for Q {
    fn eq(&self, o: &Self) -> bool {
        self.0 == o.0
    }
}
impl Eq for Q {}
impl PartialOrd for Q {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Q {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

/// `max_cells`: tamaño de la malla en el lado mayor (precisión contra tiempo).
pub fn catchment(tin: &Tin, outlet: P2, max_cells: usize) -> Result<Catchment, String> {
    let bb = tin.bbox();
    if bb.is_empty() {
        return Err("La superficie está vacía".into());
    }
    let cell = (bb.width().max(bb.height()) / max_cells.clamp(20, 2000) as f64).max(1e-3);
    let (w, h) = ((bb.width() / cell).ceil() as usize + 2, (bb.height() / cell).ceil() as usize + 2);
    let at = |i: usize| P2::new(bb.min.x + ((i % w) as f64 - 0.5) * cell, bb.min.y + ((i / w) as f64 - 0.5) * cell);
    // cotas: se rasteriza cada triángulo (rápido aunque haya cientos de miles)
    let mut z = vec![f64::NAN; w * h];
    for t in 0..tin.triangles.len() {
        let [a, b, c] = tin.tri(t);
        let ix = |x: f64| (x - bb.min.x) / cell + 0.5;
        let iy = |y: f64| (y - bb.min.y) / cell + 0.5;
        let (x0, x1) = (ix(a.x.min(b.x).min(c.x)).ceil().max(0.0) as usize, ix(a.x.max(b.x).max(c.x)).floor() as usize);
        let (y0, y1) = (iy(a.y.min(b.y).min(c.y)).ceil().max(0.0) as usize, iy(a.y.max(b.y).max(c.y)).floor() as usize);
        for y in y0..=y1.min(h - 1) {
            for x in x0..=x1.min(w - 1) {
                if let Some((u, v, s)) = crate::surface::bary(at(y * w + x), a.xy(), b.xy(), c.xy()) {
                    z[y * w + x] = u * a.z + v * b.z + s * c.z;
                }
            }
        }
    }
    let nb = |i: usize| {
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)].into_iter().filter_map(move |(dx, dy)| {
            let (a, b) = (x + dx, y + dy);
            (a >= 0 && b >= 0 && a < w as i64 && b < h as i64).then_some((b as usize * w + a as usize, if dx != 0 && dy != 0 { std::f64::consts::SQRT_2 } else { 1.0 }))
        })
    };
    // inundación por prioridad desde el borde: cada celda recibe un camino descendente aunque haya hoyos
    let mut filled = z.clone();
    let mut down = vec![usize::MAX; w * h];
    let mut seen = vec![false; w * h];
    let mut order = Vec::with_capacity(w * h);
    let mut heap = BinaryHeap::new();
    let border = |i: usize| nb(i).count() < 8 || nb(i).any(|(j, _)| z[j].is_nan());
    for i in 0..w * h {
        if !z[i].is_nan() && border(i) {
            seen[i] = true;
            heap.push(Q(z[i], i));
        }
    }
    while let Some(Q(_, i)) = heap.pop() {
        order.push(i);
        for (j, _) in nb(i) {
            if !seen[j] && !z[j].is_nan() {
                seen[j] = true;
                down[j] = i;
                filled[j] = z[j].max(filled[i]);
                heap.push(Q(filled[j], j));
            }
        }
    }
    // D8 con mínima desviación transversal (Orlandini, 2003). El D8 simple solo conoce 8 direcciones y se
    // desvía siempre hacia el mismo lado; aquí cada celda arrastra el error acumulado de la que más agua le
    // trae y elige el vecino que lo compensa. En llanos queda el camino de la inundación.
    let mut acc = vec![1u32; w * h];
    let mut idx = order.clone();
    let mut rank = vec![0usize; w * h];
    order.iter().enumerate().for_each(|(k, i)| rank[*i] = k);
    idx.sort_by(|a, b| filled[*b].total_cmp(&filled[*a]).then(rank[*b].cmp(&rank[*a])));
    let mut dev = vec![(0u32, 0.0f64); w * h]; // (aporte de la celda que lo trae, desviación en celdas)
    const RING: [(i64, i64); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    for &i in &idx {
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        let zn = |k: usize| {
            let (a, b) = (x + RING[k % 8].0, y + RING[k % 8].1);
            let j = (a >= 0 && b >= 0 && a < w as i64 && b < h as i64).then_some(b as usize * w + a as usize)?;
            (!z[j].is_nan()).then_some((j, filled[j]))
        };
        let mut best: Option<(f64, usize, usize, f64, f64)> = None; // pendiente, celda recta, diagonal, desvíos
        for c in [0usize, 2, 4, 6] {
            for (dg, side) in [(c + 1, 1.0), (c + 7, -1.0)] {
                let (Some((jc, zc)), Some((jd, zd))) = (zn(c), zn(dg)) else { continue };
                let (s1, s2) = (filled[i] - zc, zc - zd);
                let al = s2.atan2(s1).clamp(0.0, std::f64::consts::FRAC_PI_4);
                let s = if s1 <= 0.0 && s2 <= 0.0 { 0.0 } else if al <= 0.0 { s1 } else if al >= std::f64::consts::FRAC_PI_4 { (filled[i] - zd) / std::f64::consts::SQRT_2 } else { s1.hypot(s2) };
                if s > best.map(|b| b.0).unwrap_or(1e-12) {
                    best = Some((s, jc, jd, side * al.sin(), -side * std::f64::consts::SQRT_2 * (std::f64::consts::FRAC_PI_4 - al).sin()));
                }
            }
        }
        let mut carry = 0.0;
        if let Some((_, jc, jd, d1, d2)) = best {
            let up = dev[i].1;
            let (okc, okd) = (filled[jc] < filled[i], filled[jd] < filled[i]);
            if okc && (!okd || (up + d1).abs() <= (up + d2).abs()) {
                down[i] = jc;
                carry = up + d1;
            } else if okd {
                down[i] = jd;
                carry = up + d2;
            }
        }
        if down[i] != usize::MAX {
            let j = down[i];
            acc[j] += acc[i];
            if acc[i] > dev[j].0 {
                dev[j] = (acc[i], carry);
            }
        }
    }
    // la salida se ajusta al cauce más cercano: entre las celdas a 3 de distancia, la
    // más próxima de las que llevan casi todo el caudal (la de máximo aporte siempre está más abajo)
    let (ox, oy) = (((outlet.x - bb.min.x) / cell + 0.5).round() as i64, ((outlet.y - bb.min.y) / cell + 0.5).round() as i64);
    let mut near: Vec<(i64, usize)> = Vec::new();
    for dy in -3i64..=3 {
        for dx in -3i64..=3 {
            let (x, y) = (ox + dx, oy + dy);
            if x >= 0 && y >= 0 && x < w as i64 && y < h as i64 {
                let i = y as usize * w + x as usize;
                if !z[i].is_nan() {
                    near.push((dx * dx + dy * dy, i));
                }
            }
        }
    }
    let top = near.iter().map(|n| acc[n.1]).max().unwrap_or(0) as f64;
    let out = near.iter().filter(|n| acc[n.1] as f64 >= 0.7 * top).min_by_key(|n| n.0).map(|n| n.1);
    let out = out.ok_or("El punto está fuera de la superficie")?;
    // celdas que llegan a la salida, con la distancia recorrida
    let mut up: Vec<Vec<(usize, f64)>> = vec![vec![]; w * h];
    for &i in &order {
        if down[i] != usize::MAX {
            up[down[i]].push((i, at(i).dist(at(down[i]))));
        }
    }
    let mut inside = vec![false; w * h];
    let mut dist = vec![0.0; w * h];
    // un cauce que corre entre dos filas de celdas baja repartido en dos hilos paralelos: la salida es la
    // sección completa (la celda y sus vecinas), no una sola celda
    let mut stack: Vec<usize> = nb(out).map(|x| x.0).filter(|j| !z[*j].is_nan() && acc[*j] * 10 > acc[out] && down[out] != usize::MAX && filled[*j] > filled[down[out]]).collect();
    stack.push(out);
    let (mut far, mut n, mut open) = (out, 0usize, false);
    while let Some(i) = stack.pop() {
        if inside[i] {
            continue;
        }
        inside[i] = true;
        n += 1;
        if dist[i] > dist[far] {
            far = i;
        }
        if i != out && border(i) {
            open = true;
        }
        for (j, d) in &up[i] {
            dist[*j] = dist[i] + d;
            stack.push(*j);
        }
    }
    let ring = outline(&inside, w, h, |x, y| P2::new(bb.min.x + (x as f64 - 1.0) * cell, bb.min.y + (y as f64 - 1.0) * cell));
    let mut longest = vec![at(far).with_z(z[far])];
    let mut i = far;
    while i != out && down[i] != usize::MAX && longest.len() < w * h {
        i = down[i];
        longest.push(at(i).with_z(z[i]));
    }
    let length = dist[far];
    let slope = if length > 0.0 { ((z[far] - z[out]) / length).max(0.0) } else { 0.0 };
    let tc = if slope > 0.0 { 0.01947 * length.powf(0.77) * slope.powf(-0.385) } else { 0.0 };
    Ok(Catchment { outlet: at(out), ring, area: n as f64 * cell * cell, longest, length, slope, tc_kirpich: tc, cell, open })
}

/// Contorno exterior (el mayor) de un conjunto de celdas, sin puntos colineales.
fn outline(m: &[bool], w: usize, h: usize, corner: impl Fn(usize, usize) -> P2) -> Vec<P2> {
    use std::collections::HashMap;
    let inn = |x: i64, y: i64| x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && m[y as usize * w + x as usize];
    let mut next: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
    for y in 0..h {
        for x in 0..w {
            if !m[y * w + x] {
                continue;
            }
            let (xi, yi) = (x as i64, y as i64);
            let mut e = |a, b| next.entry(a).or_default().push(b);
            if !inn(xi, yi - 1) {
                e((x, y), (x + 1, y));
            }
            if !inn(xi + 1, yi) {
                e((x + 1, y), (x + 1, y + 1));
            }
            if !inn(xi, yi + 1) {
                e((x + 1, y + 1), (x, y + 1));
            }
            if !inn(xi - 1, yi) {
                e((x, y + 1), (x, y));
            }
        }
    }
    let mut best: Vec<P2> = Vec::new();
    while let Some(start) = next.iter().find(|e| !e.1.is_empty()).map(|e| *e.0) {
        let mut ring = vec![start];
        let mut cur = start;
        while let Some(n) = next.get_mut(&cur).and_then(|v| v.pop()) {
            cur = n;
            if cur == start {
                break;
            }
            ring.push(cur);
        }
        let v: Vec<P2> = ring.iter().map(|c| corner(c.0, c.1)).collect();
        if polygon_area(&v).abs() > polygon_area(&best).abs() {
            best = v;
        }
    }
    let n = best.len();
    (0..n).filter(|i| best[(i + n - 1) % n].sub(best[*i]).cross(best[(i + 1) % n].sub(best[*i])).abs() > 1e-9).map(|i| best[i]).collect()
}
