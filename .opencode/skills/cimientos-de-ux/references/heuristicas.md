# Las 10 heurísticas · referencia

Basado en la guía «Cimientos de UX» de Roberto Jirón. Para cada heurística: qué es, dónde aparece, preguntas para detectarla, ejemplo «así no / así sí» y el prompt base de corrección.

---

## 01 · Visibilidad del estado del sistema

**Qué es:** quien usa el producto se pregunta en silencio: ¿funcionó?, ¿está cargando?, ¿dónde estoy? La interfaz debe responder antes de que tenga que adivinar, con el feedback correcto, en el lugar correcto y a tiempo.

**Dónde aparece:**
- Qué está pasando: spinners, barras de progreso, skeletons.
- Qué acaba de pasar: confirmaciones, toasts, botones que cambian de estado.
- Dónde estoy: navegación activa, breadcrumbs, pasos de un flujo.
- Qué sigue: «Paso 2 de 4», tiempo estimado, estado de la conexión.

**Cómo detectarlo:**
- Si una acción tarda más de un segundo, ¿se muestra que está cargando?
- Después de guardar, enviar o borrar, ¿hay algo que confirme el resultado?

**Ejemplo:** ✕ Tocas «Subir» y nada cambia: ¿se está subiendo? ✓ Una barra muestra el avance y cuánto falta, y el botón se bloquea para no subir el archivo dos veces.

**Prompt base:**
> Revisa esta pantalla y encuentra las acciones que no dan feedback. Agrega un estado de carga si tardan más de 1 segundo, deshabilita el botón mientras se procesa y muestra un mensaje de éxito o error al terminar.

---

## 02 · Coincidencia con el mundo real

**Qué es:** la interfaz debe hablar el idioma de quien la usa, no el del equipo ni el de la base de datos. Palabras, íconos y un orden que la gente ya conoce.

**Dónde aparece:**
- Palabras: etiquetas, botones y mensajes sin tecnicismos ni nombres internos.
- Íconos: carrito, papelera, lupa; símbolos que ya se entienden.
- Formatos: fechas, monedas y unidades como se usan en el país del usuario.
- Orden: pasos en la secuencia natural de la tarea.

**Cómo detectarlo:**
- ¿Algún texto usa términos internos o de la base de datos?
- ¿Alguien nuevo entendería cada botón sin explicación?

**Ejemplo:** ✕ «Orden #4821 · SKU A-220 · PENDING_FULFILLMENT». ✓ «Tu pedido · Llega el jueves · En camino».

**Prompt base:**
> Revisa los textos de esta interfaz y reemplaza cualquier término técnico, código de estado o nombre interno por palabras que use una persona común. Mantén los textos cortos y muestra fechas y monedas en formato local.

---

## 03 · Control y libertad del usuario

**Qué es:** la gente se equivoca o cambia de opinión a medio camino. Debe haber una salida clara para deshacer, cancelar o regresar, sin castigarla por explorar.

**Dónde aparece:**
- Deshacer: después de borrar, archivar o mover algo.
- Cancelar: en modales, formularios y procesos largos.
- Regresar: volver al paso anterior sin perder lo que ya se llenó.
- Salir: cerrar un flujo en cualquier momento, sin quedar atrapado.

**Cómo detectarlo:**
- ¿Cada acción importante se puede deshacer o cancelar?
- ¿El usuario puede salir de cualquier flujo sin perder su avance?

**Ejemplo:** ✕ Un toast «Se eliminó» sin opción de revertir. ✓ «Se eliminó · Deshacer»: un toque y todo vuelve a como estaba.

**Prompt base:**
> Revisa esta interfaz y encuentra las acciones que no se pueden revertir. Agrega "Deshacer" después de borrar o archivar, un botón de cancelar en modales y procesos, y conserva el avance cuando el usuario regrese a un paso anterior.

---

## 04 · Consistencia y estándares

**Qué es:** si algo se ve igual, debería funcionar igual. Los mismos nombres, colores y posiciones para las mismas acciones en todo el producto, respetando las convenciones de otras apps.

