//! Sistemas de coordenadas: transversa de Mercator (Origen Nacional, orígenes MAGNA, UTM) y ubicación de
//! dibujos en coordenadas locales. Sirve para poner el mapa satelital debajo del dibujo.
use crate::geom::{BBox, P2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tm {
    pub lat0: f64,
    pub lon0: f64,
    pub k: f64,
    pub fe: f64,
    pub fn_: f64,
    /// Aplanamiento inverso.
    pub rf: f64,
}

const A: f64 = 6_378_137.0;
const GRS80: f64 = 298.257_222_101;
const WGS84: f64 = 298.257_223_563;
const LAT_OLD: f64 = 4.596_200_416_666_666;

/// Sistemas que se ofrecen: (EPSG, nombre).
pub const KNOWN: [(u32, &str); 9] = [
    (9377, "MAGNA-SIRGAS / Origen Nacional"),
    (3116, "MAGNA-SIRGAS / origen Bogotá"),
    (3117, "MAGNA-SIRGAS / origen Este Central"),
    (3115, "MAGNA-SIRGAS / origen Oeste"),
    (3118, "MAGNA-SIRGAS / origen Este"),
    (3114, "MAGNA-SIRGAS / origen Oeste Oeste"),
    (32618, "WGS 84 / UTM zona 18 norte"),
    (32619, "WGS 84 / UTM zona 19 norte"),
    (32617, "WGS 84 / UTM zona 17 norte"),
];

pub fn label(epsg: u32) -> String {
    let n = KNOWN.iter().find(|k| k.0 == epsg).map(|k| k.1.to_string()).unwrap_or_else(|| match epsg {
        32601..=32660 => format!("WGS 84 / UTM zona {} norte", epsg - 32600),
        32701..=32760 => format!("WGS 84 / UTM zona {} sur", epsg - 32700),
        _ => "Sistema".into(),
    });
    format!("{n} (EPSG:{epsg})")
}

impl Tm {
    pub fn epsg(code: u32) -> Option<Tm> {
        let old = |lon0: f64| Tm { lat0: LAT_OLD, lon0, k: 1.0, fe: 1e6, fn_: 1e6, rf: GRS80 };
        Some(match code {
            9377 => Tm { lat0: 4.0, lon0: -73.0, k: 0.9992, fe: 5e6, fn_: 2e6, rf: GRS80 },
            3114 => old(-80.077_507_916_666_66),
            3115 => old(-77.077_507_916_666_66),
            3116 => old(-74.077_507_916_666_66),
            3117 => old(-71.077_507_916_666_66),
            3118 => old(-68.077_507_916_666_66),
            32601..=32660 => Tm { lat0: 0.0, lon0: (code - 32600) as f64 * 6.0 - 183.0, k: 0.9996, fe: 5e5, fn_: 0.0, rf: WGS84 },
            32701..=32760 => Tm { lat0: 0.0, lon0: (code - 32700) as f64 * 6.0 - 183.0, k: 0.9996, fe: 5e5, fn_: 1e7, rf: WGS84 },
            _ => return None,
        })
    }

    /// Coeficientes de la serie de Krüger (error menor que una micra a 1000 km del meridiano).
    fn series(&self) -> (f64, [f64; 4], [f64; 4], f64) {
        let f = 1.0 / self.rf;
        let n = f / (2.0 - f);
        let (n2, n3, n4) = (n * n, n * n * n, n * n * n * n);
        let a = A / (1.0 + n) * (1.0 + n2 / 4.0 + n4 / 64.0);
        let al = [n / 2.0 - 2.0 * n2 / 3.0 + 5.0 * n3 / 16.0 + 41.0 * n4 / 180.0, 13.0 * n2 / 48.0 - 3.0 * n3 / 5.0 + 557.0 * n4 / 1440.0, 61.0 * n3 / 240.0 - 103.0 * n4 / 140.0, 49561.0 * n4 / 161280.0];
        let be = [n / 2.0 - 2.0 * n2 / 3.0 + 37.0 * n3 / 96.0 - n4 / 360.0, n2 / 48.0 + n3 / 15.0 - 437.0 * n4 / 1440.0, 17.0 * n3 / 480.0 - 37.0 * n4 / 840.0, 4397.0 * n4 / 161280.0];
        (a, al, be, (f * (2.0 - f)).sqrt())
    }
    fn xi_eta(&self, lat: f64, dlon: f64) -> (f64, f64) {
        let (_, al, _, e) = self.series();
        let s = lat.sin();
        let t = (s.atanh() - e * (e * s).atanh()).sinh();
        let (x, y) = (t.atan2(dlon.cos()), (dlon.sin() / t.hypot(dlon.cos())).asinh());
        let (mut xi, mut eta) = (x, y);
        for (j, a) in al.iter().enumerate() {
            let k = 2.0 * (j + 1) as f64;
            xi += a * (k * x).sin() * (k * y).cosh();
            eta += a * (k * x).cos() * (k * y).sinh();
        }
        (xi, eta)
    }
    /// (longitud, latitud) en grados → (este, norte).
    pub fn forward(&self, lon: f64, lat: f64) -> P2 {
        let a = self.series().0 * self.k;
        let (xi, eta) = self.xi_eta(lat.to_radians(), (lon - self.lon0).to_radians());
        let x0 = self.xi_eta(self.lat0.to_radians(), 0.0).0;
        P2::new(self.fe + a * eta, self.fn_ + a * (xi - x0))
    }
    /// (este, norte) → (longitud, latitud) en grados.
    pub fn inverse(&self, p: P2) -> (f64, f64) {
        let (a, _, be, e) = self.series();
        let a = a * self.k;
        let x0 = self.xi_eta(self.lat0.to_radians(), 0.0).0;
        let (xi, eta) = ((p.y - self.fn_) / a + x0, (p.x - self.fe) / a);
        let (mut x, mut y) = (xi, eta);
        for (j, b) in be.iter().enumerate() {
            let k = 2.0 * (j + 1) as f64;
            x -= b * (k * xi).sin() * (k * eta).cosh();
            y -= b * (k * xi).cos() * (k * eta).sinh();
        }
        let tau = x.sin() / y.sinh().hypot(x.cos());
        // tangente de la latitud a partir de la conforme (Newton)
        let mut t = tau;
        for _ in 0..8 {
            let q = (1.0 + t * t).sqrt();
            let s = (e * (e * t / q).atanh()).sinh();
            let ti = t * (1.0 + s * s).sqrt() - s * q;
            let d = (tau - ti) / (1.0 + ti * ti).sqrt() * (1.0 + (1.0 - e * e) * t * t) / ((1.0 - e * e) * q);
            t += d;
            if d.abs() < 1e-14 * (1.0 + t.abs()) {
                break;
            }
        }
        (self.lon0 + y.sinh().atan2(x.cos()).to_degrees(), t.atan().to_degrees())
    }
}

/// Dibujo en coordenadas locales ubicado con un punto conocido.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Local {
    pub lon: f64,
    pub lat: f64,
    /// El mismo punto en el dibujo.
    pub at: P2,
    /// Giro del norte geográfico respecto al eje Y del dibujo, en radianes (+ antihorario).
    #[serde(default)]
    pub north: f64,
    /// Metros por unidad del dibujo.
    #[serde(default = "one")]
    pub scale: f64,
}
fn one() -> f64 {
    1.0
}

