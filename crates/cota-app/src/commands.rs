//! Línea de comandos al estilo AutoCAD (español e inglés) y proyecto de ejemplo.
use crate::app::{App, Tool};
use cota_core::cad::{Geometry, ObjRef};
use cota_core::geom::P2;
use cota_core::Project;

pub const HELP: &str = "COMANDOS (español / inglés)

Dibujo
  LINEA / LINE (L)          Líneas por puntos
  PLINEA / PLINE (PL)       Polilínea (Enter termina, C cierra)
  CIRCULO / CIRCLE (C)      Centro y radio
  ARCO / ARC (A)            Arco por 3 puntos
  PUNTO / POINT (PO)        Punto CAD (toma la cota de la superficie)
  TEXTO / TEXT (T)          Texto: TEXTO <altura> <contenido>
  COTA / DIM (DI)           Cota alineada
  MOVER / MOVE (M)          Mover la selección
  COPIAR / COPY (CO)        Copiar la selección
  ROTAR / ROTATE (RO)       Rotar la selección
  ESCALA / SCALE (SC)       Escalar la selección (factor)
  SIMETRIA / MIRROR (MI)    Copia reflejada respecto a un eje
  BORRAR / ERASE (B, E)     Borrar la selección
  RECTANGULO (REC), POLIGONO <lados> [I|C] (POL)
  DESFASE <dist> (O)        Copia paralela (escriba otro número para cambiar la distancia)
  RECORTAR (TR), ALARGAR (EX), EMPALME <radio> (F), PARTIR (BR)
  UNIR (J), DESCOMPONER (X), MATRIZ <filas> <cols> <dx> <dy>, MATRIZPOLAR <n> [ángulo]
  LISTAR (LI), ID, ENCUADRE (P), REGEN (RE), PURGAR (PU)

  SOMBREADO (H), ELIPSE (EL), SPLINE (SPL), NUBE, DIRECTRIZ <texto> (LE)
  CHAFLAN <d1> [d2] (CHA), ESTIRAR (S), ALINEAR, INSERTARTABLA <tipo> (TB)
  Arrastre los cuadros azules de un objeto designado para modificarlo

Comandos transparentes (mientras se pide un punto)
  'NE norte este · 'BD rumbo dist · 'ZD azimut dist · 'AD ángulo dist
  'PD dist · 'SO abscisa desplaz · 'PN número · @dx,dy · @d<ang
  DIST (DI)                 Medir distancia
  AREA (AA)                 Medir área
  CAPA / LAYER (LA)         Administrador de capas
  DESHACER / U, REHACER / REDO
  ZOOM E / ZE               Zoom a la extensión;  ZOOM V / ZW  zoom ventana

Topografía y superficies
  IMPORTARPUNTOS / IMPORTPOINTS     Importar CSV/TXT (PNEZD, PENZD, NEZ…)
  PUNTOCOGO / COGO                  Crear puntos COGO con clic
  EDITORPUNTOS                      Tabla de puntos
  SUPERFICIE / SURFACE              Crear superficie TIN
  PROPSUP                           Estilo, análisis, estadísticas y volúmenes
  QUIEBRE / BREAKLINE               Línea de quiebre en la superficie
  CONTORNO / BOUNDARY               Contorno exterior
  COTAPUNTO / SPOT                  Cota y pendiente en un punto
  GOTAAGUA                          Trayectoria del agua (máxima pendiente)
  POLIGONAL                         Editor de poligonales (rumbos/azimuts, cierre, Bowditch)
  FIGURAS [códigos]                 Une puntos por código de descripción (INI inicia, C cierra)

Ferroviario
  PERALTEFERRO <km/h> [trocha]      Peralte de equilibrio y aplicado por curva
  RIELES [trocha]                   Líneas de riel izquierdo, eje y derecho

  INTERSECCION, GLORIETA            Bordes con radios, isletas, cotas y superficie; siguen a sus ejes
  ETIQUETA COTA|ABSCISA|LINDERO|AREA   Etiqueta que se actualiza sola;  ESTILOETIQUETA cambia el texto

Bloques, referencias y nubes
  BLOQUE <nombre>, INSERTAR <nombre>, BLOQUES, EDITARBLOQUE, GUARDARBLOQUE
  REFX, ENLAZARX <archivo>          Referencias externas DWG, DXF o .cota
  ENLAZARIMG <archivo>              Ortofoto o imagen (usa su archivo .tfw, .jgw… si lo trae)
  NUBEPUNTOS <archivo>, NUBES, NUBETERRENO <cada cuánto> <pendiente> <ancho>

Mapa de fondo (necesita internet)
  MAPA                              Enciende o apaga la foto satelital debajo del dibujo
  MAPA HIBRIDO | CALLES             Con nombres de calles, o solo calles
  MAPA UBICAR                       Para dibujos en coordenadas locales
  MAPA FIJAR                        Deja la foto como imagen: sirve sin internet y sale en el PDF

Vista 3D
  VISOR3D (3D)                      Todo el proyecto en 3D: plano, terreno, redes, nubes
  ALTURAOBJETO <m>, ELEVAR <cota>   Levanta o sube los objetos designados
  TERRENOPLANO                      Superficie con las curvas de nivel del plano

  EXPLANACION                       Plataforma con taludes hasta el terreno; busca la cota que compensa
  CUENCA                            Área aportante a un punto, recorrido más largo y Tc
  LOTE [nombre], DIVIDIRLOTE <m²>   Linderos, áreas y división de predios

Vías
  PERALTE                           Peralte de los carriles en las curvas
  PLANTAPERFIL                      Hojas planta-perfil automáticas
  ALINEAMIENTO / ALIGNMENT (AL)     Alineamiento por PI (radio por defecto: ALINEAMIENTO <radio>)
  ALINPOL                           Alineamiento desde polilínea seleccionada
  EDITARALIN                        Tabla de PI, radios, velocidad, chequeos e informes
  PERFIL / PROFILE                  Perfiles de terreno, rasante y vista de perfil
  ENSAMBLAJE / ASSEMBLY             Sección típica
  CORREDOR / CORRIDOR               Corredor y superficie de rasante
  SECCIONES / SECTIONS              Líneas de muestreo, secciones, volúmenes y masas
  ABSDESP / STATIONOFFSET           Abscisa y desplazamiento de un punto

Redes
  RED / PIPENETWORK                 Red por gravedad (sanitario/pluvial)
  PRESION / PRESSURENETWORK         Red a presión
  INTERFERENCIAS                    Cruces entre redes
  HIDROLOGIA                        Racional, Kirpich, FAA

Planos y archivos
  PLANO / LAYOUT                    Presentaciones y PDF
  ABRIRDWG, GUARDARDWG [versión]    Abrir y guardar DWG (usa AutoCAD/Civil 3D, ODA o LibreDWG)
  CONVERTIDORDWG                    Ver qué convertidor DWG se usa
  EXPORTARDXF, EXPORTARLANDXML, EXPORTARPDF
  GUARDAR / SAVE, ABRIR / OPEN, NUEVO / NEW
  CANTIDADES                        Informe de cantidades
  VISOR3D / 3D                      Visor 3D
  EJEMPLO                           Cargar el proyecto de ejemplo

Durante un comando puede escribir coordenadas absolutas (x,y), relativas (@dx,dy)
o polares (@dist<ángulo). Enter o clic derecho termina; Esc cancela.
El programa guarda una copia automática cada 2 minutos; si se cierra mal, la ofrece al volver a abrir.
F3 activa/desactiva referencias a objetos (REFENT elige cuáles); F8 el modo ortogonal.
Rueda: zoom en el cursor. Botón central o derecho arrastrando: encuadre.";

