# NEXT — cola del bucle de cierre (T20–T28)

Una tarea atómica por iteración. El bucle es `scripts/roadmap-loop.sh` y el
contexto completo está en `ROADMAP-REMAINING.md`.

Criterio global: `cargo fmt --all` y `cargo test --workspace` en `engine/` en
verde. No se tocan las tareas G1–G5 ni `opencode.sh`.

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

- [x] `POST /control` que reenvía comandos al socket del daemon y botones en
  Downloads/BitTorrent; aviso en primer plano.
- Aceptación: test HTTP contra un socket de control mock; sin ciclos entre
  crates.

## T25 — Prioridad de subida y slots

- [x] `SharedFile.priority` (desde `Download.up_priority`); `UploadQueue`
  encola con prioridad y `grant_next` elige la mayor (FIFO en empate).
- Aceptación: test de orden de concesión y compatibilidad con la API actual.

## Post-G4 — endurecimiento (T26–T28)

### T26 — Subida eDonkey con handshake real

- [x] En `handle_upload_peer`, responder `SetRequestFileID` (0x4F) con
  `FileStatus` (0x50) para ficheros compartidos (count 0 = completo) y
  rechazar con `FileRequestAnswerNoFile` los no compartidos, manteniendo
  `StartUploadRequest`/`AcceptUploadRequest`/`RequestParts`.
- Aceptación: peer mock que envía `Hello` → `SetRequestFileID` → espera
  `FileStatus(0x50)` completo → `StartUploadRequest` → `AcceptUploadRequest`
  → `RequestParts` y recibe el fichero por `SendingPart`.

### T27 — `status` desconectado

- [x] Corregir `Session::render_status` para que con el servicio eDonkey
  desconectado muestre `Connected to: Not Connected` y `HighID: False` aunque
  conserve el último `server_name`/`server`.
- Aceptación: test con mock que conecta, identifica el servidor, cierra la
  conexión y comprueba que `status` deja de mostrar el servidor antiguo.

### T28 — Timeout de conexión a peers en workers

- [x] Añadir `Ed2kConfig.peer_connect_timeout` (por defecto 5 s), pasarlo a
  `transfer_worker` y usar `ServerConnection::connect_timeout` al conectar con
  cada fuente.
- Aceptación: test con `peer_connect_timeout` corto y una fuente no
  enrutable/TEST-NET que el worker termina con `TransferEvent::Failed` en
  menos de 2 s sin bloquear el hilo del servidor.
