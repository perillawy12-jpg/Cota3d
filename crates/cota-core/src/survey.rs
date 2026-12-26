//! Topografía: lectura de rumbos y azimuts, poligonales con ajuste (Bowditch / brújula) y
//! figuras (líneas por código de descripción de los puntos).
use crate::geom::{P2, P3};
use crate::points::CogoPoint;
use serde::{Deserialize, Serialize};

/// Lee un ángulo en grados decimales o en sexagesimal: "123.5", "123-30-00", "123°30'00\"", "123 30 00".
/// Un guion inicial es signo; minutos y segundos deben ser menores que 60.
pub fn parse_angle(s: &str) -> Option<f64> {
    let t = s.trim();
    let (neg, t) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let t: String = t.chars().map(|c| if matches!(c, '°' | 'º' | '\'' | '"' | '′' | '″' | '’' | '”' | '-' | ':' | 'd' | 'm' | 's' | 'D' | 'M') { ' ' } else { c }).collect();
    let v: Vec<f64> = t.split_whitespace().map(|x| x.replace(',', ".").parse::<f64>()).collect::<Result<_, _>>().ok()?;
    if v.iter().any(|x| !x.is_finite() || *x < 0.0) || v[1.min(v.len())..].iter().any(|x| *x >= 60.0) {
        return None;
    }
    let a = match v.len() {
        1 => v[0],
        2 => v[0] + v[1] / 60.0,
        3 => v[0] + v[1] / 60.0 + v[2] / 3600.0,
        _ => return None,
    };
    Some(if neg { -a } else { a })
}

/// Azimut (grados desde el norte, horario) de un rumbo "N45-30-00E", "S 12°10' W", o de un azimut directo.
pub fn parse_azimuth(s: &str) -> Option<f64> {
    let t = s.trim().to_uppercase();
    let first = t.chars().next()?;
    let last = t.chars().last()?;
    if first == 'N' || first == 'S' {
        if !matches!(last, 'E' | 'W' | 'O') || t.len() < 3 {
            return None;
        }
        let ang = parse_angle(&t[1..t.len() - 1])?;
        // un rumbo se mide desde el norte o el sur y nunca pasa de 90°
        if !(0.0..=90.0).contains(&ang) {
            return None;
        }
        let az = match (first, last) {
            ('N', 'E') => ang,
            ('S', 'E') => 180.0 - ang,
            ('S', _) => 180.0 + ang,
            _ => 360.0 - ang,
        };
        return Some(az.rem_euclid(360.0));
    }
    parse_angle(&t).map(|a| a.rem_euclid(360.0))
}

/// Punto a una distancia y azimut (grados) desde `p`.
pub fn polar(p: P2, az_deg: f64, d: f64) -> P2 {
    let a = az_deg.to_radians();
    P2::new(p.x + d * a.sin(), p.y + d * a.cos())
}

/// Azimut (grados) de `a` a `b`.
pub fn azimuth(a: P2, b: P2) -> f64 {
    (b.x - a.x).atan2(b.y - a.y).to_degrees().rem_euclid(360.0)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    /// Azimut en grados (ya convertido desde rumbo si hacía falta).
    pub azimuth: f64,
    pub distance: f64,
    /// Diferencia de cota (opcional).
    #[serde(default)]
    pub dz: f64,
}

#[derive(Clone, Debug, Default)]
pub struct TraverseResult {
    pub raw: Vec<P3>,
    pub adjusted: Vec<P3>,
    /// Error de cierre en E y N.
    pub misclosure: P2,
    pub length: f64,
    /// Precisión 1:N (N = longitud / error lineal).
    pub precision: f64,
}

/// Poligonal por azimuts y distancias desde `start`. Si `close_to` existe, el error de cierre se reparte
/// con la regla de Bowditch (proporcional a la distancia acumulada).
pub fn traverse(start: P3, legs: &[Leg], close_to: Option<P3>) -> TraverseResult {
    let mut raw = vec![start];
    let mut len = 0.0;
    for l in legs {
        let p = *raw.last().unwrap();
        let q = polar(p.xy(), l.azimuth, l.distance);
        raw.push(P3::new(q.x, q.y, p.z + l.dz));
        len += l.distance;
    }
    let end = *raw.last().unwrap();
    let target = close_to;
    let mis = match target {
        Some(t) => P2::new(end.x - t.x, end.y - t.y),
        None => P2::new(0.0, 0.0),
    };
    let misz = target.map(|t| end.z - t.z).unwrap_or(0.0);
    let mut adjusted = Vec::with_capacity(raw.len());
    let mut acc = 0.0;
    for (i, p) in raw.iter().enumerate() {
        if i > 0 {
            acc += legs[i - 1].distance;
        }
        let f = if len > 0.0 { acc / len } else { 0.0 };
        adjusted.push(P3::new(p.x - mis.x * f, p.y - mis.y * f, p.z - misz * f));
    }
    let lin = mis.len();
    TraverseResult { raw, adjusted, misclosure: mis, length: len, precision: if lin > 1e-12 { len / lin } else { f64::INFINITY } }
}