/// Comandos para el autocompletado de la línea de comandos: (nombre, alias, descripción).
pub const COMMAND_LIST: &[(&str, &str, &str)] = &[
    ("LINEA", "L, LINE", "Dibuja líneas"),
    ("PLINEA", "PL, PLINE", "Polilínea"),
    ("CIRCULO", "C, CIRCLE", "Círculo por centro y radio"),
    ("ARCO", "A, ARC", "Arco por 3 puntos"),
    ("PUNTO", "PO, POINT", "Punto CAD"),
    ("TEXTO", "T, TEXT", "Texto: TEXTO <altura> <contenido>"),
    ("COTA", "DIM", "Cota alineada"),
    ("MOVER", "M, MOVE", "Desplazar la selección"),
    ("COPIAR", "CO, COPY", "Copiar la selección"),
    ("ROTAR", "RO, ROTATE", "Girar la selección"),
    ("ESCALA", "SC, SCALE", "Escalar la selección"),
    ("SIMETRIA", "MI, MIRROR", "Simetría de la selección"),
    ("RECTANGULO", "REC, RECTANG", "Rectángulo por dos esquinas"),
    ("POLIGONO", "POL, POLYGON", "Polígono regular: POLIGONO <lados> [I|C]"),
    ("DESFASE", "O, OFFSET, EQUIDISTANCIA", "Copia paralela: DESFASE <distancia>"),
    ("RECORTAR", "TR, TRIM", "Recortar contra lo que cruza"),
    ("ALARGAR", "EX, EXTEND", "Alargar hasta el contorno más próximo"),
    ("EMPALME", "F, FILLET", "Empalme de dos líneas: EMPALME <radio>"),
    ("PARTIR", "BR, BREAK", "Partir un objeto en un punto"),
    ("UNIR", "J, JOIN", "Unir líneas/polilíneas seleccionadas"),
    ("DESCOMPONER", "X, EXPLODE", "Descomponer polilíneas seleccionadas"),
    ("MATRIZ", "AR, ARRAYRECT", "Matriz rectangular: MATRIZ <filas> <columnas> <dx> <dy>"),
    ("MATRIZPOLAR", "ARRAYPOLAR", "Matriz polar: MATRIZPOLAR <n> [ángulo]"),
    ("LISTAR", "LI, LIST", "Propiedades de la selección"),
    ("ID", "IDPUNTO", "Coordenadas de un punto"),
    ("ENCUADRE", "P, PAN", "Encuadre (desplazar la vista)"),
    ("REGEN", "RE, REGENERAR", "Regenerar la vista"),
    ("PURGAR", "PU, PURGE", "Eliminar capas vacías"),
    ("GOTAAGUA", "WATERDROP", "Trayectoria del agua sobre la superficie"),
    ("POLIGONAL", "TRAVERSE", "Editor de poligonales con ajuste de Bowditch"),
    ("FIGURAS", "FIGURES", "Líneas por código de descripción: FIGURAS [códigos]"),
    ("PERALTEFERRO", "CANT", "Peralte ferroviario: PERALTEFERRO <km/h> [trocha mm]"),
    ("RIELES", "RAILLINES", "Líneas de riel del alineamiento: RIELES [trocha mm]"),
    ("SOMBREADO", "H, HATCH", "Sombreado: SOMBREADO [SOLIDO|ANSI31|ANSI37|RED] [separación] [ángulo]"),
    ("ELIPSE", "EL, ELLIPSE", "Elipse por centro y semiejes"),
    ("SPLINE", "SPL", "Curva suave por puntos"),
    ("NUBE", "REVCLOUD", "Nube de revisión"),
    ("DIRECTRIZ", "LE, LEADER", "Flecha con texto: DIRECTRIZ <texto>"),
    ("CHAFLAN", "CHA, CHAMFER", "Chaflán de dos líneas: CHAFLAN <d1> [d2]"),
    ("ESTIRAR", "S, STRETCH", "Mover los vértices que encierra una ventana"),
    ("EXPLANACION", "GRADING", "Plataforma con taludes, volúmenes y cota que compensa"),
    ("MAPA", "GEOMAP, SATELITE", "Foto satelital de fondo: SATELITE, HIBRIDO, CALLES, UBICAR, FIJAR o NO"),
    ("INTERSECCION", "INTERSECTION", "Intersección de dos ejes con radios y superficie"),
    ("GLORIETA", "ROUNDABOUT", "Glorieta con entradas, salidas e isletas"),
    ("BLOQUE", "BLOCK", "Convierte lo designado en un bloque"),
    ("INSERTAR", "I, INSERT", "Inserta un bloque"),
    ("BLOQUES", "BLOCKPALETTE", "Lista de bloques, atributos y limpieza"),
    ("EDITARBLOQUE", "BE, BEDIT, REFEDIT", "Edita un bloque en su sitio"),
    ("GUARDARBLOQUE", "BCLOSE, REFCLOSE", "Termina la edición y guarda el bloque"),
    ("CANCELARBLOQUE", "", "Termina la edición sin guardar"),
    ("REFX", "XR, XREF", "Administrador de referencias externas"),
    ("ENLAZARX", "XA, XATTACH", "Enlaza un DWG, DXF o .cota como referencia"),
    ("ENLAZARIMG", "IMAGEATTACH, ORTOFOTO", "Pone una imagen u ortofoto"),
    ("NUBEPUNTOS", "POINTCLOUDATTACH", "Carga una nube LAS, LAZ o XYZ"),
    ("NUBES", "POINTCLOUDMANAGER", "Administrador de nubes de puntos"),
    ("NUBETERRENO", "SURFACEFROMPOINTCLOUD", "Superficie del terreno de una nube: separación pendiente ancho"),
    ("TERRENOPLANO", "", "Superficie con las curvas de nivel del plano"),
    ("ALTURAOBJETO", "THICKNESS", "Altura de los objetos designados (paredes en 3D)"),
    ("ELEVAR", "ELEV", "Pone los objetos designados en una cota"),
    ("ETIQUETA", "LABEL, ADDLABELS", "Etiqueta de COTA, ABSCISA, LINDERO o AREA"),
    ("ESTILOETIQUETA", "LABELSTYLE", "Cambia el texto de las etiquetas"),
    ("CUENCA", "CATCHMENT", "Área que drena a un punto, recorrido y Tc"),
    ("LOTE", "PARCEL", "Rotular lotes y cuadro de linderos: LOTE [nombre]"),
    ("DIVIDIRLOTE", "SPLITPARCEL", "Partir un lote por área: DIVIDIRLOTE <m²>"),
    ("INSERTARTABLA", "TB, TABLE", "Tabla en el dibujo: CURVAS | PUNTOS | TUBOS | POZOS | LINDEROS"),
    ("PERALTE", "SUPERELEVATION", "Peralte de carriles en el corredor"),
    ("PLANTAPERFIL", "HOJAS, CREATESHEETS", "Hojas planta-perfil a lo largo de un eje"),
    ("REFENT", "OS, OSNAP", "Elegir las referencias a objetos"),
    ("RECUPERAR", "RECOVER", "Copias de una sesión que se cerró sin guardar"),
    ("INICIO", "START", "Pantalla de inicio con los archivos recientes"),
    ("COBERTURA", "", "Qué herramientas de Civil 3D tiene Cota 3D"),
    ("CARGARCIVIL", "", "Aplicar los objetos de Civil 3D de un DWG que terminó de convertirse"),
    ("BORRAR", "B, E, ERASE", "Borrar la selección"),
    ("DIST", "DI", "Medir distancia"),
    ("AREA", "AA", "Medir área"),
    ("CAPA", "LA, LAYER", "Administrador de capas"),
    ("ZOOM", "Z", "ZOOM E / ZOOM V"),
    ("ZE", "", "Zoom extensión"),
    ("ZW", "ZV", "Zoom ventana"),
    ("DESHACER", "U, UNDO", "Deshacer"),
    ("REHACER", "REDO", "Rehacer"),
    ("IMPORTARPUNTOS", "IP, IMPORTPOINTS", "Importar puntos CSV/TXT"),
    ("PUNTOCOGO", "COGO", "Crear puntos COGO"),
    ("EDITORPUNTOS", "POINTEDITOR", "Tabla de puntos"),
    ("GRUPOS", "POINTGROUPS", "Grupos de puntos"),
    ("SUPERFICIE", "SUP, SURFACE", "Crear superficie TIN"),
    ("PROPSUP", "SURFACEPROPERTIES", "Propiedades, análisis y volúmenes de superficie"),
    ("QUIEBRE", "BREAKLINE", "Línea de quiebre"),
    ("CONTORNO", "BOUNDARY", "Contorno de superficie"),
    ("COTAPUNTO", "ID, SPOT", "Cota y pendiente en un punto"),
    ("ALINEAMIENTO", "AL, ALIGNMENT", "Alineamiento por PI"),
    ("ALINEAR", "ALIGN", "Mover y girar la selección con dos pares de puntos"),
    ("ALINPOL", "", "Alineamiento desde polilínea"),
    ("EDITARALIN", "EDITALIGNMENT", "Editar alineamiento"),
    ("PERFIL", "PROFILE", "Perfiles y vista de perfil"),
    ("ENSAMBLAJE", "ASSEMBLY", "Sección típica"),
    ("CORREDOR", "CORRIDOR", "Obra lineal"),
    ("SECCIONES", "SECTIONS", "Secciones y volúmenes"),
    ("ABSDESP", "STATIONOFFSET", "Abscisa y desplazamiento"),
    ("RED", "PIPENETWORK", "Red de tuberías por gravedad"),
    ("PRESION", "PRESSURENETWORK", "Red a presión"),
    ("INTERFERENCIAS", "INTERFERENCE", "Cruces entre redes"),
    ("HIDROLOGIA", "HYDROLOGY", "Método racional"),
    ("CANTIDADES", "QUANTITIES", "Informe de cantidades"),
    ("PLANO", "LAYOUT, PDF", "Presentaciones y PDF"),
    ("ABRIRDWG", "", "Abrir un dibujo DWG"),
    ("INSERTARDWG", "IMPORTARDWG, DWGIN", "Agregar un DWG al dibujo actual"),
    ("GUARDARDWG", "EXPORTARDWG, DWGOUT", "Guardar como DWG: GUARDARDWG [2018|2013|2010|2007|2004|2000]"),
    ("CONVERTIDORDWG", "DWGCONVERTER", "Ver el convertidor DWG en uso"),
    ("EXPORTARDXF", "DXFOUT", "Exportar DXF"),
    ("EXPORTARLANDXML", "LANDXMLOUT", "Exportar LandXML"),
    ("EXPORTARPUNTOS", "EXPORTPOINTS", "Exportar puntos CSV"),
    ("IMPORTARDXF", "DXFIN", "Agregar un DXF al dibujo actual"),
    ("IMPORTARLANDXML", "LANDXMLIN", "Importar LandXML"),
    ("GUARDAR", "SAVE", "Guardar"),
    ("ABRIR", "OPEN", "Abrir"),
    ("NUEVO", "NEW", "Nuevo proyecto"),
    ("VISOR3D", "3D, ORBIT", "Visor 3D"),
    ("RECALCULAR", "REGEN, REBUILD", "Recalcular el modelo"),
    ("CONFIG", "OPCIONES", "Configuración del dibujo"),
    ("REJILLA", "GRID", "Rejilla"),
    ("PROPIEDADES", "PR, PROPS", "Paleta de propiedades"),
    ("TOOLSPACE", "", "Toolspace"),
    ("TABLACURVAS", "", "Tabla de curvas"),
    ("TABLAPVI", "", "Tabla de PVI"),
    ("EJEMPLO", "SAMPLE", "Proyecto de ejemplo"),
    ("AYUDA", "HELP, ?", "Lista de comandos"),
];

