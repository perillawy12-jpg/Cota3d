//! Ferrocarril: peralte (cant) por curva y líneas de riel a partir de un alineamiento.
use crate::alignment::Alignment;
use crate::geom::P2;

#[derive(Clone, Debug)]
pub struct CantRow {
    pub pi_index: usize,
    pub radius: f64,
    pub sta_pc: f64,
    pub sta_pt: f64,
    /// Peralte de equilibrio (mm).
    pub equilibrium: f64,
    /// Peralte aplicado (mm), limitado al máximo.
    pub applied: f64,
    /// Insuficiencia de peralte (mm).
    pub deficiency: f64,
    /// Longitud mínima de rampa de peralte (m) para la pendiente de rampa dada.
    pub ramp_length: f64,
}

/// Peralte de equilibrio C = G·V² / (g·R) en mm (G entre ejes de riel en mm, V en km/h, R en m).
pub fn equilibrium_cant(gauge_mm: f64, v_kmh: f64, r: f64) -> f64 {
    if r <= 0.0 {
        return 0.0;
    }
    let v = v_kmh / 3.6;
    gauge_mm * v * v / (9.81 * r)
}

/// Tabla de peralte por curva. `ramp` = pendiente de la rampa (mm por m, p. ej. 1.5 = 1:667 aprox.).
pub fn cant_table(a: &Alignment, v_kmh: f64, gauge_mm: f64, max_cant: f64, ramp: f64, round_to: f64) -> Vec<CantRow> {
    // distancia entre ejes de los rieles ≈ trocha + ancho de cabeza (≈ 65 mm)
    let g = gauge_mm + 65.0;
    a.curve_table()
        .into_iter()
        .filter(|c| c.radius > 0.0)
        .map(|c| {
            let eq = equilibrium_cant(g, v_kmh, c.radius);
            let mut applied = (eq * 2.0 / 3.0).min(max_cant);
            if round_to > 0.0 {
                applied = (applied / round_to).round() * round_to;
            }
            CantRow {
                pi_index: c.pi_index,
                radius: c.radius,
                sta_pc: c.sta_pc,
                sta_pt: c.sta_pt,
                equilibrium: eq,
                applied,
                deficiency: (eq - applied).max(0.0),
                ramp_length: if ramp > 0.0 { applied / ramp } else { 0.0 },
            }
        })
        .collect()
}

pub fn cant_report(a: &Alignment, rows: &[CantRow], v_kmh: f64, gauge_mm: f64) -> String {
    let mut s = format!("PERALTE FERROVIARIO — {}\nVelocidad {:.0} km/h · trocha {:.0} mm\n\n", a.name, v_kmh, gauge_mm);
    s += "PI   Radio(m)   Abs. PC        Abs. PT        Equil.(mm)  Aplicado(mm)  Insuf.(mm)  Rampa(m)\n";
    for r in rows {
        s += &format!(
            "{:<4} {:>8.1}   {:<14} {:<14} {:>10.1}  {:>12.0}  {:>10.1}  {:>8.1}\n",
            r.pi_index,
            r.radius,
            crate::geom::station_text(r.sta_pc),
            crate::geom::station_text(r.sta_pt),
            r.equilibrium,
            r.applied,
            r.deficiency,
            r.ramp_length
        );
    }
    s
}

/// Líneas de riel izquierdo, eje y derecho cada `step` m (a ± trocha/2 del eje).
pub fn rail_lines(a: &Alignment, gauge_mm: f64, step: f64) -> [Vec<P2>; 3] {
    let h = gauge_mm / 2000.0;
    let (s0, s1) = (a.start_station, a.end_station());
    let n = (((s1 - s0) / step.max(0.1)).ceil() as usize).clamp(1, 200_000);
    let mut out: [Vec<P2>; 3] = Default::default();
    for i in 0..=n {
        let st = s0 + (s1 - s0) * i as f64 / n as f64;
        for (k, off) in [-h, 0.0, h].iter().enumerate() {
            if let Some((p, _)) = a.point_at(st, *off) {
                out[k].push(p);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cant_formula() {
        // 1500 mm entre ejes, 100 km/h, R = 1000 m → ≈ 118 mm (la conocida 11.8 V²/R)
        let c = equilibrium_cant(1500.0, 100.0, 1000.0);
        assert!((c - 118.0).abs() < 1.0, "{c}");
        let a = Alignment::new(1, "Vía", &[P2::new(0., 0.), P2::new(500., 0.), P2::new(1000., 400.)], 600.0);
        let t = cant_table(&a, 80.0, 1435.0, 150.0, 1.5, 5.0);
        assert_eq!(t.len(), 1);
        assert!(t[0].applied <= 150.0 && t[0].applied > 0.0 && (t[0].applied % 5.0).abs() < 1e-9);
        let l = rail_lines(&a, 1435.0, 10.0);
        assert!(l[0].len() > 10 && l[0][0].dist(l[2][0]) - 1.435 < 1e-6);
    }
}
