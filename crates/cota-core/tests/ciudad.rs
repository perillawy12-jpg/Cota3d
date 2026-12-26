//! Mapas de ciudad escritos por ezdxf (un programa ajeno): cada tipo de objeto debe llegar con su altura.
use cota_core::cad::{Entity, Geometry};
use cota_core::geom::{P2, P3};
use cota_core::Project;

const O: P3 = P3::new(4880000.0, 2070000.0, 2550.0);

fn load(v: &str) -> Project {
    let b = std::fs::read(format!("{}/tests/datos/ciudad_{v}.dxf", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut p = Project::new("ciudad");
    let m = p.import_dxf(&b).unwrap();
    println!("{m}");
    p
}
fn on<'a>(p: &'a Project, l: &str) -> Vec<&'a Entity> {
    p.entities.iter().filter(|e| e.layer == l).collect()
}
/// Volumen de una malla cerrada (teorema de la divergencia): solo sale bien si las caras están completas y
/// todas giradas hacia el mismo lado.
fn volume(e: &Entity) -> f64 {
    let Geometry::Mesh { v, faces } = &e.geom else { panic!("{} no es malla", e.geom.type_name()) };
    let o = v[0];
    faces.iter().map(|f| {
        let r: Vec<P3> = f.iter().map(|i| v[*i as usize].sub(o)).collect();
        (1..r.len() - 1).map(|i| r[0].dot(r[i].cross(r[i + 1])) / 6.0).sum::<f64>()
    }).sum::<f64>().abs()
}
fn zr(e: &Entity) -> (f64, f64) {
    let Geometry::Mesh { v, .. } = &e.geom else { panic!() };
    v.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.z), a.1.max(p.z)))
}

#[test]
fn edificios_con_su_altura_y_volumen() {
    for ver in ["R2010", "R2018"] {
        let p = load(ver);
        let t = on(&p, "EDIF_THICK");
        assert_eq!(t.len(), 3, "{ver}");
        let mut h: Vec<f64> = t.iter().map(|e| e.thick).collect();
        h.sort_by(|a, b| a.total_cmp(b));
        assert_eq!(h, vec![7.0, 12.0, 15.0], "{ver}");
        assert!(t.iter().all(|e| match &e.geom {
            Geometry::Line { a, .. } => a.z == O.z,
            _ => e.base_z() == O.z,
        }), "{ver}: la base no está en su cota");
        assert_eq!(on(&p, "EDIF_FACE").len(), 6);
        for (l, vol) in [("EDIF_POLYFACE", 10.0 * 8.0 * 25.0), ("EDIF_MESH", 10.0 * 8.0 * 30.0)] {
            let e = on(&p, l);
            assert_eq!(e.len(), 1, "{ver} {l}");
            assert!((volume(e[0]) - vol).abs() < 1e-3, "{ver} {l}: {}", volume(e[0]));
        }
        let s = on(&p, "EDIF_SOLID");
        assert_eq!(s.len(), 2, "{ver}: faltan sólidos");
        let mut v: Vec<f64> = s.iter().map(|e| volume(e)).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        for (a, b) in v.iter().zip([(12.0 * 4.0 + 5.0 * 5.0) * 35.0, 10.0 * 8.0 * 35.0]) {
            assert!((a - b).abs() < 1e-2, "{ver}: volumen {a} y debía ser {b}");
        }
        assert!(s.iter().all(|e| (zr(e).0 - O.z).abs() < 1e-6 && (zr(e).1 - O.z - 35.0).abs() < 1e-6));
    }
}

#[test]
fn terreno_curvas_textos_e_imagen() {
    for ver in ["R2010", "R2018"] {
        let p = load(ver);
        let mut z: Vec<f64> = on(&p, "CURVAS").iter().map(|e| e.base_z() - O.z).collect();
        z.sort_by(|a, b| a.total_cmp(b));
        assert_eq!(z, vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        let m = on(&p, "TERRENO_MALLA");
        assert_eq!(m.len(), 1);
        let Geometry::Mesh { v, faces } = &m[0].geom else { panic!() };
        assert_eq!((v.len(), faces.len()), (20, 12), "malla de 5×4 vértices");
        assert!((v[19].z - O.z - 7.0).abs() < 1e-9 && v[19].xy().dist(P2::new(O.x + 260.0, O.y + 90.0)) < 1e-6);
        assert!((on(&p, "NOMBRES")[0].z - O.z - 3.0).abs() < 1e-9, "texto sin cota");
        let i = on(&p, "IMAGEN");
        let Geometry::Image { path, u, v, .. } = &i[0].geom else { panic!() };
        assert_eq!((path.as_str(), u.x.round(), v.y.round()), ("orto.png", 64.0, 32.0));
        assert_eq!(p.xrefs.len(), 1, "la referencia externa se perdió");
        assert_eq!((p.xrefs[0].name.as_str(), p.xrefs[0].path.as_str()), ("barrio_sur", "barrio_sur.dwg"));
    }
}

#[test]
fn arboles_como_bloques_con_atributos() {
    let p = load("R2018");
    let a = on(&p, "ARBOLES");
    assert_eq!(a.len(), 8);
    for (k, e) in a.iter().enumerate() {
        let Geometry::Insert(i) = &e.geom else { panic!("quedó como {}", e.geom.type_name()) };
        assert_eq!(i.attribs[0].text, format!("Ocobo {k}"));
        let mut f = Vec::new();
        e.flatten(&mut f);
        // el tronco es una línea vertical de 5 m por la escala
        let (a, b) = f.iter().find_map(|e| if let Geometry::Line { a, b } = &e.geom { Some((*a, *b)) } else { None }).unwrap();
        assert!((b.z - a.z - 5.0 * (1.0 + k as f64 * 0.1)).abs() < 1e-9);
        assert!((a.z - O.z - 1.0).abs() < 1e-9 && f.iter().all(|x| x.layer == "ARBOLES"));
    }
}

#[test]
fn lo_que_se_escribe_vuelve_igual() {
    let p = load("R2018");
    let mut q = Project::new("vuelta");
    q.import_dxf(&p.export_dxf(false)).unwrap();
    let sum = |p: &Project| {
        let mut m: std::collections::BTreeMap<String, (usize, i64, i64)> = Default::default();
        for e in &p.entities {
            // lo que sale distinto a propósito: la imagen queda como marco
            if e.layer == "IMAGEN" {
                continue;
            }
            let c = m.entry(format!("{} {}", e.layer, e.geom.type_name())).or_default();
            c.0 += 1;
            c.1 += (e.thick * 1000.0).round() as i64;
            c.2 += ((e.base_z() + e.length()) * 1000.0).round() as i64;
        }
        m
    };
    assert_eq!(sum(&p), sum(&q));
    assert_eq!(p.blocks.iter().find(|b| b.name == "ARBOL").unwrap().attdefs.len(), q.block("ARBOL").unwrap().attdefs.len());
    let v = |p: &Project| on(p, "EDIF_SOLID").iter().map(|e| volume(e)).sum::<f64>();
    assert!((v(&p) - v(&q)).abs() < 1e-2);
    std::fs::write("/tmp/ciudad_vuelta.dxf", p.export_dxf(false)).ok();
}

#[test]
fn guardar_y_abrir_conserva_bloques() {
    let p = load("R2018");
    let q = Project::from_json(&p.to_json()).unwrap();
    assert_eq!(p.entities, q.entities);
    assert_eq!(p.render().len(), q.render().len());
}
