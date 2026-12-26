//! Conector MCP (Model Context Protocol) para que Claude u otro asistente maneje Cota 3D.
//!
//! - La ventana de Cota 3D abre un servidor local (solo 127.0.0.1) que recibe peticiones JSON por
//!   líneas y las ejecuta en el hilo de la interfaz, así se ve en vivo lo que hace el asistente.
//! - `Cota3D.exe --mcp` es el servidor MCP por stdio que se registra en Claude Desktop / Claude Code:
//!   reenvía cada herramienta a la ventana abierta (y la abre si no lo está). Si no puede abrirla
//!   (por ejemplo, un equipo sin pantalla), trabaja con un proyecto interno sin ventana.
use crate::app::App;
use cota_core::cad::{Entity, Geometry, ObjRef};
use cota_core::geom::{BBox, P2, P3};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

pub const PROTOCOL_VERSION: &str = "2025-06-18";
const FIRST_PORT: u16 = 47833;

pub enum Content {
    Text(String),
    /// PNG en base64
    Image(String),
}

pub struct Request {
    pub tool: String,
    pub args: Value,
    pub reply: Sender<Result<Vec<Content>, String>>,
}

// ------------------------------------------------------------------ herramientas

pub fn tools() -> Value {
    let s = |props: Value, req: &[&str]| json!({"type": "object", "properties": props, "required": req});
    json!([
        {"name": "estado_proyecto", "description": "Resumen del proyecto abierto en Cota 3D: nombre, archivo, conteos (puntos, superficies, alineamientos, perfiles, obras lineales, redes, entidades, capas, presentaciones), extensión del dibujo y últimos mensajes de la línea de comandos.", "inputSchema": s(json!({}), &[])},
        {"name": "ejecutar_comando", "description": "Escribe en la línea de comandos de Cota 3D, igual que un usuario (comandos tipo AutoCAD/Civil 3D en español o inglés). Cada elemento es una entrada: un comando, una coordenada 'x,y', '@dx,dy', un número o un comando transparente ('BD N45E 20, 'NE n e, 'SO abscisa desplaz). Use \"\" para Enter (terminar). Ej.: [\"LINEA\", \"0,0\", \"@10,0\", \"@0,10\", \"\"]. Escriba AYUDA para la lista de comandos. Los comandos que abren cuadros de diálogo de archivos no sirven aquí: use las herramientas abrir_archivo, guardar_proyecto, exportar e importar_puntos. Devuelve los mensajes que produjo.", "inputSchema": s(json!({"entradas": {"type": "array", "items": {"type": "string"}}}), &["entradas"])},
        {"name": "listar_entidades", "description": "Lista entidades CAD (líneas, polilíneas, círculos, arcos, textos, puntos, cotas, caras 3D) con id, tipo, capa, longitud y caja envolvente. Filtros opcionales por capa y tipo.", "inputSchema": s(json!({"capa": {"type": "string"}, "tipo": {"type": "string", "description": "LINE, LWPOLYLINE, POLYLINE3D, CIRCLE, ARC, TEXT, POINT, DIMENSION, 3DFACE, HATCH"}, "limite": {"type": "integer", "default": 200}}), &[])},
        {"name": "agregar_geometria", "description": "Dibuja geometría CAD. Cada objeto: {\"tipo\":\"linea\",\"a\":[x,y,z?],\"b\":[x,y,z?]} | {\"tipo\":\"polilinea\",\"puntos\":[[x,y],...],\"cerrada\":bool} | {\"tipo\":\"polilinea3d\",\"puntos\":[[x,y,z],...]} | {\"tipo\":\"circulo\",\"centro\":[x,y],\"radio\":r} | {\"tipo\":\"arco\",\"centro\":[x,y],\"radio\":r,\"inicio\":grados,\"fin\":grados} | {\"tipo\":\"texto\",\"punto\":[x,y],\"texto\":\"...\",\"altura\":h,\"giro\":grados} | {\"tipo\":\"punto\",\"punto\":[x,y,z]}. Coordenadas en metros (Este, Norte, Cota).", "inputSchema": s(json!({"objetos": {"type": "array", "items": {"type": "object"}}, "capa": {"type": "string"}, "color": {"type": "integer", "description": "Color ACI 1-255 (opcional)"}}), &["objetos"])},
        {"name": "borrar", "description": "Borra entidades CAD por id.", "inputSchema": s(json!({"ids": {"type": "array", "items": {"type": "integer"}}}), &["ids"])},
        {"name": "capas", "description": "Lista las capas (nombre, color ACI, visible, bloqueada, nº de objetos). Con 'crear' crea o modifica una capa; con 'actual' la deja como capa actual.", "inputSchema": s(json!({"crear": {"type": "string"}, "color": {"type": "integer"}, "visible": {"type": "boolean"}, "actual": {"type": "string"}}), &[])},
        {"name": "importar_puntos", "description": "Importa puntos topográficos desde un archivo CSV/TXT del equipo o desde texto. Formato detectado solo (PNEZD, PENZD, NEZ, ENZ…), o indíquelo.", "inputSchema": s(json!({"ruta": {"type": "string"}, "texto": {"type": "string"}, "formato": {"type": "string", "enum": ["PNEZD", "PENZD", "PNEZ", "PENZ", "NEZ", "ENZ", "NEZD", "ENZD"]}}), &[])},
        {"name": "listar_puntos", "description": "Lista puntos COGO (número, norte, este, cota, descripción) y los códigos de descripción presentes.", "inputSchema": s(json!({"desde": {"type": "integer", "default": 0}, "limite": {"type": "integer", "default": 200}}), &[])},
        {"name": "crear_superficie", "description": "Crea una superficie TIN con todos los puntos (o un grupo de puntos por nombre) y devuelve sus estadísticas.", "inputSchema": s(json!({"nombre": {"type": "string"}, "grupo": {"type": "string"}}), &["nombre"])},
        {"name": "consultar_superficie", "description": "Cota y pendiente de una superficie en un punto (x = Este, y = Norte). Sin 'superficie' usa la primera.", "inputSchema": s(json!({"x": {"type": "number"}, "y": {"type": "number"}, "superficie": {"type": "string"}}), &["x", "y"])},
        {"name": "volumen", "description": "Volumen de corte y relleno entre dos superficies (base y comparación), o entre una superficie y una cota.", "inputSchema": s(json!({"base": {"type": "string"}, "comparacion": {"type": "string"}, "cota": {"type": "number"}}), &["base"])},
        {"name": "crear_alineamiento", "description": "Crea un alineamiento horizontal por sus vértices (PI) con curvas circulares del radio dado.", "inputSchema": s(json!({"nombre": {"type": "string"}, "vertices": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}}, "radio": {"type": "number", "default": 30}}), &["nombre", "vertices"])},
        {"name": "info_alineamiento", "description": "Datos de un alineamiento: longitud, tabla de curvas y, si se dan abscisa/desplazamiento, las coordenadas de ese punto; o la abscisa y el desplazamiento de un punto x,y.", "inputSchema": s(json!({"nombre": {"type": "string"}, "abscisa": {"type": "number"}, "desplazamiento": {"type": "number"}, "x": {"type": "number"}, "y": {"type": "number"}}), &[])},
        {"name": "perfil_terreno", "description": "Crea el perfil del terreno de un alineamiento sobre una superficie y su vista de perfil.", "inputSchema": s(json!({"alineamiento": {"type": "string"}, "superficie": {"type": "string"}}), &[])},
        {"name": "crear_explanacion", "description": "Plataforma horizontal con taludes de corte y relleno hasta el terreno. Devuelve volúmenes. Sin 'cota' busca la que compensa corte y relleno. Taludes en H:1V.", "inputSchema": s(json!({"contorno": {"type": "array", "items": {"type": "array", "items": {"type": "number"}}, "description": "Vértices [x, y] de la plataforma"}, "cota": {"type": "number"}, "talud_corte": {"type": "number", "default": 1.0}, "talud_relleno": {"type": "number", "default": 1.5}, "ancho_maximo": {"type": "number", "default": 60}, "superficie": {"type": "string"}, "nombre": {"type": "string"}}), &["contorno"])},
        {"name": "hojas_planta_perfil", "description": "Crea o actualiza las hojas planta-perfil de un alineamiento (requiere su vista de perfil). Luego se exportan con exportar formato pdf.", "inputSchema": s(json!({"alineamiento": {"type": "string"}, "papel": {"type": "string", "description": "A0, A1, A2, A3, A4, Carta o Pliego", "default": "A1"}, "escala": {"type": "number", "default": 1000}, "traslape": {"type": "number", "default": 20}}), &[])},
        {"name": "informe", "description": "Informes de texto: cantidades (volúmenes, redes, longitudes), tabla de curvas, PVI, redes.", "inputSchema": s(json!({"tipo": {"type": "string", "enum": ["cantidades", "curvas", "pvi", "redes", "presion", "cobertura"]}}), &["tipo"])},
        {"name": "abrir_archivo", "description": "Abre un archivo del equipo: proyecto .cota, DWG (convierte con AutoCAD/Civil 3D en segundo plano; revise estado_proyecto después), DXF, LandXML, o puntos CSV/TXT.", "inputSchema": s(json!({"ruta": {"type": "string"}, "descartar_cambios": {"type": "boolean", "description": "Abrir aunque el dibujo actual tenga cambios sin guardar (se pierden). Pregunte antes al usuario."}}), &["ruta"])},
        {"name": "guardar_proyecto", "description": "Guarda el proyecto como .cota (en la ruta dada o en la actual).", "inputSchema": s(json!({"ruta": {"type": "string"}}), &[])},
        {"name": "exportar", "description": "Exporta a PDF (todas las presentaciones o las indicadas por nombre), DXF, LandXML o CSV de puntos. DWG: use ejecutar_comando GUARDARDWG en la ventana.", "inputSchema": s(json!({"formato": {"type": "string", "enum": ["pdf", "dxf", "landxml", "csv"]}, "ruta": {"type": "string"}, "presentaciones": {"type": "array", "items": {"type": "string"}}}), &["formato", "ruta"])},
        {"name": "vista", "description": "Ajusta la vista: zoom a la extensión o a una ventana [x0,y0,x1,y1], o abre una presentación por nombre ('Modelo' para volver).", "inputSchema": s(json!({"extension": {"type": "boolean"}, "ventana": {"type": "array", "items": {"type": "number"}}, "presentacion": {"type": "string"}}), &[])},
        {"name": "captura_pantalla", "description": "Imagen PNG de la ventana de Cota 3D tal como la ve el usuario (solo con la ventana abierta).", "inputSchema": s(json!({}), &[])},
    ])
}

