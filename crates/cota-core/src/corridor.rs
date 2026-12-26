//! Ensamblajes (sección típica), subensamblajes y corredores.
use crate::alignment::Alignment;
use crate::geom::{P2, P3};
use crate::profile::Profile;
use crate::surface::Tin;
use serde::{Deserialize, Serialize};

/// Subensamblaje. Pendientes en m/m: negativas bajan hacia afuera. Taludes como H:V (p. ej. 1.5 = 1.5H:1V).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Subassembly {
    /// Carril de calzada.
    Lane { width: f64, slope: f64, pave_depth: f64 },
    /// Berma.
    Shoulder { width: f64, slope: f64 },
    /// Bordillo: sube `height` en un ancho `width` (cara vertical si width = 0).
    Curb { height: f64, width: f64 },
    /// Andén.
    Sidewalk { width: f64, slope: f64 },
    /// Cuneta en V: talud interior, profundidad y talud exterior (H:V). Solo se coloca en corte si `only_in_cut`.
    Ditch { fore_slope: f64, depth: f64, bottom: f64, back_slope: f64, only_in_cut: bool },
    /// Talud hasta el terreno (corte y relleno, H:V) con ancho máximo de búsqueda.
    Daylight { cut_slope: f64, fill_slope: f64, max_width: f64 },
}

