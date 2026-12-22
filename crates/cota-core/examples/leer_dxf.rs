fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let out = std::env::args().nth(2).unwrap_or("/tmp/dxftest/prueba.pdf".into());
    let t = std::time::Instant::now();
    let imp = cota_core::dxf::read_dxf(&b).unwrap();
    let mut c: std::collections::BTreeMap<&str, usize> = Default::default();
    for e in &imp.entities {
        *c.entry(e.type_name()).or_insert(0) += 1;
    }
    println!("{:?} en {:?}; bloques expandidos {}; proxies {}; omitidas {:?}; capas {}", c, t.elapsed(), imp.blocks_expanded, imp.proxies, imp.skipped, imp.layers.len());
    println!("capas de etiquetas {:?} escala {}", imp.label_layers, imp.label_scale);
    for l in &imp.layouts {
        println!("presentación '{}' hoja {:?}-{:?}: {} entidades, ventanas {:?}", l.name, l.sheet_min, l.sheet_max, l.entities.len(), l.viewports.iter().map(|v| (v.center, v.w, v.h, v.view_center, v.scale_den().round(), v.twist.to_degrees().round())).collect::<Vec<_>>());
    }
    let mut p = cota_core::Project::new("dxf");
    println!("{}", p.import_dxf(&b).unwrap());
    let ext = p.extents();
    println!("extensión {:.1} x {:.1}  min {:?} max {:?}", ext.width(), ext.height(), ext.min, ext.max);
    let mut ids: Vec<u64> = p.layouts.iter().map(|l| l.id).collect();
    if ids.is_empty() {
        let lid = p.create_layout("Prueba", 1, 500.0, ext.center());
        let scale = (ext.width() / 0.6).max(ext.height() / 0.5);
        p.layouts[0].scale = scale.max(100.0);
        ids.push(lid);
    }
    std::fs::write(&out, p.export_pdf(&ids)).unwrap();
}