fn arr2(v: &Value) -> Option<P2> {
    let a = v.as_array()?;
    Some(P2::new(a.first()?.as_f64()?, a.get(1)?.as_f64()?))
}
fn arr3(v: &Value) -> Option<P3> {
    let a = v.as_array()?;
    Some(P3::new(a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2).and_then(|z| z.as_f64()).unwrap_or(0.0)))
}
fn text(s: impl Into<String>) -> Result<Vec<Content>, String> {
    Ok(vec![Content::Text(s.into())])
}
fn jtext(v: Value) -> Result<Vec<Content>, String> {
    text(serde_json::to_string_pretty(&v).unwrap_or_default())
}

/// Minúsculas y sin tildes, para comparar nombres escritos por personas.
fn fold(s: &str) -> String {
    s.trim().to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', c => c }).collect()
}
fn dxf_names(g: &Geometry) -> &'static [&'static str] {
    match g {
        Geometry::Line { .. } => &["line"],
        Geometry::Polyline { .. } => &["lwpolyline", "polyline", "pline"],
        Geometry::Polyline3d { .. } => &["polyline3d", "3dpolyline"],
        Geometry::Circle { .. } => &["circle"],
        Geometry::Arc { .. } => &["arc"],
        Geometry::Point { .. } => &["point"],
        Geometry::Text { .. } => &["text", "mtext"],
        Geometry::Dim { .. } => &["dimension", "dim"],
        Geometry::Face3d { .. } => &["3dface"],
        Geometry::Hatch { .. } => &["hatch", "solid"],
        Geometry::Mesh { .. } => &["mesh", "polyface", "3dsolid"],
        Geometry::Image { .. } => &["image"],
        Geometry::Insert(_) => &["insert", "block", "blockreference"],
    }
}

