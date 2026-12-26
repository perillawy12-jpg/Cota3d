//! Dibujo de la escena 3D con la tarjeta gráfica: a una imagen propia con profundidad y suavizado, que
//! luego se copia a la ventana. Solo se vuelve a dibujar cuando cambia la cámara o el modelo.
use crate::scene3d::{Lv, Model, Tv};
use eframe::egui_glow::glow::{self, HasContext};
use eframe::egui_glow::ShaderVersion;
use std::collections::HashMap;

pub type M4 = [f32; 16];

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut o = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    o
}

/// Cámara lista para dibujar. Las posiciones del modelo se multiplican por `scale` en Z desde `zref`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame {
    pub mvp: M4,
    pub zref: f32,
    pub vex: f32,
    pub size: [i32; 2],
    pub point: f32,
    pub xray: bool,
    pub bg: [[f32; 3]; 2],
}

struct Buf {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    n: i32,
}

struct Target {
    size: [i32; 2],
    draw: glow::Framebuffer,
    color: Option<glow::Renderbuffer>,
    depth: glow::Renderbuffer,
    flat: glow::Framebuffer,
    tex: glow::Texture,
    flat_depth: Option<glow::Renderbuffer>,
}

pub struct Gpu {
    solid: glow::Program,
    flat: glow::Program,
    image: glow::Program,
    copy: glow::Program,
    empty: glow::VertexArray,
    tris: Option<Buf>,
    under: Option<Buf>,
    lines: Option<Buf>,
    points: Option<Buf>,
    sel_t: Option<Buf>,
    sel_l: Option<Buf>,
    images: Vec<(String, Buf)>,
    tex: HashMap<String, Option<glow::Texture>>,
    target: Option<Target>,
    pub model: u64,
    pub sel: u64,
    last: Option<Frame>,
    samples: i32,
}

const HEAD_V: &str = "
#if NEW_SHADER_INTERFACE
#define ATT in
#define VAR out
#else
#define ATT attribute
#define VAR varying
#endif
uniform mat4 u_mvp; uniform vec2 u_z;
vec4 place(vec3 p) { return u_mvp * vec4(p.xy, (p.z - u_z.x) * u_z.y, 1.0); }
";
const HEAD_F: &str = "
#ifdef GL_ES
precision mediump float;
#endif
#if NEW_SHADER_INTERFACE
#define VAR in
#define TEX texture
out vec4 o_color;
#define OUT o_color
#else
#define VAR varying
#define TEX texture2D
#define OUT gl_FragColor
#endif
";

unsafe fn program(gl: &glow::Context, v: &str, f: &str, atts: &[&str]) -> Result<glow::Program, String> {
    let ver = ShaderVersion::get(gl);
    let decl = format!("{}\n#define NEW_SHADER_INTERFACE {}\n", ver.version_declaration(), ver.is_new_shader_interface() as i32);
    let p = gl.create_program()?;
    for (kind, src) in [(glow::VERTEX_SHADER, format!("{decl}{HEAD_V}{v}")), (glow::FRAGMENT_SHADER, format!("{decl}{HEAD_F}{f}"))] {
        let s = gl.create_shader(kind)?;
        gl.shader_source(s, &src);
        gl.compile_shader(s);
        if !gl.get_shader_compile_status(s) {
            return Err(gl.get_shader_info_log(s));
        }
        gl.attach_shader(p, s);
        gl.delete_shader(s);
    }
    atts.iter().enumerate().for_each(|(i, a)| gl.bind_attrib_location(p, i as u32, a));
    gl.link_program(p);
    if !gl.get_program_link_status(p) {
        return Err(gl.get_program_info_log(p));
    }
    Ok(p)
}

fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    // SAFETY: tipos `repr(C)` sin relleno, solo números
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