/// Comandos que reciben argumentos en la misma línea: en ellos el espacio no ejecuta.
pub fn takes_args(word: &str) -> bool {
    matches!(word.to_uppercase().as_str(), "TEXTO" | "TEXT" | "T" | "DTEXT" | "ALINEAMIENTO" | "ALIGNMENT" | "AL" | "ZOOM" | "Z" | "GUARDARDWG" | "EXPORTARDWG" | "DWGOUT" | "POLIGONO" | "POL" | "POLYGON" | "DESFASE" | "O" | "OFFSET" | "EMPALME" | "F" | "FILLET" | "MATRIZ" | "AR" | "ARRAYRECT" | "MATRIZPOLAR" | "ARRAYPOLAR" | "FIGURAS" | "FIGURES" | "PERALTEFERRO" | "CANT" | "RIELES" | "RAILLINES" | "SOMBREADO" | "H" | "HATCH" | "DIRECTRIZ" | "LE" | "LEADER" | "CHAFLAN" | "CHA" | "CHAMFER" | "LOTE" | "PARCEL" | "DIVIDIRLOTE" | "INSERTARTABLA" | "TB" | "TABLA" | "TABLE")
}

/// Sugerencias para lo escrito (por nombre o alias).
pub fn suggestions(typed: &str) -> Vec<(&'static str, &'static str)> {
    let t = typed.trim().to_uppercase();
    if t.is_empty() || t.contains(' ') || t.contains(',') || t.starts_with('@') || t.chars().next().map(|c| c.is_ascii_digit() || c == '-').unwrap_or(false) {
        return vec![];
    }
    let mut v: Vec<(usize, usize, &'static str, &'static str)> = Vec::new();
    for (idx, (name, alias, desc)) in COMMAND_LIST.iter().enumerate() {
        let alias_hit = alias.split(',').map(str::trim).any(|a| !a.is_empty() && a.starts_with(&t));
        let exact_alias = alias.split(',').map(str::trim).any(|a| a == t);
        if *name == t || exact_alias {
            v.push((0, idx, name, desc));
        } else if name.starts_with(&t) {
            v.push((1, idx, name, desc));
        } else if alias_hit {
            v.push((2, idx, name, desc));
        } else if name.contains(&t) {
            v.push((3, idx, name, desc));
        }
    }
    v.sort_by_key(|x| (x.0, x.1));
    v.into_iter().take(8).map(|x| (x.2, x.3)).collect()
}

fn parse_coord(s: &str, last: Option<P2>) -> Option<P2> {
    let s = s.trim();
    let (rel, body) = if let Some(b) = s.strip_prefix('@') { (true, b) } else { (false, s) };
    let base = if rel { last.unwrap_or_default() } else { P2::new(0.0, 0.0) };
    if let Some((d, a)) = body.split_once('<') {
        let d: f64 = d.trim().replace(',', ".").parse().ok()?;
        let a: f64 = a.trim().replace(',', ".").parse().ok()?;
        let r = a.to_radians();
        return Some(base.add(P2::new(d * r.cos(), d * r.sin())));
    }
    let parts: Vec<&str> = body.split(|c| c == ',' || c == ';' || c == ' ').filter(|x| !x.is_empty()).collect();
    if parts.len() >= 2 {
        let x: f64 = parts[0].parse().ok()?;
        let y: f64 = parts[1].parse().ok()?;
        return Some(base.add(P2::new(x, y)));
    }
    None
}

fn prev_tool_point(t: &Tool) -> Option<P2> {
    match t {
        Tool::Line(p) | Tool::Polyline(p) | Tool::Alignment(p) | Tool::Distance(p) | Tool::Area(p) => p.len().checked_sub(2).map(|i| p[i]),
        Tool::Breakline { pts, .. } | Tool::Boundary { pts, .. } => pts.len().checked_sub(2).map(|i| pts[i]),
        _ => None,
    }
}

fn last_tool_point(t: &Tool) -> Option<P2> {
    match t {
        Tool::Line(p) | Tool::Polyline(p) | Tool::Alignment(p) | Tool::Distance(p) | Tool::Area(p) | Tool::Dim(p) | Tool::Circle(p) | Tool::Arc(p) => p.last().copied(),
        Tool::Breakline { pts, .. } | Tool::Boundary { pts, .. } => pts.last().copied(),
        Tool::Move { base } | Tool::Copy { base } | Tool::Rotate { base } | Tool::Scale { base } => *base,
        Tool::Mirror(p) | Tool::Ellipse(p) | Tool::Spline(p) | Tool::Leader(p) | Tool::Stretch(p) | Tool::AlignObjs(p) | Tool::Cloud(p) => p.last().copied(),
        Tool::Rect(p) => p.last().copied(),
        Tool::Polygon { center, .. } => *center,
        Tool::Pan(a) => *a,
        _ => None,
    }
}

