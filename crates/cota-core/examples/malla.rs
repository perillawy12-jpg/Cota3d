use cota_core::cad::Geometry;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let imp = cota_core::dxf::read_dxf_with(&std::fs::read(&a[1]).unwrap(), true).unwrap();
    for (g, (l, _)) in imp.entities.iter().zip(&imp.entity_layers).filter(|x| x.1 .0 == a[2]) {
        if let Geometry::Mesh { v, faces } = g {
            println!("{l}: {} vértices, caras {:?}", v.len(), faces);
            v.iter().for_each(|p| println!("  {:.2} {:.2} {:.2}", p.x - v[0].x, p.y - v[0].y, p.z - v[0].z));
        }
    }
    println!("omitidas {:?} curvas {}", imp.skipped, imp.curved_faces);
}
