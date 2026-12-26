//! Íconos vectoriales propios (dibujados con el pintor de egui, sin fuentes de símbolos).
use egui::{epaint::CubicBezierShape, Color32, Painter, Pos2, Rect, Shape, Stroke};

pub const GREEN: Color32 = Color32::from_rgb(0x6C, 0xBF, 0x4A);
pub const DGREEN: Color32 = Color32::from_rgb(0x3E, 0x8E, 0x3A);
pub const YELLOW: Color32 = Color32::from_rgb(0xF2, 0xC2, 0x30);
pub const RED: Color32 = Color32::from_rgb(0xE0, 0x53, 0x3D);
pub const BLUE: Color32 = Color32::from_rgb(0x3D, 0x8B, 0xE0);
pub const CYAN: Color32 = Color32::from_rgb(0x39, 0xC2, 0xD7);
pub const GREY: Color32 = Color32::from_rgb(0xC8, 0xCD, 0xD4);
pub const DGREY: Color32 = Color32::from_rgb(0x8A, 0x93, 0x9F);
pub const WHITE: Color32 = Color32::from_rgb(0xF2, 0xF4, 0xF7);
pub const BROWN: Color32 = Color32::from_rgb(0xB0, 0x82, 0x56);
pub const PURPLE: Color32 = Color32::from_rgb(0xA0, 0x7C, 0xE0);

const MUTED_LINE: Color32 = Color32::from_rgb(0x90, 0x9A, 0xA8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    New,
    Open,
    Save,
    Undo,
    Redo,
    Plot,
    Points,
    ImportPoints,
    PointEditor,
    PointGroups,
    CogoPoint,
    Surface,
    SurfaceProps,
    Breakline,
    Boundary,
    Alignment,
    AlignPoly,
    AlignEdit,
    Profile,
    ProfileView,
    Assembly,
    Corridor,
    SampleLines,
    SectionView,
    PipeNetwork,
    PressureNetwork,
    Layers,
    Line,
    Polyline,
    Circle,
    Arc,
    Text,
    Dim,
    Move,
    Copy,
    Rotate,
    Scale,
    Mirror,
    Erase,
    Distance,
    Area,
    Spot,
    StationOffset,
    Quantities,
    Volumes,
    Hydrology,
    Interference,
    ZoomExtents,
    ZoomWindow,
    Pan,
    View3d,
    Satellite,
    Block,
    InsertBlock,
    EditBlock,
    Xref,
    Image,
    PointCloud,
    Junction,
    Roundabout,
    LabelTag,
    LabelStyle,
    Grid,
    Dxf,
    Dwg,
    LandXml,
    Csv,
    Settings,
    Toolspace,
    Properties,
    CommandLine,
    Sample,
    Help,
    Folder,
    Entities,
    Layout,
    Report,
    Structure,
    Pipe,
    Rect,
    Polygon,
    Offset,
    Trim,
    Extend,
    Fillet,
    Break,
    Join,
    Explode,
    ArrayRect,
    ArrayPolar,
    List,
    Purge,
    Traverse,
    Figures,
    Rail,
    Cant,
    WaterDrop,
    Transparent,
    IdPoint,
    Hatch,
    Ellipse,
    Spline,
    Cloud,
    Leader,
    Chamfer,
    Stretch,
    AlignObj,
    Grading,
    Catchment,
    Parcel,
    SplitParcel,
    Table,
    Superelevation,
    Sheets,
}

fn tri_mesh(p: &Painter, pt: &dyn Fn(f32, f32) -> Pos2, w: f32) {
    let v = [(0.08, 0.78), (0.38, 0.30), (0.62, 0.52), (0.92, 0.20), (0.92, 0.82), (0.50, 0.90)];
    let fill = [
        [0usize, 1, 5],
        [1, 2, 5],
        [2, 4, 5],
        [2, 3, 4],
    ];
    let cols = [DGREEN, GREEN, Color32::from_rgb(0x8F, 0xD0, 0x5E), Color32::from_rgb(0x55, 0xA8, 0x45)];
    for (t, c) in fill.iter().zip(cols) {
        p.add(Shape::convex_polygon(t.iter().map(|i| pt(v[*i].0, v[*i].1)).collect(), c, Stroke::NONE));
    }
    let s = Stroke::new(w * 0.6, Color32::from_rgb(0x24, 0x5A, 0x24));
    for t in fill {
        p.add(Shape::closed_line(t.iter().map(|i| pt(v[*i].0, v[*i].1)).collect(), s));
    }
}

fn curve(p: &Painter, pt: &dyn Fn(f32, f32) -> Pos2, a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), s: Stroke) {
    p.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke([pt(a.0, a.1), pt(b.0, b.1), pt(c.0, c.1), pt(d.0, d.1)], false, Color32::TRANSPARENT, s)));
}

fn polyline(p: &Painter, pt: &dyn Fn(f32, f32) -> Pos2, v: &[(f32, f32)], s: Stroke) {
    p.add(Shape::line(v.iter().map(|q| pt(q.0, q.1)).collect(), s));
}

fn poly_fill(p: &Painter, pt: &dyn Fn(f32, f32) -> Pos2, v: &[(f32, f32)], c: Color32) {
    p.add(Shape::convex_polygon(v.iter().map(|q| pt(q.0, q.1)).collect(), c, Stroke::NONE));
}

fn rect(p: &Painter, pt: &dyn Fn(f32, f32) -> Pos2, x0: f32, y0: f32, x1: f32, y1: f32, fill: Color32, s: Stroke) {
    let r = Rect::from_two_pos(pt(x0, y0), pt(x1, y1));
    p.rect_filled(r, 1.0, fill);
    p.add(Shape::closed_line(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], s));
}

fn arrowhead(p: &Painter, pt: &dyn Fn(f32, f32) -> Pos2, tip: (f32, f32), dir: (f32, f32), size: f32, c: Color32) {
    let l = (dir.0 * dir.0 + dir.1 * dir.1).sqrt().max(1e-6);
    let (dx, dy) = (dir.0 / l, dir.1 / l);
    let (nx, ny) = (-dy, dx);
    poly_fill(p, pt, &[tip, (tip.0 - dx * size + nx * size * 0.55, tip.1 - dy * size + ny * size * 0.55), (tip.0 - dx * size - nx * size * 0.55, tip.1 - dy * size - ny * size * 0.55)], c);
}

