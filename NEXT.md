# NEXT — cola del bucle de cierre (T20–T34)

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


## Post-v0.5.4 — pulido (T29–T31)

### T29 — Métricas BitTorrent reales

- [x] Exponer `uploaded_bytes` real de cada torrent en `bt`, en `status`
  (totales `Downloaded`/`Uploaded` con desglose `EDK`/`BT` y velocidad BT) y
  en el snapshot/web `/api/status`, eliminando los `(BT: 0)` fijos.
- Aceptación: tests de render CLI, snapshot web y JSON con bytes BT reales.

### T30 — Subida eDonkey más completa

- [x] En `handle_upload_peer`, responder también `HashSetRequest` (0x51) con
  `HashSetAnswer` (0x52) y `RequestFileName` (0x58) con
  `FileRequestAnswer` (0x59), manteniendo `FileRequestAnswerNoFile` (0x48)
  para hashes no compartidos.
- Aceptación: peer mock eMule-style recibe nombre y hashset correctos
  (single-chunk count 0; multi-chunk MD4 por parte) sin romper el flujo
  `Hello` → `SetRequestFileID` → `StartUploadRequest` → `RequestParts`.

### T31 — Limpieza final y calidad

- [x] Actualizar `ROADMAP.md` (enlaces/estados obsoletos), READMEs y
  `CHANGELOG.md` a `0.5.5`; ejecutar `cargo clippy --workspace --all-targets`
  y corregir avisos razonables; `./tests/all.sh` completo.
- Aceptación: documentación sin referencias obsoletas de release/estado,
  clippy limpio o justificado, y suite completa en verde.


## Post-v0.5.5 — auditoría de robustez (T32–T34)

### T32 — Robustez de parsers eDonkey y Kad

- [x] Auditar código de producción de `crates/ed2k/src` y `crates/kad/src`
  (`unwrap`/`expect`, índices de slice, longitudes de paquete, asignaciones
  guiadas por red) y añadir tests deterministas de paquetes truncados,
  oversized y aleatorios; corregir cualquier panic, desbordamiento o
  asignación desproporcionada.
- Aceptación: los parsers de wire eDonkey/Kad rechazan entradas
  malformadas de forma segura sin panic ni OOM; tests nuevos y suite verde.

### T33 — Robustez BitTorrent y web

- [x] Auditar `crates/bittorrent/src` (bencode, `.torrent`, tracker, peer
  wire, `PieceManager`) y `crates/web/src/server.rs` (HTTP request parser,
  headers, `Content-Length`, URL decode, cookies/login/control), con límites
  explícitos y tests de entradas malformadas/truncadas.
- Aceptación: entradas hostiles devuelven error/400/404 seguro sin panic,
  asignaciones descontroladas ni bloqueo; tests nuevos y suite verde.

### T34 — CI y cierre

- [x] Añadir `clippy` a `.github/workflows/ci.yml` con
  `cargo clippy --workspace --all-targets -- -D warnings`; ejecutar
  `./tests/all.sh` y clippy completo; actualizar documentación/versión
  `0.5.6` y publicar release si procede.
- Aceptación: CI ejecuta fmt, clippy, tests y release build; documentación y
  versión al día; suite completa en verde.

## Post-0.5.7 — endurecimiento y cierre (T35–T41)

### T35 — Sincronizar estado del roadmap y limitaciones obsoletas

- [x] Actualizar `ROADMAP.md` (M7/M8/M9 a completado y estado actual),
  `engine/README.md` y `analysis/hito1.md`/`analysis/hito2.md` para eliminar
  estados «en curso» y limitaciones ya superadas (velocidades, web, Kad,
  BitTorrent, Mono retirado).
- Aceptación: documentación coherente con `engine/` y `CHANGELOG.md`;
  `./tests/all.sh` verde.

### T36 — `/api/status` JSON completo y compatible

- [x] Ampliar el JSON de `/api/status` sin quitar ni renombrar campos
  existentes: `network` en cada download/upload, `config` (claves/valores),
  estado de búsqueda eDonkey (`query`, `results`, `error`) y Kad (`query`,
  `results`, `error`) con escapado JSON correcto.
- Aceptación: tests HTTP/sesión comprueban los campos nuevos, el escapado y
  que los campos antiguos siguen presentes; `./tests/all.sh` verde.

### T37 — Validación compartida de enlaces ed2k

- [x] Extraer el parser de enlaces `ed2k://|file|...|/` a `lphant-core`
  (p.ej. `lphant_core::ed2k::parse_link`) y reutilizarlo en el CLI y en la
  web; `/addlink` debe validar formato, tamaño y hash de 32 hex antes de
  encolar/reenviar y responder `400` si el enlace es inválido (también en
  primer plano).
- Aceptación: tests unitarios del parser y HTTP de enlaces válidos/inválidos
  (`file` ausente, tamaño no numérico, hash corto) en ambos modos; sin lógica
  duplicada; `./tests/all.sh` verde.

### T38 — Filtro `/D` real en `sources`

- [x] Registrar en `Ed2kService` la fuente activa por transferencia
  (conectada/descargando) y exponerla; hacer que `sources <n> /D` muestre solo
  la(s) fuente(s) activa(s) y `sources <n>` mantenga todas las fuentes.
- Aceptación: test de servicio/mock que distingue fuente activa frente a
  fuente inactiva y test de render del CLI; la fuente activa se limpia al
  terminar, fallar o cancelar; `./tests/all.sh` verde.

### T39 — Ordenación de resultados de búsqueda en la web

- [x] Añadir ordenación por `size` y `availability` con dirección `asc`/`desc`
  a `/search` (parámetros/query y controles visibles), ordenando las copias
  mostradas sin perder la búsqueda ni los resultados; mantener el escapado
  HTML actual.
- Aceptación: tests HTTP comprueban orden por tamaño y disponibilidad en
  ambos sentidos y que los controles están presentes; `./tests/all.sh` verde.

## GATED — requieren supervisión explícita del usuario

### T40 — Release 0.5.8 y publicación

- [x] Revisión humana de los cambios pendientes, subir versión del workspace,
  README y `CHANGELOG.md`, ejecutar `./tests/all.sh`, commit de release, tag
  `v0.5.8` y publicar release/paquete si el usuario lo aprueba.
- Aceptación: aprobación explícita del usuario antes de cualquier bump de
  versión, tag o publicación; el bucle debe detenerse aquí.
- Completado como release local `v0.5.8` (commit + tag) por aprobación
  explícita del usuario; sin push ni publicación en GitHub.

### T41 — Validación manual en red real y navegador

- [ ] Repetir la validación eDonkey/Kad/BitTorrent en red pública, y probar
  la web nueva en navegador real (sesiones, búsqueda, addlink/config, filtros,
  controles y concurrencia), documentando evidencias.
- Aceptación: requiere red pública, puertos y criterio del usuario; el bucle
  no debe ejecutarla.
