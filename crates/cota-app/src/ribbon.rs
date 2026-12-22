//! Cinta de opciones con paneles titulados, botón de aplicación y barra de acceso rápido.
use crate::app::{App, Ribbon};
use crate::icons::{self, Icon};
use crate::theme;
use egui::{Color32, RichText, Sense, Stroke};

enum Col {
    Large(Icon, &'static str, &'static str),
    Stack(Vec<(Icon, &'static str, &'static str)>),
    LayerCombo,
}

struct Panel {
    title: &'static str,
    cols: Vec<Col>,
}

fn panels(tab: Ribbon) -> Vec<Panel> {
    use Col::*;
    use Icon as I;
    match tab {
        Ribbon::Gestionar => vec![
            Panel { title: "Limpieza", cols: vec![Large(I::Purge, "Purgar capas", "PURGAR"), Large(I::Rotate, "Recalcular todo", "RECALCULAR")] },
            Panel { title: "Normas y capas", cols: vec![Large(I::Layers, "Administrador de capas", "CAPA"), Large(I::Settings, "Configuración del dibujo", "CONFIG")] },
            Panel { title: "Aplicaciones", cols: vec![Large(I::Dwg, "Convertidor DWG", "CONVERTIDORDWG"), Large(I::CommandLine, "Línea de comandos", "LINEACOMANDOS")] },
        ],
        Ribbon::Topografia => vec![
            Panel { title: "Datos de levantamiento", cols: vec![Large(I::ImportPoints, "Importar puntos", "IMPORTARPUNTOS"), Stack(vec![(I::PointEditor, "Editor de puntos", "EDITORPUNTOS"), (I::PointGroups, "Grupos de puntos", "GRUPOS"), (I::CogoPoint, "Punto COGO", "COGO")])] },
            Panel { title: "Poligonales", cols: vec![Large(I::Traverse, "Editor de poligonal", "POLIGONAL")] },
            Panel { title: "Figuras", cols: vec![Large(I::Figures, "Figuras por código", "FIGURAS")] },
            Panel { title: "Consultas", cols: vec![Stack(vec![(I::IdPoint, "ID de punto", "ID"), (I::Distance, "Distancia", "DIST"), (I::StationOffset, "Abscisa / desplaz.", "ABSDESP")])] },
        ],
        Ribbon::Ferroviario => vec![
            Panel { title: "Trazado", cols: vec![Large(I::Alignment, "Alineamiento ferroviario", "ALINEAMIENTO"), Large(I::AlignEdit, "Editar alineamiento", "EDITARALIN")] },
            Panel { title: "Peralte (cant)", cols: vec![Large(I::Cant, "Tabla de peralte", "PERALTEFERRO")] },
            Panel { title: "Vía", cols: vec![Large(I::Rail, "Líneas de riel", "RIELES"), Large(I::Corridor, "Obra lineal", "CORREDOR")] },
        ],
        Ribbon::Transparentes => vec![
            Panel {
                title: "Planta (al pedir un punto)",
                cols: vec![
                    Stack(vec![(I::Transparent, "'NE  Norte / Este", "'NE"), (I::Transparent, "'BD  Rumbo / distancia", "'BD"), (I::Transparent, "'ZD  Azimut / distancia", "'ZD")]),
                    Stack(vec![(I::Transparent, "'AD  Ángulo / distancia", "'AD"), (I::Transparent, "'PD  Distancia en dirección", "'PD"), (I::Transparent, "'SO  Abscisa / desplazamiento", "'SO")]),
                    Stack(vec![(I::Transparent, "'PN  Número de punto", "'PN"), (I::Transparent, "@dx,dy  Relativa", "'@"), (I::Transparent, "@d<ang  Polar", "'@<")]),
                ],
            },
        ],
        Ribbon::Express => vec![
            Panel { title: "Modificar", cols: vec![Stack(vec![(I::Join, "Unir", "UNIR"), (I::Explode, "Descomponer", "DESCOMPONER"), (I::Break, "Partir", "PARTIR")]), Stack(vec![(I::ArrayRect, "Matriz rectangular", "MATRIZ"), (I::ArrayPolar, "Matriz polar", "MATRIZPOLAR"), (I::Offset, "Desfase", "DESFASE")])] },
            Panel { title: "Capas", cols: vec![Large(I::Purge, "Purgar capas", "PURGAR"), Large(I::Layers, "Capas", "CAPA")] },
            Panel { title: "Consultas", cols: vec![Large(I::List, "Listar", "LISTAR")] },
        ],
        Ribbon::Ayuda => vec![
            Panel { title: "Ayuda", cols: vec![Large(I::Help, "Comandos", "AYUDA"), Large(I::Report, "Comparación con Civil 3D", "COBERTURA")] },
            Panel { title: "Aprender", cols: vec![Large(I::Sample, "Proyecto de ejemplo", "EJEMPLO")] },
        ],
        Ribbon::Inicio => vec![
            Panel { title: "Paletas", cols: vec![Stack(vec![(I::Toolspace, "Toolspace", "TOOLSPACE"), (I::Properties, "Propiedades", "PROPIEDADES"), (I::View3d, "Visor 3D", "VISOR3D")])] },
            Panel {
                title: "Crear datos del terreno",
                cols: vec![
                    Large(I::ImportPoints, "Puntos", "IMPORTARPUNTOS"),
                    Large(I::Surface, "Superficies", "SUPERFICIE"),
                    Stack(vec![(I::CogoPoint, "Punto COGO", "COGO"), (I::PointEditor, "Editor de puntos", "EDITORPUNTOS"), (I::PointGroups, "Grupos de puntos", "GRUPOS")]),
                ],
            },
            Panel {
                title: "Crear diseño",
                cols: vec![
                    Large(I::Alignment, "Alineamiento", "ALINEAMIENTO"),
                    Large(I::Profile, "Perfil", "PERFIL"),
                    Large(I::Corridor, "Obra lineal", "CORREDOR"),
                    Stack(vec![(I::Assembly, "Ensamblaje", "ENSAMBLAJE"), (I::PipeNetwork, "Red de tuberías", "RED"), (I::PressureNetwork, "Red a presión", "PRESION")]),
                ],
            },
            Panel {
                title: "Perfil y vista de sección",
                cols: vec![Stack(vec![(I::ProfileView, "Vista de perfil", "PERFIL"), (I::SampleLines, "Líneas de muestreo", "SECCIONES"), (I::SectionView, "Vistas de sección", "SECCIONES")])],
            },
            Panel {
                title: "Dibujo",
                cols: vec![
                    Stack(vec![(I::Line, "Línea", "LINEA"), (I::Polyline, "Polilínea", "PLINEA"), (I::Circle, "Círculo", "CIRCULO")]),
                    Stack(vec![(I::Arc, "Arco", "ARCO"), (I::Rect, "Rectángulo", "RECTANGULO"), (I::Polygon, "Polígono", "POLIGONO")]),
                ],
            },
            Panel {
                title: "Modificar",
                cols: vec![
                    Stack(vec![(I::Move, "Desplazar", "MOVER"), (I::Copy, "Copiar", "COPIAR"), (I::Rotate, "Girar", "ROTAR")]),
                    Stack(vec![(I::Trim, "Recortar", "RECORTAR"), (I::Extend, "Alargar", "ALARGAR"), (I::Offset, "Desfase", "DESFASE")]),
                    Stack(vec![(I::Fillet, "Empalme", "EMPALME"), (I::Mirror, "Simetría", "SIMETRIA"), (I::Erase, "Borrar", "BORRAR")]),
                ],
            },
            Panel { title: "Anotación", cols: vec![Stack(vec![(I::Text, "Texto", "TEXTO"), (I::Dim, "Cota", "COTA"), (I::Report, "Tabla de curvas", "TABLACURVAS")])] },
            Panel { title: "Capas", cols: vec![Large(I::Layers, "Propiedades de capa", "CAPA"), LayerCombo] },
        ],
        Ribbon::Insertar => vec![
            Panel {
                title: "Importar",
                cols: vec![
                    Large(I::ImportPoints, "Puntos desde archivo", "IMPORTARPUNTOS"),
                    Large(I::Dwg, "Dibujo DWG", "ABRIRDWG"),
                    Large(I::Dxf, "Dibujo DXF", "IMPORTARDXF"),
                    Large(I::LandXml, "LandXML", "IMPORTARLANDXML"),
                ],
            },
            Panel { title: "Datos de superficie", cols: vec![Stack(vec![(I::Breakline, "Línea de quiebre", "QUIEBRE"), (I::Boundary, "Contorno", "CONTORNO"), (I::Points, "Desde entidades", "DESDEDXF")])] },
            Panel { title: "Ejemplo", cols: vec![Large(I::Sample, "Proyecto de ejemplo", "EJEMPLO")] },
        ],
        Ribbon::Anotar => vec![
            Panel { title: "Texto y cotas", cols: vec![Large(I::Text, "Texto", "TEXTO"), Large(I::Dim, "Cota alineada", "COTA")] },
            Panel { title: "Etiquetas y tablas", cols: vec![Stack(vec![(I::Report, "Tabla de curvas", "TABLACURVAS"), (I::Report, "Tabla de PVI", "TABLAPVI"), (I::Settings, "Etiquetas de puntos", "CONFIG")])] },
            Panel { title: "Escala de anotación", cols: vec![Large(I::Settings, "Configuración del dibujo", "CONFIG")] },
        ],
        Ribbon::Modificar => vec![
            Panel {
                title: "Diseño",
                cols: vec![
                    Large(I::SurfaceProps, "Superficie", "PROPSUP"),
                    Large(I::AlignEdit, "Alineamiento", "EDITARALIN"),
                    Large(I::Profile, "Perfil", "PERFIL"),
                    Stack(vec![(I::Assembly, "Ensamblaje", "ENSAMBLAJE"), (I::Corridor, "Obra lineal", "CORREDOR"), (I::AlignPoly, "Alin. desde polilínea", "ALINPOL")]),
                ],
            },
            Panel { title: "Redes", cols: vec![Large(I::PipeNetwork, "Red de tuberías", "RED"), Large(I::PressureNetwork, "Red a presión", "PRESION")] },
            Panel {
                title: "Modificar",
                cols: vec![
                    Stack(vec![(I::Move, "Desplazar", "MOVER"), (I::Copy, "Copiar", "COPIAR"), (I::Rotate, "Girar", "ROTAR")]),
                    Stack(vec![(I::Scale, "Escala", "ESCALA"), (I::Mirror, "Simetría", "SIMETRIA"), (I::Erase, "Borrar", "BORRAR")]),
                ],
            },
            Panel {
                title: "Editar geometría",
                cols: vec![
                    Stack(vec![(I::Offset, "Desfase", "DESFASE"), (I::Trim, "Recortar", "RECORTAR"), (I::Extend, "Alargar", "ALARGAR")]),
                    Stack(vec![(I::Fillet, "Empalme", "EMPALME"), (I::Break, "Partir", "PARTIR"), (I::Join, "Unir", "UNIR")]),
                    Stack(vec![(I::Explode, "Descomponer", "DESCOMPONER"), (I::ArrayRect, "Matriz rectangular", "MATRIZ"), (I::ArrayPolar, "Matriz polar", "MATRIZPOLAR")]),
                ],
            },
            Panel { title: "Regenerar", cols: vec![Large(I::Rotate, "Recalcular todo", "RECALCULAR")] },
        ],
        Ribbon::Analizar => vec![
            Panel {
                title: "Consultas",
                cols: vec![
                    Large(I::Distance, "Distancia", "DIST"),
                    Stack(vec![(I::Area, "Área", "AREA"), (I::Spot, "Cota y pendiente", "COTAPUNTO"), (I::StationOffset, "Abscisa / desplaz.", "ABSDESP")]),
                    Stack(vec![(I::IdPoint, "ID de punto", "ID"), (I::List, "Listar", "LISTAR")]),
                ],
            },
            Panel { title: "Análisis de flujo", cols: vec![Large(I::WaterDrop, "Gota de agua", "GOTAAGUA")] },
            Panel {
                title: "Volúmenes y materiales",
                cols: vec![Large(I::Volumes, "Volúmenes de superficie", "PROPSUP"), Large(I::SectionView, "Volúmenes por secciones", "SECCIONES"), Large(I::Quantities, "Cantidades", "CANTIDADES")],
            },
            Panel { title: "Diseño", cols: vec![Large(I::Hydrology, "Hidrología", "HIDROLOGIA"), Large(I::Interference, "Interferencias", "INTERFERENCIAS")] },
        ],
        Ribbon::Vista => vec![
            Panel { title: "Navegar", cols: vec![Large(I::Pan, "Encuadre", "ENCUADRE"), Large(I::ZoomExtents, "Extensión", "ZE"), Large(I::ZoomWindow, "Ventana", "ZW")] },
            Panel { title: "Visualización", cols: vec![Large(I::View3d, "Visor 3D", "VISOR3D"), Large(I::Grid, "Rejilla", "REJILLA")] },
            Panel { title: "Paletas", cols: vec![Stack(vec![(I::Toolspace, "Toolspace", "TOOLSPACE"), (I::Properties, "Propiedades", "PROPIEDADES"), (I::CommandLine, "Línea de comandos", "LINEACOMANDOS")])] },
        ],
        Ribbon::Salida => vec![
            Panel { title: "Trazar", cols: vec![Large(I::Plot, "Presentaciones y PDF", "PLANO")] },
            Panel {
                title: "Exportar",
                cols: vec![Large(I::Dwg, "DWG", "GUARDARDWG"), Large(I::Dxf, "DXF", "EXPORTARDXF"), Large(I::LandXml, "LandXML", "EXPORTARLANDXML"), Large(I::Csv, "Puntos CSV", "EXPORTARPUNTOS")],
            },
            Panel { title: "Informes", cols: vec![Large(I::Quantities, "Cantidades", "CANTIDADES"), Stack(vec![(I::Report, "Tabla de curvas", "TABLACURVAS"), (I::Report, "Tabla de PVI", "TABLAPVI"), (I::Report, "Informe de redes", "INFORMERED")])] },
        ],
    }
}

