//! Comparación con programas ajenos (EPANET, SciPy, laspy). Los resultados esperados los genera
//! replica/oraculos.py; aquí no hay ningún valor calculado por Cota 3D.
use cota_core::alignment::Alignment;
use cota_core::cloud;
use cota_core::geom::{P2, P3};
use cota_core::pipes::{FittingKind, PressureNetwork, PressureNode, PressurePipe};
use cota_core::surface::Tin;
use serde_json::Value;

fn datos(n: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/datos/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn json(n: &str) -> Value {
    serde_json::from_slice(&datos(n)).unwrap()
}
fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or_else(|| panic!("falta {k}"))
}

#[test]
fn presiones_y_caudales_como_epanet() {
    let mut worst = (0.0f64, 0.0f64);
    for (k, n) in json("epanet.json").as_array().unwrap().iter().enumerate() {
        let mut net = PressureNetwork::new(1, "x");
        for a in n["nodes"].as_array().unwrap() {
            let src = f(a, "src");
            net.nodes.push(PressureNode { id: f(a, "id") as u64, name: format!("N{}", f(a, "id")), kind: if src > 0.0 { FittingKind::Source } else { FittingKind::Elbow }, p: P2::new(f(a, "x"), f(a, "y")), ground: 100.0, demand: if src > 0.0 { 0.0 } else { f(a, "q") }, head: src });
        }
        for t in n["pipes"].as_array().unwrap() {
            net.pipes.push(PressurePipe { id: f(t, "id") as u64, name: "T".into(), from: f(t, "a") as u64, to: f(t, "b") as u64, diameter: f(t, "d"), material: "PVC".into(), hazen_c: f(t, "c") });
        }
        let r = net.analyze();
        let heads: Vec<f64> = n["nodes"].as_array().unwrap().iter().map(|a| f(a, "h")).collect();
        let top = heads.iter().copied().fold(f64::MIN, f64::max);
        for a in n["nodes"].as_array().unwrap() {
            let id = f(a, "id") as u64;
            let h = r.node_pressure.iter().find(|x| x.0 == id).unwrap_or_else(|| panic!("red {k}: sin presión en {id}")).1;
            // diferencia respecto a la pérdida total acumulada hasta ese nudo
            let e = (h - f(a, "h")).abs();
            worst.0 = worst.0.max(e);
            assert!(e <= 0.005 + 0.002 * (top - f(a, "h")), "red {k}, nudo {id}: cota piezométrica {h:.4}, EPANET {:.4}", f(a, "h"));
        }
        let qmax = n["pipes"].as_array().unwrap().iter().map(|t| f(t, "q").abs()).fold(0.0, f64::max);
        for t in n["pipes"].as_array().unwrap() {
            let id = f(t, "id") as u64;
            let q = r.pipe_flows.iter().find(|x| x.0 == id).unwrap().1;
            let e = (q - f(t, "q")).abs();
            worst.1 = worst.1.max(e);
            assert!(e <= 0.002 * qmax + 0.002, "red {k}, tubo {id}: {q:.4} L/s, EPANET {:.4}", f(t, "q"));
        }
    }
    println!("mayor diferencia: {:.4} m y {:.4} L/s", worst.0, worst.1);
}