fn find_surface<'a>(app: &'a App, name: Option<&str>) -> Result<&'a cota_core::surface::Surface, String> {
    match name {
        Some(n) => app.doc.surfaces.iter().find(|s| s.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("No hay una superficie «{}»", n)),
        None => app.doc.surfaces.first().ok_or_else(|| "No hay superficies".into()),
    }
}
fn find_alignment<'a>(app: &'a App, name: Option<&str>) -> Result<&'a cota_core::alignment::Alignment, String> {
    match name {
        Some(n) => app.doc.alignments.iter().find(|s| s.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("No hay un alineamiento «{}»", n)),
        None => app.doc.alignments.first().ok_or_else(|| "No hay alineamientos".into()),
    }
}

/// Ejecuta una herramienta sobre la app (en el hilo de la interfaz o sin ventana).
pub fn call(app: &mut App, tool: &str, a: &Value) -> Result<Vec<Content>, String> {
    app.poll_jobs_now();
    let st = |k: &str| a.get(k).and_then(|v| v.as_str()).map(|s| s.to_string());
    let num = |k: &str| a.get(k).and_then(|v| v.as_f64());
    match tool {
        "estado_proyecto" => {
            let d = &app.doc;
            let ext = d.extents();
            let log: Vec<String> = app.log.iter().rev().take(12).rev().map(|l| l.1.clone()).collect();
            jtext(json!({
                "nombre": d.name, "archivo": app.path.as_ref().map(|p| p.display().to_string()),
                "sin_guardar": app.dirty,
                "puntos": d.points.len(), "grupos_de_puntos": d.point_groups.iter().map(|g| &g.name).collect::<Vec<_>>(),
                "superficies": d.surfaces.iter().map(|s| json!({"nombre": s.name, "triangulos": s.tin.triangles.len()})).collect::<Vec<_>>(),
                "alineamientos": d.alignments.iter().map(|x| json!({"nombre": x.name, "longitud": (x.length() * 1000.0).round() / 1000.0})).collect::<Vec<_>>(),
                "perfiles": d.profiles.len(), "vistas_de_perfil": d.profile_views.len(),
                "ensamblajes": d.assemblies.iter().map(|x| &x.name).collect::<Vec<_>>(),
                "obras_lineales": d.corridors.len(), "redes_gravedad": d.pipe_networks.len(), "redes_presion": d.pressure_networks.len(),
                "entidades_cad": d.entities.len(), "capas": d.layers.len(), "capa_actual": d.current_layer,
                "presentaciones": d.layouts.iter().map(|l| &l.name).collect::<Vec<_>>(),
                "extension": if ext.is_empty() { Value::Null } else { json!([ext.min.x, ext.min.y, ext.max.x, ext.max.y]) },
                "conversion_dwg_en_curso": app.job_rx.is_some(),
                "etapa_conversion": if app.job_rx.is_some() { json!(format!("{} ({} s)", app.job_stage, app.job_started.map(|t| t.elapsed().as_secs()).unwrap_or(0))) } else { Value::Null },
                "comando_activo": app.tool.name(),
                "ultimos_mensajes": log,
            }))
        }
        "ejecutar_comando" => {
            let entradas: Vec<String> = a.get("entradas").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).or_else(|| st("comando").map(|c| vec![c])).ok_or("Falta 'entradas'")?;
            let n0 = app.log.len();
            for e in &entradas {
                if e.trim().is_empty() {
                    app.finish_tool(true);
                } else {
                    crate::commands::run(app, e);
                }
            }
            let mut out: Vec<String> = app.log.iter().skip(n0).map(|l| l.1.clone()).collect();
            if let Some((t, body)) = app.dialogs.report.take() {
                out.push(format!("== {} ==\n{}", t, body));
            }
            out.push(format!("[comando activo: {}]", app.tool.name()));
            text(out.join("\n"))
        }
        "listar_entidades" => {
            let lim = a.get("limite").and_then(|v| v.as_u64()).unwrap_or(200) as usize;
            let capa = st("capa");
            let tipo = st("tipo").map(|t| fold(&t));
            let sel: Vec<&Entity> = app.doc.entities.iter().filter(|e| capa.as_ref().map(|c| e.layer.eq_ignore_ascii_case(c)).unwrap_or(true) && tipo.as_ref().map(|t| fold(e.geom.type_name()) == *t || dxf_names(&e.geom).contains(&t.as_str())).unwrap_or(true)).collect();
            let v: Vec<Value> = sel.iter().take(lim).map(|e| {
                let b = e.bbox();
                let mut o = json!({"id": e.id, "tipo": e.geom.type_name(), "capa": e.layer, "longitud": (e.length() * 1000.0).round() / 1000.0, "caja": [b.min.x, b.min.y, b.max.x, b.max.y]});
                if let Geometry::Text { text, .. } = &e.geom {
                    o["texto"] = json!(text);
                }
                o
            }).collect();
            jtext(json!({"total": sel.len(), "mostradas": v.len(), "entidades": v}))
        }
        "agregar_geometria" => {
            let objs = a.get("objetos").and_then(|v| v.as_array()).ok_or("Falta 'objetos'")?;
            let layer = st("capa").unwrap_or_else(|| app.doc.current_layer.clone());
            let color = a.get("color").and_then(|v| v.as_u64()).map(|c| c.clamp(1, 255) as u8);
            app.doc.ensure_layer(&layer, 7);
            app.checkpoint();
            let mut ids = Vec::new();
            for (i, o) in objs.iter().enumerate() {
                let t = o.get("tipo").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
                let f = |k: &str| o.get(k).and_then(|v| v.as_f64());
                let g = match t.as_str() {
                    "linea" | "line" => match (o.get("a").and_then(arr3), o.get("b").and_then(arr3)) {
                        (Some(a), Some(b)) => Some(Geometry::Line { a, b }),
                        _ => None,
                    },
                    "polilinea" | "polyline" => o.get("puntos").and_then(|p| p.as_array()).map(|p| Geometry::Polyline { pts: p.iter().filter_map(arr2).collect(), closed: o.get("cerrada").and_then(|c| c.as_bool()).unwrap_or(false), elevation: f("elevacion").unwrap_or(0.0) }),
                    "polilinea3d" | "polyline3d" => o.get("puntos").and_then(|p| p.as_array()).map(|p| Geometry::Polyline3d { pts: p.iter().filter_map(arr3).collect(), closed: o.get("cerrada").and_then(|c| c.as_bool()).unwrap_or(false) }),
                    "circulo" | "circle" => match (o.get("centro").and_then(arr2), f("radio")) {
                        (Some(c), Some(r)) if r > 0.0 => Some(Geometry::Circle { c, r }),
                        _ => None,
                    },
                    "arco" | "arc" => match (o.get("centro").and_then(arr2), f("radio")) {
                        (Some(c), Some(r)) if r > 0.0 => Some(Geometry::Arc { c, r, a0: f("inicio").unwrap_or(0.0).to_radians(), a1: f("fin").unwrap_or(90.0).to_radians() }),
                        _ => None,
                    },
                    "texto" | "text" => match (o.get("punto").and_then(arr2), o.get("texto").and_then(|v| v.as_str())) {
                        (Some(p), Some(s)) => Some(Geometry::Text { p, h: f("altura").unwrap_or(app.doc.settings.th()), rot: f("giro").unwrap_or(0.0).to_radians(), text: s.to_string() }),
                        _ => None,
                    },
                    "punto" | "point" => o.get("punto").and_then(arr3).map(|p| Geometry::Point { p }),
                    _ => None,
                };
                let Some(g) = g else { return Err(format!("Objeto {} no válido: {}", i, o)) };
                let id = app.doc.new_id();
                app.doc.entities.push(Entity { id, layer: layer.clone(), color, geom: g, z: 0.0, thick: 0.0 });
                ids.push(id);
            }
            app.changed();
            jtext(json!({"creados": ids.len(), "ids": ids, "capa": layer}))
        }
        "borrar" => {
            let ids: Vec<u64> = a.get("ids").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
            app.checkpoint();
            let n0 = app.doc.entities.len();
            app.doc.entities.retain(|e| !ids.contains(&e.id));
            app.selection.retain(|o| !matches!(o, ObjRef::Entity(i) if ids.contains(i)));
            app.changed();
            text(format!("{} entidades borradas", n0 - app.doc.entities.len()))
        }
        "capas" => {
            if let Some(n) = st("crear") {
                app.checkpoint();
                app.doc.ensure_layer(&n, num("color").unwrap_or(7.0) as u8);
                if let Some(l) = app.doc.layers.iter_mut().find(|l| l.name == n) {
                    if let Some(c) = num("color") {
                        l.color = c.clamp(1.0, 255.0) as u8;
                    }
                    if let Some(v) = a.get("visible").and_then(|v| v.as_bool()) {
                        l.on = v;
                    }
                }
                app.changed();
            }
            if let Some(n) = st("actual") {
                app.doc.ensure_layer(&n, 7);
                app.doc.current_layer = n;
            }
            let mut count: std::collections::HashMap<&str, usize> = Default::default();
            for e in &app.doc.entities {
                *count.entry(e.layer.as_str()).or_insert(0) += 1;
            }
            let v: Vec<Value> = app.doc.layers.iter().map(|l| json!({"nombre": l.name, "color": l.color, "visible": l.visible(), "objetos": count.get(l.name.as_str()).copied().unwrap_or(0)})).collect();
            jtext(json!({"actual": app.doc.current_layer, "capas": v}))
        }
        "importar_puntos" => {
            let txt = match (st("texto"), st("ruta")) {
                (Some(t), _) => t,
                (None, Some(r)) => String::from_utf8_lossy(&std::fs::read(&r).map_err(|e| format!("No se pudo leer {}: {e}", r))?).to_string(),
                _ => return Err("Indique 'ruta' o 'texto'".into()),
            };
            let fmt = st("formato").and_then(|f| cota_core::points::PointFormat::ALL.iter().copied().find(|x| format!("{:?}", x).eq_ignore_ascii_case(&f))).unwrap_or_else(|| cota_core::points::detect_format(&txt));
            let (pts, rep) = cota_core::points::parse_points(&txt, fmt, &app.doc.points);
            let n = pts.len();
            app.checkpoint();
            app.doc.add_points(pts);
            app.changed();
            app.zoom_extents();
            text(format!("{} puntos importados (formato {:?}). {:?}", n, fmt, rep))
        }
        "listar_puntos" => {
            let from = a.get("desde").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let lim = a.get("limite").and_then(|v| v.as_u64()).unwrap_or(200) as usize;
            let v: Vec<Value> = app.doc.points.iter().skip(from).take(lim).map(|p| json!([p.number, p.northing, p.easting, p.elevation, p.desc])).collect();
            jtext(json!({"total": app.doc.points.len(), "columnas": ["numero", "norte", "este", "cota", "descripcion"], "puntos": v, "codigos": cota_core::survey::description_codes(&app.doc.points)}))
        }
        "crear_superficie" => {
            let name = st("nombre").unwrap_or_else(|| "Terreno".into());
            let gid = match st("grupo") {
                Some(g) => app.doc.point_groups.iter().find(|x| x.name.eq_ignore_ascii_case(&g)).map(|x| x.id).ok_or_else(|| format!("No hay un grupo «{}»", g))?,
                None => app.doc.point_groups.first().map(|g| g.id).ok_or("No hay grupos de puntos")?,
            };
            if app.doc.points.len() < 3 {
                return Err("Se necesitan al menos 3 puntos (use importar_puntos)".into());
            }
            app.checkpoint();
            let sid = app.doc.create_surface(&name, vec![gid]);
            app.changed();
            app.zoom_extents();
            let s = app.doc.surface(sid).unwrap();
            text(format!("Superficie «{}» creada: {:?}", s.name, s.tin.stats()))
        }
        "consultar_superficie" => {
            let (x, y) = (num("x").ok_or("Falta x")?, num("y").ok_or("Falta y")?);
            let s = find_surface(app, st("superficie").as_deref())?;
            let p = P2::new(x, y);
            match s.tin.elevation_at(p) {
                Some(z) => {
                    let sl = s.tin.slope_at(p);
                    jtext(json!({"superficie": s.name, "x": x, "y": y, "cota": z, "pendiente_pct": sl.map(|v| v.0 * 100.0), "direccion_bajada": sl.map(|v| cota_core::geom::bearing_text(v.1))}))
                }
                None => Err(format!("El punto está fuera de «{}»", s.name)),
            }
        }
        "volumen" => {
            let base = find_surface(app, st("base").as_deref())?;
            if let Some(c) = st("comparacion") {
                let comp = find_surface(app, Some(&c))?;
                let r = base.tin.volume_vs(&comp.tin);
                jtext(json!({"base": base.name, "comparacion": comp.name, "corte_m3": r.cut, "relleno_m3": r.fill, "neto_m3": r.net, "area_m2": r.area}))
            } else if let Some(z) = num("cota") {
                let r = base.tin.volume_vs_elevation(z);
                jtext(json!({"base": base.name, "cota": z, "corte_m3": r.cut, "relleno_m3": r.fill, "neto_m3": r.net, "area_m2": r.area}))
            } else {
                Err("Indique 'comparacion' o 'cota'".into())
            }
        }
        "crear_alineamiento" => {
            let name = st("nombre").unwrap_or_else(|| "Eje".into());
            let pts: Vec<P2> = a.get("vertices").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(arr2).collect()).unwrap_or_default();
            if pts.len() < 2 {
                return Err("Se necesitan al menos 2 vértices".into());
            }
            app.checkpoint();
            let id = app.doc.create_alignment(&name, &pts, num("radio").unwrap_or(30.0));
            app.changed();
            let al = app.doc.alignment(id).unwrap();
            text(format!("Alineamiento «{}» creado: longitud {:.3} m, {} curvas", al.name, al.length(), al.curve_table().len()))
        }
        "info_alineamiento" => {
            let al = find_alignment(app, st("nombre").as_deref())?;
            let mut o = json!({"nombre": al.name, "abscisa_inicial": al.start_station, "abscisa_final": al.end_station(), "longitud": al.length(),
                "curvas": al.curve_table().iter().map(|c| json!({"pi": c.pi_index, "radio": c.radius, "pc": c.sta_pc, "pt": c.sta_pt})).collect::<Vec<_>>()});
            if let Some(stn) = num("abscisa") {
                o["punto"] = json!(al.point_at(stn, num("desplazamiento").unwrap_or(0.0)).map(|(p, _)| [p.x, p.y]));
            }
            if let (Some(x), Some(y)) = (num("x"), num("y")) {
                o["abscisa_desplazamiento"] = json!(al.station_offset(P2::new(x, y)).map(|(s, off)| [s, off]));
            }
            jtext(o)
        }
        "perfil_terreno" => {
            let aid = find_alignment(app, st("alineamiento").as_deref())?.id;
            let sid = find_surface(app, st("superficie").as_deref())?.id;
            app.checkpoint();
            let pid = app.doc.create_surface_profile(aid, sid).ok_or("No se pudo muestrear el perfil (¿el eje está sobre la superficie?)")?;
            let ext = app.doc.extents();
            let _ = app.doc.create_profile_view(aid, P2::new(ext.max.x + 50.0, ext.min.y));
            app.changed();
            let pr = app.doc.profile(pid).unwrap();
            text(format!("Perfil «{}» creado con su vista de perfil", pr.name))
        }
        "informe" => {
            let cmd = match st("tipo").as_deref() {
                Some("curvas") => "TABLACURVAS",
                Some("pvi") => "TABLAPVI",
                Some("redes") => "INFORMERED",
                Some("presion") => "INFORMEPRESION",
                Some("cobertura") => "COBERTURA",
                _ => return text(app.doc.quantities_report()),
            };
            crate::commands::run(app, cmd);
            match app.dialogs.report.take() {
                Some((t, b)) => text(format!("== {} ==\n{}", t, b)),
                None => text(app.log.last().map(|l| l.1.clone()).unwrap_or_default()),
            }
        }
        "crear_explanacion" => {
            let pad: Vec<P2> = a.get("contorno").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(arr2).collect()).unwrap_or_default();
            let (sid, tin) = find_surface(app, st("superficie").as_deref()).map(|s| (s.id, s.tin.clone()))?;
            let (c, r, w) = (num("talud_corte").unwrap_or(1.0), num("talud_relleno").unwrap_or(1.5), num("ancho_maximo").unwrap_or(60.0));
            let z = match num("cota") {
                Some(z) => z,
                None => cota_core::grading::balance(&pad, c, r, w, 1.0, &tin)?,
            };
            app.checkpoint();
            match app.doc.create_grading(&st("nombre").unwrap_or_default(), &pad, z, c, r, w, sid) {
                Ok(m) => {
                    app.changed();
                    app.info(m.clone());
                    text(m)
                }
                Err(e) => {
                    app.undo.pop();
                    Err(e)
                }
            }
        }
        "hojas_planta_perfil" => {
            let id = find_alignment(app, st("alineamiento").as_deref())?.id;
            let want = st("papel").unwrap_or_else(|| "A1".into()).to_lowercase();
            let paper = cota_core::project::PAPERS.iter().position(|p| p.0.to_lowercase().starts_with(&want)).ok_or("Papel no reconocido")?;
            let n0 = app.log.len();
            app.make_sheets(id, paper, num("escala").unwrap_or(1000.0), num("traslape").unwrap_or(20.0));
            text(app.log.iter().skip(n0).map(|l| l.1.clone()).collect::<Vec<_>>().join("\n"))
        }
        "abrir_archivo" => {
            let p = PathBuf::from(st("ruta").ok_or("Falta 'ruta'")?);
            if !p.is_file() {
                return Err(format!("No existe {}", p.display()));
            }
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if matches!(ext.as_str(), "csv" | "txt" | "pnezd") {
                return call(app, "importar_puntos", &json!({"ruta": p}));
            }
            let inserts = matches!(ext.as_str(), "xml" | "landxml");
            if app.dirty && !inserts && !a.get("descartar_cambios").and_then(|v| v.as_bool()).unwrap_or(false) {
                return Err("El dibujo abierto tiene cambios sin guardar. Guárdelo con guardar_proyecto, o confirme con el usuario y repita con descartar_cambios = true.".into());
            }
            let n0 = app.log.len();
            app.open_now(p);
            let msgs: Vec<String> = app.log.iter().skip(n0).map(|l| l.1.clone()).collect();
            text(msgs.join("\n") + if app.job_rx.is_some() { "\n(La conversión del DWG sigue en segundo plano: consulte estado_proyecto hasta que conversion_dwg_en_curso sea false.)" } else { "" })
        }
        "guardar_proyecto" => {
            let mut p = st("ruta").map(PathBuf::from).or_else(|| app.path.clone()).ok_or("El proyecto aún no tiene archivo: indique 'ruta'")?;
            if p.extension().is_none() {
                p.set_extension("cota");
            }
            if !app.save_to(p.clone()) {
                return Err(app.log.last().map(|l| l.1.clone()).unwrap_or_else(|| "No se pudo guardar".into()));
            }
            text(format!("Guardado en {}", p.display()))
        }
        "exportar" => {
            let ruta = PathBuf::from(st("ruta").ok_or("Falta 'ruta'")?);
            let fmt = st("formato").unwrap_or_default().to_lowercase();
            let bytes: Vec<u8> = match fmt.as_str() {
                "pdf" => {
                    let names: Vec<String> = a.get("presentaciones").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    let mut ids: Vec<u64> = app.doc.layouts.iter().filter(|l| names.is_empty() || names.iter().any(|n| n.eq_ignore_ascii_case(&l.name))).map(|l| l.id).collect();
                    if ids.is_empty() {
                        let ext = app.doc.extents();
                        if ext.is_empty() {
                            return Err("No hay nada que trazar".into());
                        }
                        app.checkpoint();
                        let id = app.doc.create_layout("Plano 1", 1, 500.0, ext.center());
                        if let Some(l) = app.doc.layouts.iter_mut().find(|l| l.id == id) {
                            l.scale = ((ext.width() / 0.38).max(ext.height() / 0.25) / 100.0).ceil().max(1.0) * 100.0;
                        }
                        app.changed();
                        ids.push(id);
                    }
                    app.doc.export_pdf(&ids)
                }
                "dxf" => app.doc.export_dxf(true),
                "landxml" | "xml" => app.doc.export_landxml().into_bytes(),
                "csv" => app.doc.points.iter().map(|p| format!("{},{:.4},{:.4},{:.4},{}\n", p.number, p.northing, p.easting, p.elevation, p.desc)).collect::<String>().into_bytes(),
                _ => return Err("Formato: pdf, dxf, landxml o csv".into()),
            };
            std::fs::write(&ruta, &bytes).map_err(|e| format!("No se pudo escribir {}: {e}", ruta.display()))?;
            app.info(format!("Exportado {}", ruta.display()));
            text(format!("Exportado {} ({} bytes)", ruta.display(), bytes.len()))
        }
        "vista" => {
            if let Some(n) = st("presentacion") {
                if n.eq_ignore_ascii_case("modelo") || n.eq_ignore_ascii_case("model") {
                    app.active_layout = None;
                } else {
                    let id = app.doc.layouts.iter().find(|l| l.name.eq_ignore_ascii_case(&n)).map(|l| l.id).ok_or_else(|| format!("No hay una presentación «{}»", n))?;
                    app.active_layout = Some(id);
                    app.paper_fit = true;
                }
            } else if let Some(v) = a.get("ventana").and_then(|v| v.as_array()) {
                let f: Vec<f64> = v.iter().filter_map(|x| x.as_f64()).collect();
                if f.len() != 4 {
                    return Err("ventana = [x0, y0, x1, y1]".into());
                }
                app.active_layout = None;
                app.zoom_request = Some(BBox::from_points([P2::new(f[0], f[1]), P2::new(f[2], f[3])]));
            } else {
                app.active_layout = None;
                app.zoom_extents();
            }
            text("Vista actualizada")
        }
        "captura_pantalla" => Err("La captura solo está disponible con la ventana de Cota 3D abierta".into()),
        _ => Err(format!("Herramienta desconocida: {}", tool)),
    }
}

