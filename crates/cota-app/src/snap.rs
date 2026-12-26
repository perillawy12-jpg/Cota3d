//! Referencias a objetos: extremo, punto medio, centro, intersección, perpendicular, cercano, nodo.
use crate::app::App;
use crate::theme;
use cota_core::cad::{Geometry, ObjRef, PrimKind};
use cota_core::edit;
use cota_core::geom::{BBox, P2};
use egui::{Color32, Pos2, Shape, Stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    End,
    Mid,
    Center,
    Quadrant,
    Node,
    Intersection,
    Perpendicular,
    Nearest,
}

impl Kind {
    pub const ALL: [Kind; 8] = [Kind::End, Kind::Mid, Kind::Center, Kind::Quadrant, Kind::Node, Kind::Intersection, Kind::Perpendicular, Kind::Nearest];
    pub fn label(self) -> &'static str {
        match self {
            Kind::End => "Punto final",
            Kind::Mid => "Punto medio",
            Kind::Center => "Centro",
            Kind::Quadrant => "Cuadrante",
            Kind::Node => "Nodo",
            Kind::Intersection => "Intersección",
            Kind::Perpendicular => "Perpendicular",
            Kind::Nearest => "Cercano",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapSet(u16);
impl Default for SnapSet {
    fn default() -> Self {
        let mut s = SnapSet(0);
        Kind::ALL.iter().filter(|k| **k != Kind::Nearest && **k != Kind::Quadrant).for_each(|k| s.set(*k, true));
        s
    }
}
impl SnapSet {
    pub fn has(self, k: Kind) -> bool {
        self.0 & (1 << k as u16) != 0
    }
    pub fn set(&mut self, k: Kind, on: bool) {
        if on {
            self.0 |= 1 << k as u16;
        } else {
            self.0 &= !(1 << k as u16);
        }
    }
}

fn cross_point(a: (P2, P2), b: (P2, P2)) -> Option<P2> {
    let (r, s) = (a.1.sub(a.0), b.1.sub(b.0));
    let d = r.cross(s);
    if d.abs() < 1e-12 * r.len() * s.len() {
        return None;
    }
    let q = b.0.sub(a.0);
    let (t, u) = (q.cross(s) / d, q.cross(r) / d);
    ((-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u)).then(|| a.0.add(r.scale(t)))
}

/// Punto de referencia más próximo a `m` a menos de `tol`. `from` es el punto anterior del comando (para la
/// perpendicular) y `skip` el objeto que se está arrastrando.
pub fn find(app: &App, m: P2, tol: f64, from: Option<P2>, skip: Option<ObjRef>) -> Option<(P2, Kind)> {
    let set = app.snaps;
    let win = BBox { min: P2::new(m.x - tol, m.y - tol), max: P2::new(m.x + tol, m.y + tol) };
    let mut best: Option<(f64, P2, Kind)> = None;
    let mut near: Option<(f64, P2)> = None;
    let mut segs: Vec<(P2, P2)> = Vec::new();
    let consider = |p: P2, k: Kind, best: &mut Option<(f64, P2, Kind)>| {
        let d = p.dist(m);
        if set.has(k) && d <= tol && best.map(|b| d < b.0 - 1e-12).unwrap_or(true) {
            *best = Some((d, p, k));
        }
    };
    let mut done: Vec<ObjRef> = Vec::new();
    for i in app.scene.query(&win).into_iter().take(4000) {
        let pr = &app.prims[i as usize];
        let Some(o) = pr.owner else { continue };
        if Some(o) == skip {
            continue;
        }
        if let ObjRef::Entity(id) = o {
            if done.contains(&o) {
                continue;
            }
            done.push(o);
            let Some(e) = app.scene.ent.get(&id).and_then(|i| app.doc.entities.get(*i)) else { continue };
            match &e.geom {
                Geometry::Circle { c, r } => {
                    consider(*c, Kind::Center, &mut best);
                    for (x, y) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
                        consider(c.add(P2::new(x * r, y * r)), Kind::Quadrant, &mut best);
                    }
                }
                Geometry::Arc { c, .. } => {
                    consider(*c, Kind::Center, &mut best);
                    let g = edit::grips(&e.geom);
                    consider(g[0], Kind::End, &mut best);
                    consider(g[1], Kind::End, &mut best);
                    consider(g[2], Kind::Mid, &mut best);
                }
                Geometry::Point { p } => consider(p.xy(), Kind::Node, &mut best),
                Geometry::Text { p, .. } => consider(*p, Kind::Node, &mut best),
                Geometry::Hatch { .. } => continue,
                _ => {
                    for pl in e.outline() {
                        for w in pl.windows(2) {
                            consider(w[0], Kind::End, &mut best);
                            consider(w[1], Kind::End, &mut best);
                            consider(w[0].lerp(w[1], 0.5), Kind::Mid, &mut best);
                        }
                    }
                }
            }
            segs.extend(edit::segments(&e.geom).into_iter().filter(|s| cota_core::geom::point_seg_dist(m, s.0, s.1).0 <= tol).take(60));
        } else if let PrimKind::Poly { pts, .. } = &pr.kind {
            segs.extend(pts.windows(2).map(|w| (w[0], w[1])).filter(|s| cota_core::geom::point_seg_dist(m, s.0, s.1).0 <= tol).take(60));
        }
    }
    // el centro de un círculo grande queda lejos de su borde: se ofrece también al pasar por la línea
    for p in &app.doc.points {
        if win.contains(p.xy()) {
            consider(p.xy(), Kind::Node, &mut best);
        }
    }
    for n in &app.doc.pipe_networks {
        n.structures.iter().for_each(|s| consider(s.p, Kind::Node, &mut best));
    }
    for n in &app.doc.pressure_networks {
        n.nodes.iter().for_each(|s| consider(s.p, Kind::Node, &mut best));
    }
    for a in &app.doc.alignments {
        if Some(ObjRef::Alignment(a.id)) != skip {
            a.pis.iter().for_each(|p| consider(p.p, Kind::Node, &mut best));
        }
    }
    segs.truncate(200);
    for i in 0..segs.len() {
        for j in i + 1..segs.len() {
            if let Some(p) = cross_point(segs[i], segs[j]) {
                // un vértice compartido ya se ofrece como punto final
                if best.map(|b| b.1.dist(p) > 1e-6).unwrap_or(true) {
                    consider(p, Kind::Intersection, &mut best);
                }
            }
        }
        let (a, b) = segs[i];
        if let Some(f) = from {
            let (d, l) = (b.sub(a), b.sub(a).dot(b.sub(a)));
            if l > 0.0 {
                let t = f.sub(a).dot(d) / l;
                if (0.0..=1.0).contains(&t) {
                    let p = a.add(d.scale(t));
                    if p.dist(f) > 1e-9 {
                        consider(p, Kind::Perpendicular, &mut best);
                    }
                }
            }
        }
        let (d, t) = cota_core::geom::point_seg_dist(m, a, b);
        if near.map(|n| d < n.0).unwrap_or(true) {
            near = Some((d, a.lerp(b, t)));
        }
    }
    best.map(|b| (b.1, b.2)).or_else(|| near.filter(|_| set.has(Kind::Nearest)).map(|n| (n.1, Kind::Nearest)))
}

/// Marca y nombre de la referencia, con las mismas formas de AutoCAD.
pub fn paint(p: &egui::Painter, s: Pos2, k: Kind) {
    let st = Stroke::new(2.0, theme::OK);
    let v = |x: f32, y: f32| s + egui::vec2(x, y);
    match k {
        Kind::End => {
            p.add(Shape::closed_line(vec![v(-6.0, -6.0), v(6.0, -6.0), v(6.0, 6.0), v(-6.0, 6.0)], st));
        }
        Kind::Mid => {
            p.add(Shape::closed_line(vec![v(0.0, -7.0), v(7.0, 6.0), v(-7.0, 6.0)], st));
        }
        Kind::Center => {
            p.circle_stroke(s, 7.0, st);
        }
        Kind::Quadrant => {
            p.add(Shape::closed_line(vec![v(0.0, -8.0), v(8.0, 0.0), v(0.0, 8.0), v(-8.0, 0.0)], st));
        }
        Kind::Node => {
            p.circle_stroke(s, 6.0, st);
            p.line_segment([v(-4.0, -4.0), v(4.0, 4.0)], st);
            p.line_segment([v(-4.0, 4.0), v(4.0, -4.0)], st);
        }
        Kind::Intersection => {
            p.line_segment([v(-7.0, -7.0), v(7.0, 7.0)], st);
            p.line_segment([v(-7.0, 7.0), v(7.0, -7.0)], st);
        }
        Kind::Perpendicular => {
            p.add(Shape::line(vec![v(-7.0, -7.0), v(-7.0, 7.0), v(7.0, 7.0)], st));
            p.add(Shape::line(vec![v(-7.0, 0.0), v(0.0, 0.0), v(0.0, 7.0)], st));
        }
        Kind::Nearest => {
            p.add(Shape::closed_line(vec![v(-6.0, -7.0), v(6.0, -7.0), v(-6.0, 7.0), v(6.0, 7.0)], st));
        }
    }
    let g = p.layout_no_wrap(k.label().into(), egui::FontId::proportional(12.0), theme::TEXT);
    let r = egui::Rect::from_min_size(s + egui::vec2(14.0, -26.0), g.size() + egui::vec2(10.0, 4.0));
    p.rect_filled(r, 3.0, Color32::from_black_alpha(190));
    p.galley(r.min + egui::vec2(5.0, 2.0), g, theme::TEXT);
}
