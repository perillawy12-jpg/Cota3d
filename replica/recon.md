# Recon map: Autodesk Civil 3D 2027.1 (escritorio Windows)

Alcance: los cuatro módulos centrales de Civil 3D (topografía y superficies, vías,
redes de tubería, dibujo CAD y planos), reconstruidos como app propia **Cota 3D**.
Para: uso interno de la oficina (consultoría de acueducto, alcantarillado y vías en Colombia).
Fecha: 2026-12-21
Método: clean-room. Solo fuentes públicas (ayuda, blogs "What's New", notas de versión).
No se abre ni se inspecciona el Civil 3D instalado; no se toma código, íconos, plantillas ni textos.

## Fuentes

| # | fuente | URL | notas |
| --- | --- | --- | --- |
| 1 | What's New 2027.1 (blog) | https://www.autodesk.com/blogs/aec/2026/10/20/whats-new-in-civil-3d-2027-1/ | Assistant, drefs conectados, drenaje (tailwater, known flows), API |
| 2 | What's New 2027 (blog) | https://www.autodesk.com/blogs/aec/2026/04/02/whats-new-in-civil-3d-2027/ | regresión horizontal, daylight feature line, Tc FAA/Kirpich, tubos ovoides |
| 3 | What's New 2026.2 (blog) | https://www.autodesk.com/blogs/aec/2025/12/11/whats-new-in-civil-3d-2026-2/ | estanques, almacenamiento subterráneo, Dynamo |
| 4 | What's New 2026.1 (blog) | https://www.autodesk.com/blogs/aec/2025/08/14/whats-new-in-civil-3d-2026-1-expanded-features-and-new-drainage-design-and-analysis-workflows/ | análisis de drenaje, Model Viewer |
| 5 | What's New 2026 (blog) | https://www.autodesk.com/blogs/aec/2025/04/02/whats-new-in-civil-3d-2026 | Model Viewer 3D, referencias parciales de superficie |
| 6 | Ayuda What's New 2026 | https://help.autodesk.com/cloudhelp/2026/ENU/Civil3D-WhatsNew/files/GUID-ECDDB244-F5B9-4FFF-AF02-86CB951540F4.htm | índice de novedades |
| 7 | Ayuda general Civil 3D | https://help.autodesk.com/view/CIV3D/2027/ENU/ | flujos de puntos, superficies, alineamientos, perfiles, corredores, secciones, tuberías |
| 8 | Conocimiento del dominio (INVIAS, RAS 0330) | normas públicas colombianas | criterios de diseño que la oficina aplica |

## Core loop

Convertir un levantamiento topográfico en un modelo 3D de terreno y diseñar sobre él
(vía o red), obteniendo perfiles, secciones, cantidades y planos.

## Pantallas

| ID | pantalla | cómo se llega | propósito | componentes clave | estados |
| --- | --- | --- | --- | --- | --- |
| S01 | Ventana principal | abrir la app | lienzo de modelo + cinta + Toolspace + línea de comandos | cinta, árbol, lienzo, barra de estado, línea de comandos | vacío, con dibujo |
| S02 | Toolspace: Prospector | panel izquierdo | árbol de objetos civiles del dibujo | árbol, menú contextual | vacío, con objetos |
| S03 | Toolspace: Settings / Estilos | pestaña Settings | estilos de objeto y etiquetas | árbol, diálogo de estilo | |
| S04 | Paleta de propiedades | seleccionar objeto | ver/editar propiedades | grilla clave-valor | sin selección, múltiple |
| S05 | Importar puntos | Inicio > Puntos > Importar | cargar CSV/TXT con formato PNEZD | selector de archivo, formato, vista previa | error de formato |
| S06 | Editor de puntos (Panorama) | Prospector > Puntos > Editar | tabla de puntos editable | tabla | vacío |
| S07 | Crear superficie | Inicio > Superficies > Crear | nombre, estilo, definición | formulario | |
| S08 | Propiedades de superficie / análisis | superficie > Propiedades | estadísticas, análisis de elevación y pendiente | pestañas, tabla de rangos | |
| S09 | Herramientas de alineamiento | Inicio > Alineamiento > Herramientas | trazar por PI, rectas y curvas | barra de herramientas, tabla de segmentos | |
| S10 | Vista de perfil (Profile View) | Crear perfil de superficie | grilla de perfil con terreno y rasante | gráfico, grilla, etiquetas de PVI | |
| S11 | Herramientas de rasante | Perfil > Herramientas | PVI, curvas verticales, K | tabla de PVI | |
| S12 | Ensamblajes / Subensamblajes | Inicio > Ensamblaje | sección típica (carril, berma, cuneta, talud) | paleta de herramientas, vista de sección | |
| S13 | Corredor | Inicio > Corredor | modelo 3D de la vía | diálogo de regiones, frecuencia | reconstrucción pendiente |
| S14 | Líneas de muestreo / Vistas de sección | Inicio > Sample Lines | secciones transversales | grilla de secciones | |
| S15 | Volúmenes / Cantidades | Análisis > Volumes | corte y relleno por superficie o por secciones | tabla de volúmenes | |
| S16 | Red de tuberías (gravedad) | Inicio > Pipe Network | trazar pozos y tubos | barra de trazado, lista de partes | |
| S17 | Red a presión | Inicio > Pressure Network | tubería a presión con accesorios | barra de trazado | |
| S18 | Vista de perfil de red | red > dibujar en perfil | tubos y pozos en perfil | perfil | |
| S19 | Capas | Inicio > Capas | gestor de capas | tabla | |
| S20 | Presentación / Layout | pestaña de layout | hoja con ventana y cajetín | lienzo de papel | |
| S21 | Exportar | Salida | DWG/DXF, LandXML, PDF | diálogo | |
| S22 | Model Viewer 3D | Vista > Model Viewer | revisión 3D | visor 3D orbitable | |
| S23 | Análisis de drenaje | Análisis > Drainage | método racional, Tc, cuencas | formularios, informe | |
| S24 | Informes (Reports) | Toolbox | informes de puntos, alineamientos, perfiles, volúmenes | lista de informes | |