impl Gpu {
    pub fn new(gl: &glow::Context) -> Result<Gpu, String> {
        unsafe {
            let light = "vec3 n = normalize(v_n); vec3 l = normalize(vec3(-0.45, -0.6, 0.85));
                float d = abs(dot(n, l)); float up = 0.5 + 0.5 * abs(n.z);";
            Ok(Gpu {
                solid: program(gl, "ATT vec3 a_p; ATT vec3 a_n; ATT vec4 a_c; VAR vec3 v_n; VAR vec4 v_c;
                    void main() { gl_Position = place(a_p); v_n = vec3(a_n.xy, a_n.z / u_z.y); v_c = a_c; }",
                    &format!("VAR vec3 v_n; VAR vec4 v_c; uniform float u_a;
                    void main() {{ {light} OUT = vec4(v_c.rgb * (0.30 + 0.55 * d + 0.18 * up), u_a); }}"), &["a_p", "a_n", "a_c"])?,
                flat: program(gl, "ATT vec3 a_p; ATT vec4 a_c; VAR vec4 v_c; uniform float u_pt; uniform float u_bias;
                    void main() { gl_Position = place(a_p); gl_Position.z -= u_bias * gl_Position.w; gl_PointSize = u_pt; v_c = a_c; }",
                    "VAR vec4 v_c; void main() { OUT = v_c; }", &["a_p", "a_c"])?,
                image: program(gl, "ATT vec3 a_p; ATT vec2 a_uv; VAR vec2 v_uv; void main() { gl_Position = place(a_p); v_uv = a_uv; }",
                    "VAR vec2 v_uv; uniform sampler2D u_t; void main() { vec4 c = TEX(u_t, v_uv); if (c.a < 0.02) discard; OUT = c; }", &["a_p", "a_uv"])?,
                copy: program(gl, "ATT vec2 a_q; VAR vec2 v_uv; void main() { v_uv = a_q; gl_Position = vec4(a_q * 2.0 - 1.0, u_z.x * 0.0 + u_mvp[0][0] * 0.0, 1.0); }",
                    "VAR vec2 v_uv; uniform sampler2D u_t; uniform vec3 u_top; uniform vec3 u_bot; uniform float u_grad;
                    void main() { OUT = u_grad > 0.5 ? vec4(mix(u_bot, u_top, v_uv.y), 1.0) : vec4(TEX(u_t, v_uv).rgb, 1.0); }", &["a_q"])?,
                empty: {
                    let vao = gl.create_vertex_array()?;
                    let vbo = gl.create_buffer()?;
                    gl.bind_vertex_array(Some(vao));
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&[0f32, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0]), glow::STATIC_DRAW);
                    gl.enable_vertex_attrib_array(0);
                    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
                    gl.bind_vertex_array(None);
                    vao
                },
                tris: None,
                under: None,
                lines: None,
                points: None,
                sel_t: None,
                sel_l: None,
                images: vec![],
                tex: HashMap::new(),
                target: None,
                model: 0,
                sel: 0,
                last: None,
                samples: if gl.version().major >= 3 { gl.get_parameter_i32(glow::MAX_SAMPLES).clamp(0, 4) } else { 0 },
            })
        }
    }

    unsafe fn drop_buf(gl: &glow::Context, b: Option<Buf>) {
        if let Some(b) = b {
            gl.delete_vertex_array(b.vao);
            gl.delete_buffer(b.vbo);
        }
    }

    /// `atts`: (componentes, tipo, normalizado, posición en bytes)
    unsafe fn upload<T: Copy>(gl: &glow::Context, v: &[T], atts: &[(i32, u32, bool, i32)]) -> Option<Buf> {
        if v.is_empty() {
            return None;
        }
        let (vao, vbo) = (gl.create_vertex_array().ok()?, gl.create_buffer().ok()?);
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(v), glow::STATIC_DRAW);
        for (i, (n, t, norm, off)) in atts.iter().enumerate() {
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_f32(i as u32, *n, *t, *norm, std::mem::size_of::<T>() as i32, *off);
        }
        gl.bind_vertex_array(None);
        Some(Buf { vao, vbo, n: v.len() as i32 })
    }