// ------------------------------------------------------------------ servidor local en la ventana

pub fn port_file() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Cota3D").join("mcp_puerto.txt")
}

/// Secreto de esta sesión: solo quien puede leer los archivos del usuario lo conoce. Cualquier página web
/// abierta en el navegador puede conectarse a 127.0.0.1, así que el puerto por sí solo no protege nada.
fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    // RandomState toma su semilla del generador del sistema operativo
    (0..4).map(|i| { let mut h = std::collections::hash_map::RandomState::new().build_hasher(); h.write_usize(i); format!("{:016x}", h.finish()) }).collect()
}

/// (puerto, secreto) que dejó la ventana.
fn read_port_file() -> Option<(u16, String)> {
    let s = std::fs::read_to_string(port_file()).ok()?;
    let mut it = s.split_whitespace();
    Some((it.next()?.parse().ok()?, it.next()?.to_string()))
}

/// Abre el servidor local de la ventana. Devuelve el receptor de peticiones para el hilo de la interfaz.
pub fn start_server(ctx: egui::Context) -> Option<Receiver<Request>> {
    let mut listener = None;
    for port in FIRST_PORT..FIRST_PORT + 10 {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", port)) {
            listener = Some((l, port));
            break;
        }
    }
    let (listener, port) = listener?;
    let pf = port_file();
    let _ = std::fs::create_dir_all(pf.parent().unwrap());
    let token = new_token();
    let _ = std::fs::write(&pf, format!("{port} {token}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&pf, std::fs::Permissions::from_mode(0o600));
    }
    let (tx, rx) = channel::<Request>();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (tx, ctx, token) = (tx.clone(), ctx.clone(), token.clone());
            std::thread::spawn(move || serve_conn(stream, tx, ctx, token));
        }
    });
    Some(rx)
}

