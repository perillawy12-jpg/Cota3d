//! Pruebas de la tercera ronda: la vista 3D con mapas de ciudad, bloques, referencias, etiquetas y una
//! prueba larga de órdenes al azar con deshacer y rehacer.
use crate::adversas::{boton, cuadro, ejemplo, mover, tecla, temporal};
use crate::app::{App, Tool};
use crate::commands::run;
use crate::scene3d::{self, Model, Options};
use cota_core::cad::{Entity, Geometry, ObjRef};
use cota_core::geom::{BBox, P2, P3};
use cota_core::Project;
use std::time::Instant;

const F: u32 = if cfg!(debug_assertions) { 8 } else { 1 };

fn ciudad(v: &str) -> Project {
    let b = std::fs::read(format!("{}/../cota-core/tests/datos/ciudad_{v}.dxf", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut p = Project::new("ciudad");
    p.import_dxf(&b).unwrap();
    p
}
fn modelo(p: &Project, o: &Options) -> Model {
    scene3d::build(p, o, crate::app::robust_extents(&p.render()).unwrap_or_else(|| p.extents()))
}
/// Solo una capa, para saber qué aporta cada una.
fn capa(p: &Project, l: &str, o: &Options) -> Model {
    let mut q = p.clone();
    q.entities.retain(|e| e.layer == l);
    q.xrefs.clear();
    modelo(&q, o)
}
fn zs(m: &Model) -> (f64, f64) {
    m.tris.iter().map(|v| v.p[2]).chain(m.lines.iter().map(|v| v.p[2])).chain(m.points.iter().map(|v| v.p[2])).fold((f64::MAX, f64::MIN), |a, z| (a.0.min(z as f64), a.1.max(z as f64)))
}
fn area_techo(m: &Model, z: f64) -> f64 {
    m.tris.chunks_exact(3).filter(|t| t.iter().all(|v| (v.p[2] as f64 - z).abs() < 0.02)).map(|t| {
        let (a, b, c) = (t[0].p, t[1].p, t[2].p);
        (((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) as f64 / 2.0).abs()
    }).sum()
}

#[test]
fn cada_objeto_del_mapa_aparece_en_3d_con_su_altura() {
    for ver in ["R2010", "R2018"] {
        let p = ciudad(ver);
        let o = Options::default();
        // (capa, triángulos mínimos, líneas mínimas, cota más baja, cota más alta)
        for (l, t, n, lo, hi) in [
            ("CURVAS", 0, 100, 2550.0, 2560.0),
            ("VIAS", 0, 2, 2551.0, 2559.0),
            ("EDIF_THICK", 40, 20, 2550.0, 2565.0),
            ("EDIF_FACE", 12, 12, 2550.0, 2570.0),
            ("EDIF_POLYFACE", 12, 12, 2550.0, 2575.0),
            ("EDIF_MESH", 12, 12, 2550.0, 2580.0),
            ("EDIF_SOLID", 30, 30, 2550.0, 2585.0),
            ("TERRENO_MALLA", 24, 10, 2550.0, 2557.0),
            ("ARBOLES", 0, 200, 2551.0, 2560.0),
        ] {
            let m = capa(&p, l, &o);
            assert!(m.tris.len() / 3 >= t && m.lines.len() / 2 >= n, "{ver} {l}: {} triángulos y {} líneas", m.tris.len() / 3, m.lines.len() / 2);
            let z = zs(&m);
            assert!((z.0 - lo).abs() < 0.6 && (z.1 - hi).abs() < 0.6, "{ver} {l}: va de {:.2} a {:.2} y debía ir de {lo} a {hi}", z.0, z.1);
        }
        assert_eq!(capa(&p, "IMAGEN", &o).images.len(), 1);
        assert_eq!(capa(&p, "NOMBRES", &o).labels[0].s, "CALLE 10");
        // techos completos: el círculo, el rectángulo y los sólidos en L
        let m = capa(&p, "EDIF_THICK", &o);
        assert!((area_techo(&m, 2562.0) - 150.0).abs() < 0.1, "techo {}", area_techo(&m, 2562.0));
        assert!((area_techo(&capa(&p, "EDIF_SOLID", &o), 2585.0) - (80.0 + 73.0)).abs() < 0.1);
    }
}

#[test]
fn la_cartografia_plana_se_apoya_en_el_terreno() {
    let p = ciudad("R2018");
    let m = modelo(&p, &Options::default());
    // los predios están dibujados en cota 0: antes quedaban 2500 m por debajo y no se veía nada
    assert!(m.lo[2] > 2540.0 && m.hi[2] < 2600.0, "el modelo va de {} a {}", m.lo[2], m.hi[2]);
    assert_eq!(m.draped, 5);
    let sin = modelo(&p, &Options { drape: false, ..Default::default() });
    assert!(sin.draped == 0);
    // con una superficie del proyecto manda la superficie, y las líneas la siguen de cerca
    let mut q = p.clone();
    let s = q.create_surface("T", vec![]);
    let ids: Vec<u64> = q.entities.iter().filter(|e| e.layer == "CURVAS").map(|e| e.id).collect();
    q.entities_to_surface_data(s, &ids);
    let m = capa(&q, "PREDIOS", &Options { surfaces: false, ..Default::default() });
    let t = &q.surface(s).unwrap().tin;
    for v in &m.lines {
        let xy = P2::new(m.origin.x + v.p[0] as f64, m.origin.y + v.p[1] as f64);
        if let Some(z) = t.elevation_at(xy) {
            assert!((z - v.p[2] as f64).abs() < 0.02, "a {:.3} m del terreno", (z - v.p[2] as f64).abs());
        }
    }
}

#[test]
fn levantar_una_capa_y_un_objeto_perdido_lejos() {
    let mut p = Project::new("x");
    for i in 0..40 {
        let (x, y) = (4_880_000.0 + (i % 8) as f64 * 20.0, 2_070_000.0 + (i / 8) as f64 * 20.0);
        p.ensure_layer("CASAS", 3);
        let id = p.add_entity(Geometry::Polyline { pts: vec![P2::new(x, y), P2::new(x + 10.0, y), P2::new(x + 10.0, y + 8.0), P2::new(x, y + 8.0)], closed: true, elevation: 0.0 });
        p.entities.iter_mut().find(|e| e.id == id).unwrap().layer = "CASAS".into();
    }
    p.add_entity(Geometry::Point { p: P3::new(0.0, 0.0, 0.0) });
    let mut o = Options::default();
    let m = modelo(&p, &o);
    assert!(m.hi[0] - m.lo[0] < 500.0, "un punto en el origen alejó la vista: ancho {}", m.hi[0] - m.lo[0]);
    assert!(m.tris.is_empty());
    o.lift.insert("CASAS".into(), 6.0);
    let m = modelo(&p, &o);
    assert!((area_techo(&m, 6.0) - 40.0 * 80.0).abs() < 0.5);
    // posiciones exactas: con coordenadas de 7 cifras en 32 bits los muros temblaban
    let e = m.tris.iter().map(|v| ((v.p[0] as f64 + m.origin.x) * 10.0).round() / 10.0 - (v.p[0] as f64 + m.origin.x)).fold(0.0f64, |a, b| a.max(b.abs()));
    assert!(e < 1e-3, "error de posición {e}");
    assert_eq!(scene3d::liftable(&p)[0], ("CASAS".to_string(), 40));
}

#[test]
fn capa_apagada_y_referencia_en_3d() {
    let d = temporal("xref3d");
    let mut b = Project::new("barrio");
    b.ensure_layer("MUROS", 1);
    b.current_layer = "MUROS".into();
    let id = b.add_entity(Geometry::Circle { c: P2::new(10.0, 10.0), r: 3.0 });
    b.entities.iter_mut().find(|e| e.id == id).unwrap().thick = 9.0;
    std::fs::write(d.join("barrio.dxf"), b.export_dxf(false)).unwrap();
    let mut a = App::new();
    run(&mut a, &format!("ENLAZARX {}", d.join("barrio.dxf").display()));
    a.wait_links(10);
    assert_eq!(a.doc.xrefs[0].data.as_ref().map(|d| d.entities.len()), Some(1), "{:?}", a.log.last().map(|l| l.1.clone()));
    let m = modelo(&a.doc, &Options::default());
    assert!((zs(&m).1 - 9.0).abs() < 1e-6 && !m.tris.is_empty(), "la referencia no se ve en 3D");
    a.doc.layers.iter_mut().find(|l| l.name == "barrio|MUROS").unwrap().on = false;
    assert!(modelo(&a.doc, &Options::default()).is_empty());
    // guardar y volver a abrir en otra carpeta: la encuentra junto al proyecto
    let e = temporal("xref3d-otra");
    std::fs::copy(d.join("barrio.dxf"), e.join("barrio.dxf")).unwrap();
    std::fs::remove_file(d.join("barrio.dxf")).unwrap();
    a.save_to(e.join("obra.cota"));
    let mut b = App::new();
    b.open_now(e.join("obra.cota"));
    b.wait_links(10);
    assert!(b.doc.xrefs[0].data.is_some(), "no buscó la referencia en la carpeta del proyecto");
    assert!(!b.dirty, "cargar una referencia no es un cambio del proyecto");
}

#[test]
fn la_vista_3d_se_dibuja_en_la_ventana_sin_caerse() {
    for doc in [Project::new("vacío"), ciudad("R2018"), cota_core::sample::sample_project()] {
        let ctx = egui::Context::default();
        let mut a = App::new();
        a.replace_doc(doc, None);
        a.show_3d();
        for k in 0..6 {
            let p = egui::pos2(500.0 + 30.0 * k as f32, 420.0);
            cuadro(&mut a, &ctx, vec![mover(p), boton(p, k % 2 == 0), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, 1.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }]);
        }
        // escribir sin hacer clic en la línea de comandos también sirve aquí
        cuadro(&mut a, &ctx, vec![egui::Event::Text("ze".into())]);
        assert_eq!(a.cmd, "ze", "en la vista 3D no se puede escribir una orden");
        cuadro(&mut a, &ctx, vec![tecla(egui::Key::Escape, false)]);
    }
}

#[test]
fn mapa_grande_en_3d_en_un_tiempo_razonable() {
    let mut p = Project::new("x");
    let mut v = Vec::new();
    for i in 0..60_000u64 {
        let (x, y) = (4_880_000.0 + (i % 300) as f64 * 12.0, 2_070_000.0 + (i / 300) as f64 * 12.0);
        v.push(Entity::new(i + 1, "0", None, Geometry::Polyline { pts: vec![P2::new(x, y), P2::new(x + 8.0, y), P2::new(x + 8.0, y + 8.0), P2::new(x, y + 8.0)], closed: true, elevation: 0.0 }));
    }
    for k in 0..200 {
        let y = 2_070_000.0 + k as f64 * 12.0;
        v.push(Entity::new(90_000 + k, "0", None, Geometry::Polyline { pts: (0..300).map(|i| P2::new(4_880_000.0 + i as f64 * 12.0, y + (i as f64 / 9.0).sin() * 5.0)).collect(), closed: false, elevation: 2500.0 + k as f64 }));
    }
    p.entities = v.into();
    let t = Instant::now();
    let mut o = Options::default();
    let m = modelo(&p, &o);
    assert!(m.draped >= 60_000 && !m.cut);
    o.lift.insert("0".into(), 5.0);
    let m = modelo(&p, &o);
    assert!(m.tris.len() / 3 >= 60_000 * 10);
    assert!(t.elapsed() < std::time::Duration::from_secs(5) * F, "tardó {:?}", t.elapsed());
}

fn designar(a: &mut App, f: impl Fn(&Entity) -> bool) {
    a.selection = a.doc.entities.iter().filter(|e| f(e)).map(|e| ObjRef::Entity(e.id)).collect();
}

#[test]
fn bloque_de_principio_a_fin_con_ordenes() {
    let mut a = App::new();
    for c in ["REC", "0,0", "2,1", "CIRCULO", "1,0.5", "0.2"] {
        run(&mut a, c);
    }
    designar(&mut a, |_| true);
    run(&mut a, "BLOQUE mesa");
    assert_eq!((a.doc.entities.len(), a.doc.blocks.len()), (1, 1), "{:?}", a.log.last());
    run(&mut a, "INSERTAR mesa");
    for q in ["10,10", "20,10"] {
        run(&mut a, q);
    }
    a.finish_tool(true);
    assert_eq!(a.doc.entities.len(), 3);
    // atributo nuevo: las tres inserciones lo reciben
    a.refs.att = cota_core::cad::AttDef { tag: "número".into(), default: "1".into(), ..Default::default() };
    a.refs.pick = "mesa".into();
    assert!(a.doc.entities.iter().all(|e| matches!(&e.geom, Geometry::Insert(i) if i.attribs.is_empty())));
    // editar la que está en 20,10 agregando una línea cambia todas, sin moverlas
    designar(&mut a, |e| e.bbox().contains(P2::new(21.0, 10.5)));
    let antes: Vec<BBox> = a.doc.entities.iter().map(|e| e.bbox()).collect();
    run(&mut a, "EDITARBLOQUE");
    assert!(a.block_edit.is_some());
    for c in ["LINEA", "20,10", "22,11"] {
        run(&mut a, c);
    }
    a.finish_tool(false);
    run(&mut a, "GUARDARBLOQUE");
    assert_eq!(a.doc.entities.len(), 3);
    assert_eq!(a.doc.block("mesa").unwrap().entities.len(), 3, "la línea nueva no entró al bloque");
    let mut hoy: Vec<BBox> = a.doc.entities.iter().map(|e| e.bbox()).collect();
    hoy.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
    for (x, y) in antes.iter().zip(&hoy) {
        assert!(x.min.dist(y.min) < 1e-9 && x.max.dist(y.max) < 1e-9, "se movió: {x:?} {y:?}");
    }
    // descomponer devuelve los objetos y deshacer vuelve atrás
    designar(&mut a, |e| e.bbox().contains(P2::new(1.0, 0.5)));
    run(&mut a, "DESCOMPONER");
    assert_eq!(a.doc.entities.len(), 5);
    a.do_undo();
    assert_eq!(a.doc.entities.len(), 3);
    run(&mut a, "EDITARBLOQUE");
    let j = Project::from_json(&a.doc.to_json()).unwrap();
    assert_eq!(j.entities.iter().map(|e| e.bbox()).collect::<Vec<_>>(), a.doc.entities.iter().map(|e| e.bbox()).collect::<Vec<_>>());
}

#[test]
fn etiquetas_que_siguen_a_lo_que_anotan() {
    let mut a = ejemplo();
    let s = a.doc.surfaces.iter().find(|s| !s.name.starts_with("Rasante")).unwrap().tin.bbox().center();
    run(&mut a, "ETIQUETA COTA");
    a.tool_point(s);
    a.tool_point(s.add(P2::new(10.0, 10.0)));
    a.finish_tool(true);
    let textos = |a: &App| a.doc.render_tags().iter().filter_map(|p| if let cota_core::cad::PrimKind::Text { s, .. } = &p.kind { Some(s.clone()) } else { None }).collect::<Vec<_>>();
    let z = a.doc.surfaces.iter().rev().find_map(|x| x.tin.elevation_at(s)).unwrap();
    assert_eq!(textos(&a), vec![format!("{z:.2}")]);
    // cambiar la plantilla cambia lo ya puesto
    *a.doc.styles.slot(5) = "Z={cota:1} m|{superficie}".into();
    assert_eq!(textos(&a)[0], format!("Z={z:.1} m"));
    // un lindero: al estirar el lote la distancia cambia sola
    let id = a.doc.add_entity(Geometry::Polyline { pts: vec![s, s.add(P2::new(30.0, 0.0)), s.add(P2::new(30.0, 40.0))], closed: true, elevation: 0.0 });
    a.changed();
    a.refresh_cache();
    a.view.scale = 4.0;
    run(&mut a, "ETIQUETA LINDERO");
    a.tool_point(s.add(P2::new(15.0, 0.2)));
    run(&mut a, "ETIQUETA AREA");
    a.tool_point(s.add(P2::new(25.0, 10.0)));
    a.finish_tool(true);
    let t = textos(&a);
    assert!(t.iter().any(|x| x == "30.00 m") && t.iter().any(|x| x == "A = 600.00 m²"), "{t:?}");
    if let Geometry::Polyline { pts, .. } = &mut a.doc.entities.iter_mut().find(|e| e.id == id).unwrap().geom {
        pts[1].x += 5.0;
        pts[2].x += 5.0;
    }
    let t = textos(&a);
    assert!(t.iter().any(|x| x == "35.00 m") && t.iter().any(|x| x == "A = 700.00 m²"), "{t:?}");
    // si se borra el lote la etiqueta avisa, no se cae
    a.doc.entities.retain(|e| e.id != id);
    assert_eq!(textos(&a).iter().filter(|t| *t == "????").count(), 2);
    let q = Project::from_json(&a.doc.to_json()).unwrap();
    assert_eq!((q.tags, q.styles), (a.doc.tags.clone(), a.doc.styles.clone()));
}

#[test]
fn plantillas_con_errores_se_notan() {
    use cota_core::labels::{fill, unknown, Val};
    let g = |f: &str| match f {
        "cota" => Some(Val::Num(-0.0004, 2)),
        "nada" => Some(Val::Text(String::new())),
        _ => None,
    };
    assert_eq!(fill("{cota}|{nada}|x {COTA:3} y {otra}|{sin cerrar", &g), vec!["0.00", "x 0.000 y {otra}", "{sin cerrar"]);
    assert_eq!(unknown(5, "{cota:1} {kota} {"), vec!["kota", "{"]);
}

#[test]
fn las_etiquetas_originales_no_cambiaron() {
    // las plantillas por defecto deben dar exactamente el texto que se escribía antes
    let p = cota_core::sample::sample_project();
    let t: Vec<String> = p.render().iter().filter_map(|x| if let cota_core::cad::PrimKind::Text { s, .. } = &x.kind { Some(s.clone()) } else { None }).collect();
    let n = &p.pipe_networks[0];
    let r = n.analyze();
    let (a, b) = (&n.pipes[0], r.iter().find(|r| r.pipe_id == n.pipes[0].id).unwrap());
    let s = &n.structures[0];
    let k = &p.pressure_networks[0];
    for w in [
        format!("{} Ø{:.0} L={:.1} S={:.2}%", a.name, a.diameter * 1000.0, b.length, b.slope * 100.0),
        format!("T {:.2} / F {:.2}", s.rim, n.structure_invert(s.id).unwrap()),
        format!("{} ({})", k.nodes[0].name, k.nodes[0].kind.label()),
        format!("{} Ø{:.0} {}", k.pipes[0].name, k.pipes[0].diameter * 1000.0, k.pipes[0].material),
    ] {
        assert!(t.contains(&w), "falta «{w}»");
    }
}

#[test]
fn intersecciones_con_ordenes_y_su_reaccion_al_mover_el_eje() {
    let mut a = App::new();
    let x = a.doc.create_alignment("Principal", &[P2::new(0.0, 0.0), P2::new(200.0, 0.0)], 30.0);
    let y = a.doc.create_alignment("Lateral", &[P2::new(100.0, -80.0), P2::new(100.0, 80.0)], 30.0);
    a.changed();
    a.add_junction(cota_core::junction::Kind::Cross { a: x, b: y, half_a: 3.5, half_b: 3.0, radius: 8.0 }, 0.02);
    assert_eq!(a.doc.junctions.len(), 1, "{:?}", a.log.last());
    // un radio que no cabe se explica y no deja nada a medias
    let n = (a.doc.entities.len(), a.doc.surfaces.len(), a.undo.len());
    a.add_junction(cota_core::junction::Kind::Cross { a: x, b: y, half_a: 3.5, half_b: 3.0, radius: 150.0 }, 0.02);
    assert_eq!((a.doc.entities.len(), a.doc.surfaces.len(), a.undo.len()), n);
    assert!(a.log.last().unwrap().1.contains("no cabe"), "{:?}", a.log.last());
    a.do_undo();
    assert!(a.doc.junctions.is_empty() && a.doc.surfaces.is_empty());
}

/// Miles de órdenes al azar. Después de cada una el proyecto debe poder guardarse y abrirse igual; al final,
/// deshacer todo vuelve exactamente al inicio y rehacer todo, al final.
#[test]
fn ordenes_al_azar_con_deshacer_y_rehacer() {
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut r = move |n: usize| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as usize % n.max(1)
    };
    for ronda in 0..6 {
        let mut a = if ronda % 2 == 0 { App::new() } else { ejemplo() };
        if ronda % 3 == 2 {
            a.doc.import_dxf(&std::fs::read(format!("{}/../cota-core/tests/datos/ciudad_R2018.dxf", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        }
        a.undo.clear();
        let o = if ronda % 2 == 0 { P2::default() } else { a.doc.extents().center() };
        let inicio = a.doc.clone();
        let cmds = ["REC", "LINEA", "PLINEA", "CIRCULO", "ARCO", "TEXTO 2 hola", "MOVER", "COPIAR", "ROTAR 30", "ESCALA 1.5", "SIMETRIA", "BORRAR", "DESFASE 2", "DESCOMPONER", "MATRIZ 2 3 5 5", "UNIR", "SOMBREADO", "ELIPSE", "SPLINE", "NUBE", "ESTIRAR", "BLOQUE b", "INSERTAR b", "EDITARBLOQUE", "GUARDARBLOQUE", "CANCELARBLOQUE", "ALTURAOBJETO 5", "ELEVAR 100", "ETIQUETA COTA", "ETIQUETA LINDERO", "ETIQUETA AREA", "ETIQUETA ABSCISA", "ALINPOL", "PURGAR", "RECORTAR", "EMPALME 1", "TERRENOPLANO", "RECALCULAR", "COGO"];
        let mut hist: Vec<String> = Vec::new();
        for i in 0..160 {
            let mut c = cmds[r(cmds.len())].to_string();
            if c == "BLOQUE b" {
                c = format!("BLOQUE b{}", r(4));
            } else if c == "INSERTAR b" {
                c = format!("INSERTAR b{}", r(4));
            }
            if r(3) == 0 {
                let n = a.doc.entities.len();
                a.selection = (0..r(6)).filter_map(|_| a.doc.entities.get(r(n)).map(|e| ObjRef::Entity(e.id))).collect();
            }
            hist.push(c.clone());
            run(&mut a, &c);
            for _ in 0..r(5) {
                if a.tool != Tool::Select {
                    a.tool_point(o.add(P2::new(r(4000) as f64 / 50.0 - 40.0, r(4000) as f64 / 50.0 - 40.0)));
                }
            }
            a.finish_tool(r(2) == 0);
            if a.block_edit.is_some() && r(3) == 0 {
                a.end_block_edit(r(2) == 0);
            }
            if a.doc.entities.len() > 4000 {
                a.do_undo();
            }
            if i % 8 == 0 {
                let q = Project::from_json(&a.doc.to_json()).unwrap_or_else(|e| panic!("ronda {ronda}: no abre tras {:?}: {e}", &hist[hist.len().saturating_sub(5)..]));
                assert!(q.entities == a.doc.entities && q.tags == a.doc.tags, "ronda {ronda}: guardar cambió el dibujo tras {:?}", &hist[hist.len().saturating_sub(5)..]);
                assert_eq!(q.render().len(), a.doc.render().len());
                let ids: std::collections::HashSet<u64> = a.doc.entities.iter().map(|e| e.id).collect();
                assert_eq!(ids.len(), a.doc.entities.len(), "ronda {ronda}: hay objetos con el mismo número tras {:?}", &hist[hist.len().saturating_sub(5)..]);
                assert!(a.doc.entities.iter().all(|e| e.geom.is_finite()));
                modelo(&a.doc, &Options::default());
            }
        }
        if a.block_edit.is_some() {
            a.end_block_edit(true);
        }
        let (fin, n) = (a.doc.clone(), a.undo.len());
        for _ in 0..n {
            a.do_undo();
        }
        if n < 200 {
            assert!(a.doc == inicio, "ronda {ronda}: deshacer todo no volvió al inicio (de {} a {} objetos)", inicio.entities.len(), a.doc.entities.len());
        }
        for _ in 0..n {
            a.do_redo();
        }
        assert!(a.doc == fin, "ronda {ronda}: rehacer todo no llegó al mismo final");
    }
}

// ───────────── mapa satelital ─────────────

/// Servidor de mosaicos de prueba: el color de cada píxel dice su posición exacta en el mosaico mundial.
/// Por encima del nivel `max` responde 404, como los servidores reales donde no hay foto tan detallada.
fn servidor(max: u32) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let n = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let c = n.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let c = c.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let mut b = [0u8; 4096];
                loop {
                    let k = s.read(&mut b).unwrap_or(0);
                    if k == 0 {
                        return;
                    }
                    let t = String::from_utf8_lossy(&b[..k]).to_string();
                    let v: Vec<u32> = t.split_whitespace().nth(1).unwrap_or("").trim_matches('/').split('/').filter_map(|x| x.parse().ok()).collect();
                    c.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if v.len() < 4 || v[1] > max {
                        s.write_all(b"HTTP/1.1 404 No\r\nContent-Length: 0\r\n\r\n").unwrap();
                        continue;
                    }
                    let img = image::RgbImage::from_fn(256, 256, |i, j| {
                        let (x, y) = (v[2] * 256 + i, v[3] * 256 + j);
                        image::Rgb([(x & 255) as u8, (y & 255) as u8, v[1] as u8 * 10])
                    });
                    let mut p = std::io::Cursor::new(Vec::new());
                    img.write_to(&mut p, image::ImageFormat::Png).unwrap();
                    let p = p.into_inner();
                    s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n", p.len()).as_bytes()).unwrap();
                    s.write_all(&p).unwrap();
                }
            });
        }
    });
    // el primer número evita que una prueba lea del disco lo que guardó otra
    (format!("http://127.0.0.1:{port}/{port}/{{z}}/{{x}}/{{y}}"), n)
}

