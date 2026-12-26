//! Perfiles longitudinales: de superficie (terreno) y de diseño (rasante por PVI).
use crate::geom::{interp_xy, station_text, P2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pvi {
    pub station: f64,
    pub elevation: f64,
    /// Longitud de la curva vertical (0 = sin curva).
    pub curve_length: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ProfileKind {
    /// Terreno muestreado de una superficie.
    Surface {
        surface_id: u64,
        samples: Vec<(f64, f64)>,
        /// Tramos (abscisa inicial, final) donde el eje pasa por fuera de la superficie.
        #[serde(default)]
        gaps: Vec<(f64, f64)>,
    },
    /// Rasante de diseño.
    Layout { pvis: Vec<Pvi> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: u64,
    pub name: String,
    pub alignment_id: u64,
    pub kind: ProfileKind,
    pub color: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PviRow {
    pub index: usize,
    pub station: f64,
    pub elevation: f64,
    pub grade_in: f64,
    pub grade_out: f64,
    pub a: f64,
    pub curve_length: f64,
    pub k: f64,
    pub kind: String,
    pub bvc: f64,
    pub evc: f64,
    pub high_low: Option<(f64, f64)>,
}

/// K mínimos (cresta, columpio) por velocidad — valores típicos AASHTO/INVIAS (distancia de parada).
pub fn k_min(v: f64) -> (f64, f64) {
    let crest = [(30.0, 2.0), (40.0, 4.0), (50.0, 7.0), (60.0, 11.0), (70.0, 17.0), (80.0, 26.0), (90.0, 39.0), (100.0, 52.0), (110.0, 74.0), (120.0, 95.0)];
    let sag = [(30.0, 6.0), (40.0, 9.0), (50.0, 13.0), (60.0, 18.0), (70.0, 23.0), (80.0, 30.0), (90.0, 38.0), (100.0, 45.0), (110.0, 55.0), (120.0, 63.0)];
    let vv = v.clamp(30.0, 120.0);
    (interp_xy(&crest, vv).unwrap(), interp_xy(&sag, vv).unwrap())
}

impl Profile {
    pub fn station_range(&self) -> Option<(f64, f64)> {
        match &self.kind {
            ProfileKind::Surface { samples, .. } => {
                let v: Vec<_> = samples.iter().map(|s| s.0).collect();
                Some((*v.first()?, *v.last()?))
            }
            ProfileKind::Layout { pvis } => {
                let lo = pvis.iter().map(|p| p.station).fold(f64::INFINITY, f64::min);
                let hi = pvis.iter().map(|p| p.station).fold(f64::NEG_INFINITY, f64::max);
                (!pvis.is_empty()).then_some((lo, hi))
            }
        }
    }

    pub fn elevation_at(&self, st: f64) -> Option<f64> {
        match &self.kind {
            ProfileKind::Surface { samples, gaps, .. } => {
                if gaps.iter().any(|g| st > g.0 + 1e-6 && st < g.1 - 1e-6) {
                    return None;
                }
                interp_xy(samples, st)
            }
            ProfileKind::Layout { pvis } => layout_elevation(pvis, st),
        }
    }

    pub fn grade_at(&self, st: f64) -> Option<f64> {
        let h = 0.01;
        // en los extremos la diferencia es de un solo lado: se divide por la distancia que de verdad hay
        let (s0, a) = self.elevation_at(st - h).map(|z| (st - h, z)).or_else(|| self.elevation_at(st).map(|z| (st, z)))?;
        let (s1, b) = self.elevation_at(st + h).map(|z| (st + h, z)).or_else(|| self.elevation_at(st).map(|z| (st, z)))?;
        (s1 > s0).then(|| (b - a) / (s1 - s0))
    }

    /// Polilínea (abscisa, cota) para dibujo.
    pub fn polyline(&self, step: f64) -> Vec<(f64, f64)> {
        match &self.kind {
            ProfileKind::Surface { samples, .. } => samples.clone(),
            ProfileKind::Layout { pvis } => {
                let Some((s0, s1)) = self.station_range() else { return vec![] };
                let mut out = Vec::new();
                let mut sts: Vec<f64> = Vec::new();
                let step = step.max(1e-3).max((s1 - s0) / 50_000.0);
                let mut s = s0;
                while s < s1 {
                    sts.push(s);
                    s += step;
                }
                sts.push(s1);
                for p in pvis {
                    sts.push(p.station);
                    sts.push(p.station - p.curve_length / 2.0);
                    sts.push(p.station + p.curve_length / 2.0);
                }
                sts.retain(|x| *x >= s0 && *x <= s1);
                sts.sort_by(|a, b| a.partial_cmp(b).unwrap());
                sts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
                for s in sts {
                    if let Some(z) = layout_elevation(pvis, s) {
                        out.push((s, z));
                    }
                }
                out
            }
        }
    }

    pub fn pvi_table(&self) -> Vec<PviRow> {
        let ProfileKind::Layout { pvis } = &self.kind else { return vec![] };
        let pvis = &*in_order(pvis);
        let n = pvis.len();
        let mut rows = Vec::new();
        for i in 0..n {
            let g_in = if i > 0 { grade(&pvis[i - 1], &pvis[i]) } else { f64::NAN };
            let g_out = if i + 1 < n { grade(&pvis[i], &pvis[i + 1]) } else { f64::NAN };
            let a = if g_in.is_nan() || g_out.is_nan() { 0.0 } else { (g_out - g_in) * 100.0 };
            let l = if i == 0 || i == n - 1 { 0.0 } else { pvis[i].curve_length };
            let k = if a.abs() > 1e-9 { l / a.abs() } else { 0.0 };
            let kind = if a < 0.0 { "Cresta" } else if a > 0.0 { "Columpio" } else { "-" };
            let mut hl = None;
            if l > 0.0 && g_in * g_out < 0.0 {
                // punto alto/bajo: x = -g1 L / (g2 - g1) desde el PCV
                let x = -g_in * l / (g_out - g_in);
                let st = pvis[i].station - l / 2.0 + x;
                hl = layout_elevation(pvis, st).map(|z| (st, z));
            }
            rows.push(PviRow {
                index: i,
                station: pvis[i].station,
                elevation: pvis[i].elevation,
                grade_in: g_in * 100.0,
                grade_out: g_out * 100.0,
                a,
                curve_length: l,
                k,
                kind: kind.into(),
                bvc: pvis[i].station - l / 2.0,
                evc: pvis[i].station + l / 2.0,
                high_low: hl,
            });
        }
        rows
    }

    /// Chequeo de K mínimos y pendientes máximas.
    pub fn check(&self, design_speed: f64, max_grade_pct: f64) -> Vec<String> {
        let (kc, ks) = k_min(design_speed);
        let mut w = Vec::new();
        let rows = self.pvi_table();
        for r in &rows {
            if r.curve_length > 0.0 {
                let need = if r.a < 0.0 { kc } else { ks };
                if r.k + 1e-9 < need {
                    w.push(format!("PVI {} ({}): K = {:.1} menor que el mínimo {:.0} para {:.0} km/h", r.index, r.kind, r.k, need, design_speed));
                }
            } else if r.a.abs() > 1.0 && r.index > 0 && r.index + 1 < rows.len() {
                w.push(format!("PVI {}: cambio de pendiente de {:.2} % sin curva vertical", r.index, r.a));
            }
            if r.grade_out.is_finite() && r.grade_out.abs() > max_grade_pct + 1e-9 {
                w.push(format!("Tramo desde PVI {}: pendiente {:.2} % supera el máximo {:.1} %", r.index, r.grade_out, max_grade_pct));
            }
        }
        for i in 1..rows.len() {
            if rows[i].bvc < rows[i - 1].evc - 1e-6 {
                w.push(format!("Las curvas verticales de los PVI {} y {} se traslapan", i - 1, i));
            }
        }
        w
    }

    pub fn pvi_report(&self) -> String {
        let mut s = String::from("PVI,Abscisa,Cota,Pend. entrada %,Pend. salida %,A %,Long. curva,K,Tipo,PCV,PTV\n");
        for r in self.pvi_table() {
            s += &format!(
                "{},{},{:.3},{:.3},{:.3},{:.3},{:.2},{:.2},{},{},{}\n",
                r.index,
                station_text(r.station),
                r.elevation,
                r.grade_in,
                r.grade_out,
                r.a,
                r.curve_length,
                r.k,
                r.kind,
                station_text(r.bvc),
                station_text(r.evc)
            );
        }
        s
    }
}

fn grade(a: &Pvi, b: &Pvi) -> f64 {
    let d = b.station - a.station;
    if d.abs() < 1e-12 {
        0.0
    } else {
        (b.elevation - a.elevation) / d
    }
}

/// Los PVI ordenados por abscisa (un archivo o una edición pueden traerlos en desorden).
fn in_order(pvis: &[Pvi]) -> std::borrow::Cow<'_, [Pvi]> {
    if pvis.windows(2).all(|w| w[0].station <= w[1].station) {
        return std::borrow::Cow::Borrowed(pvis);
    }
    let mut v = pvis.to_vec();
    v.sort_by(|a, b| a.station.total_cmp(&b.station));
    std::borrow::Cow::Owned(v)
}

pub fn layout_elevation(pvis: &[Pvi], st: f64) -> Option<f64> {
    let pvis = &*in_order(pvis);
    let n = pvis.len();
    if n == 0 {
        return None;
    }
    if st < pvis[0].station - 1e-6 || st > pvis[n - 1].station + 1e-6 {
        return None;
    }
    if n == 1 {
        return Some(pvis[0].elevation);
    }
    // ¿dentro de una curva vertical?
    for i in 1..n - 1 {
        let l = pvis[i].curve_length;
        if l <= 0.0 {
            continue;
        }
        let b = pvis[i].station - l / 2.0;
        let e = pvis[i].station + l / 2.0;
        if st >= b && st <= e {
            let g1 = grade(&pvis[i - 1], &pvis[i]);
            let g2 = grade(&pvis[i], &pvis[i + 1]);
            let zb = pvis[i].elevation - g1 * l / 2.0;
            let x = st - b;
            return Some(zb + g1 * x + (g2 - g1) / (2.0 * l) * x * x);
        }
    }
    for i in 1..n {
        if st <= pvis[i].station + 1e-9 {
            let g = grade(&pvis[i - 1], &pvis[i]);
            return Some(pvis[i - 1].elevation + g * (st - pvis[i - 1].station));
        }
    }
    Some(pvis[n - 1].elevation)
}

/// Rasante automática que sigue el terreno: PVI cada `spacing` m suavizados, con curvas.
pub fn auto_layout(ground: &[(f64, f64)], spacing: f64, curve_len: f64) -> Vec<Pvi> {
    let Some(&(s0, _)) = ground.first() else { return vec![] };
    let Some(&(s1, _)) = ground.last() else { return vec![] };
    let spacing = spacing.max(1.0);
    let mut pvis = Vec::new();
    let mut s = s0;
    while s < s1 - spacing * 0.5 {
        pvis.push(s);
        s += spacing;
    }
    pvis.push(s1);
    pvis.iter()
        .enumerate()
        .map(|(i, &st)| {
            // promedio del terreno en una ventana para suavizar, a pasos iguales (las muestras del
            // terreno caen en los cruces de la TIN y no están repartidas de manera uniforme)
            let w = spacing * 0.5;
            let vals: Vec<f64> = (-10..=10).filter_map(|k| interp_xy(ground, st + w * k as f64 / 10.0)).collect();
            let z = if vals.is_empty() { interp_xy(ground, st).unwrap_or(0.0) } else { vals.iter().sum::<f64>() / vals.len() as f64 };
            let last = i == 0 || i == pvis.len() - 1;
            Pvi { station: st, elevation: (z * 100.0).round() / 100.0, curve_length: if last { 0.0 } else { curve_len.min(spacing * 0.9) } }
        })
        .collect()
}

/// Convierte una lista (abscisa, cota) a puntos de la vista de perfil.
pub fn to_view(pts: &[(f64, f64)], origin: P2, st0: f64, datum: f64, vexag: f64) -> Vec<P2> {
    pts.iter().map(|(s, z)| P2::new(origin.x + (s - st0), origin.y + (z - datum) * vexag)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_curve_math() {
        let pvis = vec![
            Pvi { station: 0.0, elevation: 100.0, curve_length: 0.0 },
            Pvi { station: 200.0, elevation: 104.0, curve_length: 100.0 }, // +2 %
            Pvi { station: 400.0, elevation: 102.0, curve_length: 0.0 },   // -1 %
        ];
        let p = Profile { id: 1, name: "Rasante".into(), alignment_id: 1, kind: ProfileKind::Layout { pvis: pvis.clone() }, color: 1 };
        // en PCV y PTV la cota coincide con las tangentes
        assert!((p.elevation_at(150.0).unwrap() - 103.0).abs() < 1e-9);
        assert!((p.elevation_at(250.0).unwrap() - 103.5).abs() < 1e-9);
        // en el PVI: E = A L / 800 = 3*100/800 = 0.375 por debajo
        assert!((p.elevation_at(200.0).unwrap() - (104.0 - 0.375)).abs() < 1e-9);
        let t = p.pvi_table();
        assert!((t[1].a + 3.0).abs() < 1e-9 && (t[1].k - 33.333).abs() < 1e-2);
        let (st, _) = t[1].high_low.unwrap();
        assert!((st - (150.0 + 2.0 * 100.0 / 3.0)).abs() < 1e-6);
        assert!(p.check(60.0, 10.0).is_empty());
        assert!(!p.check(100.0, 10.0).is_empty());
    }
}
