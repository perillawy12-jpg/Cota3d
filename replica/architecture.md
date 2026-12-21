# Arquitectura: Cota 3D

App de escritorio para Windows, en Rust, sin servidor ni base de datos: un solo ejecutable
que abre y guarda archivos. Es la adaptación de replica-architect a una app de escritorio
(no hay SQL ni API HTTP; el "schema" son los tipos de Rust que se guardan en el proyecto).

## Stack

| capa | elección | por qué |
| --- | --- | --- |
| lenguaje | Rust 2021 | lo pidió el usuario; un .exe nativo sin runtime |
| interfaz | eframe/egui 0.38 (backend glow/OpenGL) | inmediata, rápida para lienzos CAD, compila a Windows sin dependencias |
| triangulación | spade 2 (Delaunay restringida) | robusta con aritmética exacta; admite breaklines |
| diálogos de archivo | rfd 0.18 | diálogos nativos de Windows |
| XML (LandXML) | quick-xml | lector/escritor rápido |
| proyecto | JSON (serde) con extensión `.cota` | legible, versionable, fácil de depurar |
| DXF | lector/escritor propio (ASCII, AC1015) | lo abren AutoCAD y Civil 3D; sin licencias |
| PDF | escritor propio de PDF vectorial | sin dependencias, líneas y texto exactos a escala |

## Workspace

```
cota3d/
  crates/cota-core   cálculo puro, sin UI, con pruebas (cargo test)
    geom.rs          vectores, distancias, intersecciones, polígonos, áreas
    points.rs        puntos COGO, grupos, importación/exportación de texto
    surface.rs       TIN, curvas de nivel, cota/pendiente en punto, estadísticas, análisis, volúmenes
    alignment.rs     alineamientos por PI con curvas circulares, abscisado, punto↔abscisa
    profile.rs       perfiles de superficie y de rasante (PVI, curvas parabólicas, K)
    corridor.rs      ensamblajes, subensamblajes, corredor, daylight, superficie de corredor
    sections.rs      líneas de muestreo, secciones, áreas corte/relleno, volúmenes, masas
    pipes.rs         redes por gravedad y a presión, reglas, Manning, Hazen-Williams, racional
    cad.rs           entidades CAD, capas, colores
    dxf.rs           lectura y escritura DXF
    landxml.rs       lectura y escritura LandXML 1.2
    pdf.rs           escritura de PDF vectorial
    layout.rs        presentaciones: papel, ventana, escala, cajetín → PDF
    project.rs       el documento completo, deshacer/rehacer, guardar/abrir .cota
    report.rs        informes CSV/texto
  crates/cota-app    interfaz eframe (cinta, Prospector, lienzo, perfil, sección, 3D, comandos)
  samples/           datos de ejemplo (levantamiento de prueba)
  replica/           recon, matriz, arquitectura (nunca se empaqueta)
```

## Modelo de datos (equivale al schema)

`Project { meta, layers, entities, points, point_groups, surfaces, alignments, profiles,
assemblies, corridors, sample_line_groups, pipe_networks, pressure_networks, layouts, settings }`

Cada objeto civil tiene `id: u64` estable, `name`, `layer`. Las relaciones van por id:
Profile.alignment_id, Corridor{alignment_id, profile_id, assembly_id, target_surface_id},
PipeNetwork.surface_id. Borrar un objeto del que dependen otros se bloquea con un mensaje (equivale
a `on delete restrict`). Todo se guarda en metros, ángulos en radianes internamente, rumbos/azimuts
en la interfaz en grados sexagesimales. Coordenadas en MAGNA-SIRGAS (este, norte) tal como vengan.

## "API": comandos

La interfaz no muta el modelo directamente: emite `Command`s que pasan por `Project::apply`, que
guarda una instantánea para deshacer. Comandos de la línea de comandos (tipo AutoCAD, en español
e inglés): LINEA/LINE, PLINEA/PLINE, CIRCULO/CIRCLE, ARCO/ARC, PUNTO/POINT, TEXTO/TEXT,
COTA/DIM, BORRAR/ERASE, MOVER/MOVE, COPIAR/COPY, ZOOM E, DESHACER/U, REHACER/REDO, CAPA/LAYER,
IMPORTARPUNTOS, SUPERFICIE, ALINEAMIENTO, PERFIL, RASANTE, ENSAMBLAJE, CORREDOR, SECCIONES,
VOLUMEN, RED, POZO, TUBO, PRESION, PLANO, EXPORTARPDF, EXPORTARDXF, LANDXML.

## Partes delicadas

- Triangulación con puntos duplicados o colineales: spade los maneja; se descartan duplicados exactos y se avisa.
- Curvas de nivel: segmentos por triángulo unidos en polilíneas; la cota exacta de un vértice se desplaza 1e-9 para evitar segmentos degenerados.
- Daylight: intersección del talud con el TIN por bisección sobre la cota de superficie a lo largo del rayo.
- Áreas de corte/relleno: diferencia firmada entre dos polilíneas en x creciente, integrada por tramos con cruces.
- Estabilidad de unidades: todo en metros; pendientes en m/m internamente y % en la interfaz.
- Archivos grandes: lienzo con culling por caja; TIN de 100 k puntos se triangula en < 1 s.
- Compilación para Windows: en esta nube no está la librería estándar de Windows para Rust, así que el .exe se compila en el PC del usuario (o con `cargo build --release --target x86_64-pc-windows-gnu` donde esté disponible).

## Diseño (tokens)

Tema oscuro propio (no la paleta de Autodesk): fondo del lienzo #1B1F24, paneles #23282F,
bordes #343B45, texto #E6EAF0, acento cian-verde #2BB8A3, advertencia #E8A33D, error #E5534B.
Colores de capa con índice ACI estándar del formato DXF (1 rojo … 7 blanco) para compatibilidad.
Tipografía: la de egui (Ubuntu-Light/Hack), tamaño base 13 px. Cinta con pestañas Inicio,
Topografía, Vías, Redes, Dibujo, Planos, Análisis, Vista.

## Orden de construcción

1. Rebanada vertical: importar puntos → TIN → curvas de nivel en el lienzo → guardar .cota (S01, S02, S05, S07, F01).
2. Vías: alineamiento → perfil → rasante → ensamblaje → corredor → secciones → volúmenes (F02).
3. Redes: gravedad con reglas y Manning, perfil de red, presión (F03).
4. CAD y planos: entidades, capas, edición, DXF, layout, PDF (F04); LandXML (F05).
5. Visor 3D, análisis de color, informes.