/// Cómo pasar del dibujo a longitud y latitud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Crs {
    Tm(Tm),
    Local(Local, Tm),
}

impl Crs {
    pub fn local(l: Local) -> Crs {
        Crs::Local(l, Tm { lat0: l.lat, lon0: l.lon, k: 1.0, fe: 0.0, fn_: 0.0, rf: WGS84 })
    }
    pub fn to_lonlat(&self, p: P2) -> (f64, f64) {
        match self {
            Crs::Tm(t) => t.inverse(p),
            Crs::Local(l, t) => t.inverse(p.sub(l.at).scale(l.scale).rotate(-l.north)),
        }
    }
    pub fn from_lonlat(&self, lon: f64, lat: f64) -> P2 {
        match self {
            Crs::Tm(t) => t.forward(lon, lat),
            Crs::Local(l, t) => t.forward(lon, lat).rotate(l.north).scale(1.0 / l.scale).add(l.at),
        }
    }
}

/// Número EPSG escrito en un texto como «… (EPSG:9377)».
pub fn code_in(s: &str) -> Option<u32> {
    let i = s.to_uppercase().find("EPSG")?;
    let d: String = s[i + 4..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    d.parse().ok()
}

/// Reconoce el sistema en la definición que guarda un DWG georreferenciado (XML de AutoCAD o texto WKT).
pub fn recognise(def: &str) -> Option<u32> {
    let u = def.to_uppercase().replace(['_', '-'], " ");
    for c in [9377, 3114, 3115, 3116, 3117, 3118] {
        if u.contains(&c.to_string()) {
            return Some(c);
        }
    }
    if u.contains("MAGNA") || u.contains("COLOMBIA") {
        let has = |k: &str| u.contains(k);
        return Some(if has("NACIONAL") || has("CTM12") || has("NATIONAL") {
            9377
        } else if has("FAR WEST") || has("OESTE OESTE") {
            3114
        } else if has("EAST CENTRAL") || has("ESTE CENTRAL") || has("ECEN") {
            3117
        } else if has("WEST") || has("OESTE") {
            3115
        } else if has("BOGOT") || has("BOG") {
            3116
        } else if has("EAST") || has("ESTE") {
            3118
        } else {
            return None;
        });
    }
    // «UTM84-18N», «WGS 84 / UTM zone 18N»
    let i = u.find("UTM")?;
    let t: String = u[i + 3..].chars().take(24).collect();
    let nums: Vec<u32> = t.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).filter(|n| (1..=60).contains(n)).collect();
    let z = *nums.last()?;
    let south = t.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.ends_with('S') && w.starts_with(&z.to_string()));
    Some(if south { 32700 + z } else { 32600 + z })
}