#[test]
fn terrenos_como_scipy() {
    for (k, t) in json("terrenos.json").as_array().unwrap().iter().enumerate() {
        let p: Vec<P3> = t["p"].as_array().unwrap().iter().map(|v| P3::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap())).collect();
        let (tin, _) = Tin::build(&p, &[], None, 0.0);
        let v = tin.volume_vs_elevation(2490.0);
        let vol = v.cut - v.fill;
        assert!((vol.abs() - f(t, "vol")).abs() < 1e-6 * f(t, "vol"), "terreno {k}: volumen {vol} y SciPy {}", f(t, "vol"));
        assert!((v.area - f(t, "area")).abs() < 1e-6 * f(t, "area"), "terreno {k}: área {}", v.area);
        for q in t["q"].as_array().unwrap() {
            let z = tin.elevation_at(P2::new(q[0].as_f64().unwrap(), q[1].as_f64().unwrap())).unwrap_or_else(|| panic!("terreno {k}: sin cota dentro"));
            assert!((z - q[2].as_f64().unwrap()).abs() < 1e-6, "terreno {k}: {z} y SciPy {}", q[2]);
        }
        let l: f64 = tin.contours(2.5, 5).iter().filter(|c| (c.elevation - 2502.5).abs() < 1e-9).map(|c| {
            let mut l: f64 = c.pts.windows(2).map(|w| w[0].dist(w[1])).sum();
            if c.closed && c.pts[0].dist(c.pts[c.pts.len() - 1]) > 1e-9 {
                l += c.pts[0].dist(c.pts[c.pts.len() - 1]);
            }
            l
        }).sum();
        assert!((l - f(t, "curva")).abs() < 1e-5 * f(t, "curva").max(1.0), "terreno {k}: curva 2502.5 mide {l} y debía medir {}", f(t, "curva"));
    }
}

#[test]
fn clotoides_como_fresnel() {
    for c in json("clotoides.json").as_array().unwrap() {
        let (r, l) = (f(c, "R"), f(c, "L"));
        // PI con 120° de giro para que las dos espirales quepan completas
        let mut a = Alignment::new(1, "x", &[P2::new(0.0, 0.0), P2::new(5000.0, 0.0), P2::new(5000.0 - 2500.0, 4330.0)], r);
        (a.pis[1].spiral_in, a.pis[1].spiral_out) = (l, l);
        let row = &a.curve_table()[0];
        assert!((row.spiral_in - l).abs() < 1e-9, "la espiral se acortó sin necesidad: {} y {l}", row.spiral_in);
        let (te, _) = a.point_at(row.sta_te, 0.0).unwrap();
        let (sc, _) = a.point_at(row.sta_te + l, 0.0).unwrap();
        let (x, y) = (sc.x - te.x, sc.y - te.y);
        assert!((x - f(c, "x")).abs() < 1e-6 && (y - f(c, "y")).abs() < 1e-6, "R={r:.1} L={l:.1}: ({x}, {y}) y Fresnel ({}, {})", f(c, "x"), f(c, "y"));
    }
}

#[test]
fn tirante_normal_como_scipy() {
    for c in json("manning.json").as_array().unwrap() {
        let (d, s, n, q) = (f(c, "d"), f(c, "s"), f(c, "n"), f(c, "q"));
        let y = cota_core::pipes::depth_for_flow(d, n, s, q).unwrap_or_else(|| panic!("sin solución para d={d} s={s} q={q}"));
        assert!((y - f(c, "y")).abs() < 1e-5, "d={d} s={s}: y/D {y} y SciPy {}", f(c, "y"));
        let (a, p) = cota_core::pipes::circ_section(d, y * d);
        assert!((q / a - f(c, "v")).abs() < 1e-4 * f(c, "v"), "d={d} s={s} q={q}: velocidad {} y SciPy {} con y/D {y}", q / a, f(c, "v"));
        assert!((9810.0 * p * s - f(c, "tau")).abs() < 1e-3 * f(c, "tau"), "esfuerzo {} y {}", 9810.0 * p * s, f(c, "tau"));
    }
}

