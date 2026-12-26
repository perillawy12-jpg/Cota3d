//! Nubes de puntos (LAS, LAZ, XYZ): lectura con aclarado, clasificación del terreno y puntos para superficie.
use crate::geom::{BBox, P2, P3};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CloudColor {
    /// Color propio de la nube; si no trae, por altura.
    Real,
    Height,
    Class,
    Intensity,
}

/// Nube enlazada al proyecto: se guarda la ruta, no los puntos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cloud {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub visible: bool,
    pub color: CloudColor,
    #[serde(skip)]
    pub data: Option<Arc<CloudData>>,
}

#[derive(Debug, Default, PartialEq)]
pub struct CloudData {
    /// Las posiciones son relativas a este punto: así caben en 32 bits sin perder milímetros.
    pub origin: P3,
    pub pts: Vec<[f32; 3]>,
    pub rgb: Vec<[u8; 3]>,
    pub class: Vec<u8>,
    pub inten: Vec<u8>,
    /// Puntos que trae el archivo (los cargados pueden ser menos).
    pub total: u64,
    pub lo: P3,
    pub hi: P3,
}

/// Puntos que se conservan en memoria.
pub const MAX_POINTS: usize = 6_000_000;

struct Acc {
    d: CloudData,
    any_rgb: bool,
    max_rgb: u16,
    raw_rgb: Vec<[u16; 3]>,
    max_i: u16,
    raw_i: Vec<u16>,
}

impl Acc {
    fn new(origin: P3, cap: usize) -> Acc {
        let inf = P3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        Acc { d: CloudData { origin, pts: Vec::with_capacity(cap), lo: inf, hi: P3::new(-inf.x, -inf.y, -inf.z), ..Default::default() }, any_rgb: false, max_rgb: 0, raw_rgb: vec![], max_i: 0, raw_i: vec![] }
    }
    fn push(&mut self, p: P3, i: u16, c: u8, rgb: Option<[u16; 3]>) {
        if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return;
        }
        let q = p.sub(self.d.origin);
        self.d.pts.push([q.x as f32, q.y as f32, q.z as f32]);
        self.d.class.push(c);
        self.raw_i.push(i);
        self.max_i = self.max_i.max(i);
        let c = rgb.unwrap_or([0; 3]);
        self.max_rgb = self.max_rgb.max(c[0]).max(c[1]).max(c[2]);
        self.any_rgb |= rgb.is_some();
        self.raw_rgb.push(c);
        let (l, h) = (&mut self.d.lo, &mut self.d.hi);
        (l.x, l.y, l.z) = (l.x.min(p.x), l.y.min(p.y), l.z.min(p.z));
        (h.x, h.y, h.z) = (h.x.max(p.x), h.y.max(p.y), h.z.max(p.z));
    }
    fn done(mut self, total: u64) -> Result<CloudData, String> {
        if self.d.pts.is_empty() {
            return Err("La nube no tiene puntos".into());
        }
        if self.any_rgb && self.max_rgb > 0 {
            // la norma pide 16 bits, pero muchos programas escriben 8
            let sh = if self.max_rgb > 255 { 8 } else { 0 };
            self.d.rgb = self.raw_rgb.iter().map(|c| c.map(|v| (v >> sh) as u8)).collect();
        }
        if self.max_i > 0 {
            let m = self.max_i as f32;
            self.d.inten = self.raw_i.iter().map(|v| (*v as f32 / m * 255.0) as u8).collect();
        }
        self.d.total = total;
        Ok(self.d)
    }
}