impl Subassembly {
    pub fn label(&self) -> String {
        match self {
            Subassembly::Lane { width, slope, .. } => format!("Carril {:.2} m @ {:.1} %", width, slope * 100.0),
            Subassembly::Shoulder { width, slope } => format!("Berma {:.2} m @ {:.1} %", width, slope * 100.0),
            Subassembly::Curb { height, width } => format!("Bordillo h={:.2} m", height + 0.0 * width),
            Subassembly::Sidewalk { width, slope } => format!("Andén {:.2} m @ {:.1} %", width, slope * 100.0),
            Subassembly::Ditch { depth, .. } => format!("Cuneta prof. {:.2} m", depth),
            Subassembly::Daylight { cut_slope, fill_slope, .. } => format!("Talud C {:.2}:1 / R {:.2}:1", cut_slope, fill_slope),
        }
    }
    pub fn kind_name(&self) -> &'static str {
        match self {
            Subassembly::Lane { .. } => "Carril",
            Subassembly::Shoulder { .. } => "Berma",
            Subassembly::Curb { .. } => "Bordillo",
            Subassembly::Sidewalk { .. } => "Andén",
            Subassembly::Ditch { .. } => "Cuneta",
            Subassembly::Daylight { .. } => "Talud",
        }
    }
    pub fn catalog() -> Vec<Subassembly> {
        vec![
            Subassembly::Lane { width: 3.5, slope: -0.02, pave_depth: 0.45 },
            Subassembly::Shoulder { width: 1.0, slope: -0.04 },
            Subassembly::Curb { height: 0.15, width: 0.0 },
            Subassembly::Sidewalk { width: 1.5, slope: 0.02 },
            Subassembly::Ditch { fore_slope: 2.0, depth: 0.5, bottom: 0.0, back_slope: 1.0, only_in_cut: true },
            Subassembly::Daylight { cut_slope: 1.0, fill_slope: 1.5, max_width: 60.0 },
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Assembly {
    pub id: u64,
    pub name: String,
    pub left: Vec<Subassembly>,
    pub right: Vec<Subassembly>,
}

impl Assembly {
    /// Sección típica de vía rural de dos carriles.
    pub fn rural(id: u64) -> Self {
        let side = vec![
            Subassembly::Lane { width: 3.5, slope: -0.02, pave_depth: 0.45 },
            Subassembly::Shoulder { width: 1.0, slope: -0.04 },
            Subassembly::Ditch { fore_slope: 2.0, depth: 0.5, bottom: 0.0, back_slope: 1.0, only_in_cut: true },
            Subassembly::Daylight { cut_slope: 1.0, fill_slope: 1.5, max_width: 60.0 },
        ];
        Assembly { id, name: "Vía rural 2 carriles".into(), left: side.clone(), right: side }
    }
    /// Sección típica de vía urbana con bordillo y andén.
    pub fn urban(id: u64) -> Self {
        let side = vec![
            Subassembly::Lane { width: 3.25, slope: -0.02, pave_depth: 0.40 },
            Subassembly::Curb { height: 0.15, width: 0.0 },
            Subassembly::Sidewalk { width: 2.0, slope: 0.02 },
            Subassembly::Daylight { cut_slope: 1.0, fill_slope: 1.5, max_width: 30.0 },
        ];
        Assembly { id, name: "Vía urbana con andén".into(), left: side.clone(), right: side }
    }
}

/// Punto de sección: desplazamiento (+ derecha), cota y código.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SecPt {
    pub off: f64,
    pub z: f64,
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorridorSection {
    pub station: f64,
    pub pts: Vec<SecPt>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corridor {
    pub id: u64,
    pub name: String,
    pub layer: String,
    pub alignment_id: u64,
    pub profile_id: u64,
    pub assembly_id: u64,
    pub target_surface_id: Option<u64>,
    pub start: f64,
    pub end: f64,
    pub frequency: f64,
    pub sections: Vec<CorridorSection>,
    pub warnings: Vec<String>,
    /// Peralte aplicado a carriles y bermas (None = bombeo normal en todo el eje).
    #[serde(default)]
    pub superelevation: Option<crate::peralte::Superelevation>,
}

/// Cambia las pendientes de un lado según el peralte. `s` es la pendiente del carril hacia afuera.
fn with_superelevation(subs: &[Subassembly], s: f64, crown: f64) -> Vec<Subassembly> {
    subs.iter()
        .cloned()
        .map(|mut x| {
            match &mut x {
                Subassembly::Lane { slope, .. } => *slope = s,
                // lado bajo: la berma acompaña a la calzada si esta es más inclinada; lado alto: conserva su
                // pendiente con un quiebre máximo de 8 %
                Subassembly::Shoulder { slope, .. } => *slope = if s < -crown { slope.min(s) } else { slope.max(s - 0.08) },
                _ => {}
            }
            x
        })
        .collect()
}

/// Construye un lado de la sección. `dir` = +1 derecha, -1 izquierda.
pub fn build_side(
    subs: &[Subassembly],
    z0: f64,
    dir: f64,
    ground: &dyn Fn(f64) -> Option<f64>,
    side_code: &str,
) -> (Vec<SecPt>, Option<String>) {
    let mut pts = Vec::new();
    let mut off = 0.0f64;
    let mut z = z0;
    let mut warn = None;
    let push = |pts: &mut Vec<SecPt>, off: f64, z: f64, code: &str| pts.push(SecPt { off: off * dir, z, code: format!("{}{}", code, side_code) });
    for s in subs {
        match *s {
            Subassembly::Lane { width, slope, .. } => {
                off += width;
                z += slope * width;
                push(&mut pts, off, z, "BC");
            }
            Subassembly::Shoulder { width, slope } => {
                off += width;
                z += slope * width;
                push(&mut pts, off, z, "BE");
            }
            Subassembly::Curb { height, width } => {
                push(&mut pts, off + 1e-3, z, "PB");
                off += width.max(1e-3) + 1e-3;
                z += height;
                push(&mut pts, off, z, "CB");
            }
            Subassembly::Sidewalk { width, slope } => {
                off += width;
                z += slope * width;
                push(&mut pts, off, z, "AN");
            }
            Subassembly::Ditch { fore_slope, depth, bottom, back_slope, only_in_cut } => {
                let g = ground(off * dir);
                let in_cut = g.map(|g| g > z).unwrap_or(false);
                if only_in_cut && !in_cut {
                    continue;
                }
                off += fore_slope * depth;
                z -= depth;
                push(&mut pts, off, z, "FC");
                if bottom > 0.0 {
                    off += bottom;
                    push(&mut pts, off, z, "FC2");
                }
                off += back_slope * depth;
                z += depth;
                push(&mut pts, off, z, "BCU");
            }
            Subassembly::Daylight { cut_slope, fill_slope, max_width } => {
                let Some(g0) = ground(off * dir) else {
                    warn = Some("terreno no disponible en el borde".into());
                    continue;
                };
                let cut = g0 > z;
                let s = if cut { 1.0 / cut_slope.max(1e-6) } else { -1.0 / fill_slope.max(1e-6) };
                // f(d) = cota del talud - cota del terreno; buscar el cambio de signo
                let f = |d: f64| -> Option<f64> { ground((off + d) * dir).map(|g| z + s * d - g) };
                let step: f64 = 0.5;
                let mut d0 = 0.0;
                let mut f0 = z - g0;
                let mut found = None;
                let mut d = step.min(max_width);
                while max_width > 0.0 {
                    match f(d) {
                        Some(f1) => {
                            if f0 == 0.0 || (f0 < 0.0) != (f1 < 0.0) {
                                // bisección
                                let (mut a, mut b, mut fa) = (d0, d, f0);
                                for _ in 0..50 {
                                    let m = 0.5 * (a + b);
                                    let fm = f(m).unwrap_or(0.0);
                                    if (fa < 0.0) == (fm < 0.0) {
                                        a = m;
                                        fa = fm;
                                    } else {
                                        b = m;
                                    }
                                }
                                found = Some(0.5 * (a + b));
                                break;
                            }
                            d0 = d;
                            f0 = f1;
                        }
                        None => break,
                    }
                    // el último paso llega justo al ancho máximo
                    if d >= max_width {
                        break;
                    }
                    d = (d + step).min(max_width);
                }
                match found {
                    Some(dd) => {
                        off += dd;
                        z += s * dd;
                        push(&mut pts, off, z, if cut { "DC" } else { "DR" });
                    }
                    None => {
                        warn = Some(format!("el talud no encontró el terreno dentro de {:.0} m", max_width));
                        off += max_width.min(10.0);
                        z += s * max_width.min(10.0);
                        push(&mut pts, off, z, "DX");
                    }
                }
            }
        }
    }
    (pts, warn)
}

impl Corridor {
    /// Abscisas de cálculo: cada `frequency`, más inicio/fin y PC/PT/PCV/PTV.
    pub fn stations(&self, al: &Alignment, pr: &Profile) -> Vec<f64> {
        let (ps0, ps1) = pr.station_range().unwrap_or((al.start_station, al.end_station()));
        let s0 = self.start.max(al.start_station).max(ps0);
        let s1 = self.end.min(al.end_station()).min(ps1);
        let mut v = vec![s0, s1];
        // con ejes desmesurados (una escala mal puesta) la frecuencia se abre en vez de agotar la memoria
        let f = self.frequency.max(1.0).max((s1 - s0) / 20_000.0);
        if !f.is_finite() {
            return vec![];
        }
        let mut s = (s0 / f).ceil() * f;
        while s < s1 {
            v.push(s);
            s += f;
        }
        for c in al.curve_table() {
            for x in [c.sta_te, c.sta_pc, c.sta_pt, c.sta_et, c.sta_pc + c.length / 2.0] {
                v.push(x);
            }
        }
        if let Some(se) = &self.superelevation {
            v.extend(se.key_stations());
        }
        if let crate::profile::ProfileKind::Layout { pvis } = &pr.kind {
            for p in pvis {
                v.extend([p.station, p.station - p.curve_length / 2.0, p.station + p.curve_length / 2.0]);
            }
        }
        v.retain(|x| *x >= s0 - 1e-6 && *x <= s1 + 1e-6);
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        v
    }

    pub fn rebuild(&mut self, al: &Alignment, pr: &Profile, asm: &Assembly, ground: Option<&Tin>) {
        self.sections.clear();
        self.warnings.clear();
        for st in self.stations(al, pr) {
            let Some(z0) = pr.elevation_at(st) else { continue };
            let g = |off: f64| -> Option<f64> {
                let t = ground?;
                let (p, _) = al.point_at(st, off)?;
                t.elevation_at(p)
            };
            let (left, right) = match &self.superelevation {
                Some(se) => {
                    let (sl, sr) = se.slopes(st);
                    (with_superelevation(&asm.left, sl, se.crown), with_superelevation(&asm.right, sr, se.crown))
                }
                None => (asm.left.clone(), asm.right.clone()),
            };
            let (r, wr) = build_side(&right, z0, 1.0, &g, "D");
            let (l, wl) = build_side(&left, z0, -1.0, &g, "I");
            for (w, side) in [(wr, "derecho"), (wl, "izquierdo")] {
                if let Some(w) = w {
                    if self.warnings.len() < 50 {
                        self.warnings.push(format!("{} lado {}: {}", crate::geom::station_text(st), side, w));
                    }
                }
            }
            let mut pts: Vec<SecPt> = l.into_iter().rev().collect();
            pts.push(SecPt { off: 0.0, z: z0, code: "EJE".into() });
            pts.extend(r);
            self.sections.push(CorridorSection { station: st, pts });
        }
    }

    /// Puntos 3D de la sección en planta.
    pub fn section_3d(&self, al: &Alignment, sec: &CorridorSection) -> Vec<(P3, String)> {
        sec.pts
            .iter()
            .filter_map(|p| al.point_at(sec.station, p.off).map(|(q, _)| (q.with_z(p.z), p.code.clone())))
            .collect()
    }

    /// Líneas características por código (bordes de calzada, pies de talud, etc.).
    pub fn feature_lines(&self, al: &Alignment) -> Vec<(String, Vec<P3>)> {
        // una línea por código y por tramo continuo: si una sección no tiene el código, la línea se corta
        let mut open: std::collections::BTreeMap<String, Vec<P3>> = Default::default();
        let mut out: Vec<(String, Vec<P3>)> = Vec::new();
        for s in &self.sections {
            let pts = self.section_3d(al, s);
            let codes: std::collections::BTreeSet<String> = pts.iter().map(|p| p.1.clone()).collect();
            let closing: Vec<String> = open.keys().filter(|k| !codes.contains(*k)).cloned().collect();
            for k in closing {
                if let Some(v) = open.remove(&k) {
                    if v.len() >= 2 {
                        out.push((k, v));
                    }
                }
            }
            for (p, code) in pts {
                open.entry(code).or_default().push(p);
            }
        }
        for (k, v) in open {
            if v.len() >= 2 {
                out.push((k, v));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Superficie de la rasante terminada (TIN de los puntos del corredor, con líneas características como quiebres).
    pub fn top_surface(&self, al: &Alignment) -> Tin {
        let mut pts = Vec::new();
        let mut boundary_l: Vec<P2> = Vec::new();
        let mut boundary_r: Vec<P2> = Vec::new();
        for s in &self.sections {
            let p3 = self.section_3d(al, s);
            if let (Some(f), Some(l)) = (p3.first(), p3.last()) {
                boundary_l.push(f.0.xy());
                boundary_r.push(l.0.xy());
            }
            pts.extend(p3.into_iter().map(|x| x.0));
        }
        let breaks: Vec<Vec<P3>> = self
            .feature_lines(al)
            .into_iter()
            .filter(|(c, _)| !c.starts_with('D'))
            .map(|(_, v)| v)
            .collect();
        let mut bd = boundary_r;
        bd.extend(boundary_l.into_iter().rev());
        let boundary = if bd.len() >= 3 { Some(bd) } else { None };
        let max_w = self.sections.iter().map(|s| s.pts.iter().map(|p| p.off.abs()).fold(0.0, f64::max)).fold(0.0, f64::max);
        let (tin, _) = Tin::build(&pts, &breaks, boundary.as_deref(), (self.frequency * 3.0).max(max_w * 0.8).max(20.0));
        tin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_in_fill_and_cut() {
        let subs = vec![
            Subassembly::Lane { width: 3.5, slope: -0.02, pave_depth: 0.4 },
            Subassembly::Daylight { cut_slope: 1.0, fill_slope: 1.5, max_width: 50.0 },
        ];
        // terreno plano 2 m por debajo de la rasante → relleno a 1.5:1
        let (pts, w) = build_side(&subs, 100.0, 1.0, &|_| Some(98.0), "D");
        assert!(w.is_none());
        let last = pts.last().unwrap();
        assert_eq!(last.code, "DRD");
        assert!((last.z - 98.0).abs() < 1e-6);
        let drop = 100.0 - 0.07 - 98.0;
        assert!((last.off - (3.5 + 1.5 * drop)).abs() < 1e-6);
        // terreno 3 m por encima → corte 1:1
        let (pts, _) = build_side(&subs, 100.0, -1.0, &|_| Some(103.0), "I");
        let last = pts.last().unwrap();
        assert_eq!(last.code, "DCI");
        assert!((last.off + (3.5 + 3.07)).abs() < 1e-6);
    }
}
