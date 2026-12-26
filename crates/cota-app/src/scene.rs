//! Lo que se calcula una sola vez por cambio del dibujo: cajas, índice espacial y la malla de los dibujos grandes.
use crate::canvas::Xf;
use crate::theme;
use cota_core::cad::{Prim, PrimKind};
use cota_core::geom::{BBox, P2};
use cota_core::Project;
use egui::{Color32, Pos2};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct Scene {
    pub boxes: Vec<BBox>,
    /// Posición de cada entidad en `doc.entities`.
    pub ent: HashMap<u64, usize>,
    grid: Grid,
    /// Malla de la vista actual en dibujos grandes: (centro, escala, rectángulo) y resultado.
    mesh: Option<(P2, f64, egui::Rect, Arc<egui::Mesh>, Vec<u32>)>,
}

/// Rejilla uniforme (CSR) con los índices de las primitivas que tocan cada celda.
#[derive(Default)]
struct Grid {
    o: P2,
    cell: f64,
    nx: usize,
    ny: usize,
    start: Vec<u32>,
    items: Vec<u32>,
    /// Primitivas muy grandes, o fuera de la zona principal: se revisan siempre.
    big: Vec<u32>,
}

impl Grid {
    fn build(boxes: &[BBox], core: BBox) -> Grid {
        let mut g = Grid { cell: 1.0, ..Default::default() };
        if boxes.is_empty() || core.is_empty() {
            g.big = (0..boxes.len() as u32).collect();
            return g;
        }
        let (w, h) = (core.width().max(1e-3), core.height().max(1e-3));
        let target = (boxes.len() as f64 / 4.0).clamp(16.0, 160_000.0);
        g.cell = ((w * h) / target).sqrt().max(w.max(h) / 2000.0);
        g.o = core.min;
        g.nx = ((w / g.cell).ceil() as usize).max(1);
        g.ny = ((h / g.cell).ceil() as usize).max(1);
        let mut count = vec![0u32; g.nx * g.ny + 1];
        let mut span: Vec<Option<(usize, usize, usize, usize)>> = Vec::with_capacity(boxes.len());
        for (i, b) in boxes.iter().enumerate() {
            let s = if core.contains(b.min) && core.contains(b.max) { Some(g.span(b)) } else { None }.filter(|s| (s.1 - s.0 + 1) * (s.3 - s.2 + 1) <= 64);
            match s {
                Some((x0, x1, y0, y1)) => (y0..=y1).for_each(|y| (x0..=x1).for_each(|x| count[y * g.nx + x + 1] += 1)),
                None => g.big.push(i as u32),
            }
            span.push(s);
        }
        for i in 1..count.len() {
            count[i] += count[i - 1];
        }
        g.items = vec![0; *count.last().unwrap() as usize];
        let mut at = count.clone();
        for (i, s) in span.iter().enumerate() {
            if let Some((x0, x1, y0, y1)) = *s {
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let c = &mut at[y * g.nx + x];
                        g.items[*c as usize] = i as u32;
                        *c += 1;
                    }
                }
            }
        }
        g.start = count;
        g
    }
    fn span(&self, b: &BBox) -> (usize, usize, usize, usize) {
        let f = |v: f64, o: f64, n: usize| (((v - o) / self.cell).floor().max(0.0) as usize).min(n - 1);
        (f(b.min.x, self.o.x, self.nx), f(b.max.x, self.o.x, self.nx), f(b.min.y, self.o.y, self.ny), f(b.max.y, self.o.y, self.ny))
    }
}

impl Scene {
    pub fn build(prims: &[Prim], doc: &Project) -> Scene {
        let boxes: Vec<BBox> = prims.iter().map(|p| p.bbox()).collect();
        let mut all = BBox::empty();
        boxes.iter().for_each(|b| all.merge(b));
        let core = crate::app::robust_extents(prims).unwrap_or(all);
        Scene { grid: Grid::build(&boxes, core), ent: doc.entities.iter().enumerate().map(|(i, e)| (e.id, i)).collect(), boxes, mesh: None }
    }

