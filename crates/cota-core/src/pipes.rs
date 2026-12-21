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
        self.pipes.push(Pipe {
            id,
            name: format!("T-{}", n),
            from,
            to,
            diameter: diameter.max(self.rules.min_diameter),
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

    /// Orden de aguas arriba a aguas abajo (Kahn).
    fn topo_order(&self) -> Vec<u64> {
        let mut indeg: HashMap<u64, usize> = self.structures.iter().map(|s| (s.id, 0)).collect();
        for p in &self.pipes {
            *indeg.entry(p.to).or_insert(0) += 1;
        }
        let mut q: VecDeque<u64> = self.structures.iter().filter(|s| indeg[&s.id] == 0).map(|s| s.id).collect();
        let mut order = Vec::new();
        while let Some(s) = q.pop_front() {
            order.push(s);
            for p in self.pipes.iter().filter(|p| p.from == s) {
                let e = indeg.get_mut(&p.to).unwrap();
                *e -= 1;
                if *e == 0 {
                    q.push_back(p.to);
                }
            }
        }
        order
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
            let outs: Vec<&Pipe> = self.pipes.iter().filter(|p| p.from == sid).collect();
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
            let out_ids: Vec<usize> = self.pipes.iter().enumerate().filter(|(_, p)| p.from == sid).map(|(i, _)| i).collect();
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

    /// Diseño automático de diámetros: el menor comercial que cumple capacidad y y/D.
    pub fn size_pipes(&mut self, commercial: &[f64]) {
        for _ in 0..3 {
            let res = self.analyze();
            for r in res {
                let p = self.pipes.iter_mut().find(|p| p.id == r.pipe_id).unwrap();
                if r.slope <= 0.0 {
                    continue;
                }
                for &d in commercial {
                    if d + 1e-9 < self.rules.min_diameter {
                        continue;
                    }
                    if let Some(yd) = depth_for_flow(d, p.manning_n, r.slope, r.q_design / 1000.0) {
                        if yd <= self.rules.max_depth_ratio {
                            p.diameter = d;
                            break;
                        }
                    }
                }
            }
            self.auto_inverts();
        }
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
            let n = ((l / 2.0).ceil() as usize).max(1);
            let mut worst = f64::INFINITY;
            for k in 0..=n {
                let t = k as f64 / n as f64;
                if let Some(g) = tin.elevation_at(a.p.lerp(b.p, t)) {
                    let top = za + (zb - za) * t + p.diameter / 2.0;
                    worst = worst.min(g - top);
                }
            }
            if worst.is_finite() && worst + 1e-6 < self.cover {
                w.push(format!("{}: cobertura mínima {:.2} m < {:.2} m", p.name, worst, self.cover));
            }
        }
        w
    }

    /// Análisis en red ramificada desde la fuente: caudales acumulados, pérdidas y presiones.
    pub fn analyze(&self) -> PressureResult {
        let mut res = PressureResult::default();
        let Some(src) = self.nodes.iter().find(|n| n.kind == FittingKind::Source) else {
            res.issues.push("La red no tiene fuente (tanque o conexión)".into());
            return res;
        };
        // árbol BFS desde la fuente
        let mut parent: HashMap<u64, (u64, u64)> = HashMap::new(); // node -> (parent node, pipe)
        let mut order = vec![src.id];
        let mut q = VecDeque::from([src.id]);
        while let Some(n) = q.pop_front() {
            for p in &self.pipes {
                let other = if p.from == n { p.to } else if p.to == n { p.from } else { continue };
                if other == src.id || parent.contains_key(&other) {
                    continue;
                }
                parent.insert(other, (n, p.id));
                order.push(other);
                q.push_back(other);
            }
        }
        if order.len() < self.nodes.len() {
            res.issues.push(format!("{} nudos no están conectados a la fuente", self.nodes.len() - order.len()));
        }
        // caudales acumulados (de las hojas hacia la fuente)
        let mut acc: HashMap<u64, f64> = self.nodes.iter().map(|n| (n.id, if n.kind == FittingKind::Source { 0.0 } else { n.demand })).collect();
        let mut pipe_q: HashMap<u64, f64> = HashMap::new();
        for n in order.iter().rev() {
            if let Some(&(par, pid)) = parent.get(n) {
                let qn = acc[n];
                pipe_q.insert(pid, qn);
                *acc.get_mut(&par).unwrap() += qn;
            }
        }
        let mut hgl: HashMap<u64, f64> = HashMap::new();
        hgl.insert(src.id, src.head);
        for n in &order {
            if let Some(&(par, pid)) = parent.get(n) {
                let p = self.pipes.iter().find(|p| p.id == pid).unwrap();
                let qls = pipe_q[&pid];
                let hf = hazen_hf(qls / 1000.0, self.pipe_len(p), p.diameter, p.hazen_c);
                let v = qls / 1000.0 / (PI * p.diameter * p.diameter / 4.0);
                res.pipe_flows.push((pid, qls, v, hf));
                hgl.insert(*n, hgl[&par] - hf);
                if v > 3.0 {
                    res.issues.push(format!("{}: velocidad {:.2} m/s alta", p.name, v));
                }
            }
        }
        for n in &self.nodes {
            if let Some(h) = hgl.get(&n.id) {
                let pr = h - n.ground;
                res.node_pressure.push((n.id, *h, pr));
                if n.kind != FittingKind::Source {
                    if pr < self.min_pressure {
                        res.issues.push(format!("{}: presión {:.1} m.c.a. menor que {:.0}", n.name, pr, self.min_pressure));
                    } else if pr > self.max_pressure {
                        res.issues.push(format!("{}: presión {:.1} m.c.a. mayor que {:.0}", n.name, pr, self.max_pressure));
                    }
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
            let mut best = f64::INFINITY;
            let n = 40;
            for i in 0..=n {
                let t = i as f64 / n as f64;
                let p = P3::new(ga.x + (gb.x - ga.x) * t, ga.y + (gb.y - ga.y) * t, ga.z + (gb.z - ga.z) * t);
                for j in 0..=n {
                    let u = j as f64 / n as f64;
                    let q = P3::new(pc.x + (pd.x - pc.x) * u, pc.y + (pd.y - pc.y) * u, pc.z + (pd.z - pc.z) * u);
                    best = best.min(p.dist(q));
                }
            }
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
