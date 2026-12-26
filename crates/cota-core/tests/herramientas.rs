//! Pruebas de las herramientas nuevas. Lo esperado sale de otra fórmula o de fuerza bruta, nunca del mismo código.
use cota_core::alignment::{Alignment, Pi};
use cota_core::cad::Geometry;
use cota_core::geom::*;
use cota_core::surface::Tin;
use cota_core::*;
use std::f64::consts::PI;

struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn eje(r: f64, l1: f64, l2: f64, delta_deg: f64) -> Alignment {
    let o = P2::new(4_880_000.0, 2_070_000.0);
    let d = delta_deg.to_radians();
    let mut a = Alignment::new(1, "E", &[o, o.add(P2::new(400.0, 0.0)), o.add(P2::new(400.0 + 400.0 * d.cos(), 400.0 * d.sin()))], r);
    a.pis[1].spiral_in = l1;
    a.pis[1].spiral_out = l2;
    a
}

/// Integra el rumbo a pasos de 1 mm: si la clotoide está bien, llega al mismo punto y con la misma dirección.
#[test]
fn clotoide_contra_integracion_por_fuerza_bruta() {
    for (r, l1, l2, d) in [(120.0, 40.0, 40.0, 35.0), (80.0, 60.0, 25.0, -70.0), (300.0, 0.0, 90.0, 28.0), (50.0, 30.0, 45.0, 120.0)] {
        let a = eje(r, l1, l2, d);
        let c = a.curve_table()[0].clone();
        let sg = d.signum();
        let (mut p, mut th) = (a.pis[0].p, 0.0f64);
        let ds = 1e-3;
        let n = (a.length() / ds).round() as usize;
        let ds = a.length() / n as f64;
        let k = |s: f64| {
            if s < c.sta_te || s > c.sta_et { 0.0 }
            else if s < c.sta_pc { (s - c.sta_te) / l1 / r }
            else if s <= c.sta_pt { 1.0 / r }
            else { (c.sta_et - s) / l2 / r }
        };
        for i in 0..n {
            let s = (i as f64 + 0.5) * ds;
            let m = th + sg * k(s) * ds / 2.0;
            p = p.add(P2::new(m.cos(), m.sin()).scale(ds));
            th += sg * k(s) * ds;
            if i % 25_000 == 0 {
                let q = a.point_at(s + ds / 2.0, 0.0).unwrap().0;
                assert!(q.dist(p) < 2e-3, "R{r} {l1}/{l2} Δ{d} en {s:.1}: {:?} {:?}", q, p);
            }
        }
        assert!((th.to_degrees() - d).abs() < 1e-3, "giro {} ≠ {d}", th.to_degrees());
        assert!(p.dist(a.pis[2].p) < 3e-3, "no llega al final: {}", p.dist(a.pis[2].p));
    }
}

#[test]
fn abscisa_desplazamiento_en_espiral() {
    let a = eje(90.0, 50.0, 35.0, -65.0);
    let mut r = Rng(9);
    for _ in 0..4000 {
        let (s, o) = (r.f() * a.length(), (r.f() - 0.5) * 60.0);
        let q = a.point_at(s, o).unwrap().0;
        let (s2, o2) = a.station_offset(q).unwrap();
        assert!((s - s2).abs() < 1e-4 && (o - o2).abs() < 1e-4, "{s} {o} → {s2} {o2}");
    }
}

