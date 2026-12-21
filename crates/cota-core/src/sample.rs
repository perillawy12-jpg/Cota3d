//! Proyecto de ejemplo: terreno de ladera con quebrada, vía con corredor, red sanitaria y acueducto.
use crate::cad::Geometry;
use crate::geom::{P2, P3};
use crate::pipes::{FittingKind, NetworkKind, StructureKind};
use crate::points::CogoPoint;
use crate::Project;

/// Proyecto de ejemplo: terreno de ladera con quebrada, vía con corredor, red sanitaria y acueducto.
pub fn sample_project() -> Project {
    let mut pr = Project::new("Ejemplo Cota 3D");
    pr.settings.annotation_scale = 1000.0;
    let (e0, n0) = (4_880_000.0, 2_070_000.0);
    let mut pts = Vec::new();
    let mut num = 1;
    let terrain = |x: f64, y: f64| -> f64 {
        let hill = 18.0 * (-((x - 180.0).powi(2) + (y - 260.0).powi(2)) / 26000.0).exp();
        let valley = -6.0 * (-((x - 0.6 * y - 40.0).powi(2)) / 1800.0).exp();
        2600.0 + 0.035 * x + 0.02 * y + hill + valley + 0.8 * (x / 23.0).sin() * (y / 31.0).cos()
    };
    for i in 0..=32 {
        for j in 0..=30 {
            // malla irregular como un levantamiento real
            let jitter = ((i * 7 + j * 13) % 11) as f64 * 0.9 - 4.5;
            let (x, y) = (i as f64 * 12.5 + jitter, j as f64 * 13.0 - jitter * 0.7);
            let desc = if (i + j) % 17 == 0 { "ARBOL" } else if j % 10 == 0 { "CERCA" } else { "TN" };
            pts.push(CogoPoint { number: num, northing: n0 + y, easting: e0 + x, elevation: (terrain(x, y) * 1000.0).round() / 1000.0, desc: desc.into() });
            num += 1;
        }
    }
    pr.add_points(pts);
    pr.settings.label_points = false;
    if let Some(l) = pr.layers.iter_mut().find(|l| l.name == "C-TOPO-PUNTOS") {
        l.on = false;
    }
    let g = pr.point_groups[0].id;
    let sid = pr.create_surface("TN - Terreno natural", vec![g]);
    if let Some(s) = pr.surfaces.iter_mut().find(|s| s.id == sid) {
        s.style.minor_interval = 1.0;
        s.style.major_every = 5;
        s.definition.max_edge = 40.0;
    }
    pr.rebuild_surface(sid);
    // vía
    let aid = pr.create_alignment(
        "Eje vía principal",
        &[P2::new(e0 + 20.0, n0 + 30.0), P2::new(e0 + 150.0, n0 + 120.0), P2::new(e0 + 260.0, n0 + 140.0), P2::new(e0 + 380.0, n0 + 300.0)],
        60.0,
    );
    if let Some(a) = pr.alignments.iter_mut().find(|a| a.id == aid) {
        a.design_speed = 40.0;
        a.label_major = 50.0;
        a.label_minor = 10.0;
    }
    let gp = pr.create_surface_profile(aid, sid).unwrap();
    let lp = pr.auto_layout_profile(aid, gp, 80.0, 40.0).unwrap();
    let asm = pr.assemblies[0].id;
    let cid = pr.create_corridor("Corredor vía principal", aid, lp, asm, Some(sid), 10.0).unwrap();
    pr.corridor_surface(cid);
    let sg = pr.create_sample_group(aid, Some(sid), Some(cid), 20.0, 25.0, 25.0).unwrap();
    // red sanitaria a lo largo de la vía (desplazada 4 m a la derecha)
    let nid = pr.new_id();
    let mut net = crate::pipes::PipeNetwork::new(nid, "Alcantarillado sanitario", NetworkKind::Sanitary);
    net.surface_id = Some(sid);
    let al = pr.alignment(aid).unwrap().clone();
    let tin = pr.surface(sid).unwrap().tin.clone();
    let mut prev = None;
    let mut st = 10.0;
    let len = al.length();
    while st < len - 5.0 {
        let (p, _) = al.point_at(st, 4.0).unwrap();
        let z = tin.elevation_at(p).unwrap_or(2600.0);
        let id = net.add_structure(p, z, StructureKind::Manhole);
        if let Some(pv) = prev {
            // el flujo va hacia la parte baja: se conecta en el sentido de la pendiente
            let zp = net.structure(pv).unwrap().rim;
            if zp >= z {
                net.add_pipe(pv, id, 0.2);
            } else {
                net.add_pipe(id, pv, 0.2);
            }
        }
        prev = Some(id);
        st += 60.0;
    }
    net.rims_from_surface(&tin);
    net.auto_inverts();
    net.size_pipes(&crate::pipes::COMMERCIAL_DIAMETERS);
    pr.pipe_networks.push(net);
    // acueducto al otro lado
    let wid = pr.new_id();
    let mut w = crate::pipes::PressureNetwork::new(wid, "Acueducto");
    w.surface_id = Some(sid);
    let mut prevn = None;
    let mut st = 0.0;
    let mut k = 0;
    while st <= len {
        let (p, _) = al.point_at(st, -4.0).unwrap();
        let z = tin.elevation_at(p).unwrap_or(2600.0);
        let kind = if k == 0 { FittingKind::Source } else if k % 3 == 0 { FittingKind::Hydrant } else if k % 2 == 0 { FittingKind::Valve } else { FittingKind::Junction };
        let id = w.add_node(p, z, kind);
        if kind == FittingKind::Source {
            w.nodes.last_mut().unwrap().head = z + 45.0;
        }
        if let Some(pv) = prevn {
            w.add_pipe(pv, id, 0.1);
        }
        prevn = Some(id);
        st += 75.0;
        k += 1;
    }
    pr.pressure_networks.push(w);
    // vistas
    let pv = pr.create_profile_view(aid, P2::new(e0 + 470.0, n0 + 0.0)).unwrap();
    if let Some(mut v) = pr.profile_views.iter().find(|v| v.id == pv).cloned() {
        v.pipe_network_ids = vec![nid];
        v.pressure_network_ids = vec![wid];
        pr.fit_profile_view(&mut v);
        if let Some(x) = pr.profile_views.iter_mut().find(|x| x.id == pv) {
            *x = v;
        }
    }
    pr.create_section_views(sg, P2::new(e0 + 470.0, n0 - 420.0));
    // anotación CAD
    pr.current_layer = "C-ANNO".into();
    pr.add_entity(Geometry::Text { p: P2::new(e0 + 10.0, n0 + 420.0), h: 6.0, rot: 0.0, text: "PROYECTO DE EJEMPLO - VÍA Y REDES".into() });
    pr.add_entity(Geometry::Polyline { pts: vec![P2::new(e0 - 10.0, n0 - 20.0), P2::new(e0 + 420.0, n0 - 20.0), P2::new(e0 + 420.0, n0 + 410.0), P2::new(e0 - 10.0, n0 + 410.0)], closed: true, elevation: 0.0 });
    pr.add_entity(Geometry::Point { p: P3::new(e0, n0, 2600.0) });
    pr.current_layer = "0".into();
    let center = pr.surface(sid).unwrap().tin.bbox().center();
    let lid = pr.create_layout("Planta general", 1, 1000.0, center);
    if let Some(l) = pr.layouts.iter_mut().find(|l| l.id == lid) {
        l.title.company = "Oficina de ingeniería".into();
        l.title.location = "Municipio de ejemplo".into();
        l.title.sheet_number = "1 de 2".into();
    }
    let pvb = pr.profile_views.iter().find(|v| v.id == pv).map(|v| pr.render_profile_view(v)).unwrap_or_default();
    let mut b = crate::geom::BBox::empty();
    for p in &pvb {
        b.merge(&p.bbox());
    }
    let lid2 = pr.create_layout("Perfil longitudinal", 1, 1000.0, b.center());
    if let Some(l) = pr.layouts.iter_mut().find(|l| l.id == lid2) {
        l.title.sheet_number = "2 de 2".into();
        l.title.company = "Oficina de ingeniería".into();
    }
    pr
}