fn u16a(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}
fn u32a(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
fn f64a(b: &[u8], i: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

/// Lee LAS 1.0–1.4 o LAZ. Con más de `max` puntos toma uno de cada n, repartidos por toda la nube.
pub fn read_las(b: &[u8], max: usize) -> Result<CloudData, String> {
    if !b.starts_with(b"LASF") {
        return Err("No es un archivo LAS o LAZ".into());
    }
    let cut = || "El archivo LAS está incompleto".to_string();
    let minor = *b.get(25).ok_or_else(cut)?;
    let head = u16a(b, 94).ok_or_else(cut)? as usize;
    let off = u32a(b, 96).ok_or_else(cut)? as usize;
    let nvlr = u32a(b, 100).ok_or_else(cut)?;
    let fmt_raw = *b.get(104).ok_or_else(cut)?;
    let fmt = fmt_raw & 0x3F;
    let len = u16a(b, 105).ok_or_else(cut)? as usize;
    let mut n = u32a(b, 107).ok_or_else(cut)? as u64;
    if minor >= 4 && head >= 375 {
        n = b.get(247..255).map(|s| u64::from_le_bytes(s.try_into().unwrap())).filter(|v| *v > 0).unwrap_or(n);
    }
    let sc = [f64a(b, 131), f64a(b, 139), f64a(b, 147)];
    let of = [f64a(b, 155), f64a(b, 163), f64a(b, 171)];
    let (Some(sx), Some(sy), Some(sz), Some(ox), Some(oy), Some(oz)) = (sc[0], sc[1], sc[2], of[0], of[1], of[2]) else { return Err(cut()) };
    let need = match fmt { 0 => 20, 1 => 28, 2 => 26, 3 => 34, 4 => 57, 5 => 63, 6 => 30, 7 => 36, 8 => 38, 9 => 59, 10 => 67, _ => return Err(format!("Formato de punto LAS {fmt} desconocido")) };
    if len < need || off > b.len() || ![sx, sy, sz, ox, oy, oz].iter().all(|v| v.is_finite()) {
        return Err(cut());
    }
    let rgb_at = match fmt { 2 => Some(20), 3 | 5 => Some(28), 7 | 8 | 10 => Some(30), _ => None };
    let laz = fmt_raw & 0x80 != 0;
    if !laz {
        n = n.min(((b.len() - off) / len) as u64);
    }
    let step = n.div_ceil(max.max(1) as u64).max(1);
    let mut acc: Option<Acc> = None;
    let mut one = |r: &[u8]| {
        let i = |k: usize| i32::from_le_bytes(r[k..k + 4].try_into().unwrap()) as f64;
        let p = P3::new(i(0) * sx + ox, i(4) * sy + oy, i(8) * sz + oz);
        let class = if fmt >= 6 { r[16] } else { r[15] & 0x1F };
        let rgb = rgb_at.map(|k| [0, 2, 4].map(|j| u16::from_le_bytes([r[k + j], r[k + j + 1]])));
        acc.get_or_insert_with(|| Acc::new(P3::new(p.x.floor(), p.y.floor(), p.z.floor()), (n / step) as usize + 1)).push(p, u16::from_le_bytes([r[12], r[13]]), class, rgb);
    };
    if laz {
        let mut k = head;
        let mut vlr = None;
        for _ in 0..nvlr.min(10_000) {
            let l = u16a(b, k + 20).ok_or_else(cut)? as usize;
            let d = b.get(k + 54..k + 54 + l).ok_or_else(cut)?;
            if b[k + 2..].starts_with(b"laszip encoded") {
                vlr = Some(laz::LazVlr::read_from(d).map_err(|e| format!("LAZ: {e}"))?);
            }
            k += 54 + l;
        }
        let vlr = vlr.ok_or("Al LAZ le falta la descripción de la compresión")?;
        // la tabla de bloques se ubica desde el inicio del archivo
        let mut src = std::io::Cursor::new(b);
        src.set_position(off as u64);
        let mut z = laz::LasZipDecompressor::new(src, vlr).map_err(|e| format!("LAZ: {e}"))?;
        let chunk = 50_000usize;
        let mut buf = vec![0u8; chunk * len];
        let mut i = 0u64;
        while i < n {
            let m = chunk.min((n - i) as usize);
            z.decompress_many(&mut buf[..m * len]).map_err(|e| format!("El LAZ está dañado: {e}"))?;
            (0..m).filter(|j| (i + *j as u64) % step == 0).for_each(|j| one(&buf[j * len..(j + 1) * len]));
            i += m as u64;
        }
    } else {
        let mut i = 0u64;
        while i < n {
            let s = off + i as usize * len;
            one(&b[s..s + len]);
            i += step;
        }
    }
    acc.ok_or("La nube no tiene puntos")?.done(n)
}

/// Lee texto «x y z [r g b]» o «x y z intensidad», separado por espacios, comas, punto y coma o tabulador.
pub fn read_xyz(t: &str, max: usize) -> Result<CloudData, String> {
    // «1234,56 7890,12» usa la coma como decimal; «1234.56,7890.12», como separador
    let probe = t.lines().map(|l| l.trim()).find(|l| l.starts_with(|c: char| c.is_ascii_digit() || c == '-')).unwrap_or("");
    let comma_dec = probe.contains(',') && !probe.contains('.') && (probe.contains(' ') || probe.contains(';') || probe.contains('\t'));
    let n = t.lines().count();
    let step = n.div_ceil(max.max(1)).max(1);
    let mut acc: Option<Acc> = None;
    let mut total = 0;
    let mut f: Vec<f64> = Vec::new();
    for l in t.lines() {
        f.clear();
        for w in l.split(|c: char| c.is_whitespace() || c == ';' || (c == ',' && !comma_dec)).filter(|w| !w.is_empty()) {
            match if comma_dec { w.replace(',', ".").parse::<f64>() } else { w.parse::<f64>() } {
                Ok(v) => f.push(v),
                Err(_) => {
                    f.clear();
                    break;
                }
            }
        }
        if f.len() < 3 {
            continue;
        }
        total += 1;
        if (total - 1) % step != 0 {
            continue;
        }
        let rgb = if f.len() >= 7 { Some(&f[f.len() - 3..]) } else if f.len() == 6 { Some(&f[3..6]) } else { None }.filter(|c| c.iter().all(|v| (0.0..=65535.0).contains(v))).map(|c| [c[0] as u16, c[1] as u16, c[2] as u16]);
        let i = if f.len() == 4 || f.len() >= 7 { f[3].clamp(0.0, 65535.0) as u16 } else { 0 };
        let p = P3::new(f[0], f[1], f[2]);
        acc.get_or_insert_with(|| Acc::new(P3::new(p.x.floor(), p.y.floor(), p.z.floor()), n / step + 1)).push(p, i, 0, rgb);
    }
    acc.ok_or("El archivo no tiene renglones «x y z»")?.done(total as u64)
}

impl CloudData {
    pub fn at(&self, i: usize) -> P3 {
        let p = self.pts[i];
        P3::new(self.origin.x + p[0] as f64, self.origin.y + p[1] as f64, self.origin.z + p[2] as f64)
    }
    pub fn bbox(&self) -> BBox {
        BBox { min: self.lo.xy(), max: self.hi.xy() }
    }
    /// ¿Viene clasificada con puntos de terreno (clase 2)?
    pub fn has_ground(&self) -> bool {
        self.class.iter().filter(|c| **c == 2).count() * 200 > self.pts.len()
    }
    pub fn color(&self, i: usize, mode: CloudColor) -> [u8; 3] {
        let h = || crate::surface::ramp((self.origin.z + self.pts[i][2] as f64 - self.lo.z) / (self.hi.z - self.lo.z).max(1e-6));
        match mode {
            CloudColor::Real => self.rgb.get(i).copied().unwrap_or_else(h),
            CloudColor::Height => h(),
            CloudColor::Intensity => self.inten.get(i).map(|v| [*v, *v, *v]).unwrap_or_else(h),
            CloudColor::Class => match self.class[i] {
                2 => [170, 120, 70],
                3 => [120, 190, 90],
                4 => [70, 160, 60],
                5 => [30, 120, 40],
                6 => [220, 90, 70],
                9 => [60, 120, 220],
                10 | 11 | 17 => [150, 150, 160],
                7 | 18 => [255, 0, 200],
                _ => [200, 200, 200],
            },
        }
    }

    /// Puntos del terreno, uno por celda de `cell` metros. Usa la clase 2 si la nube viene clasificada; si no,
    /// quita edificios y árboles con una apertura morfológica progresiva (Zhang 2003) sobre los mínimos.
    pub fn ground(&self, cell: f64, max_slope: f64, max_object: f64) -> Vec<P3> {
        let classed = self.has_ground();
        let cell = cell.max(0.05).max(((self.hi.x - self.lo.x) * (self.hi.y - self.lo.y) / 4.0e6).max(0.0).sqrt());
        let nx = ((self.hi.x - self.lo.x) / cell) as usize + 1;
        let ny = ((self.hi.y - self.lo.y) / cell) as usize + 1;
        let mut low: Vec<(f64, u32)> = vec![(f64::INFINITY, u32::MAX); nx * ny];
        // un error suelto muy por debajo arrastraría la celda: se descarta lo que está bajo el 0,01 % inferior
        let floor = {
            let step = (self.pts.len() / 200_000).max(1);
            let mut z: Vec<f32> = self.pts.iter().step_by(step).map(|p| p[2]).collect();
            z.sort_by(|a, b| a.total_cmp(b));
            let q = |f: f64| z[((z.len() - 1) as f64 * f) as usize] as f64;
            self.origin.z + q(0.002) - (q(0.5) - q(0.002)).max(5.0)
        };
        for i in 0..self.pts.len() {
            if (classed && self.class[i] != 2) || matches!(self.class[i], 7 | 18) {
                continue;
            }
            let p = self.at(i);
            if p.z < floor {
                continue;
            }
            let c = &mut low[((p.y - self.lo.y) / cell) as usize * nx + ((p.x - self.lo.x) / cell) as usize];
            if p.z < c.0 {
                *c = (p.z, i as u32);
            }
        }
        let mut keep: Vec<bool> = low.iter().map(|c| c.1 != u32::MAX).collect();
        if !classed {
            let mut z: Vec<f64> = low.iter().map(|c| c.0).collect();
            let mut w = 1usize;
            let max_w = (max_object / cell / 2.0).ceil().max(1.0) as usize;
            let mut prev = 0usize;
            while w <= max_w.max(1) {
                let o = opening(&z, nx, ny, w);
                let dh = (max_slope * (w - prev) as f64 * 2.0 * cell + 0.15).min(3.0f64.max(max_slope * cell * 2.0));
                for i in 0..z.len() {
                    if keep[i] && z[i] - o[i] > dh {
                        keep[i] = false;
                    }
                }
                z = o;
                prev = w;
                w = if w >= max_w { max_w + 1 } else { (w * 2).min(max_w) };
            }
        }
        low.iter().zip(&keep).filter(|(c, k)| **k && c.1 != u32::MAX).map(|(c, _)| self.at(c.1 as usize)).collect()
    }
}

/// Erosión y luego dilatación con una ventana cuadrada de radio `r`; las celdas vacías no cuentan.
fn opening(z: &[f64], nx: usize, ny: usize, r: usize) -> Vec<f64> {
    fn pass(v: &[f64], nx: usize, ny: usize, r: usize, min: bool) -> Vec<f64> {
        let best = |a: f64, b: f64| match (a.is_finite(), b.is_finite()) {
            (true, true) => if min { a.min(b) } else { a.max(b) },
            (true, false) => a,
            _ => b,
        };
        // filas y luego columnas, con cola monótona: el costo no depende del tamaño de la ventana
        let line = |src: &dyn Fn(usize) -> f64, n: usize, out: &mut dyn FnMut(usize, f64)| {
            let mut q: std::collections::VecDeque<(usize, f64)> = Default::default();
            let mut next = 0;
            for i in 0..n {
                while next < n && next <= i + r {
                    let v = src(next);
                    if v.is_finite() {
                        while q.back().map(|b| if min { b.1 >= v } else { b.1 <= v }).unwrap_or(false) {
                            q.pop_back();
                        }
                        q.push_back((next, v));
                    }
                    next += 1;
                }
                while q.front().map(|f| f.0 + r < i).unwrap_or(false) {
                    q.pop_front();
                }
                out(i, q.front().map(|f| f.1).unwrap_or(f64::INFINITY));
            }
        };
        let mut a = vec![f64::INFINITY; v.len()];
        for y in 0..ny {
            line(&|x| v[y * nx + x], nx, &mut |x, k| a[y * nx + x] = k);
        }
        let mut b = vec![f64::INFINITY; v.len()];
        for x in 0..nx {
            line(&|y| a[y * nx + x], ny, &mut |y, k| b[y * nx + x] = best(k, f64::INFINITY));
        }
        b
    }
    pass(&pass(z, nx, ny, r, true), nx, ny, r, false)
}

impl crate::project::Project {
    pub fn add_cloud(&mut self, name: &str, path: &str, data: CloudData) -> u64 {
        let id = self.new_id();
        self.clouds.push(Cloud { id, name: name.into(), path: path.into(), visible: true, color: CloudColor::Real, data: Some(Arc::new(data)) });
        id
    }
    /// Crea una superficie con el terreno de una nube. Devuelve la superficie y cuántos puntos usó.
    pub fn surface_from_cloud(&mut self, cid: u64, name: &str, cell: f64, slope: f64, object: f64) -> Result<(u64, usize), String> {
        let c = self.clouds.iter().find(|c| c.id == cid).ok_or("No existe esa nube")?;
        let d = c.data.clone().ok_or_else(|| format!("La nube «{}» no está cargada", c.name))?;
        if !(cell > 0.0 && slope >= 0.0 && object >= 0.0) {
            return Err("La separación debe ser mayor que cero".into());
        }
        let g = d.ground(cell, slope, object);
        if g.len() < 3 {
            return Err("No quedaron puntos de terreno: revise la separación".into());
        }
        let n = g.len();
        let sid = self.create_surface(name, vec![]);
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.id == sid) {
            s.definition.extra_points = g;
            // sin esto el borde de la nube se une con triángulos larguísimos
            s.definition.max_edge = (cell * 12.0).max(object * 1.5);
        }
        self.rebuild_surface(sid);
        Ok((sid, n))
    }
    pub fn cloud_extents(&self) -> BBox {
        let mut b = BBox::empty();
        self.clouds.iter().filter(|c| c.visible).filter_map(|c| c.data.as_ref()).for_each(|d| b.merge(&d.bbox()));
        b
    }
}

/// Punto más cercano de la nube a `p` en planta, dentro de `tol`.
pub fn nearest(d: &CloudData, p: P2, tol: f64) -> Option<P3> {
    let (x, y) = ((p.x - d.origin.x) as f32, (p.y - d.origin.y) as f32);
    let t = (tol * tol) as f32;
    d.pts.iter().enumerate().map(|(i, q)| ((q[0] - x).powi(2) + (q[1] - y).powi(2), i)).filter(|k| k.0 <= t).min_by(|a, b| a.0.total_cmp(&b.0)).map(|k| d.at(k.1))
}