pub fn run(app: &mut App, input: &str) {
    let raw = input.trim();
    if raw.is_empty() {
        return;
    }
    // entrada durante una herramienta
    if app.tool != Tool::Select {
        let up = raw.to_uppercase();
        if up == "C" {
            if let Tool::Polyline(pts) = &app.tool {
                if pts.len() >= 3 {
                    let pts = pts.clone();
                    app.checkpoint();
                    app.doc.add_entity(Geometry::Polyline { pts, closed: true, elevation: 0.0 });
                    app.changed();
                    app.tool = Tool::Select;
                    app.info("Polilínea cerrada");
                    return;
                }
            }
            if let Tool::Line(pts) = &app.tool {
                if pts.len() >= 3 {
                    let (a, b) = (pts[pts.len() - 1], pts[0]);
                    app.checkpoint();
                    app.doc.add_entity(Geometry::Line { a: a.with_z(0.0), b: b.with_z(0.0) });
                    app.changed();
                    app.tool = Tool::Select;
                    return;
                }
            }
        }
        let num = raw.replace(',', ".").parse::<f64>().ok();
        match (&app.tool, num) {
            (Tool::Circle(p), Some(r)) if p.len() == 1 => {
                let c = p[0];
                app.checkpoint();
                app.doc.add_entity(Geometry::Circle { c, r });
                app.changed();
                app.tool = Tool::Select;
                return;
            }
            (Tool::Scale { base: Some(b) }, Some(f)) => {
                let b = *b;
                app.scale_selection(b, f);
                app.tool = Tool::Select;
                return;
            }
            (Tool::Offset { src: None, .. }, Some(d)) if d > 0.0 => {
                app.tool = Tool::Offset { dist: d, src: None };
                app.info(format!("Distancia de desfase {:.3} m", d));
                return;
            }
            (Tool::Fillet { first: None, .. }, Some(r)) if r >= 0.0 => {
                app.tool = Tool::Fillet { r, first: None };
                app.info(format!("Radio de empalme {:.3} m", r));
                return;
            }
            (Tool::Polygon { center: None, inscribed, .. }, Some(n)) if n >= 3.0 => {
                let ins = *inscribed;
                app.tool = Tool::Polygon { n: n as usize, inscribed: ins, center: None };
                return;
            }
            (Tool::Rotate { base: Some(b) }, Some(a)) => {
                let b = *b;
                app.rotate_selection(b, a.to_radians());
                app.tool = Tool::Select;
                return;
            }
            _ => {}
        }
        // comandos transparentes ('NE, 'BD, 'ZD, 'AD, 'PD, 'SO, 'PN)
        let bare = raw.trim_start_matches('\'').to_uppercase();
        if ["NE", "BD", "ZD", "AD", "PD", "SO", "PN", "@", "@<"].contains(&bare.as_str()) {
            let hint = match bare.as_str() {
                "NE" => "'NE norte este",
                "BD" => "'BD rumbo distancia   (ej. 'BD N45-30-00E 25.4)",
                "ZD" => "'ZD azimut distancia   (ej. 'ZD 123-27-30 18.2)",
                "AD" => "'AD ángulo distancia (ángulo desde el tramo anterior, horario +)",
                "PD" => "'PD distancia (sigue la dirección del tramo anterior)",
                "SO" => "'SO abscisa desplazamiento   (ej. 'SO 0+120 -3.5; derecha +)",
                "PN" => "'PN número de punto",
                "@" => "@dx,dy  (coordenadas relativas al último punto)",
                _ => "@distancia<ángulo  (polar relativa, ángulo antihorario desde el este)",
            };
            app.info(hint);
            app.cmd = if bare.starts_with('@') { "@".into() } else { format!("'{} ", bare) };
            return;
        }
        if raw.starts_with('\'') || ["NE ", "BD ", "ZD ", "AD ", "PD ", "SO ", "PN "].iter().any(|k| raw.to_uppercase().starts_with(k)) {
            if let Some(r) = crate::edit_tools::transparent_point(app, raw, last_tool_point(&app.tool), prev_tool_point(&app.tool)) {
                match r {
                    Ok(p) => {
                        app.log.push((crate::theme::MUTED, format!("> {}  →  E {:.3}  N {:.3}", raw, p.x, p.y)));
                        app.tool_point(p);
                    }
                    Err(e) => app.warn(e),
                }
                return;
            }
        }
        if let Some(p) = parse_coord(raw, last_tool_point(&app.tool)) {
            app.log.push((crate::theme::MUTED, format!("> {}", raw)));
            app.tool_point(p);
            return;
        }
        // si no es coordenada, cancela la herramienta y ejecuta como comando
        app.finish_tool(false);
    }
    if raw.starts_with('\'') {
        app.warn("Los comandos transparentes se usan mientras un comando pide un punto (p. ej. LINEA y luego 'BD N45E 20)");
        return;
    }
    app.log.push((crate::theme::MUTED, format!("Comando: {}", raw)));
    if app.cmd_history.last().map(|l| l != raw).unwrap_or(true) {
        app.cmd_history.push(raw.to_string());
    }
    app.hist_idx = None;
    let mut it = raw.split_whitespace();
    let cmd = it.next().unwrap_or("").to_uppercase();
    let args: Vec<String> = it.map(|s| s.to_string()).collect();
    if dispatch(app, &cmd, &args) {
        app.last_command = cmd;
        return;
    }
    // autocompletar: lo escrito a medias ejecuta la primera sugerencia, como en AutoCAD
    if let Some((name, _)) = suggestions(&cmd).first() {
        app.log.push((crate::theme::MUTED, format!("→ {}", name)));
        if dispatch(app, name, &args) {
            app.last_command = name.to_string();
            return;
        }
    }
    app.error(format!("Comando desconocido: {}. Escriba AYUDA.", cmd));
}