/// Fondo del dibujo: foto satelital o calles, traídas de internet al mirar cada zona.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Basemap {
    pub kind: MapKind,
    /// 0 a 1.
    pub opacity: f32,
    /// Dirección propia con {z}, {x} y {y} (para `MapKind::Custom`).
    #[serde(default)]
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MapKind {
    Satellite,
    Hybrid,
    Streets,
    Custom,
}

impl Default for Basemap {
    fn default() -> Self {
        Basemap { kind: MapKind::Satellite, opacity: 1.0, url: String::new() }
    }
}

/// Georreferencia que trae un DXF (objeto GEODATA).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeoData {
    pub def: String,
    /// 1 = rejilla local, 2 = proyectadas, 3 = geográficas.
    pub kind: i64,
    pub design: P2,
    pub reference: P2,
    pub north: P2,
    pub scale: f64,
}

impl GeoData {
    /// Sistema y, si el dibujo está corrido o girado respecto a él, la ubicación de su punto base.
    pub fn resolve(&self) -> Option<(Option<u32>, Option<Local>)> {
        let code = recognise(&self.def);
        let ang = if self.north.len() > 1e-9 { -(self.north.x.atan2(self.north.y)) } else { 0.0 };
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        let same = self.design.dist(self.reference) < 1e-3 && ang.abs() < 1e-9 && (scale - 1.0).abs() < 1e-9;
        if code.is_some() && (same || self.kind == 2 && self.reference.len() < 1e-6) {
            return Some((code, None));
        }
        let r = self.reference;
        // punto de referencia en grados, o en las coordenadas del sistema
        if r.x.abs() <= 180.0 && r.y.abs() <= 90.0 && r.len() > 1e-9 {
            return Some((code, Some(Local { lon: r.x, lat: r.y, at: self.design, north: ang, scale })));
        }
        let t = Tm::epsg(code?)?;
        let (lon, lat) = t.inverse(r);
        // el norte de la cuadrícula no es exactamente el geográfico: se mide la diferencia
        let g = Crs::local(Local { lon, lat, at: P2::default(), north: 0.0, scale: 1.0 });
        let up = t.inverse(r.add(P2::new(0.0, 1000.0)));
        let v = g.from_lonlat(up.0, up.1);
        Some((code, Some(Local { lon, lat, at: self.design, north: ang + v.x.atan2(v.y), scale })))
    }
}

/// Sistemas colombianos en que un dibujo con esas coordenadas cae dentro del país.
pub fn plausible(b: &BBox) -> Vec<u32> {
    if b.is_empty() {
        return vec![];
    }
    let c = b.center();
    KNOWN.iter().map(|k| k.0).filter(|e| {
        let (lon, lat) = Tm::epsg(*e).unwrap().inverse(c);
        // los orígenes viejos y UTM se usan solo cerca de su meridiano
        let near = *e == 9377 || (lon - Tm::epsg(*e).unwrap().lon0).abs() < 3.2;
        near && (-82.0..=-66.5).contains(&lon) && (-4.5..=13.8).contains(&lat)
    }).filter(|e| *e != 9377 || (c.x > 3.9e6 && c.y > 1.0e6)).filter(|e| *e < 30000 || c.x < 850_000.0).collect()
}

const R: f64 = 6_378_137.0;

/// Longitud y latitud → posición en el mosaico mundial (0–1, con el origen arriba a la izquierda).
pub fn to_world(lon: f64, lat: f64) -> (f64, f64) {
    let s = lat.clamp(-85.05112878, 85.05112878).to_radians().sin();
    ((lon + 180.0) / 360.0, 0.5 - s.atanh() / std::f64::consts::TAU)
}
pub fn from_world(x: f64, y: f64) -> (f64, f64) {
    (x * 360.0 - 180.0, ((0.5 - y) * std::f64::consts::TAU).sinh().atan().to_degrees())
}
/// Metros de terreno por píxel de mosaico (256 px) en un nivel de acercamiento.
pub fn ground_res(lat: f64, z: u32) -> f64 {
    std::f64::consts::TAU * R * lat.to_radians().cos() / 256.0 / (1u64 << z) as f64
}
