//! Compatibilidad con DWG mediante un convertidor instalado en el equipo.
//!
//! DWG es un formato cerrado de Autodesk; Cota 3D no lo decodifica por sí mismo sino que usa,
//! en este orden de preferencia, el que encuentre:
//!   1. El motor sin ventana de AutoCAD / Civil 3D (`accoreconsole.exe`), si está instalado.
//!   2. ODA File Converter (gratuito, de la Open Design Alliance).
//!   3. LibreDWG (`dwg2dxf` / `dxf2dwg`) en la carpeta `tools\libredwg` junto al ejecutable o en el PATH.
//! El intercambio interno se hace en DXF, que Cota 3D lee y escribe de forma nativa.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Señal para cancelar una conversión en curso (mata los procesos del convertidor).
pub type Cancel = Arc<AtomicBool>;

#[derive(Clone, Debug, PartialEq)]
pub enum Converter {
    AutoCad { exe: PathBuf, product: String },
    Oda(PathBuf),
    LibreDwg(PathBuf),
}

impl Converter {
    pub fn label(&self) -> String {
        match self {
            Converter::AutoCad { product, .. } => format!("{} (accoreconsole)", product),
            Converter::Oda(_) => "ODA File Converter".into(),
            Converter::LibreDwg(_) => "LibreDWG".into(),
        }
    }
    pub fn path(&self) -> &Path {
        match self {
            Converter::AutoCad { exe, .. } => exe,
            Converter::Oda(p) | Converter::LibreDwg(p) => p,
        }
    }
}

pub const VERSIONS: [&str; 6] = ["2018", "2013", "2010", "2007", "2004", "2000"];

fn program_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Ok(p) = std::env::var(var) {
            let pb = PathBuf::from(p);
            if !v.contains(&pb) {
                v.push(pb);
            }
        }
    }
    if v.is_empty() {
        v.push(PathBuf::from(r"C:\Program Files"));
    }
    v
}

fn subdirs(p: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

/// Busca convertidores instalados. El primero de la lista es el que se usa.
pub fn detect() -> Vec<Converter> {
    let mut found = Vec::new();
    // AutoCAD / Civil 3D: la versión más reciente primero; Civil 3D antes que AutoCAD simple
    let mut acad: Vec<(i32, bool, PathBuf, String)> = Vec::new();
    for pf in program_dirs() {
        for d in subdirs(&pf.join("Autodesk")) {
            let exe = d.join("accoreconsole.exe");
            if exe.is_file() {
                let name = d.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let year: i32 = name.split_whitespace().filter_map(|w| w.parse().ok()).next().unwrap_or(0);
                let civil = name.to_lowercase().contains("civil") || d.join("C3D").is_dir();
                acad.push((year, civil, exe, name));
            }
        }
    }
    acad.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    for (_, _, exe, name) in acad {
        found.push(Converter::AutoCad { exe, product: name });
    }
    for pf in program_dirs() {
        for d in subdirs(&pf.join("ODA")) {
            let exe = d.join("ODAFileConverter.exe");
            if exe.is_file() {
                found.push(Converter::Oda(exe));
            }
        }
    }
    let mut lib_dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            lib_dirs.push(dir.join("tools").join("libredwg"));
            lib_dirs.push(dir.join("libredwg"));
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        lib_dirs.extend(std::env::split_paths(&path));
    }
    for d in lib_dirs {
        let exe = d.join(if cfg!(windows) { "dwg2dxf.exe" } else { "dwg2dxf" });
        if exe.is_file() {
            found.push(Converter::LibreDwg(d));
            break;
        }
    }
    found
}

/// Carpeta temporal con nombre ASCII (los scripts de AutoCAD no aceptan bien tildes en rutas).
fn work_dir() -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let mut base = std::env::temp_dir();
    if base.to_string_lossy().chars().any(|c| !c.is_ascii()) {
        base = PathBuf::from(if cfg!(windows) { r"C:\Windows\Temp" } else { "/tmp" });
    }
    let d = base.join("cota3d_dwg").join(stamp.to_string());
    std::fs::create_dir_all(&d).map_err(|e| format!("No se pudo crear la carpeta temporal: {e}"))?;
    Ok(d)
}

