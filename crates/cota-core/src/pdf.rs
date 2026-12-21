//! Escritor de PDF vectorial mínimo (líneas, rellenos, texto Helvetica, recortes).
use crate::cad::Rgb;
use crate::dxf::to_cp1252;
use std::fmt::Write as _;

pub const MM: f64 = 72.0 / 25.4;

pub struct Page {
    pub w: f64,
    pub h: f64,
    pub content: String,
}

impl Page {
    pub fn new(w_mm: f64, h_mm: f64) -> Self {
        Page { w: w_mm * MM, h: h_mm * MM, content: String::new() }
    }
    pub fn stroke(&mut self, c: Rgb, width_mm: f64) {
        let _ = writeln!(self.content, "{:.3} {:.3} {:.3} RG {:.3} w 1 J 1 j", c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0, width_mm * MM);
    }
    pub fn fill(&mut self, c: Rgb) {
        let _ = writeln!(self.content, "{:.3} {:.3} {:.3} rg", c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
    }
    /// Coordenadas en mm desde la esquina inferior izquierda.
    pub fn polyline(&mut self, pts: &[(f64, f64)], closed: bool) {
        if pts.len() < 2 {
            return;
        }
        let _ = write!(self.content, "{:.2} {:.2} m ", pts[0].0 * MM, pts[0].1 * MM);
        for p in &pts[1..] {
            let _ = write!(self.content, "{:.2} {:.2} l ", p.0 * MM, p.1 * MM);
        }
        self.content += if closed { "s\n" } else { "S\n" };
    }
    pub fn line(&mut self, a: (f64, f64), b: (f64, f64)) {
        self.polyline(&[a, b], false);
    }
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let _ = writeln!(self.content, "{:.2} {:.2} {:.2} {:.2} re S", x * MM, y * MM, w * MM, h * MM);
    }
    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let _ = writeln!(self.content, "{:.2} {:.2} {:.2} {:.2} re f", x * MM, y * MM, w * MM, h * MM);
    }
    pub fn fill_poly(&mut self, pts: &[(f64, f64)]) {
        if pts.len() < 3 {
            return;
        }
        let _ = write!(self.content, "{:.2} {:.2} m ", pts[0].0 * MM, pts[0].1 * MM);
        for p in &pts[1..] {
            let _ = write!(self.content, "{:.2} {:.2} l ", p.0 * MM, p.1 * MM);
        }
        self.content += "f\n";
    }
    pub fn clip_begin(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let _ = writeln!(self.content, "q {:.2} {:.2} {:.2} {:.2} re W n", x * MM, y * MM, w * MM, h * MM);
    }
    pub fn clip_end(&mut self) {
        self.content += "Q\n";
    }
    /// Texto: altura en mm, rotación en radianes, alineación 0 izq / 1 centro / 2 der.
    pub fn text(&mut self, x: f64, y: f64, h_mm: f64, rot: f64, s: &str, align: u8, c: Rgb) {
        if s.is_empty() || h_mm <= 0.0 {
            return;
        }
        let size = h_mm * MM / 0.72; // altura de mayúsculas ≈ 0.72 del cuerpo
        let width = text_width(s) * size;
        let dx = match align {
            1 => -width / 2.0,
            2 => -width,
            _ => 0.0,
        };
        let (sn, cs) = rot.sin_cos();
        let x0 = x * MM + dx * cs;
        let y0 = y * MM + dx * sn;
        let bytes = to_cp1252(s);
        let mut esc = String::new();
        for b in bytes {
            match b {
                b'(' | b')' | b'\\' => {
                    esc.push('\\');
                    esc.push(b as char);
                }
                32..=126 => esc.push(b as char),
                _ => {
                    let _ = write!(esc, "\\{:03o}", b);
                }
            }
        }
        let _ = writeln!(
            self.content,
            "BT /F1 {:.2} Tf {:.3} {:.3} {:.3} rg {:.5} {:.5} {:.5} {:.5} {:.2} {:.2} Tm ({}) Tj ET",
            size,
            c[0] as f64 / 255.0,
            c[1] as f64 / 255.0,
            c[2] as f64 / 255.0,
            cs,
            sn,
            -sn,
            cs,
            x0,
            y0,
            esc
        );
    }
}

/// Ancho aproximado de Helvetica en unidades de tamaño de fuente.
pub fn text_width(s: &str) -> f64 {
    s.chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.24,
            'f' | 't' | 'r' | 'I' | ' ' | '(' | ')' | '[' | ']' | '-' => 0.32,
            'm' | 'M' | 'W' => 0.85,
            'w' => 0.72,
            'A'..='Z' => 0.68,
            '0'..='9' => 0.556,
            _ => 0.53,
        })
        .sum()
}

pub fn write_pdf(pages: &[Page], title: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let n_pages = pages.len();
    // objetos: 1 catálogo, 2 páginas, 3 fuente, 4 info, luego (página, contenido) por cada hoja
    let page_ids: Vec<usize> = (0..n_pages).map(|i| 5 + i * 2).collect();
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = page_ids.iter().map(|i| format!("{} 0 R", i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n_pages).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    let mut info = b"<< /Producer (Cota 3D) /Title (".to_vec();
    info.extend(to_cp1252(title).into_iter().filter(|b| *b != b'(' && *b != b')' && *b != b'\\'));
    info.extend_from_slice(b") >>");
    objs.push(info);
    for (i, p) in pages.iter().enumerate() {
        let content_id = page_ids[i] + 1;
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                p.w, p.h, content_id
            )
            .into_bytes(),
        );
        let data = p.content.as_bytes();
        let mut s = format!("<< /Length {} >>\nstream\n", data.len()).into_bytes();
        s.extend_from_slice(data);
        s.extend_from_slice(b"\nendstream");
        objs.push(s);
    }
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in &offsets {
        out.extend_from_slice(format!("{:010} 00000 n \n", o).as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{}\n%%EOF\n", objs.len() + 1, xref).as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pdf_structure() {
        let mut p = Page::new(297.0, 210.0);
        p.stroke([0, 0, 0], 0.25);
        p.rect(10.0, 10.0, 277.0, 190.0);
        p.text(20.0, 20.0, 3.0, 0.0, "Plano de planta (año 2026)", 0, [0, 0, 0]);
        let b = write_pdf(&[p], "Prueba");
        let s = String::from_utf8_lossy(&b);
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.contains("/Count 1") && s.ends_with("%%EOF\n"));
        assert!(s.contains("\\(a\\361o 2026\\)"));
    }
}
