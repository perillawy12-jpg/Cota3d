//! Pruebas adversas: datos sucios de campo, casos límite y resultados calculados por fuera del programa.
//! Regla: el valor esperado sale de una fórmula cerrada o de otro método, nunca de lo que devuelve el código.
use cota_core::alignment::{Alignment, Pi};
use cota_core::cad::{Entity, Geometry};
use cota_core::corridor::{build_side, Subassembly};
use cota_core::geom::*;
use cota_core::pipes::*;
use cota_core::points::*;
use cota_core::profile::*;
use cota_core::surface::Tin;
use cota_core::Project;
use std::time::{Duration, Instant};

const E0: f64 = 4_880_000.0; // MAGNA-SIRGAS Origen Nacional
const N0: f64 = 2_070_000.0;

/// Ejecuta en otro hilo y falla si no termina a tiempo (ciclos infinitos).
fn con_limite<T: Send + 'static>(seg: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().stack_size(8 << 20).spawn(move || { let _ = tx.send(f()); }).unwrap();
    rx.recv_timeout(Duration::from_secs(seg)).expect("no terminó a tiempo o entró en pánico")
}

struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn dxf(ents: &str) -> Vec<u8> {
    format!("0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n", ents).into_bytes()
}
fn textos(b: &[u8]) -> Vec<(P2, String)> {
    cota_core::dxf::read_dxf(b).unwrap().entities.into_iter().filter_map(|g| if let Geometry::Text { p, text, .. } = g { Some((p, text)) } else { None }).collect()
}

// ───────────── puntos de campo ─────────────

#[test]
fn puntos_excel_colombia_coma_decimal() {
    let t = "1;2070100,50;4880200,25;2600,75;TN\n2;2070110,10;4880210,20;2601,30;BORDE\n";
    let (p, r) = parse_points(t, PointFormat::PNEZD, &[]);
    assert_eq!(p.len(), 2, "omitidas: {:?}", r.skipped_lines);
    assert!((p[0].northing - 2070100.50).abs() < 1e-9 && (p[1].elevation - 2601.30).abs() < 1e-9);
}

#[test]
fn puntos_csv_con_comillas() {
    let t = "1,100.0,200.0,10.0,\"ARBOL, 12 m\"\n\"2\",\"101.0\",\"201.0\",\"11.0\",\"POZO\"\n";
    let (p, _) = parse_points(t, PointFormat::PNEZD, &[]);
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].desc, "ARBOL, 12 m");
    assert_eq!(p[1].desc, "POZO");
}

#[test]
fn puntos_penzd_origen_nacional_sin_encabezado() {
    // Este ≈ 4.88 M, Norte ≈ 2.07 M: con el Este primero no puede leerse como PNEZD
    let t = "1,4880200.25,2070100.50,350.2,TN\n2,4880210.25,2070110.50,350.9,TN\n";
    assert_eq!(detect_format(t), PointFormat::PENZD);
}

#[test]
fn puntos_numero_enorme_no_revienta() {
    let t = "4294967295,1,2,3,A\n4294967295,1,5,3,B\n99999999999,7,8,9,C\n";
    let (p, _) = con_limite(5, move || parse_points(t, PointFormat::PNEZD, &[]));
    assert_eq!(p.len(), 3);
    let mut n: Vec<u32> = p.iter().map(|x| x.number).collect();
    n.sort();
    n.dedup();
    assert_eq!(n.len(), 3, "números repetidos");
    let mut pr = Project::new("x");
    pr.add_points(p);
    let nx = pr.next_point_number();
    assert!(!pr.points.iter().any(|q| q.number == nx));
}

#[test]
fn puntos_exportar_e_importar_conserva_descripcion() {
    let a = CogoPoint { number: 7, northing: 1.5, easting: 2.5, elevation: 3.5, desc: "CERCA, LINDERO \"SUR\"".into() };
    let t = export_points(&[a.clone()], PointFormat::PNEZD);
    let (p, _) = parse_points(&t, PointFormat::PNEZD, &[]);
    assert_eq!(p[0].desc, a.desc);
}

// ───────────── geometría ─────────────

#[test]
fn abscisa_redondea_al_kilometro_siguiente() {
    assert_eq!(station_text(999.998), "K1+000.00");
    assert_eq!(station_text(1999.996), "K2+000.00");
    assert_eq!(station_text(-0.001), "K0+000.00");
}

#[test]
fn area_lote_en_magna_sirgas() {
    // lote de 7.13 × 15.27 m girado 31°, en coordenadas de Origen Nacional
    let (a, b, g) = (7.13f64, 15.27f64, 31f64.to_radians());
    let q: Vec<P2> = [(0., 0.), (a, 0.), (a, b), (0., b)].iter().map(|(x, y)| P2::new(*x, *y).rotate(g).add(P2::new(E0 + 0.37, N0 + 0.91))).collect();
    let area = polygon_area(&q);
    assert!((area - a * b).abs() < 1e-5, "{} vs {}", area, a * b);
}

