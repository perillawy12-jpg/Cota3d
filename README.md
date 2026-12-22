# Cota 3D

Aplicación de escritorio para Windows de diseño civil en 3D, para uso interno de la oficina.
Está escrita desde cero en Rust (réplica clean-room de las funciones de Civil 3D 2027.1 hecha con las skills Replica).
No contiene código, plantillas, íconos ni textos de Autodesk.

## Qué hace

- **Topografía**: importar puntos CSV/TXT (PNEZD, PENZD, PNEZ, PENZ, NEZ, ENZ; separador coma, punto y coma, tabulador o espacio, con detección automática), puntos COGO, grupos de puntos y editor tipo tabla.
- **Superficies TIN**: Delaunay con líneas de quiebre y contorno, lado máximo de triángulo, curvas de nivel menores y mayores con etiquetas, cota y pendiente en un punto, estadísticas, análisis de elevaciones y pendientes, volúmenes entre superficies y contra una cota fija, y extracción de curvas como polilíneas.
- **Vías**: alineamientos por PI con curvas circulares (o desde polilínea), abscisado K0+000, tabla de curvas, chequeo de radio mínimo por velocidad y de traslapo de curvas; perfil de terreno, rasante por PVI con curvas verticales parabólicas, valores K y chequeos; vistas de perfil; ensamblajes (carril, berma, bordillo, andén, cuneta y taludes de corte/relleno); corredor con daylight hasta el terreno y superficie de rasante; secciones transversales, áreas de corte/relleno, volúmenes por área media, factores y diagrama de masas.
- **Redes**: alcantarillado sanitario o pluvial (pozos, sumideros, descargas), cotas de tapa desde la superficie, bateas automáticas, reglas RAS 0330 editables, Manning (Q lleno, y/D, velocidad), dimensionamiento de diámetros comerciales, método racional, Kirpich y FAA; acueducto a presión con accesorios, Hazen-Williams, presiones y chequeo de cobertura; perfil de redes; interferencias.
- **CAD**: línea, polilínea, círculo, arco, punto, texto, cota; mover, copiar, rotar, escalar, simetría, borrar; capas con colores ACI; referencias a objetos (F3), ortogonal (F8), deshacer/rehacer, línea de comandos al estilo AutoCAD en español e inglés.
- **Planos**: presentaciones A0–A4, Carta y Pliego con cajetín, escala, norte, barra de escala y ventanas adicionales; exportación a PDF vectorial.
- **DWG**: abrir y guardar DWG (versiones 2000 a 2018) a través del motor de AutoCAD/Civil 3D instalado (`accoreconsole.exe`), del ODA File Converter gratuito o de LibreDWG. Los bloques, atributos, cotas, arcos de polilínea, splines y mallas se leen completos; los objetos propios de Civil 3D (superficies, alineamientos) llegan como proxies: tráigalos por LandXML. Por lotes: `Cota3D --dwg-a-cota plano.dwg plano.cota` y `Cota3D --cota-a-dwg proyecto.cota plano.dwg 2018`.
- **Intercambio**: DXF (lectura R12–2018+, escritura R12 que abre cualquier AutoCAD/Civil 3D), LandXML 1.2 (puntos, superficies, alineamientos, perfiles y redes, útil para las réplicas de SewerGEMS y WaterGEMS), proyecto propio `.cota`.
- **Visor 3D** orbitable con exageración vertical.

Lo que no hace y por qué está en `replica/features.csv`.

## Uso rápido

1. Abra `Cota3D.exe`. Para ver todo funcionando: **Archivo > Abrir ejemplo**.
2. Para un proyecto real: **Inicio > Puntos** (importa el CSV y crea la superficie) → **Alineamiento** (clic en los PI, Enter) → **Perfil** (terreno + rasante) → **Corredor** → **Secciones** → **Plano PDF**.
3. Escriba `AYUDA` en la línea de comandos para ver todos los comandos.

Ratón: rueda = zoom, botón central o derecho arrastrando = encuadre, doble clic = editar el objeto. Esc cancela, Enter o clic derecho termina.

## Compilar

Requiere Rust (en Windows con la cadena `stable-x86_64-pc-windows-gnu` o MSVC):

```
compilar.bat
```

o `cargo build --release`; el ejecutable queda en `target\release\Cota3D.exe`.
Pruebas: `cargo test --workspace`. Archivos de ejemplo: `cargo run -p cota-core --example generar_ejemplo -- samples`.

## Estructura

- `crates/cota-core`: cálculo (sin interfaz) con pruebas.
- `crates/cota-app`: interfaz (eframe/egui).
- `samples/`: proyecto, PDF, DXF, LandXML y CSV de ejemplo.
- `replica/`: recon, matriz de funciones, arquitectura y paridad (documentación del proceso; no se distribuye).

Los criterios de diseño (radios mínimos, K, reglas RAS) son valores típicos editables: el ingeniero responsable debe verificarlos contra la norma y el proyecto.


## Conectar Claude (MCP)

Cota 3D trae un servidor MCP. En Claude Desktop, agregue en `%APPDATA%\Claude\claude_desktop_config.json`:

```json
{ "mcpServers": { "cota3d": { "command": "C:\\ruta\\Cota3D.exe", "args": ["--mcp"] } } }
```

En Claude Code: `claude mcp add cota3d -- "C:\ruta\Cota3D.exe" --mcp`

Claude maneja la ventana abierta de Cota 3D (la abre si no lo está) y el usuario ve los cambios en vivo.
Herramientas: estado_proyecto, ejecutar_comando, listar_entidades, agregar_geometria, borrar, capas,
importar_puntos, listar_puntos, crear_superficie, consultar_superficie, volumen, crear_alineamiento,
info_alineamiento, perfil_terreno, informe, abrir_archivo, guardar_proyecto, exportar, vista, captura_pantalla.
El servidor de la ventana solo escucha en 127.0.0.1 (puertos 47833–47842).

## DWG pesados

Con Civil 3D instalado, Cota 3D muestra primero una vista previa (DXFOUT directo) mientras EXPORTTOAUTOCAD
convierte los objetos de Civil 3D en segundo plano; el resultado queda en caché (%LOCALAPPDATA%\Cota3D\cache_dwg),
así que volver a abrir el mismo DWG sin cambios es inmediato.
