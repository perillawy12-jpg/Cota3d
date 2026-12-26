//! Vuelca a JSON lo que Cota 3D entiende de un DXF; con `--sample` escribe el DXF del proyecto de ejemplo.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "--sample" {
        let mut p = cota_core::sample::sample_project();
        use cota_core::{cad::Geometry, geom::P2};
        p.ensure_layer("Raro/capa*?", 3);
        p.add_entity(Geometry::Text { p: P2::new(0., 0.), h: 2., rot: 0.3, text: "ñandú ≥ 2 m²\nsegunda".into() });
        p.add_entity(Geometry::Hatch { loops: vec![vec![P2::new(0., 0.), P2::new(10., 0.), P2::new(10., 10.), P2::new(0., 10.)]], solid: false, angle: 0.7, spacing: 1.0, cross: true });
        p.entities.last_mut().unwrap().layer = "Raro/capa*?".into();
        std::fs::write(&a[2], p.export_dxf(true)).unwrap();
        return;
    }
    let mut p = cota_core::Project::new("x");
    let msg = p.import_dxf(&std::fs::read(&a[1]).unwrap()).unwrap();
    eprintln!("{msg}");
    println!("{}", serde_json::to_string(&(&p.entities, &p.layers)).unwrap());
}