#[test]
fn desfase_de_poligono_cerrado() {
    // cuadrado de 10: desfase interior 1 → 8×8 = 64; exterior 1 → 12×12 = 144
    let sq = Geometry::Polyline { pts: vec![P2::new(0., 0.), P2::new(10., 0.), P2::new(10., 10.), P2::new(0., 10.)], closed: true, elevation: 0.0 };
    for (lado, esperado) in [(P2::new(5.0, 2.0), 64.0), (P2::new(5.0, -3.0), 144.0)] {
        let Some(Geometry::Polyline { pts, closed, .. }) = cota_core::edit::offset(&sq, 1.0, lado) else { panic!() };
        assert!(closed);
        assert!((polygon_area(&pts).abs() - esperado).abs() < 1e-9, "área {} esperada {}", polygon_area(&pts).abs(), esperado);
    }
}

#[test]
fn rumbos_invalidos_se_rechazan() {
    use cota_core::survey::*;
    assert_eq!(parse_azimuth("N95-00-00E"), None, "un rumbo no pasa de 90°");
    assert_eq!(parse_angle("45-75-00"), None, "75 minutos no existe");
    assert!((parse_angle("-45-30-00").unwrap() + 45.5).abs() < 1e-12, "ángulo negativo");
}

// ───────────── superficies ─────────────

fn malla(n: usize, paso: f64, f: impl Fn(f64, f64) -> f64) -> Vec<P3> {
    let mut v = vec![];
    for i in 0..=n {
        for j in 0..=n {
            let (x, y) = (i as f64 * paso, j as f64 * paso);
            v.push(P3::new(E0 + x, N0 + y, f(x, y)));
        }
    }
    v
}

#[test]
fn volumen_de_zanja_angosta() {
    // terreno plano 400×400 a cota 100; zanja trapezoidal de 0.6 m de fondo, 1.0 m arriba, 1 m de profundidad
    // y 200 m de largo, con frentes verticales aproximados por 1 cm. Volumen ≈ 0.8 × 200 = 160 m³
    let base = Tin::build(&malla(4, 100.0, |_, _| 100.0), &[], None, 0.0).0;
    let mut p = malla(4, 100.0, |_, _| 100.0);
    let (y0, y1) = (N0 + 93.3, N0 + 293.3);
    let xc = E0 + 151.7;
    let l = |x: f64, z: f64, a: f64, b: f64| vec![P3::new(x, a, z), P3::new(x, b, z)];
    let br = vec![l(xc - 0.5, 100.0, y0, y1), l(xc - 0.3, 99.0, y0, y1), l(xc + 0.3, 99.0, y0, y1), l(xc + 0.5, 100.0, y0, y1),
        vec![P3::new(xc - 0.5, y0 - 0.01, 100.0), P3::new(xc + 0.5, y0 - 0.01, 100.0)], vec![P3::new(xc - 0.5, y1 + 0.01, 100.0), P3::new(xc + 0.5, y1 + 0.01, 100.0)]];
    p.retain(|_| true);
    let z = Tin::build(&p, &br, None, 0.0).0;
    let v = base.volume_vs(&z);
    assert!((v.cut - 160.0).abs() < 0.2, "corte {} esperado 160", v.cut);
    assert!(v.fill < 1e-3, "relleno fantasma {}", v.fill);
}

#[test]
fn volumen_entre_tin_distintas_contra_integral() {
    // dos TIN aleatorias con vértices distintos; referencia: integración numérica con 4 millones de celdas
    let mut r = Rng(12345);
    let mut mk = |amp: f64, n: usize| {
        let mut v: Vec<P3> = [(0., 0.), (100., 0.), (100., 100.), (0., 100.)].iter().map(|(x, y)| P3::new(*x, *y, amp * 0.5)).collect();
        for _ in 0..n {
            v.push(P3::new(r.f() * 100.0, r.f() * 100.0, r.f() * amp));
        }
        Tin::build(&v, &[], None, 0.0).0
    };
    let (a, b) = (mk(6.0, 150), mk(6.0, 90));
    let v = a.volume_vs(&b);
    let n = 2000;
    let h = 100.0 / n as f64;
    let (mut c, mut f) = (0.0, 0.0);
    for i in 0..n {
        for j in 0..n {
            let p = P2::new((i as f64 + 0.5) * h, (j as f64 + 0.5) * h);
            if let (Some(za), Some(zb)) = (a.elevation_at(p), b.elevation_at(p)) {
                let d = zb - za;
                if d > 0.0 { f += d * h * h } else { c -= d * h * h }
            }
        }
    }
    assert!((v.cut - c).abs() / c < 5e-4 && (v.fill - f).abs() / f < 5e-4, "corte {} ref {} · relleno {} ref {}", v.cut, c, v.fill, f);
    let w = b.volume_vs(&a);
    assert!((w.cut - v.fill).abs() < 1e-6 * v.fill && (w.fill - v.cut).abs() < 1e-6 * v.cut, "no es antisimétrico");
}