fn serve_conn(stream: TcpStream, tx: Sender<Request>, ctx: egui::Context, token: String) {
    let Ok(mut w) = stream.try_clone() else { return };
    let mut r = BufReader::new(stream);
    // la primera línea tiene que ser la credencial; cualquier otra cosa (un POST de una página web, por
    // ejemplo) cierra la conexión sin leer nada más
    let mut hello = String::new();
    if std::io::Read::take(&mut r, 512).read_line(&mut hello).is_err() {
        return;
    }
    let ok = serde_json::from_str::<Value>(&hello).ok().and_then(|v| v.get("clave").and_then(|c| c.as_str()).map(|c| c == token)).unwrap_or(false);
    if !ok || writeln!(w, "{}", json!({"ok": true, "programa": "Cota 3D"})).is_err() {
        return;
    }
    for line in r.lines() {
        let Ok(line) = line else { return };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { return };
        let id = v.get("id").cloned().unwrap_or(Value::Null);
        let tool = v.get("tool").and_then(|t| t.as_str()).unwrap_or("").to_string();
        let args = v.get("args").cloned().unwrap_or(json!({}));
        let (rtx, rrx) = channel();
        if tx.send(Request { tool, args, reply: rtx }).is_err() {
            return;
        }
        ctx.request_repaint();
        let res = rrx.recv_timeout(Duration::from_secs(600)).unwrap_or_else(|_| Err("Cota 3D no respondió a tiempo".into()));
        let out = encode_reply(id, res);
        if writeln!(w, "{}", out).is_err() {
            return;
        }
    }
}

