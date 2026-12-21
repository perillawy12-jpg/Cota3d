//! LandXML 1.2: exportar e importar puntos, superficies TIN, alineamientos, perfiles y redes de tubería.
//! Recordatorio: LandXML escribe las coordenadas en orden Norte Este (Cota).
use crate::alignment::{Alignment, Element, Pi};
use crate::geom::{line_intersect, P2, P3};
use crate::pipes::{NetworkKind, Pipe, PipeNetwork, Structure, StructureKind};
use crate::points::CogoPoint;
use crate::profile::{Profile, ProfileKind, Pvi};
use crate::surface::{Surface, Tin};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fmt::Write as _;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub struct ExportSet<'a> {
    pub project_name: &'a str,
    pub points: &'a [CogoPoint],
    pub surfaces: Vec<&'a Surface>,
    pub alignments: Vec<(&'a Alignment, Vec<&'a Profile>)>,
    pub networks: Vec<&'a PipeNetwork>,
}

pub fn write(set: &ExportSet) -> String {
    let mut s = String::new();
    let _ = writeln!(s, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        s,
        r#"<LandXML xmlns="http://www.landxml.org/schema/LandXML-1.2" version="1.2" date="{}" time="00:00:00">"#,
        "2026-01-01"
    );
    let _ = writeln!(s, r#"  <Units><Metric areaUnit="squareMeter" linearUnit="meter" volumeUnit="cubicMeter" temperatureUnit="celsius" pressureUnit="milliBars" angularUnit="decimal degrees" directionUnit="decimal degrees"/></Units>"#);
    let _ = writeln!(s, r#"  <Project name="{}"/>"#, esc(set.project_name));
    let _ = writeln!(s, r#"  <Application name="Cota 3D" manufacturer="Uso interno" version="1.0"/>"#);
    if !set.points.is_empty() {
        let _ = writeln!(s, "  <CgPoints>");
        for p in set.points {
            let _ = writeln!(s, r#"    <CgPoint name="{}" desc="{}">{:.4} {:.4} {:.4}</CgPoint>"#, p.number, esc(&p.desc), p.northing, p.easting, p.elevation);
        }
        let _ = writeln!(s, "  </CgPoints>");
    }
    if !set.surfaces.is_empty() {
        let _ = writeln!(s, "  <Surfaces>");
        for sf in &set.surfaces {
            let _ = writeln!(s, r#"    <Surface name="{}" desc="{}">"#, esc(&sf.name), esc(&sf.description));
            let st = sf.tin.stats();
            let _ = writeln!(s, r#"      <Definition surfType="TIN" area2DSurf="{:.3}" area3DSurf="{:.3}" elevMax="{:.3}" elevMin="{:.3}">"#, st.area_2d, st.area_3d, st.max_z, st.min_z);
            let _ = writeln!(s, "        <Pnts>");
            for (i, v) in sf.tin.vertices.iter().enumerate() {
                let _ = writeln!(s, r#"          <P id="{}">{:.4} {:.4} {:.4}</P>"#, i + 1, v.y, v.x, v.z);
            }
            let _ = writeln!(s, "        </Pnts>\n        <Faces>");
            for t in &sf.tin.triangles {
                let _ = writeln!(s, "          <F>{} {} {}</F>", t[0] + 1, t[1] + 1, t[2] + 1);
            }
            let _ = writeln!(s, "        </Faces>\n      </Definition>\n    </Surface>");
        }
        let _ = writeln!(s, "  </Surfaces>");
    }
    if !set.alignments.is_empty() {
        let _ = writeln!(s, "  <Alignments>");
        for (al, profs) in &set.alignments {
            let _ = writeln!(s, r#"    <Alignment name="{}" desc="{}" length="{:.4}" staStart="{:.4}">"#, esc(&al.name), esc(&al.description), al.length(), al.start_station);
            let _ = writeln!(s, "      <CoordGeom>");
            for el in al.elements() {
                match el {
                    Element::Line { start, end, len, .. } => {
                        let _ = writeln!(s, r#"        <Line length="{:.4}"><Start>{:.4} {:.4}</Start><End>{:.4} {:.4}</End></Line>"#, len, start.y, start.x, end.y, end.x);
                    }
                    Element::Arc { start, end, center, radius, rot, len, .. } => {
                        let _ = writeln!(
                            s,
                            r#"        <Curve rot="{}" radius="{:.4}" length="{:.4}"><Start>{:.4} {:.4}</Start><Center>{:.4} {:.4}</Center><End>{:.4} {:.4}</End></Curve>"#,
                            if rot > 0.0 { "ccw" } else { "cw" },
                            radius,
                            len,
                            start.y,
                            start.x,
                            center.y,
                            center.x,
                            end.y,
                            end.x
                        );
                    }
                }
            }
            let _ = writeln!(s, "      </CoordGeom>");
            if !profs.is_empty() {
                let _ = writeln!(s, r#"      <Profile name="{}">"#, esc(&al.name));
                for p in profs {
                    match &p.kind {
                        ProfileKind::Surface { samples, .. } => {
                            let pts: Vec<String> = samples.iter().map(|(a, b)| format!("{:.3} {:.3}", a, b)).collect();
                            let _ = writeln!(s, r#"        <ProfSurf name="{}"><PntList2D>{}</PntList2D></ProfSurf>"#, esc(&p.name), pts.join(" "));
                        }
                        ProfileKind::Layout { pvis } => {
                            let _ = writeln!(s, r#"        <ProfAlign name="{}">"#, esc(&p.name));
                            for (i, v) in pvis.iter().enumerate() {
                                if v.curve_length > 0.0 && i > 0 && i + 1 < pvis.len() {
                                    let _ = writeln!(s, r#"          <ParaCurve length="{:.3}">{:.3} {:.3}</ParaCurve>"#, v.curve_length, v.station, v.elevation);
                                } else {
                                    let _ = writeln!(s, "          <PVI>{:.3} {:.3}</PVI>", v.station, v.elevation);
                                }
                            }
                            let _ = writeln!(s, "        </ProfAlign>");
                        }
                    }
                }
                let _ = writeln!(s, "      </Profile>");
            }
            let _ = writeln!(s, "    </Alignment>");
        }
        let _ = writeln!(s, "  </Alignments>");
    }
    if !set.networks.is_empty() {
        let _ = writeln!(s, "  <PipeNetworks>");
        for n in &set.networks {
            let kind = match n.kind {
                NetworkKind::Storm => "storm",
                NetworkKind::Sanitary => "sanitary",
                NetworkKind::Combined => "other",
            };
            let _ = writeln!(s, r#"    <PipeNetwork name="{}" pipeNetType="{}">"#, esc(&n.name), kind);
            let _ = writeln!(s, "      <Structs>");
            for st in &n.structures {
                let sump = n.structure_invert(st.id).unwrap_or(st.rim - 1.5);
                let _ = writeln!(s, r#"        <Struct name="{}" elevRim="{:.3}" elevSump="{:.3}">"#, esc(&st.name), st.rim, sump);
                let _ = writeln!(s, "          <Center>{:.4} {:.4}</Center>", st.p.y, st.p.x);
                let _ = writeln!(s, r#"          <CircStruct diameter="{:.3}"/>"#, st.diameter);
                for p in &n.pipes {
                    if p.from == st.id {
                        let _ = writeln!(s, r#"          <Invert elev="{:.3}" flowDir="out" refPipe="{}"/>"#, p.inv_start, esc(&p.name));
                    }
                    if p.to == st.id {
                        let _ = writeln!(s, r#"          <Invert elev="{:.3}" flowDir="in" refPipe="{}"/>"#, p.inv_end, esc(&p.name));
                    }
                }
                let _ = writeln!(s, "        </Struct>");
            }
            let _ = writeln!(s, "      </Structs>\n      <Pipes>");
            for p in &n.pipes {
                let name = |id| n.structure(id).map(|x| esc(&x.name)).unwrap_or_default();
                let l = n.pipe_length(p);
                let slope = if l > 0.0 { (p.inv_start - p.inv_end) / l } else { 0.0 };
                let _ = writeln!(
                    s,
                    r#"        <Pipe name="{}" refStart="{}" refEnd="{}" length="{:.3}" slope="{:.6}"><CircPipe diameter="{:.3}" material="{}"/></Pipe>"#,
                    esc(&p.name),
                    name(p.from),
                    name(p.to),
                    l,
                    slope,
                    p.diameter,
                    esc(&p.material)
                );
            }
            let _ = writeln!(s, "      </Pipes>\n    </PipeNetwork>");
        }
        let _ = writeln!(s, "  </PipeNetworks>");
    }
    s += "</LandXML>\n";
    s
}

// ---------- lectura ----------

#[derive(Debug, Default, Clone)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str())
    }
    pub fn attr_f(&self, k: &str) -> Option<f64> {
        self.attr(k).and_then(|v| v.trim().parse().ok())
    }
    pub fn child(&self, n: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == n)
    }
    pub fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.name == n)
    }
    pub fn nums(&self) -> Vec<f64> {
        self.text.split_whitespace().filter_map(|t| t.parse().ok()).collect()
    }
}

fn unesc(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn local(name: &str) -> String {
    let s = name.to_string();
    match s.rsplit_once(':') {
        Some((_, l)) => l.to_string(),
        None => s,
    }
}

pub fn parse_dom(xml: &str) -> Result<Node, String> {
    let mut r = Reader::from_str(xml);
    let mut stack: Vec<Node> = vec![Node { name: "#root".into(), ..Default::default() }];
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let mut n = Node { name: local(&e.name().into_inner()), ..Default::default() };
                for a in e.attributes().flatten() {
                    let v = unesc(&a.value);
                    n.attrs.push((local(&a.key.into_inner()), v));
                }
                stack.push(n);
            }
            Ok(Event::Empty(e)) => {
                let mut n = Node { name: local(&e.name().into_inner()), ..Default::default() };
                for a in e.attributes().flatten() {
                    let v = unesc(&a.value);
                    n.attrs.push((local(&a.key.into_inner()), v));
                }
                stack.last_mut().unwrap().children.push(n);
            }
            Ok(Event::Text(t)) => {
                if let Some(top) = stack.last_mut() {
                    let txt = unesc(&t.into_inner());
                    top.text.push_str(&txt);
                }
            }
            Ok(Event::End(_)) => {
                let n = stack.pop().ok_or("XML mal formado")?;
                stack.last_mut().ok_or("XML mal formado")?.children.push(n);
            }
            Ok(Event::GeneralRef(g)) => {
                if let Some(top) = stack.last_mut() {
                    let r = g.into_inner().to_string();
                    top.text.push_str(&unesc(&format!("&{};", r)));
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML inválido: {e}")),
            _ => {}
        }
    }
    stack.pop().ok_or_else(|| "XML vacío".into())
}

#[derive(Debug, Default)]
pub struct Imported {
    pub points: Vec<CogoPoint>,
    pub surfaces: Vec<(String, Tin)>,
    pub alignments: Vec<(Alignment, Vec<(String, Vec<Pvi>)>, Vec<(String, Vec<(f64, f64)>)>)>,
    pub networks: Vec<PipeNetwork>,
}

fn ne(n: &Node) -> Option<P2> {
    let v = n.nums();
    if v.len() >= 2 {
        Some(P2::new(v[1], v[0]))
    } else {
        None
    }
}

pub fn read(xml: &str) -> Result<Imported, String> {
    let root = parse_dom(xml)?;
    let lx = root.child("LandXML").ok_or("No es un archivo LandXML")?;
    let mut out = Imported::default();
    for cg in lx.all("CgPoints") {
        for (i, p) in cg.all("CgPoint").enumerate() {
            let v = p.nums();
            if v.len() >= 2 {
                let number = p.attr("name").and_then(|s| s.parse().ok()).unwrap_or(i as u32 + 1);
                out.points.push(CogoPoint { number, northing: v[0], easting: v[1], elevation: *v.get(2).unwrap_or(&0.0), desc: p.attr("desc").or(p.attr("code")).unwrap_or("").to_string() });
            }
        }
    }
    for ss in lx.all("Surfaces") {
        for sf in ss.all("Surface") {
            let Some(def) = sf.child("Definition") else { continue };
            let mut ids = std::collections::HashMap::new();
            let mut verts = Vec::new();
            if let Some(pn) = def.child("Pnts") {
                for p in pn.all("P") {
                    let v = p.nums();
                    if v.len() >= 3 {
                        ids.insert(p.attr("id").unwrap_or("").to_string(), verts.len() as u32);
                        verts.push(P3::new(v[1], v[0], v[2]));
                    }
                }
            }
            let mut tris = Vec::new();
            if let Some(fs) = def.child("Faces") {
                for f in fs.all("F") {
                    if f.attr("i") == Some("1") {
                        continue; // cara invisible
                    }
                    let idx: Vec<u32> = f.text.split_whitespace().filter_map(|t| ids.get(t).copied()).collect();
                    if idx.len() >= 3 {
                        tris.push([idx[0], idx[1], idx[2]]);
                    }
                }
            }
            let mut tin = Tin::from_parts(verts, tris);
            if tin.triangles.is_empty() {
                let (t, _) = Tin::build(&tin.vertices, &[], None, 0.0);
                tin = t;
            }
            tin.rebuild_index();
            out.surfaces.push((sf.attr("name").unwrap_or("Superficie").to_string(), tin));
        }
    }
    for als in lx.all("Alignments") {
        for al in als.all("Alignment") {
            let Some(cg) = al.child("CoordGeom") else { continue };
            // reconstruir PI: intersección de tangentes; curvas aportan radio
            let mut segs: Vec<(P2, P2, Option<f64>)> = Vec::new(); // start, end, radius(si curva)
            for el in &cg.children {
                let st = el.child("Start").and_then(ne);
                let en = el.child("End").and_then(ne);
                if let (Some(a), Some(b)) = (st, en) {
                    match el.name.as_str() {
                        "Line" => segs.push((a, b, None)),
                        "Curve" => segs.push((a, b, el.attr_f("radius"))),
                        "Spiral" => segs.push((a, b, None)),
                        _ => {}
                    }
                }
            }
            if segs.is_empty() {
                continue;
            }
            let mut pis = vec![Pi { p: segs[0].0, radius: 0.0 }];
            for (i, sg) in segs.iter().enumerate() {
                if let Some(r) = sg.2 {
                    // PI de la curva = intersección de las tangentes en sus extremos
                    let prev_dir = if i > 0 { segs[i - 1].1.sub(segs[i - 1].0) } else { P2::new(0.0, 0.0) };
                    let next_dir = if i + 1 < segs.len() { segs[i + 1].1.sub(segs[i + 1].0) } else { P2::new(0.0, 0.0) };
                    if let Some(p) = line_intersect(sg.0, prev_dir, sg.1, next_dir) {
                        pis.push(Pi { p, radius: r });
                    }
                } else if i + 1 < segs.len() && segs[i + 1].2.is_none() {
                    pis.push(Pi { p: sg.1, radius: 0.0 });
                }
            }
            let last = segs.last().unwrap().1;
            if pis.last().map(|p| p.p.dist(last) > 1e-6).unwrap_or(true) {
                pis.push(Pi { p: last, radius: 0.0 });
            }
            let mut a = Alignment::new(0, al.attr("name").unwrap_or("Alineamiento"), &[], 0.0);
            a.pis = pis;
            a.start_station = al.attr_f("staStart").unwrap_or(0.0);
            let mut layouts = Vec::new();
            let mut surfs = Vec::new();
            for pr in al.all("Profile") {
                for pa in pr.all("ProfAlign") {
                    let mut pvis = Vec::new();
                    for c in &pa.children {
                        let v = c.nums();
                        if v.len() >= 2 {
                            let l = if c.name == "ParaCurve" || c.name == "UnsymParaCurve" { c.attr_f("length").unwrap_or(0.0) } else { 0.0 };
                            pvis.push(Pvi { station: v[0], elevation: v[1], curve_length: l });
                        }
                    }
                    layouts.push((pa.attr("name").unwrap_or("Rasante").to_string(), pvis));
                }
                for ps in pr.all("ProfSurf") {
                    if let Some(pl) = ps.child("PntList2D") {
                        let v = pl.nums();
                        let pts: Vec<(f64, f64)> = v.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0], c[1])).collect();
                        surfs.push((ps.attr("name").unwrap_or("Terreno").to_string(), pts));
                    }
                }
            }
            out.alignments.push((a, layouts, surfs));
        }
    }
    for pns in lx.all("PipeNetworks") {
        for pn in pns.all("PipeNetwork") {
            let kind = match pn.attr("pipeNetType") {
                Some("storm") => NetworkKind::Storm,
                Some("sanitary") => NetworkKind::Sanitary,
                _ => NetworkKind::Combined,
            };
            let mut net = PipeNetwork::new(0, pn.attr("name").unwrap_or("Red"), kind);
            let mut name_to_id = std::collections::HashMap::new();
            let mut inverts: Vec<(String, String, f64)> = Vec::new(); // pipe, dir, elev
            if let Some(ss) = pn.child("Structs") {
                for st in ss.all("Struct") {
                    let p = st.child("Center").and_then(ne).unwrap_or_default();
                    let id = net.next_part;
                    net.next_part += 1;
                    let name = st.attr("name").unwrap_or("PZ").to_string();
                    name_to_id.insert(name.clone(), id);
                    for inv in st.all("Invert") {
                        if let (Some(rp), Some(e)) = (inv.attr("refPipe"), inv.attr_f("elev")) {
                            inverts.push((rp.to_string(), inv.attr("flowDir").unwrap_or("").to_string(), e));
                        }
                    }
                    net.structures.push(Structure {
                        id,
                        name,
                        kind: StructureKind::Manhole,
                        p,
                        rim: st.attr_f("elevRim").unwrap_or(0.0),
                        diameter: st.child("CircStruct").and_then(|c| c.attr_f("diameter")).unwrap_or(1.2),
                        sump: 0.0,
                        inflow: 0.0,
                        area_ha: 0.0,
                        runoff_c: 0.7,
                        rim_locked: true,
                    });
                }
            }
            if let Some(ps) = pn.child("Pipes") {
                for p in ps.all("Pipe") {
                    let (Some(a), Some(b)) = (p.attr("refStart").and_then(|n| name_to_id.get(n)), p.attr("refEnd").and_then(|n| name_to_id.get(n))) else { continue };
                    let name = p.attr("name").unwrap_or("T").to_string();
                    let d = p.child("CircPipe").and_then(|c| c.attr_f("diameter")).unwrap_or(0.2);
                    let inv_s = inverts.iter().find(|x| x.0 == name && x.1 == "out").map(|x| x.2);
                    let inv_e = inverts.iter().find(|x| x.0 == name && x.1 == "in").map(|x| x.2);
                    let id = net.next_part;
                    net.next_part += 1;
                    net.pipes.push(Pipe {
                        id,
                        name,
                        from: *a,
                        to: *b,
                        diameter: d,
                        material: p.child("CircPipe").and_then(|c| c.attr("material")).unwrap_or("PVC").to_string(),
                        manning_n: 0.010,
                        inv_start: inv_s.unwrap_or(0.0),
                        inv_end: inv_e.unwrap_or(0.0),
                        inverts_locked: inv_s.is_some() && inv_e.is_some(),
                    });
                }
            }
            out.networks.push(net);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_alignment_points_surface_network() {
        let al = Alignment::new(1, "Eje A", &[P2::new(1000.0, 2000.0), P2::new(1000.0, 2100.0), P2::new(1100.0, 2100.0)], 30.0);
        let pr = Profile {
            id: 2,
            name: "Rasante".into(),
            alignment_id: 1,
            kind: ProfileKind::Layout { pvis: vec![Pvi { station: 0.0, elevation: 10.0, curve_length: 0.0 }, Pvi { station: 80.0, elevation: 12.0, curve_length: 40.0 }, Pvi { station: 187.0, elevation: 11.0, curve_length: 0.0 }] },
            color: 1,
        };
        let pts = vec![CogoPoint { number: 7, northing: 2000.0, easting: 1000.0, elevation: 9.5, desc: "BM & 1".into() }];
        let mut sf = Surface::new(3, "TN");
        let (tin, _) = Tin::build(&[P3::new(0., 0., 1.), P3::new(10., 0., 2.), P3::new(0., 10., 3.), P3::new(10., 10., 4.)], &[], None, 0.0);
        sf.tin = tin;
        let mut net = PipeNetwork::new(4, "Sanitario", NetworkKind::Sanitary);
        let a = net.add_structure(P2::new(0.0, 0.0), 100.0, StructureKind::Manhole);
        let b = net.add_structure(P2::new(50.0, 0.0), 99.0, StructureKind::Manhole);
        net.add_pipe(a, b, 0.2);
        net.auto_inverts();
        let xml = write(&ExportSet { project_name: "Prueba", points: &pts, surfaces: vec![&sf], alignments: vec![(&al, vec![&pr])], networks: vec![&net] });
        let imp = read(&xml).unwrap();
        assert_eq!(imp.points[0], pts[0]);
        assert_eq!(imp.surfaces[0].1.triangles.len(), 2);
        let (a2, lays, _) = &imp.alignments[0];
        assert_eq!(a2.pis.len(), 3);
        assert!(a2.pis[1].p.dist(P2::new(1000.0, 2100.0)) < 1e-3);
        assert!((a2.pis[1].radius - 30.0).abs() < 1e-6);
        assert!((a2.length() - al.length()).abs() < 1e-3);
        assert_eq!(lays[0].1.len(), 3);
        assert!((lays[0].1[1].curve_length - 40.0).abs() < 1e-9);
        assert_eq!(imp.networks[0].pipes.len(), 1);
        assert!((imp.networks[0].pipes[0].inv_start - net.pipes[0].inv_start).abs() < 1e-3);
    }
}
