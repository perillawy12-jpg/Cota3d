//! Pruebas adversas de la aplicación: escritas buscando lo que falla, no lo que funciona.
use crate::app::{App, Tool};
use crate::commands::{run, COMMAND_LIST};
use cota_core::cad::{Entity, Geometry, ObjRef};
use cota_core::geom::{P2, P3};
use cota_core::points::CogoPoint;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

pub fn cuadro(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1500.0, 920.0))), events, focused: true, ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| app.frame(ui));
    // teselar es parte del costo real de un cuadro
    let shapes = std::mem::take(&mut out.shapes);
    let _ = ctx.tessellate(shapes, 1.0);
    out.textures_delta.clear();
}

pub fn tecla(k: egui::Key, ctrl: bool) -> egui::Event {
    let m = if ctrl { egui::Modifiers { ctrl: true, command: true, ..Default::default() } } else { Default::default() };
    egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m }
}
fn con_ctrl(app: &mut App, ctx: &egui::Context, k: egui::Key) {
    let m = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1500.0, 920.0))), events: vec![egui::Event::ModifiersChanged(m), tecla(k, true)], ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| app.frame(ui));
    out.textures_delta.clear();
}
pub fn mover(p: egui::Pos2) -> egui::Event {
    egui::Event::PointerMoved(p)
}
pub fn boton(p: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
}

fn dibujo_grande(n: usize) -> App {
    let mut a = App::new();
    let v: Vec<Entity> = (0..n)
        .map(|i| {
            let (x, y) = ((i % 1000) as f64, (i / 1000) as f64 * 2.0);
            Entity { id: i as u64 + 1, layer: "0".into(), color: None, geom: Geometry::Line { a: P3::new(x, y, 0.0), b: P3::new(x + 0.8, y + 1.0, 0.0) }, z: 0.0, thick: 0.0 }
        })
        .collect();
    a.doc.entities = v.into();
    a.doc.next_id = n as u64 + 10;
    a.changed();
    a
}

pub fn ejemplo() -> App {
    let mut a = App::new();
    a.doc = cota_core::sample::sample_project();
    a.changed();
    a
}