#[test]
fn contorno_recorta_exactamente() {
    // malla de 20 m y contorno circular de radio 47.3: el área debe ser la del polígono del contorno
    let pts = malla(10, 20.0, |x, y| 100.0 + 0.02 * x + 0.01 * y);
    let bd: Vec<P2> = (0..60).map(|i| { let a = i as f64 * 6f64.to_radians(); P2::new(E0 + 100.0 + 47.3 * a.cos(), N0 + 100.0 + 47.3 * a.sin()) }).collect();
    let t = Tin::build(&pts, &[], Some(&bd), 0.0).0;
    let esp = 0.5 * 60.0 * 47.3f64.powi(2) * 6f64.to_radians().sin();
    assert!((t.stats().area_2d - esp).abs() < 0.01 * esp, "área {} esperada {}", t.stats().area_2d, esp);
}

#[test]
fn quiebre_en_vertice_con_cota_nan_no_corre_las_cotas() {
    let pts = malla(2, 50.0, |_, _| 10.0);
    let bl = vec![P3::new(E0 + 10.0, N0 + 30.0, 20.0), P3::new(E0 + 40.0, N0 + 30.0, f64::NAN), P3::new(E0 + 80.0, N0 + 30.0, 20.0)];
    let t = Tin::build(&pts, &[bl], None, 0.0).0;
    assert!(t.vertices.iter().all(|v| v.z.is_finite()), "quedó una cota NaN en la superficie");
}

#[test]
fn curvas_de_nivel_estan_en_su_cota_y_no_se_cortan() {
    let mut r = Rng(99);
    let v: Vec<P3> = (0..400).map(|_| P3::new(E0 + r.f() * 200.0, N0 + r.f() * 200.0, (r.f() * 40.0).round() / 2.0)).collect(); // muchas cotas exactas en la curva
    let t = Tin::build(&v, &[], None, 0.0).0;
    for c in t.contours(0.5, 5) {
        for w in c.pts.windows(2) {
            let m = w[0].lerp(w[1], 0.5);
            if let Some(z) = t.elevation_at(m) {
                assert!((z - c.elevation).abs() < 1e-4, "curva {} pasa por cota {}", c.elevation, z);
            }
        }
    }
}

#[test]
fn etiqueta_de_curva_con_intervalo_medio_metro() {
    // intervalo 0.5 y mayores cada 5 → hay curvas mayores en 102.5: la etiqueta no puede decir "102" ni "103"
    let mut p = Project::new("x");
    p.settings.annotation_scale = 200.0;
    p.add_points(malla(10, 20.0, |x, _| 100.0 + x * 0.05).iter().enumerate().map(|(i, q)| CogoPoint { number: i as u32 + 1, northing: q.y, easting: q.x, elevation: q.z, desc: "TN".into() }).collect());
    let g = p.point_groups[0].id;
    let s = p.create_surface("TN", vec![g]);
    p.surfaces.iter_mut().find(|x| x.id == s).unwrap().style.minor_interval = 0.5;
    let et: Vec<String> = p.render().into_iter().filter_map(|q| match q.kind { cota_core::cad::PrimKind::Text { s, .. } if q.layer == "C-TOPO-MAYOR" => Some(s), _ => None }).collect();
    assert!(!et.is_empty());
    assert!(et.iter().any(|s| s == "102.5" || s == "102.50"), "etiquetas: {:?}", et.iter().collect::<std::collections::BTreeSet<_>>());
}