    /// Índices (en orden de dibujo) de las primitivas cuya caja toca `r`.
    pub fn query(&self, r: &BBox) -> Vec<u32> {
        let g = &self.grid;
        let mut out: Vec<u32> = g.big.iter().copied().filter(|i| self.boxes[*i as usize].intersects(r)).collect();
        if g.nx > 0 && !g.start.is_empty() {
            let core = BBox { min: g.o, max: P2::new(g.o.x + g.nx as f64 * g.cell, g.o.y + g.ny as f64 * g.cell) };
            if core.intersects(r) {
                let (x0, x1, y0, y1) = g.span(r);
                if (x1 - x0 + 1) * (y1 - y0 + 1) * 2 > g.nx * g.ny {
                    // casi todo: recorrer la lista completa es más barato que ordenar
                    return (0..self.boxes.len() as u32).filter(|i| self.boxes[*i as usize].intersects(r)).collect();
                }
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let c = y * g.nx + x;
                        out.extend(g.items[g.start[c] as usize..g.start[c + 1] as usize].iter().copied().filter(|i| self.boxes[*i as usize].intersects(r)));
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Dibuja de una vez miles de objetos en una sola malla de líneas finas. Lo que mide menos de un píxel se
    /// reduce a un punto y no se repite. Devuelve la malla y los textos que sí se alcanzan a leer.
    pub fn big_mesh(&mut self, prims: &[Prim], xf: &Xf, vis: &[u32]) -> (Arc<egui::Mesh>, Vec<u32>) {
        if let Some((c, s, r, m, t)) = &self.mesh {
            if *c == xf.center && *s == xf.scale && *r == xf.rect {
                return (m.clone(), t.clone());
            }
        }
        let (w, h) = (xf.rect.width().ceil() as usize + 2, xf.rect.height().ceil() as usize + 2);
        let mut seen = vec![0u64; (w * h).div_ceil(64)];
        let mut mesh = egui::Mesh::default();
        let mut texts = Vec::new();
        let mut dot = |mesh: &mut egui::Mesh, p: Pos2, c: Color32| {
            let (x, y) = ((p.x - xf.rect.left()) as i64, (p.y - xf.rect.top()) as i64);
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                return;
            }
            let i = y as usize * w + x as usize;
            if seen[i / 64] & (1 << (i % 64)) == 0 {
                seen[i / 64] |= 1 << (i % 64);
                quad(mesh, [p, p + egui::vec2(1.0, 0.0), p + egui::vec2(1.0, 1.0), p + egui::vec2(0.0, 1.0)], c);
            }
        };
        for i in vis {
            let pr = &prims[*i as usize];
            let b = &self.boxes[*i as usize];
            let c = theme::rgb(pr.color);
            let px = (b.width().max(b.height()) * xf.scale) as f32;
            if px < 1.5 {
                dot(&mut mesh, xf.to_screen(b.center()), c);
                continue;
            }
            match &pr.kind {
                PrimKind::Poly { pts, closed } => {
                    let mut prev = xf.to_screen(pts[0]);
                    let last = if *closed { pts.len() + 1 } else { pts.len() };
                    for k in 1..last {
                        let q = xf.to_screen(pts[k % pts.len()]);
                        // tramos de menos de medio píxel se funden con el siguiente
                        if (q - prev).length_sq() < 0.25 && k + 1 < last {
                            continue;
                        }
                        segment(&mut mesh, prev, q, pr.width.clamp(1.0, 2.0), c);
                        prev = q;
                    }
                }
                PrimKind::Circle { c: o, r } => {
                    let rr = (*r * xf.scale) as f32;
                    let n = ((rr * 1.5) as usize).clamp(8, 64);
                    let o = xf.to_screen(*o);
                    let at = |k: usize| {
                        let a = k as f32 / n as f32 * std::f32::consts::TAU;
                        o + egui::vec2(a.cos(), a.sin()) * rr
                    };
                    (0..n).for_each(|k| segment(&mut mesh, at(k), at(k + 1), 1.0, c));
                }
                PrimKind::Marker { p } => {
                    let s = xf.to_screen(*p);
                    segment(&mut mesh, s + egui::vec2(-3.0, -3.0), s + egui::vec2(3.0, 3.0), 1.0, c);
                    segment(&mut mesh, s + egui::vec2(-3.0, 3.0), s + egui::vec2(3.0, -3.0), 1.0, c);
                }
                // las imágenes se pintan aparte, antes de la malla
                PrimKind::Image { .. } => texts.push(*i),
                PrimKind::Tri { pts } => {
                    let base = mesh.vertices.len() as u32;
                    let c = c.linear_multiply(0.75);
                    pts.iter().for_each(|q| mesh.colored_vertex(xf.to_screen(*q), c));
                    mesh.add_triangle(base, base + 1, base + 2);
                }
                PrimKind::Text { p, h, rot, s, .. } => {
                    let hp = (*h * xf.scale * 1.38) as f32;
                    if hp >= 6.0 && texts.len() < 6000 {
                        texts.push(*i);
                    } else if hp > 1.2 {
                        // ilegible: una raya que ocupa lo mismo
                        let l = s.chars().count() as f64 * h * 0.62;
                        let q = p.add(P2::new(rot.cos(), rot.sin()).scale(l));
                        segment(&mut mesh, xf.to_screen(*p), xf.to_screen(q), 1.0, c.linear_multiply(0.6));
                    }
                }
            }
        }
        let m = Arc::new(mesh);
        self.mesh = Some((xf.center, xf.scale, xf.rect, m.clone(), texts.clone()));
        (m, texts)
    }
}

fn quad(m: &mut egui::Mesh, p: [Pos2; 4], c: Color32) {
    let b = m.vertices.len() as u32;
    p.iter().for_each(|q| m.colored_vertex(*q, c));
    m.add_triangle(b, b + 1, b + 2);
    m.add_triangle(b, b + 2, b + 3);
}

fn segment(m: &mut egui::Mesh, a: Pos2, b: Pos2, w: f32, c: Color32) {
    let d = b - a;
    let l = d.length();
    if l < 1e-3 || !l.is_finite() {
        return;
    }
    let n = egui::vec2(-d.y, d.x) * (w / 2.0 / l);
    quad(m, [a + n, b + n, b - n, a - n], c);
}