**Dónde aparece:**
- Nombres: la misma acción se llama igual en todas partes.
- Estilos: botones con el mismo nivel de importancia se ven iguales.
- Posiciones: las acciones principales siempre van en el mismo lugar.
- Convenciones: el logo lleva al inicio y la «X» cierra.

**Cómo detectarlo:**
- ¿La misma acción tiene el mismo nombre y estilo en todas las pantallas?
- ¿Los patrones funcionan como la gente espera de otras apps?

**Ejemplo:** ✕ En un mismo flujo, «Siguiente», «Continuar» y «Avanzar» con tres estilos (y el rojo parece que borra algo). ✓ «Continuar» con el mismo estilo en cada paso: se aprende una vez.

**Prompt base:**
> Revisa estas pantallas y lista las inconsistencias: acciones iguales con nombres distintos, botones del mismo nivel con estilos diferentes y elementos que cambian de lugar. Propón un solo nombre y estilo para cada acción y aplícalo en todo.

---

## 05 · Prevención de errores

**Qué es:** es mejor evitar un error que explicarlo después. Limitar las opciones inválidas, pedir confirmación en acciones graves y avisar antes de que algo salga mal.

**Dónde aparece:**
- Restricciones: selectores de fecha, campos numéricos, opciones limitadas.
- Validación en vivo: avisar del formato mientras se escribe, no al enviar.
- Confirmaciones: antes de borrar, pagar o enviar algo irreversible.
- Valores por defecto: opciones seguras ya seleccionadas.

**Cómo detectarlo:**
- ¿Los formularios avisan del formato antes de enviar, no después?
- ¿Las acciones irreversibles piden confirmación?

**Ejemplo:** ✕ Campo de contraseña sin requisitos visibles: te enteras hasta que falla. ✓ Los requisitos se ven desde el inicio y se marcan mientras escribes.

**Prompt base:**
> Revisa estos formularios y flujos y encuentra dónde el usuario puede cometer errores evitables. Agrega validación mientras escribe, muestra los requisitos antes de que los incumpla, usa selectores en lugar de texto libre cuando el formato importa y pide confirmación antes de acciones irreversibles.

---

## 06 · Reconocer antes que recordar

**Qué es:** la memoria es limitada. Mostrar opciones, información y acciones en lugar de obligar a recordarlas de una pantalla a otra.

**Dónde aparece:**
- Sugerencias: autocompletado y búsquedas recientes.
- Opciones visibles: menús y filtros a la vista, no escondidos.
- Contexto: la información necesaria, en la pantalla donde se usa.
- Etiquetas: íconos acompañados de texto.

**Cómo detectarlo:**
- ¿El usuario necesita recordar algo de una pantalla anterior?
- ¿Las opciones y acciones importantes están a la vista?

**Ejemplo:** ✕ Un buscador vacío: tienes que recordar cómo buscaste ayer. ✓ Búsquedas recientes como chips, a un toque.

**Prompt base:**
> Revisa esta interfaz y encuentra dónde el usuario tiene que recordar información en lugar de verla. Agrega búsquedas recientes y autocompletado, etiquetas de texto en los íconos, y muestra en pantalla los datos que se necesitan para completar cada paso.

---

## 07 · Flexibilidad y eficiencia

**Qué es:** funcionar para quien lo usa por primera vez y para quien lo usa todos los días. Atajos y caminos rápidos sin complicar a quien empieza.

**Dónde aparece:**
- Atajos: de teclado y gestos para acciones frecuentes.
- Filtros rápidos: chips para las búsquedas más comunes.
- Personalización: favoritos, vistas guardadas, ajustes propios.
- Acciones en lote: seleccionar varios elementos y actuar una sola vez.

**Cómo detectarlo:**
- ¿Las acciones que se repiten a diario tienen un camino corto?
- ¿Los usuarios frecuentes pueden acelerar su flujo?

**Ejemplo:** ✕ Para ver los no leídos hay que abrir el panel de filtros cada vez. ✓ Chips «Sin leer · Adjuntos · Importantes» a un toque.

**Prompt base:**
> Analiza esta interfaz e identifica las acciones más frecuentes. Propón atajos de teclado, filtros rápidos y acciones en lote para los usuarios frecuentes, sin agregar pasos ni complejidad para los nuevos.