#[test]
fn seccion_capta_una_zanja_entre_muestras() {
    // terreno a 100 con una zanja longitudinal en V de 1 m de ancho y 2 m de fondo a 10.3 m del eje
    let mut p = Project::new("x");
    let mut pts = malla(4, 50.0, |_, _| 100.0);
    for y in [0.0, 200.0] {
        for (dx, z) in [(-0.5, 100.0), (0.0, 98.0), (0.5, 100.0)] {
            pts.push(P3::new(E0 + 100.0 + 10.3 + dx, N0 + y, z));
        }
    }
    let id = p.create_surface("TN", vec![]);
    let x = E0 + 110.3;
    {
        let s = p.surfaces.iter_mut().find(|s| s.id == id).unwrap();
        s.definition.extra_points = pts;
        s.definition.breaklines = [-0.5, 0.0, 0.5].iter().map(|dx| vec![P3::new(x + dx, N0, if *dx == 0.0 { 98.0 } else { 100.0 }), P3::new(x + dx, N0 + 200.0, if *dx == 0.0 { 98.0 } else { 100.0 })]).collect();
    }
    p.rebuild_surface(id);
    let al = p.create_alignment("E", &[P2::new(E0 + 100.0, N0 + 1.0), P2::new(E0 + 100.0, N0 + 199.0)], 0.0);
    let g = p.create_sample_group(al, Some(id), None, 20.0, 40.0, 40.0).unwrap();
    let s = &p.sample_groups.iter().find(|x| x.id == g).unwrap().sections[3];
    let min = s.ground.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
    assert!((min - 98.0).abs() < 1e-6, "la sección no ve el fondo de la zanja: mínimo {}", min);
}

#[test]
fn perfil_del_terreno_no_inventa_sobre_un_hueco() {
    // superficie con hueco (triángulos largos descartados): el perfil no debe interpolar por encima
    let mut p = Project::new("x");
    let id = p.create_surface("TN", vec![]);
    let mut pts = vec![];
    for i in 0..=20 { for j in 0..=4 { let x = i as f64 * 10.0; if !(70.0..=130.0).contains(&x) { pts.push(P3::new(x, j as f64 * 10.0, 50.0)); } } }
    { let s = &mut p.surfaces[0]; s.definition.extra_points = pts; s.definition.max_edge = 20.0; }
    p.rebuild_surface(id);
    let al = p.create_alignment("E", &[P2::new(1.0, 21.0), P2::new(199.0, 21.0)], 0.0);
    let pr = p.create_surface_profile(al, id).unwrap();
    assert!(p.profile(pr).unwrap().elevation_at(99.0).is_none(), "hay cota de terreno donde no hay superficie");
}

// ───────────── vías ─────────────

fn continuo(a: &Alignment) -> f64 {
    let els = a.elements();
    let mut peor: f64 = 0.0;
    let mut prev: Option<P2> = None;
    for e in &els {
        let (p0, _) = e.eval(0.0);
        let (p1, _) = e.eval(e.len());
        if let Some(q) = prev { peor = peor.max(q.dist(p0)); }
        prev = Some(p1);
    }
    peor
}

#[test]
fn alineamiento_con_radio_que_no_cabe_sigue_siendo_continuo() {
    let a = Alignment::new(1, "E", &[P2::new(0., 0.), P2::new(100., 0.), P2::new(130., 60.), P2::new(230., 60.)], 200.0);
    assert!(continuo(&a) < 1e-6, "el eje da un salto de {:.1} m", continuo(&a));
    assert!(!a.check().is_empty(), "tiene que avisar");
}

#[test]
fn alineamiento_que_se_devuelve_no_da_infinito() {
    let a = Alignment::new(1, "E", &[P2::new(0., 0.), P2::new(100., 0.), P2::new(20., 0.)], 30.0);
    let l = a.length();
    assert!(l.is_finite() && l < 1000.0, "longitud {}", l);
    let b = Alignment::new(1, "E", &[P2::new(0., 0.), P2::new(50., 0.), P2::new(50., 0.), P2::new(50., 80.)], 10.0);
    assert!(b.length().is_finite() && continuo(&b) < 1e-6, "PI repetido: longitud {} salto {}", b.length(), continuo(&b));
}

#[test]
fn punto_mas_alla_del_eje_no_tiene_abscisa() {
    let a = Alignment::new(1, "E", &[P2::new(0., 0.), P2::new(0., 100.)], 0.0);
    assert!(a.station_offset(P2::new(0.0, 150.0)).is_none(), "{:?}", a.station_offset(P2::new(0.0, 150.0)));
    let (s, o) = a.station_offset(P2::new(4.0, 60.0)).unwrap();
    assert!((s - 60.0).abs() < 1e-9 && (o - 4.0).abs() < 1e-9);
}

#[test]
fn etiquetas_con_intervalo_cero_no_congelan() {
    let mut p = Project::new("x");
    let id = p.create_alignment("E", &[P2::new(0., 0.), P2::new(100., 0.)], 0.0);
    { let a = p.alignments.iter_mut().find(|a| a.id == id).unwrap(); a.label_minor = 0.0; a.label_major = 0.0; }
    con_limite(3, move || p.render().len());
    let a = Alignment::new(1, "E", &[P2::new(0., 0.), P2::new(100., 0.)], 0.0);
    con_limite(3, move || a.station_report(0.0).len());
}

