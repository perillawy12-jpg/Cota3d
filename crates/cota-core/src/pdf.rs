//! Escritor de PDF vectorial mínimo (líneas, rellenos, texto Helvetica, recortes).
use crate::cad::Rgb;
use crate::dxf::to_cp1252;
use std::fmt::Write as _;

pub const MM: f64 = 72.0 / 25.4;

pub struct Page {
    pub w: f64,
    pub h: f64,
    pub content: String,
    /// Imágenes usadas en la hoja, por orden (/Im0, /Im1…).
    pub images: Vec<String>,
}

impl Page {
    pub fn new(w_mm: f64, h_mm: f64) -> Self {
        Page { w: w_mm * MM, h: h_mm * MM, content: String::new(), images: vec![] }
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
    /// Imagen en las cuatro esquinas dadas (mm): inferior izquierda, inferior derecha, superior derecha, superior izquierda.
    pub fn image(&mut self, path: &str, q: [(f64, f64); 4]) {
        if crate::raster::load(path).is_none() {
            // sin archivo se imprime el marco, para que se note la falta
            self.stroke([120, 120, 120], 0.13);
            self.polyline(&q, true);
            return;
        }
        let k = self.images.iter().position(|p| p == path).unwrap_or_else(|| {
            self.images.push(path.to_string());
            self.images.len() - 1
        });
        let v = |i: usize| ((q[i].0 - q[0].0) * MM, (q[i].1 - q[0].1) * MM);
        let (u, w) = (v(1), v(3));
        let _ = writeln!(self.content, "q {:.4} {:.4} {:.4} {:.4} {:.3} {:.3} cm /Im{} Do Q", u.0, u.1, w.0, w.1, q[0].0 * MM, q[0].1 * MM, k);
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
        // Helvetica no tiene Δ, ≥, √…: esos signos salen de la fuente Symbol
        let mut runs: Vec<(bool, String)> = Vec::new();
        for ch in s.chars() {
            let sym = symbol_code(ch);
            let b = sym.unwrap_or_else(|| to_cp1252(&ch.to_string())[0]);
            if runs.last().map(|r| r.0 != sym.is_some()).unwrap_or(true) {
                runs.push((sym.is_some(), String::new()));
            }
            let esc = &mut runs.last_mut().unwrap().1;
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
        let _ = write!(
            self.content,
            "BT {:.3} {:.3} {:.3} rg {:.5} {:.5} {:.5} {:.5} {:.2} {:.2} Tm",
            c[0] as f64 / 255.0,
            c[1] as f64 / 255.0,
            c[2] as f64 / 255.0,
            cs,
            sn,
            -sn,
            cs,
            x0,
            y0
        );
        for (sym, t) in runs {
            let _ = write!(self.content, " /{} {:.2} Tf ({}) Tj", if sym { "F2" } else { "F1" }, size, t);
        }
        self.content += " ET\n";
    }
}

/// Código en la fuente Symbol de los signos que Helvetica no trae.
fn symbol_code(c: char) -> Option<u8> {
    Some(match c {
        'Δ' | '∆' => 0x44,
        'Σ' | '∑' => 0x53,
        '\u{3a9}' | '\u{2126}' => 0x57,
        'α' => 0x61,
        'β' => 0x62,
        'δ' => 0x64,
        'φ' => 0x66,
        'γ' => 0x67,
        'λ' => 0x6C,
        'μ' => 0x6D,
        'π' => 0x70,
        'θ' => 0x71,
        'ρ' => 0x72,
        'σ' => 0x73,
        'ω' => 0x77,
        '≤' => 0xA3,
        '∞' => 0xA5,
        '←' => 0xAC,
        '↑' => 0xAD,
        '→' => 0xAE,
        '↓' => 0xAF,
        '≥' => 0xB3,
        '≠' => 0xB9,
        '≈' => 0xBB,
        '√' => 0xD6,
        _ => return None,
    })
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
    // objetos: 1 catálogo, 2 páginas, 3 fuente, 4 info, 5 fuente Symbol, luego (página, contenido) por cada hoja
    let page_ids: Vec<usize> = (0..n_pages).map(|i| 6 + i * 2).collect();
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = page_ids.iter().map(|i| format!("{} 0 R", i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n_pages).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    let mut info = b"<< /Producer (Cota 3D) /Title (".to_vec();
    info.extend(to_cp1252(title).into_iter().filter(|b| *b != b'(' && *b != b')' && *b != b'\\'));
    info.extend_from_slice(b") >>");
    objs.push(info);
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".to_vec());
    // las imágenes van después de las hojas, una sola vez aunque salgan en varias
    let mut imgs: Vec<&String> = pages.iter().flat_map(|p| &p.images).collect();
    imgs.sort();
    imgs.dedup();
    let img0 = 6 + n_pages * 2;
    for (i, p) in pages.iter().enumerate() {
        let xobj: String = p.images.iter().enumerate().map(|(k, n)| format!("/Im{} {} 0 R ", k, img0 + 2 * imgs.binary_search(&n).unwrap())).collect();
        let xobj = if xobj.is_empty() { xobj } else { format!("/XObject << {xobj}>> ") };
        let content_id = page_ids[i] + 1;
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << {}/Font << /F1 3 0 R /F2 5 0 R >> >> /Contents {} 0 R >>",
                p.w, p.h, xobj, content_id
            )
            .into_bytes(),
        );
        let data = p.content.as_bytes();
        // los planos grandes se comprimen: el mismo dibujo pesa entre 4 y 8 veces menos
        let mut s;
        if data.len() > 4096 {
            let z = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
            s = format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", z.len()).into_bytes();
            s.extend_from_slice(&z);
        } else {
            s = format!("<< /Length {} >>\nstream\n", data.len()).into_bytes();
            s.extend_from_slice(data);
        }
        s.extend_from_slice(b"\nendstream");
        objs.push(s);
    }
    for (k, n) in imgs.iter().enumerate() {
        let Some(r) = crate::raster::load(n) else {
            objs.push(b"<< >>".to_vec());
            objs.push(b"<< >>".to_vec());
            continue;
        };
        let mut stream = |head: String, data: Vec<u8>| {
            let z = miniz_oxide::deflate::compress_to_vec_zlib(&data, 6);
            let mut s = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} {head} /BitsPerComponent 8 /Length {} /Filter /FlateDecode >>\nstream\n", r.w, r.h, z.len()).into_bytes();
            s.extend_from_slice(&z);
            s.extend_from_slice(b"\nendstream");
            objs.push(s);
        };
        stream(format!("/ColorSpace /DeviceRGB /SMask {} 0 R", img0 + 2 * k + 1), r.rgba.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect());
        stream("/ColorSpace /DeviceGray".into(), r.rgba.chunks_exact(4).map(|c| c[3]).collect());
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
