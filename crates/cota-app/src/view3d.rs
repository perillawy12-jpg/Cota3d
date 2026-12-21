//! Visor 3D orbitable (software): superficies sombreadas, corredores, redes y alineamientos.
use crate::app::App;
use crate::theme;
use cota_core::geom::P3;
use cota_core::profile::ProfileKind;
use egui::{Color32, Pos2, Shape, Stroke};

pub struct View3d {
    pub open: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub vexag: f32,
    pub pan: egui::Vec2,
    pub show_surfaces: bool,
    pub show_networks: bool,
    pub show_alignments: bool,
    pub wire: bool,
}

impl Default for View3d {
    fn default() -> Self {
        View3d { open: false, yaw: -0.7, pitch: 0.75, zoom: 1.0, vexag: 2.0, pan: egui::Vec2::ZERO, show_surfaces: true, show_networks: true, show_alignments: true, wire: false }
    }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.view3d.open {
        return;
    }
    let mut open = true;
    egui::Window::new("Visor 3D").open(&mut open).default_size([820.0, 560.0]).resizable(true).show(ctx, |ui| {
        let v = &mut app.view3d;
        ui.horizontal(|ui| {
            ui.label("Exageración vertical");
            ui.add(egui::Slider::new(&mut v.vexag, 1.0..=10.0));
            ui.checkbox(&mut v.show_surfaces, "Superficies");
            ui.checkbox(&mut v.wire, "Malla");
            ui.checkbox(&mut v.show_networks, "Redes");
            ui.checkbox(&mut v.show_alignments, "Ejes");
            if ui.button("Restablecer").clicked() {
                let o = v.open;
                *v = View3d::default();
                v.open = o;
            }
        });
        ui.label(egui::RichText::new("Arrastre con el botón izquierdo para orbitar, derecho para desplazar, rueda para acercar.").color(theme::MUTED).size(11.0));
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let r = resp.rect;
        painter.rect_filled(r, 0.0, Color32::from_rgb(0x16, 0x1A, 0x1F));
        if resp.dragged_by(egui::PointerButton::Primary) {
            let d = resp.drag_delta();
            v.yaw += d.x * 0.008;
            v.pitch = (v.pitch + d.y * 0.008).clamp(0.05, 1.55);
        }
        if resp.dragged_by(egui::PointerButton::Secondary) {
            v.pan += resp.drag_delta();
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            v.zoom = (v.zoom * (s * 0.002).exp()).clamp(0.05, 50.0);
        }
        // extensión del modelo
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut acc = |p: P3| {
            lo[0] = lo[0].min(p.x);
            lo[1] = lo[1].min(p.y);
            lo[2] = lo[2].min(p.z);
            hi[0] = hi[0].max(p.x);
            hi[1] = hi[1].max(p.y);
            hi[2] = hi[2].max(p.z);
        };
        for s in &app.doc.surfaces {
            for p in &s.tin.vertices {
                acc(*p);
            }
        }
        for n in &app.doc.pipe_networks {
            for s in &n.structures {
                acc(s.p.with_z(s.rim));
            }
        }
        if !lo[0].is_finite() {
            painter.text(r.center(), egui::Align2::CENTER_CENTER, "No hay objetos 3D (cree una superficie)", egui::FontId::proportional(14.0), theme::MUTED);
            return;
        }
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let size = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1.0);
        let (sy, cy) = (v.yaw as f64).sin_cos();
        let (sp, cp) = (v.pitch as f64).sin_cos();
        let scale = (r.width().min(r.height()) as f64 / size) * 0.85 * v.zoom as f64;
        let vex = v.vexag as f64;
        let center = r.center() + v.pan;
        // proyección ortográfica: devuelve (pantalla, profundidad)
        let proj = |p: P3| -> (Pos2, f64) {
            let x = p.x - c[0];
            let y = p.y - c[1];
            let z = (p.z - c[2]) * vex;
            let xr = x * cy - y * sy;
            let yr = x * sy + y * cy;
            let up = yr * sp + z * cp;
            let depth = z * sp - yr * cp;
            (Pos2::new(center.x + (xr * scale) as f32, center.y - (up * scale) as f32), depth)
        };
        let light = {
            let l = [0.4f64, 0.5, 0.75];
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            [l[0] / n, l[1] / n, l[2] / n]
        };
        let mut tris: Vec<(f64, [Pos2; 3], Color32)> = Vec::new();
        if v.show_surfaces {
            for s in &app.doc.surfaces {
                let n = s.tin.triangles.len();
                let step = (n / 60_000).max(1);
                let st = s.tin.stats();
                let zr = (st.max_z - st.min_z).max(1e-6);
                let is_design = s.name.starts_with("Rasante");
                for i in (0..n).step_by(step) {
                    let t = s.tin.tri(i);
                    let a = t[1].sub(t[0]);
                    let b = t[2].sub(t[0]);
                    let mut nn = P3::new(a.y * b.z * vex - a.z * vex * b.y, a.z * vex * b.x - a.x * b.z * vex, a.x * b.y - a.y * b.x);
                    if nn.z < 0.0 {
                        nn = P3::new(-nn.x, -nn.y, -nn.z);
                    }
                    let l = nn.len().max(1e-12);
                    let shade = ((nn.x * light[0] + nn.y * light[1] + nn.z * light[2]) / l).clamp(0.15, 1.0);
                    let zm = (t[0].z + t[1].z + t[2].z) / 3.0;
                    let base = if is_design { [190.0, 190.0, 200.0] } else {
                        let k = cota_core::surface::ramp((zm - st.min_z) / zr);
                        [k[0] as f64, k[1] as f64, k[2] as f64]
                    };
                    let col = Color32::from_rgb((base[0] * shade) as u8, (base[1] * shade) as u8, (base[2] * shade) as u8);
                    let (p0, d0) = proj(t[0]);
                    let (p1, d1) = proj(t[1]);
                    let (p2, d2) = proj(t[2]);
                    tris.push(((d0 + d1 + d2) / 3.0, [p0, p1, p2], col));
                }
            }
        }
        tris.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let p = painter.with_clip_rect(r);
        // una sola malla de triángulos (sin suavizado de bordes, que deforma los triángulos delgados)
        let mut mesh = egui::Mesh::default();
        for (_, pts, col) in &tris {
            let base = mesh.vertices.len() as u32;
            for q in pts {
                mesh.colored_vertex(*q, *col);
            }
            mesh.add_triangle(base, base + 1, base + 2);
        }
        p.add(Shape::mesh(mesh));
        if v.wire {
            for (_, pts, _) in &tris {
                p.add(Shape::closed_line(pts.to_vec(), Stroke::new(0.4, Color32::from_black_alpha(110))));
            }
        }
        if v.show_networks {
            for n in &app.doc.pipe_networks {
                for pp in &n.pipes {
                    let (Some(a), Some(b)) = (n.structure(pp.from), n.structure(pp.to)) else { continue };
                    let (sa, _) = proj(a.p.with_z(pp.inv_start + pp.diameter / 2.0));
                    let (sb, _) = proj(b.p.with_z(pp.inv_end + pp.diameter / 2.0));
                    p.line_segment([sa, sb], Stroke::new(3.0, Color32::from_rgb(70, 120, 255)));
                }
                for s in &n.structures {
                    let inv = n.structure_invert(s.id).unwrap_or(s.rim - 1.5);
                    let (top, _) = proj(s.p.with_z(s.rim));
                    let (bot, _) = proj(s.p.with_z(inv));
                    p.line_segment([top, bot], Stroke::new(4.0, Color32::from_rgb(150, 170, 255)));
                }
            }
            for n in &app.doc.pressure_networks {
                for pp in &n.pipes {
                    let (Some(a), Some(b)) = (n.node(pp.from), n.node(pp.to)) else { continue };
                    let (sa, _) = proj(a.p.with_z(n.centerline_z(a, pp.diameter)));
                    let (sb, _) = proj(b.p.with_z(n.centerline_z(b, pp.diameter)));
                    p.line_segment([sa, sb], Stroke::new(2.5, Color32::from_rgb(40, 200, 220)));
                }
            }
        }
        if v.show_alignments {
            for a in &app.doc.alignments {
                let lay = app.doc.profiles.iter().find(|p| p.alignment_id == a.id && matches!(p.kind, ProfileKind::Layout { .. }));
                let grd = app.doc.profiles.iter().find(|p| p.alignment_id == a.id);
                let prof = lay.or(grd);
                let mut pts = Vec::new();
                let mut st = a.start_station;
                while st <= a.end_station() {
                    if let (Some((q, _)), Some(z)) = (a.point_at(st, 0.0), prof.and_then(|p| p.elevation_at(st))) {
                        pts.push(proj(q.with_z(z + 0.05)).0);
                    }
                    st += 2.0;
                }
                if pts.len() >= 2 {
                    p.add(Shape::line(pts, Stroke::new(2.5, Color32::from_rgb(240, 80, 70))));
                }
            }
        }
        p.text(r.left_bottom() + egui::vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, format!("{} triángulos dibujados · exag. {:.1}x", tris.len(), v.vexag), egui::FontId::proportional(11.0), theme::MUTED);
    });
    if !open {
        app.view3d.open = false;
    }
}