#[test]
fn pendiente_en_los_extremos_de_la_rasante() {
    let p = Profile { id: 1, name: "R".into(), alignment_id: 1, color: 1, kind: ProfileKind::Layout { pvis: vec![Pvi { station: 0.0, elevation: 100.0, curve_length: 0.0 }, Pvi { station: 200.0, elevation: 108.0, curve_length: 0.0 }] } };
    for s in [0.0, 100.0, 200.0] {
        assert!((p.grade_at(s).unwrap() - 0.04).abs() < 1e-6, "en {} da {}", s, p.grade_at(s).unwrap());
    }
}

#[test]
fn rasante_con_pvi_desordenados() {
    let k = |s, z| Pvi { station: s, elevation: z, curve_length: 0.0 };
    let p = Profile { id: 1, name: "R".into(), alignment_id: 1, color: 1, kind: ProfileKind::Layout { pvis: vec![k(200.0, 110.0), k(0.0, 100.0), k(100.0, 102.0)] } };
    assert!((p.elevation_at(150.0).unwrap_or(f64::NAN) - 106.0).abs() < 1e-9, "{:?}", p.elevation_at(150.0));
}

#[test]
fn talud_que_toca_terreno_cerca_del_ancho_maximo() {
    // relleno 1.5:1 con 2.2 m de altura → 3.3 m de talud, y el máximo es 3.4 m
    let subs = [Subassembly::Daylight { cut_slope: 1.0, fill_slope: 1.5, max_width: 3.4 }];
    let (p, w) = build_side(&subs, 102.2, 1.0, &|_| Some(100.0), "D");
    assert!(w.is_none(), "{:?}", w);
    assert!((p.last().unwrap().off - 3.3).abs() < 1e-6, "{:?}", p);
}

#[test]
fn mover_el_eje_actualiza_perfil_y_corredor() {
    let mut p = cota_core::sample::sample_project();
    let c0 = p.corridors[0].sections[5].pts.clone();
    let id = p.alignments[0].id;
    for pi in &mut p.alignments[0].pis { pi.p = pi.p.add(P2::new(12.0, -9.0)); }
    p.refresh_alignment(id);
    assert_ne!(c0, p.corridors[0].sections[5].pts, "la obra lineal sigue con el terreno del eje viejo");
}

// ───────────── redes ─────────────

fn red_recta(n: usize, zs: &[f64]) -> PipeNetwork {
    let mut r = PipeNetwork::new(1, "R", NetworkKind::Sanitary);
    let ids: Vec<u64> = (0..n).map(|i| r.add_structure(P2::new(i as f64 * 60.0, 0.0), zs[i], StructureKind::Manhole)).collect();
    for w in ids.windows(2) { r.add_pipe(w[0], w[1], 0.2); }
    r
}

#[test]
fn red_con_ciclo_se_reporta() {
    let mut r = red_recta(4, &[10.0; 4]);
    let (a, b) = (r.structures[3].id, r.structures[1].id);
    r.add_pipe(a, b, 0.2);
    r.auto_inverts();
    let res = r.analyze();
    let en_ciclo: Vec<_> = res.iter().skip(1).collect();
    assert!(en_ciclo.iter().all(|x| x.issues.iter().any(|i| i.to_lowercase().contains("ciclo"))), "tubos en un ciclo sin aviso: {:?}", res.iter().map(|r| (&r.issues, r.q_design)).collect::<Vec<_>>());
}

#[test]
fn diametro_no_disminuye_aguas_abajo() {
    // primer tramo plano con mucho caudal, segundo muy inclinado: por capacidad bastaría uno menor, pero la RAS no lo permite
    let mut r = red_recta(4, &[20.0, 19.6, 13.0, 7.0]);
    r.structures[0].inflow = 60.0;
    r.auto_inverts();
    r.size_pipes(&COMMERCIAL_DIAMETERS);
    let d: Vec<f64> = r.pipes.iter().map(|p| p.diameter).collect();
    assert!(d.windows(2).all(|w| w[1] >= w[0] - 1e-9), "{:?}", d);
}

#[test]
fn terreno_muy_inclinado_conserva_cobertura() {
    let mut r = red_recta(3, &[60.0, 40.0, 20.0]); // 33 % de terreno, máximo 15 %
    r.auto_inverts();
    for x in r.analyze() {
        assert!(x.cover_start.min(x.cover_end) >= r.rules.min_cover - 1e-6, "cobertura {:.2}/{:.2}", x.cover_start, x.cover_end);
        assert!(x.slope <= r.rules.max_slope + 1e-9);
    }
}

#[test]
fn tubo_huerfano_no_revienta() {
    let mut r = red_recta(3, &[10.0, 9.0, 8.0]);
    r.structures.remove(1);
    let r2 = r.clone();
    con_limite(3, move || { let mut q = r2; q.auto_inverts(); q.analyze().len() });
}

