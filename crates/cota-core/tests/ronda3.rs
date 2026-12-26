//! Pruebas estrictas de lo nuevo: intersecciones, glorietas, bloques, referencias y nubes.
use cota_core::cad::{AttDef, Entity, Geometry};
use cota_core::geom::{P2, P3};
use cota_core::junction::{self, Kind};
use cota_core::profile::Pvi;
use cota_core::Project;
use std::f64::consts::{PI, TAU};

struct Rng(u64);
impl Rng {
    fn f(&mut self, a: f64, b: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        a + (b - a) * (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}
const MAGNA: P2 = P2::new(4_880_123.456, 2_070_987.654);

/// Eje recto con rasante de pendiente uniforme.
fn axis(p: &mut Project, name: &str, pts: &[P2], z0: f64, g: f64) -> u64 {
    let id = p.create_alignment(name, pts, 60.0);
    let l = p.alignment(id).unwrap().length();
    p.create_layout_profile(id, "Rasante", vec![Pvi { station: 0.0, elevation: z0, curve_length: 0.0 }, Pvi { station: l, elevation: z0 + g * l, curve_length: 0.0 }]);
    id
}
fn turn(o: P2, a: f64, x: f64, y: f64) -> P2 {
    o.add(P2::new(x, y).rotate(a))
}
/// Un contorno válido no se cruza a sí mismo y va en contra del reloj.
fn simple(r: &[P3]) -> Result<(), String> {
    let n = r.len();
    let o = r[0].xy();
    let q: Vec<P2> = r.iter().map(|p| p.xy().sub(o)).collect();
    if r.iter().any(|p| !p.x.is_finite() || !p.z.is_finite()) {
        return Err("coordenadas no finitas".into());
    }
    let side = |a: P2, b: P2, c: P2| b.sub(a).cross(c.sub(a));
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b, c, d) = (q[i], q[(i + 1) % n], q[j], q[(j + 1) % n]);
            let e = 1e-9;
            if side(a, b, c) * side(a, b, d) < -e && side(c, d, a) * side(c, d, b) < -e {
                return Err(format!("se cruza en {:?} (lados {i} y {j} de {n}) {:?}", a, q.iter().map(|p| ((p.x * 10.0).round() / 10.0, (p.y * 10.0).round() / 10.0)).collect::<Vec<_>>()));
            }
        }
    }
    let area: f64 = (0..n).map(|i| q[i].cross(q[(i + 1) % n])).sum();
    if area <= 0.0 { Err("va al revés".into()) } else { Ok(()) }
}

#[test]
fn cruce_recto_area_exacta() {
    for (o, ang) in [(P2::new(0.0, 0.0), 0.0), (MAGNA, 0.0), (MAGNA, 0.7), (MAGNA, 3.9)] {
        let mut p = Project::new("x");
        let a = axis(&mut p, "A", &[turn(o, ang, -80.0, 0.0), turn(o, ang, 80.0, 0.0)], 100.0, 0.01);
        let b = axis(&mut p, "B", &[turn(o, ang, 0.0, -70.0), turn(o, ang, 0.0, 70.0)], 100.0, -0.02);
        let (ha, hb, r) = (3.65, 3.0, 9.0);
        let (id, m) = p.create_junction("", Kind::Cross { a, b, half_a: ha, half_b: hb, radius: r }, 0.02, None).unwrap();
        let exact = 2.0 * (hb + r) * 2.0 * ha + 2.0 * r * 2.0 * hb + 4.0 * (r * r - PI * r * r / 4.0);
        let j = p.junctions.iter().find(|j| j.id == id).unwrap();
        let s = p.surface(j.surface).unwrap();
        let area: f64 = (0..s.tin.triangles.len()).map(|i| { let t = s.tin.tri(i); (t[1].xy().sub(t[0].xy())).cross(t[2].xy().sub(t[0].xy())).abs() / 2.0 }).sum();
        // el arco se dibuja con cuerdas: queda un poco por dentro
        assert!((area - exact).abs() < 0.12, "giro {ang}: área {area:.3}, exacta {exact:.3}; {m}");
        // eje principal: manda su rasante; extremo del secundario: ya pegado a la suya
        let za = p.surface(j.surface).unwrap().tin.elevation_at(turn(o, ang, 5.0, 0.0)).unwrap();
        assert!((za - (100.0 + 0.01 * 85.0)).abs() < 2e-3, "cota en el eje {za}");
        let zb = s.tin.elevation_at(turn(o, ang, 0.0, 12.64)).unwrap();
        assert!((zb - (100.0 - 0.02 * 82.64)).abs() < 5e-3, "cota al final del ramal {zb}");
    }
}