fn encode_reply(id: Value, res: Result<Vec<Content>, String>) -> Value {
    match res {
        Ok(c) => json!({"id": id, "ok": true, "content": contents_json(&c)}),
        Err(e) => json!({"id": id, "ok": false, "error": e}),
    }
}

fn contents_json(c: &[Content]) -> Value {
    Value::Array(
        c.iter()
            .map(|x| match x {
                Content::Text(t) => json!({"type": "text", "text": t}),
                Content::Image(b) => json!({"type": "image", "data": b, "mimeType": "image/png"}),
            })
            .collect(),
    )
}

/// Imagen de la ventana → PNG en base64, reducida a 1400 px de ancho como máximo.
pub fn png_base64(img: &egui::ColorImage) -> String {
    let (w0, h0) = (img.resolution()[0], img.resolution()[1]);
    let px = img.pixels();
    let k = (w0 as f32 / 1400.0).max(1.0);
    let (w, h) = (((w0 as f32) / k) as usize, ((h0 as f32) / k) as usize);
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let c = px[((y as f32 * k) as usize).min(h0 - 1) * w0 + ((x as f32 * k) as usize).min(w0 - 1)];
            rgb.extend_from_slice(&[c.r(), c.g(), c.b()]);
        }
    }
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut wr) = enc.write_header() {
            let _ = wr.write_image_data(&rgb);
        }
    }
    base64(&buf)
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for ch in data.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if ch.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if ch.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

