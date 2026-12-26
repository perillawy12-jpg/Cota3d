//! Peralte y transición del bombeo a lo largo de un eje.
//! Pendientes de carril hacia afuera: negativas bajan (bombeo normal = −b).
use crate::alignment::{max_ramp, min_radius, Alignment};
use crate::geom::interp_xy;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Superelevation {
    /// Bombeo normal (m/m, positivo).
    pub crown: f64,
    /// Ancho de calzada que gira a cada lado del eje (m).
    pub lane: f64,
    pub curves: Vec<SeCurve>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeCurve {
    pub pi_index: usize,
    /// +1 izquierda, −1 derecha.
    pub rot: f64,
    pub radius: f64,
    /// Peralte pleno (m/m). 0 = la curva conserva el bombeo.
    pub e: f64,
    /// Longitud de transición de 0 % al peralte pleno (m).
    pub runoff: f64,
    /// Abscisas donde el carril exterior está a 0 % y donde alcanza el peralte pleno; y las de salida.
    pub zero_in: f64,
    pub full_in: f64,
    pub full_out: f64,
    pub zero_out: f64,
}

/// Peralte por curva con distribución inversamente proporcional al radio: e = e_máx·R_mín/R.
pub fn design_e(r: f64, v: f64, e_max: f64) -> f64 {
    if r <= 0.0 {
        return 0.0;
    }
    e_max * (min_radius(v, e_max) / r).min(1.0)
}

impl Superelevation {
    /// Calcula la tabla. Con espiral la transición ocupa la espiral; sin ella, 70 % en la recta y 30 % en
    /// la curva.
    pub fn compute(al: &Alignment, crown: f64, lane: f64) -> Self {
        let ramp = max_ramp(al.design_speed);
        let curves = al
            .curve_table()
            .into_iter()
            .map(|c| {
                let mut e = design_e(c.radius, al.design_speed, al.e_max);
                // por debajo del bombeo no se peralta: basta la sección normal
                if e < crown {
                    e = 0.0;
                }
                let l = lane * e / ramp;
                let side = |ls: f64, spiral_sta: f64, arc_sta: f64, dir: f64| {
                    if ls > 0.0 {
                        (spiral_sta, arc_sta)
                    } else {
                        (arc_sta - dir * 0.7 * l, arc_sta + dir * 0.3 * l)
                    }
                };
                let (z0, f0) = side(c.spiral_in, c.sta_te, c.sta_pc, 1.0);
                let (z1, f1) = side(c.spiral_out, c.sta_et, c.sta_pt, -1.0);
                let mid = 0.5 * (c.sta_pc + c.sta_pt);
                SeCurve {
                    pi_index: c.pi_index,
                    rot: if c.direction == "Izquierda" { 1.0 } else { -1.0 },
                    radius: c.radius,
                    e,
                    runoff: l,
                    zero_in: z0,
                    full_in: f0.min(mid),
                    full_out: f1.max(mid),
                    zero_out: z1,
                }
            })
            .collect();
        Superelevation { crown, lane, curves }
    }

    /// Vuelve a calcular las abscisas si cambió el eje, conservando los peraltes editados a mano de las
    /// curvas cuyo radio no cambió.
    pub fn sync(&mut self, al: &Alignment) {
        let mut n = Superelevation::compute(al, self.crown, self.lane);
        for c in &mut n.curves {
            if let Some(o) = self.curves.iter().find(|o| o.pi_index == c.pi_index && (o.radius - c.radius).abs() < 1e-6 && o.rot == c.rot) {
                let k = if (c.zero_in - o.zero_in).abs() < 1e-6 && (c.zero_out - o.zero_out).abs() < 1e-6 { o.clone() } else { SeCurve { e: o.e, runoff: o.runoff, ..c.clone() } };
                *c = k;
            }
        }
        *self = n;
    }

    /// Diagrama de pendientes (izquierda, derecha): puntos (abscisa, pendiente hacia afuera).
    pub fn diagram(&self) -> [Vec<(f64, f64)>; 2] {
        let b = self.crown;
        let mut out: [Vec<(f64, f64)>; 2] = [vec![], vec![]];
        let act: Vec<&SeCurve> = self.curves.iter().filter(|c| c.e > 0.0).collect();
        for (i, c) in act.iter().enumerate() {
            // abscisa donde la rampa pasa por la pendiente `s` del carril exterior
            let ramp_in = |s: f64| c.zero_in + (c.full_in - c.zero_in) * s / c.e;
            let ramp_out = |s: f64| c.zero_out + (c.full_out - c.zero_out) * s / c.e;
            // curvas tan próximas que el bombeo normal no alcanza a formarse: se pasa directo de un
            // peralte al otro
            let tight_in = i > 0 && {
                let p = act[i - 1];
                p.zero_out + (p.zero_out - p.full_out) * b / p.e > ramp_in(-b)
            };
            let tight_out = act.get(i + 1).map(|n| ramp_out(-b) > n.zero_in - (n.full_in - n.zero_in) * b / n.e).unwrap_or(false);
            // carril exterior = lado contrario al centro: derecha si gira a la izquierda
            let (outer, inner) = if c.rot > 0.0 { (1, 0) } else { (0, 1) };
            let k = b.min(c.e);
            if !tight_in {
                out[outer].push((ramp_in(-b), -b));
                out[inner].push((ramp_in(k), -b));
            }
            out[outer].extend([(c.full_in, c.e), (c.full_out, c.e)]);
            out[inner].extend([(c.full_in, -c.e), (c.full_out, -c.e)]);
            if !tight_out {
                out[inner].push((ramp_out(k), -b));
                out[outer].push((ramp_out(-b), -b));
            }
        }
        for v in &mut out {
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        out
    }

    /// Pendientes (izquierda, derecha) a una abscisa.
    pub fn slopes(&self, st: f64) -> (f64, f64) {
        let d = self.diagram();
        let f = |v: &Vec<(f64, f64)>| match (v.first(), v.last()) {
            (Some(a), Some(b)) if st > a.0 && st < b.0 => interp_xy(v, st).unwrap_or(-self.crown),
            _ => -self.crown,
        };
        (f(&d[0]), f(&d[1]))
    }

    /// Abscisas donde cambia la sección.
    pub fn key_stations(&self) -> Vec<f64> {
        self.diagram().iter().flatten().map(|p| p.0).collect()
    }

    pub fn check(&self, al: &Alignment) -> Vec<String> {
        let ramp = max_ramp(al.design_speed);
        let mut w = Vec::new();
        for c in self.curves.iter().filter(|c| c.e > 0.0) {
            for (l, t) in [((c.full_in - c.zero_in).abs(), "entrada"), ((c.zero_out - c.full_out).abs(), "salida")] {
                let s = self.lane * c.e / l.max(1e-6);
                if s > ramp * 1.001 {
                    w.push(format!("PI {}: la transición de {} ({:.1} m) da una rampa de {:.2} %, mayor que {:.2} %; hacen falta {:.1} m", c.pi_index, t, l, s * 100.0, ramp * 100.0, c.runoff));
                }
            }
            if c.e > al.e_max + 1e-9 {
                w.push(format!("PI {}: peralte {:.1} % mayor que el máximo {:.1} %", c.pi_index, c.e * 100.0, al.e_max * 100.0));
            }
        }
        w
    }

    pub fn report(&self, al: &Alignment) -> String {
        let st = crate::geom::station_text;
        let mut s = format!("PERALTE — {}\nVelocidad {:.0} km/h · e máx {:.1} % · bombeo {:.1} %\n\n", al.name, al.design_speed, al.e_max * 100.0, self.crown * 100.0);
        s += "PI   Giro   Radio(m)   e(%)   L trans.(m)   0% entrada     e pleno        fin e pleno    0% salida\n";
        for c in &self.curves {
            s += &format!("{:<4} {:<5} {:>9.2} {:>6.1} {:>12.1}   {:<14} {:<14} {:<14} {}\n", c.pi_index, if c.rot > 0.0 { "Izq" } else { "Der" }, c.radius, c.e * 100.0, c.runoff, st(c.zero_in), st(c.full_in), st(c.full_out), st(c.zero_out));
        }
        for w in self.check(al) {
            s += &format!("Atención: {}\n", w);
        }
        s
    }
}
