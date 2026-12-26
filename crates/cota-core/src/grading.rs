//! Explanación: plataforma con taludes de corte y relleno hasta el terreno.
use crate::geom::{point_seg_dist, polygon_area, BBox, P2, P3};
use crate::surface::{Tin, VolumeResult};

#[derive(Clone, Debug)]
pub struct Grading {
    /// Superficie terminada: plataforma + taludes.
    pub tin: Tin,
    pub pad: Vec<P2>,
    /// Línea de encuentro con el terreno.
    pub daylight: Vec<P3>,
    /// Rayos de talud (borde → terreno, ¿corte?) para dibujar las marcas.
    pub rays: Vec<(P3, P3, bool)>,
    pub volume: VolumeResult,
    pub warnings: Vec<String>,
}

/// Construye la explanación de una plataforma horizontal a cota `z`. Taludes H:V.
pub fn build(pad: &[P2], z: f64, cut: f64, fill: f64, max_width: f64, ground: &Tin) -> Result<Grading, String> {
    let mut ring: Vec<P2> = pad.to_vec();
    ring.dedup_by(|a, b| a.dist(*b) < 1e-6);
    if ring.len() > 1 && ring[0].dist(ring[ring.len() - 1]) < 1e-6 {
        ring.pop();
    }
    if ring.len() < 3 || polygon_area(&ring).abs() < 1e-6 {
        return Err("La plataforma necesita un contorno cerrado con área".into());
    }
    if !(cut > 0.0 && fill > 0.0 && z.is_finite() && max_width > 0.0) {
        return Err("Los taludes y el ancho máximo deben ser mayores que cero".into());
    }
    if polygon_area(&ring) < 0.0 {
        ring.reverse(); // antihorario: el exterior queda a la derecha
    }
    let n = ring.len();
    let per: f64 = (0..n).map(|i| ring[i].dist(ring[(i + 1) % n])).sum();
    let step = (per / 400.0).clamp(0.5, 5.0);
    let edge = |p: P2| (0..n).map(|i| point_seg_dist(p, ring[i], ring[(i + 1) % n]).0).fold(f64::INFINITY, f64::min);
    let mut origins: Vec<(P2, P2)> = Vec::new(); // punto del borde, dirección
    for i in 0..n {
        let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let (d0, d1) = (b.sub(a).norm(), c.sub(b).norm());
        let (n0, n1) = (d0.perp().scale(-1.0), d1.perp().scale(-1.0));
        let turn = d0.cross(d1).atan2(d0.dot(d1));
        if turn > 1e-6 {
            // esquina saliente: abanico (cono) alrededor del vértice
            let m = (turn / 0.17).ceil() as usize;
            origins.extend((0..=m).map(|k| (b, n0.rotate(turn * k as f64 / m as f64))));
        } else if turn < -1e-6 {
            // esquina entrante: los dos planos se cortan en la bisectriz (limahoya)
            origins.push((b, n0.add(n1).norm()));
        } else {
            origins.push((b, n1));
        }
        let l = b.dist(c);
        let m = (l / step).ceil() as usize;
        origins.extend((1..m).map(|k| (b.lerp(c, k as f64 / m as f64), n1)));
    }
    let mut rays = Vec::new();
    let mut lost = 0usize;
    for (o, d) in &origins {
        // en una esquina entrante la distancia al borde crece menos que la distancia recorrida
        let probe = o.add(d.scale(1e-3));
        let k = (edge(probe) / 1e-3).clamp(0.05, 1.0);
        let runs = ground.cut(*o, o.add(d.scale(max_width / k)));
        let Some(run) = runs.first().filter(|r| r[0].0 < 1e-6) else {
            lost += 1;
            continue;
        };
        let g0 = run[0].1;
        let is_cut = g0 > z;
        let s = if is_cut { k / cut } else { -k / fill };
        let f = |p: &(f64, f64)| z + s * p.0 - p.1;
        let hit = if (g0 - z).abs() < 1e-9 {
            Some((0.0, z))
        } else {
            run.windows(2).find_map(|w| {
                let (a, b) = (f(&w[0]), f(&w[1]));
                ((a < 0.0) != (b < 0.0)).then(|| {
                    let t = a / (a - b);
                    let x = w[0].0 + (w[1].0 - w[0].0) * t;
                    (x, z + s * x)
                })
            })
        };
        match hit {
            Some((x, zz)) => {
                let q = o.add(d.scale(x));
                // si otro lado de la plataforma queda más cerca, ese talud manda y este rayo sobra
                if edge(q) + 1e-6 * (1.0 + x) + 0.002 * x >= x * k {
                    rays.push((o.with_z(z), q.with_z(zz), is_cut));
                }
            }
            None => lost += 1,
        }
    }
    let mut warnings = Vec::new();
    if lost > 0 {
        warnings.push(format!("{} de {} perfiles de talud no encuentran el terreno dentro de {:.0} m: la explanación queda abierta ahí", lost, origins.len(), max_width));
    }
    if rays.len() < 3 {
        return Err("Los taludes no encuentran el terreno: amplíe la superficie o el ancho máximo".into());
    }
    let day: Vec<P3> = rays.iter().map(|r| r.1).collect();
    let mut pad3: Vec<P3> = Vec::new();
    for r in &rays {
        if pad3.last().map(|l: &P3| l.xy().dist(r.0.xy()) > 1e-6).unwrap_or(true) {
            pad3.push(r.0);
        }
    }
    for p in &ring {
        if !pad3.iter().any(|q| q.xy().dist(*p) < 1e-6) {
            pad3.push(p.with_z(z));
        }
    }
    let close = |v: &[P3]| v.iter().copied().chain(std::iter::once(v[0])).collect::<Vec<_>>();
    let ring3: Vec<P3> = ring.iter().map(|p| p.with_z(z)).collect();
    // las líneas de máxima pendiente también son quiebres: sin ellas la triangulación puede cruzarlas
    let mut br = vec![close(&ring3), close(&day)];
    br.extend(rays.iter().filter(|r| r.0.xy().dist(r.1.xy()) > 1e-3).map(|r| vec![r.0, r.1]));
    let bd: Vec<P2> = day.iter().map(|p| p.xy()).collect();
    let pts: Vec<P3> = pad3.iter().chain(&day).copied().collect();
    let (tin, _) = Tin::build(&pts, &br, Some(&bd), 0.0);
    let volume = ground.volume_vs(&tin);
    Ok(Grading { tin, pad: ring, daylight: close(&day), rays, volume, warnings })
}

/// Cota de plataforma que compensa: corte × `factor` = relleno (factor de expansión/compactación).
pub fn balance(pad: &[P2], cut: f64, fill: f64, max_width: f64, factor: f64, ground: &Tin) -> Result<f64, String> {
    let bb = BBox::from_points(pad.iter().copied());
    let zs: Vec<f64> = ground.vertices.iter().filter(|v| v.x >= bb.min.x - max_width && v.x <= bb.max.x + max_width && v.y >= bb.min.y - max_width && v.y <= bb.max.y + max_width).map(|v| v.z).collect();
    let (mut lo, mut hi) = zs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, z| (a.0.min(*z), a.1.max(*z)));
    if !(lo < hi) {
        return Err("No hay terreno con desnivel bajo la plataforma".into());
    }
    let f = |z: f64| build(pad, z, cut, fill, max_width, ground).map(|g| g.volume.cut * factor - g.volume.fill);
    // el corte sobra abajo y el relleno arriba: bisección
    for _ in 0..40 {
        let m = 0.5 * (lo + hi);
        if f(m)? > 0.0 {
            lo = m;
        } else {
            hi = m;
        }
        if hi - lo < 1e-4 {
            break;
        }
    }
    Ok(0.5 * (lo + hi))
}
