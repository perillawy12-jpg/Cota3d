//! Puntos COGO, grupos de puntos e importación/exportación en texto.
use crate::geom::{P2, P3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CogoPoint {
    pub number: u32,
    pub northing: f64,
    pub easting: f64,
    pub elevation: f64,
    pub desc: String,
}

impl CogoPoint {
    pub fn xy(&self) -> P2 {
        P2::new(self.easting, self.northing)
    }
    pub fn is_finite(&self) -> bool {
        self.northing.is_finite() && self.easting.is_finite() && self.elevation.is_finite()
    }
    pub fn p3(&self) -> P3 {
        P3::new(self.easting, self.northing, self.elevation)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointFormat {
    /// Número, Norte, Este, Cota, Descripción
    PNEZD,
    /// Número, Este, Norte, Cota, Descripción
    PENZD,
    /// Norte, Este, Cota
    NEZ,
    /// Este, Norte, Cota
    ENZ,
    /// Número, Norte, Este, Cota (sin descripción)
    PNEZ,
    /// Número, Este, Norte, Cota
    PENZ,
    /// Norte, Este, Cota, Descripción (sin número)
    NEZD,
    /// Este, Norte, Cota, Descripción (sin número)
    ENZD,
}

impl PointFormat {
    pub const ALL: [PointFormat; 8] = [
        PointFormat::PNEZD,
        PointFormat::PENZD,
        PointFormat::PNEZ,
        PointFormat::PENZ,
        PointFormat::NEZ,
        PointFormat::ENZ,
        PointFormat::NEZD,
        PointFormat::ENZD,
    ];
    pub fn label(self) -> &'static str {
        match self {
            PointFormat::PNEZD => "PNEZD (Punto, Norte, Este, Cota, Desc.)",
            PointFormat::PENZD => "PENZD (Punto, Este, Norte, Cota, Desc.)",
            PointFormat::PNEZ => "PNEZ (Punto, Norte, Este, Cota)",
            PointFormat::PENZ => "PENZ (Punto, Este, Norte, Cota)",
            PointFormat::NEZ => "NEZ (Norte, Este, Cota)",
            PointFormat::ENZ => "ENZ (Este, Norte, Cota)",
            PointFormat::NEZD => "NEZD (Norte, Este, Cota, Desc.)",
            PointFormat::ENZD => "ENZD (Este, Norte, Cota, Desc.)",
        }
    }
    fn has_number(self) -> bool {
        !matches!(self, PointFormat::NEZ | PointFormat::ENZ | PointFormat::NEZD | PointFormat::ENZD)
    }
    fn east_first(self) -> bool {
        matches!(self, PointFormat::PENZD | PointFormat::ENZ | PointFormat::PENZ | PointFormat::ENZD)
    }
}

#[derive(Debug, Default)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped_lines: Vec<(usize, String)>,
    pub renumbered: usize,
}

/// Parte una línea por `sep` respetando comillas ("ARBOL, 12 m" es un solo campo; "" es una comilla).
fn split_by(line: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        if quoted {
            if c == '"' {
                if it.peek() == Some(&'"') {
                    cur.push('"');
                    it.next();
                } else {
                    quoted = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' && cur.trim().is_empty() {
            cur.clear();
            quoted = true;
        } else if c == sep {
            out.push(std::mem::take(&mut cur).trim().to_string());
        } else {
            cur.push(c);
        }
    }
    out.push(cur.trim().to_string());
    if sep == ' ' {
        out.retain(|s| !s.is_empty());
    }
    out
}

/// Elige el separador que de verdad produce columnas numéricas. Así "1;2070100,50;…" (Excel en español)
/// se parte por punto y coma y la coma queda como decimal.
fn split_fields(line: &str) -> Vec<String> {
    let mut best: Option<(usize, Vec<String>)> = None;
    for sep in [';', '\t', ',', ' '] {
        if !line.contains(sep) {
            continue;
        }
        let f = split_by(line, sep);
        let score = f.iter().take(4).filter(|x| parse_num(x).is_some()).count();
        if score >= 3 {
            return f;
        }
        if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
            best = Some((score, f));
        }
    }
    best.map(|b| b.1).unwrap_or_else(|| vec![line.trim().to_string()])
}

/// Número con punto o coma decimal; si trae ambos, el último es el decimal y el otro separa miles.
fn parse_num(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | 'e' | 'E')) {
        return None;
    }
    let norm = match (t.rfind('.'), t.rfind(',')) {
        (Some(p), Some(c)) if c > p => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        (None, Some(_)) if t.matches(',').count() == 1 => t.replace(',', "."),
        (None, Some(_)) => t.replace(',', ""),
        _ => t.to_string(),
    };
    norm.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Texto de un archivo de campo: UTF-8 (con o sin BOM), UTF-16 o Windows-1252 (Excel, colectoras).
