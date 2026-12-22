fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let pat = std::env::args().nth(2).unwrap();
    let imp = cota_core::dxf::read_dxf(&b).unwrap();
    let mut n = 0;
    for (g, (l, _)) in imp.entities.iter().zip(imp.entity_layers.iter()) {
        if let cota_core::cad::Geometry::Text { p, h, rot, text } = g {
            if text.contains(&pat) && n < 12 {
                println!("{:?} h={:.3} rot={:.1} capa={} '{}'", (p.x.round(), p.y.round()), h, rot.to_degrees(), l, text);
                n += 1;
            }
        }
    }
}
