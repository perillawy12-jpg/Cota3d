//! Imágenes ráster del dibujo (ortofotos, escaneos): búsqueda del archivo, lectura y georreferencia.
use crate::geom::P2;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub struct Raster {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    /// Tamaño original: las muy grandes se reducen al cargarlas.
    pub full: (u32, u32),
}

/// Lado máximo con que se guarda una imagen en memoria.
const MAX_SIDE: u32 = 4096;

fn dirs() -> &'static Mutex<Vec<PathBuf>> {
    static D: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
    D.get_or_init(Default::default)
}

type Cache = HashMap<String, Option<Arc<Raster>>>;
fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// Carpeta donde buscar imágenes y referencias con ruta relativa o que vienen de otro computador.
pub fn add_dir(d: &Path) {
    let mut v = dirs().lock().unwrap();
    if !d.as_os_str().is_empty() && !v.iter().any(|x| x == d) {
        v.insert(0, d.to_path_buf());
        v.truncate(16);
        // lo que antes no apareció puede estar aquí
        cache().lock().unwrap().retain(|_, r| r.is_some());
    }
}

/// Archivo en disco de una ruta guardada en el dibujo: tal cual, relativa a las carpetas conocidas o, si la
/// ruta es de otro equipo, por su nombre junto al dibujo.
pub fn find(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    if p.is_absolute() && p.is_file() {
        return Some(p.into());
    }
    let norm = path.replace('\\', "/");
    let name = norm.rsplit('/').next().unwrap_or(&norm).to_string();
    let rel = norm.trim_start_matches("./");
    dirs().lock().unwrap().iter().flat_map(|d| [d.join(rel), d.join(&name)]).find(|c| c.is_file())
}

/// Imagen decodificada (con memoria de las ya leídas). None si no aparece o no se puede leer.
pub fn load(path: &str) -> Option<Arc<Raster>> {
    if let Some(r) = cache().lock().unwrap().get(path) {
        return r.clone();
    }
    let r = find(path).and_then(|p| read(&p)).map(Arc::new);
    cache().lock().unwrap().insert(path.to_string(), r.clone());
    r
}

fn read(p: &Path) -> Option<Raster> {
    let mut rd = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?;
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(3 << 30);
    rd.limits(lim);
    let im = rd.decode().ok()?;
    let full = (im.width(), im.height());
    let im = if full.0.max(full.1) > MAX_SIDE { im.thumbnail(MAX_SIDE, MAX_SIDE) } else { im };
    let im = im.into_rgba8();
    Some(Raster { w: im.width(), h: im.height(), rgba: im.into_raw(), full })
}

/// Colocación de una ortofoto según su archivo de mundo (.tfw, .jgw, .pgw, .wld…): esquina inferior
/// izquierda y los dos lados completos. El archivo da el centro del píxel superior izquierdo.
pub fn world_file(img: &Path, size: (u32, u32)) -> Option<(P2, P2, P2)> {
    let ext = img.extension()?.to_string_lossy().to_string();
    let c: Vec<char> = ext.chars().collect();
    let short = format!("{}{}w", c.first()?, c.last()?);
    let txt = [short.clone(), short.to_uppercase(), format!("{ext}w"), "wld".into(), "WLD".into()].iter().find_map(|e| std::fs::read_to_string(img.with_extension(e)).ok())?;
    let v: Vec<f64> = txt.split_whitespace().filter_map(|s| s.replace(',', ".").parse().ok()).collect();
    if v.len() < 6 || v.iter().any(|x| !x.is_finite()) {
        return None;
    }
    let (col, row) = (P2::new(v[0], v[1]), P2::new(v[2], v[3]));
    let (w, h) = (size.0 as f64, size.1 as f64);
    if col.cross(row).abs() < 1e-300 {
        return None;
    }
    let top_left = P2::new(v[4], v[5]).sub(col.scale(0.5)).sub(row.scale(0.5));
    let (u, down) = (col.scale(w), row.scale(h));
    Some((top_left.add(down), u, down.scale(-1.0)))
}
