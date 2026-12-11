# NEXT — cola del bucle de cierre (T20–T25)

Una tarea atómica por iteración. El bucle es `scripts/roadmap-loop.sh` y el
contexto completo está en `ROADMAP-REMAINING.md`.

Criterio global: `cargo fmt --all` y `cargo test --workspace` en `engine/` en
verde. No se tocan las tareas G1–G5.

## T20 — Refresco de fuentes al reintentar

- [x] El worker pide fuentes frescas entre intentos (canal de comandos →
  hilo del servidor → `GetSources`), en lugar de reutilizar solo la lista
  inicial.
- Aceptación: mock donde la primera fuente falla y el servidor entrega una
  segunda fuente en el reintento; descarga completa verificada.

## T21 — Lista de servidores desde el servidor

- [x] `GetServerList` (0x14) + parseo de `ServerList` (0x32); merge por
  `ip:port` en `Session.servers` y persistencia en `server.met` si hay ruta.
- Aceptación: mock que responde una lista; test de merge, deduplicado y
  persistencia.

## T22 — Paridad de tablas del CLI

- [x] Formato ASCII de 3.51 para `files`, `servers` y `uploads` (bordes,
  cabeceras y columnas), manteniendo los mensajes vacíos actuales.
- Aceptación: tests de render y comparación de cabeceras/columnas con el
  oráculo.

## T23 — Diferencial de red login/search

- [x] Mock server local + `server.met` temporal; ejecutar oráculo 3.51 y
  motor Rust, capturar login/búsqueda, comparar búsqueda byte a byte y login
  por tags normalizando campos volátiles.
- Aceptación: `tests/differential.sh` ampliado, reproducible, skip sin Mono.

## T24 — Controles web en modo daemon

- [ ] `POST /control` que reenvía comandos al socket del daemon y botones en
  Downloads/BitTorrent; aviso en primer plano.
- Aceptación: test HTTP contra un socket de control mock; sin ciclos entre
  crates.

## T25 — Prioridad de subida y slots

- [ ] `SharedFile.priority` (desde `Download.up_priority`); `UploadQueue`
  encola con prioridad y `grant_next` elige la mayor (FIFO en empate).
- Aceptación: test de orden de concesión y compatibilidad con la API actual.