#[test]
fn nubes_como_laspy() {
    let j = json("nube.json");
    let want: Vec<&Value> = j["p"].as_array().unwrap().iter().collect();
    for (file, rgb, class) in [("nube_f0.las", false, true), ("nube_f7.las", true, true), ("nube_f2.laz", true, true), ("nube_f7.laz", true, true)] {
        let d = cloud::read_las(&datos(file), usize::MAX).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!((d.pts.len(), d.total), (3000, 3000), "{file}");
        for (i, w) in want.iter().enumerate() {
            let k = i * 7;
            let g = |j: usize| w[j].as_f64().unwrap();
            assert!(d.at(k).dist(P3::new(g(0), g(1), g(2))) < 1.2e-3, "{file}: punto {k} en {:?} y es {w}", d.at(k));
            if class {
                assert_eq!(d.class[k] as f64, g(3), "{file}: clase del punto {k}");
            }
            if rgb {
                assert_eq!([d.rgb[k][0] as f64, d.rgb[k][1] as f64, d.rgb[k][2] as f64], [g(4), g(5), g(6)], "{file}: color");
            }
        }
    }
    // aclarada: conserva la extensión y no pasa del tope
    let d = cloud::read_las(&datos("nube_f6.laz"), 5000).unwrap();
    assert!(d.pts.len() <= 5000 && d.pts.len() > 4000 && d.total == 60000);
    assert!(d.hi.x - d.lo.x > 199.0 && d.hi.y - d.lo.y > 149.0);
}

fn suelo(x: f64, y: f64) -> f64 {
    2560.0 + 0.06 * x + 4.0 * (x / 35.0).sin() + 3.0 * (y / 28.0).cos()
}

#[test]
fn el_terreno_sale_sin_casas_ni_arboles() {
    // la misma nube sin clasificar en LAS y LAZ: 18 construcciones y 90 árboles encima del terreno
    for file in ["nube_f3.las", "nube_f6.laz"] {
        let d = cloud::read_las(&datos(file), usize::MAX).unwrap();
        assert!(!d.has_ground(), "{file} debía venir sin clasificar");
        let g = d.ground(1.0, 0.5, 20.0);
        let e: Vec<f64> = g.iter().map(|p| p.z - suelo(p.x - 4_880_000.0, p.y - 2_070_000.0)).collect();
        let bad = e.iter().filter(|e| e.abs() > 0.5).count();
        // 30 000 celdas con 2 puntos en promedio: un 13 % queda vacío y otro 7 % bajo las construcciones
        assert!(g.len() > 22_500, "{file}: solo quedaron {} puntos", g.len());
        assert!(bad * 200 < g.len(), "{file}: {bad} de {} puntos no son terreno", g.len());
        let mut p = cota_core::Project::new("x");
        let id = p.add_cloud("n", file, d);
        let (sid, _) = p.surface_from_cloud(id, "T", 1.0, 0.5, 20.0).unwrap();
        let t = &p.surface(sid).unwrap().tin;
        let mut sum = 0.0;
        let mut n = 0;
        for i in 5..195 {
            for j in 5..145 {
                let (x, y) = (i as f64, j as f64);
                if let Some(z) = t.elevation_at(P2::new(4_880_000.0 + x, 2_070_000.0 + y)) {
                    sum += (z - suelo(x, y)).powi(2);
                    n += 1;
                }
            }
        }
        let rms = (sum / n as f64).sqrt();
        assert!(n > 26_000 && rms < 0.25, "{file}: error medio {rms:.3} m en {n} puntos");
    }
}

#[test]
fn nubes_danadas_dan_error_sin_caerse() {
    for file in ["nube_f0.las", "nube_f2.laz", "nube_f7.laz"] {
        let b = datos(file);
        for cut in [0, 3, 50, 100, 226, 300, 400, b.len() / 2, b.len() - 1] {
            let c = b[..cut.min(b.len())].to_vec();
            let r = std::panic::catch_unwind(|| cloud::read_las(&c, 1000).map(|d| d.pts.len()));
            assert!(r.is_ok(), "{file} cortado en {cut} hizo caer el lector");
        }
        let mut s = 99u64;
        for _ in 0..300 {
            let mut c = b.clone();
            for _ in 0..4 {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let at = (s >> 33) as usize % 500.min(c.len());
                c[at] = (s >> 20) as u8;
            }
            let r = std::panic::catch_unwind(|| cloud::read_las(&c, 1000).map(|d| d.pts.len()));
            assert!(r.is_ok(), "{file}: un encabezado dañado hizo caer el lector");
        }
    }
    let d = cloud::read_xyz("// x y z\n1234.5 2345.6 12.1 255 0 10\n1235,5 malo\n1236.5 2347.6 13.1 0 255 10\n", 100).unwrap();
    assert_eq!((d.pts.len(), d.rgb[0]), (2, [255, 0, 10]));
    let d = cloud::read_xyz("1234,5;2345,6;12,1\n1236,5;2347,6;13,1\n", 100).unwrap();
    assert!((d.at(1).z - 13.1).abs() < 1e-5 && (d.at(1).x - 1236.5).abs() < 1e-4);
}