pub fn temporal(nombre: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cota-adv-{}-{}", std::process::id(), nombre));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ───────────── no perder el trabajo ─────────────

#[test]
fn ctrl_n_con_cambios_no_borra_el_dibujo_sin_preguntar() {
    let ctx = egui::Context::default();
    let mut a = App::new();
    run(&mut a, "REC");
    run(&mut a, "0,0");
    run(&mut a, "10,10");
    cuadro(&mut a, &ctx, vec![]);
    con_ctrl(&mut a, &ctx, egui::Key::N);
    assert_eq!(a.doc.entities.len(), 1, "Ctrl+N descartó el trabajo sin guardar");
}

#[test]
fn abrir_otro_archivo_con_cambios_no_descarta() {
    let d = temporal("abrir");
    let f = d.join("otro.cota");
    std::fs::write(&f, cota_core::Project::new("Otro").to_json()).unwrap();
    let mut a = App::new();
    run(&mut a, "REC");
    run(&mut a, "0,0");
    run(&mut a, "10,10");
    a.open_path(f);
    assert_eq!(a.doc.entities.len(), 1, "abrir descartó el trabajo sin guardar");
}

#[test]
fn guardar_deja_copia_de_la_version_anterior() {
    let d = temporal("bak");
    let f = d.join("obra.cota");
    let mut a = App::new();
    a.path = Some(f.clone());
    run(&mut a, "REC");
    run(&mut a, "0,0");
    run(&mut a, "10,10");
    a.save(false);
    let v1 = std::fs::read(&f).unwrap();
    a.doc.entities.clear();
    a.changed();
    a.save(false);
    let copia = std::fs::read_dir(&d).unwrap().flatten().find(|e| e.path() != f).expect("no quedó respaldo de la versión anterior").path();
    assert_eq!(std::fs::read(copia).unwrap(), v1);
}

#[test]
fn guardar_que_falla_no_dana_el_archivo_ni_marca_guardado() {
    let d = temporal("falla");
    let f = d.join("no-existe").join("obra.cota");
    let mut a = App::new();
    run(&mut a, "REC");
    run(&mut a, "0,0");
    run(&mut a, "10,10");
    a.path = Some(f);
    a.save(false);
    assert!(a.dirty, "si no se pudo escribir, el dibujo sigue sin guardar");
}

#[test]
fn abrir_un_dxf_no_lo_mezcla_con_el_proyecto_abierto() {
    let d = temporal("dxf");
    let f = d.join("plano.dxf");
    let mut p = cota_core::Project::new("p");
    p.add_entity(Geometry::Circle { c: P2::new(5.0, 5.0), r: 1.0 });
    std::fs::write(&f, p.export_dxf(false)).unwrap();
    let mut a = ejemplo();
    a.dirty = false;
    a.open_path(f);
    assert!(a.doc.points.is_empty(), "el DXF quedó mezclado con el proyecto que estaba abierto");
}

#[test]
fn abrir_otro_proyecto_reinicia_herramienta_y_presentacion() {
    let d = temporal("reinicia");
    let f = d.join("otro.cota");
    std::fs::write(&f, cota_core::Project::new("Otro").to_json()).unwrap();
    let mut a = ejemplo();
    a.dirty = false;
    a.active_layout = a.doc.layouts.first().map(|l| l.id);
    a.set_tool(Tool::Structure { net: a.doc.pipe_networks[0].id, last: Some(1) });
    a.open_path(f);
    assert_eq!(a.active_layout, None);
    assert_eq!(a.tool, Tool::Select);
}

// ───────────── archivos con tildes ─────────────

#[test]
fn landxml_latin1_conserva_la_enye() {
    let d = temporal("latin1");
    let f = d.join("puntos.xml");
    let x = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><LandXML><CgPoints><CgPoint name=\"1\" desc=\"CA\u{d1}O\">100 200 5</CgPoint></CgPoints></LandXML>";
    std::fs::write(&f, x.chars().map(|c| c as u8).collect::<Vec<u8>>()).unwrap();
    let mut a = App::new();
    a.open_path(f);
    assert_eq!(a.doc.points[0].desc, "CAÑO");
}

// ───────────── coherencia del modelo ─────────────

#[test]
fn mover_el_eje_recalcula_perfil_y_corredor() {
    let mut a = ejemplo();
    let al = a.doc.alignments[0].clone();
    let antes = a.doc.profiles.iter().find(|p| p.alignment_id == al.id && matches!(p.kind, cota_core::profile::ProfileKind::Surface { .. })).unwrap().elevation_at(50.0).unwrap();
    a.selection = vec![ObjRef::Alignment(al.id)];
    a.move_selection(P2::new(0.0, 25.0), false);
    let q = a.doc.alignments[0].point_at(50.0, 0.0).unwrap().0;
    let z = a.doc.surfaces[0].tin.elevation_at(q).unwrap();
    let p = a.doc.profiles.iter().find(|p| p.alignment_id == al.id && matches!(p.kind, cota_core::profile::ProfileKind::Surface { .. })).unwrap().elevation_at(50.0).unwrap();
    assert!((p - z).abs() < 0.01, "el perfil sigue en {p} (antes {antes}) y el terreno bajo el eje nuevo está en {z}");
}

#[test]
fn borrar_un_punto_recalcula_la_superficie() {
    let mut a = ejemplo();
    let n = a.doc.surfaces[0].tin.vertices.len();
    let num = a.doc.points[40].number;
    a.selection = vec![ObjRef::Point(num)];
    a.delete_selection();
    assert!(a.doc.surfaces[0].tin.vertices.len() < n, "la superficie sigue usando el punto borrado");
}

#[test]
fn girar_puntos_los_gira() {
    let mut a = App::new();
    a.doc.add_points(vec![CogoPoint { number: 1, northing: 0.0, easting: 10.0, elevation: 1.0, desc: "A".into() }]);
    a.selection = vec![ObjRef::Point(1)];
    a.rotate_selection(P2::new(0.0, 0.0), std::f64::consts::FRAC_PI_2);
    assert!((a.doc.points[0].northing - 10.0).abs() < 1e-9 && a.doc.points[0].easting.abs() < 1e-9, "{:?}", a.doc.points[0]);
}

#[test]
fn capa_bloqueada_protege_sus_objetos() {
    let mut a = App::new();
    run(&mut a, "REC");
    run(&mut a, "0,0");
    run(&mut a, "10,10");
    let (id, capa) = (a.doc.entities[0].id, a.doc.entities[0].layer.clone());
    a.doc.layers.iter_mut().find(|l| l.name == capa).unwrap().locked = true;
    a.selection = vec![ObjRef::Entity(id)];
    a.move_selection(P2::new(5.0, 0.0), false);
    a.selection = vec![ObjRef::Entity(id)];
    a.delete_selection();
    assert_eq!(a.doc.entities.len(), 1, "se borró un objeto de una capa bloqueada");
    assert!((a.doc.entities[0].bbox().min.x).abs() < 1e-9, "se movió un objeto de una capa bloqueada");
}

// ───────────── dibujos grandes (en modo release son tiempos reales) ─────────────

const F: u32 = if cfg!(debug_assertions) { 12 } else { 1 };

#[test]
fn deshacer_en_un_dibujo_grande_es_inmediato() {
    let mut a = dibujo_grande(300_000);
    let t = Instant::now();
    for i in 0..10 {
        a.checkpoint();
        a.doc.current_layer = format!("L{i}");
        a.changed();
    }
    for _ in 0..10 {
        a.do_undo();
    }
    eprintln!("300 mil objetos: 10 cambios y 10 deshacer en {:?}", t.elapsed());
    assert!(t.elapsed() < Duration::from_millis(400) * F, "10 cambios y 10 deshacer: {:?}", t.elapsed());
    assert_eq!(a.doc.entities.len(), 300_000);
}

#[test]
fn seleccionar_por_ventana_100_mil_objetos() {
    let ctx = egui::Context::default();
    let mut a = dibujo_grande(100_000);
    a.zoom_extents();
    for _ in 0..3 {
        cuadro(&mut a, &ctx, vec![]);
    }
    let (p, q) = (egui::pos2(300.0, 175.0), egui::pos2(1190.0, 780.0));
    let t = Instant::now();
    cuadro(&mut a, &ctx, vec![mover(p)]);
    cuadro(&mut a, &ctx, vec![boton(p, true)]);
    cuadro(&mut a, &ctx, vec![mover(egui::pos2(700.0, 400.0))]);
    cuadro(&mut a, &ctx, vec![mover(q)]);
    cuadro(&mut a, &ctx, vec![boton(q, false)]);
    assert!(a.selection.len() > 90_000, "solo {} seleccionados", a.selection.len());
    assert!(t.elapsed() < Duration::from_millis(1500) * F, "seleccionar tardó {:?}", t.elapsed());
    let t = Instant::now();
    a.move_selection(P2::new(1.0, 0.0), false);
    a.delete_selection();
    assert!(t.elapsed() < Duration::from_millis(1500) * F, "mover y borrar tardó {:?}", t.elapsed());
}

#[test]
fn navegar_un_dibujo_de_300_mil_objetos() {
    let ctx = egui::Context::default();
    let mut a = dibujo_grande(300_000);
    a.zoom_extents();
    for _ in 0..3 {
        cuadro(&mut a, &ctx, vec![]);
    }
    // cuadros con el ratón en movimiento, sin cambiar la vista
    let t = Instant::now();
    for i in 0..10 {
        cuadro(&mut a, &ctx, vec![mover(egui::pos2(500.0 + i as f32 * 20.0, 400.0))]);
    }
    let quieto = t.elapsed() / 10;
    let t = Instant::now();
    for i in 0..5 {
        a.view.scale *= 1.3;
        cuadro(&mut a, &ctx, vec![mover(egui::pos2(500.0 + i as f32, 400.0))]);
    }
    let zoom = t.elapsed() / 5;
    eprintln!("300 mil objetos: ratón {quieto:?}, zoom {zoom:?} por cuadro");
    assert!(quieto < Duration::from_millis(35) * F && zoom < Duration::from_millis(120) * F, "mover el ratón {quieto:?} por cuadro; zoom {zoom:?} por cuadro");
}

// ───────────── robustez ─────────────

/// Todos los comandos con argumentos absurdos y clics al azar, dibujando cada pantalla.
#[test]
fn ningun_comando_tumba_el_programa() {
    // los que abren un cuadro de archivos del sistema no se pueden ejecutar sin pantalla
    const DIALOGO: [&str; 14] = ["GUARDAR", "ABRIR", "IMPORTARPUNTOS", "EXPORTARDXF", "EXPORTARLANDXML", "EXPORTARPUNTOS", "IMPORTARDXF", "IMPORTARLANDXML", "ABRIRDWG", "GUARDARDWG", "PLANTILLA", "GUARDARCOMO", "RECUPERAR", "INSERTARIMAGEN"];
    let args = ["", "0", "-5", "1e308", "abc", "0 0 0 0", "2 1000 0 0", "NaN", "3 C", "1e-12 9"];
    let pts = [P2::new(0.0, 0.0), P2::new(0.0, 0.0), P2::new(4_880_100.0, 2_070_100.0), P2::new(4_880_150.0, 2_070_160.0), P2::new(4_880_150.0, 2_070_160.0), P2::new(-1e12, 1e12)];
    let mut fallas = Vec::new();
    for base in [false, true] {
        for (cmd, _, _) in COMMAND_LIST {
            if DIALOGO.contains(cmd) {
                continue;
            }
            for (k, arg) in args.iter().enumerate() {
                if arg.is_empty() && ["ENLAZARX", "ENLAZARIMG", "NUBEPUNTOS"].contains(cmd) {
                    continue; // sin archivo abren el cuadro del sistema
                }
                let linea = format!("{cmd} {arg}");
                // si el proceso muere (memoria), queda escrito cuál fue
                let _ = std::fs::write(std::env::temp_dir().join("cota-ultimo-comando.txt"), format!("{linea} {base}"));
                let t = Instant::now();
                let r = std::panic::catch_unwind(|| {
                    let ctx = egui::Context::default();
                    let mut a = if base { ejemplo() } else { App::new() };
                    if base {
                        let id = a.doc.add_entity(Geometry::Polyline { pts: vec![P2::new(4_880_100.0, 2_070_100.0), P2::new(4_880_140.0, 2_070_100.0), P2::new(4_880_140.0, 2_070_130.0)], closed: k % 2 == 0, elevation: 2600.0 });
                        a.changed();
                        a.selection = vec![ObjRef::Entity(id), ObjRef::Point(1), ObjRef::Alignment(a.doc.alignments[0].id)];
                    }
                    run(&mut a, linea.trim());
                    for p in pts.iter().cycle().skip(k).take(4) {
                        if a.tool != Tool::Select {
                            a.tool_point(*p);
                        }
                    }
                    cuadro(&mut a, &ctx, vec![mover(egui::pos2(700.0, 500.0))]);
                    a.finish_tool(true);
                    cuadro(&mut a, &ctx, vec![]);
                    a.do_undo();
                    let j = a.doc.to_json();
                    cota_core::Project::from_json(&j).expect("el proyecto guardado no abre");
                });
                if r.is_err() {
                    fallas.push(linea);
                } else if t.elapsed() > Duration::from_secs(4) * F {
                    fallas.push(format!("{linea} (tardó {:?})", t.elapsed()));
                }
            }
        }
    }
    assert!(fallas.is_empty(), "{} comandos tumban el programa: {:?}", fallas.len(), fallas);
}

// ───────────── conector MCP ─────────────

/// Una página web puede mandar un POST a 127.0.0.1. Nada de eso debe llegar a ejecutarse.
#[test]
fn una_pagina_web_no_puede_mandar_ordenes_al_conector() {
    let ctx = egui::Context::default();
    let rx = crate::mcp::start_server(ctx).expect("sin puerto");
    let port: u16 = std::fs::read_to_string(crate::mcp::port_file()).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    let ataque = |b: &str| {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(400))).unwrap();
        s.write_all(b.as_bytes()).unwrap();
        let mut o = Vec::new();
        let _ = s.read_to_end(&mut o);
    };
    let orden = r#"{"id":1,"tool":"ejecutar_comando","args":{"comando":"BORRAR"}}"#;
    ataque(&format!("POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}\n", orden.len() + 1, orden));
    ataque(&format!("{orden}\n"));
    std::thread::sleep(Duration::from_millis(200));
    assert!(rx.try_recv().is_err(), "el conector ejecutó una orden sin credencial");
}

