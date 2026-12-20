# Los 7 principios a detalle

## P01 · Jerarquía visual
**Qué es:** cuando todo pesa lo mismo, nada destaca. La jerarquía decide qué se ve primero y qué después, con tamaño, peso, color y espacio.
**Dónde se nota:** títulos y encabezados · botones y acciones · datos clave (saldos, precios, métricas).
**Errores típicos:**
- El dato principal (saldo, precio, total) tiene el mismo tamaño que su etiqueta.
- Dos o más botones primarios (rellenos) en la misma pantalla o tarjeta.
- Títulos de sección que se ven igual que el contenido.
**Cómo corregir:**
- Dato principal 2–2.5× más grande que su etiqueta (ej. 40 px Bold vs. 15 px gris).
- Una acción primaria; las demás en Secondary, Ghost o icon button gris.
- Etiquetas de sección de 13 px en gris, o títulos de sección de 20 px Semibold.

## P02 · Escala tipográfica
**Qué es:** pocos tamaños, cada uno con un rol. Con 7 u 8 tamaños, la diferencia entre ellos se pierde.
**Dónde se nota:** títulos de pantalla · secciones y tarjetas · texto y detalles.
**Errores típicos:**
- 6+ tamaños distintos en una pantalla.
- Tamaños casi iguales (15, 16, 17 px) que no se distinguen.
- Pesos mezclados sin rol (Light, Medium, Heavy en la misma vista).
**Cómo corregir:**
- Escala de 4: 28 / 20 / 16 / 13 px.
- Dos pesos: Semibold para títulos, Regular para el resto.
- Interlineado de 1.2–1.3 en títulos y 1.4–1.5 en texto.

## P03 · Espaciado y alineación
**Qué es:** el espacio dice qué va junto. Lo cercano se lee como grupo y un mismo eje de alineación hace que todo se lea en orden.
**Dónde se nota:** grupos de contenido · listas y texto largo · bordes de tarjetas.
**Errores típicos:**
- El mismo espacio entre todos los elementos: nada se agrupa.
- Todo centrado, incluidas listas y párrafos.
- Padding mínimo: el contenido toca el borde.
**Cómo corregir:**
- 4–8 px dentro del grupo, 24–32 px entre grupos.
- Listas, formularios y texto largo alineados a la izquierda. Centra solo bloques cortos (títulos, estados vacíos).
- Padding de tarjeta de 16–24 px; escala de espaciado en múltiplos de 8.

## P04 · Composición
**Qué es:** minimalista no es vacío. Una buena composición tiene un punto focal claro y bloques que se sostienen entre sí.
**Dónde se nota:** pantallas de inicio · estados vacíos · dashboards.
**Errores típicos:**
- Lo más importante es un texto pequeño perdido.
- Elementos flotando sueltos (chips, textos) sin contenedor.
- Media pantalla vacía sin intención, o lo contrario: todo amontonado.
**Cómo corregir:**
- Un elemento protagonista, grande y arriba (en su propia tarjeta si hace falta).
- Agrupa lo relacionado en tarjetas o listas.
- El espacio debe separar bloques, no rodear elementos sueltos. No llenes el vacío con decoración.

## P05 · Color con propósito
**Qué es:** el color debe significar algo. Una base neutra deja que un acento guíe la mirada, y el texto necesita contraste para leerse.
**Dónde se nota:** estados (éxito, error, alerta) · acción principal · texto secundario.
**Errores típicos:**
- Cada tarjeta o métrica con su propio color decorativo.
- Texto gris claro con contraste menor a 4.5:1.
- Colores de estado ambiguos (variaciones en morado: ¿es bueno o malo?).
**Cómo corregir:**
- Regla 90/10: fondos y texto neutros, un acento para la acción principal.
- Verde = éxito o sube, rojo = error o baja, siempre igual.
- Texto secundario en un gris que pase AA (ej. #6E6E73 sobre blanco ≈ 5:1).

## P06 · Íconos e imágenes
**Qué es:** un ícono ayuda a reconocer, no a explicar. Un solo set, mismo trazo y tamaño, con texto cuando no es obvio.
**Dónde se nota:** navegación (tab bars, menús) · listas y ajustes · botones.
**Errores típicos:**
- Sets mezclados: relleno, delineado fino y grueso juntos.
- Tamaños distintos en la misma lista.
- Tab bars o menús solo con íconos.
- Emojis en lugar de íconos.
**Cómo corregir:**
- Un solo set (ej. Lucide) con trazo de 2 px.
- 20–24 px, dentro de un tile o contenedor del mismo tamaño.
- Etiqueta en navegación y acciones importantes. Solo buscar, cerrar y compartir se entienden solos.

## P07 · Consistencia de componentes
**Qué es:** lo que funciona igual debe verse igual, para que el producto se sienta hecho por una sola persona.
**Dónde se nota:** botones · campos de formulario · tarjetas.
**Errores típicos:**
- Radios distintos (4 px en uno, píldora en otro).
- Alturas distintas en campos y botones.
- Sombra solo en algunos elementos; botones secundarios con otro color o forma.
**Cómo corregir:**
- Define tokens una vez: radio, alto (44–48 px), borde y sombra.
- Variantes del mismo componente: cambia el estilo (Primary, Secondary, Ghost), no la forma.
- Mismo radio, padding y sombra en todas las tarjetas.