#[test]
fn radios_tangentes_en_cruces_oblicuos_y_curvos() {
    let mut r = Rng(77);
    let (mut ok, mut no) = (0, 0);
    for k in 0..400 {
        let mut p = Project::new("x");
        let o = if k % 2 == 0 { MAGNA } else { P2::new(0.0, 0.0) };
        let (g, t) = (r.f(0.0, TAU), r.f(0.35, 2.8));
        let bend = r.f(-30.0, 30.0);
        let a = axis(&mut p, "A", &[turn(o, g, -120.0, 0.0), turn(o, g, 0.0, 0.0), turn(o, g, 120.0, bend)], 10.0, r.f(-0.06, 0.06));
        let tee = k % 3 == 0;
        let b0 = if tee { turn(o, g, 0.0, 0.0) } else { turn(o, g + t, -90.0, r.f(-20.0, 20.0)) };
        let b = axis(&mut p, "B", &[b0, turn(o, g + t, 90.0, 0.0)], 10.0, r.f(-0.08, 0.08));
        let (ha, hb, rad) = (r.f(2.5, 7.0), r.f(2.5, 5.0), r.f(3.0, 20.0));
        let (aa, bb) = (p.alignment(a).unwrap().clone(), p.alignment(b).unwrap().clone());
        let z = |_: f64| Some(5.0);
        match junction::cross(&aa, &z, &bb, &z, ha, hb, rad, 0.02, None) {
            Ok(x) => {
                ok += 1;
                simple(&x.outline).unwrap_or_else(|e| panic!("caso {k}: {e}; anchos {ha:.1} {hb:.1}, radio {rad:.1}, ángulo {:.0}, T {tee}, quiebre {bend}, giro {g}", t.to_degrees()));
                assert_eq!(x.returns.len(), if tee { 2 } else { 4 }, "caso {k}");
                for (c, rr, v) in &x.returns {
                    let da = aa.station_offset_tol(*c, 1e3).unwrap().1.abs();
                    let db = bb.station_offset_tol(*c, 1e3).unwrap().1.abs();
                    assert!((da - ha - rr).abs() < 1e-3 && (db - hb - rr).abs() < 1e-3, "caso {k}: no es tangente ({da:.4}, {db:.4})");
                    assert!(v.iter().all(|q| (q.xy().dist(*c) - rr).abs() < 1e-3), "caso {k}: el arco no es de radio {rr}");
                }
                assert!(x.outline.iter().all(|q| q.z > 4.5 && q.z <= 5.0 + 1e-9), "caso {k}: cotas fuera de lugar");
            }
            Err(e) => {
                no += 1;
                assert!(e.contains("ángulo") || e.contains("no cabe") || e.contains("curvan"), "caso {k}: {e}");
            }
        }
    }
    assert!(ok > 250, "{ok} resueltas y {no} rechazadas");
}

#[test]
fn glorietas_al_azar_validas_o_con_motivo() {
    let mut r = Rng(5);
    let mut ok = 0;
    let mut why: std::collections::BTreeMap<String, usize> = Default::default();
    for k in 0..400 {
        let mut p = Project::new("x");
        let c = MAGNA;
        let n = 2 + (k % 3);
        let g0 = r.f(0.0, TAU);
        let mut legs = vec![];
        for i in 0..n {
            let a = g0 + i as f64 * PI / n as f64 + r.f(-0.15, 0.15);
            // unos cruzan y otros terminan en el centro
            let start = if k % 2 == 0 { turn(c, a, -130.0, 0.0) } else { turn(c, a, r.f(-2.0, 2.0), 0.0) };
            legs.push(axis(&mut p, &format!("E{i}"), &[start, turn(c, a, 130.0, 0.0)], 20.0, r.f(-0.04, 0.04)));
        }
        let kind = Kind::Round { center: c, legs, diameter: r.f(26.0, 60.0), ring: r.f(5.0, 9.0), apron: if k % 4 == 0 { 0.0 } else { 1.5 }, half: r.f(3.0, 4.0), entry: r.f(8.0, 25.0), exit: r.f(10.0, 30.0), splitter: r.f(0.0, 20.0) };
        match p.create_junction("", kind.clone(), 0.02, None) {
            Ok((id, _)) => {
                ok += 1;
                let j = p.junctions.iter().find(|j| j.id == id).unwrap().clone();
                let Geometry::Polyline3d { pts, .. } = &p.entities.iter().find(|e| e.id == j.entities[0]).unwrap().geom else { panic!() };
                simple(pts).unwrap_or_else(|e| panic!("caso {k}: {e} {kind:?}"));
                let Kind::Round { diameter, .. } = kind else { panic!() };
                let t = &p.surface(j.surface).unwrap().tin;
                // todo el anillo tiene superficie y ninguna cota se dispara
                for q in 0..36 {
                    let z = t.elevation_at(turn(c, q as f64 / 36.0 * TAU, diameter / 2.0 - 0.3, 0.0));
                    assert!(z.is_some_and(|z| (12.0..30.0).contains(&z)), "caso {k}: {z:?} en {q}");
                }
            }
            Err(e) => *why.entry(e.chars().filter(|c| !c.is_ascii_digit()).take(24).collect()).or_default() += 1,
        }
    }
    println!("{ok} válidas; rechazos {why:?}");
    assert!(ok > 200, "{ok}: {why:?}");
}