#[test]
fn la_foto_cae_exactamente_en_su_sitio() {
    use cota_core::crs::*;
    let (url, _) = servidor(30);
    let ag = crate::basemap::agent();
    let b = Basemap { kind: MapKind::Custom, opacity: 1.0, url };
    for (epsg, at) in [(9377, P2::new(5_066_000.0, 2_148_000.0)), (3117, P2::new(855_000.0, 1_082_000.0)), (3116, P2::new(1_001_000.0, 1_002_000.0)), (32618, P2::new(604_000.0, 512_000.0))] {
        let c = Crs::Tm(Tm::epsg(epsg).unwrap());
        let win = BBox { min: at, max: at.add(P2::new(320.0, 200.0)) };
        let i = crate::basemap::stitch(&ag, &c, &b, &win, 640, 1.0).unwrap();
        assert_eq!((i.width(), i.height()), (640, 400));
        for (x, y) in [(3u32, 3u32), (320, 200), (636, 5), (4, 396), (636, 396), (111, 333)] {
            let p = P2::new(win.min.x + (x as f64 + 0.5) * 0.5, win.max.y - (y as f64 + 0.5) * 0.5);
            let (lon, lat) = c.to_lonlat(p);
            let (u, v) = to_world(lon, lat);
            let q = i.get_pixel(x, y).0;
            let n = (1u64 << (q[2] / 10) as u32) as f64 * 256.0;
            let (ex, ey) = ((u * n) as u64 & 255, (v * n) as u64 & 255);
            assert_eq!((q[0] as u64, q[1] as u64), (ex, ey), "EPSG {epsg}: el píxel {x},{y} viene de otro lugar");
            assert!(ground_res(lat, (q[2] / 10) as u32) <= 0.51, "muy borrosa: nivel {}", q[2] / 10);
        }
    }
}