/// Figuras: une con polilíneas 3D los puntos que comparten código de descripción (primera palabra),
/// en orden de número. Un código que termina en "C" o "CERRAR" en la descripción cierra la figura.
pub fn figures_from_codes(points: &[CogoPoint], codes: &[String]) -> Vec<(String, Vec<P3>, bool)> {
    let mut out = Vec::new();
    for code in codes {
        let cu = code.to_uppercase();
        let mut pts: Vec<&CogoPoint> = points.iter().filter(|p| p.desc.split_whitespace().next().map(|d| d.to_uppercase() == cu).unwrap_or(false)).collect();
        if pts.len() < 2 {
            continue;
        }
        pts.sort_by_key(|p| p.number);
        // cortes de figura: "INI" / "B" inician una nueva figura
        let mut cur: Vec<P3> = Vec::new();
        let mut closed = false;
        for p in pts {
            let words: Vec<String> = p.desc.split_whitespace().skip(1).map(|w| w.to_uppercase()).collect();
            if words.iter().any(|w| w == "INI" || w == "B") && cur.len() >= 2 {
                out.push((code.clone(), std::mem::take(&mut cur), closed));
                closed = false;
            } else if words.iter().any(|w| w == "INI" || w == "B") {
                cur.clear();
            }
            cur.push(P3::new(p.easting, p.northing, p.elevation));
            if words.iter().any(|w| w == "C" || w == "CERRAR" || w == "CLS") {
                closed = true;
            }
        }
        if cur.len() >= 2 {
            out.push((code.clone(), cur, closed));
        }
    }
    out
}

/// Códigos de descripción presentes (primera palabra), con su número de puntos.
pub fn description_codes(points: &[CogoPoint]) -> Vec<(String, usize)> {
    let mut m: std::collections::BTreeMap<String, usize> = Default::default();
    for p in points {
        if let Some(c) = p.desc.split_whitespace().next() {
            *m.entry(c.to_uppercase()).or_insert(0) += 1;
        }
    }
    m.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearings_and_angles() {
        assert!((parse_angle("45-30-00").unwrap() - 45.5).abs() < 1e-12);
        assert!((parse_angle("12°15'36\"").unwrap() - 12.26).abs() < 1e-9);
        assert!((parse_azimuth("N45-00-00E").unwrap() - 45.0).abs() < 1e-12);
        assert!((parse_azimuth("S30E").unwrap() - 150.0).abs() < 1e-12);
        assert!((parse_azimuth("S 30 W").unwrap() - 210.0).abs() < 1e-12);
        assert!((parse_azimuth("N10W").unwrap() - 350.0).abs() < 1e-12);
        assert!((parse_azimuth("N10O").unwrap() - 350.0).abs() < 1e-12, "oeste en español");
        assert!((parse_azimuth("275.5").unwrap() - 275.5).abs() < 1e-12);
        let q = polar(P2::new(0.0, 0.0), 90.0, 10.0);
        assert!((q.x - 10.0).abs() < 1e-9 && q.y.abs() < 1e-9);
        assert!((azimuth(P2::new(0., 0.), P2::new(0., -5.)) - 180.0).abs() < 1e-9);
    }

    #[test]
    fn closed_traverse_bowditch() {
        // cuadrado de 100 m con un error de 0.10 m en el último lado
        let legs = vec![
            Leg { azimuth: 0.0, distance: 100.0, dz: 0.0 },
            Leg { azimuth: 90.0, distance: 100.0, dz: 0.0 },
            Leg { azimuth: 180.0, distance: 100.0, dz: 0.0 },
            Leg { azimuth: 270.0, distance: 100.1, dz: 0.0 },
        ];
        let s = P3::new(1000.0, 2000.0, 50.0);
        let r = traverse(s, &legs, Some(s));
        assert!((r.misclosure.x + 0.1).abs() < 1e-9);
        assert!((r.precision - 4001.0).abs() < 1.0);
        let last = r.adjusted.last().unwrap();
        assert!(last.xy().dist(s.xy()) < 1e-9, "cierra después del ajuste");
        // el ajuste es proporcional a la distancia acumulada
        assert!((r.adjusted[2].x - (r.raw[2].x + 0.1 * 200.0 / 400.1)).abs() < 1e-9);
    }

    #[test]
    fn figures_by_code() {
        let mk = |n: u32, e: f64, d: &str| CogoPoint { number: n, northing: 0.0, easting: e, elevation: 0.0, desc: d.into() };
        let pts = vec![mk(1, 0.0, "BORDE"), mk(2, 1.0, "ARBOL"), mk(3, 2.0, "BORDE"), mk(4, 3.0, "borde c"), mk(5, 9.0, "BORDE INI"), mk(6, 10.0, "BORDE")];
        let f = figures_from_codes(&pts, &["BORDE".into()]);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].1.len(), 3);
        assert!(f[0].2);
        assert_eq!(f[1].1.len(), 2);
        assert_eq!(description_codes(&pts), vec![("ARBOL".into(), 1), ("BORDE".into(), 5)]);
    }
}