    const TV: [(i32, u32, bool, i32); 3] = [(3, glow::FLOAT, false, 0), (3, glow::BYTE, true, 12), (4, glow::UNSIGNED_BYTE, true, 16)];
    const LV: [(i32, u32, bool, i32); 2] = [(3, glow::FLOAT, false, 0), (4, glow::UNSIGNED_BYTE, true, 12)];

    pub fn set_model(&mut self, gl: &glow::Context, m: &Model, id: u64) {
        unsafe {
            for b in [self.tris.take(), self.under.take(), self.lines.take(), self.points.take()] {
                Self::drop_buf(gl, b);
            }
            for (_, b) in std::mem::take(&mut self.images) {
                Self::drop_buf(gl, Some(b));
            }
            self.tris = Self::upload::<Tv>(gl, &m.tris, &Self::TV);
            self.under = Self::upload::<Tv>(gl, &m.under, &Self::TV);
            self.lines = Self::upload::<Lv>(gl, &m.lines, &Self::LV);
            self.points = Self::upload::<Lv>(gl, &m.points, &Self::LV);
            for (path, v) in &m.images {
                if let Some(b) = Self::upload(gl, v, &[(3, glow::FLOAT, false, 0), (2, glow::FLOAT, false, 12)]) {
                    self.images.push((path.clone(), b));
                }
            }
        }
        self.model = id;
        self.last = None;
    }

    pub fn set_selection(&mut self, gl: &glow::Context, m: &Model, id: u64) {
        unsafe {
            Self::drop_buf(gl, self.sel_t.take());
            Self::drop_buf(gl, self.sel_l.take());
            self.sel_t = Self::upload::<Tv>(gl, &m.tris, &Self::TV);
            self.sel_l = Self::upload::<Lv>(gl, &m.lines, &Self::LV);
        }
        self.sel = id;
        self.last = None;
    }