#[test]
fn mcp_filtra_entidades_por_tipo() {
    let mut a = ejemplo();
    a.doc.add_entity(Geometry::Circle { c: P2::new(0.0, 0.0), r: 1.0 });
    a.doc.add_entity(Geometry::Line { a: P3::new(0.0, 0.0, 0.0), b: P3::new(1.0, 0.0, 0.0) });
    for (tipo, si) in [("CIRCLE", true), ("LINE", true), ("círculo", true), ("ZZZ", false)] {
        let r = crate::mcp::call(&mut a, "listar_entidades", &serde_json::json!({"tipo": tipo})).unwrap();
        let t: String = r.iter().map(|c| if let crate::mcp::Content::Text(t) = c { t.clone() } else { String::new() }).collect();
        assert_eq!(t.contains("\"id\""), si, "tipo {tipo}: {t}");
    }
}

/// Ningún texto de la interfaz debe salir como cuadritos (□).
#[test]
fn todos_los_signos_tienen_letra() {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut out = ctx.run_ui(Default::default(), |_| {});
    out.textures_delta.clear();
    let mut falta = std::collections::BTreeSet::new();
    let src = [crate::commands::HELP, crate::commands::COVERAGE, "–≈Δ→≥≤—…↑−●○√²³Ø°±ñÑáéíóúü¿¡«»·½≠∆Ωπµ"].concat();
    ctx.fonts_mut(|f| {
        for c in src.chars().filter(|c| !c.is_control()) {
            for id in [egui::FontId::proportional(13.0), egui::FontId::monospace(12.0)] {
                if !f.has_glyph(&id, c) {
                    falta.insert(c);
                }
            }
        }
    });
    assert!(falta.is_empty(), "sin letra: {:?}", falta);
}

