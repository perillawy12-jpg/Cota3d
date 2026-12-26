//! Tema visual propio de Cota 3D (oscuro, acento cian-verde).
use egui::{Color32, Stroke, Visuals};

pub const BG_CANVAS: Color32 = Color32::from_rgb(0x21, 0x27, 0x30);
pub const PANEL: Color32 = Color32::from_rgb(0x3A, 0x42, 0x4F);
pub const PANEL_DARK: Color32 = Color32::from_rgb(0x2B, 0x31, 0x3B);
pub const TITLEBAR: Color32 = Color32::from_rgb(0x23, 0x28, 0x30);
pub const RIBBON: Color32 = Color32::from_rgb(0x3A, 0x42, 0x4F);
pub const RIBBON_TITLE: Color32 = Color32::from_rgb(0x31, 0x38, 0x43);
pub const TABSTRIP: Color32 = Color32::from_rgb(0x2B, 0x31, 0x3B);
pub const BORDER: Color32 = Color32::from_rgb(0x4C, 0x55, 0x63);
pub const HOVER: Color32 = Color32::from_rgb(0x4A, 0x55, 0x66);
pub const HOVER_BORDER: Color32 = Color32::from_rgb(0x6A, 0x86, 0xB0);
pub const TEXT: Color32 = Color32::from_rgb(0xEE, 0xF0, 0xF3);
pub const MUTED: Color32 = Color32::from_rgb(0xA9, 0xB1, 0xBD);
pub const ACCENT: Color32 = Color32::from_rgb(0x3B, 0x9B, 0xEB);
/// Botón principal: contraste 5.9:1 con texto blanco.
pub const PRIMARY: Color32 = Color32::from_rgb(0x1E, 0x62, 0xB0);
pub const LOGO: Color32 = Color32::from_rgb(0x1F, 0x8F, 0x7E);
pub const WARN: Color32 = Color32::from_rgb(0xF0, 0xB0, 0x40);
pub const ERROR: Color32 = Color32::from_rgb(0xF0, 0x60, 0x58);
pub const OK: Color32 = Color32::from_rgb(0x6C, 0xC8, 0x6A);
pub const SELECT: Color32 = Color32::from_rgb(0x4F, 0xA8, 0xFF);
pub const GRIP: Color32 = Color32::from_rgb(0x2E, 0x7C, 0xF0);
pub const CMD_BG: Color32 = Color32::from_rgb(0x1C, 0x21, 0x28);
pub const PAPER_BG: Color32 = Color32::from_rgb(0x55, 0x5D, 0x69);

pub fn apply(ctx: &egui::Context) {
    // la letra normal no trae flechas ni signos matemáticos; la monoespaciada sí, y queda de respaldo
    let mut f = egui::FontDefinitions::default();
    let mono = f.families.get(&egui::FontFamily::Monospace).cloned().unwrap_or_default();
    if let Some(v) = f.families.get_mut(&egui::FontFamily::Proportional) {
        for m in mono {
            if !v.contains(&m) {
                v.push(m);
            }
        }
    }
    ctx.set_fonts(f);
    let mut v = Visuals::dark();
    v.panel_fill = PANEL;
    v.override_text_color = Some(TEXT);
    v.window_fill = PANEL;
    v.extreme_bg_color = PANEL_DARK;
    v.faint_bg_color = Color32::from_rgb(0x2A, 0x30, 0x38);
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.selection.bg_fill = Color32::from_rgb(0x2C, 0x5F, 0x9E);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.bg_fill = ACCENT.linear_multiply(0.6);
    // siempre oscuro, aunque Windows esté en tema claro (si no, egui cambia a su estilo claro sin personalizar)
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x46, 0x4F, 0x5D);
        s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x46, 0x4F, 0x5D);
        s.visuals.widgets.hovered.bg_fill = HOVER;
        s.visuals.widgets.hovered.weak_bg_fill = HOVER;
        s.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(3);
        s.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(3);
        s.visuals.widgets.active.corner_radius = egui::CornerRadius::same(3);
        s.visuals.window_corner_radius = egui::CornerRadius::same(4);
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(16.0));
    });
}

/// Ícono propio: curvas de nivel estilizadas.
pub fn app_icon() -> egui::IconData {
    let n = 64u32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 / n as f32 - 0.5, y as f32 / n as f32 - 0.5);
            let r = (fx * fx * 1.2 + fy * fy).sqrt();
            let i = ((y * n + x) * 4) as usize;
            let inside = (fx.abs() < 0.46) && (fy.abs() < 0.46);
            if !inside {
                continue;
            }
            let ring = ((r * 22.0).fract() < 0.22) && r < 0.45;
            let (cr, cg, cb) = if ring { (0x2B, 0xB8, 0xA3) } else { (0x1B, 0x1F, 0x24) };
            rgba[i] = cr;
            rgba[i + 1] = cg;
            rgba[i + 2] = cb;
            rgba[i + 3] = 255;
        }
    }
    egui::IconData { rgba, width: n, height: n }
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
