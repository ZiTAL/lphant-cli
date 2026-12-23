# Refactor técnico — contexto y plan (2026-12-23)

Estado: **planificado, no implementado**. Base: `main` en `788bb92` tras
`git pull --ff-only` (`bb9cca5..788bb92`), 376 tests, `cargo fmt --all --check`
y suite completa en verde; release `v0.5.9` publicada y fixes posteriores en
`main` bajo `Unreleased`.

## Objetivo

Repasar y reducir duplicación en el código sin cambiar comportamiento, rutas,
API (`/api/status`), nombres/campos de formularios, clases CSS ni aspecto
visual. En la web, los elementos comunes deben tirar de las mismas piezas
existentes (`page_shell`, `PAGE_STYLE`, `FORM_BUSY_SCRIPT`, `#app-toast`,
`showToast`/`flashToast`, modales y helpers de render) en vez de crear
variantes o componentes nuevos.

## Hallazgos actuales

- `engine/crates/web/src/server.rs` (~7.700 líneas, ~4.100 de código y el
  resto tests):
  - `page_shell` y `render_login` montan por separado el mismo `<head>`,
    favicon, `<body>`, `#app-toast`, modal y `FORM_BUSY_SCRIPT`.
  - `FORM_BUSY_SCRIPT` ya centraliza navegación hamburguesa, toast/flash,
    modal de confirmación, formularios `/control` y estado ocupado; sin
    embargo `CONFIG_SCRIPT` crea un `#config-toast` propio con otra copia de
    temporizador/estilos, `SERVER_SCRIPT` y `FILES_SCRIPT` duplican el guardado
    de prioridades, y `HOME_SCRIPT`/`SEARCH_SCRIPT`/`STATUS_SCRIPT` y los
    formularios de carga de `SERVER_SCRIPT` repiten el mismo patrón de
    `fetch` + `Saving…/Saved/Error` + `showToast`/`flashToast`.
  - Los envoltorios `<div class="table-wrap"><table class="data-table...">`
    y la alternancia `data-table`/`empty-table` se construyen repetidamente en
    Home, Search, Servers y Files.
  - El módulo de tests vive dentro del mismo archivo desde `#[cfg(test)]`
    (~3.600 líneas).
- `engine/crates/cli/src/session.rs` (~6.370 líneas): el módulo de tests ocupa
  más de 2.800 líneas dentro del mismo archivo (`#[cfg(test)]` desde ~3515).
- Otras zonas grandes (`engine/crates/ed2k/src/service.rs`, ~3.550 líneas)
  tienen también tests embebidos, pero no son objetivo inmediato salvo que se
  decida ampliar el alcance.

## Plan propuesto

### Fase 1 — Web: elementos comunes desde una sola fuente

1. Extraer un helper privado de documento base (`html_document`/similar) que
   genere `<head>`, title, favicon, `PAGE_STYLE`, toast común, modal y
   `FORM_BUSY_SCRIPT`; `page_shell` añade toolbar/nav/contenido y
   `render_login` reutiliza el mismo documento con su `<main>` propio.
2. Hacer que todos los toasts usen el `#app-toast` existente y
   `window.showToast`/`window.flashToast` ya definidos; eliminar
   `#config-toast` y la copia de temporizador de `CONFIG_SCRIPT`. Mantener el
   mismo toast visible, duración y clases (`saving`/`saved`/`error-text`).
3. Extraer en `FORM_BUSY_SCRIPT` helpers JS comunes para:
   - guardar prioridad (`select[data-current]` + `/control`), reutilizado por
     Servers y Files;
   - envío de formularios con feedback y recarga/redirección, reutilizado por
     Home, Search, Status y carga de `server.met` en Servers.
   Mantener las particularidades de cada formulario (mensajes de error 400,
   `FormData`, `URLSearchParams`, archivo binario, `data-confirm`).
4. Extraer helpers Rust privados para el envoltorio de tabla y estado vacío,
   reutilizando exactamente las clases y atributos actuales.
5. Mantener intactos `PAGE_STYLE`, IDs funcionales de formularios, `data-*`,
   rutas legacy `.asp`, `/api/status` y scripts específicos de página.

### Fase 2 — Limpieza estructural (opcional, confirmar)

1. Mover módulos `tests` a submódulos (`server_tests.rs`, `session_tests.rs`,
   etc.) sin cambiar lógica ni cobertura.
2. Si aporta claridad, dividir helpers de render/JS en submódulos privados
   dentro de `lphant-web`, manteniendo la API pública del crate.

## Validación de la implementación

- `cargo fmt --all --check`.
- `cargo test --workspace` (376 tests de partida; no perder cobertura).
- `cargo clippy --workspace --all-targets -- -D warnings`.
- `./tests/all.sh`.
- Regresión web con Chromium/Playwright en escritorio y móvil (login,
  hamburguesa, Home, Search, Files, Servers, Config, Status, toasts y
  prioridades), sin errores de consola/red ni overflow horizontal.

## Decisiones abiertas

- Alcance solo `lphant-web` o también limpieza estructural de
  `cli/src/session.rs`.
- Confirmar si se permite unificar `#config-toast` en `#app-toast` y mover los
  módulos de tests a archivos separados.
- Refactor puro sin cambios de comportamiento, o corregir también detalles
  visuales menores detectados (p. ej. tabla de conexión vacía en Status
  desconectado).

No requiere bump de versión, tag ni publicación; los cambios quedarían en
`main` bajo `Unreleased` hasta decisión de release.