// ───────────── herramientas e interfaz nuevas ─────────────

#[test]
fn arrastrar_un_pinzamiento_con_el_raton() {
    let ctx = egui::Context::default();
    let mut a = App::new();
    run(&mut a, "REC");
    run(&mut a, "0,0");
    run(&mut a, "10,10");
    a.zoom_extents();
    a.selection = vec![ObjRef::Entity(a.doc.entities[0].id)];
    a.snap = false;
    for _ in 0..3 {
        cuadro(&mut a, &ctx, vec![]);
    }
    // el lienzo: se busca la esquina (10,10) moviendo el ratón hasta que coincida la coordenada
    let mut p = egui::pos2(740.0, 470.0);
    for _ in 0..6 {
        cuadro(&mut a, &ctx, vec![mover(p)]);
        let m = a.mouse_world.unwrap_or_else(|| panic!("el ratón no está en el lienzo: {p:?} centro {:?} escala {}", a.view.center, a.view.scale));
        p += egui::vec2(((10.0 - m.x) * a.view.scale) as f32, (-(10.0 - m.y) * a.view.scale) as f32);
    }
    let q = p + egui::vec2(-60.0, 40.0);
    cuadro(&mut a, &ctx, vec![mover(p)]);
    cuadro(&mut a, &ctx, vec![boton(p, true)]);
    cuadro(&mut a, &ctx, vec![mover(p + egui::vec2(-20.0, 10.0))]);
    cuadro(&mut a, &ctx, vec![mover(q)]);
    cuadro(&mut a, &ctx, vec![boton(q, false)]);
    let Geometry::Polyline { pts, .. } = &a.doc.entities[0].geom else { panic!() };
    let e = P2::new(10.0 - 60.0 / a.view.scale, 10.0 - 40.0 / a.view.scale);
    assert!(pts.iter().any(|v| v.dist(e) < 1.5 / a.view.scale), "ningún vértice quedó en {:?}: {:?}", e, pts);
    assert_eq!(pts.iter().filter(|v| v.dist(P2::new(10.0, 10.0)) < 1e-6).count(), 0);
    a.do_undo();
    assert!(matches!(&a.doc.entities[0].geom, Geometry::Polyline { pts, .. } if pts.iter().any(|v| v.dist(P2::new(10.0, 10.0)) < 1e-9)));
}

