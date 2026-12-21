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
}

impl PointFormat {
    pub const ALL: [PointFormat; 6] = [
        PointFormat::PNEZD,
        PointFormat::PENZD,
        PointFormat::PNEZ,
        PointFormat::PENZ,
        PointFormat::NEZ,
        PointFormat::ENZ,
    ];
    pub fn label(self) -> &'static str {
        match self {
            PointFormat::PNEZD => "PNEZD (Punto, Norte, Este, Cota, Desc.)",
            PointFormat::PENZD => "PENZD (Punto, Este, Norte, Cota, Desc.)",
            PointFormat::PNEZ => "PNEZ (Punto, Norte, Este, Cota)",
            PointFormat::PENZ => "PENZ (Punto, Este, Norte, Cota)",
            PointFormat::NEZ => "NEZ (Norte, Este, Cota)",
            PointFormat::ENZ => "ENZ (Este, Norte, Cota)",
        }
    }
    fn has_number(self) -> bool {
        !matches!(self, PointFormat::NEZ | PointFormat::ENZ)
    }
    fn east_first(self) -> bool {
        matches!(self, PointFormat::PENZD | PointFormat::ENZ | PointFormat::PENZ)
    }
}

#[derive(Debug, Default)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped_lines: Vec<(usize, String)>,
    pub renumbered: usize,
}

fn split_fields(line: &str) -> Vec<String> {
    let sep: &[char] = if line.contains(';') {
        &[';']
    } else if line.contains(',') {
        &[',']
    } else if line.contains('\t') {
        &['\t']
    } else {
        &[' ']
    };
    line.split(sep).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() || sep != [' ']).collect()
}

fn parse_num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Detecta el formato mirando las primeras líneas válidas.
/// Heurística: en Colombia (MAGNA-SIRGAS Origen Nacional) los nortes son mayores que los estes
/// (N ≈ 2 000 000, E ≈ 4 900 000 en Origen Nacional: aquí E > N). Se usa la columna de mayor
/// variación relativa sólo si no hay pistas en un encabezado.
pub fn detect_format(text: &str) -> PointFormat {
    let mut header_hint: Option<PointFormat> = None;
    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in text.lines().take(50) {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        let f = split_fields(l);
        if f.len() >= 2 && parse_num(&f[1]).is_none() {
            let up: Vec<String> = f.iter().map(|s| s.to_uppercase()).collect();
            let pos = |keys: &[&str]| up.iter().position(|c| keys.iter().any(|k| c.starts_with(k)));
            if let (Some(n), Some(e)) = (pos(&["N", "NORTE", "Y"]), pos(&["E", "ESTE", "X"])) {
                let has_desc = up.iter().any(|c| c.starts_with("D") || c.contains("DESC"));
                header_hint = Some(match (e < n, has_desc) {
                    (true, true) => PointFormat::PENZD,
                    (true, false) => PointFormat::PENZ,
                    (false, true) => PointFormat::PNEZD,
                    (false, false) => PointFormat::PNEZ,
                });
            }
            continue;
        }
        rows.push(f);
    }
    if let Some(h) = header_hint {
        return h;
    }
    let Some(first) = rows.first() else { return PointFormat::PNEZD };
    let n = first.len();
    let has_desc = n >= 5 || (n == 4 && parse_num(&first[3]).is_none());
    // ¿la primera columna es un entero pequeño (número de punto)?
    let first_is_number = rows
        .iter()
        .all(|r| r.first().and_then(|s| s.parse::<u64>().ok()).map(|v| v < 10_000_000).unwrap_or(false));
    if !first_is_number && n == 3 {
        return PointFormat::NEZ;
    }
    if has_desc {
        PointFormat::PNEZD
    } else if n >= 4 {
        PointFormat::PNEZ
    } else {
        PointFormat::NEZ
    }
}

/// Importa puntos de texto. `next_number` se usa si el formato no trae número o hay duplicados.
pub fn parse_points(text: &str, fmt: PointFormat, existing: &[CogoPoint]) -> (Vec<CogoPoint>, ImportReport) {
    let mut out = Vec::new();
    let mut rep = ImportReport::default();
    let mut used: std::collections::HashSet<u32> = existing.iter().map(|p| p.number).collect();
    let mut next = existing.iter().map(|p| p.number).max().unwrap_or(0) + 1;
    for (i, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("//") {
            continue;
        }
        let f = split_fields(l);
        let off = if fmt.has_number() { 1 } else { 0 };
        if f.len() < off + 3 {
            rep.skipped_lines.push((i + 1, l.to_string()));
            continue;
        }
        let (a, b, z) = (parse_num(&f[off]), parse_num(&f[off + 1]), parse_num(&f[off + 2]));
        let (Some(a), Some(b), Some(z)) = (a, b, z) else {
            if i > 0 || parse_num(&f[off]).is_some() {
                rep.skipped_lines.push((i + 1, l.to_string()));
            }
            continue;
        };
        let (n, e) = if fmt.east_first() { (b, a) } else { (a, b) };
        let mut number = if fmt.has_number() {
            f[0].trim().parse::<f64>().ok().map(|v| v as u32).unwrap_or(0)
        } else {
            0
        };
        if number == 0 || used.contains(&number) {
            if number != 0 {
                rep.renumbered += 1;
            }
            while used.contains(&next) {
                next += 1;
            }
            number = next;
        }
        used.insert(number);
        let desc = if f.len() > off + 3 { f[off + 3..].join(" ") } else { String::new() };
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
        if matches!(fmt, PointFormat::PNEZD | PointFormat::PENZD) {
            s += &format!(",{}", p.desc);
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
