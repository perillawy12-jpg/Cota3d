# Plan de la ronda 3 (25-dic-2026)

## No se toca
- Formato `.cota`: los proyectos anteriores deben seguir abriendo. Solo se agregan campos con valor por defecto.
- Cálculo ya comprobado (volúmenes, ejes, espirales, redes, secciones). Se puede agregar pruebas; el código solo cambia si una prueba nueva lo tumba.
- Comandos, alias y atajos existentes; escribir sin hacer clic en la línea de comandos.
- Colocación de la cinta, Toolspace y Propiedades: la gente ya sabe dónde está todo.
- Guardado seguro, autoguardado, deshacer y la clave del conector.
- Nada de archivos, íconos ni recursos de Autodesk.

## Sí cambia
1. Vista 3D: hoy solo dibuja superficies, redes y ejes. Un DWG de ciudad sale «No hay objetos 3D».
   Debe dibujar todo lo del DWG con su cota: curvas, predios, vías, edificios (altura/extrusión, mallas, sólidos), imágenes.
2. Lectura DXF/DWG: altura de objeto (39), mallas, sólidos de caras planas, imágenes y referencias externas.
3. Bloques como objetos (insertar, crear, editar, atributos) en vez de siempre descompuestos.
4. Referencias externas (XREF).
5. Intersecciones y glorietas.
6. Estilos de etiqueta y etiquetas sueltas.
7. Nubes de puntos (LAS, LAZ, XYZ) y superficie a partir de ellas.
8. Pruebas contra programas ajenos: EPANET, ezdxf, SciPy, laspy, lector de PDF.
9. Diseño: 3D como pestaña junto a Modelo, y pulido de la interfaz.