const CONTENT_H: f32 = 70.0;

fn large_button(ui: &mut egui::Ui, ic: Icon, label: &str, tip: &str) -> bool {
    // ancho según la palabra más larga, para no cortar palabras
    let font = egui::FontId::proportional(11.0);
    let longest = label
        .split_whitespace()
        .map(|w| ui.painter().layout_no_wrap(w.to_string(), font.clone(), theme::TEXT).size().x)
        .fold(0.0f32, f32::max);
    let width = (longest + 12.0).clamp(54.0, 110.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, CONTENT_H), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect.shrink(1.0), 3.0, theme::HOVER);
        ui.painter().rect_stroke(rect.shrink(1.0), 3.0, Stroke::new(1.0, theme::HOVER_BORDER), egui::StrokeKind::Inside);
    }
    let ir = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 20.0), egui::vec2(30.0, 30.0));
    icons::paint(ui.painter(), ir, ic);
    let mut job = egui::text::LayoutJob::simple(label.to_string(), font, theme::TEXT, width - 6.0);
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let pos = egui::pos2(rect.center().x, rect.top() + 38.0);
    ui.painter().galley(pos, galley, theme::TEXT);
    resp.on_hover_text(tip).clicked()
}

fn small_button(ui: &mut egui::Ui, ic: Icon, label: &str, tip: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), theme::TEXT);
    let w = galley.size().x + 28.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w.max(60.0), 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, theme::HOVER);
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, theme::HOVER_BORDER), egui::StrokeKind::Inside);
    }
    icons::paint(ui.painter(), egui::Rect::from_min_size(rect.left_top() + egui::vec2(3.0, 3.0), egui::vec2(16.0, 16.0)), ic);
    ui.painter().galley(rect.left_top() + egui::vec2(24.0, (22.0 - galley.size().y) / 2.0), galley, theme::TEXT);
    resp.on_hover_text(tip).clicked()
}