---

## 08 · Estética y diseño minimalista

**Qué es:** cada elemento compite por la atención con lo que sí importa. Minimalista no es vacío: cada texto, color e ícono tiene un motivo para estar ahí. Cuando todo grita, nada se escucha.

**Dónde aparece:**
- Jerarquía: una acción principal por pantalla, no cinco.
- Contenido: solo la información que ayuda a decidir.
- Espacio: el aire suficiente para que cada cosa se lea.
- Decoración: colores, íconos y adornos solo cuando aportan.

**Cómo detectarlo:**
- ¿Cada pantalla tiene una sola acción principal clara?
- ¿Hay elementos que se podrían quitar sin que nadie los extrañe?

**Ejemplo:** ✕ Tarjeta con cuatro etiquetas, dos botones y mucho texto. ✓ Nombre, precio y una sola acción.

**Prompt base:**
> Revisa esta pantalla y propón qué quitar, agrupar o bajar de jerarquía. Deja una sola acción principal, elimina textos y adornos que no ayudan a decidir y aumenta el espacio entre bloques para que lo importante destaque.

---

## 09 · Ayudar a recuperarse de errores

**Qué es:** siempre se escapa algún error. El mensaje debe decir qué pasó y cómo arreglarlo, en palabras simples. «Algo salió mal» deja al usuario solo con el problema.

**Dónde aparece:**
- Qué pasó: explicación clara, sin códigos técnicos.
- Dónde: el error junto al campo o elemento que lo causó.
- Cómo arreglarlo: una sugerencia concreta o una acción.
- Tono: sin culpar al usuario ni alarmarlo.

**Cómo detectarlo:**
- ¿Los mensajes de error dicen qué pasó y cómo solucionarlo?
- ¿El error aparece junto al lugar donde ocurrió?

**Ejemplo:** ✕ «Error 422: invalid input». ✓ «Falta el dominio. Ejemplo: nombre@correo.com».

**Prompt base:**
> Revisa todos los mensajes de error de esta interfaz. Reescríbelos para que digan qué pasó y cómo arreglarlo, en lenguaje simple y sin códigos técnicos. Muestra cada error junto al campo que lo causó y conserva lo que el usuario ya escribió.

---

## 10 · Ayuda y documentación

**Qué es:** lo ideal es que el producto se entienda solo, pero cuando hace falta ayuda, debe estar donde se necesita, ser fácil de encontrar e ir directo a resolver la tarea.

**Dónde aparece:**
- Ayuda en contexto: tooltips e íconos de ayuda junto a lo que confunde.
- Estados vacíos: explicar qué va ahí y cómo empezar.
- Onboarding: guías cortas la primera vez, no un manual.
- Centro de ayuda: búsqueda y respuestas a dudas frecuentes.

**Cómo detectarlo:**
- ¿Los términos o pasos confusos tienen ayuda junto a ellos?
- ¿La ayuda se puede encontrar sin salir de la tarea?

**Ejemplo:** ✕ Campo «CLABE interbancaria» sin explicación: toca salir de la app a buscar. ✓ Un ícono de info: «Son 18 dígitos. Está en tu app bancaria».

**Prompt base:**
> Identifica los puntos de esta interfaz donde un usuario nuevo podría confundirse. Agrega ayuda en contexto: tooltips en términos difíciles, estados vacíos que expliquen cómo empezar y un acceso visible a la ayuda, sin interrumpir a quien ya sabe usar el producto.

---

## Checklist rápido

01 · ¿El usuario siempre sabe qué está pasando?
02 · ¿Los textos usan palabras del usuario, no del sistema?
03 · ¿Se puede deshacer, cancelar o salir de cada acción?
04 · ¿Lo que se ve igual funciona igual en todo el producto?
05 · ¿La interfaz evita errores antes de que pasen?
06 · ¿Las opciones están a la vista en lugar de memorizarse?
07 · ¿Hay atajos para quien usa el producto a diario?
08 · ¿Cada elemento tiene un motivo para estar ahí?
09 · ¿Los errores explican qué pasó y cómo arreglarlo?
10 · ¿Hay ayuda justo donde surgen las dudas?