pub fn decode_text(b: &[u8]) -> String {
    if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(r).into_owned();
    }
    for (bom, le) in [([0xFFu8, 0xFE], true), ([0xFE, 0xFF], false)] {
        if let Some(r) = b.strip_prefix(&bom) {
            let u: Vec<u16> = r.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
            return String::from_utf16_lossy(&u);
        }
    }
    crate::dxf::from_bytes(b)
}

const EAST: [&str; 6] = ["E", "ESTE", "EASTING", "EAST", "X", "COORD_X"];
const NORTH: [&str; 6] = ["N", "NORTE", "NORTHING", "NORTH", "Y", "COORD_Y"];

/// Detecta el formato: primero por el encabezado; si no hay, por el rango de las coordenadas de
/// MAGNA-SIRGAS Origen Nacional (Este 4.3–5.8 millones, Norte 1.0–3.1 millones).
pub fn detect_format(text: &str) -> PointFormat {
    let pick = |num: bool, east: bool, desc: bool| match (num, east, desc) {
        (true, false, true) => PointFormat::PNEZD,
        (true, true, true) => PointFormat::PENZD,
        (true, false, false) => PointFormat::PNEZ,
        (true, true, false) => PointFormat::PENZ,
        (false, false, false) => PointFormat::NEZ,
        (false, true, false) => PointFormat::ENZ,
        (false, false, true) => PointFormat::NEZD,
        (false, true, true) => PointFormat::ENZD,
    };
    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in text.lines().take(200) {
        let l = line.trim().trim_start_matches('\u{feff}');
        if l.is_empty() || l.starts_with('#') || l.starts_with("//") {
            continue;
        }
        let f = split_fields(l);
        if f.iter().filter(|x| parse_num(x).is_some()).count() >= 3 {
            rows.push(f);
        } else if rows.is_empty() {
            // encabezado: nombres exactos ("Número" empieza por N pero no es el Norte)
            let up: Vec<String> = f.iter().map(|s| s.to_uppercase().split(|c: char| c == '(' || c == '[').next().unwrap_or("").trim().to_string()).collect();
            let pos = |k: &[&str]| up.iter().position(|c| k.contains(&c.as_str()));
            if let (Some(n), Some(e)) = (pos(&NORTH), pos(&EAST)) {
                return pick(n.min(e) > 0, e < n, up.len() > n.max(e) + 2);
            }
        }
    }
    let Some(first) = rows.first() else { return PointFormat::PNEZD };
    let ints = rows.iter().all(|r| r[0].trim().parse::<u64>().is_ok());
    let numeric = |i: usize| rows.iter().all(|r| r.get(i).map(|s| parse_num(s).is_some()).unwrap_or(false));
    // con número: entero (o nombre como "GPS1") seguido de tres columnas numéricas
    let num = first.len() >= 4 && numeric(1) && numeric(2) && numeric(3) && (ints || !numeric(0));
    let off = num as usize;
    let desc = first.len() > off + 3;
    let med = |i: usize| {
        let mut v: Vec<f64> = rows.iter().filter_map(|r| r.get(i).and_then(|s| parse_num(s))).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let (a, b) = (med(off), med(off + 1));
    let east_first = (4.3e6..5.8e6).contains(&a) && (1.0e6..3.1e6).contains(&b);
    pick(num, east_first, desc)
}

/// Siguiente número libre: el mayor + 1, o el primer hueco si ya se llegó al máximo.
pub fn next_free_number(used: &std::collections::HashSet<u32>) -> u32 {
    match used.iter().max() {
        None => 1,
        Some(m) if *m < u32::MAX => m + 1,
        _ => (1..u32::MAX).find(|n| !used.contains(n)).unwrap_or(0),
    }
}

/// Importa puntos de texto. `next_number` se usa si el formato no trae número o hay duplicados.
pub fn parse_points(text: &str, fmt: PointFormat, existing: &[CogoPoint]) -> (Vec<CogoPoint>, ImportReport) {
    let mut out = Vec::new();
    let mut rep = ImportReport::default();
    let mut used: std::collections::HashSet<u32> = existing.iter().map(|p| p.number).collect();
    let mut next = next_free_number(&used);
    for (i, line) in text.lines().enumerate() {
        let l = line.trim().trim_start_matches('\u{feff}');
        if l.is_empty() || l.starts_with('#') || l.starts_with("//") {
            continue;
        }
        let f = split_fields(l);
        let off = if fmt.has_number() { 1 } else { 0 };
        let nums: Vec<Option<f64>> = (off..off + 3).map(|k| f.get(k).and_then(|s| parse_num(s))).collect();
        let (Some(a), Some(b), Some(z)) = (nums[0], nums[1], nums[2]) else {
            // la primera línea sin ningún número es el encabezado; lo demás se reporta
            if i > 0 || nums.iter().any(|n| n.is_some()) {
                rep.skipped_lines.push((i + 1, l.to_string()));
            }
            continue;
        };
        let (n, e) = if fmt.east_first() { (b, a) } else { (a, b) };
        let raw = if fmt.has_number() { f[0].trim() } else { "" };
        let given = parse_num(raw).filter(|v| *v >= 1.0 && *v <= u32::MAX as f64 && v.fract() == 0.0).map(|v| v as u32);
        let mut desc = if f.len() > off + 3 { f[off + 3..].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ") } else { String::new() };
        let number = match given {
            Some(g) if !used.contains(&g) => g,
            _ => {
                if fmt.has_number() {
                    rep.renumbered += 1;
                    // un nombre como "GPS-1" no cabe en el número: se conserva en la descripción
                    if given.is_none() && !raw.is_empty() {
                        desc = format!("{} [{}]", desc, raw).trim().to_string();
                    }
                }
                if used.contains(&next) || next == 0 {
                    next = next_free_number(&used);
                }
                next
            }
        };
        used.insert(number);
        if number == next {
            next = next.checked_add(1).unwrap_or(0);
        }
        out.push(CogoPoint { number, northing: n, easting: e, elevation: z, desc });
    }
    rep.imported = out.len();
    (out, rep)
}

pub fn export_points(points: &[CogoPoint], fmt: PointFormat) -> String {
    let mut s = String::new();
    for p in points {
        let (a, b) = if fmt.east_first() { (p.easting, p.northing) } else { (p.northing, p.easting) };
        if fmt.has_number() {
            s += &format!("{},{:.4},{:.4},{:.4}", p.number, a, b, p.elevation);
        } else {
            s += &format!("{:.4},{:.4},{:.4}", a, b, p.elevation);
        }
        if matches!(fmt, PointFormat::PNEZD | PointFormat::PENZD | PointFormat::NEZD | PointFormat::ENZD) {
            let d = p.desc.replace(['\n', '\r'], " ");
            if d.contains([',', ';', '"']) {
                s += &format!(",\"{}\"", d.replace('"', "\"\""));
            } else {
                s += &format!(",{}", d);
            }
        }
        s.push('\n');
    }
    s
}

/// Grupo de puntos por reglas de inclusión.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointGroup {
    pub id: u64,
    pub name: String,
    /// Rangos de número tipo "1-100,205,300-310". Vacío = no filtra por número.
    pub numbers: String,
    /// Descripciones que deben coincidir (comodín * al final). Vacío = no filtra por descripción.
    pub descs: String,
    /// Incluir todos los puntos (ignora los filtros).
    pub all: bool,
    pub color: u8,
}

fn parse_ranges(s: &str) -> Vec<(u32, u32)> {
    s.split(',')
        .filter_map(|part| {
            let p = part.trim();
            if p.is_empty() {
                return None;
            }
            if let Some((a, b)) = p.split_once('-') {
                Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
            } else {
                let v: u32 = p.parse().ok()?;
                Some((v, v))
            }
        })
        .collect()
}

fn desc_match(pattern: &str, desc: &str) -> bool {
    let pat = pattern.trim().to_uppercase();
    let d = desc.trim().to_uppercase();
    if let Some(prefix) = pat.strip_suffix('*') {
        d.starts_with(prefix)
    } else {
        d == pat || d.split_whitespace().next() == Some(pat.as_str())
    }
}

impl PointGroup {
    pub fn all_points(id: u64) -> Self {
        PointGroup { id, name: "Todos los puntos".into(), numbers: String::new(), descs: String::new(), all: true, color: 7 }
    }
    pub fn includes(&self, p: &CogoPoint) -> bool {
        if self.all {
            return true;
        }
        let ranges = parse_ranges(&self.numbers);
        let pats: Vec<&str> = self.descs.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        if ranges.is_empty() && pats.is_empty() {
            return false;
        }
        let num_ok = ranges.is_empty() || ranges.iter().any(|(a, b)| p.number >= *a && p.number <= *b);
        let desc_ok = pats.is_empty() || pats.iter().any(|pat| desc_match(pat, &p.desc));
        num_ok && desc_ok
    }
    pub fn select<'a>(&self, pts: &'a [CogoPoint]) -> Vec<&'a CogoPoint> {
        pts.iter().filter(|p| self.includes(p)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_pnezd_with_semicolons_and_header() {
        let txt = "P;N;E;Z;D\n1;1000.0;2000.0;2600.5;TN\n2;1010.0;2005.0;2601.0;BORDE VIA\n";
        assert_eq!(detect_format(txt), PointFormat::PNEZD);
        let (pts, rep) = parse_points(txt, PointFormat::PNEZD, &[]);
        assert_eq!(rep.imported, 2);
        assert_eq!(pts[1].desc, "BORDE VIA");
        assert_eq!(pts[0].northing, 1000.0);
    }

    #[test]
    fn duplicates_are_renumbered_and_groups_filter() {
        let txt = "1 10 20 30 TN\n1 11 21 31 POZO\n";
        let (pts, rep) = parse_points(txt, PointFormat::PNEZD, &[]);
        assert_eq!(rep.renumbered, 1);
        assert_eq!(pts[1].number, 2);
        let g = PointGroup { id: 1, name: "Pozos".into(), numbers: String::new(), descs: "POZ*".into(), all: false, color: 1 };
        assert_eq!(g.select(&pts).len(), 1);
    }
}