/// Fila superior: botón de aplicación, barra de acceso rápido, título y ayuda.
pub fn title_row(app: &mut App, ui: &mut egui::Ui) {
    let mut cmd: Option<&str> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let logo = RichText::new(" C3 ").strong().size(15.0).color(Color32::WHITE).background_color(theme::LOGO);
        ui.menu_button(logo, |ui| {
            ui.set_min_width(240.0);
            ui.label(RichText::new("Cota 3D").strong().color(theme::ACCENT));
            ui.separator();
            for (ic, label, c) in [
                (Icon::New, "Nuevo", "NUEVO"),
                (Icon::Open, "Abrir…", "ABRIR"),
                (Icon::Save, "Guardar", "GUARDAR"),
                (Icon::Save, "Guardar como…", "GUARDARCOMO"),
                (Icon::ImportPoints, "Importar puntos…", "IMPORTARPUNTOS"),
                (Icon::Dwg, "Abrir DWG…", "ABRIRDWG"),
                (Icon::Dwg, "Guardar como DWG…", "GUARDARDWG"),
                (Icon::Dxf, "Importar DXF…", "IMPORTARDXF"),
                (Icon::LandXml, "Importar LandXML…", "IMPORTARLANDXML"),
                (Icon::Dxf, "Exportar DXF…", "EXPORTARDXF"),
                (Icon::LandXml, "Exportar LandXML…", "EXPORTARLANDXML"),
                (Icon::Plot, "Trazar (PDF)…", "PLANO"),
                (Icon::Sample, "Abrir ejemplo", "EJEMPLO"),
                (Icon::Settings, "Configuración del dibujo", "CONFIG"),
            ] {
                if small_button(ui, ic, label, c) {
                    cmd = Some(c);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Salir de Cota 3D").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        ui.add_space(6.0);
        for (ic, tip, c) in [
            (Icon::New, "Nuevo (Ctrl+N)", "NUEVO"),
            (Icon::Open, "Abrir (Ctrl+O)", "ABRIR"),
            (Icon::Save, "Guardar (Ctrl+S)", "GUARDAR"),
            (Icon::Plot, "Trazar", "PLANO"),
            (Icon::Undo, "Deshacer (Ctrl+Z)", "DESHACER"),
            (Icon::Redo, "Rehacer (Ctrl+Y)", "REHACER"),
        ] {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 3.0, theme::HOVER);
            }
            icons::paint(ui.painter(), r.shrink(4.0), ic);
            if resp.on_hover_text(tip).clicked() {
                cmd = Some(c);
            }
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Diseño civil 3D").color(theme::MUTED).size(12.0));
        let title = app.window_title();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
            icons::paint(ui.painter(), r.shrink(3.0), Icon::Help);
            if resp.on_hover_text("Ayuda: comandos").clicked() {
                cmd = Some("AYUDA");
            }
            ui.add_space(12.0);
            ui.label(RichText::new(title).color(theme::TEXT).size(12.5));
        });
    });
    if let Some(c) = cmd {
        crate::commands::run(app, c);
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    // pestañas
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (r, name) in [
            (Ribbon::Inicio, "Inicio"),
            (Ribbon::Insertar, "Insertar"),
            (Ribbon::Anotar, "Anotar"),
            (Ribbon::Modificar, "Modificar"),
            (Ribbon::Analizar, "Analizar"),
            (Ribbon::Vista, "Vista"),
            (Ribbon::Gestionar, "Gestionar"),
            (Ribbon::Salida, "Salida"),
            (Ribbon::Topografia, "Topografía"),
            (Ribbon::Ferroviario, "Ferroviario"),
            (Ribbon::Transparentes, "Transparentes"),
            (Ribbon::Express, "Express"),
            (Ribbon::Ayuda, "Ayuda"),
        ] {
            let sel = app.ribbon == r;
            let galley = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(13.0), if sel { theme::TEXT } else { theme::MUTED });
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 26.0, 26.0), Sense::click());
            if sel {
                ui.painter().rect_filled(rect, egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, theme::RIBBON);
                ui.painter().line_segment([rect.left_bottom() + egui::vec2(6.0, -1.0), rect.right_bottom() + egui::vec2(-6.0, -1.0)], Stroke::new(2.0, theme::ACCENT));
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, 4.0, theme::HOVER);
            }
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, theme::TEXT);
            if resp.clicked() {
                app.ribbon = r;
            }
        }
    });
    // paneles
    let mut cmd: Option<&'static str> = None;
    egui::Frame::default().fill(theme::RIBBON).inner_margin(egui::Margin::symmetric(4, 3)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::ScrollArea::horizontal().id_salt("ribbon_panels").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for p in panels(app.ribbon) {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            ui.set_height(CONTENT_H);
                            for c in &p.cols {
                                match c {
                                    Col::Large(ic, l, k) => {
                                        if large_button(ui, *ic, l, k) {
                                            cmd = Some(k);
                                        }
                                    }
                                    Col::Stack(items) => {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            for (ic, l, k) in items {
                                                if small_button(ui, *ic, l, k) {
                                                    cmd = Some(k);
                                                }
                                            }
                                        });
                                    }
                                    Col::LayerCombo => {
                                        ui.vertical(|ui| {
                                            ui.add_space(4.0);
                                            let cur = app.doc.current_layer.clone();
                                            let names: Vec<(String, u8, bool)> = app.doc.layers.iter().map(|l| (l.name.clone(), l.color, l.on)).collect();
                                            egui::ComboBox::from_id_salt("rib_layer").width(170.0).selected_text(&cur).show_ui(ui, |ui| {
                                                for (n, c, on) in names {
                                                    let t = RichText::new(if on { n.clone() } else { format!("{} (apagada)", n) }).color(theme::rgb(cota_core::cad::aci_rgb(c)));
                                                    if ui.selectable_label(n == cur, t).clicked() {
                                                        app.doc.current_layer = n;
                                                    }
                                                }
                                            });
                                            ui.add_space(4.0);
                                            ui.label(RichText::new("Capa actual").color(theme::MUTED).size(11.0));
                                        });
                                    }
                                }
                            }
                        });
                        // título del panel
                        let w = ui.min_rect().width().max(60.0);
                        let (tr, _) = ui.allocate_exact_size(egui::vec2(w, 17.0), Sense::hover());
                        ui.painter().rect_filled(tr, 0.0, theme::RIBBON_TITLE);
                        ui.painter().text(tr.center(), egui::Align2::CENTER_CENTER, p.title, egui::FontId::proportional(11.0), theme::MUTED);
                    });
                    // separador entre paneles
                    let (sr, _) = ui.allocate_exact_size(egui::vec2(9.0, CONTENT_H + 17.0), Sense::hover());
                    ui.painter().line_segment([sr.center_top() + egui::vec2(0.0, 4.0), sr.center_bottom() - egui::vec2(0.0, 4.0)], Stroke::new(1.0, theme::BORDER));
                }
            });
        });
    });
    if let Some(c) = cmd {
        crate::commands::run(app, c);
    }
}