    unsafe fn texture(&mut self, gl: &glow::Context, path: &str) -> Option<glow::Texture> {
        if let Some(t) = self.tex.get(path) {
            return *t;
        }
        let t = cota_core::raster::load(path).and_then(|r| {
            let t = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, r.w as i32, r.h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&r.rgba)));
            gl.generate_mipmap(glow::TEXTURE_2D);
            for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            Some(t)
        });
        self.tex.insert(path.into(), t);
        t
    }

    unsafe fn free_target(gl: &glow::Context, t: Target) {
        gl.delete_framebuffer(t.draw);
        if t.flat != t.draw {
            gl.delete_framebuffer(t.flat);
        }
        gl.delete_texture(t.tex);
        gl.delete_renderbuffer(t.depth);
        [t.color, t.flat_depth].into_iter().flatten().for_each(|r| gl.delete_renderbuffer(r));
    }

    unsafe fn make_target(gl: &glow::Context, size: [i32; 2], samples: i32) -> Result<Target, String> {
        let [w, h] = size;
        let tex = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        let rb = |fmt: u32, s: i32| -> Result<glow::Renderbuffer, String> {
            let r = gl.create_renderbuffer()?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(r));
            if s > 1 {
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, s, fmt, w, h);
            } else {
                gl.renderbuffer_storage(glow::RENDERBUFFER, fmt, w, h);
            }
            Ok(r)
        };
        let check = |gl: &glow::Context| {
            let s = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if s == glow::FRAMEBUFFER_COMPLETE { Ok(()) } else { Err(format!("la tarjeta gráfica no admite este formato ({s:x})")) }
        };
        let flat = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(flat));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
        let fd = rb(glow::DEPTH_COMPONENT24, 0)?;
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(fd));
        check(gl)?;
        if samples <= 1 {
            return Ok(Target { size, draw: flat, color: None, depth: fd, flat, tex, flat_depth: None });
        }
        let draw = gl.create_framebuffer()?;
        let (c, d) = (rb(glow::RGBA8, samples)?, rb(glow::DEPTH_COMPONENT24, samples)?);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(draw));
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(c));
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(d));
        check(gl)?;
        Ok(Target { size, draw, color: Some(c), depth: d, flat, tex, flat_depth: Some(fd) })
    }

    unsafe fn pass(gl: &glow::Context, p: glow::Program, b: &Option<Buf>, mode: u32) {
        if let Some(b) = b {
            gl.use_program(Some(p));
            gl.bind_vertex_array(Some(b.vao));
            gl.draw_arrays(mode, 0, b.n);
        }
    }

    /// Dibuja si algo cambió y copia el resultado en la zona `view` (píxeles, origen abajo a la izquierda).
    pub fn paint(&mut self, gl: &glow::Context, back: Option<glow::Framebuffer>, f: &Frame, view: [i32; 4]) -> Result<(), String> {
        unsafe {
            if self.target.as_ref().map(|t| t.size != f.size).unwrap_or(true) {
                if let Some(t) = self.target.take() {
                    Self::free_target(gl, t);
                }
                let t = match Self::make_target(gl, f.size, self.samples) {
                    Err(_) if self.samples > 1 => {
                        self.samples = 0;
                        Self::make_target(gl, f.size, 0)
                    }
                    t => t,
                };
                let t = t.inspect_err(|_| gl.bind_framebuffer(glow::FRAMEBUFFER, back))?;
                self.target = Some(t);
                self.last = None;
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::CULL_FACE);
            if self.last.as_ref() != Some(f) {
                self.scene(gl, f);
                self.last = Some(*f);
            }
            let t = self.target.as_ref().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, back);
            gl.viewport(view[0], view[1], view[2], view[3]);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::BLEND);
            gl.use_program(Some(self.copy));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
            gl.uniform_1_i32(gl.get_uniform_location(self.copy, "u_t").as_ref(), 0);
            gl.uniform_1_f32(gl.get_uniform_location(self.copy, "u_grad").as_ref(), 0.0);
            gl.bind_vertex_array(Some(self.empty));
            gl.enable(glow::SCISSOR_TEST);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
        }
        Ok(())
    }

    unsafe fn scene(&mut self, gl: &glow::Context, f: &Frame) {
        let paths: Vec<String> = self.images.iter().map(|i| i.0.clone()).collect();
        let tex: Vec<Option<glow::Texture>> = paths.iter().map(|p| self.texture(gl, p)).collect();
        let t = self.target.as_ref().unwrap();
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.draw));
        gl.viewport(0, 0, f.size[0], f.size[1]);
        gl.color_mask(true, true, true, true);
        gl.depth_mask(true);
        gl.clear_depth_f32(1.0);
        gl.clear_color(f.bg[0][0], f.bg[0][1], f.bg[0][2], 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.disable(glow::BLEND);
        gl.disable(glow::DEPTH_TEST);
        // fondo degradado
        gl.use_program(Some(self.copy));
        let u = |p: glow::Program, n: &str| gl.get_uniform_location(p, n);
        gl.uniform_1_f32(u(self.copy, "u_grad").as_ref(), 1.0);
        gl.uniform_3_f32_slice(u(self.copy, "u_top").as_ref(), &f.bg[0]);
        gl.uniform_3_f32_slice(u(self.copy, "u_bot").as_ref(), &f.bg[1]);
        gl.bind_vertex_array(Some(self.empty));
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LEQUAL);
        for p in [self.solid, self.flat, self.image] {
            gl.use_program(Some(p));
            gl.uniform_matrix_4_f32_slice(u(p, "u_mvp").as_ref(), false, &f.mvp);
            gl.uniform_2_f32(u(p, "u_z").as_ref(), f.zref, f.vex);
        }
        let alpha = |a: f32| {
            gl.use_program(Some(self.solid));
            gl.uniform_1_f32(gl.get_uniform_location(self.solid, "u_a").as_ref(), a);
        };
        // los rellenos se alejan un pelo para que las líneas que van encima se vean completas
        gl.enable(glow::POLYGON_OFFSET_FILL);
        gl.polygon_offset(1.0, 1.0);
        alpha(1.0);
        Self::pass(gl, self.solid, &self.tris, glow::TRIANGLES);
        gl.active_texture(glow::TEXTURE0);
        for (t, (_, b)) in tex.iter().zip(&self.images) {
            if let Some(t) = t {
                gl.use_program(Some(self.image));
                gl.bind_texture(glow::TEXTURE_2D, Some(*t));
                gl.uniform_1_i32(u(self.image, "u_t").as_ref(), 0);
                gl.bind_vertex_array(Some(b.vao));
                gl.enable(glow::BLEND);
                gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                gl.draw_arrays(glow::TRIANGLES, 0, b.n);
                gl.disable(glow::BLEND);
            }
        }
        Self::pass(gl, self.solid, &self.under, glow::TRIANGLES);
        gl.disable(glow::POLYGON_OFFSET_FILL);
        gl.use_program(Some(self.flat));
        gl.uniform_1_f32(u(self.flat, "u_pt").as_ref(), f.point);
        gl.uniform_1_f32(u(self.flat, "u_bias").as_ref(), 0.0);
        gl.enable(glow::VERTEX_PROGRAM_POINT_SIZE);
        Self::pass(gl, self.flat, &self.lines, glow::LINES);
        Self::pass(gl, self.flat, &self.points, glow::POINTS);
        if f.xray && self.under.is_some() {
            // redes enterradas: donde las tapa el terreno, translúcidas
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_func(glow::GREATER);
            gl.depth_mask(false);
            alpha(0.42);
            Self::pass(gl, self.solid, &self.under, glow::TRIANGLES);
            gl.depth_mask(true);
            gl.depth_func(glow::LEQUAL);
            gl.disable(glow::BLEND);
        }
        if self.sel_l.is_some() || self.sel_t.is_some() {
            alpha(1.0);
            Self::pass(gl, self.solid, &self.sel_t, glow::TRIANGLES);
            gl.disable(glow::DEPTH_TEST);
            Self::pass(gl, self.flat, &self.sel_l, glow::LINES);
            gl.enable(glow::DEPTH_TEST);
        }
        if t.flat != t.draw {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(t.draw));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(t.flat));
            let [w, h] = t.size;
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::DEPTH_BUFFER_BIT, glow::NEAREST);
        }
        gl.bind_vertex_array(None);
        // los errores de este módulo no deben confundirse con los de la interfaz
        while gl.get_error() != glow::NO_ERROR {}
    }

    /// Profundidad (0–1) de un píxel de la última imagen; 1 es el fondo.
    pub fn depth(&self, gl: &glow::Context, x: i32, y: i32, back: Option<glow::Framebuffer>) -> Option<f32> {
        let t = self.target.as_ref()?;
        if x < 1 || y < 1 || x >= t.size[0] - 1 || y >= t.size[1] - 1 {
            return None;
        }
        // de un cuadro de 3×3 el más cercano: así una línea delgada también se alcanza
        let mut b = [0u8; 36];
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.flat));
            gl.read_pixels(x - 1, y - 1, 3, 3, glow::DEPTH_COMPONENT, glow::FLOAT, glow::PixelPackData::Slice(Some(&mut b)));
            let bad = gl.get_error() != glow::NO_ERROR;
            gl.bind_framebuffer(glow::FRAMEBUFFER, back);
            if bad {
                return None;
            }
        }
        b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).min_by(|a, b| a.total_cmp(b))
    }

    /// Última imagen dibujada, de arriba hacia abajo.
    pub fn read(&self, gl: &glow::Context, back: Option<glow::Framebuffer>) -> Option<([usize; 2], Vec<u8>)> {
        let t = self.target.as_ref()?;
        let (w, h) = (t.size[0] as usize, t.size[1] as usize);
        let mut b = vec![0u8; w * h * 4];
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.flat));
            gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut b)));
            gl.bind_framebuffer(glow::FRAMEBUFFER, back);
        }
        let mut out = Vec::with_capacity(b.len());
        b.chunks_exact(w * 4).rev().for_each(|r| out.extend_from_slice(r));
        Some(([w, h], out))
    }
}