#[test]
fn la_interseccion_sigue_a_los_ejes_y_se_borra_completa() {
    let mut p = Project::new("x");
    let a = axis(&mut p, "A", &[P2::new(0.0, 0.0), P2::new(200.0, 0.0)], 5.0, 0.0);
    let b = axis(&mut p, "B", &[P2::new(100.0, -80.0), P2::new(100.0, 80.0)], 5.0, 0.0);
    let n = p.entities.len();
    let (id, _) = p.create_junction("Cruce", Kind::Cross { a, b, half_a: 3.5, half_b: 3.5, radius: 8.0 }, 0.02, None).unwrap();
    let al = p.alignments.iter_mut().find(|x| x.id == b).unwrap();
    al.pis.iter_mut().for_each(|q| q.p.x += 40.0);
    p.refresh_alignment(b);
    let j = p.junctions[0].clone();
    let t = &p.surface(j.surface).unwrap().tin;
    assert!(t.elevation_at(P2::new(140.0, 0.0)).is_some() && t.elevation_at(P2::new(100.0, 0.0)).is_none());
    assert!(p.delete(cota_core::cad::ObjRef::Alignment(b)).is_err(), "no debe dejar una intersección sin eje");
    let q = Project::from_json(&p.to_json()).unwrap();
    assert_eq!(q.junctions, p.junctions);
    p.delete_junction(id);
    assert_eq!((p.entities.len(), p.surfaces.len()), (n, 0));
}

#[test]
fn bloques_anidados_reflejados_y_redefinidos() {
    let mut p = Project::new("x");
    let l = |a: (f64, f64), b: (f64, f64)| Entity::new(0, "0", Some(0), Geometry::Line { a: P3::new(a.0, a.1, 1.0), b: P3::new(b.0, b.1, 2.0) });
    p.define_block("hoja", P2::new(1.0, 0.0), vec![l((1.0, 0.0), (2.0, 0.0)), Entity::new(0, "FIJA", None, Geometry::Arc { c: P2::new(1.0, 0.0), r: 1.0, a0: 0.0, a1: 1.0 })], vec![AttDef { tag: "N".into(), default: "7".into(), h: 0.5, ..Default::default() }]).unwrap();
    p.insert_block("hoja", P2::new(0.0, 0.0), 0.0, [1.0; 3], 0.0).unwrap();
    let inner = p.entities[0].clone();
    p.define_block("arbol", P2::default(), vec![inner], vec![]).unwrap();
    // un bloque no puede contenerse, ni directa ni indirectamente
    p.insert_block("arbol", P2::default(), 0.0, [1.0; 3], 0.0).unwrap();
    let e = p.entities.last().unwrap().clone();
    assert!(p.define_block("hoja", P2::default(), vec![e], vec![]).is_err());
    // inserción reflejada, girada y con cota: se compara con la transformación hecha a mano
    let (s, g, z) = ([-2.0, 2.0, 3.0], 0.6, 100.0);
    let id = p.insert_block("arbol", MAGNA, z, s, g).unwrap();
    let mut f = vec![];
    p.entities.iter().find(|e| e.id == id).unwrap().flatten(&mut f);
    assert_eq!(f.len(), 3, "línea, arco y atributo");
    let Geometry::Line { a, b } = &f[0].geom else { panic!() };
    let want = |x: f64, y: f64, h: f64| MAGNA.add(P2::new((x - 1.0) * s[0], y * s[1]).rotate(g)).with_z(z + h * s[2]);
    assert!(a.dist(want(1.0, 0.0, 1.0)) < 1e-6 && b.dist(want(2.0, 0.0, 2.0)) < 1e-6);
    let Geometry::Arc { c, r, .. } = &f[1].geom else { panic!("el arco reflejado con escala uniforme debe seguir siendo arco") };
    assert!((r - 2.0).abs() < 1e-9);
    let mid = cota_core::edit::grips(&f[1].geom)[2];
    let w = want(1.0 + 0.5f64.cos(), 0.5f64.sin(), 0.0).xy();
    assert!(mid.dist(w) < 1e-6, "el arco quedó girado hacia otro lado: {mid:?} {w:?} centro {c:?}");
    // redefinir cambia lo ya insertado, y sobrevive a guardar
    p.define_block("HOJA", P2::default(), vec![l((0.0, 0.0), (9.0, 0.0))], vec![]).unwrap();
    let q = Project::from_json(&p.to_json()).unwrap();
    for d in [&p, &q] {
        let mut f = vec![];
        d.entities.iter().find(|e| e.id == id).unwrap().flatten(&mut f);
        assert!(matches!(&f[0].geom, Geometry::Line { a, b } if (a.dist(*b) - ((9.0f64 * 2.0).powi(2) + 9.0).sqrt()).abs() < 1e-6), "no tomó la definición nueva");
    }
    assert_eq!(p.block("hoja").map(|b| b.name.clone()), Some("HOJA".into()));
}