/// Dibuja el ícono dentro del rectángulo (cuadrado ideal).
pub fn paint(p: &Painter, r: Rect, ic: Icon) {
    let side = r.width().min(r.height());
    let o = r.center() - egui::vec2(side / 2.0, side / 2.0);
    let pt = move |x: f32, y: f32| Pos2::new(o.x + x * side, o.y + y * side);
    let w = (side / 16.0).max(1.0);
    let s = |c: Color32| Stroke::new(w * 1.4, c);
    let thin = |c: Color32| Stroke::new(w, c);
    match ic {
        Icon::New => {
            poly_fill(p, &pt, &[(0.22, 0.08), (0.62, 0.08), (0.80, 0.26), (0.80, 0.92), (0.22, 0.92)], WHITE);
            polyline(p, &pt, &[(0.62, 0.08), (0.62, 0.26), (0.80, 0.26)], thin(DGREY));
        }
        Icon::Open | Icon::Folder => {
            poly_fill(p, &pt, &[(0.08, 0.25), (0.40, 0.25), (0.48, 0.34), (0.92, 0.34), (0.92, 0.85), (0.08, 0.85)], Color32::from_rgb(0xE8, 0xB8, 0x4A));
            poly_fill(p, &pt, &[(0.18, 0.46), (0.98, 0.46), (0.88, 0.85), (0.08, 0.85)], YELLOW);
        }
        Icon::Save => {
            rect(p, &pt, 0.12, 0.12, 0.88, 0.88, BLUE, thin(Color32::from_rgb(0x1F, 0x4E, 0x8C)));
            rect(p, &pt, 0.28, 0.12, 0.72, 0.38, WHITE, Stroke::NONE);
            rect(p, &pt, 0.26, 0.56, 0.74, 0.88, Color32::from_rgb(0x1F, 0x4E, 0x8C), Stroke::NONE);
        }
        Icon::Undo | Icon::Redo => {
            let flip = if ic == Icon::Redo { -1.0 } else { 1.0 };
            let fx = |x: f32| if flip < 0.0 { 1.0 - x } else { x };
            curve(p, &pt, (fx(0.82), 0.78), (fx(0.82), 0.30), (fx(0.40), 0.30), (fx(0.22), 0.40), s(CYAN));
            arrowhead(p, &pt, (fx(0.14), 0.45), (-flip * 1.0, 0.5), 0.22, CYAN);
        }
        Icon::Plot | Icon::Layout => {
            rect(p, &pt, 0.10, 0.36, 0.90, 0.76, GREY, thin(DGREY));
            rect(p, &pt, 0.26, 0.10, 0.74, 0.40, WHITE, thin(DGREY));
            rect(p, &pt, 0.26, 0.64, 0.74, 0.92, WHITE, thin(DGREY));
            if ic == Icon::Layout {
                polyline(p, &pt, &[(0.32, 0.72), (0.68, 0.72)], thin(BLUE));
            }
        }
        Icon::Points | Icon::CogoPoint => {
            for (x, y) in [(0.25, 0.3), (0.62, 0.22), (0.45, 0.6), (0.78, 0.68), (0.2, 0.8)] {
                let c = pt(x, y);
                let k = side * 0.09;
                p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], s(GREEN));
                p.line_segment([c + egui::vec2(-k, k), c + egui::vec2(k, -k)], s(GREEN));
            }
            if ic == Icon::CogoPoint {
                p.circle_filled(pt(0.78, 0.25), side * 0.16, YELLOW);
                p.line_segment([pt(0.70, 0.25), pt(0.86, 0.25)], thin(Color32::BLACK));
                p.line_segment([pt(0.78, 0.17), pt(0.78, 0.33)], thin(Color32::BLACK));
            }
        }
        Icon::ImportPoints => {
            for (x, y) in [(0.25, 0.7), (0.5, 0.82), (0.75, 0.68)] {
                let c = pt(x, y);
                let k = side * 0.08;
                p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], s(GREEN));
                p.line_segment([c + egui::vec2(-k, k), c + egui::vec2(k, -k)], s(GREEN));
            }
            p.line_segment([pt(0.5, 0.08), pt(0.5, 0.48)], Stroke::new(w * 2.2, BLUE));
            arrowhead(p, &pt, (0.5, 0.58), (0.0, 1.0), 0.24, BLUE);
        }
        Icon::PointEditor | Icon::Report | Icon::Csv => {
            rect(p, &pt, 0.10, 0.14, 0.90, 0.86, WHITE, thin(DGREY));
            rect(p, &pt, 0.10, 0.14, 0.90, 0.30, BLUE, Stroke::NONE);
            for y in [0.44, 0.58, 0.72] {
                p.line_segment([pt(0.16, y), pt(0.84, y)], thin(DGREY));
            }
            p.line_segment([pt(0.40, 0.30), pt(0.40, 0.86)], thin(DGREY));
            if ic == Icon::Csv {
                p.circle_filled(pt(0.80, 0.80), side * 0.14, GREEN);
            }
        }
        Icon::PointGroups => {
            p.circle_stroke(pt(0.38, 0.42), side * 0.26, thin(YELLOW));
            p.circle_stroke(pt(0.62, 0.58), side * 0.26, thin(CYAN));
            for (x, y) in [(0.32, 0.38), (0.45, 0.5), (0.66, 0.64)] {
                p.circle_filled(pt(x, y), side * 0.05, GREEN);
            }
        }
        Icon::Surface | Icon::SurfaceProps | Icon::Volumes => {
            tri_mesh(p, &pt, w);
            if ic == Icon::SurfaceProps {
                p.circle_filled(pt(0.78, 0.22), side * 0.17, BLUE);
                p.line_segment([pt(0.78, 0.15), pt(0.78, 0.29)], thin(WHITE));
            }
            if ic == Icon::Volumes {
                poly_fill(p, &pt, &[(0.55, 0.05), (0.95, 0.05), (0.95, 0.42), (0.55, 0.42)], RED);
                p.line_segment([pt(0.62, 0.24), pt(0.88, 0.24)], s(WHITE));
            }
        }
        Icon::Breakline => {
            tri_mesh(p, &pt, w);
            polyline(p, &pt, &[(0.06, 0.62), (0.4, 0.45), (0.7, 0.58), (0.96, 0.4)], Stroke::new(w * 2.0, RED));
        }
        Icon::Boundary => {
            tri_mesh(p, &pt, w);
            p.add(Shape::closed_line(vec![pt(0.05, 0.25), pt(0.95, 0.12), pt(0.95, 0.92), pt(0.05, 0.92)], Stroke::new(w * 1.8, YELLOW)));
        }
        Icon::Alignment | Icon::AlignPoly | Icon::AlignEdit => {
            curve(p, &pt, (0.08, 0.88), (0.45, 0.88), (0.30, 0.15), (0.92, 0.12), Stroke::new(w * 2.2, YELLOW));
            for (x, y) in [(0.08, 0.88), (0.92, 0.12)] {
                p.circle_filled(pt(x, y), side * 0.07, RED);
            }
            if ic == Icon::AlignPoly {
                polyline(p, &pt, &[(0.08, 0.6), (0.4, 0.6), (0.6, 0.3)], Stroke::new(w, CYAN));
            }
            if ic == Icon::AlignEdit {
                poly_fill(p, &pt, &[(0.62, 0.92), (0.9, 0.64), (0.98, 0.72), (0.70, 1.0)], GREY);
            }
        }
        Icon::Profile | Icon::ProfileView => {
            if ic == Icon::ProfileView {
                rect(p, &pt, 0.06, 0.12, 0.94, 0.88, Color32::from_rgb(0x2A, 0x31, 0x3C), thin(DGREY));
                for x in [0.28, 0.5, 0.72] {
                    p.line_segment([pt(x, 0.12), pt(x, 0.88)], Stroke::new(w * 0.5, DGREY));
                }
            }
            polyline(p, &pt, &[(0.06, 0.72), (0.25, 0.62), (0.42, 0.70), (0.6, 0.42), (0.78, 0.48), (0.94, 0.30)], Stroke::new(w * 1.4, GREEN));
            curve(p, &pt, (0.06, 0.66), (0.40, 0.66), (0.55, 0.40), (0.94, 0.36), Stroke::new(w * 1.8, RED));
        }
        Icon::Assembly => {
            p.line_segment([pt(0.5, 0.12), pt(0.5, 0.88)], thin(DGREY));
            polyline(p, &pt, &[(0.04, 0.78), (0.18, 0.56), (0.32, 0.56), (0.5, 0.50), (0.68, 0.56), (0.82, 0.56), (0.96, 0.78)], Stroke::new(w * 2.0, RED));
            rect(p, &pt, 0.44, 0.38, 0.56, 0.50, YELLOW, Stroke::NONE);
        }
        Icon::Corridor => {
            poly_fill(p, &pt, &[(0.05, 0.85), (0.35, 0.18), (0.62, 0.18), (0.95, 0.85)], Color32::from_rgb(0x6E, 0x76, 0x82));
            polyline(p, &pt, &[(0.05, 0.85), (0.35, 0.18)], Stroke::new(w * 1.6, BROWN));
            polyline(p, &pt, &[(0.95, 0.85), (0.62, 0.18)], Stroke::new(w * 1.6, BROWN));
            for k in 0..4 {
                let y = 0.26 + k as f32 * 0.17;
                p.line_segment([pt(0.5, y), pt(0.5, y + 0.09)], Stroke::new(w * 1.4, YELLOW));
            }
        }
        Icon::SampleLines => {
            curve(p, &pt, (0.08, 0.85), (0.4, 0.8), (0.55, 0.25), (0.92, 0.15), Stroke::new(w * 1.8, YELLOW));
            for (x, y) in [(0.25, 0.78), (0.5, 0.55), (0.72, 0.28)] {
                p.line_segment([pt(x - 0.16, y - 0.14), pt(x + 0.16, y + 0.14)], Stroke::new(w * 1.4, PURPLE));
            }
        }
        Icon::SectionView => {
            rect(p, &pt, 0.06, 0.18, 0.94, 0.86, Color32::from_rgb(0x2A, 0x31, 0x3C), thin(DGREY));
            polyline(p, &pt, &[(0.08, 0.40), (0.4, 0.55), (0.6, 0.52), (0.92, 0.70)], Stroke::new(w * 1.4, GREEN));
            polyline(p, &pt, &[(0.16, 0.36), (0.30, 0.62), (0.70, 0.62), (0.84, 0.78)], Stroke::new(w * 1.8, RED));
        }
        Icon::PipeNetwork | Icon::Pipe | Icon::Structure => {
            p.line_segment([pt(0.22, 0.72), pt(0.78, 0.30)], Stroke::new(w * 3.0, BLUE));
            if ic != Icon::Pipe {
                for (x, y) in [(0.22, 0.72), (0.78, 0.30)] {
                    p.circle_filled(pt(x, y), side * 0.16, Color32::from_rgb(0x2A, 0x31, 0x3C));
                    p.circle_stroke(pt(x, y), side * 0.16, Stroke::new(w * 1.6, CYAN));
                }
            }
        }
        Icon::PressureNetwork => {
            p.line_segment([pt(0.08, 0.6), pt(0.92, 0.6)], Stroke::new(w * 3.0, CYAN));
            p.line_segment([pt(0.5, 0.6), pt(0.5, 0.2)], Stroke::new(w * 3.0, CYAN));
            poly_fill(p, &pt, &[(0.5, 0.04), (0.64, 0.26), (0.5, 0.34), (0.36, 0.26)], BLUE);
            poly_fill(p, &pt, &[(0.70, 0.52), (0.82, 0.68), (0.82, 0.52), (0.70, 0.68)], RED);
        }
        Icon::Layers => {
            for (k, c) in [(0.0, BLUE), (0.18, GREEN), (0.36, YELLOW)] {
                poly_fill(p, &pt, &[(0.5, 0.18 + k), (0.92, 0.36 + k), (0.5, 0.54 + k), (0.08, 0.36 + k)], c);
            }
        }
        Icon::Rect => {
            p.add(Shape::closed_line(vec![pt(0.12, 0.25), pt(0.88, 0.25), pt(0.88, 0.75), pt(0.12, 0.75)], s(WHITE)));
            for (x, y) in [(0.12, 0.75), (0.88, 0.25)] {
                rect(p, &pt, x - 0.07, y - 0.07, x + 0.07, y + 0.07, BLUE, Stroke::NONE);
            }
        }
        Icon::Polygon => {
            let v: Vec<Pos2> = (0..6).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 6.0;
                pt(0.5 + 0.38 * a.cos(), 0.5 + 0.38 * a.sin())
            }).collect();
            p.add(Shape::closed_line(v, s(WHITE)));
        }
        Icon::Offset => {
            polyline(p, &pt, &[(0.1, 0.7), (0.4, 0.35), (0.9, 0.35)], s(WHITE));
            polyline(p, &pt, &[(0.1, 0.92), (0.48, 0.55), (0.9, 0.55)], s(CYAN));
        }
        Icon::Trim => {
            p.line_segment([pt(0.65, 0.1), pt(0.65, 0.9)], s(YELLOW));
            p.line_segment([pt(0.1, 0.5), pt(0.65, 0.5)], s(WHITE));
            p.line_segment([pt(0.65, 0.5), pt(0.92, 0.5)], Stroke::new(w, Color32::from_rgb(0xF0, 0x60, 0x60)));
            p.line_segment([pt(0.72, 0.4), pt(0.88, 0.6)], thin(Color32::from_rgb(0xF0, 0x60, 0x60)));
            p.line_segment([pt(0.72, 0.6), pt(0.88, 0.4)], thin(Color32::from_rgb(0xF0, 0x60, 0x60)));
        }
        Icon::Extend => {
            p.line_segment([pt(0.85, 0.1), pt(0.85, 0.9)], s(YELLOW));
            p.line_segment([pt(0.1, 0.5), pt(0.45, 0.5)], s(WHITE));
            p.line_segment([pt(0.45, 0.5), pt(0.78, 0.5)], Stroke::new(w, CYAN));
            arrowhead(p, &pt, (0.82, 0.5), (1.0, 0.0), 0.16, CYAN);
        }
        Icon::Fillet => {
            polyline(p, &pt, &[(0.15, 0.9), (0.15, 0.45)], s(WHITE));
            curve(p, &pt, (0.15, 0.45), (0.15, 0.15), (0.45, 0.15), (0.45, 0.15), s(CYAN));
            polyline(p, &pt, &[(0.45, 0.15), (0.9, 0.15)], s(WHITE));
        }
        Icon::Break => {
            p.line_segment([pt(0.08, 0.6), pt(0.42, 0.4)], s(WHITE));
            p.line_segment([pt(0.58, 0.6), pt(0.92, 0.4)], s(WHITE));
            rect(p, &pt, 0.44, 0.44, 0.56, 0.56, Color32::from_rgb(0xF0, 0x60, 0x60), Stroke::NONE);
        }
        Icon::Join => {
            polyline(p, &pt, &[(0.08, 0.7), (0.5, 0.3), (0.92, 0.7)], s(WHITE));
            rect(p, &pt, 0.43, 0.23, 0.57, 0.37, GREEN, Stroke::NONE);
        }
        Icon::Explode => {
            for d in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                p.line_segment([pt(0.5 + d.0 * 0.12, 0.5 + d.1 * 0.12), pt(0.5 + d.0 * 0.38, 0.5 + d.1 * 0.38)], s(YELLOW));
            }
            rect(p, &pt, 0.42, 0.42, 0.58, 0.58, Color32::from_rgb(0xF0, 0x8A, 0x40), Stroke::NONE);
        }
        Icon::ArrayRect => {
            for i in 0..3 {
                for j in 0..3 {
                    let (x, y) = (0.12 + i as f32 * 0.28, 0.12 + j as f32 * 0.28);
                    rect(p, &pt, x, y, x + 0.2, y + 0.2, if i + j == 0 { WHITE } else { GREY }, Stroke::NONE);
                }
            }
        }
        Icon::ArrayPolar => {
            for i in 0..8 {
                let a = std::f32::consts::TAU * i as f32 / 8.0;
                let (x, y) = (0.5 + 0.34 * a.cos(), 0.5 + 0.34 * a.sin());
                rect(p, &pt, x - 0.07, y - 0.07, x + 0.07, y + 0.07, if i == 0 { WHITE } else { GREY }, Stroke::NONE);
            }
            rect(p, &pt, 0.46, 0.46, 0.54, 0.54, YELLOW, Stroke::NONE);
        }
        Icon::List | Icon::IdPoint => {
            rect(p, &pt, 0.18, 0.08, 0.82, 0.92, WHITE, thin(DGREY));
            for k in 0..4 {
                let y = 0.25 + k as f32 * 0.17;
                p.line_segment([pt(0.3, y), pt(0.7, y)], thin(DGREY));
            }
            if ic == Icon::IdPoint {
                p.circle_filled(pt(0.75, 0.75), side * 0.12, Color32::from_rgb(0xF0, 0x60, 0x60));
            }
        }
        Icon::Purge => {
            poly_fill(p, &pt, &[(0.25, 0.3), (0.75, 0.3), (0.68, 0.92), (0.32, 0.92)], GREY);
            rect(p, &pt, 0.18, 0.2, 0.82, 0.3, DGREY, Stroke::NONE);
            rect(p, &pt, 0.4, 0.1, 0.6, 0.2, DGREY, Stroke::NONE);
        }
        Icon::Traverse => {
            polyline(p, &pt, &[(0.12, 0.85), (0.3, 0.3), (0.7, 0.18), (0.88, 0.7)], s(Color32::from_rgb(0xD0, 0x70, 0xF0)));
            for (x, y) in [(0.12, 0.85), (0.3, 0.3), (0.7, 0.18), (0.88, 0.7)] {
                p.add(Shape::convex_polygon(vec![pt(x, y - 0.08), pt(x - 0.07, y + 0.05), pt(x + 0.07, y + 0.05)], YELLOW, Stroke::NONE));
            }
        }
        Icon::Figures => {
            polyline(p, &pt, &[(0.1, 0.8), (0.35, 0.55), (0.6, 0.6), (0.9, 0.25)], s(CYAN));
            for (x, y) in [(0.1, 0.8), (0.35, 0.55), (0.6, 0.6), (0.9, 0.25)] {
                p.circle_filled(pt(x, y), side * 0.06, GREEN);
            }
        }
        Icon::Rail | Icon::Cant => {
            p.line_segment([pt(0.32, 0.05), pt(0.32, 0.95)], s(GREY));
            p.line_segment([pt(0.68, 0.05), pt(0.68, 0.95)], s(GREY));
            for k in 0..5 {
                let y = 0.12 + k as f32 * 0.19;
                rect(p, &pt, 0.18, y, 0.82, y + 0.07, BROWN, Stroke::NONE);
            }
            if ic == Icon::Cant {
                p.line_segment([pt(0.1, 0.9), pt(0.9, 0.7)], s(YELLOW));
            }
        }
        Icon::Hatch => {
            rect(p, &pt, 0.12, 0.12, 0.88, 0.88, Color32::TRANSPARENT, s(WHITE));
            for k in 1..6 {
                let t = k as f32 * 0.25;
                let a = if t <= 0.76 { (0.12, 0.12 + t) } else { (0.12 + t - 0.76, 0.88) };
                let b = if t <= 0.76 { (0.12 + t, 0.12) } else { (0.88, 0.12 + t - 0.76) };
                p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], thin(CYAN));
            }
        }
        Icon::Ellipse => {
            let v: Vec<(f32, f32)> = (0..=32).map(|k| (k as f32 / 32.0 * std::f32::consts::TAU).sin_cos()).map(|(a, b)| (0.5 + 0.42 * b, 0.5 + 0.24 * a)).collect();
            polyline(p, &pt, &v, s(WHITE));
            p.circle_filled(pt(0.5, 0.5), w * 1.3, CYAN);
        }
        Icon::Spline => {
            curve(p, &pt, (0.08, 0.8), (0.3, -0.2), (0.65, 1.25), (0.92, 0.2), s(WHITE));
            for q in [(0.08, 0.8), (0.92, 0.2)] {
                p.circle_filled(pt(q.0, q.1), w * 1.6, CYAN);
            }
        }
        Icon::Cloud => {
            let v: Vec<(f32, f32)> = (0..=64).map(|k| k as f32 / 64.0 * std::f32::consts::TAU).map(|a| {
                let r = 0.33 + 0.09 * (a * 4.0).sin().abs();
                (0.5 + r * a.cos() * 1.08, 0.5 + r * a.sin() * 0.9)
            }).collect();
            polyline(p, &pt, &v, s(YELLOW));
        }
        Icon::Leader => {
            polyline(p, &pt, &[(0.12, 0.85), (0.5, 0.4), (0.62, 0.4)], s(WHITE));
            arrowhead(p, &pt, (0.1, 0.88), (-0.65, 0.76), 0.24, CYAN);
            p.text(pt(0.78, 0.4), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(side * 0.5), WHITE);
        }
        Icon::Chamfer => {
            polyline(p, &pt, &[(0.12, 0.9), (0.12, 0.45)], s(WHITE));
            polyline(p, &pt, &[(0.12, 0.45), (0.45, 0.12)], s(CYAN));
            polyline(p, &pt, &[(0.45, 0.12), (0.9, 0.12)], s(WHITE));
        }
        Icon::Stretch => {
            rect(p, &pt, 0.1, 0.28, 0.55, 0.72, Color32::TRANSPARENT, s(WHITE));
            rect(p, &pt, 0.42, 0.16, 0.7, 0.84, Color32::from_rgba_unmultiplied(0x6C, 0xC8, 0x6A, 50), thin(GREEN));
            p.line_segment([pt(0.55, 0.5), pt(0.85, 0.5)], s(CYAN));
            arrowhead(p, &pt, (0.96, 0.5), (1.0, 0.0), 0.2, CYAN);
        }
        Icon::AlignObj => {
            p.line_segment([pt(0.08, 0.86), pt(0.92, 0.6)], s(YELLOW));
            poly_fill(p, &pt, &[(0.2, 0.42), (0.68, 0.27), (0.78, 0.55), (0.3, 0.7)], BLUE);
        }
        Icon::Grading => {
            poly_fill(p, &pt, &[(0.04, 0.88), (0.3, 0.42), (0.7, 0.42), (0.96, 0.88)], Color32::from_rgb(0x9A, 0x6B, 0x3A));
            p.line_segment([pt(0.3, 0.42), pt(0.7, 0.42)], Stroke::new(w * 2.2, WHITE));
            for x in [0.14, 0.24, 0.76, 0.86] {
                let y = if x < 0.5 { 0.88 - (x - 0.04) / 0.26 * 0.46 } else { 0.88 - (0.96 - x) / 0.26 * 0.46 };
                p.line_segment([pt(x, y), pt(x, 0.88)], thin(YELLOW));
            }
        }
        Icon::Catchment => {
            poly_fill(p, &pt, &[(0.5, 0.95), (0.12, 0.6), (0.18, 0.2), (0.5, 0.06), (0.84, 0.2), (0.88, 0.6)], Color32::from_rgba_unmultiplied(0x6C, 0xC8, 0x6A, 90));
            p.add(Shape::closed_line(vec![pt(0.5, 0.95), pt(0.12, 0.6), pt(0.18, 0.2), pt(0.5, 0.06), pt(0.84, 0.2), pt(0.88, 0.6)], s(GREEN)));
            polyline(p, &pt, &[(0.5, 0.95), (0.5, 0.6), (0.36, 0.3)], s(CYAN));
            polyline(p, &pt, &[(0.5, 0.6), (0.68, 0.32)], s(CYAN));
        }
        Icon::Parcel | Icon::SplitParcel => {
            let v = [(0.1, 0.25), (0.62, 0.1), (0.92, 0.5), (0.7, 0.9), (0.16, 0.82)];
            poly_fill(p, &pt, &v, Color32::from_rgba_unmultiplied(0xE8, 0xB8, 0x4A, 80));
            p.add(Shape::closed_line(v.iter().map(|q| pt(q.0, q.1)).collect(), s(YELLOW)));
            if ic == Icon::SplitParcel {
                p.line_segment([pt(0.36, 0.17), pt(0.45, 0.87)], s(CYAN));
            } else {
                for q in v {
                    p.circle_filled(pt(q.0, q.1), w * 1.4, WHITE);
                }
            }
        }
        Icon::Table => {
            rect(p, &pt, 0.08, 0.14, 0.92, 0.86, Color32::TRANSPARENT, s(WHITE));
            rect(p, &pt, 0.08, 0.14, 0.92, 0.36, BLUE, Stroke::NONE);
            for y in [0.36, 0.53, 0.7] {
                p.line_segment([pt(0.08, y), pt(0.92, y)], thin(WHITE));
            }
            p.line_segment([pt(0.42, 0.36), pt(0.42, 0.86)], thin(WHITE));
        }
        Icon::Superelevation => {
            p.line_segment([pt(0.06, 0.78), pt(0.94, 0.38)], Stroke::new(w * 2.2, WHITE));
            p.line_segment([pt(0.06, 0.78), pt(0.94, 0.78)], thin(MUTED_LINE));
            p.line_segment([pt(0.5, 0.2), pt(0.5, 0.9)], thin(YELLOW));
            p.text(pt(0.76, 0.66), egui::Align2::CENTER_CENTER, "e", egui::FontId::proportional(side * 0.36), CYAN);
        }
        Icon::Sheets => {
            rect(p, &pt, 0.26, 0.06, 0.94, 0.7, Color32::from_rgb(0xB8, 0xC2, 0xD0), thin(DGREY));
            rect(p, &pt, 0.08, 0.24, 0.76, 0.92, WHITE, thin(DGREY));
            curve(p, &pt, (0.14, 0.5), (0.3, 0.3), (0.5, 0.6), (0.7, 0.36), thin(Color32::from_rgb(0xD0, 0x30, 0x30)));
            p.line_segment([pt(0.08, 0.6), pt(0.76, 0.6)], thin(DGREY));
            polyline(p, &pt, &[(0.14, 0.82), (0.32, 0.7), (0.52, 0.78), (0.7, 0.68)], thin(DGREEN));
        }
        Icon::WaterDrop => {
            poly_fill(p, &pt, &[(0.5, 0.08), (0.75, 0.5), (0.72, 0.72), (0.5, 0.9), (0.28, 0.72), (0.25, 0.5)], BLUE);
            p.circle_filled(pt(0.42, 0.62), side * 0.07, WHITE);
        }
        Icon::Transparent => {
            p.add(Shape::closed_line(vec![pt(0.1, 0.2), pt(0.9, 0.2), pt(0.9, 0.8), pt(0.1, 0.8)], thin(GREY)));
            p.text(pt(0.5, 0.5), egui::Align2::CENTER_CENTER, "'", egui::FontId::proportional(side * 0.7), YELLOW);
        }
        Icon::Line => {
            p.line_segment([pt(0.15, 0.85), pt(0.85, 0.15)], s(WHITE));
            for (x, y) in [(0.15, 0.85), (0.85, 0.15)] {
                rect(p, &pt, x - 0.07, y - 0.07, x + 0.07, y + 0.07, BLUE, Stroke::NONE);
            }
        }
        Icon::Polyline => {
            polyline(p, &pt, &[(0.1, 0.8), (0.35, 0.3), (0.6, 0.65), (0.9, 0.2)], s(WHITE));
            for (x, y) in [(0.1, 0.8), (0.35, 0.3), (0.6, 0.65), (0.9, 0.2)] {
                rect(p, &pt, x - 0.06, y - 0.06, x + 0.06, y + 0.06, BLUE, Stroke::NONE);
            }
        }
        Icon::Circle => {
            p.circle_stroke(pt(0.5, 0.5), side * 0.36, s(WHITE));
            rect(p, &pt, 0.44, 0.44, 0.56, 0.56, BLUE, Stroke::NONE);
        }
        Icon::Arc => {
            curve(p, &pt, (0.12, 0.8), (0.12, 0.2), (0.88, 0.2), (0.88, 0.8), s(WHITE));
            for (x, y) in [(0.12, 0.8), (0.5, 0.35), (0.88, 0.8)] {
                rect(p, &pt, x - 0.06, y - 0.06, x + 0.06, y + 0.06, BLUE, Stroke::NONE);
            }
        }
        Icon::Text => {
            p.text(pt(0.5, 0.52), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(side * 0.82), WHITE);
        }
        Icon::Dim => {
            p.line_segment([pt(0.1, 0.25), pt(0.1, 0.8)], thin(GREY));
            p.line_segment([pt(0.9, 0.25), pt(0.9, 0.8)], thin(GREY));
            p.line_segment([pt(0.1, 0.5), pt(0.9, 0.5)], s(YELLOW));
            arrowhead(p, &pt, (0.1, 0.5), (-1.0, 0.0), 0.16, YELLOW);
            arrowhead(p, &pt, (0.9, 0.5), (1.0, 0.0), 0.16, YELLOW);
        }
        Icon::Move | Icon::Pan => {
            let c = if ic == Icon::Pan { GREY } else { WHITE };
            p.line_segment([pt(0.5, 0.12), pt(0.5, 0.88)], s(c));
            p.line_segment([pt(0.12, 0.5), pt(0.88, 0.5)], s(c));
            for d in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
                arrowhead(p, &pt, (0.5 + d.0 * 0.42, 0.5 + d.1 * 0.42), d, 0.18, c);
            }
        }
        Icon::Copy => {
            rect(p, &pt, 0.1, 0.1, 0.6, 0.6, Color32::TRANSPARENT, thin(GREY));
            rect(p, &pt, 0.4, 0.4, 0.9, 0.9, Color32::from_rgb(0x2A, 0x31, 0x3C), s(WHITE));
        }
        Icon::Rotate => {
            curve(p, &pt, (0.2, 0.6), (0.2, 0.15), (0.8, 0.15), (0.82, 0.5), s(WHITE));
            arrowhead(p, &pt, (0.82, 0.62), (0.0, 1.0), 0.2, WHITE);
            p.circle_filled(pt(0.5, 0.62), side * 0.07, BLUE);
        }
        Icon::Scale => {
            rect(p, &pt, 0.1, 0.5, 0.45, 0.9, Color32::TRANSPARENT, thin(GREY));
            rect(p, &pt, 0.1, 0.1, 0.9, 0.9, Color32::TRANSPARENT, s(WHITE));
            p.line_segment([pt(0.45, 0.5), pt(0.8, 0.2)], thin(YELLOW));
            arrowhead(p, &pt, (0.84, 0.16), (1.0, -1.0), 0.16, YELLOW);
        }
        Icon::Mirror => {
            p.line_segment([pt(0.5, 0.05), pt(0.5, 0.95)], Stroke::new(w, YELLOW));
            poly_fill(p, &pt, &[(0.1, 0.75), (0.4, 0.25), (0.4, 0.75)], WHITE);
            p.add(Shape::closed_line(vec![pt(0.9, 0.75), pt(0.6, 0.25), pt(0.6, 0.75)], thin(GREY)));
        }
        Icon::Erase => {
            poly_fill(p, &pt, &[(0.15, 0.6), (0.55, 0.2), (0.85, 0.5), (0.45, 0.9)], Color32::from_rgb(0xF0, 0x8A, 0x9A));
            poly_fill(p, &pt, &[(0.15, 0.6), (0.33, 0.42), (0.63, 0.72), (0.45, 0.9)], WHITE);
        }
        Icon::Distance => {
            rect(p, &pt, 0.05, 0.38, 0.95, 0.62, YELLOW, thin(BROWN));
            for k in 1..8 {
                let x = 0.05 + k as f32 * 0.1125;
                p.line_segment([pt(x, 0.38), pt(x, if k % 2 == 0 { 0.52 } else { 0.47 })], thin(BROWN));
            }
        }
        Icon::Area => {
            poly_fill(p, &pt, &[(0.1, 0.8), (0.25, 0.2), (0.85, 0.3), (0.9, 0.85)], Color32::from_rgba_unmultiplied(0x3D, 0x8B, 0xE0, 120));
            p.add(Shape::closed_line(vec![pt(0.1, 0.8), pt(0.25, 0.2), pt(0.85, 0.3), pt(0.9, 0.85)], s(CYAN)));
        }
        Icon::Spot | Icon::StationOffset => {
            if ic == Icon::Spot {
                tri_mesh(p, &pt, w);
            } else {
                curve(p, &pt, (0.05, 0.85), (0.4, 0.85), (0.4, 0.2), (0.95, 0.2), Stroke::new(w * 1.8, YELLOW));
            }
            p.circle_stroke(pt(0.6, 0.42), side * 0.2, Stroke::new(w * 1.6, WHITE));
            p.line_segment([pt(0.6, 0.12), pt(0.6, 0.72)], thin(WHITE));
            p.line_segment([pt(0.3, 0.42), pt(0.9, 0.42)], thin(WHITE));
        }
        Icon::Quantities => {
            rect(p, &pt, 0.15, 0.08, 0.85, 0.92, GREY, thin(DGREY));
            rect(p, &pt, 0.24, 0.16, 0.76, 0.34, Color32::from_rgb(0x3E, 0x5A, 0x3E), Stroke::NONE);
            for (i, j) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)] {
                let x = 0.26 + i as f32 * 0.18;
                let y = 0.44 + j as f32 * 0.16;
                rect(p, &pt, x, y, x + 0.12, y + 0.1, WHITE, Stroke::NONE);
            }
        }
        Icon::Hydrology => {
            for (x, y) in [(0.3, 0.2), (0.6, 0.15), (0.45, 0.45), (0.75, 0.42)] {
                p.line_segment([pt(x, y), pt(x - 0.06, y + 0.14)], s(BLUE));
            }
            curve(p, &pt, (0.05, 0.75), (0.3, 0.62), (0.6, 0.92), (0.95, 0.72), Stroke::new(w * 2.0, CYAN));
        }
        Icon::Interference => {
            p.line_segment([pt(0.1, 0.3), pt(0.9, 0.7)], Stroke::new(w * 2.6, BLUE));
            p.line_segment([pt(0.1, 0.7), pt(0.9, 0.3)], Stroke::new(w * 2.6, CYAN));
            p.circle_stroke(pt(0.5, 0.5), side * 0.16, Stroke::new(w * 1.6, RED));
        }
        Icon::ZoomExtents | Icon::ZoomWindow => {
            p.circle_stroke(pt(0.42, 0.42), side * 0.26, s(WHITE));
            p.line_segment([pt(0.61, 0.61), pt(0.9, 0.9)], Stroke::new(w * 2.6, WHITE));
            if ic == Icon::ZoomExtents {
                for (a, b) in [((0.30, 0.42), (0.54, 0.42)), ((0.42, 0.30), (0.42, 0.54))] {
                    p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], thin(CYAN));
                }
            } else {
                rect(p, &pt, 0.30, 0.32, 0.54, 0.52, Color32::TRANSPARENT, thin(CYAN));
            }
        }
        Icon::View3d => {
            poly_fill(p, &pt, &[(0.5, 0.1), (0.9, 0.3), (0.5, 0.5), (0.1, 0.3)], Color32::from_rgb(0x9A, 0xC8, 0xF0));
            poly_fill(p, &pt, &[(0.1, 0.3), (0.5, 0.5), (0.5, 0.92), (0.1, 0.72)], BLUE);
            poly_fill(p, &pt, &[(0.5, 0.5), (0.9, 0.3), (0.9, 0.72), (0.5, 0.92)], Color32::from_rgb(0x2B, 0x63, 0xA8));
        }
        Icon::Block | Icon::InsertBlock | Icon::EditBlock => {
            for (x, y) in [(0.10, 0.12), (0.46, 0.12), (0.10, 0.48), (0.46, 0.48)] {
                rect(p, &pt, x, y, x + 0.30, y + 0.30, Color32::from_rgba_unmultiplied(0x3D, 0x8B, 0xE0, 110), thin(CYAN));
            }
            match ic {
                Icon::InsertBlock => {
                    p.line_segment([pt(0.74, 0.62), pt(0.74, 0.96)], Stroke::new(w * 2.2, GREEN));
                    p.line_segment([pt(0.57, 0.79), pt(0.91, 0.79)], Stroke::new(w * 2.2, GREEN));
                }
                Icon::EditBlock => {
                    p.add(Shape::line(vec![pt(0.55, 0.93), pt(0.60, 0.76), pt(0.86, 0.50), pt(0.96, 0.60), pt(0.70, 0.88), pt(0.55, 0.93)], s(YELLOW)));
                }
                _ => {}
            }
        }
        Icon::Xref => {
            rect(p, &pt, 0.08, 0.10, 0.62, 0.70, Color32::from_rgb(0x2A, 0x31, 0x3C), thin(GREY));
            polyline(p, &pt, &[(0.16, 0.55), (0.32, 0.34), (0.54, 0.44)], thin(GREY));
            for (x, y) in [(0.52, 0.66), (0.72, 0.80)] {
                rect(p, &pt, x, y - 0.10, x + 0.24, y + 0.08, Color32::TRANSPARENT, Stroke::new(w * 1.8, YELLOW));
            }
        }
        Icon::Satellite => {
            p.circle_filled(pt(0.5, 0.5), side * 0.42, Color32::from_rgb(0x2B, 0x63, 0xA8));
            poly_fill(p, &pt, &[(0.22, 0.34), (0.44, 0.16), (0.56, 0.32), (0.44, 0.52), (0.28, 0.50)], GREEN);
            poly_fill(p, &pt, &[(0.56, 0.50), (0.78, 0.44), (0.80, 0.66), (0.62, 0.84), (0.52, 0.66)], DGREEN);
            p.circle_stroke(pt(0.5, 0.5), side * 0.42, thin(WHITE));
        }
        Icon::Image => {
            rect(p, &pt, 0.08, 0.16, 0.92, 0.84, Color32::from_rgb(0x9A, 0xC8, 0xF0), thin(WHITE));
            poly_fill(p, &pt, &[(0.10, 0.82), (0.36, 0.44), (0.58, 0.82)], DGREEN);
            poly_fill(p, &pt, &[(0.42, 0.82), (0.66, 0.54), (0.90, 0.82)], GREEN);
            p.circle_filled(pt(0.74, 0.32), side * 0.07, YELLOW);
        }
        Icon::PointCloud => {
            for i in 0..26 {
                let (x, k) = ((i * 37 % 100) as f32 / 100.0, (i * 53 % 100) as f32 / 100.0);
                let y = 0.88 - k * (0.25 + 0.5 * (1.0 - (x - 0.5).abs() * 1.6));
                p.circle_filled(pt(0.08 + x * 0.84, y), w * 1.15, if y < 0.45 { YELLOW } else if y < 0.68 { GREEN } else { CYAN });
            }
        }
        Icon::Junction => {
            let g = Color32::from_rgb(0x77, 0x80, 0x8C);
            rect(p, &pt, 0.36, 0.06, 0.64, 0.94, g, Stroke::NONE);
            rect(p, &pt, 0.06, 0.36, 0.94, 0.64, g, Stroke::NONE);
            for (a, b) in [((0.5, 0.08), (0.5, 0.30)), ((0.5, 0.70), (0.5, 0.92)), ((0.08, 0.5), (0.30, 0.5)), ((0.70, 0.5), (0.92, 0.5))] {
                p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], thin(YELLOW));
            }
        }
        Icon::Roundabout => {
            let g = Color32::from_rgb(0x77, 0x80, 0x8C);
            rect(p, &pt, 0.40, 0.04, 0.60, 0.96, g, Stroke::NONE);
            rect(p, &pt, 0.04, 0.40, 0.96, 0.60, g, Stroke::NONE);
            p.circle_filled(pt(0.5, 0.5), side * 0.32, g);
            p.circle_filled(pt(0.5, 0.5), side * 0.15, GREEN);
            p.circle_stroke(pt(0.5, 0.5), side * 0.235, thin(WHITE));
        }
        Icon::LabelTag | Icon::LabelStyle => {
            poly_fill(p, &pt, &[(0.10, 0.30), (0.66, 0.30), (0.92, 0.52), (0.66, 0.74), (0.10, 0.74)], Color32::from_rgb(0x2A, 0x31, 0x3C));
            p.add(Shape::closed_line(vec![pt(0.10, 0.30), pt(0.66, 0.30), pt(0.92, 0.52), pt(0.66, 0.74), pt(0.10, 0.74)], thin(YELLOW)));
            let t = if ic == Icon::LabelTag { "12.5" } else { "{ }" };
            p.text(pt(0.40, 0.52), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(side * 0.27), WHITE);
        }
        Icon::Grid => {
            for k in 0..4 {
                let v = 0.14 + k as f32 * 0.24;
                p.line_segment([pt(v, 0.1), pt(v, 0.9)], thin(GREY));
                p.line_segment([pt(0.1, v), pt(0.9, v)], thin(GREY));
            }
        }
        Icon::Dxf | Icon::LandXml | Icon::Dwg => {
            poly_fill(p, &pt, &[(0.18, 0.06), (0.64, 0.06), (0.84, 0.26), (0.84, 0.94), (0.18, 0.94)], WHITE);
            let (t, c) = match ic {
                Icon::Dxf => ("DXF", RED),
                Icon::Dwg => ("DWG", DGREEN),
                _ => ("XML", BLUE),
            };
            rect(p, &pt, 0.06, 0.48, 0.80, 0.80, c, Stroke::NONE);
            p.text(pt(0.43, 0.64), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(side * 0.28), WHITE);
        }
        Icon::Settings => {
            p.circle_stroke(pt(0.5, 0.5), side * 0.28, Stroke::new(w * 3.0, GREY));
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                p.line_segment([pt(0.5 + 0.30 * a.cos(), 0.5 + 0.30 * a.sin()), pt(0.5 + 0.44 * a.cos(), 0.5 + 0.44 * a.sin())], Stroke::new(w * 2.4, GREY));
            }
            p.circle_filled(pt(0.5, 0.5), side * 0.11, Color32::from_rgb(0x2A, 0x31, 0x3C));
        }
        Icon::Toolspace => {
            rect(p, &pt, 0.08, 0.08, 0.92, 0.92, Color32::from_rgb(0x2A, 0x31, 0x3C), thin(GREY));
            rect(p, &pt, 0.08, 0.08, 0.28, 0.92, Color32::from_rgb(0x4A, 0x55, 0x66), Stroke::NONE);
            for y in [0.25, 0.42, 0.59] {
                p.line_segment([pt(0.36, y), pt(0.82, y)], thin(GREEN));
            }
        }
        Icon::Properties => {
            rect(p, &pt, 0.12, 0.08, 0.88, 0.92, Color32::from_rgb(0x2A, 0x31, 0x3C), thin(GREY));
            for y in [0.26, 0.44, 0.62, 0.80] {
                p.line_segment([pt(0.2, y), pt(0.45, y)], thin(GREY));
                p.line_segment([pt(0.55, y), pt(0.8, y)], thin(CYAN));
            }
        }
        Icon::CommandLine => {
            rect(p, &pt, 0.06, 0.24, 0.94, 0.76, Color32::from_rgb(0x1E, 0x23, 0x2B), thin(GREY));
            polyline(p, &pt, &[(0.16, 0.38), (0.28, 0.5), (0.16, 0.62)], s(GREEN));
            p.line_segment([pt(0.34, 0.62), pt(0.56, 0.62)], s(WHITE));
        }
        Icon::Sample => {
            tri_mesh(p, &pt, w);
            curve(p, &pt, (0.05, 0.8), (0.4, 0.7), (0.5, 0.45), (0.95, 0.35), Stroke::new(w * 1.8, YELLOW));
        }
        Icon::Help => {
            p.circle_filled(pt(0.5, 0.5), side * 0.42, BLUE);
            p.text(pt(0.5, 0.52), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(side * 0.62), WHITE);
        }
        Icon::Entities => {
            p.line_segment([pt(0.1, 0.85), pt(0.5, 0.15)], thin(WHITE));
            p.circle_stroke(pt(0.65, 0.62), side * 0.24, thin(WHITE));
        }
    }
}

/// Reserva un cuadrado y pinta el ícono (para usar dentro de layouts).
pub fn icon(ui: &mut egui::Ui, ic: Icon, size: f32) -> egui::Response {
    let (r, p) = ui.allocate_painter(egui::vec2(size, size), egui::Sense::hover());
    paint(&p, r.rect, ic);
    r
}