// ------------------------------------------------------------------ servidor MCP por stdio

fn connect() -> Option<TcpStream> {
    let (port, token) = read_port_file()?;
    let s = TcpStream::connect_timeout(&(std::net::Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(500)).ok()?;
    let mut w = s.try_clone().ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    writeln!(w, "{}", json!({"clave": token})).ok()?;
    // byte a byte: el lector de verdad se crea después y no debe perder nada
    let mut line = Vec::new();
    let mut b = [0u8; 1];
    while line.len() < 512 {
        std::io::Read::read_exact(&mut w, &mut b).ok()?;
        if b[0] == b'\n' {
            break;
        }
        line.push(b[0]);
    }
    if !String::from_utf8_lossy(&line).contains("Cota 3D") {
        return None;
    }
    let _ = s.set_read_timeout(Some(Duration::from_secs(900)));
    Some(s)
}

enum Backend {
    Window(TcpStream, BufReader<TcpStream>),
    Headless(Box<App>),
}

impl Backend {
    fn open(launch: bool) -> Backend {
        if let Some(s) = connect() {
            let r = BufReader::new(s.try_clone().unwrap());
            return Backend::Window(s, r);
        }
        if launch && std::env::var_os("COTA_MCP_SIN_VENTANA").is_none() {
            if let Ok(exe) = std::env::current_exe() {
                let mut c = std::process::Command::new(exe);
                c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                if c.spawn().is_ok() {
                    for _ in 0..60 {
                        std::thread::sleep(Duration::from_millis(500));
                        if let Some(s) = connect() {
                            let r = BufReader::new(s.try_clone().unwrap());
                            return Backend::Window(s, r);
                        }
                    }
                }
            }
        }
        Backend::Headless(Box::new(App::new()))
    }

    fn call(&mut self, tool: &str, args: &Value) -> Value {
        match self {
            Backend::Window(w, r) => {
                let req = json!({"id": 1, "tool": tool, "args": args});
                let mut line = String::new();
                if writeln!(w, "{}", req).is_ok() && r.read_line(&mut line).map(|n| n > 0).unwrap_or(false) {
                    if let Ok(v) = serde_json::from_str::<Value>(&line) {
                        return v;
                    }
                }
                // la ventana se cerró: reabrir y reintentar una vez
                *self = Backend::open(true);
                if let Backend::Window(..) = self {
                    return self.call(tool, args);
                }
                let v = self.call(tool, args);
                v
            }
            Backend::Headless(app) => encode_reply(Value::Null, call(app, tool, args)),
        }
    }
}

/// `Cota3D.exe --mcp`: servidor MCP por stdio (JSON-RPC 2.0, un mensaje por línea).
pub fn stdio_server() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    let mut backend: Option<Backend> = None;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            let _ = writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "JSON no válido"}}));
            let _ = out.flush();
            continue;
        };
        let Some(id) = msg.get("id").cloned() else { continue }; // notificación
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let result: Result<Value, (i64, String)> = match method {
            "initialize" => {
                let pv = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or(PROTOCOL_VERSION).to_string();
                Ok(json!({
                    "protocolVersion": pv,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "cota3d", "title": "Cota 3D", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": "Cota 3D es un programa de diseño civil (topografía, superficies, alineamientos, perfiles, obras lineales, redes, CAD, DWG). Use estado_proyecto para ver qué hay abierto, ejecutar_comando para cualquier comando de la línea de comandos (AYUDA lista todos) y captura_pantalla para ver el resultado. Coordenadas en metros: x = Este, y = Norte."
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let b = backend.get_or_insert_with(|| Backend::open(true));
                let r = b.call(&name, &args);
                if r.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                    Ok(json!({"content": r.get("content").cloned().unwrap_or(json!([])), "isError": false}))
                } else {
                    let e = r.get("error").and_then(|v| v.as_str()).unwrap_or("Error").to_string();
                    Ok(json!({"content": [{"type": "text", "text": e}], "isError": true}))
                }
            }
            "resources/list" => Ok(json!({"resources": []})),
            "prompts/list" => Ok(json!({"prompts": []})),
            _ => Err((-32601, format!("Método no soportado: {}", method))),
        };
        let resp = match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err((c, m)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": m}}),
        };
        let _ = writeln!(out, "{}", resp);
        let _ = out.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_work_headless() {
        let mut a = App::new();
        let t = |c: &Result<Vec<Content>, String>| match c {
            Ok(v) => match &v[0] {
                Content::Text(s) => s.clone(),
                _ => String::new(),
            },
            Err(e) => panic!("{e}"),
        };
        let r = call(&mut a, "importar_puntos", &json!({"texto": "1,100,200,10,TN\n2,100,260,12,TN\n3,160,200,11,TN\n4,160,260,15,TN\n5,130,230,13,TN"}));
        assert!(t(&r).contains("5 puntos"), "{}", t(&r));
        let r = call(&mut a, "crear_superficie", &json!({"nombre": "EG"}));
        assert!(t(&r).contains("EG"));
        let r = call(&mut a, "consultar_superficie", &json!({"x": 230.0, "y": 130.0}));
        assert!(t(&r).contains("\"cota\""), "{}", t(&r));
        let r = call(&mut a, "agregar_geometria", &json!({"capa": "C-PRUEBA", "objetos": [{"tipo": "linea", "a": [0, 0], "b": [10, 0]}, {"tipo": "circulo", "centro": [5, 5], "radio": 2}, {"tipo": "texto", "punto": [1, 1], "texto": "Hola"}]}));
        assert!(t(&r).contains("\"creados\": 3"));
        let r = call(&mut a, "ejecutar_comando", &json!({"entradas": ["LINEA", "0,0", "@5,0", ""]}));
        assert!(t(&r).contains("Seleccionar") || t(&r).contains("comando activo"));
        assert_eq!(a.doc.entities.len(), 4);
        let r = call(&mut a, "crear_alineamiento", &json!({"nombre": "Eje 1", "vertices": [[200, 100], [230, 130], [260, 160]], "radio": 20}));
        assert!(t(&r).contains("Eje 1"));
        let r = call(&mut a, "info_alineamiento", &json!({"abscisa": 10.0}));
        assert!(t(&r).contains("punto"));
        let r = call(&mut a, "volumen", &json!({"base": "EG", "cota": 12.0}));
        assert!(t(&r).contains("corte_m3"));
        let dir = std::env::temp_dir().join("cota_mcp_test");
        std::fs::create_dir_all(&dir).unwrap();
        let r = call(&mut a, "exportar", &json!({"formato": "pdf", "ruta": dir.join("p.pdf")}));
        assert!(t(&r).contains("Exportado"));
        let r = call(&mut a, "guardar_proyecto", &json!({"ruta": dir.join("p.cota")}));
        assert!(t(&r).contains("Guardado"));
        let r = call(&mut a, "estado_proyecto", &json!({}));
        assert!(t(&r).contains("\"puntos\": 5"));
        assert!(call(&mut a, "no_existe", &json!({})).is_err());
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert!(tools().as_array().unwrap().len() >= 18);
    }
}