#[test]
fn coordenadas_como_proj() {
    use cota_core::crs::*;
    for v in json("proyecciones.json").as_array().unwrap() {
        let g = |i: usize| v[i].as_f64().unwrap();
        let t = Tm::epsg(g(0) as u32).unwrap();
        let p = t.forward(g(1), g(2));
        assert!(p.dist(P2::new(g(3), g(4))) < 1e-3, "EPSG {}: {p:?} y PROJ da {} {}", g(0), g(3), g(4));
        let (lon, lat) = t.inverse(P2::new(g(3), g(4)));
        assert!((lon - g(1)).abs() < 1e-8 && (lat - g(2)).abs() < 1e-8, "EPSG {}: {lon} {lat} y era {} {}", g(0), g(1), g(2));
    }
    // mosaicos: el de Bogotá (4.598, -74.076) en el nivel 12 es x=1205, y=1995
    let (x, y) = to_world(-74.076, 4.598);
    assert_eq!(((x * 4096.0) as u32, (y * 4096.0) as u32), (1205, 1995));
    let (lon, lat) = from_world(x, y);
    assert!((lon + 74.076).abs() < 1e-12 && (lat - 4.598).abs() < 1e-12);
    // un dibujo local girado 30° y en milímetros
    let l = Crs::local(Local { lon: -72.4, lat: 5.33, at: P2::new(1000.0, 500.0), north: 0.5, scale: 0.001 });
    let q = P2::new(250_000.0, -90_000.0);
    let (a, b) = l.to_lonlat(q);
    assert!(l.from_lonlat(a, b).dist(q) < 1e-3);
}

#[test]
fn reconoce_el_sistema_de_un_dwg() {
    use cota_core::crs::*;
    use cota_core::geom::BBox;
    for (t, e) in [
        ("<ProjectedCoordinateSystem id=\"MAGNA-SIRGAS.ColombiaBogota\">", 3116),
        ("<Alias id=\"3117\" type=\"CoordinateSystem\">", 3117),
        ("MAGNA-SIRGAS / Colombia East Central zone", 3117),
        ("PROJCS[\"MAGNA-SIRGAS / Colombia West zone\"", 3115),
        ("MAGNA_Colombia_Oeste_Oeste", 3114),
        ("MAGNA-SIRGAS 2018 / Origen-Nacional", 9377),
        ("<ProjectedCoordinateSystem id=\"UTM84-18N\">", 32618),
        ("WGS 84 / UTM zone 19S", 32719),
    ] {
        assert_eq!(recognise(t), Some(e), "{t}");
    }
    assert_eq!(recognise("NAD83 / Texas"), None);
    let b = |x: f64, y: f64| BBox { min: P2::new(x, y), max: P2::new(x + 500.0, y + 500.0) };
    assert_eq!(plausible(&b(4_880_000.0, 2_070_000.0)), vec![9377]);
    let v = plausible(&b(1_005_000.0, 1_002_000.0));
    assert!(v.contains(&3116) && v.contains(&3117) && !v.contains(&9377), "{v:?}");
    assert!(plausible(&b(0.0, 0.0)).is_empty(), "{:?}", plausible(&b(0.0, 0.0)));
}