/// Ejecuta un comando conocido; devuelve false si el nombre no existe.
fn dispatch(app: &mut App, cmd: &str, args: &[String]) -> bool {
    if app.refs_command(cmd, args) || app.label_command(cmd, args) {
        return true;
    }
    let arg_f = |i: usize| args.get(i).and_then(|s| s.replace(',', ".").parse::<f64>().ok());
    match cmd {
        "LINEA" | "LINE" | "L" => app.set_tool(Tool::Line(vec![])),
        "PLINEA" | "PLINE" | "PL" => app.set_tool(Tool::Polyline(vec![])),
        "CIRCULO" | "CIRCLE" | "C" => app.set_tool(Tool::Circle(vec![])),
        "ARCO" | "ARC" | "A" => app.set_tool(Tool::Arc(vec![])),
        "PUNTO" | "POINT" | "PO" => app.set_tool(Tool::CadPoint),
        "TEXTO" | "TEXT" | "T" | "DTEXT" => {
            if let Some(h) = arg_f(0) {
                app.text_height = h;
                if args.len() > 1 {
                    app.text_value = args[1..].join(" ");
                }
            }
            app.info(format!("Texto «{}», altura {:.2} m (cambie con TEXTO <altura> <contenido>)", app.text_value, app.text_height));
            app.set_tool(Tool::Text);
        }
        "COTA" | "DIM" | "DIMALIGNED" => app.set_tool(Tool::Dim(vec![])),
        "MOVER" | "MOVE" | "M" => sel_tool(app, Tool::Move { base: None }),
        "COPIAR" | "COPY" | "CO" | "CP" => sel_tool(app, Tool::Copy { base: None }),
        "ROTAR" | "ROTATE" | "RO" => sel_tool(app, Tool::Rotate { base: None }),
        "ESCALA" | "SCALE" | "SC" => sel_tool(app, Tool::Scale { base: None }),
        "SIMETRIA" | "MIRROR" | "MI" => sel_tool(app, Tool::Mirror(vec![])),
        "BORRAR" | "ERASE" | "B" | "E" | "DEL" => app.delete_selection(),
        "DIST" | "DI" | "DISTANCIA" => app.set_tool(Tool::Distance(vec![])),
        "AREA" | "AA" => app.set_tool(Tool::Area(vec![])),
        "CAPA" | "LAYER" | "LA" | "CAPAS" => app.dialogs.layers = true,
        "DESHACER" | "U" | "UNDO" => app.do_undo(),
        "REHACER" | "REDO" => app.do_redo(),
        "ZOOM" | "Z" => match args.first().map(|s| s.to_uppercase()).as_deref() {
            Some("E") | Some("EXTENSION") | Some("EXTENTS") => app.zoom_extents(),
            Some("V") | Some("W") => app.set_tool(Tool::ZoomWindow(None)),
            Some("T") | Some("TODO") | Some("A") | Some("ALL") => app.zoom_all(),
            _ => app.info("ZOOM E = extensión, ZOOM V = ventana, ZOOM T = todo (incluye objetos lejanos)"),
        },
        "ZE" => app.zoom_extents(),
        "ZW" | "ZV" => app.set_tool(Tool::ZoomWindow(None)),
        "IMPORTARPUNTOS" | "IMPORTPOINTS" | "IP" => app.dialogs.import_points.pick(),
        "PUNTOCOGO" | "COGO" | "CREATEPOINTS" => app.set_tool(Tool::CogoPoint),
        "EDITORPUNTOS" | "POINTEDITOR" => app.dialogs.points_table = true,
        "GRUPOS" | "POINTGROUPS" => app.dialogs.point_groups = true,
        "SUPERFICIE" | "SURFACE" | "SUP" => app.dialogs.create_surface.open = true,
        "PROPSUP" | "SURFACEPROPERTIES" => app.dialogs.surface_props.open = true,
        "QUIEBRE" | "BREAKLINE" => match app.doc.surfaces.first().map(|s| s.id) {
            Some(s) => app.set_tool(Tool::Breakline { surface: app.dialogs.surface_props.surface.unwrap_or(s), pts: vec![] }),
            None => app.warn("Primero cree una superficie"),
        },
        "CONTORNO" | "BOUNDARY" => match app.doc.surfaces.first().map(|s| s.id) {
            Some(s) => app.set_tool(Tool::Boundary { surface: app.dialogs.surface_props.surface.unwrap_or(s), pts: vec![] }),
            None => app.warn("Primero cree una superficie"),
        },
        "COTAPUNTO" | "SPOT" => app.set_tool(Tool::SpotElevation),
        "ALINEAMIENTO" | "ALIGNMENT" | "AL" => {
            if let Some(r) = arg_f(0) {
                app.alignment_radius = r;
            }
            app.info(format!("Radio por defecto de las curvas: {:.1} m", app.alignment_radius));
            app.set_tool(Tool::Alignment(vec![]));
        }
        "ALINPOL" | "ALIGNMENTFROMPOLYLINE" => {
            let pl = app.selection.iter().find_map(|o| match o {
                ObjRef::Entity(id) => app.doc.entities.iter().find(|e| e.id == *id).and_then(|e| match &e.geom {
                    Geometry::Polyline { pts, .. } => Some(pts.clone()),
                    Geometry::Polyline3d { pts, .. } => Some(pts.iter().map(|p| p.xy()).collect()),
                    Geometry::Line { a, b } => Some(vec![a.xy(), b.xy()]),
                    _ => None,
                }),
                _ => None,
            });
            match pl {
                Some(pts) if pts.len() >= 2 => {
                    app.checkpoint();
                    let n = app.doc.alignments.len() + 1;
                    let r = app.alignment_radius;
                    let id = app.doc.create_alignment(&format!("Eje {}", n), &pts, r);
                    app.dialogs.alignment.alignment = Some(id);
                    app.changed();
                    app.info(format!("Alineamiento creado desde la polilínea ({} PI, R = {:.0} m)", pts.len(), r));
                }
                _ => app.warn("Seleccione primero una polilínea o línea"),
            }
        }
        "EDITARALIN" | "EDITALIGNMENT" => app.dialogs.alignment.open = true,
        "PERFIL" | "PROFILE" => app.dialogs.profile.open = true,
        "ENSAMBLAJE" | "ASSEMBLY" => app.dialogs.assembly.open = true,
        "CORREDOR" | "CORRIDOR" => app.dialogs.corridor.open = true,
        "SECCIONES" | "SECTIONS" | "SAMPLELINES" => app.dialogs.sections.open = true,
        "ABSDESP" | "STATIONOFFSET" => match app.doc.alignments.first().map(|a| a.id) {
            Some(a) => app.set_tool(Tool::StationOffset(app.dialogs.alignment.alignment.unwrap_or(a))),
            None => app.warn("No hay alineamientos"),
        },
        "RED" | "PIPENETWORK" => app.dialogs.network.open = true,
        "PRESION" | "PRESSURENETWORK" => app.dialogs.pressure.open = true,
        "INTERFERENCIAS" | "INTERFERENCE" => {
            let mut out = vec![];
            for g in &app.doc.pipe_networks {
                for p in &app.doc.pressure_networks {
                    out.extend(cota_core::pipes::interferences(g, p, 0.3));
                }
            }
            if out.is_empty() {
                app.info("Sin interferencias (distancia libre ≥ 0.30 m)");
            } else {
                for o in out {
                    app.warn(o);
                }
            }
        }
        "HIDROLOGIA" | "HYDROLOGY" => app.dialogs.hydrology = true,
        "PLANO" | "LAYOUT" | "PDF" | "EXPORTARPDF" => app.dialogs.layout.open = true,
        "EXPORTARDXF" | "DXFOUT" => {
            let b = app.doc.export_dxf(true);
            let n = format!("{}.dxf", app.doc.name);
            app.save_bytes(&n, ("DXF", "dxf"), &b);
        }
        "EXPORTARLANDXML" | "LANDXMLOUT" | "LANDXML" => {
            let x = app.doc.export_landxml();
            let n = format!("{}.xml", app.doc.name);
            app.save_bytes(&n, ("LandXML", "xml"), x.as_bytes());
        }
        "GUARDAR" | "SAVE" | "QSAVE" => {
            app.save(false);
        }
        "GUARDARCOMO" | "SAVEAS" => {
            app.save(true);
        }
        "ABRIR" | "OPEN" => app.request(crate::files::Pending::OpenDialog),
        "NUEVO" | "NEW" => app.request(crate::files::Pending::New),
        "CANTIDADES" | "QUANTITIES" => {
            let r = app.doc.quantities_report();
            app.dialogs.report = Some(("Informe de cantidades".into(), r));
        }
        "VISOR3D" | "3D" | "ORBIT" => app.show_3d(),
        "EJEMPLO" | "SAMPLE" => app.request(crate::files::Pending::Sample),
        "RECALCULAR" | "REBUILD" | "REGEN" => {
            app.checkpoint();
            for m in app.doc.rebuild_all() {
                app.warn(m);
            }
            app.changed();
            app.info("Modelo recalculado");
        }
        "TOOLSPACE" => app.show_prospector = !app.show_prospector,
        "PROPIEDADES" | "PROPERTIES" | "PROPS" | "PR" => app.show_props = !app.show_props,
        "LINEACOMANDOS" | "COMMANDLINE" => app.show_cmdline = !app.show_cmdline,
        "REJILLA" | "GRID" => app.grid = !app.grid,
        "CONFIG" | "OPCIONES" | "SETTINGS" => app.dialogs.settings = true,
        "DESDEDXF" => app.dialogs.dxf_to_surface = true,
        "ABRIRDWG" => {
            if let Some(p) = rfd::FileDialog::new().add_filter("Dibujo DWG", &["dwg"]).pick_file() {
                app.open_path(p);
            }
        }
        "INSERTARDWG" | "IMPORTARDWG" | "DWGIN" => {
            if let Some(p) = rfd::FileDialog::new().add_filter("Dibujo DWG", &["dwg"]).pick_file() {
                app.insert_path(p);
            }
        }
        "GUARDARDWG" | "EXPORTARDWG" | "DWGOUT" => {
            app.start_save_dwg(args.first().cloned());
        }
        "CONVERTIDORDWG" | "DWGCONVERTER" => {
            let found = crate::dwg::detect();
            let mut t = String::new();
            if found.is_empty() {
                t += crate::dwg::HOW_TO;
            } else {
                t += &format!("Convertidor en uso: {}\n{}\n\nOtros encontrados:\n", found[0].label(), found[0].path().display());
                for c in found.iter().skip(1) {
                    t += &format!("  {}  ({})\n", c.label(), c.path().display());
                }
                t += &format!("\nVersión de DWG al guardar: {} (cámbiela con GUARDARDWG <versión>: {})", app.dwg_version, crate::dwg::VERSIONS.join(", "));
            }
            app.dialogs.report = Some(("Compatibilidad con DWG".into(), t));
        }
        "IMPORTARDXF" | "DXFIN" => {
            if let Some(p) = rfd::FileDialog::new().add_filter("DXF", &["dxf"]).pick_file() {
                app.insert_path(p);
            }
        }
        "IMPORTARLANDXML" | "LANDXMLIN" => {
            if let Some(p) = rfd::FileDialog::new().add_filter("LandXML", &["xml"]).pick_file() {
                app.open_path(p);
            }
        }
        "EXPORTARPUNTOS" | "EXPORTPOINTS" => {
            let s = cota_core::points::export_points(&app.doc.points, cota_core::points::PointFormat::PNEZD);
            app.save_bytes("puntos.csv", ("CSV", "csv"), s.as_bytes());
        }
        "TABLACURVAS" | "TABLAABSCISAS" | "TABLAPVI" => {
            let aid = app.dialogs.alignment.alignment.or(app.doc.alignments.first().map(|a| a.id));
            match aid.and_then(|a| app.doc.alignment(a)).cloned() {
                Some(a) => {
                    let r = match cmd {
                        "TABLACURVAS" => (format!("Curvas — {}", a.name), a.curve_report()),
                        "TABLAABSCISAS" => (format!("Abscisas — {}", a.name), a.station_report(10.0)),
                        _ => match app.doc.profiles.iter().find(|p| p.alignment_id == a.id && matches!(p.kind, cota_core::profile::ProfileKind::Layout { .. })) {
                            Some(p) => (format!("PVI — {}", p.name), p.pvi_report()),
                            None => ("PVI".into(), "El alineamiento no tiene rasante".into()),
                        },
                    };
                    app.dialogs.report = Some(r);
                }
                None => app.warn("No hay alineamientos"),
            }
        }
        "TABLAVOLUMENES" => match app.doc.sample_groups.first() {
            Some(g) => app.dialogs.report = Some((format!("Volúmenes — {}", g.name), g.volume_report())),
            None => app.warn("No hay grupos de secciones"),
        },
        "INFORMERED" => match app.doc.pipe_networks.first() {
            Some(n) => app.dialogs.report = Some((format!("Red {}", n.name), n.report())),
            None => app.warn("No hay redes por gravedad"),
        },
        "INFORMEPRESION" => match app.doc.pressure_networks.first() {
            Some(n) => app.dialogs.report = Some((format!("Red a presión {}", n.name), n.report())),
            None => app.warn("No hay redes a presión"),
        },
        "AYUDA" | "HELP" | "?" => app.dialogs.report = Some(("Comandos de Cota 3D".into(), HELP.into())),
        "CARGARCIVIL" => app.apply_pending_dwg(),
        "COBERTURA" => app.dialogs.report = Some(("Cobertura frente a Civil 3D 2026".into(), COVERAGE.into())),
        "RECTANGULO" | "REC" | "RECTANG" | "RECTANGLE" => app.set_tool(Tool::Rect(vec![])),
        "POLIGONO" | "POL" | "POLYGON" => {
            let n = arg_f(0).map(|v| v as usize).unwrap_or(6).max(3);
            let ins = !args.get(1).map(|s| s.to_uppercase().starts_with('C')).unwrap_or(false);
            app.set_tool(Tool::Polygon { n, inscribed: ins, center: None });
        }
        "DESFASE" | "O" | "OFFSET" | "EQUIDISTANCIA" => {
            let d = arg_f(0).unwrap_or(1.0);
            app.info(format!("Desfase {:.3} m (escriba otra distancia para cambiarla)", d));
            app.set_tool(Tool::Offset { dist: d, src: None });
        }
        "RECORTAR" | "TR" | "TRIM" => app.set_tool(Tool::Trim),
        "ALARGAR" | "EX" | "EXTEND" => app.set_tool(Tool::Extend),
        "EMPALME" | "F" | "FILLET" => {
            let r = arg_f(0).unwrap_or(0.0);
            app.info(format!("Empalme con radio {:.3} m (escriba otro radio para cambiarlo)", r));
            app.set_tool(Tool::Fillet { r, first: None });
        }
        "PARTIR" | "BR" | "BREAK" => app.set_tool(Tool::Break),
        "UNIR" | "J" | "JOIN" => app.join_selection(),
        "DESCOMPONER" | "X" | "EXPLODE" => app.explode_selection(),
        "MATRIZ" | "AR" | "ARRAYRECT" | "ARRAY" => {
            let (r, c) = (arg_f(0).unwrap_or(2.0) as usize, arg_f(1).unwrap_or(3.0) as usize);
            let (dx, dy) = (arg_f(2).unwrap_or(10.0), arg_f(3).unwrap_or(10.0));
            app.array_rect_selection(r, c, dx, dy);
        }
        "MATRIZPOLAR" | "ARRAYPOLAR" => {
            if app.selection.is_empty() {
                app.warn("Seleccione primero los objetos");
            } else {
                let n = arg_f(0).unwrap_or(6.0) as usize;
                app.set_tool(Tool::ArrayPolar { n: n.max(2), total: arg_f(1).unwrap_or(360.0) });
            }
        }
        "LISTAR" | "LI" | "LIST" => app.list_selection(),
        "ID" | "IDPUNTO" => app.set_tool(Tool::IdPoint),
        "ENCUADRE" | "P" | "PAN" => app.set_tool(Tool::Pan(None)),
        "RE" | "REGENERAR" | "REGENALL" => {
            app.changed();
            app.info("Regenerado");
        }
        "PURGAR" | "PU" | "PURGE" => app.purge_layers(),
        "GOTAAGUA" | "WATERDROP" => {
            if app.doc.surfaces.is_empty() {
                app.warn("No hay superficies");
            } else {
                app.set_tool(Tool::WaterDrop);
            }
        }
        "POLIGONAL" | "TRAVERSE" => app.dialogs.traverse.open = true,
        "FIGURAS" | "FIGURES" => app.make_figures(args),
        "PERALTEFERRO" | "CANT" => app.rail_cant(arg_f(0).unwrap_or(80.0), arg_f(1).unwrap_or(1435.0)),
        "SOMBREADO" | "H" | "HATCH" | "BHATCH" => app.cmd_hatch(args),
        "ELIPSE" | "EL" | "ELLIPSE" => app.set_tool(Tool::Ellipse(vec![])),
        "SPLINE" | "SPL" | "CURVA" => app.set_tool(Tool::Spline(vec![])),
        "NUBE" | "NUBEREV" | "REVCLOUD" => app.set_tool(Tool::Cloud(vec![])),
        "DIRECTRIZ" | "LE" | "LEADER" | "QLEADER" | "MLEADER" => {
            if !args.is_empty() {
                app.text_value = args.join(" ");
            }
            app.info(format!("Texto de la directriz: «{}» (cámbielo con DIRECTRIZ <texto>)", app.text_value));
            app.set_tool(Tool::Leader(vec![]));
        }
        "CHAFLAN" | "CHA" | "CHAMFER" => {
            let d1 = arg_f(0).filter(|d| d.is_finite() && *d >= 0.0).unwrap_or(1.0);
            let d2 = arg_f(1).filter(|d| d.is_finite() && *d >= 0.0).unwrap_or(d1);
            app.set_tool(Tool::Chamfer { d1, d2, first: None });
        }
        "ESTIRAR" | "S" | "STRETCH" => app.set_tool(Tool::Stretch(vec![])),
        "ALINEAR" | "ALIGN" => sel_tool(app, Tool::AlignObjs(vec![])),
        "EXPLANACION" | "GRADING" | "EXPLA" => app.dialogs.grading.open = true,
        "CUENCA" | "CATCHMENT" => {
            if app.doc.surfaces.is_empty() {
                app.warn("No hay superficies");
            } else {
                app.set_tool(Tool::Catchment);
            }
        }
        "LOTE" | "PARCELA" | "PARCEL" => app.cmd_parcel(&args.join(" ")),
        "DIVIDIRLOTE" | "SPLITPARCEL" => app.cmd_split_parcel(arg_f(0)),
        "INSERTARTABLA" | "TABLA" | "TABLE" | "TB" => app.cmd_table(args.first().map(|s| s.as_str()).unwrap_or("")),
        "TABLALINDEROS" => app.cmd_table("LINDEROS"),
        "PERALTE" | "SUPERELEVATION" => app.cmd_superelevation(),
        "PLANTAPERFIL" | "HOJAS" | "CREATESHEETS" => app.dialogs.sheets.open = true,
        "REFENT" | "OSNAP" | "OS" => app.dialogs.osnap = true,
        "RECUPERAR" | "RECOVER" => {
            app.orphans = app.autosave.as_ref().map(|a| a.orphans()).unwrap_or_default();
            if app.orphans.is_empty() {
                app.info("No hay copias de recuperación pendientes");
            }
        }
        "INICIO" | "START" => {
            app.show_start = true;
            if !app.is_blank() {
                app.info("La pantalla de inicio aparece con el dibujo vacío (NUEVO)");
            }
        }
        "RIELES" | "RAILLINES" => app.rail_lines(arg_f(0).unwrap_or(1435.0)),
        _ => return false,
    }
    true
}