fn run(cmd: Command, timeout: Duration) -> Result<(), String> {
    run_c(cmd, timeout, None)
}

fn run_c(mut cmd: Command, timeout: Duration, cancel: Option<&Cancel>) -> Result<(), String> {
    // la salida del convertidor no debe mezclarse con la nuestra (rompería el protocolo MCP por stdio)
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // sin ventana de consola
    }
    let mut child = cmd.spawn().map_err(|e| format!("No se pudo iniciar el convertidor: {e}"))?;
    let t0 = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) => {
                if t0.elapsed() > timeout {
                    let _ = child.kill();
                    return Err(format!("El convertidor no terminó en {} s", timeout.as_secs()));
                }
                if cancel.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CANCELLED.into());
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn script(dir: &Path, name: &str, lines: &[String]) -> Result<PathBuf, String> {
    let p = dir.join(name);
    let mut s = lines.join("\r\n");
    s.push_str("\r\n");
    std::fs::write(&p, s).map_err(|e| e.to_string())?;
    Ok(p)
}

/// Convierte un DWG a DXF y devuelve los bytes del DXF.
pub fn dwg_to_dxf(conv: &Converter, dwg: &Path) -> Result<Vec<u8>, String> {
    let dir = work_dir()?;
    let input = dir.join("entrada.dwg");
    std::fs::copy(dwg, &input).map_err(|e| format!("No se pudo leer {}: {e}", dwg.display()))?;
    let out = dir.join("salida.dxf");
    match conv {
        Converter::AutoCad { exe, .. } => {
            // 1) EXPORTTOAUTOCAD convierte los objetos de Civil 3D (superficies, alineamientos, etiquetas,
            //    vistas de perfil y sección…) en geometría AutoCAD normal; sin esto se pierden en el DXF.
            let exported = dir.join("exportado.dwg");
            let scr1 = script(&dir, "a_export.scr", &["FILEDIA".into(), "0".into(), "-EXPORTTOAUTOCAD".into(), "".into(), format!("\"{}\"", exported.display()), "_.QUIT".into(), "_Y".into()])?;
            let mut c1 = Command::new(exe);
            c1.arg("/i").arg(&input).arg("/s").arg(&scr1);
            let _ = run(c1, Duration::from_secs(600));
            let src = if exported.is_file() && std::fs::metadata(&exported).map(|m| m.len() > 0).unwrap_or(false) { exported.clone() } else { input.clone() };
            // 2) DXF del dibujo ya explotado
            let scr = script(
                &dir,
                "a_dxf.scr",
                &["FILEDIA".into(), "0".into(), "_.DXFOUT".into(), format!("\"{}\"", out.display()), "_V".into(), "_2018".into(), "16".into(), "_.QUIT".into(), "_Y".into()],
            )?;
            let mut c = Command::new(exe);
            c.arg("/i").arg(&src).arg("/s").arg(&scr);
            run(c, Duration::from_secs(300))?;
        }
        Converter::Oda(exe) => {
            let outdir = dir.join("out");
            std::fs::create_dir_all(&outdir).map_err(|e| e.to_string())?;
            let mut c = Command::new(exe);
            c.arg(&dir).arg(&outdir).arg("ACAD2018").arg("DXF").arg("0").arg("1").arg("entrada.dwg");
            run(c, Duration::from_secs(300))?;
            let produced = outdir.join("entrada.dxf");
            if produced.is_file() {
                std::fs::rename(&produced, &out).map_err(|e| e.to_string())?;
            }
        }
        Converter::LibreDwg(d) => {
            let mut c = Command::new(d.join(if cfg!(windows) { "dwg2dxf.exe" } else { "dwg2dxf" }));
            c.arg("-y").arg("-o").arg(&out).arg(&input);
            run(c, Duration::from_secs(300))?;
        }
    }
    let bytes = std::fs::read(&out).map_err(|_| format!("{} no produjo el DXF (¿el DWG está dañado o protegido?)", conv.label()))?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(bytes)
}

// ---------- caché de conversiones ----------

fn cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Cota3D").join("cache_dwg")
}