#[test]
fn cobertura_inicial_con_diametro_minimo() {
    let mut r = PipeNetwork::new(1, "R", NetworkKind::Storm); // mínimo 0.26
    let a = r.add_structure(P2::new(0., 0.), 10.0, StructureKind::Manhole);
    let b = r.add_structure(P2::new(50., 0.), 9.0, StructureKind::Manhole);
    r.add_pipe(a, b, 0.10);
    let x = &r.analyze()[0];
    assert!(x.cover_start >= r.rules.min_cover - 1e-9, "cobertura {}", x.cover_start);
}

#[test]
fn acueducto_con_malla_reparte_el_caudal() {
    // fuente → A; de A salen dos ramales idénticos en paralelo hasta B, que consume 20 L/s.
    // Por simetría cada ramal lleva 10 L/s: ninguno puede quedar en cero.
    let mut n = PressureNetwork::new(1, "R");
    let s = n.add_node(P2::new(0., 0.), 0.0, FittingKind::Source);
    let a = n.add_node(P2::new(100., 0.), 0.0, FittingKind::Tee);
    let b = n.add_node(P2::new(300., 0.), 0.0, FittingKind::Junction);
    let c = n.add_node(P2::new(200., 80.), 0.0, FittingKind::Elbow);
    let d = n.add_node(P2::new(200., -80.), 0.0, FittingKind::Elbow);
    for x in &mut n.nodes { x.demand = 0.0; }
    n.nodes.iter_mut().find(|x| x.id == b).unwrap().demand = 20.0;
    n.add_pipe(s, a, 0.15);
    for (u, v) in [(a, c), (c, b), (a, d), (d, b)] { n.add_pipe(u, v, 0.10); }
    let r = n.analyze();
    assert_eq!(r.pipe_flows.len(), 5, "tubos sin resultado");
    let l = (100f64.powi(2) + 80f64.powi(2)).sqrt();
    let esperado = 40.0 - hazen_hf(0.020, 100.0, 0.15, 150.0) - 2.0 * hazen_hf(0.010, l, 0.10, 150.0);
    let hb = r.node_pressure.iter().find(|x| x.0 == b).unwrap().1;
    assert!((hb - esperado).abs() < 1e-3, "piezométrica en B {:.3}, esperada {:.3}", hb, esperado);
    for (_, q, _, _) in r.pipe_flows.iter().skip(1) { assert!((q.abs() - 10.0).abs() < 1e-3, "{:?}", r.pipe_flows); }
}

#[test]
fn acueducto_con_dos_tanques() {
    // dos tanques iguales a la misma distancia de un consumo: cada uno aporta la mitad
    let mut n = PressureNetwork::new(1, "R");
    let s1 = n.add_node(P2::new(0., 0.), 0.0, FittingKind::Source);
    let m = n.add_node(P2::new(100., 0.), 0.0, FittingKind::Junction);
    let s2 = n.add_node(P2::new(200., 0.), 0.0, FittingKind::Source);
    n.nodes.iter_mut().find(|x| x.id == m).unwrap().demand = 12.0;
    n.add_pipe(s1, m, 0.10);
    n.add_pipe(s2, m, 0.10);
    let r = n.analyze();
    let hm = r.node_pressure.iter().find(|x| x.0 == m).unwrap().1;
    assert!((hm - (40.0 - hazen_hf(0.006, 100.0, 0.10, 150.0))).abs() < 1e-3, "{}", hm);
}

// ───────────── DXF ─────────────

#[test]
fn mtext_con_formato_real_de_autocad() {
    let b = dxf("0\nMTEXT\n8\n0\n10\n0\n20\n0\n40\n2.5\n1\n{\\fArial|b0|i0|c0|p34;\\LPLANTA GENERAL\\l}\\P\\pxqc;ESC. 1:500\\P\\A1;A={\\H0.7x;\\S1/2;} m\\U+00B2\n");
    let t: Vec<String> = textos(&b).into_iter().map(|x| x.1).collect();
    assert_eq!(t.len(), 3, "{:?}", t);
    assert_eq!(t[0], "PLANTA GENERAL");
    assert_eq!(t[1], "ESC. 1:500");
    assert_eq!(t[2], "A=1/2 m²");
}

#[test]
fn texto_centrado_queda_donde_autocad_lo_pone() {
    // AutoCAD escribe en 10/20 el inicio real de la línea base aunque el texto esté centrado en 11/21
    let b = dxf("0\nTEXT\n8\n0\n10\n90.0\n20\n50.0\n40\n2.0\n1\nPLANO 1\n72\n1\n11\n100.0\n21\n50.0\n");
    let t = textos(&b);
    assert!((t[0].0.x - 90.0).abs() < 1e-9, "empieza en {}", t[0].0.x);
}