#[test]
fn una_sesion_que_se_cae_se_recupera() {
    use crate::files::Autosave;
    let d = temporal("recupera");
    let viva = Autosave::start_in(d.clone());
    let mut caida = Autosave::start_in(d.clone());
    let doc = cota_core::sample::sample_project();
    caida.save(&doc, Some(std::path::Path::new("/obra/puente.cota")), 1);
    for _ in 0..200 {
        if std::fs::read_dir(&d).unwrap().flatten().any(|e| e.path().extension().map(|x| x == "json").unwrap_or(false)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let nueva = Autosave::start_in(d.clone());
    assert!(nueva.orphans().is_empty(), "ofreció recuperar el dibujo de una sesión que sigue abierta");
    drop(caida); // el proceso muere sin cerrar: se suelta el candado, quedan los archivos
    let o = nueva.orphans();
    assert_eq!(o.len(), 1);
    let mut a = App::new();
    a.recover(&o[0]);
    assert_eq!(a.doc.to_json(), doc.to_json());
    assert!(a.dirty, "lo recuperado todavía no está guardado");
    assert_eq!(a.path.as_deref(), Some(std::path::Path::new("/obra/puente.cota")));
    assert!(nueva.orphans().is_empty());
    drop(viva);
}

#[test]
fn preguntar_y_luego_hacer_lo_pedido() {
    let mut a = App::new();
    run(&mut a, "REC");
    run(&mut a, "0,0");
    run(&mut a, "10,10");
    run(&mut a, "EJEMPLO");
    assert_eq!(a.ask, Some(crate::files::Pending::Sample));
    assert_eq!(a.doc.entities.len(), 1);
    a.dirty = false;
    a.perform(crate::files::Pending::Sample);
    assert!(a.doc.points.len() > 100 && a.ask.is_none() && !a.dirty);
}

#[test]
fn guardar_no_pisa_un_nombre_con_puntos() {
    assert_eq!(crate::files::safe_name("Vía 1/2: tramo \"A\"?"), "Vía 1-2- tramo -A--");
    assert_eq!(crate::files::safe_name(" .. "), "Proyecto");
}

/// La credencial correcta sí entra, y las respuestas llegan completas y en orden.
#[test]
fn el_conector_legitimo_funciona() {
    let rx = crate::mcp::start_server(egui::Context::default()).expect("sin puerto");
    let s = std::fs::read_to_string(crate::mcp::port_file()).unwrap();
    let (port, clave) = s.split_once(' ').unwrap();
    assert!(clave.len() >= 32, "credencial corta");
    let h = std::thread::spawn(move || {
        let mut a = ejemplo();
        while let Ok(r) = rx.recv_timeout(Duration::from_secs(3)) {
            let res = crate::mcp::call(&mut a, &r.tool, &r.args);
            let _ = r.reply.send(res);
        }
    });
    let mut c = std::net::TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap())).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    writeln!(c, "{}", serde_json::json!({"clave": clave})).unwrap();
    let mut r = std::io::BufReader::new(c.try_clone().unwrap());
    let mut l = String::new();
    std::io::BufRead::read_line(&mut r, &mut l).unwrap();
    assert!(l.contains("Cota 3D"));
    for i in 0..5 {
        writeln!(c, "{}", serde_json::json!({"id": i, "tool": "estado_proyecto", "args": {}})).unwrap();
        l.clear();
        std::io::BufRead::read_line(&mut r, &mut l).unwrap();
        let v: serde_json::Value = serde_json::from_str(&l).unwrap();
        assert_eq!(v["id"], i);
        assert_eq!(v["ok"], true);
    }
    drop((c, r));
    h.join().unwrap();
}

