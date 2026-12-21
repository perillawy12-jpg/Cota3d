//! Genera los archivos del proyecto de ejemplo: cargo run -p cota-core --example generar_ejemplo -- <carpeta>
fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "samples".into());
    std::fs::create_dir_all(&dir).unwrap();
    let p = cota_core::sample::sample_project();
    let w = |n: &str, b: &[u8]| std::fs::write(format!("{}/{}", dir, n), b).unwrap();
    w("Ejemplo.cota", p.to_json().as_bytes());
    w("Ejemplo - planos.pdf", &p.export_pdf(&p.layouts.iter().map(|l| l.id).collect::<Vec<_>>()));
    w("Ejemplo.dxf", &p.export_dxf(true));
    w("Ejemplo.xml", p.export_landxml().as_bytes());
    w("puntos_levantamiento.csv", cota_core::points::export_points(&p.points, cota_core::points::PointFormat::PNEZD).as_bytes());
    w("informe_cantidades.txt", p.quantities_report().as_bytes());
    w("red_sanitaria.csv", p.pipe_networks[0].report().as_bytes());
    w("volumenes.csv", p.sample_groups[0].volume_report().as_bytes());
    println!("Archivos de ejemplo escritos en {}", dir);
}