fn sel_tool(app: &mut App, t: Tool) {
    if app.selection.is_empty() {
        app.warn("Seleccione primero los objetos (clic o ventana) y repita el comando");
    } else {
        app.set_tool(t);
    }
}

pub fn sample_project() -> Project {
    cota_core::sample::sample_project()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_builds_and_exports() {
        let p = sample_project();
        assert!(!p.surfaces[0].tin.is_empty());
        assert!(!p.corridors[0].sections.is_empty());
        assert!(p.pipe_networks[0].pipes.len() > 3);
        let pdf = p.export_pdf(&p.layouts.iter().map(|l| l.id).collect::<Vec<_>>());
        assert!(pdf.len() > 20_000);
        assert!(parse_coord("@10<90", Some(P2::new(1.0, 1.0))).unwrap().dist(P2::new(1.0, 11.0)) < 1e-9);
        assert_eq!(parse_coord("3,4", None), Some(P2::new(3.0, 4.0)));
    }
}


#[cfg(test)]
mod flow_tests {
    //! Flujos de usuario (F01–F05 del recon) ejecutados sobre la lógica de la app sin ventana.
    use super::run;
    use crate::app::{App, Tool};
    use cota_core::cad::{Geometry, ObjRef};
    use cota_core::geom::P2;

    #[test]
    fn f_cad_line_polyline_circle_undo_redo() {
        let mut a = App::new();
        run(&mut a, "LINEA");
        run(&mut a, "0,0");
        run(&mut a, "@10,0");
        run(&mut a, "@0,10");
        a.finish_tool(true);
        assert_eq!(a.doc.entities.len(), 2);
        run(&mut a, "PL");
        for c in ["0,0", "5,0", "5,5"] {
            run(&mut a, c);
        }
        run(&mut a, "C");
        assert!(matches!(a.doc.entities.last().unwrap().geom, Geometry::Polyline { closed: true, .. }));
        run(&mut a, "CIRCULO");
        run(&mut a, "20,20");
        run(&mut a, "3.5");
        assert!(matches!(a.doc.entities.last().unwrap().geom, Geometry::Circle { r, .. } if (r - 3.5).abs() < 1e-9));
        let n = a.doc.entities.len();
        a.do_undo();
        assert_eq!(a.doc.entities.len(), n - 1);
        a.do_redo();
        assert_eq!(a.doc.entities.len(), n);
        // mover y borrar
        let id = a.doc.entities[0].id;
        a.selection = vec![ObjRef::Entity(id)];
        run(&mut a, "MOVER");
        a.tool_point(P2::new(0.0, 0.0));
        a.tool_point(P2::new(100.0, 0.0));
        match &a.doc.entities[0].geom {
            Geometry::Line { a: p, .. } => assert!((p.x - 100.0).abs() < 1e-9),
            g => panic!("{:?}", g),
        }
        a.selection = vec![ObjRef::Entity(id)];
        run(&mut a, "BORRAR");
        assert_eq!(a.doc.entities.len(), n - 1);
    }