#[test]
fn espirales_que_no_caben_no_rompen_el_eje() {
    let mut r = Rng(77);
    for _ in 0..3000 {
        let mut p = P2::new(1e6, 1e6);
        let mut pis = vec![];
        for _ in 0..(3 + (r.f() * 5.0) as usize) {
            pis.push(Pi { p, radius: r.f() * 300.0, spiral_in: r.f() * 200.0, spiral_out: r.f() * 200.0 });
            p = p.add(P2::new((r.f() - 0.4) * 200.0, (r.f() - 0.5) * 200.0));
        }
        let mut a = Alignment::new(1, "E", &[], 0.0);
        a.pis = pis;
        let e = a.elements();
        for w in e.windows(2) {
            assert!(w[0].end().dist(w[1].start()) < 1e-4, "salto de {}", w[0].end().dist(w[1].start()));
            assert!((w[0].sta() + w[0].len() - w[1].sta()).abs() < 1e-9);
        }
        for x in &e {
            assert!(x.len().is_finite() && x.eval(x.len()).0.dist(x.end()) < 1e-4, "{:?} → {:?}", x, x.eval(x.len()));
        }
        let largo: f64 = a.pis.windows(2).map(|w| w[0].p.dist(w[1].p)).sum();
        assert!(a.length() <= largo + 1e-6);
    }
}

