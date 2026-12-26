//! Redes de tubería por gravedad (alcantarillado) y a presión (acueducto).
use crate::geom::{P2, P3};
use crate::surface::Tin;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkKind {
    Sanitary,
    Storm,
    Combined,
}

impl NetworkKind {
    pub fn label(self) -> &'static str {
        match self {
            NetworkKind::Sanitary => "Sanitario",
            NetworkKind::Storm => "Pluvial",
            NetworkKind::Combined => "Combinado",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StructureKind {
    Manhole,
    Inlet,
    Outfall,
    Junction,
}

impl StructureKind {
    pub fn label(self) -> &'static str {
        match self {
            StructureKind::Manhole => "Pozo",
            StructureKind::Inlet => "Sumidero",
            StructureKind::Outfall => "Descarga",
            StructureKind::Junction => "Cámara",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Structure {
    pub id: u64,
    pub name: String,
    pub kind: StructureKind,
    pub p: P2,
    pub rim: f64,
    /// Diámetro interior (m).
    pub diameter: f64,
    /// Profundidad de cámara bajo la batea de salida (m).
    pub sump: f64,
    /// Caudal que entra en este punto (L/s), p. ej. aguas residuales o escorrentía local.
    pub inflow: f64,
    /// Área aferente (ha) y coeficiente de escorrentía para el método racional.
    pub area_ha: f64,
    pub runoff_c: f64,
    pub rim_locked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pipe {
    pub id: u64,
    pub name: String,
    pub from: u64,
    pub to: u64,
    /// Diámetro interior (m).
    pub diameter: f64,
    pub material: String,
    pub manning_n: f64,
    pub inv_start: f64,
    pub inv_end: f64,
    pub inverts_locked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DesignRules {
    pub min_cover: f64,
    pub max_cover: f64,
    pub min_slope: f64,
    pub max_slope: f64,
    pub min_diameter: f64,
    pub min_velocity: f64,
    pub max_velocity: f64,
    pub max_depth_ratio: f64,
    /// Caída mínima en estructura entre batea de entrada y salida (m).
    pub drop_in_structure: f64,
    /// Intensidad de lluvia (mm/h) para el método racional (si es 0 se usa el caudal de entrada).
    pub rain_intensity: f64,
}

impl DesignRules {
    /// Valores típicos RAS 0330 de 2017 para alcantarillado sanitario (editables).
    pub fn sanitary() -> Self {
        DesignRules {
            min_cover: 1.2,
            max_cover: 5.0,
            min_slope: 0.005,
            max_slope: 0.15,
            min_diameter: 0.17,
            min_velocity: 0.45,
            max_velocity: 5.0,
            max_depth_ratio: 0.85,
            drop_in_structure: 0.03,
            rain_intensity: 0.0,
        }
    }
    pub fn storm() -> Self {
        DesignRules {
            min_cover: 1.2,
            max_cover: 5.0,
            min_slope: 0.005,
            max_slope: 0.15,
            min_diameter: 0.26,
            min_velocity: 0.75,
            max_velocity: 5.0,
            max_depth_ratio: 0.93,
            drop_in_structure: 0.03,
            rain_intensity: 80.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PipeNetwork {
    pub id: u64,
    pub name: String,
    pub layer: String,
    pub kind: NetworkKind,
    pub surface_id: Option<u64>,
    pub structures: Vec<Structure>,
    pub pipes: Vec<Pipe>,
    pub rules: DesignRules,
    pub next_part: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PipeResult {
    pub pipe_id: u64,
    pub length: f64,
    pub slope: f64,
    pub q_design: f64,
    pub q_full: f64,
    pub v_full: f64,
    pub depth_ratio: f64,
    pub velocity: f64,
    pub cover_start: f64,
    pub cover_end: f64,
    pub issues: Vec<String>,
}

/// Área y radio hidráulico de un círculo de diámetro d con lámina y.
pub fn circ_section(d: f64, y: f64) -> (f64, f64) {
    let r = d / 2.0;
    let y = y.clamp(0.0, d);
    let theta = 2.0 * ((r - y) / r).clamp(-1.0, 1.0).acos(); // ángulo central mojado
    let a = r * r * (theta - theta.sin()) / 2.0;
    let p = r * theta;
    (a, if p > 0.0 { a / p } else { 0.0 })
}

/// Manning: caudal (m³/s) para lámina y.
pub fn manning_q(d: f64, y: f64, n: f64, s: f64) -> f64 {
    let (a, rh) = circ_section(d, y);
    if s <= 0.0 || n <= 0.0 {
        return 0.0;
    }
    a * rh.powf(2.0 / 3.0) * s.sqrt() / n
}

/// Relación y/D para un caudal dado (bisección por debajo del máximo ~0.938).
pub fn depth_for_flow(d: f64, n: f64, s: f64, q: f64) -> Option<f64> {
    if q <= 0.0 {
        return Some(0.0);
    }
    let ymax = 0.938 * d;
    if manning_q(d, ymax, n, s) < q {
        return None; // sobrecargado
    }
    let (mut a, mut b) = (0.0, ymax);
    for _ in 0..60 {
        let m = 0.5 * (a + b);
        if manning_q(d, m, n, s) < q {
            a = m;
        } else {
            b = m;
        }
    }
    Some(0.5 * (a + b) / d)
}

/// Tiempo de concentración de Kirpich (min). L en m, S en m/m.
pub fn tc_kirpich(l: f64, s: f64) -> f64 {
    0.0195 * l.powf(0.77) * s.max(1e-6).powf(-0.385)
}

/// Tiempo de concentración FAA (min). L en m, S en m/m, C coef. de escorrentía.
pub fn tc_faa(l: f64, s: f64, c: f64) -> f64 {
    3.26 * (1.1 - c) * l.sqrt() / (s * 100.0).max(1e-6).powf(1.0 / 3.0)
}

/// Método racional: Q (L/s) = C·i·A / 0.36, con i en mm/h y A en ha.
pub fn rational_q(c: f64, i_mm_h: f64, a_ha: f64) -> f64 {
    c * i_mm_h * a_ha / 0.36
}

impl PipeNetwork {
    pub fn new(id: u64, name: &str, kind: NetworkKind) -> Self {
        PipeNetwork {
            id,
            name: name.into(),
            layer: match kind {
                NetworkKind::Storm => "C-STRM".into(),
                _ => "C-SSWR".into(),
            },
            kind,
            surface_id: None,
            structures: vec![],
            pipes: vec![],
            rules: if kind == NetworkKind::Storm { DesignRules::storm() } else { DesignRules::sanitary() },
            next_part: 1,
        }
    }

    pub fn structure(&self, id: u64) -> Option<&Structure> {
        self.structures.iter().find(|s| s.id == id)
    }

    pub fn add_structure(&mut self, p: P2, rim: f64, kind: StructureKind) -> u64 {
        let id = self.next_part;
        self.next_part += 1;
        let n = self.structures.len() + 1;
        let prefix = match kind {
            StructureKind::Manhole => "PZ",
            StructureKind::Inlet => "SU",
            StructureKind::Outfall => "DE",
            StructureKind::Junction => "CA",
        };
        self.structures.push(Structure {
            id,
            name: format!("{}-{}", prefix, n),
            kind,
            p,
            rim,
            diameter: 1.2,
            sump: 0.0,
            inflow: if self.kind == NetworkKind::Sanitary { 1.5 } else { 0.0 },
            area_ha: if self.kind == NetworkKind::Storm { 0.2 } else { 0.0 },
            runoff_c: 0.7,
            rim_locked: false,
        });
        id
    }

    pub fn add_pipe(&mut self, from: u64, to: u64, diameter: f64) -> u64 {
        let id = self.next_part;
        self.next_part += 1;
        let n = self.pipes.len() + 1;
        let (rf, rt) = (self.structure(from).map(|s| s.rim).unwrap_or(0.0), self.structure(to).map(|s| s.rim).unwrap_or(0.0));
        let cov = self.rules.min_cover;
        let diameter = diameter.max(self.rules.min_diameter);
        self.pipes.push(Pipe {
            id,
            name: format!("T-{}", n),
            from,
            to,
            diameter,
            material: "PVC".into(),
            manning_n: 0.010,
            inv_start: rf - cov - diameter,
            inv_end: rt - cov - diameter,
            inverts_locked: false,
        });
        id
    }

    pub fn pipe_length(&self, p: &Pipe) -> f64 {
        match (self.structure(p.from), self.structure(p.to)) {
            (Some(a), Some(b)) => a.p.dist(b.p),
            _ => 0.0,
        }
    }

    /// Ajusta cotas de tapa a la superficie.
    pub fn rims_from_surface(&mut self, tin: &Tin) {
        for s in &mut self.structures {
            if !s.rim_locked {
                if let Some(z) = tin.elevation_at(s.p) {
                    s.rim = z;
                }
            }
        }
    }

    /// Tubo con sus dos estructuras presentes y distintas.
    fn valid(&self, p: &Pipe) -> bool {
        p.from != p.to && self.structure(p.from).is_some() && self.structure(p.to).is_some()
    }

    /// Orden de aguas arriba a aguas abajo (Kahn). Lo que está en un ciclo, o aguas abajo de uno, no aparece.
    fn topo_order(&self) -> Vec<u64> {
        let mut indeg: HashMap<u64, usize> = self.structures.iter().map(|s| (s.id, 0)).collect();
        let mut out: HashMap<u64, Vec<u64>> = HashMap::new();
        for p in self.pipes.iter().filter(|p| self.valid(p)) {
            *indeg.entry(p.to).or_insert(0) += 1;
            out.entry(p.from).or_default().push(p.to);
        }
        let mut q: VecDeque<u64> = self.structures.iter().filter(|s| indeg[&s.id] == 0).map(|s| s.id).collect();
        let mut order = Vec::new();
        while let Some(s) = q.pop_front() {
            order.push(s);
            for to in out.get(&s).into_iter().flatten() {
                let e = indeg.get_mut(to).unwrap();
                *e -= 1;
                if *e == 0 {
                    q.push_back(*to);
                }
            }
        }
        order
    }

    /// Tubos cuyo caudal no se puede acumular porque están en un ciclo o aguas abajo de uno.
    pub fn in_cycle(&self) -> std::collections::HashSet<u64> {
        let ok: std::collections::HashSet<u64> = self.topo_order().into_iter().collect();
        self.pipes.iter().filter(|p| self.valid(p) && !ok.contains(&p.from)).map(|p| p.id).collect()
    }

    /// Caudal de diseño acumulado por tubo (L/s).
    pub fn design_flows(&self) -> HashMap<u64, f64> {
        let mut at: HashMap<u64, f64> = HashMap::new();
        let mut area: HashMap<u64, (f64, f64)> = HashMap::new(); // sum C*A, sum A
        let mut flows = HashMap::new();
        for sid in self.topo_order() {
            let s = self.structure(sid).unwrap();
            let incoming = *at.get(&sid).unwrap_or(&0.0) + s.inflow;
            let (ca, a) = area.get(&sid).copied().unwrap_or((0.0, 0.0));
            let (ca, a) = (ca + s.runoff_c * s.area_ha, a + s.area_ha);
            let rational = if self.rules.rain_intensity > 0.0 { rational_q(1.0, self.rules.rain_intensity, ca) } else { 0.0 };
            let outs: Vec<&Pipe> = self.pipes.iter().filter(|p| p.from == sid && self.valid(p)).collect();
            let k = outs.len().max(1) as f64;
            for p in outs {
                let q = (incoming + rational) / k;
                flows.insert(p.id, q);
                *at.entry(p.to).or_insert(0.0) += incoming / k;
                let e = area.entry(p.to).or_insert((0.0, 0.0));
                e.0 += ca / k;
                e.1 += a / k;
            }
        }
        flows
    }

    /// Calcula bateas automáticamente según reglas (cobertura y pendiente mínimas, caída en pozo).
    pub fn auto_inverts(&mut self) {
        let order = self.topo_order();
        let rules = self.rules.clone();
        let mut lowest_in: HashMap<u64, f64> = HashMap::new();
        for sid in order {
            let s = self.structure(sid).unwrap().clone();
            let out_ids: Vec<usize> = self.pipes.iter().enumerate().filter(|(_, p)| p.from == sid && self.valid(p)).map(|(i, _)| i).collect();
            for i in out_ids {
                let len = self.pipe_length(&self.pipes[i]);
                let to = self.structure(self.pipes[i].to).unwrap().clone();
                let p = &mut self.pipes[i];
                if p.inverts_locked {
                    let e = lowest_in.entry(p.to).or_insert(f64::INFINITY);
                    *e = e.min(p.inv_end);
                    continue;
                }
                let d = p.diameter;
                let by_cover = s.rim - rules.min_cover - d;
                let start = match lowest_in.get(&sid) {
                    Some(z) => by_cover.min(z - rules.drop_in_structure),
                    None => by_cover,
                };
                let end_cover = to.rim - rules.min_cover - d;
                // si el terreno baja más de lo que permite la pendiente máxima, el tubo tiene que arrancar más
                // hondo (pozo con caída); antes salía por encima del terreno
                let start = start.min(end_cover + rules.max_slope * len);
                let end = (start - rules.min_slope * len).min(end_cover).max(start - rules.max_slope * len);
                p.inv_start = start;
                p.inv_end = end;
                let e = lowest_in.entry(p.to).or_insert(f64::INFINITY);
                *e = e.min(end);
            }
        }
        for s in &mut self.structures {
            let mut lo: f64 = f64::INFINITY;
            for p in &self.pipes {
                if p.from == s.id {
                    lo = lo.min(p.inv_start);
                }
                if p.to == s.id {
                    lo = lo.min(p.inv_end);
                }
            }
            if lo.is_finite() {
                s.sump = 0.0;
            }
        }
    }

    /// Cota de fondo de estructura (batea más baja).
    pub fn structure_invert(&self, sid: u64) -> Option<f64> {
        self.pipes
            .iter()
            .filter_map(|p| if p.from == sid { Some(p.inv_start) } else if p.to == sid { Some(p.inv_end) } else { None })
            .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |x| x.min(b))))
            .map(|z| z - self.structure(sid).map(|s| s.sump).unwrap_or(0.0))
    }

    /// Hidráulica y chequeo de reglas para todos los tubos.
    pub fn analyze(&self) -> Vec<PipeResult> {
        let flows = self.design_flows();
        let cyc = self.in_cycle();
        let r = &self.rules;
        let mut out = Vec::new();
        for p in &self.pipes {
            let l = self.pipe_length(p);
            let s = if l > 0.0 { (p.inv_start - p.inv_end) / l } else { 0.0 };
            let q_full = manning_q(p.diameter, p.diameter, p.manning_n, s) * 1000.0;
            let a_full = PI * p.diameter * p.diameter / 4.0;
            let v_full = if a_full > 0.0 { q_full / 1000.0 / a_full } else { 0.0 };
            let q = *flows.get(&p.id).unwrap_or(&0.0);
            let mut res = PipeResult { pipe_id: p.id, length: l, slope: s, q_design: q, q_full, v_full, ..Default::default() };
            match depth_for_flow(p.diameter, p.manning_n, s, q / 1000.0) {
                Some(yd) => {
                    res.depth_ratio = yd;
                    let (a, _) = circ_section(p.diameter, yd * p.diameter);
                    res.velocity = if a > 0.0 { q / 1000.0 / a } else { 0.0 };
                }
                None => {
                    res.depth_ratio = 1.0;
                    res.velocity = v_full;
                    res.issues.push(format!("Sobrecargado: Q = {:.1} L/s > capacidad {:.1} L/s", q, q_full));
                }
            }
            if !self.valid(p) {
                res.issues.push("Tubo sin estructura en un extremo".into());
                out.push(res);
                continue;
            }
            if cyc.contains(&p.id) {
                res.issues.push("La red tiene un ciclo aquí o aguas arriba: el caudal no se puede acumular (revise el sentido de los tubos)".into());
            }
            if self.pipes.iter().any(|u| u.to == p.from && u.diameter > p.diameter + 1e-9) {
                res.issues.push("Diámetro menor que el del tubo que llega de aguas arriba".into());
            }
            let (sa, sb) = (self.structure(p.from), self.structure(p.to));
            res.cover_start = sa.map(|x| x.rim - p.inv_start - p.diameter).unwrap_or(0.0);
            res.cover_end = sb.map(|x| x.rim - p.inv_end - p.diameter).unwrap_or(0.0);
            if s <= 0.0 {
                res.issues.push("Pendiente nula o negativa".into());
            } else if s + 1e-9 < r.min_slope {
                res.issues.push(format!("Pendiente {:.2} % menor que la mínima {:.2} %", s * 100.0, r.min_slope * 100.0));
            }
            if s > r.max_slope + 1e-9 {
                res.issues.push(format!("Pendiente {:.2} % mayor que la máxima {:.2} %", s * 100.0, r.max_slope * 100.0));
            }
            if res.cover_start.min(res.cover_end) + 1e-6 < r.min_cover {
                res.issues.push(format!("Cobertura {:.2} m menor que la mínima {:.2} m", res.cover_start.min(res.cover_end), r.min_cover));
            }
            if res.cover_start.max(res.cover_end) > r.max_cover + 1e-6 {
                res.issues.push(format!("Profundidad excesiva: cobertura {:.2} m > {:.2} m", res.cover_start.max(res.cover_end), r.max_cover));
            }
            if p.diameter + 1e-9 < r.min_diameter {
                res.issues.push(format!("Diámetro {:.0} mm menor que el mínimo {:.0} mm", p.diameter * 1000.0, r.min_diameter * 1000.0));
            }
            if q > 0.0 && res.velocity < r.min_velocity && res.depth_ratio < 1.0 {
                res.issues.push(format!("Velocidad {:.2} m/s menor que la mínima {:.2} m/s", res.velocity, r.min_velocity));
            }
            if res.velocity > r.max_velocity {
                res.issues.push(format!("Velocidad {:.2} m/s mayor que la máxima {:.2} m/s", res.velocity, r.max_velocity));
            }
            if res.depth_ratio > r.max_depth_ratio && res.depth_ratio < 1.0 {
                res.issues.push(format!("Relación y/D {:.2} mayor que {:.2}", res.depth_ratio, r.max_depth_ratio));
            }
            out.push(res);
        }
        out
    }

    /// Diseño automático de diámetros: el menor comercial que cumple capacidad y y/D, sin disminuir nunca
    /// respecto a lo que llega de aguas arriba.
    pub fn size_pipes(&mut self, commercial: &[f64]) {
        for _ in 0..4 {
            let flows = self.design_flows();
            for sid in self.topo_order() {
                let arriving = self.pipes.iter().filter(|p| p.to == sid && self.valid(p)).map(|p| p.diameter).fold(self.rules.min_diameter, f64::max);
                for i in 0..self.pipes.len() {
                    if self.pipes[i].from != sid || !self.valid(&self.pipes[i]) {
                        continue;
                    }
                    let p = &self.pipes[i];
                    let len = self.pipe_length(p);
                    let slope = if len > 0.0 { (p.inv_start - p.inv_end) / len } else { 0.0 };
                    if slope <= 0.0 {
                        continue;
                    }
                    let q = flows.get(&p.id).copied().unwrap_or(0.0) / 1000.0;
                    let fits = |d: f64| depth_for_flow(d, p.manning_n, slope, q).map(|y| y <= self.rules.max_depth_ratio).unwrap_or(false);
                    let mut opts: Vec<f64> = commercial.iter().copied().filter(|d| *d + 1e-9 >= arriving).collect();
                    opts.sort_by(|a, b| a.total_cmp(b));
                    // si ninguno alcanza queda el mayor y `analyze` lo reporta como sobrecargado
                    if let Some(d) = opts.iter().copied().find(|d| fits(*d)).or_else(|| opts.last().copied()) {
                        self.pipes[i].diameter = d;
                    }
                }
            }
            self.auto_inverts();
        }
    }

    /// Cobertura en todo el recorrido contra el terreno, no solo en los pozos (una vaguada en medio del
    /// tramo puede dejar el tubo al aire). Devuelve (tubo, cobertura mínima, distancia desde el inicio).
    pub fn cover_along(&self, tin: &Tin) -> Vec<(u64, f64, f64)> {
        let mut out = Vec::new();
        for p in &self.pipes {
            let (Some(a), Some(b)) = (self.structure(p.from), self.structure(p.to)) else { continue };
            let l = a.p.dist(b.p);
            let worst = tin
                .cut(a.p, b.p)
                .into_iter()
                .flatten()
                .map(|(s, z)| (z - (p.inv_start + (p.inv_end - p.inv_start) * s / l + p.diameter), s))
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((c, s)) = worst {
                out.push((p.id, c, s));
            }
        }
        out
    }

    pub fn report(&self) -> String {
        let res = self.analyze();
        let mut s = String::from("Tubo,Desde,Hasta,Longitud m,Diametro mm,Material,n,Batea inicio,Batea fin,Pendiente %,Q diseno L/s,Q lleno L/s,V lleno m/s,y/D,V real m/s,Cob. inicio,Cob. fin,Observaciones\n");
        for (p, r) in self.pipes.iter().zip(res.iter()) {
            let name = |id| self.structure(id).map(|s| s.name.clone()).unwrap_or_default();
            s += &format!(
                "{},{},{},{:.2},{:.0},{},{:.3},{:.3},{:.3},{:.3},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{}\n",
                p.name,
                name(p.from),
                name(p.to),
                r.length,
                p.diameter * 1000.0,
                p.material,
                p.manning_n,
                p.inv_start,
                p.inv_end,
                r.slope * 100.0,
                r.q_design,
                r.q_full,
                r.v_full,
                r.depth_ratio,
                r.velocity,
                r.cover_start,
                r.cover_end,
                if r.issues.is_empty() { "Cumple".to_string() } else { r.issues.join(" | ") }
            );
        }
        s += "\nEstructura,Tipo,Este,Norte,Cota tapa,Cota fondo,Profundidad\n";
        for st in &self.structures {
            let inv = self.structure_invert(st.id).unwrap_or(st.rim);
            s += &format!("{},{},{:.3},{:.3},{:.3},{:.3},{:.2}\n", st.name, st.kind.label(), st.p.x, st.p.y, st.rim, inv, st.rim - inv);
        }
        s
    }

    /// Recorrido de tubos desde una estructura hasta la descarga (para el perfil).
    pub fn path_downstream(&self, from: u64) -> Vec<u64> {
        let mut path = Vec::new();
        let mut cur = from;
        let mut guard = 0;
        while let Some(p) = self.pipes.iter().find(|p| p.from == cur) {
            path.push(p.id);
            cur = p.to;
            guard += 1;
            if guard > 10_000 {
                break;
            }
        }
        path
    }
}

pub const COMMERCIAL_DIAMETERS: [f64; 14] = [0.17, 0.20, 0.25, 0.29, 0.33, 0.38, 0.45, 0.53, 0.61, 0.69, 0.76, 0.84, 0.91, 1.07];

// ---------------- Redes a presión ----------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FittingKind {
    Source,
    Tee,
    Elbow,
    Valve,
    Hydrant,
    Reducer,
    EndCap,
    Junction,
}

impl FittingKind {
    pub fn label(self) -> &'static str {
        match self {
            FittingKind::Source => "Fuente/Tanque",
            FittingKind::Tee => "Tee",
            FittingKind::Elbow => "Codo",
            FittingKind::Valve => "Válvula",
            FittingKind::Hydrant => "Hidrante",
            FittingKind::Reducer => "Reducción",
            FittingKind::EndCap => "Tapón",
            FittingKind::Junction => "Nudo",
        }
    }
    pub const ALL: [FittingKind; 8] = [
        FittingKind::Junction,
        FittingKind::Source,
        FittingKind::Tee,
        FittingKind::Elbow,
        FittingKind::Valve,
        FittingKind::Hydrant,
        FittingKind::Reducer,
        FittingKind::EndCap,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PressureNode {
    pub id: u64,
    pub name: String,
    pub kind: FittingKind,
    pub p: P2,
    pub ground: f64,
    /// Demanda (L/s). En la fuente: cota piezométrica (m).
    pub demand: f64,
    pub head: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PressurePipe {
    pub id: u64,
    pub name: String,
    pub from: u64,
    pub to: u64,
    pub diameter: f64,
    pub material: String,
    pub hazen_c: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PressureNetwork {
    pub id: u64,
    pub name: String,
    pub layer: String,
    pub surface_id: Option<u64>,
    pub cover: f64,
    pub min_pressure: f64,
    pub max_pressure: f64,
    pub nodes: Vec<PressureNode>,
    pub pipes: Vec<PressurePipe>,
    pub next_part: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PressureResult {
    pub pipe_flows: Vec<(u64, f64, f64, f64)>, // id, Q L/s, V m/s, hf m
    pub node_pressure: Vec<(u64, f64, f64)>,   // id, HGL, presión m.c.a.
    pub issues: Vec<String>,
}

/// Hazen-Williams: pérdida (m) para Q m³/s, L m, D m.
pub fn hazen_hf(q: f64, l: f64, d: f64, c: f64) -> f64 {
    if d <= 0.0 || c <= 0.0 {
        return 0.0;
    }
    10.67 * l * q.abs().powf(1.852) / (c.powf(1.852) * d.powf(4.87))
}

/// Matriz simétrica definida positiva guardada por perfil (skyline), resuelta por Cholesky.
struct Skyline {
    first: Vec<usize>,
    rows: Vec<Vec<f64>>,
}
impl Skyline {
    fn new(n: usize, pairs: impl Iterator<Item = (usize, usize)>) -> Self {
        let mut first: Vec<usize> = (0..n).collect();
        for (a, b) in pairs {
            if a != usize::MAX && b != usize::MAX {
                let (lo, hi) = (a.min(b), a.max(b));
                first[hi] = first[hi].min(lo);
            }
        }
        let rows = (0..n).map(|i| vec![0.0; i - first[i] + 1]).collect();
        Skyline { first, rows }
    }
    fn add(&mut self, i: usize, j: usize, v: f64) {
        let f = self.first[i];
        self.rows[i][j - f] += v;
    }
    fn solve(&mut self, b: &mut [f64]) -> bool {
        let n = self.rows.len();
        for i in 0..n {
            let fi = self.first[i];
            for j in fi..=i {
                let fj = self.first[j];
                let k0 = fi.max(fj);
                let (head, tail) = self.rows.split_at_mut(i);
                let ri = &mut tail[0];
                let s: f64 = if j == i {
                    (k0..j).map(|k| ri[k - fi] * ri[k - fi]).sum()
                } else {
                    let rj = &head[j];
                    (k0..j).map(|k| ri[k - fi] * rj[k - fj]).sum()
                };
                let v = ri[j - fi] - s;
                if j == i {
                    if !(v > 0.0) {
                        return false;
                    }
                    ri[j - fi] = v.sqrt();
                } else {
                    ri[j - fi] = v / head[j][j - fj];
                }
            }
        }
        for i in 0..n {
            let f = self.first[i];
            let s: f64 = (f..i).map(|k| self.rows[i][k - f] * b[k]).sum();
            b[i] = (b[i] - s) / self.rows[i][i - f];
        }
        for i in (0..n).rev() {
            let f = self.first[i];
            b[i] /= self.rows[i][i - f];
            for k in f..i {
                b[k] -= self.rows[i][k - f] * b[i];
            }
        }
        b.iter().all(|v| v.is_finite())
    }
}

impl PressureNetwork {
    pub fn new(id: u64, name: &str) -> Self {
        PressureNetwork {
            id,
            name: name.into(),
            layer: "C-WATR".into(),
            surface_id: None,
            cover: 1.0,
            min_pressure: 15.0,
            max_pressure: 50.0,
            nodes: vec![],
            pipes: vec![],
            next_part: 1,
        }
    }
    pub fn node(&self, id: u64) -> Option<&PressureNode> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn add_node(&mut self, p: P2, ground: f64, kind: FittingKind) -> u64 {
        let id = self.next_part;
        self.next_part += 1;
        let n = self.nodes.len() + 1;
        self.nodes.push(PressureNode {
            id,
            name: format!("N-{}", n),
            kind,
            p,
            ground,
            demand: if kind == FittingKind::Source { 0.0 } else { 0.5 },
            head: if kind == FittingKind::Source { ground + 40.0 } else { 0.0 },
        });
        id
    }
    pub fn add_pipe(&mut self, from: u64, to: u64, diameter: f64) -> u64 {
        let id = self.next_part;
        self.next_part += 1;
        let n = self.pipes.len() + 1;
        self.pipes.push(PressurePipe { id, name: format!("TP-{}", n), from, to, diameter, material: "PVC RDE 21".into(), hazen_c: 150.0 });
        id
    }
    pub fn pipe_len(&self, p: &PressurePipe) -> f64 {
        match (self.node(p.from), self.node(p.to)) {
            (Some(a), Some(b)) => a.p.dist(b.p),
            _ => 0.0,
        }
    }
    pub fn grounds_from_surface(&mut self, tin: &Tin) {
        for n in &mut self.nodes {
            if let Some(z) = tin.elevation_at(n.p) {
                n.ground = z;
            }
        }
    }
    /// Cota de eje del tubo en un nodo.
    pub fn centerline_z(&self, node: &PressureNode, d: f64) -> f64 {
        node.ground - self.cover - d / 2.0
    }

    /// Chequeo de cobertura a lo largo de cada tubo contra la superficie.
    pub fn check_cover(&self, tin: &Tin) -> Vec<String> {
        let mut w = Vec::new();
        for p in &self.pipes {
            let (Some(a), Some(b)) = (self.node(p.from), self.node(p.to)) else { continue };
            let za = self.centerline_z(a, p.diameter);
            let zb = self.centerline_z(b, p.diameter);
            let l = a.p.dist(b.p);
            let mut worst = f64::INFINITY;
            for (s, g) in tin.cut(a.p, b.p).into_iter().flatten() {
                let top = za + (zb - za) * s / l + p.diameter / 2.0;
                worst = worst.min(g - top);
            }
            if worst.is_finite() && worst + 1e-6 < self.cover {
                w.push(format!("{}: cobertura mínima {:.2} m < {:.2} m", p.name, worst, self.cover));
            }
        }
        w
    }

    /// Análisis hidráulico de la red completa: mallas, ramales y varias fuentes (método del gradiente,
    /// el mismo planteamiento de EPANET, con pérdidas de Hazen-Williams).
    /// El caudal es positivo en el sentido «desde → hasta» con que se dibujó el tubo.
    pub fn analyze(&self) -> PressureResult {
        const N: f64 = 1.852;
        let mut res = PressureResult::default();
        let sources: Vec<&PressureNode> = self.nodes.iter().filter(|n| n.kind == FittingKind::Source).collect();
        if sources.is_empty() {
            res.issues.push("La red no tiene fuente (tanque o conexión)".into());
            return res;
        }
        let pos: HashMap<u64, usize> = self.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        // tubos utilizables: (índice, desde, hasta, K) con hf = K·Q^1.852
        let mut links: Vec<(usize, usize, usize, f64)> = Vec::new();
        for (i, p) in self.pipes.iter().enumerate() {
            match (pos.get(&p.from), pos.get(&p.to)) {
                (Some(&a), Some(&b)) if a != b && p.diameter > 0.0 && p.hazen_c > 0.0 => {
                    links.push((i, a, b, hazen_hf(1.0, self.pipe_len(p).max(0.01), p.diameter, p.hazen_c)));
                }
                _ => res.issues.push(format!("{}: tubo sin nudos, sin diámetro o sin coeficiente; no entra al cálculo", p.name)),
            }
        }
        let mut adj: Vec<Vec<(usize, usize)>> = vec![vec![]; self.nodes.len()];
        for (l, (_, a, b, _)) in links.iter().enumerate() {
            adj[*a].push((*b, l));
            adj[*b].push((*a, l));
        }
        // nudos alcanzables desde alguna fuente, en orden BFS (reduce el ancho de banda de la matriz)
        let mut order: Vec<usize> = Vec::new();
        let mut reach = vec![false; self.nodes.len()];
        let mut q: VecDeque<usize> = sources.iter().map(|s| pos[&s.id]).collect();
        q.iter().for_each(|i| reach[*i] = true);
        while let Some(i) = q.pop_front() {
            order.push(i);
            for (j, _) in &adj[i] {
                if !reach[*j] {
                    reach[*j] = true;
                    q.push_back(*j);
                }
            }
        }
        let missing: Vec<&str> = self.nodes.iter().enumerate().filter(|(i, _)| !reach[*i]).map(|(_, n)| n.name.as_str()).collect();
        if !missing.is_empty() {
            res.issues.push(format!("{} nudos no están conectados a la fuente: {}", missing.len(), missing.iter().take(8).cloned().collect::<Vec<_>>().join(", ")));
        }
        links.retain(|l| reach[l.1]);
        let is_src: Vec<bool> = self.nodes.iter().map(|n| n.kind == FittingKind::Source).collect();
        let mut row = vec![usize::MAX; self.nodes.len()];
        let mut unknowns = Vec::new();
        for i in &order {
            if !is_src[*i] {
                row[*i] = unknowns.len();
                unknowns.push(*i);
            }
        }
        let mut head: Vec<f64> = self.nodes.iter().map(|n| n.head).collect();
        let mut flow: Vec<f64> = links.iter().map(|l| 0.3 * PI * self.pipes[l.0].diameter.powi(2) / 4.0).collect(); // 0.3 m/s inicial
        let mut converged = unknowns.is_empty();
        for _ in 0..200 {
            if unknowns.is_empty() {
                break;
            }
            let mut m = Skyline::new(unknowns.len(), links.iter().map(|l| (row[l.1], row[l.2])));
            let mut rhs: Vec<f64> = unknowns.iter().map(|i| -self.nodes[*i].demand / 1000.0).collect();
            let coef: Vec<f64> = links.iter().zip(&flow).map(|(l, q)| 1.0 / (N * l.3 * q.abs().powf(N - 1.0)).max(1e-7)).collect();
            for (k, (_, a, b, _)) in links.iter().enumerate() {
                let (p, c) = (coef[k], flow[k] - coef[k] * links[k].3 * flow[k] * flow[k].abs().powf(N - 1.0));
                let (ra, rb) = (row[*a], row[*b]);
                if ra != usize::MAX {
                    m.add(ra, ra, p);
                    rhs[ra] -= c;
                    if rb == usize::MAX {
                        rhs[ra] += p * head[*b];
                    }
                }
                if rb != usize::MAX {
                    m.add(rb, rb, p);
                    rhs[rb] += c;
                    if ra == usize::MAX {
                        rhs[rb] += p * head[*a];
                    }
                }
                if ra != usize::MAX && rb != usize::MAX {
                    m.add(ra.max(rb), ra.min(rb), -p);
                }
            }
            if !m.solve(&mut rhs) {
                break;
            }
            for (r, i) in unknowns.iter().enumerate() {
                head[*i] = rhs[r];
            }
            let (mut dq, mut sq) = (0.0, 0.0);
            for (k, (_, a, b, kk)) in links.iter().enumerate() {
                let q0 = flow[k];
                let q1 = q0 - coef[k] * kk * q0 * q0.abs().powf(N - 1.0) + coef[k] * (head[*a] - head[*b]);
                dq += (q1 - q0).abs();
                sq += q1.abs();
                flow[k] = q1;
            }
            if dq <= 1e-9 * sq.max(1e-9) || dq < 1e-12 {
                converged = true;
                break;
            }
        }
        if !converged {
            res.issues.push("El cálculo hidráulico no convergió: los resultados no son confiables".into());
        }
        for (k, (i, _, _, kk)) in links.iter().enumerate() {
            let p = &self.pipes[*i];
            let q = flow[k];
            let v = q.abs() / (PI * p.diameter * p.diameter / 4.0);
            res.pipe_flows.push((p.id, q * 1000.0, v, kk * q.abs().powf(N)));
            if v > 3.0 {
                res.issues.push(format!("{}: velocidad {:.2} m/s alta", p.name, v));
            }
        }
        for (i, n) in self.nodes.iter().enumerate().filter(|(i, _)| reach[*i]) {
            let pr = head[i] - n.ground;
            res.node_pressure.push((n.id, head[i], pr));
            if n.kind != FittingKind::Source {
                if pr < 0.0 {
                    res.issues.push(format!("{}: presión negativa ({:.1} m.c.a.): la red no puede entregar esa demanda", n.name, pr));
                } else if pr < self.min_pressure {
                    res.issues.push(format!("{}: presión {:.1} m.c.a. menor que {:.0}", n.name, pr, self.min_pressure));
                } else if pr > self.max_pressure {
                    res.issues.push(format!("{}: presión {:.1} m.c.a. mayor que {:.0}", n.name, pr, self.max_pressure));
                }
            }
        }
        res
    }

    pub fn report(&self) -> String {
        let r = self.analyze();
        let mut s = String::from("Tubo,Desde,Hasta,Longitud m,Diametro mm,Material,C,Q L/s,V m/s,hf m\n");
        for p in &self.pipes {
            let f = r.pipe_flows.iter().find(|x| x.0 == p.id).copied().unwrap_or((p.id, 0.0, 0.0, 0.0));
            let nm = |id| self.node(id).map(|n| n.name.clone()).unwrap_or_default();
            s += &format!(
                "{},{},{},{:.2},{:.0},{},{:.0},{:.2},{:.2},{:.3}\n",
                p.name,
                nm(p.from),
                nm(p.to),
                self.pipe_len(p),
                p.diameter * 1000.0,
                p.material,
                p.hazen_c,
                f.1,
                f.2,
                f.3
            );
        }
        s += "\nNudo,Tipo,Este,Norte,Cota terreno,Demanda L/s,Cota piezometrica,Presion m.c.a.\n";
        for n in &self.nodes {
            let pr = r.node_pressure.iter().find(|x| x.0 == n.id).copied().unwrap_or((n.id, 0.0, 0.0));
            s += &format!("{},{},{:.3},{:.3},{:.3},{:.2},{:.2},{:.2}\n", n.name, n.kind.label(), n.p.x, n.p.y, n.ground, n.demand, pr.1, pr.2);
        }
        if !r.issues.is_empty() {
            s += "\nObservaciones\n";
            for i in r.issues {
                s += &format!("{}\n", i);
            }
        }
        s
    }
}

/// Interferencias entre tubos de dos redes (distancia libre menor que `clearance`).
pub fn interferences(g: &PipeNetwork, pn: &PressureNetwork, clearance: f64) -> Vec<String> {
    let mut out = Vec::new();
    for gp in &g.pipes {
        let (Some(a), Some(b)) = (g.structure(gp.from), g.structure(gp.to)) else { continue };
        let ga = P3::new(a.p.x, a.p.y, gp.inv_start + gp.diameter / 2.0);
        let gb = P3::new(b.p.x, b.p.y, gp.inv_end + gp.diameter / 2.0);
        for pp in &pn.pipes {
            let (Some(c), Some(d)) = (pn.node(pp.from), pn.node(pp.to)) else { continue };
            let pc = P3::new(c.p.x, c.p.y, pn.centerline_z(c, pp.diameter));
            let pd = P3::new(d.p.x, d.p.y, pn.centerline_z(d, pp.diameter));
            let best = crate::geom::seg_seg_dist3(ga, gb, pc, pd);
            let free = best - gp.diameter / 2.0 - pp.diameter / 2.0;
            if free < clearance {
                out.push(format!("{} ({}) y {} ({}): distancia libre {:.2} m < {:.2} m", gp.name, g.name, pp.name, pn.name, free, clearance));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manning_full_pipe() {
        // D=0.3, n=0.013, S=1 % → Q lleno ≈ 0.0967 m³/s
        let q = manning_q(0.3, 0.3, 0.013, 0.01);
        assert!((q - 0.0967).abs() < 0.001, "{q}");
        let yd = depth_for_flow(0.3, 0.013, 0.01, q * 0.5).unwrap();
        assert!(yd > 0.45 && yd < 0.55, "{yd}");
    }

    #[test]
    fn network_auto_inverts_and_flows() {
        let mut n = PipeNetwork::new(1, "Red", NetworkKind::Sanitary);
        let a = n.add_structure(P2::new(0.0, 0.0), 100.0, StructureKind::Manhole);
        let b = n.add_structure(P2::new(60.0, 0.0), 99.5, StructureKind::Manhole);
        let c = n.add_structure(P2::new(120.0, 0.0), 99.8, StructureKind::Outfall);
        n.add_pipe(a, b, 0.2);
        n.add_pipe(b, c, 0.2);
        n.auto_inverts();
        let res = n.analyze();
        for r in &res {
            assert!(r.slope >= n.rules.min_slope - 1e-9, "{:?}", r);
            assert!(r.cover_start >= n.rules.min_cover - 1e-6 && r.cover_end >= n.rules.min_cover - 1e-6, "{:?}", r);
        }
        let f = n.design_flows();
        assert!((f[&n.pipes[1].id] - 3.0).abs() < 1e-9);
        assert!(n.pipes[1].inv_start <= n.pipes[0].inv_end - 0.03 + 1e-9);
    }

    #[test]
    fn hydrology_formulas() {
        assert!((rational_q(0.7, 100.0, 1.0) - 194.44).abs() < 0.01);
        assert!(tc_kirpich(500.0, 0.02) > 5.0);
        assert!(tc_faa(100.0, 0.02, 0.5) > 5.0);
    }

    #[test]
    fn pressure_tree() {
        let mut p = PressureNetwork::new(1, "Acueducto");
        let s = p.add_node(P2::new(0.0, 0.0), 100.0, FittingKind::Source);
        let a = p.add_node(P2::new(100.0, 0.0), 95.0, FittingKind::Tee);
        let b = p.add_node(P2::new(200.0, 0.0), 90.0, FittingKind::Hydrant);
        p.nodes[0].head = 130.0;
        p.add_pipe(s, a, 0.1);
        p.add_pipe(a, b, 0.1);
        let r = p.analyze();
        assert_eq!(r.pipe_flows.len(), 2);
        let q1 = r.pipe_flows.iter().find(|x| x.0 == p.pipes[0].id).unwrap().1;
        assert!((q1 - 1.0).abs() < 1e-9);
        assert!(r.node_pressure.iter().all(|x| x.2 > 0.0));
    }
}