#[test]
fn mtext_centrado_no_se_corre() {
    // punto de inserción medio-centro (71 = 5): el texto debe quedar repartido alrededor del punto
    let b = dxf("0\nMTEXT\n8\n0\n10\n100\n20\n50\n40\n2\n71\n5\n1\nABCDEFGHIJ\n");
    let (p, _) = textos(&b)[0].clone();
    assert!(p.x < 96.0 && p.y < 50.0 && p.y > 47.5, "{:?}", p);
}

#[test]
fn entidades_invisibles_de_bloques_dinamicos() {
    let b = dxf("0\nLINE\n8\n0\n60\n1\n10\n0\n20\n0\n11\n5\n21\n5\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n9\n21\n9\n");
    assert_eq!(cota_core::dxf::read_dxf(&b).unwrap().entities.len(), 1);
}

#[test]
fn extrusion_negativa_espejo() {
    // OCS con normal (0,0,-1): X se invierte. Círculo en (−30, 40) OCS → (30, 40) en el mundo
    let b = dxf("0\nCIRCLE\n8\n0\n10\n-30\n20\n40\n30\n0\n40\n5\n210\n0\n220\n0\n230\n-1\n0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n-1\n20\n2\n10\n-3\n20\n4\n210\n0\n220\n0\n230\n-1\n");
    let e = cota_core::dxf::read_dxf(&b).unwrap().entities;
    match &e[0] { Geometry::Circle { c, .. } => assert!((c.x - 30.0).abs() < 1e-9, "{:?}", c), g => panic!("{:?}", g) }
    match &e[1] { Geometry::Polyline { pts, .. } => assert!((pts[1].x - 3.0).abs() < 1e-9, "{:?}", pts), g => panic!("{:?}", g) }
}

#[test]
fn bloque_recursivo_no_explota() {
    let mut s = String::from("0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nA\n10\n0\n20\n0\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n1\n");
    for _ in 0..8 { s += "0\nINSERT\n8\n0\n2\nA\n10\n1\n20\n1\n"; }
    s += "0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\n0\n2\na\n10\n0\n20\n0\n0\nENDSEC\n0\nEOF\n";
    let n = con_limite(10, move || cota_core::dxf::read_dxf(s.as_bytes()).unwrap().entities.len());
    assert!(n >= 1, "el nombre del bloque no distingue mayúsculas en AutoCAD");
}

#[test]
fn texto_con_salto_de_linea_no_rompe_el_dxf() {
    let mut p = Project::new("x");
    p.add_entity(Geometry::Text { p: P2::new(1., 2.), h: 2.0, rot: 0.0, text: "NOTA:\nverificar\r\nen obra ≥ 2 m".into() });
    p.add_entity(Geometry::Line { a: P3::new(0., 0., 0.), b: P3::new(5., 5., 0.) });
    let imp = cota_core::dxf::read_dxf(&p.export_dxf(false)).expect("DXF propio ilegible");
    assert_eq!(imp.entities.iter().filter(|g| matches!(g, Geometry::Line { .. })).count(), 1);
    let t: String = imp.entities.iter().filter_map(|g| if let Geometry::Text { text, .. } = g { Some(text.clone()) } else { None }).collect::<Vec<_>>().join(" ");
    assert!(t.contains("verificar") && t.contains("≥ 2 m"), "{:?}", t);
}

#[test]
fn dxf_mutilado_nunca_entra_en_panico() {
    let base = cota_core::sample::sample_project().export_dxf(false);
    let base = base[..base.len().min(60_000)].to_vec();
    con_limite(120, move || {
        let mut r = Rng(7);
        for k in 0..400 {
            let mut b = base.clone();
            b.truncate((r.f() * b.len() as f64) as usize);
            for _ in 0..(k % 12) {
                if b.is_empty() { break; }
                let i = (r.f() * b.len() as f64) as usize;
                b[i] = (r.f() * 256.0) as u8;
            }
            let mut p = Project::new("x");
            let _ = p.import_dxf(&b);
            let _ = p.export_pdf(&[]);
            let _ = p.to_json();
        }
    });
}

// ───────────── LandXML ─────────────

#[test]
fn landxml_en_pies_se_convierte_a_metros() {
    let x = r#"<LandXML><Units><Imperial linearUnit="foot"/></Units><CgPoints><CgPoint name="1">1000 2000 100</CgPoint></CgPoints></LandXML>"#;
    let i = cota_core::landxml::read(x).unwrap();
    assert!((i.points[0].northing - 304.8).abs() < 1e-6, "{:?}", i.points[0]);
    let y = r#"<LandXML><Units><Imperial linearUnit="USSurveyFoot"/></Units><CgPoints><CgPoint name="1">1000 2000 100</CgPoint></CgPoints></LandXML>"#;
    let j = cota_core::landxml::read(y).unwrap();
    assert!((j.points[0].northing - 1000.0 * 1200.0 / 3937.0).abs() < 1e-6);
}