#[test]
fn mover_girar_reflejar_un_bloque_equivale_a_hacerlo_con_su_contenido() {
    let mut r = Rng(9);
    for k in 0..300 {
        let mut p = Project::new("x");
        p.define_block("b", P2::new(3.0, 1.0), vec![
            Entity::new(0, "0", None, Geometry::Polyline { pts: vec![P2::new(0.0, 0.0), P2::new(4.0, 0.0), P2::new(4.0, 1.0)], closed: true, elevation: 2.0 }),
            Entity::new(0, "0", None, Geometry::Circle { c: P2::new(1.0, 1.0), r: 0.7 }),
        ], vec![]).unwrap();
        let sc = r.f(0.3, 3.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let id = p.insert_block("b", P2::new(r.f(-9.0, 9.0), r.f(-9.0, 9.0)), r.f(0.0, 5.0), [sc, sc.abs(), 1.0], r.f(0.0, TAU)).unwrap();
        let e = p.entities.iter().find(|e| e.id == id).unwrap().clone();
        let (g, s, d) = (r.f(0.0, TAU), r.f(0.5, 2.0), P2::new(r.f(-50.0, 50.0), r.f(-50.0, 50.0)));
        let f = move |q: P2| {
            let q = if k % 3 == 0 { P2::new(-q.x, q.y) } else { q };
            q.scale(s).rotate(g).add(d)
        };
        let mut t = e.clone();
        t.transform(&f, g, s);
        let (mut x, mut y) = (vec![], vec![]);
        t.flatten(&mut x);
        e.flatten(&mut y);
        for (m, n) in x.iter().zip(&y) {
            for (a, b) in m.outline().iter().flatten().zip(n.outline().iter().flatten()).take(if matches!(m.geom, Geometry::Circle { .. }) { 0 } else { 99 }) {
                assert!(a.dist(f(*b)) < 1e-9, "caso {k}: {a:?} y debía ser {:?}", f(*b));
            }
            if let (Geometry::Circle { c, r }, Geometry::Circle { c: c0, r: r0 }) = (&m.geom, &n.geom) {
                assert!(c.dist(f(*c0)) < 1e-9 && (r - r0 * s).abs() < 1e-9, "caso {k}");
            }
        }
        let bb = t.bbox();
        x.iter().for_each(|m| assert!(bb.contains(m.bbox().center()), "caso {k}: la caja no cubre el bloque"));
    }
}

#[test]
fn bomba_de_bloques_no_cuelga() {
    // cada nivel tiene 20 copias del anterior: 20^12 líneas si se abriera
    let mut p = Project::new("x");
    p.define_block("n0", P2::default(), vec![Entity::new(0, "0", None, Geometry::Line { a: P3::new(0.0, 0.0, 0.0), b: P3::new(1.0, 1.0, 0.0) })], vec![]).unwrap();
    for i in 1..=12 {
        p.entities.clear();
        for j in 0..20 {
            p.insert_block(&format!("n{}", i - 1), P2::new(j as f64, 0.0), 0.0, [1.0; 3], 0.0).unwrap();
        }
        let e = p.entities.to_vec();
        p.define_block(&format!("n{i}"), P2::default(), e, vec![]).unwrap();
    }
    p.entities.clear();
    p.insert_block("n12", P2::default(), 0.0, [1.0; 3], 0.0).unwrap();
    let t = std::time::Instant::now();
    p.render();
    assert!(p.entities[0].bbox().width() > 20.0);
    let q = Project::from_json(&p.to_json()).unwrap();
    q.render();
    assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
}

#[test]
fn referencia_externa_se_ve_en_su_sitio_y_se_puede_unir() {
    let mut barrio = Project::new("barrio");
    barrio.ensure_layer("CASAS", 1);
    barrio.define_block("poste", P2::default(), vec![Entity::new(0, "0", None, Geometry::Circle { c: P2::default(), r: 0.2 })], vec![]).unwrap();
    barrio.current_layer = "CASAS".into();
    barrio.insert_block("poste", P2::new(5.0, 5.0), 3.0, [1.0; 3], 0.0).unwrap();
    barrio.add_entity(Geometry::Line { a: P3::new(0.0, 0.0, 0.0), b: P3::new(10.0, 0.0, 0.0) });
    for cota in [true, false] {
        let bytes = if cota { barrio.to_json().into_bytes() } else { barrio.export_dxf(false) };
        let d = cota_core::blocks::read_xref(&bytes, cota).unwrap();
        let mut p = Project::new("x");
        // el dibujo principal ya tiene un bloque con el mismo nombre: no se deben confundir
        p.define_block("poste", P2::default(), vec![Entity::new(0, "0", None, Geometry::Circle { c: P2::default(), r: 99.0 })], vec![]).unwrap();
        let place = cota_core::cad::Aff::insert(P3::new(100.0, 50.0, 0.0), P3::default(), 2.0, 2.0, 2.0, PI / 2.0);
        let id = p.add_xref("barrio", "barrio.dxf", place);
        assert!(p.render().is_empty());
        p.set_xref_data(id, std::sync::Arc::new(d));
        let bb = p.extents();
        assert!(bb.min.dist(P2::new(89.6, 50.0)) < 1e-6 && bb.max.dist(P2::new(100.0, 70.0)) < 1e-6, "{bb:?}");
        assert!(p.render().iter().all(|x| x.owner.is_none()));
        // apagar una capa de la referencia
        p.layers.iter_mut().find(|l| l.name == "barrio|CASAS").unwrap().on = false;
        assert!(p.render().is_empty());
        p.layers.iter_mut().find(|l| l.name == "barrio|CASAS").unwrap().on = true;
        // no se guarda el contenido, solo la ruta
        assert!(!p.to_json().contains("CASAS\",\"color\":null"));
        p.bind_xref(id).unwrap();
        assert!(p.xrefs.is_empty() && !p.layers.iter().any(|l| l.name.contains('|')));
        let b2 = p.extents();
        assert!(b2.min.dist(bb.min) < 1e-6 && b2.max.dist(bb.max) < 1e-6, "al unirla cambió de sitio: {b2:?}");
        let q = Project::from_json(&p.to_json()).unwrap();
        assert!(q.extents().max.dist(bb.max) < 1e-6);
    }
}

#[test]
fn la_foto_queda_debajo_de_todo_y_no_estorba_al_designar() {
    use cota_core::cad::{ObjRef, PrimKind};
    let mut p = cota_core::sample::sample_project();
    let b = p.extents();
    p.add_entity(Geometry::Image { path: "x.png".into(), p: b.min, u: P2::new(b.width(), 0.0), v: P2::new(0.0, b.height()) });
    let r = p.render();
    assert!(matches!(r[0].kind, PrimKind::Image { .. }) && r.iter().filter(|x| matches!(x.kind, PrimKind::Image { .. })).count() == 1, "la foto tapa el diseño");
    let a = &p.alignments[0];
    let q = a.point_at(a.length() * 0.37, 0.0).unwrap().0;
    assert!(!matches!(cota_core::project::pick(&r, q, 0.4), Some(ObjRef::Entity(_)) | None), "se designó la foto en vez de lo que está encima");
}