    #[test]
    fn f_edit_tools_and_transparent() {
        let mut a = App::new();
        a.view.scale = 10.0;
        // rectángulo y desfase hacia adentro
        run(&mut a, "REC");
        run(&mut a, "0,0");
        run(&mut a, "10,10");
        assert!(matches!(&a.doc.entities[0].geom, Geometry::Polyline { pts, closed: true, .. } if pts.len() == 4));
        run(&mut a, "DESFASE");
        run(&mut a, "1");
        a.tool_point(P2::new(10.0, 5.0));
        a.tool_point(P2::new(5.0, 5.0));
        a.finish_tool(false);
        assert_eq!(a.doc.entities.len(), 2);
        // línea con transparentes: 'NE, 'BD y 'PD
        run(&mut a, "LINEA");
        run(&mut a, "'NE 100 0");
        run(&mut a, "'BD N90E 20");
        run(&mut a, "'PD 5");
        a.finish_tool(true);
        let lines: Vec<_> = a.doc.entities.iter().filter_map(|e| if let Geometry::Line { a, b } = e.geom { Some((a, b)) } else { None }).collect();
        assert_eq!(lines.len(), 2);
        assert!((lines[0].0.y - 100.0).abs() < 1e-9 && (lines[0].1.x - 20.0).abs() < 1e-9, "{:?}", lines);
        assert!((lines[1].1.x - 25.0).abs() < 1e-9);
        // recortar la línea de 0 a 25 contra el rectángulo... (no cruza): crear un cruce
        let cut_id = a.doc.add_entity(Geometry::Line { a: P2::new(10.0, 90.0).with_z(0.0), b: P2::new(10.0, 110.0).with_z(0.0) });
        run(&mut a, "TR");
        a.tool_point(P2::new(4.0, 100.0));
        a.finish_tool(false);
        let starts: Vec<f64> = a.doc.entities.iter().filter(|e| e.id != cut_id).filter_map(|e| if let Geometry::Line { a, .. } = e.geom { Some(a.x) } else { None }).collect();
        assert!(starts.iter().any(|x| (x - 10.0).abs() < 1e-9), "{:?}", starts);
        // unir y descomponer
        let ids: Vec<u64> = a.doc.entities.iter().filter(|e| e.id != cut_id && matches!(e.geom, Geometry::Line { .. })).map(|e| e.id).collect();
        a.selection = ids.iter().map(|i| ObjRef::Entity(*i)).collect();
        run(&mut a, "UNIR");
        assert!(a.doc.entities.iter().any(|e| matches!(&e.geom, Geometry::Polyline { pts, closed: false, .. } if pts.len() == 3)));
        run(&mut a, "X");
        // empalme de dos líneas a 90°
        let l1 = a.doc.add_entity(Geometry::Line { a: P2::new(200.0, 0.0).with_z(0.0), b: P2::new(210.0, 0.0).with_z(0.0) });
        let _l2 = a.doc.add_entity(Geometry::Line { a: P2::new(212.0, 2.0).with_z(0.0), b: P2::new(212.0, 10.0).with_z(0.0) });
        run(&mut a, "EMPALME 2");
        a.tool_point(P2::new(205.0, 0.0));
        a.tool_point(P2::new(212.0, 6.0));
        assert!(a.doc.entities.iter().any(|e| matches!(e.geom, Geometry::Arc { r, .. } if (r - 2.0).abs() < 1e-9)));
        assert!(matches!(a.doc.entities.iter().find(|e| e.id == l1).unwrap().geom, Geometry::Line { b, .. } if (b.x - 210.0).abs() < 1e-9));
        assert_eq!(a.tool, Tool::Select);
        // transparentes sin comando activo avisan
        run(&mut a, "'BD");
        assert_eq!(a.tool, Tool::Select);
    }