#[test]
fn landxml_eje_que_empieza_en_curva() {
    // cuarto de círculo R = 50 y luego recta: la longitud total es 25π + 100
    let x = r#"<LandXML><Alignments><Alignment name="E" staStart="0"><CoordGeom>
      <Curve rot="cw" radius="50"><Start>0 0</Start><Center>0 50</Center><End>50 50</End></Curve>
      <Line><Start>50 50</Start><End>50 150</End></Line></CoordGeom></Alignment></Alignments></LandXML>"#;
    let i = cota_core::landxml::read(x).unwrap();
    let l = i.alignments[0].0.length();
    let esp = 25.0 * std::f64::consts::PI + 100.0;
    assert!((l - esp).abs() < 0.01, "longitud {} esperada {}", l, esp);
}

#[test]
fn landxml_ida_y_vuelta_del_ejemplo() {
    let p = cota_core::sample::sample_project();
    let mut q = Project::new("y");
    q.import_landxml(&p.export_landxml()).unwrap();
    assert!((p.alignments[0].length() - q.alignments[0].length()).abs() < 1e-3);
    let (a, b) = (p.surfaces[0].tin.stats(), q.surfaces[0].tin.stats());
    assert!((a.area_2d - b.area_2d).abs() < 1.0 && a.triangles == b.triangles, "{} {} / {} {}", a.area_2d, a.triangles, b.area_2d, b.triangles);
    let (x, y) = (&p.pipe_networks[0], &q.pipe_networks[0]);
    for (m, n) in x.pipes.iter().zip(&y.pipes) {
        assert!((m.inv_start - n.inv_start).abs() < 2e-3 && (m.diameter - n.diameter).abs() < 1e-3, "{:?} {:?}", m, n);
    }
}

// ───────────── archivo de proyecto y planos ─────────────

#[test]
fn proyecto_con_un_nan_se_puede_volver_a_abrir() {
    let mut p = cota_core::sample::sample_project();
    p.add_entity(Geometry::Text { p: P2::new(1.0, 1.0), h: f64::NAN, rot: 0.0, text: "x".into() });
    p.add_entity(Geometry::Circle { c: P2::new(f64::INFINITY, 0.0), r: 1.0 });
    let q = Project::from_json(&p.to_json());
    assert!(q.is_ok(), "el archivo guardado no abre: {:?}", q.err());
    assert_eq!(q.unwrap().points.len(), p.points.len());
}

#[test]
fn proyecto_ida_y_vuelta_identico() {
    let p = cota_core::sample::sample_project();
    let q = Project::from_json(&p.to_json()).unwrap();
    assert_eq!(p.to_json(), q.to_json());
    assert_eq!(p.render().len(), q.render().len());
}

#[test]
fn pdf_sin_nan_y_liviano() {
    let mut p = Project::new("x");
    let mut r = Rng(3);
    for _ in 0..30_000 {
        let (x, y) = (r.f() * 400.0, r.f() * 250.0);
        p.add_entity(Geometry::Line { a: P3::new(x, y, 0.0), b: P3::new(x + 3.0, y + 2.0, 0.0) });
    }
    p.entities[5].geom = Geometry::Line { a: P3::new(f64::NAN, 0.0, 0.0), b: P3::new(1.0, 1.0, 0.0) };
    let l = p.create_layout("A1", 1, 1000.0, P2::new(200.0, 125.0));
    let b = p.export_pdf(&[l]);
    assert!(!String::from_utf8_lossy(&b).contains("NaN"), "coordenadas NaN en el PDF");
    assert!(b.len() < 700_000, "el PDF pesa {} KB para 30 000 líneas", b.len() / 1024);
}

#[test]
fn abrir_100_mil_entidades_es_rapido() {
    let mut p = Project::new("x");
    for i in 0..100_000 {
        let x = (i % 1000) as f64;
        p.add_entity(Geometry::Line { a: P3::new(x, (i / 1000) as f64, 0.0), b: P3::new(x + 1.0, 1.0, 0.0) });
    }
    let t = Instant::now();
    let b = p.export_dxf(false);
    let mut q = Project::new("y");
    q.import_dxf(&b).unwrap();
    assert_eq!(q.entities.len(), 100_000);
    assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
}

#[allow(dead_code)]
fn _usa(_: Pi, _: Entity) {}