## Flujos

```
F01 Del levantamiento a curvas de nivel
    S05 importar CSV -> S06 revisar puntos -> S07 crear superficie -> S08 estilo con curvas
    clics camino feliz: ~9
    borde: puntos duplicados, columnas cambiadas (PENZD vs PNEZD), puntos colineales, separador ; o ,

F02 Diseño geométrico de una vía
    S09 alineamiento por PI -> S10 perfil de terreno -> S11 rasante con curvas -> S12 ensamblaje
    -> S13 corredor -> S14 secciones -> S15 volúmenes
    clics camino feliz: ~40
    borde: radio menor que el mínimo, tangentes muy cortas, PVI fuera del perfil, corredor fuera de superficie

F03 Red de alcantarillado
    S16 trazar pozos y tubos sobre superficie -> reglas (cobertura, pendiente) -> S18 perfil de red -> S24 informe
    clics camino feliz: ~15
    borde: pendiente negativa, cobertura insuficiente, tubos sin pozo final

F04 Plano para entrega
    S19 capas -> S20 layout con cajetín -> S21 exportar PDF y DXF
    clics camino feliz: ~8

F05 Intercambio con otros programas
    S21 exportar LandXML (superficie, alineamiento, perfil, red) -> SewerGEMS/WaterGEMS (Batea, réplicas)
```

## Componentes

| componente | variantes | estados | usado en |
| --- | --- | --- | --- |
| Cinta (ribbon) | pestañas Inicio, Insertar, Modificar, Análisis, Vista, Salida | activa, deshabilitada | S01 |
| Árbol Prospector | nodos de colección y objeto | expandido, seleccionado | S02 |
| Lienzo 2D | modelo / papel | pan, zoom, selección, trazado | S01, S20 |
| Gráfico de perfil | terreno, rasante, PVI, red | | S10, S18 |
| Gráfico de sección | terreno, diseño, áreas | | S14 |
| Línea de comandos | historial + entrada | esperando punto, esperando opción | S01 |
| Grilla de propiedades | lectura, edición | | S04 |
| Tabla editable | puntos, PVI, segmentos, capas | | S06, S11, S19 |
| Diálogo modal | importar, crear, exportar | error | S05, S07, S21 |
| Barra de estado | coordenadas, snap, orto | | S01 |

## Modelo de datos inferido

```
CogoPoint   number, x(easting), y(northing), z, raw_desc, full_desc, group[]
            evidencia: formato PNEZD de importación (S05), editor de puntos (S06)   confianza: alta
PointGroup  name, include rules (number range, desc match)                          confianza: alta
TinSurface  name, definition{point_groups, breaklines, boundary}, triangles, style{contour_minor, contour_major}
            evidencia: S07/S08, ayuda de superficies                                  confianza: alta
Alignment   name, start_station, PIs (x,y), curves (radius per PI), spirals(opcional), design speed
            evidencia: S09, informes de estaciones                                   confianza: alta
Profile     alignment_id, kind(surface|layout), PVIs(station, elevation, curve_length)
            evidencia: S10/S11                                                       confianza: alta
Assembly    name, subassemblies[] (lane, shoulder, curb, ditch, daylight) por lado
            evidencia: S12, catálogo de subensamblajes                               confianza: alta
Corridor    alignment, profile, assembly, frequency, target surface
            evidencia: S13                                                           confianza: alta
SampleLine  station, left width, right width; SectionView                            confianza: alta
PipeNetwork name, surface, structures(x,y,rim,sump,type), pipes(start,end,diam,inverts,material,n)
            evidencia: S16/S18                                                       confianza: alta
PressureNetwork pipes, fittings, appurtenances, cover                                confianza: media
Layer       name, color, linetype, on/off, frozen                                    confianza: alta
Entity      line, polyline, polyline3d, circle, arc, text, mtext, dimension, hatch   confianza: alta
Layout      paper size, viewport(center, scale), title block                         confianza: alta
```

Relaciones: Surface n-n PointGroup; Alignment 1-n Profile; Corridor = Alignment + Profile + Assembly → Surface;
Alignment 1-n SampleLine; PipeNetwork 1-n Structure 1-n Pipe; todo objeto 1-1 Layer.

## Matriz de funciones

Ver `features.csv`.

## Fuera de alcance (no se puede o no se debe clonar)

- Lectura/escritura nativa de DWG: formato cerrado de Autodesk (requiere el SDK de ODA, de pago). Se usa DXF, que AutoCAD/Civil 3D abren y guardan.
- Motor InfoDrainage, Autodesk Assistant (IA en la nube), Forma Data Management, ACC: servicios de Autodesk.
- Catálogos de partes, plantillas, estilos y subensamblajes de Autodesk: se escriben catálogos propios.
- Dynamo: se reemplaza por scripts propios (no se clona su ecosistema).
- Puentes, rieles, Survey Database, nubes de puntos ReCap.

## Tamaño

Pantallas 24, flujos 5, entidades 13. Partes difíciles: triangulación robusta y curvas de nivel,
geometría de corredor con objetivos (daylight sobre superficie), motor de dibujo CAD interactivo con
selección y snap, salida DXF/PDF fiel. Tamaño: **XL**. Reencuadre: v1 = los cuatro módulos con el
camino feliz completo y cálculos verificados; v2+ = edición avanzada (grips, deshacer multinivel por objeto),
espirales, peraltes, intersecciones, grading avanzado.