    #[test]
    fn f_alignment_profile_corridor_from_commands() {
        let mut a = App::new();
        a.doc = cota_core::sample::sample_project();
        let n0 = a.doc.alignments.len();
        run(&mut a, "ALINEAMIENTO 50");
        let (e, n) = (4_880_000.0, 2_070_000.0);
        for (x, y) in [(30.0, 300.0), (150.0, 330.0), (300.0, 250.0)] {
            a.tool_point(P2::new(e + x, n + y));
        }
        a.finish_tool(true);
        assert_eq!(a.doc.alignments.len(), n0 + 1);
        let aid = a.doc.alignments.last().unwrap().id;
        assert!((a.doc.alignments.last().unwrap().pis[1].radius - 50.0).abs() < 1e-9);
        let sid = a.doc.surfaces[0].id;
        let g = a.doc.create_surface_profile(aid, sid).unwrap();
        let l = a.doc.auto_layout_profile(aid, g, 60.0, 30.0).unwrap();
        let asm = a.doc.assemblies[1].id;
        let c = a.doc.create_corridor("Prueba", aid, l, asm, Some(sid), 10.0).unwrap();
        assert!(a.doc.corridors.iter().find(|x| x.id == c).unwrap().sections.len() > 10);
        // vista de perfil por herramienta
        a.set_tool(Tool::PlaceProfileView(aid));
        a.tool_point(P2::new(e + 1000.0, n));
        assert!(a.doc.profile_views.iter().any(|v| v.alignment_id == aid));
    }

    #[test]
    fn f_gravity_network_tool_and_rules() {
        let mut a = App::new();
        a.doc = cota_core::sample::sample_project();
        let nid = a.new_gravity_network(cota_core::pipes::NetworkKind::Storm);
        a.set_tool(Tool::Structure { net: nid, last: None });
        let (e, n) = (4_880_000.0, 2_070_000.0);
        for (x, y) in [(300.0, 350.0), (250.0, 300.0), (200.0, 260.0)] {
            a.tool_point(P2::new(e + x, n + y));
        }
        a.finish_tool(true);
        let net = a.doc.pipe_networks.iter().find(|x| x.id == nid).unwrap();
        assert_eq!(net.structures.len(), 3);
        assert_eq!(net.pipes.len(), 2);
        assert!(net.structures.iter().all(|s| s.rim > 2590.0), "tapas tomadas de la superficie");
        for r in net.analyze() {
            assert!(r.cover_start >= net.rules.min_cover - 1e-6);
        }
    }

    #[test]
    fn f_points_cogo_and_spot_query() {
        let mut a = App::new();
        a.doc = cota_core::sample::sample_project();
        let np = a.doc.points.len();
        run(&mut a, "COGO");
        a.tool_point(P2::new(4_880_100.0, 2_070_100.0));
        assert_eq!(a.doc.points.len(), np + 1);
        let p = a.doc.points.last().unwrap();
        assert!(p.elevation > 2590.0);
        run(&mut a, "COTAPUNTO");
        let before = a.log.len();
        a.tool_point(P2::new(4_880_100.0, 2_070_100.0));
        assert!(a.log.len() > before && a.log.last().unwrap().1.contains("Pendiente"));
    }

    #[test]
    fn f_save_and_reopen_project() {
        let mut a = App::new();
        a.doc = cota_core::sample::sample_project();
        let path = std::env::temp_dir().join("cota_prueba.cota");
        std::fs::write(&path, a.doc.to_json()).unwrap();
        let mut b = App::new();
        b.open_path(path.clone());
        assert_eq!(b.doc.points.len(), a.doc.points.len());
        assert_eq!(b.doc.corridors.len(), 1);
        assert!(!b.dirty);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn f_scale_and_mirror() {
        let mut a = App::new();
        run(&mut a, "L");
        run(&mut a, "0,0");
        run(&mut a, "10,0");
        a.finish_tool(true);
        let id = a.doc.entities[0].id;
        a.selection = vec![ObjRef::Entity(id)];
        run(&mut a, "ESCALA");
        run(&mut a, "0,0");
        run(&mut a, "2");
        assert!((a.doc.entities[0].length() - 20.0).abs() < 1e-9);
        a.selection = vec![ObjRef::Entity(id)];
        run(&mut a, "SIMETRIA");
        run(&mut a, "0,5");
        run(&mut a, "10,5");
        assert_eq!(a.doc.entities.len(), 2);
        match &a.doc.entities[1].geom {
            Geometry::Line { a: p, b: q } => assert!((p.y - 10.0).abs() < 1e-9 && (q.y - 10.0).abs() < 1e-9),
            g => panic!("{:?}", g),
        }
    }

    #[test]
    fn f_unknown_command_reports_error() {
        let mut a = App::new();
        run(&mut a, "XYZ");
        assert!(a.log.last().unwrap().1.contains("desconocido"));
    }
}

#[cfg(test)]
mod typing_tests {
    //! Escribir sin hacer clic en la línea de comandos, como en AutoCAD.
    use crate::app::{App, Tool};

    fn key(k: egui::Key) -> egui::Event {
        egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }
    }

    fn feed(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
        let raw = egui::RawInput { events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| app.capture_typing(ui.ctx()));
        out.textures_delta.clear();
    }

    #[test]
    fn typing_goes_to_command_line_and_space_submits() {
        let ctx = egui::Context::default();
        let mut a = App::new();
        feed(&mut a, &ctx, vec![egui::Event::Text("l".into())]);
        assert_eq!(a.cmd, "l");
        feed(&mut a, &ctx, vec![egui::Event::Text(" ".into())]);
        assert!(matches!(a.tool, Tool::Line(_)), "L + espacio inicia LINEA");
        assert!(a.cmd.is_empty());
        feed(&mut a, &ctx, vec![egui::Event::Text("0,0".into()), key(egui::Key::Enter)]);
        feed(&mut a, &ctx, vec![egui::Event::Text("10,0".into()), key(egui::Key::Enter)]);
        assert_eq!(a.doc.entities.len(), 1);
        // espacio con la línea vacía termina el comando
        feed(&mut a, &ctx, vec![egui::Event::Text(" ".into())]);
        assert_eq!(a.tool, Tool::Select);
        // Enter vacío repite el último comando
        feed(&mut a, &ctx, vec![key(egui::Key::Enter)]);
        assert!(matches!(a.tool, Tool::Line(_)));
        a.finish_tool(false);
        // retroceso y comandos con argumentos (el espacio no ejecuta)
        feed(&mut a, &ctx, vec![egui::Event::Text("TEXTOX".into()), key(egui::Key::Backspace), egui::Event::Text(" 2 Hola".into())]);
        assert_eq!(a.cmd, "TEXTO 2 Hola");
        feed(&mut a, &ctx, vec![key(egui::Key::Enter)]);
        assert_eq!(a.tool, Tool::Text);
        assert_eq!(a.text_value, "Hola");
        a.finish_tool(false);
        // historial con flecha arriba
        feed(&mut a, &ctx, vec![key(egui::Key::ArrowUp)]);
        assert_eq!(a.cmd, "TEXTO 2 Hola");
        // Tab completa con la primera sugerencia
        a.cmd = "superf".into();
        feed(&mut a, &ctx, vec![key(egui::Key::Tab)]);
        assert_eq!(a.cmd, "SUPERFICIE");
        assert!(super::suggestions("al").iter().any(|s| s.0 == "ALINEAMIENTO"));
        assert_eq!(super::suggestions("ali")[0].0, "ALINEAMIENTO");
        assert_eq!(super::suggestions("l")[0].0, "LINEA");
        // "circ" + espacio ejecuta CIRCULO
        a.cmd.clear();
        feed(&mut a, &ctx, vec![egui::Event::Text("circ ".into())]);
        assert!(matches!(a.tool, Tool::Circle(_)));
        a.finish_tool(false);
        // un comando desconocido no queda como último comando
        let before = a.last_command.clone();
        feed(&mut a, &ctx, vec![egui::Event::Text("qqq".into()), key(egui::Key::Enter)]);
        assert_eq!(a.last_command, before);
    }
}

pub const COVERAGE: &str = include_str!("../../../replica/cinta-civil3d.md");