/// Archivo de caché para un DWG: depende de la ruta, el tamaño y la fecha de modificación,
/// así que si el DWG cambia se vuelve a convertir.
pub fn cache_path(dwg: &Path) -> Option<PathBuf> {
    let md = std::fs::metadata(dwg).ok()?;
    let mt = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    let canon = std::fs::canonicalize(dwg).unwrap_or_else(|_| dwg.to_path_buf());
    let key = format!("{}|{}|{}|v2", canon.display(), md.len(), mt);
    // FNV-1a de 64 bits
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    Some(cache_dir().join(format!("{:016x}.dxf", h)))
}

fn cache_store(dwg: &Path, dxf: &Path) {
    let Some(dest) = cache_path(dwg) else { return };
    let dir = cache_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = std::fs::copy(dxf, &dest);
    // conservar solo las 12 conversiones más recientes
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut v: Vec<(std::time::SystemTime, PathBuf)> = rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        if v.len() > 12 {
            v.sort();
            for (_, p) in v.iter().take(v.len() - 12) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

/// ¿El DXF contiene objetos de Civil 3D o proxies sin convertir?
fn has_civil_objects(dxf: &[u8]) -> bool {
    let find = |pat: &[u8]| dxf.windows(pat.len()).any(|w| w == pat);
    find(b"\nAECC_") || find(b"ACAD_PROXY_ENTITY")
}

/// Abre un DWG por etapas, enviando mensajes por `tx`:
/// - si hay una conversión guardada en caché para ese archivo, la usa al instante;
/// - con AutoCAD/Civil 3D lanza EN PARALELO un DXFOUT directo (vista previa rápida) y
///   EXPORTTOAUTOCAD + DXFOUT (definitivo, con los objetos de Civil 3D). Si el dibujo no tiene
///   objetos de Civil 3D, la vista previa ya es la definitiva y se cancela la otra conversión.
pub fn open_dwg_staged(conv: Converter, path: PathBuf, tx: Sender<Job>, cancel: Cancel) {
    let label = conv.label();
    if let Some(c) = cache_path(&path).filter(|c| c.is_file()) {
        let _ = tx.send(Job::Stage("Leyendo la conversión guardada…".into()));
        let result = std::fs::read(&c).map_err(|e| e.to_string());
        let _ = tx.send(Job::Opened { path, conv: format!("{} · caché", label), result, final_: true });
        return;
    }
    let Converter::AutoCad { exe, .. } = &conv else {
        let _ = tx.send(Job::Stage(format!("Convirtiendo con {}…", label)));
        let result = dwg_to_dxf(&conv, &path);
        if result.is_ok() {
            if let (Some(c), Ok(b)) = (cache_path(&path), &result) {
                let _ = std::fs::create_dir_all(cache_dir());
                let _ = std::fs::write(c, b);
            }
        }
        let _ = tx.send(Job::Opened { path, conv: label, result, final_: true });
        return;
    };
    let dir = match work_dir() {
        Ok(d) => d,
        Err(e) => {
            let _ = tx.send(Job::Opened { path, conv: label, result: Err(e), final_: true });
            return;
        }
    };
    let (in_a, in_b) = (dir.join("rapido.dwg"), dir.join("completo.dwg"));
    if let Err(e) = std::fs::copy(&path, &in_a).and_then(|_| std::fs::copy(&path, &in_b)) {
        let _ = tx.send(Job::Opened { path: path.clone(), conv: label, result: Err(format!("No se pudo leer {}: {e}", path.display())), final_: true });
        return;
    }
    let done_b: Cancel = Arc::new(AtomicBool::new(false));
    let cancel_b: Cancel = Arc::new(AtomicBool::new(false));
    // --- vista previa (hilo aparte)
    let quick = {
        let (exe, dir, tx, path, label, cancel, done_b, cancel_b) = (exe.clone(), dir.clone(), tx.clone(), path.clone(), label.clone(), cancel.clone(), done_b.clone(), cancel_b.clone());
        std::thread::spawn(move || {
            let out = dir.join("rapido.dxf");
            let scr = match script(&dir, "rapido.scr", &["FILEDIA".into(), "0".into(), "_.DXFOUT".into(), format!("\"{}\"", out.display()), "_V".into(), "_2018".into(), "16".into(), "_.QUIT".into(), "_Y".into()]) {
                Ok(s) => s,
                Err(_) => return,
            };
            let mut c = Command::new(&exe);
            c.arg("/i").arg(&in_a).arg("/s").arg(&scr);
            let quit = Arc::new(AtomicBool::new(false));
            let watcher = {
                let (quit, cancel, done_b) = (quit.clone(), cancel.clone(), done_b.clone());
                std::thread::spawn(move || loop {
                    if cancel.load(Ordering::Relaxed) || done_b.load(Ordering::Relaxed) {
                        quit.store(true, Ordering::Relaxed);
                        return;
                    }
                    if quit.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                })
            };
            let r = run_c(c, Duration::from_secs(3600), Some(&quit));
            quit.store(true, Ordering::Relaxed);
            let _ = watcher.join();
            if r.is_err() || done_b.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) {
                return;
            }
            let Ok(bytes) = std::fs::read(&out) else { return };
            if !has_civil_objects(&bytes) {
                // dibujo de AutoCAD puro: la vista previa ya es completa
                cancel_b.store(true, Ordering::Relaxed);
                cache_store(&path, &out);
                let _ = tx.send(Job::Opened { path, conv: label, result: Ok(bytes), final_: true });
            } else {
                let _ = tx.send(Job::Opened { path, conv: label, result: Ok(bytes), final_: false });
            }
        })
    };
    // --- definitivo (este hilo)
    let both = |a: &Cancel, b: &Cancel| -> Cancel {
        let c: Cancel = Arc::new(AtomicBool::new(false));
        let (a, b, c2) = (a.clone(), b.clone(), c.clone());
        std::thread::spawn(move || loop {
            if a.load(Ordering::Relaxed) || b.load(Ordering::Relaxed) {
                c2.store(true, Ordering::Relaxed);
                return;
            }
            if Arc::strong_count(&c2) == 1 {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        });
        c
    };
    let stop = both(&cancel, &cancel_b);
    let _ = tx.send(Job::Stage("Convirtiendo los objetos de Civil 3D (EXPORTTOAUTOCAD)…".into()));
    let exported = dir.join("exportado.dwg");
    let result: Result<Vec<u8>, String> = (|| {
        let scr1 = script(&dir, "a_export.scr", &["FILEDIA".into(), "0".into(), "-EXPORTTOAUTOCAD".into(), "".into(), format!("\"{}\"", exported.display()), "_.QUIT".into(), "_Y".into()])?;
        let mut c1 = Command::new(exe);
        c1.arg("/i").arg(&in_b).arg("/s").arg(&scr1);
        run_c(c1, Duration::from_secs(7200), Some(&stop))?;
        let src = if exported.is_file() && std::fs::metadata(&exported).map(|m| m.len() > 0).unwrap_or(false) { exported.clone() } else { in_b.clone() };
        let _ = tx.send(Job::Stage("Escribiendo el DXF del dibujo convertido…".into()));
        let out = dir.join("completo.dxf");
        let scr2 = script(&dir, "a_dxf.scr", &["FILEDIA".into(), "0".into(), "_.DXFOUT".into(), format!("\"{}\"", out.display()), "_V".into(), "_2018".into(), "16".into(), "_.QUIT".into(), "_Y".into()])?;
        let mut c2 = Command::new(exe);
        c2.arg("/i").arg(&src).arg("/s").arg(&scr2);
        run_c(c2, Duration::from_secs(3600), Some(&stop))?;
        let b = std::fs::read(&out).map_err(|_| format!("{} no produjo el DXF (¿el DWG está dañado o protegido?)", label))?;
        cache_store(&path, &out);
        Ok(b)
    })();
    drop(stop);
    if cancel_b.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
        // la vista previa resultó completa y ya se envió
        let _ = quick.join();
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    done_b.store(true, Ordering::Relaxed);
    let _ = quick.join();
    let _ = tx.send(Job::Opened { path, conv: label, result, final_: true });
    let _ = std::fs::remove_dir_all(&dir);
}

/// Guarda un DXF (bytes) como DWG en la versión indicada (2018, 2013, 2010, 2007, 2004 o 2000).
pub fn dxf_to_dwg(conv: &Converter, dxf: &[u8], dest: &Path, version: &str) -> Result<(), String> {
    let dir = work_dir()?;
    let input = dir.join("entrada.dxf");
    std::fs::write(&input, dxf).map_err(|e| e.to_string())?;
    let out = dir.join("salida.dwg");
    match conv {
        Converter::AutoCad { exe, .. } => {
            let scr = script(&dir, "b_dwg.scr", &["FILEDIA".into(), "0".into(), "_.SAVEAS".into(), version.into(), format!("\"{}\"", out.display()), "_.QUIT".into(), "_N".into()])?;
            let mut c = Command::new(exe);
            c.arg("/i").arg(&input).arg("/s").arg(&scr);
            run(c, Duration::from_secs(300))?;
        }
        Converter::Oda(exe) => {
            let outdir = dir.join("out");
            std::fs::create_dir_all(&outdir).map_err(|e| e.to_string())?;
            let mut c = Command::new(exe);
            c.arg(&dir).arg(&outdir).arg(format!("ACAD{}", version)).arg("DWG").arg("0").arg("1").arg("entrada.dxf");
            run(c, Duration::from_secs(300))?;
            let produced = outdir.join("entrada.dwg");
            if produced.is_file() {
                std::fs::rename(&produced, &out).map_err(|e| e.to_string())?;
            }
        }
        Converter::LibreDwg(d) => {
            let mut c = Command::new(d.join(if cfg!(windows) { "dxf2dwg.exe" } else { "dxf2dwg" }));
            c.arg("-y").arg("--as").arg("r2000").arg("-o").arg(&out).arg(&input);
            run(c, Duration::from_secs(300))?;
        }
    }
    if !out.is_file() {
        return Err(format!("{} no produjo el DWG", conv.label()));
    }
    std::fs::copy(&out, dest).map_err(|e| format!("No se pudo escribir {}: {e}", dest.display()))?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

pub const HOW_TO: &str = "Para abrir y guardar DWG, Cota 3D necesita uno de estos programas en el equipo:\n\n\
• AutoCAD o Civil 3D (cualquier versión desde 2018): se usa su motor sin ventana, accoreconsole.exe.\n\
• ODA File Converter (gratuito): https://www.opendesign.com/guestfiles/oda_file_converter\n\
• LibreDWG: copie dwg2dxf.exe y dxf2dwg.exe en la carpeta tools\\libredwg junto a Cota3D.exe.\n\n\
Mientras tanto puede usar DXF: Civil 3D y AutoCAD lo abren y guardan directamente.";

/// Resultado de un trabajo en segundo plano.
pub const CANCELLED: &str = "Cancelado por el usuario";

pub enum Job {
    /// `final_ = false`: vista previa rápida (sin objetos de Civil 3D); luego llega la definitiva.
    Opened { path: PathBuf, conv: String, result: Result<Vec<u8>, String>, final_: bool },
    /// Etapa actual, para mostrarla mientras se espera.
    Stage(String),
    Saved { path: PathBuf, conv: String, result: Result<(), String> },
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Convertidor falso (simula dwg2dxf/dxf2dwg copiando el archivo) para probar el flujo completo.
    #[test]
    fn pipeline_with_fake_libredwg() {
        let tools = std::env::temp_dir().join("cota_fake_libredwg");
        std::fs::create_dir_all(&tools).unwrap();
        for name in ["dwg2dxf", "dxf2dwg"] {
            let p = tools.join(name);
            // uso: <exe> -y [--as r2000] -o SALIDA ENTRADA
            std::fs::write(&p, "#!/bin/sh\nwhile [ \"$1\" != \"-o\" ]; do shift; done\ncp \"$3\" \"$2\"\n").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let conv = Converter::LibreDwg(tools.clone());
        let p = cota_core::sample::sample_project();
        let dxf = p.export_dxf(false);
        let dest = std::env::temp_dir().join("cota_prueba_salida.dwg");
        dxf_to_dwg(&conv, &dxf, &dest, "2018").unwrap();
        let back = dwg_to_dxf(&conv, &dest).unwrap();
        assert_eq!(back, dxf);
        let mut q = cota_core::Project::new("x");
        assert!(q.import_dxf(&back).unwrap().contains("entidades"));
        let _ = std::fs::remove_file(dest);
    }
}
