fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let t = std::time::Instant::now();
    let imp = cota_core::dxf::read_dxf(&b).unwrap();
    let mut c: std::collections::BTreeMap<&str, usize> = Default::default();
    for e in &imp.entities { *c.entry(e.type_name()).or_insert(0) += 1; }
    println!("{:?} en {:?}; bloques expandidos {}; proxies {}; omitidas {:?}; capas {}", c, t.elapsed(), imp.blocks_expanded, imp.proxies, imp.skipped, imp.layers.len());
    let mut p = cota_core::Project::new("dxf");
    p.import_dxf(&b).unwrap();
    let ext = p.extents();
    println!("extensión {:.1} x {:.1}", ext.width(), ext.height());
    let lid = p.create_layout("Prueba", 1, 500.0, ext.center());
    let scale = (ext.width() / 0.6).max(ext.height() / 0.5);
    p.layouts[0].scale = scale.max(100.0);
    std::fs::write("/tmp/dxftest/prueba.pdf", p.export_pdf(&[lid])).unwrap();
}