#[test]
fn landxml_conserva_espirales_y_curvas_grandes() {
    let mut p = Project::new("x");
    let id = p.create_alignment("E", &[P2::new(0., 0.), P2::new(300., 0.), P2::new(500., 300.), P2::new(900., 200.)], 100.0);
    let a = p.alignments.iter_mut().find(|a| a.id == id).unwrap();
    (a.pis[1].spiral_in, a.pis[1].spiral_out, a.pis[2].spiral_in) = (40.0, 55.0, 30.0);
    let mut q = Project::new("y");
    q.import_landxml(&p.export_landxml()).unwrap();
    let (a, b) = (&p.alignments[0], &q.alignments[0]);
    assert!((a.length() - b.length()).abs() < 5e-3, "{} {}", a.length(), b.length());
    for k in 0..200 {
        let s = a.length() * k as f64 / 200.0;
        assert!(a.point_at(s, 0.0).unwrap().0.dist(b.point_at(s, 0.0).unwrap().0) < 5e-3, "en {s}");
    }
    // glorieta: curva de 300° centrada en (0,0), R = 20
    let e = |g: f64| format!("{:.6} {:.6}", 20.0 * g.to_radians().sin(), 20.0 * g.to_radians().cos());
    let x = format!(r#"<LandXML><Alignments><Alignment name="G"><CoordGeom><Curve rot="ccw" radius="20"><Start>{}</Start><Center>0 0</Center><End>{}</End></Curve></CoordGeom></Alignment></Alignments></LandXML>"#, e(0.0), e(300.0));
    let g = &cota_core::landxml::read(&x).unwrap().alignments[0].0;
    assert!((g.length() - 20.0 * 300f64.to_radians()).abs() < 1e-3, "{}", g.length());
    for k in 0..=50 {
        assert!((g.point_at(g.length() * k as f64 / 50.0, 0.0).unwrap().0.len() - 20.0).abs() < 1e-3);
    }
}

fn terreno(f: impl Fn(f64, f64) -> f64, n: usize, paso: f64) -> Tin {
    let mut v = vec![];
    for i in 0..=n {
        for j in 0..=n {
            let (x, y) = (i as f64 * paso, j as f64 * paso);
            v.push(P3::new(x, y, f(x, y)));
        }
    }
    Tin::build(&v, &[], None, 0.0).0
}

/// Terreno plano: el volumen es el de un tronco con esquinas de cono, V = A·h + P·H·h²/2 + π·H²·h³/3.
#[test]
fn explanacion_en_terreno_plano_da_la_formula_exacta() {
    let t = terreno(|_, _| 100.0, 20, 10.0);
    let pad = [P2::new(80., 80.), P2::new(120., 80.), P2::new(120., 110.), P2::new(80., 110.)];
    for (z, h, s) in [(96.0, 4.0, 1.0), (103.0, 3.0, 1.5)] {
        let g = grading::build(&pad, z, 1.0, 1.5, 60.0, &t).unwrap();
        let v = 1200.0 * h + 140.0 * s * h * h / 2.0 + PI * s * s * h * h * h / 3.0;
        let got = if z < 100.0 { g.volume.cut } else { g.volume.fill };
        assert!((got - v).abs() / v < 0.003, "h {h}: {got} esperado {v}");
        assert!(g.volume.cut.min(g.volume.fill) < 1e-6);
    }
}

/// Terreno ondulado y plataforma en L: se compara con una malla de 10 cm de clamp(terreno, relleno, corte).
#[test]
fn explanacion_en_l_contra_malla_fina() {
    let f = |x: f64, y: f64| 100.0 + 0.05 * (x - 100.0) + 1.5 * (y / 23.0).sin();
    let t = terreno(f, 40, 5.0);
    let pad = [P2::new(70., 70.), P2::new(130., 70.), P2::new(130., 95.), P2::new(95., 95.), P2::new(95., 130.), P2::new(70., 130.)];
    let g = grading::build(&pad, 100.5, 1.0, 2.0, 50.0, &t).unwrap();
    let (mut c, mut r) = (0.0, 0.0);
    let d = 0.1;
    for i in 0..1200 {
        for j in 0..1200 {
            let p = P2::new(40.0 + (i as f64 + 0.5) * d, 40.0 + (j as f64 + 0.5) * d);
            let z = t.elevation_at(p).unwrap();
            let e = if point_in_polygon(p, &pad) { 0.0 } else { (0..6).map(|k| point_seg_dist(p, pad[k], pad[(k + 1) % 6]).0).fold(f64::INFINITY, f64::min) };
            let w = z.clamp(100.5 - e / 2.0, 100.5 + e / 1.0);
            c += (z - w).max(0.0) * d * d;
            r += (w - z).max(0.0) * d * d;
        }
    }
    assert!((g.volume.cut - c).abs() / c < 0.01 && (g.volume.fill - r).abs() / r < 0.01, "corte {} vs {c}; relleno {} vs {r}", g.volume.cut, g.volume.fill);
    let z = grading::balance(&pad, 1.0, 2.0, 50.0, 1.0, &t).unwrap();
    let b = grading::build(&pad, z, 1.0, 2.0, 50.0, &t).unwrap();
    assert!((b.volume.cut - b.volume.fill).abs() < 1.0, "{} {}", b.volume.cut, b.volume.fill);
}

/// Valle en V con eje inclinado: la cuenca de un punto del cauce es todo lo que está aguas arriba.
#[test]
fn cuenca_de_un_valle() {
    let t = terreno(|x, y| 100.0 + 0.3 * (x - 100.0).abs() + 0.05 * y, 40, 5.0);
    let c = cuenca::catchment(&t, P2::new(100.0, 60.0), 200).unwrap();
    // el agua baja con pendiente (0.3, 0.05): a distancia d del cauce solo llega lo que está d/6 más arriba
    let esp = 200.0 * 140.0 - 2.0 * (100.0 * 100.0 / 2.0) * (0.05 / 0.3);
    assert!((c.area - esp).abs() / esp < 0.02, "{} esperado {esp}", c.area);
    assert!(c.open, "la cuenca llega al borde de la superficie y debe avisarlo");
    assert!((polygon_area(&c.ring).abs() - c.area).abs() < c.area * 0.02);
    // un hoyo en medio no debe cortar la cuenca
    let t2 = terreno(|x, y| 100.0 + 0.3 * (x - 100.0).abs() + 0.05 * y - if (x - 100.0).hypot(y - 120.0) < 9.0 { 4.0 } else { 0.0 }, 40, 5.0);
    let c2 = cuenca::catchment(&t2, P2::new(100.0, 60.0), 200).unwrap();
    assert!((c2.area - c.area).abs() / c.area < 0.05, "con hoyo {} sin hoyo {}", c2.area, c.area);
}

#[test]
fn dividir_lote_por_area_y_linderos() {
    let o = P2::new(4_880_123.45, 2_069_876.54);
    let l: Vec<P2> = [(0., 0.), (52.3, 4.1), (60.8, 37.9), (31.0, 49.5), (-6.2, 40.0)].iter().map(|p| o.add(P2::new(p.0, p.1))).collect();
    let tot = polygon_area(&l).abs();
    for a in [200.0, 777.77, tot - 50.0] {
        let (x, y) = parcels::split_by_area(&l, P2::new(1.0, 0.3), l[0], a).unwrap();
        assert!((polygon_area(&x).abs() - a).abs() < 1e-3, "{}", polygon_area(&x));
        assert!((polygon_area(&x).abs() + polygon_area(&y).abs() - tot).abs() < 1e-3);
    }
    assert!(parcels::split_by_area(&l, P2::new(1.0, 0.0), l[0], tot + 1.0).is_err());
    // recorrer los rumbos y distancias del cuadro debe cerrar el lote
    let b = parcels::boundaries(&l);
    let mut p = b[0].p;
    for x in &b {
        let az = cota_core::survey::parse_azimuth(&x.bearing).unwrap_or_else(|| panic!("rumbo ilegible {}", x.bearing)).to_radians();
        p = p.add(P2::new(az.sin(), az.cos()).scale(x.dist));
    }
    assert!(p.dist(b[0].p) < 0.002, "no cierra: {}", p.dist(b[0].p));
    assert_eq!(parcels::area_text(10_000.0), "1 ha + 0.00 m²");
    assert_eq!(parcels::area_text(9_999.999), "1 ha + 0.00 m²");
}

#[test]
fn sombreado_cubre_el_area_y_respeta_islas() {
    let c = |x0: f64, y0: f64, s: f64| vec![P2::new(x0, y0), P2::new(x0 + s, y0), P2::new(x0 + s, y0 + s), P2::new(x0, y0 + s)];
    let o = 4_880_000.0;
    let l = vec![c(o, o, 100.0), c(o + 20.0, o + 20.0, 40.0), c(o + 30.0, o + 30.0, 10.0)];
    let esp = 10_000.0 - 1_600.0 + 100.0;
    let a: f64 = cad::fill_triangles(&l).iter().map(|t| polygon_area(t).abs()).sum();
    assert!((a - esp).abs() < 1e-3, "{a}");
    for ang in [0.0, PI / 4.0, 1.1] {
        let s = 0.5;
        let a: f64 = cad::hatch_lines(&l, ang, s).iter().map(|(p, q)| p.dist(*q) * s).sum();
        assert!((a - esp).abs() / esp < 0.01, "ángulo {ang}: {a}");
    }
}

#[test]
fn peralte_en_corredor() {
    let mut p = sample::sample_project();
    let cid = p.corridors[0].id;
    let aid = p.corridors[0].alignment_id;
    let al = p.alignment(aid).unwrap().clone();
    let se = peralte::Superelevation::compute(&al, 0.02, 3.5);
    assert!(!se.curves.is_empty());
    p.corridors[0].superelevation = Some(se.clone());
    p.rebuild_corridor(cid);
    let c = se.curves.iter().find(|c| c.e > 0.02).expect("alguna curva con peralte");
    let mid = 0.5 * (c.full_in + c.full_out);
    let sec = p.corridors[0].sections.iter().min_by(|a, b| (a.station - mid).abs().total_cmp(&(b.station - mid).abs())).unwrap();
    assert!((sec.station - mid).abs() < 6.0);
    let z = |code: &str| sec.pts.iter().find(|q| q.code == code).unwrap();
    let (eje, izq, der) = (z("EJE"), z("BCI"), z("BCD"));
    // en plena curva los tres puntos son colineales: borde exterior arriba e interior abajo
    let (sl, sr) = ((izq.z - eje.z) / izq.off.abs(), (der.z - eje.z) / der.off.abs());
    assert!((sl + sr).abs() < 1e-9 && ((sl.abs() - c.e).abs() < 1e-9), "{sl} {sr} e {}", c.e);
    assert!((sr > 0.0) == (c.rot > 0.0), "el lado alto debe ser el exterior de la curva");
    // sin saltos: ninguna rampa supera la que declara la tabla
    let d = se.diagram();
    for v in &d {
        for w in v.windows(2) {
            assert!(w[1].0 >= w[0].0 - 1e-9);
        }
    }
    for k in 0..2000 {
        let s = al.length() * k as f64 / 2000.0;
        let (a, b) = (se.slopes(s), se.slopes(s + 0.01));
        assert!((a.0 - b.0).abs() < 2e-4 && (a.1 - b.1).abs() < 2e-4, "salto de peralte en {s}: {:?} {:?}", a, b);
    }
}

#[test]
fn hojas_planta_perfil_cubren_todo_el_eje() {
    let mut p = sample::sample_project();
    let aid = p.alignments[0].id;
    if !p.profile_views.iter().any(|v| v.alignment_id == aid) {
        p.create_profile_view(aid, P2::new(0.0, 0.0));
    }
    let al = p.alignment(aid).unwrap().clone();
    let pv = p.profile_views.iter().find(|v| v.alignment_id == aid).unwrap().clone();
    let ids = p.create_plan_profile_sheets(aid, 3, 500.0, 10.0).unwrap().0;
    assert!(ids.len() >= 2);
    let sheets: Vec<_> = p.layouts.iter().filter(|l| ids.contains(&l.id)).cloned().collect();
    for k in 0..=300 {
        let s = al.start_station + al.length() * k as f64 / 300.0;
        let q = al.point_at(s, 0.0).unwrap().0;
        let ok = sheets.iter().any(|l| {
            let v = &l.paper_space.as_ref().unwrap().viewports;
            let (a, b) = (v[0].to_paper(q), v[1].to_paper(P2::new(pv.origin.x + s - al.start_station, v[1].view_center.y)));
            // la planta y el perfil de la misma hoja muestran la misma abscisa
            (a.x - v[0].center.x).abs() <= v[0].w / 2.0 && (a.y - v[0].center.y).abs() <= v[0].h / 2.0 && (b.x - v[1].center.x).abs() <= v[1].w / 2.0
        });
        assert!(ok, "la abscisa {s} no sale en ninguna hoja");
    }
    let n = p.layouts.len();
    p.create_plan_profile_sheets(aid, 3, 500.0, 10.0).unwrap();
    assert_eq!(p.layouts.len(), n, "regenerar no debe duplicar hojas");
    assert!(p.export_pdf(&ids).starts_with(b"%PDF"));
}

#[test]
fn arco_por_tres_puntos_en_magna() {
    let o = P2::new(4_880_123.456, 2_069_876.543);
    let mut r = Rng(3);
    for _ in 0..2000 {
        let (rad, a, b, c) = (1.0 + r.f() * 500.0, r.f() * 6.28, r.f() * 6.28, r.f() * 6.28);
        let p = |t: f64| o.add(P2::new(t.cos(), t.sin()).scale(rad));
        let (p1, p2, p3) = (p(a), p(b), p(c));
        if p1.dist(p2) < 0.3 || p2.dist(p3) < 0.3 || p1.dist(p3) < 0.3 { continue; }
        let Some(Geometry::Arc { c, r: rr, a0, a1 }) = edit::arc_3p(p1, p2, p3) else { panic!() };
        assert!(c.dist(o) < 1e-3 && (rr - rad).abs() < 1e-3, "{} {}", c.dist(o), rr - rad);
        // pasa por el punto intermedio
        let t = (p2.y - c.y).atan2(p2.x - c.x);
        assert!((t - a0).rem_euclid(2.0 * PI) <= a1 - a0 + 1e-6);
    }
}

#[test]
fn una_cota_se_dibuja_una_sola_vez() {
    // tipo 160 y alineación 5: antes se leían como 160 × 5 copias
    let s = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\n*D1\n10\n0\n20\n0\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n5\n21\n0\n0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nDIMENSION\n8\n0\n2\n*D1\n70\n160\n71\n5\n0\nENDSEC\n0\nEOF\n";
    assert_eq!(dxf::read_dxf(s.as_bytes()).unwrap().entities.len(), 1);
}
