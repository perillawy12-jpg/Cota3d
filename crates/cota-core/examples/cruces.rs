//! Escribe un .cota con una intersección, una glorieta, etiquetas y una imagen, y su PDF.
use cota_core::geom::P2;
use cota_core::junction::Kind;
use cota_core::labels::Target;
use cota_core::profile::Pvi;
fn main() {
    let mut p = cota_core::Project::new("cruces");
    let o = P2::new(4_880_400.0, 2_070_300.0);
    let mut ax = |n: &str, v: &[(f64, f64)], z: f64| {
        let pts: Vec<P2> = v.iter().map(|q| o.add(P2::new(q.0, q.1))).collect();
        let id = p.create_alignment(n, &pts, 80.0);
        let l = p.alignment(id).unwrap().length();
        p.create_layout_profile(id, "R", vec![Pvi { station: 0.0, elevation: z, curve_length: 0.0 }, Pvi { station: l, elevation: z + 1.0, curve_length: 0.0 }]);
        id
    };
    let a = ax("Avenida", &[(-150.0, 0.0), (0.0, 0.0), (170.0, 30.0)], 2560.0);
    let b = ax("Calle 10", &[(-60.0, -80.0), (-50.0, 80.0)], 2560.3);
    let c = ax("Calle 12", &[(100.0, -80.0), (95.0, 100.0)], 2560.6);
    println!("{}", p.create_junction("", Kind::Cross { a, b, half_a: 5.0, half_b: 3.5, radius: 9.0 }, 0.02, None).unwrap().1);
    let ct = cota_core::junction::crossing(p.alignment(a).unwrap(), p.alignment(c).unwrap(), 5.0, None).unwrap().2;
    println!("{}", p.create_junction("", Kind::Round { center: ct, legs: vec![a, c], diameter: 40.0, ring: 7.0, apron: 1.5, half: 3.6, entry: 15.0, exit: 18.0, splitter: 12.0 }, 0.02, None).unwrap().1);
    p.add_tag(Target::Station { alignment: a }, o.add(P2::new(-100.0, 8.0)), o.add(P2::new(-110.0, 30.0))).unwrap();
    if let Some(i) = std::env::args().nth(1) {
        let r = cota_core::raster::load(&i).unwrap();
        let (q, u, v) = cota_core::raster::world_file(std::path::Path::new(&i), r.full).unwrap();
        p.add_entity(cota_core::cad::Geometry::Image { path: i, p: o.add(P2::new(-100.0, -60.0)), u, v });
        println!("{q:?}");
    }
    let l = p.create_layout("Plano", 3, 1000.0, o);
    std::fs::write("/tmp/cruces.pdf", p.export_pdf(&[l])).unwrap();
    std::fs::write("/tmp/cruces.cota", p.to_json()).unwrap();
}