#[test]
fn donde_no_hay_foto_detallada_se_amplia_la_que_hay() {
    use cota_core::crs::*;
    let (url, n) = servidor(16);
    let c = Crs::Tm(Tm::epsg(9377).unwrap());
    let at = P2::new(5_066_000.0, 2_148_000.0);
    let win = BBox { min: at, max: at.add(P2::new(100.0, 60.0)) };
    let b = Basemap { kind: MapKind::Custom, opacity: 1.0, url: url.clone() };
    let i = crate::basemap::stitch(&crate::basemap::agent(), &c, &b, &win, 400, 1.0).unwrap();
    assert!(i.pixels().all(|p| p.0[2] == 160 && p.0[3] == 255), "quedaron huecos");
    // la segunda vez sale del disco, sin volver a pedir nada
    let k = n.load(std::sync::atomic::Ordering::SeqCst);
    crate::basemap::stitch(&crate::basemap::agent(), &c, &b, &win, 400, 1.0).unwrap();
    assert_eq!(n.load(std::sync::atomic::Ordering::SeqCst), k, "volvió a descargar lo que ya tenía");
}

#[test]
fn mapa_en_pantalla_paneo_rapido_y_sin_internet() {
    let ctx = egui::Context::default();
    let (url, n) = servidor(18);
    let mut a = App::new();
    let o = P2::new(5_066_000.0, 2_148_000.0);
    run(&mut a, "REC");
    a.tool_point(o);
    a.tool_point(o.add(P2::new(400.0, 300.0)));
    a.doc.basemap = Some(cota_core::crs::Basemap { kind: cota_core::crs::MapKind::Custom, opacity: 1.0, url });
    a.zoom_extents();
    let t = Instant::now();
    while (a.tiles.pending > 0 || t.elapsed().as_millis() < 300) && t.elapsed().as_secs() < 20 {
        cuadro(&mut a, &ctx, vec![]);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(a.tiles.pending, 0);
    assert!(a.tiles.error.is_none(), "{:?}", a.tiles.error);
    let base = n.load(std::sync::atomic::Ordering::SeqCst);
    assert!((6..=200).contains(&base), "pidió {base} mosaicos");
    // recorrer 40 pantallas de corrido: solo se piden las que alcanzan a verse
    let t = Instant::now();
    for i in 0..40 {
        a.view.center = o.add(P2::new(i as f64 * 600.0, 0.0));
        cuadro(&mut a, &ctx, vec![]);
    }
    assert!(t.elapsed() < std::time::Duration::from_secs(3) * F, "{:?}", t.elapsed());
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(n.load(std::sync::atomic::Ordering::SeqCst) < base + 40 * 60, "siguió pidiendo lo que ya no se ve");
    // servidor caído: se avisa, y el dibujo sigue funcionando
    a.doc.basemap = Some(cota_core::crs::Basemap { kind: cota_core::crs::MapKind::Custom, opacity: 1.0, url: "http://127.0.0.1:9/{z}/{x}/{y}.png".into() });
    let t = Instant::now();
    while a.tiles.error.is_none() && t.elapsed().as_secs() < 10 {
        cuadro(&mut a, &ctx, vec![]);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(a.tiles.error.is_some(), "sin internet no avisa");
    a.do_undo();
}

#[test]
fn el_sistema_se_deduce_o_se_pregunta() {
    let caja = |x: f64, y: f64| {
        let mut a = App::new();
        run(&mut a, "REC");
        a.tool_point(P2::new(x, y));
        a.tool_point(P2::new(x + 300.0, y + 200.0));
        run(&mut a, "MAPA");
        a
    };
    let c = |a: &App| cota_core::crs::code_in(&a.doc.settings.coordinate_system);
    assert_eq!(c(&caja(4_880_000.0, 2_070_000.0)), Some(9377));
    let a = caja(1_001_000.0, 1_002_000.0);
    assert_eq!(c(&a), Some(3116));
    assert!(a.log.last().unwrap().1.contains("orígenes viejos"), "debe avisar que puede ser otro origen");
    let a = caja(0.0, 0.0);
    assert!(a.tiles.locate, "un dibujo local debe pedir su ubicación");
    assert!(a.doc.basemap.is_some());
    // DWG con ubicación propia: enciende el mapa solo
    let mut p = Project::new("x");
    let mut d = String::from_utf8(Project::new("y").export_dxf(false)).unwrap();
    d.truncate(d.rfind("EOF").unwrap());
    d += "SECTION\n2\nOBJECTS\n0\nGEODATA\n5\nAA\n70\n2\n10\n1000000.0\n20\n1000000.0\n11\n1000000.0\n21\n1000000.0\n40\n1.0\n12\n0.0\n22\n1.0\n303\n<Alias id=\"31\n301\n17\" type=\"CoordinateSystem\">\n0\nENDSEC\n0\nEOF\n";
    p.import_dxf(d.as_bytes()).unwrap();
    assert!(p.basemap.is_some() && p.geo.is_none(), "{:?} {:?}", p.basemap, p.geo);
    assert_eq!(cota_core::crs::code_in(&p.settings.coordinate_system), Some(3117));
}