fn punto(a: &mut App, v: &[(f64, f64)]) {
    v.iter().for_each(|p| a.tool_point(P2::new(p.0, p.1)));
}

#[test]
fn chaflan_estirar_alinear_y_sombreado_dan_medidas_exactas() {
    let mut a = App::new();
    a.view.scale = 50.0;
    run(&mut a, "L");
    punto(&mut a, &[(0.0, 10.0), (0.0, 0.0), (20.0, 0.0)]);
    a.finish_tool(true);
    run(&mut a, "CHAFLAN 2 3");
    punto(&mut a, &[(0.0, 6.0), (12.0, 0.0)]);
    let corte = a.doc.entities.last().unwrap().length();
    assert!((corte - 13f64.sqrt()).abs() < 1e-9, "{corte}");
    let total: f64 = a.doc.entities.iter().map(|e| e.length()).sum();
    assert!((total - (8.0 + 17.0 + 13f64.sqrt())).abs() < 1e-9);

    let mut a = App::new();
    run(&mut a, "REC");
    punto(&mut a, &[(0.0, 0.0), (10.0, 5.0)]);
    run(&mut a, "ESTIRAR");
    punto(&mut a, &[(8.0, -1.0), (12.0, 6.0), (0.0, 0.0), (4.0, 0.0)]);
    let Geometry::Polyline { pts, .. } = &a.doc.entities[0].geom else { panic!() };
    assert!((cota_core::geom::polygon_area(pts).abs() - 70.0).abs() < 1e-9, "{:?}", pts);

    a.selection = vec![ObjRef::Entity(a.doc.entities[0].id)];
    run(&mut a, "ALINEAR");
    punto(&mut a, &[(0.0, 0.0), (100.0, 100.0), (14.0, 0.0), (100.0, 150.0)]);
    let Geometry::Polyline { pts, .. } = &a.doc.entities[0].geom else { panic!() };
    assert!(pts.iter().any(|p| p.dist(P2::new(100.0, 114.0)) < 1e-9) && pts.iter().any(|p| p.dist(P2::new(95.0, 100.0)) < 1e-9), "{:?}", pts);

    // sombreado con isla dentro de isla: 100 − 36 + 4 (regla par-impar), por clic y no por selección
    let mut a = App::new();
    for (x, y) in [(0.0, 10.0), (2.0, 8.0), (4.0, 6.0)] {
        run(&mut a, "REC");
        punto(&mut a, &[(x, x), (y, y)]);
    }
    a.selection.clear();
    run(&mut a, "SOMBREADO SOLIDO");
    punto(&mut a, &[(1.0, 5.0)]);
    let Geometry::Hatch { loops, .. } = &a.doc.entities.last().unwrap().geom else { panic!() };
    let s: f64 = cota_core::cad::fill_triangles(loops).iter().map(|t| cota_core::geom::polygon_area(t).abs()).sum();
    assert!((s - 68.0).abs() < 1e-6, "{s}");
}

#[test]
fn dividir_lote_desde_los_comandos() {
    let mut a = App::new();
    run(&mut a, "PL");
    punto(&mut a, &[(0.0, 0.0), (40.0, 0.0), (55.0, 30.0), (0.0, 25.0)]);
    run(&mut a, "C");
    let id = a.doc.entities[0].id;
    a.selection = vec![ObjRef::Entity(id)];
    run(&mut a, "DIVIDIRLOTE 400");
    punto(&mut a, &[(0.0, 10.0), (0.0, 0.0), (0.0, 25.0)]);
    let areas: Vec<f64> = a.doc.entities.iter().filter_map(|e| if let Geometry::Polyline { pts, .. } = &e.geom { Some(cota_core::geom::polygon_area(pts).abs()) } else { None }).collect();
    assert_eq!(areas.len(), 2);
    assert!((areas[0] - 400.0).abs() < 1e-3, "{:?}", areas);
    let Geometry::Polyline { pts, .. } = &a.doc.entities[0].geom else { panic!() };
    assert!(pts.iter().all(|p| p.x < 20.0), "el lote de 400 m² debía quedar del lado izquierdo: {:?}", pts);
}
