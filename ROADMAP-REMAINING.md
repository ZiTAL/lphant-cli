# Roadmap restante — cierre del port Lphant

Fecha: 2026-12-11
Estado de partida: `main` con 200 tests, differential 3.51 en verde y release
build OK.

Estado actual (2027-01-02): T20–T44, G1–G5, T41a–T41g, T42 y toda la cola
posterior (web, red, API, métricas, doble pila, A4AF, auditoría final y
optimización) están completadas. La cola de optimización `OPT-*` de
`NEXT.md` queda **cerrada y vacía**: `OPT-HASHSET-CACHE`,
`OPT-OPEN-FILES-PREAD`, `OPT-UPLOAD-STATS-DEBOUNCE`, `OPT-MD4-FAST`,
`OPT-WEB-SSE-POLL`, `OPT-WATCH-INOTIFY` y `OPT-FINAL-VERIFY-2` completadas;
también `FIX-DIAG-SPAM` (diagnóstico de arranque de `SharedFolders` congelado
tras la primera pasada y log `shared cache:` sin repeticiones).
Última release: **`v0.5.96`**
publicada en GitHub y desplegada en `opi5` (ARM64), con **625 tests** en
`main`,
`./tests/all.sh`, `fmt` y `clippy -D warnings` verdes;
`status`/`/metrics`/API `/api/v1`, MCP y backups de `opi5` (2 por tipo)
verificados, `config.xml` intacto (`IPFilterEnabled=False`) y `rust/` no
trackeado.

Este documento separa lo que **se puede automatizar ya** (cola del bucle
`scripts/roadmap-loop.sh`) de lo que queda **bloqueado por referencia externa,
red real o decisión de producto**.

## A. Cola automática (el bucle la ejecuta hasta terminarla)

Cada tarea es atómica: una iteración del bucle, tests y commit.

### T20 — [x] Refresco de fuentes al reintentar una descarga

- El worker de transferencia pide fuentes frescas al servicio/servidor entre
  intentos (no reutiliza solo la lista inicial).
- La petición viaja por el canal de comandos y la responde el hilo del
  servidor con `GetSources`.
- Aceptación: mock donde la primera fuente falla y el servidor devuelve una
  segunda fuente en el reintento; la descarga completa y el test lo verifica.

### T21 — [x] Lista de servidores desde el servidor

- Enviar `GetServerList` (0x14) y parsear `ServerList` (0x32).
- Mezclar por `ip:port` en `Session.servers`, sin duplicados, y persistir
  `server.met` si hay ruta configurada.
- Aceptación: mock que responde una lista; el test comprueba merge,
  deduplicado y persistencia.

### T22 — [x] Paridad de tablas del CLI (`files`, `servers`, `uploads`)

- Reproducir el formato de tabla ASCII de 3.51 (bordes, cabeceras, columnas
  de tamaño/progreso/fuentes/velocidad) para las tres listas.
- Mantener mensajes vacíos ya paritarios.
- Aceptación: tests de render con filas conocidas y comparación de las
  cabeceras/columnas con el formato del oráculo.

### T23 — [x] Diferencial de red login/search contra el oráculo

- Mock server local + `server.met` temporal; ejecutar el kernel 3.51 y el
  motor Rust, capturar login y búsqueda.
- Comparar el payload de búsqueda byte a byte y el login por tags,
  normalizando hash de usuario/nombre/versión volátiles.
- Integrar en `tests/differential.sh` con skip si falta Mono.
- Aceptación: script reproducible que falla si cambia el wire.

### T24 — [x] Controles web en modo daemon

- `POST /control` en la web que reenvía un comando al socket del daemon
  (`stop`, `resume`, `cancel`, `bt add/pause/resume/remove`).
- Formularios/botones en Downloads y BitTorrent; en primer plano se muestra
  un aviso de que se use el CLI.
- Aceptación: test HTTP con un socket de control mock que verifica el comando
  reenviado; sin dependencias circulares entre crates.

### T25 — [x] Prioridad de subida y orden de slots

- Prioridad por fichero compartido (`SharedFile.priority`), heredada de
  `Download.up_priority`.
- `UploadQueue` encola con prioridad y `grant_next` elige la mayor prioridad
  (FIFO dentro de la misma).
- Aceptación: test con dos peers/ficheros que comprueba el orden de concesión
  y que la API antigua sigue funcionando.

## B. Bloqueado por referencia/red (no entra en el bucle)

### G1 — Búsqueda por keyword de Kad — [x]

`KADEMLIA2_SEARCH_KEY_REQ` (0x33) implementado con `KadMessage::SearchKey`,
respuesta compartida `KADEMLIA2_SEARCH_RES` (0x3B) con `KadValue::Keyword`,
búsqueda iterativa `KadService::lookup_keywords` y `kad searchkey <key-hex>`.
Formato de valores fijado según el modelo del crate (sin tag lists de
eMule/aMule); la validación contra nodos reales queda en G4.

### G2 — Firewall de Kad — [x]

`KADEMLIA_FIREWALLED_REQ` (0x50), `KADEMLIA_FIREWALLED2_REQ` (0x53) y
`KADEMLIA_FIREWALLED_RES` (0x51) implementados con `kad firewall` y test de
dos nodos. La validación contra red real queda en G4.

### G3 — LowID y callback — [x]

`LOW_ID_LIMIT` (0x01000000) y `LowIdRetryHelper` (hasta tres reintentos tras
un HighID), `IdChange::is_high_id`/`is_low_id` y `Ed2kStatus.high_id`
corregidos; `CallBackRequest` (0x1C, `id:u32 LE`) y `CallBackRequested`
(0x35, `ip:u32 LE + port:u16 LE`) implementados con
`Connection::request_callback` y `Ed2kService::request_callback`. Validado
con servidor mock y reintentos locales; la red real queda en G4.

### G4 — Validación en red real — [x]

Ejecutada el 2026-12-18; evidencia en `analysis/g4-network-validation.md`.
eDonkey (login/búsqueda con `OP_PACKEDPROT` zlib y tags compactos, y descarga
pública real de un EPUB de Project Gutenberg con verificación MD4 y soporte
`CompressedPart`), Kad (bootstrap, firewall, keyword y fuentes con wire real
detectado y portado) y BitTorrent (`.torrent`, magnet real y seeding local
determinista) pasan. El *inbound* BitTorrent público se validó tras abrir el reenvío
TCP/UDP `51500:51502` en el ASUS `192.168.2.1` → `10.8.0.6`: tres nodos
externos de `check-host.net` conectaron a `91.116.161.248:51500` y un peer en
`vf2` descargó el EPUB de dominio público completo (15/15 piezas, SHA-256
verificado) por el puerto público. El modo directo se endureció en `0.5.3`
con timeout TCP y fallback de fuentes vía `GetSources`, y la subida/estado/
workers en `0.5.4`. Validación manual, fuera de CI.
La regresión real sobre `0.5.6` (2026-12-18) completó eDonkey, Kad (bootstrap,
firewall, 100 resultados de keyword y 4 fuentes) y BitTorrent (seeding 100%,
3 nodos externos de `check-host.net`, peer `vf2` 15/15 piezas y 297 paquetes);
destapó y corrigió el fallback de `lookup_keywords` para saltar contactos Kad
inalcanzables (arreglo publicado en `0.5.7`), con test de regresión (268
tests).

### G5 — Retirada de Mono (T14) — [x]

Retirada ejecutada en 0.5.0 por decisión explícita de producto: eliminados host
Mono/C#, CLI `rust/`, scripts build/run, empaquetado Mono y tests/CI
dependientes. `lphant-engine` es el único producto; `tests/all.sh` valida el
workspace sin runtime externo. La validación manual en red real (G4) se
completó después en 0.5.1, se amplió con descarga pública real en 0.5.2, se
endureció el modo directo en 0.5.3 y se cerró con el seeding BitTorrent
entrante público en 0.5.4.

## D. Cola post-G4 — endurecimiento (T26–T28) — [x]

Tareas atómicas completadas en `0.5.4`, sin tocar `opencode.sh`:

- **T26**: subida eDonkey compatible con clientes reales: responder
  `SetRequestFileID` (0x4F) con `FileStatus` (0x50) y aceptar el orden real
  `Hello` → `SetRequestFileID` → `StartUploadRequest` → `RequestParts`.
- **T27**: `status` no debe mostrar el último servidor como conectado cuando
  el servicio eDonkey está caído; `HighID: False` y `Connected to: Not
  Connected` hasta nueva conexión.
- **T28**: `Ed2kConfig.peer_connect_timeout` configurable y aplicado por los
  workers de `--ed2k-server` al conectar con peers, con prueba de fuente
  inalcanzable que no bloquea el worker.

La cola quedó vaciada y el seeding BitTorrent entrante público se validó con
el port-forward TCP `51500` (`192.168.2.1` → `10.8.0.6`) y un peer externo
`vf2`; ver `analysis/g4-network-validation.md`.

## E. Cola post-v0.5.4 — pulido (T29–T31) — [x]

Tareas atómicas completadas en `0.5.5`:

- **T29**: métricas BitTorrent reales (`uploaded_bytes`, totales y velocidad
  BT) en `bt`, `status` y `/api/status`/web.
- **T30**: subida eDonkey con `HashSetRequest`/`HashSetAnswer` y
  `RequestFileName`/`FileRequestAnswer`; `FileRequestAnswerNoFile` para
  hashes no compartidos.
- **T31**: limpieza final de documentación/enlaces, `cargo clippy --workspace
  --all-targets` sin avisos y release `0.5.5`.

## F. Cola post-v0.5.5 — auditoría de robustez (T32–T34) — [x]

Tareas atómicas completadas en `0.5.6`:

- **T32**: parsers eDonkey/Kad endurecidos: tope de blob de tag, validación
  de rangos `SendingPart`, bitfields truncados sin asignación previa, tope de
  `CompressedPart`, clamping de salida Kad y tests aleatorios/truncados.
- **T33**: parsers BitTorrent/web endurecidos: profundidad de bencode,
  overflow de longitud total, tope de respuesta tracker, tope del modelo de
  piezas en memoria, `connect_timeout` BT, request line/headers/body y
  `Content-Length` acotados en la web, 400 ante peticiones inválidas y
  `url_decode` seguro con UTF-8.
- **T34**: CI con `cargo clippy --workspace --all-targets -- -D warnings`,
  `./tests/all.sh`, documentación y release `0.5.6`.

## G. Cola post-0.5.7 — endurecimiento y cierre (T35–T41)

Tareas autónomas (bucle): T35 documentación/estado, T36 `/api/status`
completo, T37 parser de enlaces ed2k compartido, T38 filtro `/D` de `sources`
con fuente activa y T39 ordenación de búsqueda web.

Tareas gated (parada y supervisión): T40 release `0.5.8`/tag/publicación y
T41 validación manual en red real/navegador.

## H. Validación T41 (post-0.5.8)

Tareas autónomas (una por iteración, evidencia en
`analysis/t41-release-validation.md`): T41a eDonkey público, T41b Kad público,
T41c BitTorrent público saliente, T41d web/API automatizada y T41e cierre del
informe.

Tareas gated (detienen el bucle con `SUPERVISION_NEEDED`): T41f comprobación
visual en navegador real, T41g seeding BitTorrent entrante público
(port-forward) y T42 publicación de la siguiente release en GitHub. T42 se
completó el 2026-12-22 con la publicación de `v0.5.9`; T41g se completó el
2026-12-22 y T41f el 2026-12-23 con la firma visual del usuario (ver
`analysis/t41-release-validation.md`). No quedan tareas gated.

## I. Cierre de cambios post-0.5.8 sin release (T43–T44)

Tareas autónomas (bucle, una por iteración): T43 sincronización de
documentación/roadmap con el trabajo web ya en `main` (`Unreleased`) —este
documento, `ROADMAP.md`, `README.md`, `engine/README.md`,
`analysis/web-interface.md` y `CHANGELOG.md` reflejan ya esas capacidades—, y
T44 cobertura de tests y calidad (fmt, clippy y `./tests/all.sh`) de Config,
Server, Files, búsqueda unificada, logo y feedback. No incluyen bump de
versión, tag, push ni publicación; la release local sigue siendo `v0.5.8` y
tras T44 el bucle debe detenerse en T41f con `SUPERVISION_NEEDED`.

## J. Post-0.5.8 — mejoras acumuladas en `main` (incluidas en `v0.5.9`)

Trabajo completado después de T43/T44, bajo `CHANGELOG.md` → `Unreleased` y
publicado como `v0.5.9` el 2026-12-22 (356 tests en el release; 357 tras
`bb9cca5`, 376 en `main` con fixes post-release, y clippy limpio):

- **UI web**: iconos SVG en la navegación (Home/Search/Files/Servers/Config/
  Status/Logout) y Logout en color danger; Home con filtros `All` /
  `eDonkey / Kad` / `Torrent` (alias `network=ed2k`/`kad` al filtro combinado);
  Files sin columnas Uploading/Waiting ni tile Uploading peers; Status/Servers
  sin fila Target inactiva; login con campo username oculto para gestor de
  contraseñas.
- **Config**: 15 claves obsoletas retiradas (WebCache*, RemoteControl*,
  Telnet*, `WebInterfaceUseNew`, `UseSyncSockets`, `SocketsMode`,
  `OSigEnabled`, `BT*SpeedBalance`, `StartNextStoppedFile`, `BTSeedTime`); 41 claves vigentes; orden alfabético por
  pestaña y etiquetas/unidades (`KB/s`, `%`, `hours`, etc.); Runtime movido a
  Status (`eDonkey ID`, `eDonkey Username` editable, `Kad ID`, `Kad IP`);
  `BTListenPort` añadido (51413 por defecto).
- **Persistencia**: `config.xml` por defecto en
  `$XDG_CONFIG_HOME/lphant/config.xml` (`~/.config/lphant/config.xml`), creado
  con defaults si falta, carga sin sobrescribir configs válidas, error claro
  si está corrupto y migración automática (añade `BTListenPort`, elimina
  claves obsoletas).
- **Red/límites**: `MaxDownloadRate`/`MaxUploadRate` en Network; limitación
  real del payload P2P combinado eDonkey/Kad + BitTorrent con reparto justo
  automático, `0` = ilimitado y cambios en caliente.
- **Descargas eDonkey/Kad**: búsqueda global UDP + Kad, fuentes ofuscadas,
  CryptLayer/RC4, `FileSizeHi` 64 bits, coordinador multi-peer (hasta 3
  fuentes/fichero) con chunks verificados y reintentos, reanudación de chunks
  parciales y eventos de progreso/velocidad. Temporales `.part`/`.part.met` en
  `TempFolders[0]` (fallback `<download-dir>/.tmp`), finalización a nombre real
  saneado/sin colisiones en `--download-dir` o `SharedFolders[0]` con limpieza
  de `.part.met`, migración de pares legacy, recuperación de completados en
  temp, registro de `SharedFolders` al arranque y limpieza al cancelar.
- **Web viva**: búsqueda paginada (25/50/100), alta inline, botones de control
  con iconos/confirmación/toast, Uploads activas, Files con bytes subidos,
  Servers con `Load from File` primario, título `eDonkey / Kad` y
  `Export server.met` azul dentro de **eDonkey servers**; Downloads con
  columna **Peers**, auto-refresh cada 5 s sin recargar, anchos fijos y filas
  pares alternas.
- **ConfigDefaults/migración**: `MaxSourcesPerFile=20`,
  `AutoReconnectKad=True`, `MaxConnections=100`,
  `BTMaxConnectionsPerFile=20`, `BTMaxConnectionsTotal=100`,
  `BTSeedRatio=200`; `AutoReconnect`, `TCPPort`, `UDPPort`, `MaxServerFails` y
  `UpdateServerListFromServer` en **eDonkey / Kad**.
- **Pendientes gated**: ninguno. T41f quedó completada el 2026-12-23 con la
  firma visual del usuario; T41g el 2026-12-22 (seeding entrante público en
  `51413`) y T42 con la publicación de `v0.5.9` en GitHub.

## K. Post-0.5.8 — auditoría web automatizada (T41f-auto)

Tarea autónoma previa a T41f: usar Playwright/Chromium con el binario release
y temporales en `/tmp/opencode/t41/browser` para recorrer login/logout,
nav, Home, Search, Files, Servers, Config y Status; capturar escritorio y móvil;
revisar con los skills locales `.opencode/skills/cimientos-de-ui` y
`cimientos-de-ux`; corregir hallazgos concretos con tests y documentar
evidencia en `analysis/t41-release-validation.md`. No marca T41f/T41g/T42 ni
publica; el bucle se detiene después en T41f con `SUPERVISION_NEEDED`
(T41g y T42 se completaron posteriormente).

## L. Pull post-release v0.5.9 (2026-12-22, `d33b108..bb9cca5`)

Commits incorporados con `git pull` y documentados para el siguiente agente:

- `0bfc6a9` — finalización de descargas completadas y aislamiento de
  temporales (`TempFolders[0]`, fallback `<download-dir>/.tmp`, nombre real
  saneado/sin colisiones, limpieza de `.part.met`, migración legacy y registro
  de `SharedFolders`).
- `3169d81` — release `v0.5.9` (tag y publicación en GitHub).
- `d27bc29` — auditoría visual Chromium registrada para T41f en
  `analysis/t41-release-validation.md` (T41f manual sigue pendiente).
- `bb9cca5` — `AutoReconnect=True` por defecto en configs nuevas sin migrar
  configs existentes; Kad mediante `AutoReconnectKad`/`KadID`/`UDPPort`/
  `--kad-port`; sin `UseKadProtocol`.

Estado resultante: `main` sincronizado con `origin/main`, release `v0.5.9`
publicada, T42 completada, 357 tests entonces y pendiente T41f (T41g se
completó después).

## M. Post-v0.5.9 — fixes y refactor (incluidos en `v0.5.10`, 2026-12-23)

Cambios posteriores a `v0.5.9` publicados como `v0.5.10` el 2026-12-23
(378 tests; detalle en `CHANGELOG.md` y `NEXT.md` → Handoff):

- **eDonkey/cola**: deduplicación de `.part.met` por hash al cargar; TTL 60 s
  para repetir Kad y fallback `GetSourcesObfu`→`GetSources` plano; reutilizar
  entrada de cola al descargar desde búsqueda y filtrar fuentes inválidas;
  cooldown exponencial de fuentes (15–240 s); timeout 30 s y conservación de
  bloques parciales en errores transitorios; `RequestPartsI64` (0xA3) y
  `SendingPartI64`/`CompressedPartI64` para >4 GiB; `.part.met` LFS `0xE2` con
  gaps `UINT64`; SourceExchange eMule (0x81/0x82) en descarga y subida;
  `/search-download` sin 502 (retry seriado + socket 30 s).
- **UI/BitTorrent**: menú hamburguesa responsive `<=720px` con panel vertical;
  clamp mínimo de `16384 B/s` en límites `librqbit` para evitar
  `InsufficientCapacity`; T41g validado en `51413`; T41f revisión live
  Chromium/Playwright completada (pendiente firma visual del usuario); CI
  clippy limpio (`fae4787`).
- **`opi5`**: Ubuntu 26.04 finalizado y verificado (6,518,974,464 B, SHA-256
  oficial), GTA y Ultimate Impact completados; quedan 5 descargas antiguas al
  0% sin peer inicial alcanzable. Backup en
  `/home/pi/lphant/backup-20261222-174740`.
- **Próximos pasos**: obtener firma visual T41f; decidir sobre las 5 descargas
  sin fuentes; comprobar CI en GitHub; opcional fix de `shared` fantasma al
  borrar torrents en `SharedFolders`; valorar `v0.5.10` con aprobación.

## N. Refactor técnico (2026-12-23) — completado

Tarea implementada sobre `main` en `788bb92`, sin bump de versión, tag ni
publicación. Detalle y hallazgos en `REFACTOR.md`.

- **Web (`engine/crates/web/src/server.rs`)**: una única base de documento
  para `page_shell`/`render_login`; helpers compartidos `enhanceForm` y
  `enhancePrioritySelect` en `FORM_HELPERS_SCRIPT`; Config usa el toast común
  `#app-toast` y se eliminó `#config-toast`; tablas centralizadas con
  `data_table_class`/`table_wrap`; sin cambios de clases CSS, ids funcionales,
  rutas, API ni aspecto visual.
- **Limpieza estructural**: tests de `server.rs` y `session.rs` movidos a
  `server/tests.rs` y `session/tests.rs`.
- **Validación**: 379 tests, `fmt`, `clippy -D warnings` y `./tests/all.sh`
  verdes; regresión Playwright/Chromium escritorio (`1366×768`, `1920×1080`,
  `1024×768`) y móvil (`390×844`) sin overflow ni errores de página, con
  flujos de login, hamburguesa, `addlink` inválido/válido, Config auto-save,
  carga de `server.met`, prioridad y username de Status.

## O. Post-v0.5.10 — cambios incluidos en `v0.5.11` y `v0.5.12` (2026-12-23)

Commits `75dce63`, `8821647`, `e746962`, `03fa8da`, `f2a8737`, `86240dd`,
documentación `3249680`, fixes web posteriores y los fixes post-`v0.5.11`
(`8c95a5b`, `df9c6ac`, `cd1d00b`, `48e9cb5`, `af5c35a`); publicados en
**`v0.5.11`** y **`v0.5.12`** el 2026-12-23 con tag y release en GitHub +
paquete `lphant-engine-20261223.tar.gz`. Suite actual: **395 tests**, `fmt`,
`clippy -D warnings` y `./tests/all.sh` en verde y CI en verde.

- **eDonkey/temporales**: las descargas directas que fallan antes de la cola
  eliminan `.part`/sidecars recién creados (`75dce63`); al cargar la cola se
  podan `.part` huérfanos/corruptos sin `.part.met`/`.part.met.backup` válido
  conservando pares y backups válidos (`8821647`).
- **Web/auth/Config**: Logout oculto sin `RemotePassword` (`e746962`);
  Advanced+Other fusionadas en **Others**, formulario **Set/Change web
  password** siempre visible en Others (`POST /config/password`, alias
  `/status/password`), hash fuera de filas/API, cierre de sesiones y redirección
  a `/login`; password, confirmación y Save en una fila en escritorio/móvil y
  botón Save azul primario (`03fa8da`, `f2a8737`, `86240dd` + fix posterior).
  **eDonkey Username** (`UserName`) pasa a **Config → eDonkey / Kad** como
  campo editable con auto-save (`POST /config`, validación 1–256 sin control)
  y en **Status → Runtime** queda como texto de solo lectura; `POST
  /status/username` se mantiene como alias legacy.
- **SharedFolders**: cambio de config reconcilia `shared` al instante y
  escaneo limitado cada 2 s sigue ficheros añadidos/movidos/renombrados/
  borrados/editados sin reinicio, preservando prioridades y descargas
  completadas fuera de las carpetas (`03fa8da`).
- **`opi5` verificado (2026-12-23)**: binario ARM64 `0.5.13` desplegado
  (SHA-256 `b522b8a1...`) con `config/password`, Logout oculto sin
  contraseña, `Set/Change web password` con botón Save azul primario,
  **eDonkey Username** editable en Config → eDonkey / Kad y solo lectura en
  Status, `SharedFolders` no bloqueante, torrents persistentes con fastresume,
  iconos/Uploads normalizados, límites BT/eDonkey, diagnóstico de peers y
  pipeline eDonkey; `/status` muestra `v0.5.13`; 0 descargas eDonkey en cola.
  `/home/pi/lphant/src` sincronizado con `engine/` y recompilado en ARM64;
  backup `/home/pi/lphant-engine.bak-0.5.12-prev18`.
- **T41f cerrada (2026-12-23)**: firma visual del usuario; corregido el color
  del botón Save (primario azul), test de regresión, suite/clippy verdes y
  desplegado/verificado en `opi5`. No quedan tareas gated.
- **Post-`v0.5.11` (incluidos en `v0.5.12`)**: `SharedFolders` se escanea/hashea en
  hilo de fondo con caché por ruta+metadata, defer de ficheros grandes en
  crecimiento y skip de sparse/incompletos; evita el bloqueo del socket de
  control mientras un torrent grande descarga en `SharedFolders`. Se añade
  persistencia de torrents (después migrada al almacén JSON+bitfield de
  librqbit con fastresume); iconos unificados torrent/eDonkey/Kad, Speed `Checking…`,
  progreso `Checking XX%` / `Verifying existing files` mientras el torrent
  está `initializing` (polling JS incluido) y tabla Uploads normalizada
  (`Uploaded` / `File size` / `Status` con `Uploading`/`Waiting`/`Seeding`/
  `Checking`/`Paused`/`Error`, mostrando peers `waiting` y todos los torrents).
  Tests de regresión, **390 tests**. Publicado como `v0.5.12`; el fastresume
  se desplegó después en `opi5` el 2026-12-23 22:08 (SHA-256 `83abe411...`;
  backup `/home/pi/lphant-engine.bak-0.5.12-prev16`), migró
  `bittorrent.state`, generó `.bitv` y un reinicio posterior entró directo en
  `live` con ~5.14 GB conservados.
- **Post-`v0.5.12` (incluidos en `v0.5.13`)**: fastresume/persistencia JSON de librqbit
  en `<config-dir>/bittorrent` (migración automática de `bittorrent.state`);
  evita re-verificar el `.iso` sparse en cada arranque. Optimizaciones:
  `peer_limit` desde `BTMaxConnectionsPerFile`/`Total`, `max_request_window=500`,
  diagnóstico de peers BT (`live_peers`/`seeders`/`connecting_peers`/
  `queued_peers`) en API/Home y pipeline eDonkey de 4 bloques con hasta 3
  rangos por `RequestParts`; `MaxSourcesPerFile` aplicado a fuentes/caché.
  Tests **391**. Publicado como `v0.5.13` y desplegado en `opi5` el 2026-12-23
  22:45 (SHA-256 `b522b8a1...`; backup
  `/home/pi/lphant-engine.bak-0.5.12-prev18`).
- **Post-`v0.5.13` (incluidos en `v0.5.14`)**: diagnóstico por peer de
  BitTorrent (`peers` en `/api/status` y tabla **Torrent peers** en Home con
  cliente/estado/fetched/uploaded desde `per_peer_stats_snapshot`); feature
  `http-api-client` de librqbit habilitada; ventana adaptativa RTT/BDP en
  eDonkey (`2 * BDP + 3`, 3–24 bloques, min RTT + tasa deslizante). Tests
  **392**; publicado como `v0.5.15` (corrige el tag `v0.5.14` para incluir el
  pipeline adaptativo) y desplegado en `opi5` (SHA-256 `991f401d...`; backup
  `/home/pi/lphant-engine.bak-0.5.14-prev22`).
  Prueba de `BTMaxConnectionsPerFile` (20 → 50 → 100 → restaurado 20): con 100
  llega a 6–9 peers vivos y ~190 KB/s, pero sin avanzar piezas en 40 s; con 50
  progreso 0; el cuello parece ser disponibilidad de seeders/piezas del
  torrent, no solo el límite de conexiones. Config original restaurada
  (SHA-256 `2cc432013b032206aee8a5292c9e39e959ae310b7d9215ce7d8e05dc08e16a5f`).
- **Post-`v0.5.15` (incluidos en `v0.5.16`)**: caché persistente de hashes de
  `SharedFolders` en `shared_hashes.state` (LPHFSH1) junto a `config.xml`;
  conserva hashes válidos de ficheros grandes diferidos y evita rehashear en
  cada arranque. Publicado como `v0.5.16` y desplegado en `opi5` (393 tests;
  SHA-256 `2f8c4c44...`; backup `/home/pi/lphant-engine.bak-0.5.15-prev25`).
- **Post-`v0.5.16` (incluidos en `v0.5.17`)**: `handle_upload_peer` usa
  `upload_file_to_peer_shared` para mantener `UploadQueue`/`CreditLedger`
  libres durante lecturas de disco y envíos de socket, registrando grants y
  créditos por bloque; tests de contabilidad y de locks disponibles con el
  peer bloqueado en `send()`. Publicado como `v0.5.17` y desplegado en `opi5`
  (395 tests; SHA-256 `694f53aa...`; backup
  `/home/pi/lphant-engine.bak-0.5.16-prev26`).
- **Pendiente**: `v0.5.17` publicada; no quedan descargas eDonkey en cola. El
  torrent de GTA queda persistido en `/home/pi/.config/lphant/bittorrent/` y
  el `.iso` sparse de 206 GB en `opi5` (no borrar sin confirmación).
- **Próxima sesión (2026-12-24)**: partir de `6600a23` (CI verde) y `opi5` en
  `0.5.17`. Orden sugerido: (1) Kad/fuentes muertas aMule
  (`DeadSourceList`/`PartFile.cpp`, TTL/límites/reintentos); (2) cola/pipeline
  de subida eDonkey (`MAX_BLOCK_REQUESTS=256`, fairness entre peers);
  (3) diagnóstico trackers/DHT de BitTorrent y seguimiento del torrent GTA.
  No tocar config/`.iso`/estado del torrent sin confirmación; `v0.5.18` solo
  con aprobación explícita.

## P. Post-v0.5.17 — fuentes muertas eDonkey/Kad (2026-12-24) — [x]

Trabajo local sobre `main` (sin tag ni release; `v0.5.18` solo con aprobación):

- Nuevo módulo `engine/crates/ed2k/src/dead_sources.rs` con `DeadSourceList`
  por fichero: TTL transitorio 60 s→1 h exponencial, TTL duro 30 min, tope de
  1.000 entradas por fichero, purga perezosa y limpieza al éxito.
- Integración en `service.rs`: filtrado de fuentes muertas en cola inicial,
  caché de servidor/Kad (cap `MaxSourcesPerFile`), SourceExchange y reintentos;
  fracaso deja la fuente muerta y fuera de `known_sources`; si todas están en
  cuarentena el servicio devuelve 0 y el CLI espera al menos 30 s o al
  siguiente vencimiento (`source_health`, `dead_source_count`,
  `next_source_retry`).
- Tests: **403** en total; `cargo fmt --all`, `cargo test --workspace`,
  `./tests/all.sh` y `clippy -D warnings` (con
  `--config 'build.rustc="/usr/bin/rustc"'`) en verde.
- Siguiente candidato: cola/pipeline de subida eDonkey o diagnóstico de
  trackers/DHT BT.

## Q. Post-v0.5.17 — cola de subida eDonkey por peer (2026-12-24) — [x]

Trabajo local sobre `main` (sin tag ni release; `v0.5.18` solo con aprobación):

- Nuevo `UploadFairQueue` en `engine/crates/ed2k/src/upload.rs`: bloques
  `UploadBlock` de hasta `BLOCK_SIZE`, tope `MAX_BLOCK_REQUESTS=256` por peer
  (pendientes + en vuelo), validación de rangos antes de mutar, reparto
  round-robin saltando peers con bloque en vuelo, cancelación por peer y API
  de diagnóstico (`pending`, `pending_total`, `in_flight`, `is_empty`).
- `uploader.rs`: `upload_block_to_peer_shared` envía un bloque por vez,
  registrando grant/crédito bajo locks breves tras el `send` y usando
  `SendingPartI64` por encima de 4 GiB.
- `service.rs`: `handle_upload_peer` encola cada `RequestParts`/`I64`, alterna
  envío de un bloque con sondeo de control (timeout corto de 5 ms mientras hay
  cola; 30 s en idle), atiende `CancelTransfer`/SourceExchange entre bloques y
  libera la cola y el slot al cerrar. `has_upload_activity` incluye la cola
  justa.
- Tests: **414** en total (+11: cola justa, límite/cancelación, dos peers
  concurrentes, varias `RequestParts`, `I64` >4 GiB y peer bloqueado sin
  retener locks); `cargo fmt --all`, `cargo test --workspace`, `./tests/all.sh`
  y `clippy -D warnings` (con
  `--config 'build.rustc="/usr/bin/rustc"'`) en verde.
- Siguiente candidato: diagnóstico de trackers/DHT BitTorrent o publicar
  `v0.5.18` con aprobación explícita.

## R. Release v0.5.18 (2026-12-24) — [x]

- Bump a `0.5.18` (`engine/Cargo.toml`, `Cargo.lock`); **414 tests**;
  `cargo fmt --all`, `cargo test --workspace`, `./tests/all.sh` y
  `clippy -D warnings` con `/usr/bin/rustc` verdes.
- Paquete `lphant-engine-20261224.tar.gz` (SHA-256
  `9ecddef0ee742cccba1270e69b45b1cfc9ac4969586d0cbd0b446a103fa46d49`);
  release `v0.5.18` publicada en GitHub (commit `4bb3403`, tag anotado).
- `opi5` (ARM64): binario `0.5.18` instalado (SHA-256
  `f92c38da9f7a248340f8949ddc38bf4b1c27e4795293aeb5c84eef980203896d`,
  backup `/home/pi/lphant-engine.bak-0.5.17-prev27`), `lphant.service`
  activo, web 302 (login), `/home/pi/lphant/src` sincronizado y recompilado;
  `config.xml` intacto (SHA-256 `2cc432...`).
- CI del push de release: run `51554850144` en verde tras rerun; se corrigió
  el aislamiento de directorios temporales en `session/tests.rs` (colisión
  entre `unique_path("queue")` y el test de restauración de cola), sin cambio
  de binario.
- Siguiente candidato: diagnóstico de trackers/DHT de BitTorrent y
  seguimiento del torrent GTA.

## S. Post-v0.5.18 — híbrido real eDonkey + BitTorrent (2026-12-24) — [x]

Trabajo local sobre `main` (sin tag ni release; `v0.5.19` solo con aprobación):

- Nuevo crate `engine/crates/hybrid`: `HybridSpec` valida torrent v1 de un
  solo fichero contra elink (tamaño y nombre normalizado); `HybridFile`
  mantiene un `.part` compartido, rangos recibidos/reclamados y verifica
  chunks MD4 eDonkey y piezas SHA-1 BitTorrent sobre los mismos bytes, con
  aborto por mismatch y estado persistente `.hybrid.state`.
- `engine/crates/ed2k`: trait `SharedDownload`/`SharedBlockStore` y
  `BlockStore` en `lphant-core`; `Ed2kService::download_hybrid*` permite que
  el worker eDonkey escriba/verifique a través del fichero híbrido y
  sincronice gaps desde el progreso BT.
- Worker BitTorrent propio en `hybrid` (tracker HTTP + peers iniciales +
  mensajes `peer`/`tracker` de `lphant-bittorrent`); `TorrentInfo` expone
  `info_hash` y `single_file`; `BtSession::torrent_bytes` permite extraer
  metadatos antes de retirar el torrent de librqbit.
- `Session`: `attach <n> <elink>` funcional (saca el torrent de librqbit,
  crea el híbrido y arranca ambos lados), `detachelink` deja eDonkey,
  `stbt`/`resubt` y `sted`/`resued` pausan/reanudan por red, finalización y
  share eDonkey, restauración desde `.hybrid.state` y `.part.met` tras
  reinicio, y progreso en la cola normal de ficheros.
- Tests: **434** en total (+20 en `main`; ampliación en la sección T).
  `cargo fmt --all`, `cargo test --workspace`, `./tests/all.sh` y
  `clippy -D warnings` con `/usr/bin/rustc` en verde.
- Limitaciones MVP: híbrido manual de un solo fichero v1; magnet resuelto por
  librqbit; torrents normales siguen en librqbit.

## T. Post-v0.5.18 — ampliación BitTorrent del híbrido (2026-12-24) — [x]

- Trackers UDP BEP 15 (`announce_udp`/`announce_tracker_with_timeout`) y
  parseo/deduplicado de `announce-list` en `TorrentInfo`/`HybridSpec`/sidecar.
- Lookup DHT mediante `BtSession::dht_lookup_peers` y proveedor inyectable en
  `HybridBtConfig`; `attach` pendiente para metadatos aún no resueltos.
- Seeding híbrido con listener TCP propio en el worker: `Bitfield`,
  `Interested`/`Unchoke`, `Request`/`Piece` desde el `.part` verificado,
  anuncio del puerto real y evento `Completed`; `Session` mantiene la entrada
  finalizada sembrando hasta `detachelink`, parada o cierre.
- Tests: **434** en total (+8: 3 UDP tracker, 1 DHT lookup, 2 worker
  DHT/seeding, 2 CLI pending/detach), `fmt`/`tests`/`all.sh`/`clippy -D
  warnings` y CI en verde; sin tag/release `v0.5.19` ni cambios en `opi5`.
- Limitación: el listener de seeding del híbrido usa puerto efímero por
  defecto (configurable en `HybridBtConfig`); para seeding entrante público
  haría falta forward/configuración en `opi5` con aprobación.

## U. Post-v0.5.18 — matcher cruzado eDonkey/Kad ↔ BitTorrent (2026-12-24) — [x]

Trabajo local sobre `main` (sin tag ni release; `v0.5.19` solo con aprobación):

- Nuevo módulo `lphant-hybrid::matching`: normalización de nombres
  (espacios/case/tokens canónicos), puntuación `High` (nombre canónico igual) y
  `Medium` (solapamiento/containment de tokens), requisito de tamaño exacto
  `> 0`, rechazo del resto y formateo de enlaces ed2k con hash mayúscula.
  `HybridSpec` alinea su validación de nombre con `match_confidence`.
- `Session` guarda `MatchCandidate` (fuente, nombre, tamaño, confianza, hash,
  torrent id/ruta local, elink, adjuntable y nota) y lo refleja en
  `WebState::match_*`. Flujo CLI `match-torrent <torrent_id> [query]`
  (búsqueda eDonkey + Kad y filtro nombre/tamaño), `match-torrent
  ed2k|kad <index> [--torrent <path>]` (torrents gestionados + `.torrent`
  local opcional) y `match-attach [torrent_id] <candidate_index>` (adjunta solo
  con acción explícita mediante el flujo híbrido existente). Los torrents
  multi-fichero se listan como no adjuntables; nunca se auto-adjunta nada.
- Web: **Find torrent** por resultado eDonkey/Kad, **Find eDonkey** por fila
  BitTorrent y tabla **Cross-network matches** con **Attach**, confianza/nota/
  enlace, recarga de primer plano mientras el REPL drena la cola y reenvío por
  el socket de control en modo daemon. Tests de render, POST en primer plano,
  daemon y errores.
- Tests: **447** en total (+13: 4 matching/elink, 5 sesión/CLI, 4 web);
  `cargo fmt --all`, `cargo test --workspace`, `./tests/all.sh`, `clippy -D
  warnings` con `/usr/bin/rustc` y CI en verde. Sin tag/release `v0.5.19` ni
  cambios en `opi5`.

## V. Post-v0.5.18 — diagnóstico de trackers/DHT BitTorrent (2026-12-24) — [x]

Trabajo local sobre `main` (sin tag ni release; `v0.5.19` solo con aprobación):

- `lphant-bittorrent`: stats de DHT de librqbit (`BtSession::dht_stats`),
  trackers configurados por torrent (URLs saneadas sin userinfo/query para no
  exponer passkeys) y `probe_trackers(id, timeout)` con announce manual en
  paralelo (HTTP/UDP, tope 32 trackers y timeout corto) que devuelve
  ok/error/latencia/intervalo/seeders/leechers/peers; nada se sondea en
  snapshots/GET ni se persiste.
- CLI: `bt dht`, `bt trackers <id>` y `bt probe <id>`; caché por torrent con
  timestamp y limpieza al hacer `bt remove`.
- Web/API: tarjeta **BitTorrent diagnostics** en Home/BitTorrent con resumen
  DHT, tabla de trackers y botón **Check trackers** (`POST /bt-probe`, cola en
  primer plano con recarga y socket de control en daemon); `/api/status` añade
  `bt_dht`, `bt_trackers_enabled` y `bt_trackers` manteniendo intacto el array
  `bittorrent`.
- Tests: **455** en total (+8: 2 bittorrent, 2 CLI/sesión, 4 web);
  `cargo fmt --all`, `cargo test --workspace`, `./tests/all.sh`, `clippy -D
  warnings` con `/usr/bin/rustc` y CI en verde (run `51583453462`).
- Release `v0.5.19` publicada en GitHub (commit `456bdb8`, tag anotado
  `v0.5.19`, paquete `lphant-engine-20261224.tar.gz`, SHA-256
  `4f91041393336ae7e0f296d12e4a1c6513443b052f08e41d667c3965130c55e4`) y
  desplegada en `opi5` (ARM64, binario SHA-256
  `9031e5145de096ece4cfcaac7b2a73569c8cb95f3f8f285fcfc953cf6677fb0e`,
  backup `/home/pi/lphant-engine.bak-0.5.18-prev28`): `lphant.service` activo,
  `lphant-engine --version` 0.5.19, web 302 `/login`, `config.xml` intacto
  (`2cc432...5e16a5f`). Torrent GTA `live` al `35.9%`
  (`74,011,836,416 / 206,358,904,832` bytes) tras el reinicio, descarga
  reanudada (~32,429 B/s), DHT habilitado (`[::]:33355`, `ipv4_nodes=1194`,
  `ipv6_nodes=0`, `outstanding=174`) y `bt trackers 0` sin trackers
  configurados (usa DHT). Sin cambios en config/torrent/ISO/`opencode.sh`.
- Release `v0.5.20` publicada en GitHub (commit `dad73c5`, tag anotado
  `v0.5.20`, paquete `lphant-engine-20261224.tar.gz`, SHA-256
  `485fce6868f66e68ef6e68787da5eabc44f47c53948fd8be67abfb300c81cee0`) y
  desplegada en `opi5` (ARM64, binario SHA-256
  `350e2a085f82eecc4ae6422d5bc04d91c378011990a8f8ca34a3bea7ab55abf1`,
  backup `/home/pi/lphant-engine.bak-0.5.19-prev29`): `lphant.service` activo,
  `lphant-engine --version` 0.5.20, web 302 `/login`, `config.xml` intacto
  (`2cc432...5e16a5f`). Torrent GTA `live` al `39.4%`
  (`81,385,422,848 / 206,358,904,832` bytes) tras el reinicio; DHT habilitado
  (`[::]:33355`, `ipv4_nodes=1194`, `ipv6_nodes=0`, `outstanding=183`) y
  `bt trackers 0` sin trackers configurados (usa DHT). Sin cambios en
  config/torrent/ISO/`opencode.sh`. CI de release en verde (run `51593393274`).

## W. Post-v0.5.20 — pulido UI/UX del resto de la web (2026-12-24) — [x]

- Auditoría Cimientos UI/UX de Downloads/Home, Search, Files, Servers, Config,
  Status y Login: badges neutros para metadatos/desconectado, estados vacíos
  accionables (descargas, uploads, búsqueda, ficheros compartidos, config),
  tablas de ficheros y servidores con anchos/overflow seguros, filas de
  acciones de servidor con wrap, carpetas compartidas en flex-wrap y error de
  login asociado al campo (`aria-invalid`/`aria-describedby`). Search incluye
  un paso siguiente concreto en el estado vacío.
- Mantiene intactas rutas legacy, nombres de campos y flujos existentes;
  tests web actualizados (**455** tests en total).
- Release `v0.5.21` publicada en GitHub (commit `9c6d2cb`, tag anotado
  `v0.5.21`, paquete `lphant-engine-20261224.tar.gz`, SHA-256
  `020792fc0bd35a207a5c7250cbabf9fbb44b264ff3c446d6e030972fc46900f7`, CI
  verde run `51625888985`) y desplegada en `opi5` (ARM64, binario SHA-256
  `81bc3a7d54bf90c170f7376d612d88407925a6d1dcca2d945593ac33fdd21a55`,
  backup `/home/pi/lphant-engine.bak-0.5.20-prev30`): `lphant.service` activo,
  `lphant-engine --version` 0.5.21, web 302 `/login`, `config.xml` intacto
  (`2cc432...5e16a5f`), torrent GTA `live` al `59.4%`
  (`122,506,379,264 / 206,358,904,832` bytes), DHT habilitado (`[::]:33355`,
  `ipv4_nodes=1245`, `ipv6_nodes=0`) y `bt trackers 0` sin trackers
  configurados (usa DHT). Sin cambios en config/torrent/ISO/`opencode.sh`.
  `cargo fmt --all --check`, `cargo test --workspace`, `./tests/all.sh` y
  `clippy -D warnings` con `/usr/bin/rustc` en verde.
- Validación UI posterior con Playwright 1.62.1 + Chromium (`/usr/bin/chromium`)
  sobre el binario release `0.5.21` en instancia local temporal: 28/28 checks
  OK en escritorio `1366×768` y móvil `390×844` (login con error asociado por
  `aria-invalid`/`aria-describedby` y borde `danger`, login válido, Home/Files/
  Servers/Config/Status sin overflow horizontal, estados vacíos esperados y
  guía concreta en búsqueda vacía, sin errores de consola). Seguimiento de
  solo lectura en `opi5`: torrent GTA `live` al `59.7%`
  (`123,215,216,640 / 206,358,904,832` bytes, `uploaded=46,628,864`), DHT
  habilitado (`[::]:33355`, `ipv4_nodes=1248`, `outstanding=0`) y web 302
  `/login`.

## X. Post-v0.5.21 — puerto de seeding híbrido configurable (2026-12-25) — [x]

Trabajo local sobre `main` (incluido después en `v0.5.22`):

- Nueva clave de config `HybridListenPort` (`ushort`, `0` = efímero, 42 claves
  por defecto), migrada a configs existentes junto a `BTListenPort`; flag CLI
  `--hybrid-port PORT` (0 = efímero), reenviado por `--daemon`; resolución
  CLI > config en `Session::start_services` y paso a
  `HybridBtConfig::listen_port` en `start_hybrid_transfer`.
- Web Config: clave agrupada en la pestaña **BitTorrent** como **Hybrid
  Seeding Listen Port**, con controles numéricos 0–65535; catálogo de 42
  claves actualizado.
- Diagnóstico de bind: `BtHybridWorker::listen_error()` expone el fallo de
  bind sin cancelar descargas salientes; `attach`/`match-attach` muestran
  `hybrid bt listener: <addr>` o `hybrid bt listener disabled: <error>`.
- Tests: **457** en total (+2: bind en puerto fijo y conflicto ocupado en
  `hybrid/bt`; resolución CLI/config, migración a 42 claves y diagnóstico en
  `attach`). `cargo fmt --all --check`, `cargo test --workspace`,
  `./tests/all.sh` y `clippy -D warnings` con `/usr/bin/rustc` en verde.
- Publicado y desplegado en `v0.5.22` (sección AB); el arranque migró
  `config.xml` a 42 claves añadiendo `HybridListenPort=0`.

## Y. Post-v0.5.21 — diagnóstico web/API del listener de seeding híbrido (2026-12-25) — [x]

- `lphant-web::HybridListenerRow` y `WebState.hybrid_listeners` (`name`,
  `address`, `error`); `Session::web_snapshot` los calcula desde los workers
  híbridos activos y `copy_snapshot` los refresca.
- Home/BitTorrent: la tarjeta **BitTorrent diagnostics** incluye la tabla
  **Hybrid seeding listeners** con badges `Listening`/`Bind error`/`Disabled`
  y errores saneados, incluso sin DHT/trackers configurados.
- `/api/status` añade `hybrid_listeners` (array JSON con `name`/`address`/
  `error`), manteniendo intactos `bittorrent` y el resto de campos.
- Tests: **458** en total (+1 test web de render/JSON; aserciones de snapshot
  en el test de attach híbrido). `cargo fmt --all --check`,
  `cargo test --workspace`, `./tests/all.sh` y `clippy -D warnings` con
  `/usr/bin/rustc` en verde.
- Publicado y desplegado en `v0.5.22` (sección AB).

## Z. Seguimiento torrent GTA hasta 100% (2026-12-25) — [x]

- Monitorización solo lectura del torrent GTA en `opi5`: completado el
  2026-12-25 a las 03:51:31 CET con `206,358,904,832 / 206,358,904,832` bytes
  (**100.0%**), fichero `/home/pi/lphant/downloads/Grand Theft Auto VI.iso` de
  `206,358,904,832` bytes, `uploaded=604,307,456` creciendo y subida
  `~32 KB/s` en seeding; `lphant.service` activo, web 302 `/login`.
- `config.xml` intacto (`2cc432...5e16a5f`), sin tocar config/torrent/ISO ni
  `opencode.sh`.

## AA. Post-v0.5.21 — Home simplificada y cross-network automática (2026-12-25) — [x]

- Home rediseñada: solo **Añadir** (formularios en desplegables `<details>`
  cerrados), **Downloads** y **Uploads**; cada fila (descarga, torrent,
  upload) tiene botón **Detalles** (`aria-expanded`/`aria-controls`) que
  despliega debajo la información adicional: bytes exactos, error/fuentes/
  reintentos, peers, DHT/trackers, listener híbrido y candidatos cruzados;
  `Esc` cierra, se mantiene un panel abierto y se conserva tras refresco.
- Diagnostics de torrent disponibles por elemento (DHT, trackers, sonda
  manual **Check trackers**, **Buscar coincidencias**) y se eliminan las
  tarjetas permanentes **Cross-network matches**, **BitTorrent diagnostics** y
  **Torrent peers** de Home.
- Cross-network automática: `Ed2kSearchHandle` en `lphant-ed2k`; sesiones con
  web lanzan búsqueda de fondo al resolver metadatos de torrents de un
  fichero (eDonkey + UDP global + Kad keyword), con reintentos 30 s (máx. 3),
  sin bloquear REPL/web; los resultados de búsquedas explícitas se cruzan
  localmente sin nueva consulta; torrents multi-fichero se marcan `skipped`.
  Estado por torrent en `WebState.auto_matches`/`/api/status` y `Attach`
  manual con `match-attach <torrent_id> <index>` (candidatos del torrent).
- Tests: **463** en total (+5: 2 web de detalles/POST y 3 de sesión con mock
  TCP eDonkey, adjunto por torrent y multi-fichero); `cargo fmt --all
  --check`, `cargo test --workspace`, `./tests/all.sh` y `clippy -D warnings`
  con `/usr/bin/rustc` en verde. Playwright/Chromium sobre release local:
  21/21 checks en escritorio `1366×768` y móvil `390×844` (drawers cerrados,
  detalles ocultos/abrir/cerrar, `aria-expanded`, `Esc`, secciones de detalle,
  sin overflow horizontal ni errores de consola).
- Release `v0.5.22` publicada en GitHub y desplegada en `opi5` (el arranque
  migra `config.xml` a 42 claves con `HybridListenPort=0`).

## AB. Release v0.5.22 (2026-12-25) — [x]

- Bump a `0.5.22` (`engine/Cargo.toml`, `Cargo.lock`), **463 tests**;
  `./tests/all.sh`, `fmt`, `cargo test --workspace` y `clippy -D warnings` con
  `/usr/bin/rustc` verdes.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `e81f8965d26a51eec88fbe1424a8476217242466b8b5c3c0a500c45557054542`);
  release `v0.5.22` publicada en GitHub (commit `6c6195c`, tag anotado) y CI
  verde run `51785277837`.
- `opi5` (ARM64): binario `0.5.22` instalado (SHA-256
  `99436c1de9b5c9a0c465193b270208e3e907a5f49f33e9917c59dfd73bffd802`,
  backup `/home/pi/lphant-engine.bak-0.5.21-prev31`), `/home/pi/lphant/src`
  sincronizado y recompilado; `lphant.service` activo, web 302 `/login`;
  `config.xml` migrado de 41 a 42 claves añadiendo solo `HybridListenPort=0`
  (SHA-256 `557aa5237507d00aebce42b7bd9211d0b03d0f434a8bd30414c4917f814d7cbe`,
  backup `config.xml.bak-0.5.21-prev31`). Torrent GTA completo en seeding.
- Incluye: puerto de seeding híbrido configurable (`HybridListenPort` /
  `--hybrid-port`, 42 claves), diagnóstico web/API del listener híbrido
  (`hybrid_listeners`), Home simplificada con **Detalles** por elemento y
  cross-network automática (`auto_matches`, Attach manual).

## AC. Release v0.5.23 (2026-12-25) — [x]

- Botón de detalles movido a icono de info en la primera columna **Info** de
  cada fila de Downloads/Uploads (44×44, `aria-label="Ver detalles de <name>"`,
  `title="Detalles"`, SVG info, `aria-controls`/`aria-expanded`), panel debajo
  de la fila con `scrollIntoView({behavior:'smooth'|'auto', block:'nearest'})`
  respetando `prefers-reduced-motion`; se mantienen `Esc`, panel único y
  persistencia de detalle abierto.
- Bump a `0.5.23`; **463 tests**; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  31/31 checks en `1366×768`/`390×844` (Info primera columna, icono/aria/title,
  scroll suave y panel visible, toggle/Esc, sin overflow ni errores de
  consola).
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `e3f98780613cb218cb0c7605c95117917aac9684b76632100a78745c9d4b125c`);
  release `v0.5.23` publicada en GitHub (commit `d7512a3`, tag anotado) y CI
  verde run `51787030917`.
- `opi5` (ARM64) actualizado a `0.5.23` (SHA-256
  `ec8bf6938d20decd6f351e17a55d8ec7e3728b5ceed0672bbb49684150c083f0`,
  backup `/home/pi/lphant-engine.bak-0.5.22-prev32`): `lphant.service` activo,
  web 302 `/login`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.22-prev32`), torrent GTA 100% en seeding.

## AD. Release v0.5.24 (2026-12-25) — [x]

- Home responsive sin scroll horizontal: tablas principales fluidas
  (`min-width:0`, `table-layout:fixed`) y tarjetas apiladas con `data-label`
  en `≤1024px`; `.detail-panel`/`.table-wrap` con `min-width:0`/`max-width:100%`.
- Detalles sin tablas anchas: peers, trackers y matches en
  `detail-list`/`detail-item` con grids compactos y
  `overflow-wrap:anywhere;word-break:break-word`; `detail-row[hidden]` con
  `display:none!important` (corregido override responsive en móvil).
- Bump a `0.5.24`; **463 tests**; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` con `/usr/bin/rustc` verdes; Playwright 37/37 checks en
  `1366×768`/`390×844` (sin overflow de página ni interno con URL larga,
  cards apiladas, info/scroll, toggle/Esc, sin errores de consola).
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `e44c3eb7c100c5dbdda7ce683b58ae4179f424e27c30a3459a866bed89397be3`);
  release `v0.5.24` publicada en GitHub (commit `9d61cc5`, tag anotado), CI
  verde run `51788658657`.
- `opi5` (ARM64) actualizado a `0.5.24` (SHA-256
  `18483af0ba57a577b01d15848adeb209f7a3702fd85a8549de945d9a68759c4a`,
  backup `/home/pi/lphant-engine.bak-0.5.23-prev33`): `lphant.service` activo,
  web 302 `/login`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.23-prev33`), torrent GTA 100% en seeding.

## AE. Release v0.5.25 (2026-12-25) — [x]

- Home: formulario único **Añadir por enlace** (`POST /add-link`) para
  eDonkey, magnet y URLs HTTP(S) `.torrent`, más **Subir archivo .torrent**
  (`POST /bt-upload`, cuerpo binario hasta 8 MiB, validación
  `TorrentInfo::parse`, staging temporal y `bt add <path>`); JS `enhanceForm`
  con feedback y redirección a `/`; se mantienen rutas legacy `/addlink` y
  `/control`.
- Bump a `0.5.25`; **465 tests** (+2 de rutas); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright 39/39 checks
  escritorio/móvil (formulario unificado, subida real `.torrent`, alta por
  enlace, sin overflow ni errores de consola).
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `d1a71f56ae6baacf63b221f87069643f61e78f62e8b007beb4bb6fc4564faf82`);
  release `v0.5.25` publicada en GitHub (commit `af6c7dd`, tag anotado), CI
  verde run `51793647663`.
- `opi5` (ARM64) actualizado a `0.5.25` (SHA-256
  `a0819ab55940c5272fc05a228e06097731b53850fee51bb21d8ff35fcca003ed`,
  backup `/home/pi/lphant-engine.bak-0.5.24-prev34`): `lphant.service` activo,
  web 302 `/login`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.24-prev34`), torrent GTA 100% en seeding.

## AF. Release v0.5.26 (2026-12-25) — [x]

- i18n web completa (`engine/crates/web/src/i18n.rs`): inglés por defecto y
  catálogos `es-ES`, `eu-ES`, `fr-FR` con fallback a inglés; `Language` en
  Config muestra English/Español/Euskara/Français y recarga al guardar;
  `localize_html` traduce nodos de texto y `aria-label`/`title`/`placeholder`/
  `data-label`, ajusta `<html lang>` e inyecta `window.LPHANT_I18N`/`window.tr`
  para scripts; dinámicos (paginación, errores, controles, DHT, edades,
  títulos de peers) traducidos explícitamente.
- Bump a `0.5.26`; **469 tests** (+4 i18n); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright Home 39/39 e
  i18n 26/26 checks (cambio ES/EU/FR/EN desde Config, diccionario JS, sin
  overflow horizontal ni errores de consola).
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `ca57a472c383ba8e756f73c0d226b724e28349b0bd0d7d287c10a27d5a3d5738`);
  release `v0.5.26` publicada en GitHub (commit `1337273`, tag anotado), CI
  verde run `51803228199`.
- `opi5` (ARM64) actualizado a `0.5.26` (SHA-256
  `781365709d4d2b32b7415f23b3f2cb9ca4a7e79f5e244946f1ce281b51c8bc5a`,
  backup `/home/pi/lphant-engine.bak-0.5.25-prev35`): `lphant.service` activo,
  web 302 `/login`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`, `Language=en-US`),
  backup `config.xml.bak-0.5.25-prev35`; torrent GTA 100% en seeding.

## AG. Release v0.5.27 (2026-12-25) — [x]

- Files → Shared files: `uploaded` suma eDonkey (`uploaded_for_file`) +
  BitTorrent por fichero emparejado por tamaño exacto y basename normalizado
  contra `TorrentInfo.files` (soporta multi-fichero como el ISO GTA); tooltip
  con desglose `edk_uploaded` / `bt_uploaded`.
- Persistencia BitTorrent: sidecar
  `<bt persistence dir>/uploaded.stats` (`info_hash cumulative last_raw`,
  escritura atómica) cargado en `start_services`, actualizado en
  `tick`/`handle` y guardado con throttle; maneja resets de contador de
  librqbit tras reinicio sin perder el acumulado.
- Bump a `0.5.27`; **472 tests** (+3); `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` con `/usr/bin/rustc` verdes.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `236fce375c5d5260170fdb44520c1e6c705135ced5868c7e9d8415699430accd`);
  release `v0.5.27` publicada en GitHub (commit `8cbf174`, tag anotado), CI
  verde run `51808415333`.
- `opi5` (ARM64) actualizado a `0.5.27` (SHA-256
  `4ce7229c3e67a88ec0c106164a9558f66776b3c69c239afb33a400ccc53aba37`,
  backup `/home/pi/lphant-engine.bak-0.5.26-prev36`): `lphant.service` activo,
  web 302 `/login`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.26-prev36`), torrent GTA 100% en seeding
  (`uploaded=0` recién reiniciado; el sidecar se crea al reanudar subida).

## AH. Release v0.5.28 (2026-12-25) — [x]

- Home: eliminados los dos `<details class="add-drawer">` de **Add** (y su
  tarjeta) y sustituidos por `.quick-add` con los formularios de enlace y
  subida `.torrent` siempre visibles; botones **Add** / **Upload**, etiquetas
  `sr-only`, mismos IDs/endpoints/toasts/i18n. CSS compacto responsive.
- Bump a `0.5.28`; **472 tests**; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` con `/usr/bin/rustc` verdes; Playwright Home 39/39 + i18n 26/26.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `41824b1d185cd721508c214cad0db8e28e9ca0a885845cf1e0baa11c0b7e303e`);
  release `v0.5.28` publicada en GitHub (commit `9a26a2c`, tag anotado), CI
  verde run `51832066568`.
- `opi5` (ARM64) actualizado a `0.5.28` (SHA-256
  `6b80e8a184d93739458d1c106d0e5e967a005403c9759a295d63fe43c081038a`,
  backup `/home/pi/lphant-engine.bak-0.5.27-prev37`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.27-prev37`), torrent GTA 100% en seeding.

## AI. Release v0.5.29 (2026-12-25) — [x]

- Search: quitados el párrafo de ayuda, el `placeholder="ubuntu"` y el botón
  **Apply** de **Results per page**; el `<select>` envía el formulario GET a
  `/search` automáticamente al cambiar de valor conservando `sort`/`dir`.
  Retiradas las entradas i18n sin uso y actualizados los tests de render.
- Bump a `0.5.29`; **472 tests**; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` con `/usr/bin/rustc` verdes; Playwright Search escritorio/móvil OK.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `1ae2b7603bc081d52b4d4a2801e74b7ccb52c854b1cb76562adb77352c82ce5b`);
  release `v0.5.29` publicada en GitHub (commit `aa893b0`, tag anotado), CI
  verde run `51833654064`.
- `opi5` (ARM64) actualizado a `0.5.29` (SHA-256
  `08376cdf1d4b22347db71e315d5dd0897fba1e91416677fd040b4bc934ed6774`,
  backup `/home/pi/lphant-engine.bak-0.5.28-prev38`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.28-prev38`), torrent GTA 100% en seeding.

## AJ. Release v0.5.30 (2026-12-25) — [x]

- Search: los cuatro controles de orden muestran el criterio (`Size` /
  `Availability`) con icono SVG de flecha arriba/abajo en lugar de
  `ascending`/`descending`; texto completo traducido en `aria-label`/`title`.
  Añadida traducción de `Availability` y CSS `.sort-icon`.
- Bump a `0.5.30`; **472 tests**; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` con `/usr/bin/rustc` verdes; Playwright Search escritorio/móvil OK.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `47c56a5f353bcbe115bd5a48272d7615d795c54301e7e04cb8df92638820f10a`);
  release `v0.5.30` publicada en GitHub (commit `7579c90`, tag anotado), CI
  verde run `51835789427`.
- `opi5` (ARM64) actualizado a `0.5.30` (SHA-256
  `60a698c49737cbd2ae309f6a31be01ed6993909573df7cc2042e961035bbed6f`,
  backup `/home/pi/lphant-engine.bak-0.5.29-prev39`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.29-prev39`), torrent GTA 100% en seeding.

## AK. Release v0.5.31 (2026-12-25) — [x]

- Files: respuestas HTML con `Cache-Control: no-store`; auto-refresco de
  **Files** de 20 s a 5 s para reflejar pronto ficheros añadidos a
  `SharedFolders`; mensaje vacío aclarado para mencionar ficheros propios en
  **Shared folders** además de descargas completadas (es/eu/fr actualizados).
- Nuevo test de sesión: un fichero propio en `SharedFolders` (y otro añadido
  después) aparece en `WebState.shared_files` tras el escaneo y `tick`.
- Bump a `0.5.31`; **473 tests**; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` con `/usr/bin/rustc` verdes; Playwright confirma auto-refresco del
  fichero nuevo sin overflow ni errores.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `cef633e4bf19b8a9f307769ba268a491f0b69ec0d63e7127bdee7d89043b6aec`);
  release `v0.5.31` publicada en GitHub (commit `531d04c`, tag anotado), CI
  verde run `51844072283`.
- `opi5` (ARM64) actualizado a `0.5.31` (SHA-256
  `4fe3a4e180aa55ab3285c37a458976ac179d5f7be20fbee81eead257a7bd6c03`,
  backup `/home/pi/lphant-engine.bak-0.5.30-prev40`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.30-prev40`).

## AL. Release v0.5.32 (2026-12-25) — [x]

- `SharedFolders`: el primer escaneo acepta ficheros grandes si su hash está
  cacheado para ruta/mtime/tamaño; los grandes estables sin caché se hashean
  en `shared_folder_hash_jobs` en hilos de fondo para no bloquear el escaneo
  ni la publicación de ficheros pequeños; al completar se persiste el hash y
  se comparte en el siguiente escaneo.
- Tests: **473** (actualizados caché/estabilidad y añadida comprobación de
  fichero pequeño compartido mientras el hash grande sigue en curso).
- Bump a `0.5.32`; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `4530b3864f975ca366e0641fe739dfae72d448cf5812ec18e3aaa0b455089400`);
  release `v0.5.32` publicada en GitHub (commit `1720307`, tag anotado), CI
  verde run `51844684003`.
- `opi5` (ARM64) actualizado a `0.5.32` (SHA-256
  `237cc5e354cb6cc82afa024a9a97c4d1b2b38c05d66e8d35792ed5ba401ae049`,
  backup `/home/pi/lphant-engine.bak-0.5.31-prev41`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `/home/pi/lphant/src` sincronizado/recompilado,
  `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.31-prev41`), `shared` muestra a los ~2 s los 3
  ficheros cacheados (ZIP/CBR/Ubuntu ISO) y el GTA ISO de 206 GB se hashea en
  segundo plano para quedar cacheado y compartirse; torrent GTA 100% seeding.

## AM. Release v0.5.33 (2026-12-25) — [x]

- Config: eliminados `<code>Key</code>` y badge de tipo por fila (clave como
  `title` de la etiqueta), `<h2>` duplicado en cada panel y descripción larga
  de cambio de contraseña web; i18n sin las dos entradas de descripción.
- Tests: **473** actualizados; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` verdes; Playwright Config escritorio/móvil e i18n 26/26.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `59c6338a71c58bd7863a68f1c37918936201de4c7746dcffb122e5ef7002553c`);
  release `v0.5.33` publicada en GitHub (commit `d6082ce`, tag anotado), CI
  verde run `51860166469`.
- `opi5` (ARM64) actualizado a `0.5.33` (SHA-256
  `6025c0116c1c7ef11cf340d71c59392f13f6c1259a8ceaeb6f5af47ef380477c`,
  backup `/home/pi/lphant-engine.bak-0.5.32-prev42`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.32-prev42`).

## AN. Release v0.5.34 (2026-12-25) — [x]

- `SharedFolders`: ventana de gracia de `mtime` alrededor del arranque para
  reutilizar el hash cacheado cuando un torrent (GTA ISO) toca el archivo al
  reiniciar; actualiza el `mtime` cacheado sin rehashear. Cambios de tamaño o
  `mtime` fuera de la ventana siguen invalidando.
- Tests: **473** (test de caché persistente simula el toque de `mtime`);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261225.tar.gz` (SHA-256
  `5d9afe958311bc6851398f6477872f6226e8cdbb80476acd9456d7c17f522473`);
  release `v0.5.34` publicada en GitHub (commit `f14709f`, tag anotado), CI
  verde run `51860473526`.
- `opi5` (ARM64) actualizado a `0.5.34` (SHA-256
  `00fe58ee05e66af923191d8241584a9ca8e8cabe87bb89b670e7ded79b6520cf`,
  backup `/home/pi/lphant-engine.bak-0.5.33-prev43`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`),
  caché de 4 hashes (GTA ISO `2ecc77...1999`) y `shared` con los 4 ficheros
  visibles a los ~2 s; torrent GTA 100% en seeding.

## AO. Release v0.5.35 (2026-12-26) — [x]

- Home → Uploads: columna **Uploaded** → **Uploading** con velocidad actual
  (`speed_label`), detalle de subida igual; `UploadRow.speed` añadido.
  Torrents usan `upload_bytes_per_sec`; eDonkey/Kad muestrean el delta de
  `UploadSlot.granted` por peer en `Session::tick` (`upload_speeds`).
- Tests: **474** (+1 de sesión para muestreo de velocidad por peer);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes; Playwright Home
  escritorio/móvil OK.
- Paquete `lphant-engine-20261226.tar.gz` (SHA-256
  `558aaa4325f2e08bb3d34f6f9fe827021321c907fa6fc55c51fe0de3395d068e`);
  release `v0.5.35` publicada en GitHub (commit `e388dfa`, tag anotado), CI
  verde run `51920467306`.
- `opi5` (ARM64) actualizado a `0.5.35` (SHA-256
  `616cf8ca1b2230f89765d8b7cb0a5b8acfc28a4b245dda5a79ff386b4f1e45de`,
  backup `/home/pi/lphant-engine.bak-0.5.34-prev44`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`),
  `shared` con los 4 ficheros a los ~2 s (GTA ISO cacheado), torrent GTA 100%
  en seeding.

## AP. Release v0.5.36 (2026-12-26) — [x]

- Home: `setInterval(refreshStatus, 1000)` con guard `refreshInFlight`; el
  script actualiza `.upload-speed` de eDonkey/Kad (por índice) y torrents
  (por `data-torrent-upload-id`); `/api/status` añade `speed` a `uploads`.
- Tests: **474**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes;
  Playwright verifica 3 peticiones a `/api/status` en 3,3 s sin errores.
- Paquete `lphant-engine-20261226.tar.gz` (SHA-256
  `abbeee33100581e1efb18404e3f9501ebd601a2bdc22a8bea8d641061a127435`);
  release `v0.5.36` publicada en GitHub (commit `0f8b364`, tag anotado), CI
  verde run `51921960162`.
- `opi5` (ARM64) actualizado a `0.5.36` (SHA-256
  `13cde7882d4fa8616292d7ec00572ea5192a36efd4c42e0b7159f6b0f9237896`,
  backup `/home/pi/lphant-engine.bak-0.5.35-prev45`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`),
  `shared` con los 4 ficheros a los ~2 s (GTA ISO cacheado), torrent GTA 100%
  en seeding.

## AQ. Release v0.5.37 (2026-12-26) — [x]

- Search → Download (eDonkey): `Session::download` usa
  `start_transfer_with_sources` (`lookup_server=true`) para consultar
  `GetSources` al instante aunque el resultado traiga una fuente inicial.
- `Session::note_sources_exhausted`: conserva el error concreto del peer
  (timeout) mientras su fuente siga en cuarentena, usa
  `all known sources are temporarily quarantined (retrying in Ns)` si no hay
  error previo, y programa el reintento al menos hasta que expire la
  cuarentena; se aplica en alta, resume y reintentos.
- Tests: **475** (+1 de sesión con mock de servidor verificando `GetSources`
  inmediato); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261226.tar.gz` (SHA-256
  `0eb6407038811627413db61f435672d32980e4381373a349bb6b0414e49e1fb5`);
  release `v0.5.37` publicada en GitHub (commit `cf40afb`, tag anotado), CI
  verde run `51945195473`.
- `opi5` (ARM64) actualizado a `0.5.37` (SHA-256
  `1f29f005e007b6bdf8736b98ed4dab200f5007e276ae80736d3ce6fa42faf7a5`,
  backup `/home/pi/lphant-engine.bak-0.5.36-prev46`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`),
  `shared` con los 4 ficheros a los ~2 s (GTA ISO cacheado), torrent GTA 100%
  en seeding; MKV 1984 sigue en cola sin fuentes activas.

## AR. Release v0.5.38 (2026-12-26) — [x]

- Home: eliminado `.download-error` de la fila principal (Progress); el error
  queda solo en el panel **Detalles** (`detail-error`). Eliminados CSS y JS de
  la celda; `/api/status` conserva `error`.
- Tests: **475** actualizados; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` verdes.
- Paquete `lphant-engine-20261226.tar.gz` (SHA-256
  `a67528024ae648150dd6f6dc213063a292f0e58a7883e431077daa6ec88eecf0`);
  release `v0.5.38` publicada en GitHub (commit `538aadb`, tag anotado), CI
  verde run `51949049683`.
- `opi5` (ARM64) actualizado a `0.5.38` (SHA-256
  `f4233080e2cd2d02e2cad4841dc0d98f6eb79ceb1bcac3b7838e12a129c15a53`,
  backup `/home/pi/lphant-engine.bak-0.5.37-prev47`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`),
  `shared` con los 4 ficheros a los ~2 s (GTA ISO cacheado), torrent GTA 100%
  en seeding. El borrado de ficheros descargados se hará manualmente.

## AS. Release v0.5.39 (2026-12-26) — [x]

- Home: `.detail-upload-speed` en `render_upload_detail` y helper JS
  `updateUploadSpeed` que actualiza fila `.upload-speed` y detalle enlazado por
  `aria-controls` cada segundo (eDonkey/Kad + torrents).
- Config `opi5`: `MaxUploadRate` subido de 10 a 1024 KB/s (1 MB/s) en caliente
  el 2026-12-26; backup `config.xml.bak-before-uploadrate-1mb`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`.
- Tests: **475**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261226.tar.gz` (SHA-256
  `3a1187ac4a7c9d7799cc5a9a86b8e21e8feba95f04f95be974caa3ca5f9b7446`);
  release `v0.5.39` publicada en GitHub (commit `4179ba1`, tag anotado), CI
  verde run `51976325009`.
- `opi5` (ARM64) actualizado a `0.5.39` (SHA-256
  `04fb073d68bd417e106441af54758b39dc874f0df5065756a40306cb566da4cf`,
  backup `/home/pi/lphant-engine.bak-0.5.38-prev48`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` con `MaxUploadRate=1024` (SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `shared` con los 4 ficheros a los ~2 s (GTA ISO cacheado), torrent GTA 100%
  en seeding.

## AT. Release v0.5.40 (2026-12-27) — [x]

- `lphant-engine --mcp`: servidor MCP stdio JSON-RPC contra el socket de
  control; herramientas `lphant_status/files/shared/search/download/
  add_link/bittorrent_list/bittorrent_action`; `download_all` busca eDonkey +
  Kad y encola todo; validación anti-inyección; `request_with_timeout`.
- Tests: **480** (+5 MCP con socket mock); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- Paquete `lphant-engine-20261227.tar.gz` (SHA-256
  `06339895352e643273a51dc25634139cb77c287aa092531cf566d81b4c4917a6`);
  release `v0.5.40` publicada en GitHub (commit `2f9aace`, tag anotado), CI
  verde run `52083103864`.
- `opi5` (ARM64) actualizado a `0.5.40` (SHA-256
  `0f0d89f53c8502cd62c305c86dc5a5c832f180689ce2c2d3822e8cdd8b01c70c`,
  backup `/home/pi/lphant-engine.bak-0.5.39-prev49`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` con `MaxUploadRate=1024`
  (`3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`).
- MCP configurado en OpenCode (`opencode.json` + backup
  `opencode.json.bak-pre-lphant-mcp-20261227`) vía
  `ssh -T pi@opi5 /usr/local/bin/lphant-engine --mcp --daemon-dir /run/lphant`;
  namespace `lphant` conectado y probado con `status`, `shared`,
  `bittorrent_list`.

## AU. Release v0.5.41 (2026-12-27) — [x]

- `lphant_ed2k::global_sources_udp`: `GlobalGetSources` UDP (0x9A) a todos los
  servidores (`port+4`) y parseo/dedupe de `GlobalFoundSources` (0x9B).
- `Session`: lookup UDP en segundo plano con TTL 60 s, caché
  `global_source_cache`, disparo en `note_sources_exhausted` y reintento
  combinando fuentes Kad + UDP; los 7 ficheros de mitología bloqueados con
  `no sources yet` reciben fuentes del resto de servidores.
- Tests: **482** (+2 UDP mock y sesión); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- Paquete `lphant-engine-20261227.tar.gz` (SHA-256
  `481edc8ae8a5d3549be65c1d17595ebd445dd9b07184eb291e7b33dbbbe14cc3`);
  release `v0.5.41` publicada en GitHub (commit `df7e27c`, tag anotado), CI
  verde run `52093138990`.
- `opi5` (ARM64) actualizado a `0.5.41` (SHA-256
  `80c0084acf2985525746d12757447571527caa13c899762801b47d42e1f5b2bb`,
  backup `/home/pi/lphant-engine.bak-0.5.40-prev50`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` con `MaxUploadRate=1024`
  (`3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`).
  Verificación: `.cbr` obtiene fuente global `79.148.207.189:25871` (peer en
  cola 129, cuarentena 60 s); 5 PDFs solo fuente inválida `168.46.0.0:4662`;
  `.epub` sin fuentes.

## AV. Release v0.5.42 (2026-12-27) — [x]

- MCP ampliado a 16 herramientas: `lphant_sources`, `lphant_fileinfo`,
  `lphant_uploads`, `lphant_config` (get/set), `lphant_kad`, `lphant_stop`,
  `lphant_resume`, `lphant_cancel`; validación de claves/valores y errores.
- Tests: **483** (+1 MCP); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261227.tar.gz` (SHA-256
  `c599fd73e40898e62425008200bf330b3feb2d74dd0f80a51b9c6554ea360eed`);
  release `v0.5.42` publicada en GitHub (commit `2b0a1ea`, tag anotado), CI
  verde run `52150313162`.
- `opi5` (ARM64) actualizado a `0.5.42` (SHA-256
  `8d7dddd3d93a4d31548a0647883420ed2b02b9ef294babaea396b02d0d7cc465`,
  backup `/home/pi/lphant-engine.bak-0.5.41-prev51`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` con `MaxUploadRate=1024`
  (`3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`).
  MCP verificado por SSH: 16 herramientas, `lphant_sources` y `lphant_config`
  respondiendo; conexiones MCP abiertas mantienen su lista previa hasta
  reconectar.

## AW. Release v0.5.43 (2026-12-27) — [x]

- Default `MaxUploadRate` 10 → 1024 KB/s en `Config::lphant_defaults`.
- `scripts/prune-opi5-backups.sh` conserva los 2 backups más recientes de
  binario y config y elimina los antiguos; referenciado en la política de
  deploy (`scripts/roadmap-loop-prompt.md`).
- Tests: **483** actualizados; `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` verdes.
- Paquete `lphant-engine-20261227.tar.gz` (SHA-256
  `b8429b2a6e0ed11a3fb51a5d5906d0b2d3c52930824288f5517ea1ab587cda03`);
  release `v0.5.43` publicada en GitHub (commit `fc37e49`, tag anotado), CI
  verde run `52165517116`.
- `opi5` (ARM64) actualizado a `0.5.43` (SHA-256
  `840ef4b00307baf4942bd362e5b9bb316cf4c525a2fff099a186f030d1d453db`,
  backup `/home/pi/lphant-engine.bak-0.5.42-prev52`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto con `MaxUploadRate=1024`
  (`3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`);
  `scripts/prune-opi5-backups.sh` ejecutado (máx. 2 backups).

## AX. Release v0.5.44 (2026-12-27) — [x]

- `wait_for_upload_slot`: al recibir `QueueRanking` se queda conectado y espera
  `AcceptUploadRequest` hasta 300 s, respetando cancelación; devuelve la
  posición en cola si el peer cierra o expira.
- Tests: **484** (+1 handshake mock con QueueRanking→Accept); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261227.tar.gz` (SHA-256
  `d03261120c708717c013805cf84b65382570191c0bdd3ed496b0216dab7071ba`);
  release `v0.5.44` publicada en GitHub (commit `6aebded`, tag anotado), CI
  verde run `52167479149`.
- `opi5` (ARM64) actualizado a `0.5.44` (SHA-256
  `c6956655bae0f5084fb1ec0fc6dbe8fd2e46e789a17573aa2e9b3f6ed3e610b6`,
  backup `/home/pi/lphant-engine.bak-0.5.43-prev53`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto con `MaxUploadRate=1024`
  (`3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `HighID: True`; backups podados a los 2 más recientes
  (`lphant-engine.bak-0.5.4{2,3}-prev{52,53}`).

## AY. Release v0.5.45 (2026-12-27) — [x]

- Servers: columnas Ping/Description eliminadas de la tabla (siguen en
  `/api/status`); `min-width` de 960px a 760px; tests de página actualizados.
- Tests: **484**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261227.tar.gz` (SHA-256
  `692e2ede3f13b9d7270b7390f37a0e4d18989f6de90068c6449e5b15838c238d`);
  release `v0.5.45` publicada en GitHub (commit `815bdee`, tag anotado), CI
  verde run `52170582922`.
- `opi5` (ARM64) actualizado a `0.5.45` (SHA-256
  `1ff9ecf380037c33c3ce0a81ab77b9f5eaf15241eb2cfd47fe8ba39cef107946`,
  backup `/home/pi/lphant-engine.bak-0.5.44-prev54`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`3d44cf34...c234d7b3e`),
  backups podados a prev53/prev54.

## AZ. Release v0.5.46 (2026-12-27) — [x]

- Status: eliminado kicker redundante `Server connection` (y clave i18n);
  refresco 20 s → 5 s; tests actualizados.
- Tests: **484**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261227.tar.gz` (SHA-256
  `a9f740fd31d09a014566133971b1b23a3b7b960f7aa20c8dd430762ff1f954d4`);
  release `v0.5.46` publicada en GitHub (commit `5e86fa4`, tag anotado), CI
  verde run `52172880508`.
- `opi5` (ARM64) actualizado a `0.5.46` (SHA-256
  `0e6829d0538eee650767ae1871e76163370008e6162337e1e0863775bb3d2dc8`,
  backup `/home/pi/lphant-engine.bak-0.5.45-prev55`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`3d44cf34...c234d7b3e`),
  backups podados a prev54/prev55.

## Bucle de mantenimiento UI/UX y limpieza (2026-12-27) — [x]

- Auditoría Playwright 46/46 (Home/Search/Files/Servers/Config/Status) en
  `1366×768` y `390×844`, sin overflow ni errores de consola.
- Cola de `opi5` limpia (6 descargas sin fuentes canceladas; completados y
  compartidos conservados).
- Revisión eDonkey/MCP sin cambios de código; release vigente `v0.5.46`.

## BA. Release v0.5.47 (2026-12-28) — [x]

- Search: botón **Download all** (`POST /search-download-all`) que encola todos
  los resultados eDonkey/Kad; en daemon lanza los comandos en segundo plano;
  i18n y SEARCH_SCRIPT (`successUrl: '/search'`); 400 sin resultados.
- Tests: **484** actualizados (foreground + daemon); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261228.tar.gz` (SHA-256
  `ada3036b334690c3012e78690e3e1126969b945e6cfe89cfcb5c40224fa45563`);
  release `v0.5.47` publicada en GitHub (commit `d4b16ec`, tag anotado), CI
  verde run `52372639246`.
- `opi5` (ARM64) actualizado a `0.5.47` (SHA-256
  `896b42a5eebfdda3569b5d6e1cfd72c0c791c259437746ab28721e511a6f928c`,
  backup `/home/pi/lphant-engine.bak-0.5.46-prev56`): `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`3d44cf34...c234d7b3e`),
  backups podados a prev55/prev56.

## BB. Release v0.5.48 (2026-12-28) — [x]

- `LowIdRetryHelper::new` concede 3 reintentos al arrancar si `tcp_port != 0`
  aunque `last_id` sea 0; LowID aceptado a la primera con puerto 0.
- Tests: **484**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261228.tar.gz` (SHA-256
  `f065ff5c3cbe86b2d8337f1a40019634d465674cbe75ef3e7815ed7474f0f80b`);
  release `v0.5.48` publicada en GitHub (commit `bce20be`, tag anotado), CI
  verde `52384184496`.
- `opi5` (ARM64) actualizado a `0.5.48` (SHA-256
  `fbfde6bbf1b7b28df4518d85c55c2e01b834b4877631641faf9706386646e7ad`,
  backup `prev57`); `HighID: True` verificado.

## BC. Release v0.5.49 (2026-12-28) — [x]

- MCP ampliado a 22 herramientas: `lphant_match`, `lphant_match_attach`,
  `lphant_bt_add`, `lphant_bt_trackers`, `lphant_bt_probe`, `lphant_bt_dht`.
- Tests: **485** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261228.tar.gz` (SHA-256
  `bd995aaa12f64266361ca8352e2438b6ca6bcc6ac64399a92943023ebe3ff508`);
  release `v0.5.49` publicada en GitHub (commit `d303797`, tag anotado), CI
  verde `52384686699`.
- `opi5` (ARM64) actualizado a `0.5.49` (SHA-256
  `217a9d7edb8ed2d12b93d2e7cde9925de3a6ff265e679712fdb2e38ddb7fffbe`,
  backup `prev58`).

## BD. Release v0.5.50 (2026-12-28) — [x]

- `/bittorrent` con página dedicada: alta magnet/URL/`.torrent`, tabla
  **Torrents** con detalle completo (peers/DHT/trackers/matches) y **Uploads**
  de torrents; `HOME_SCRIPT` con guard `data-home-downloads` y `successUrl`
  `/bittorrent`; tests de página/alias actualizados.
- Tests: **485**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261228.tar.gz` (SHA-256
  `88ba66f691cec999c024fa6d43b6dc4897fdc264b43cb773c421cc0060fe1d0a`);
  release `v0.5.50` publicada en GitHub (commit `f16dd9d`, tag anotado), CI
  verde `52385211746`.
- `opi5` (ARM64) actualizado a `0.5.50` (SHA-256
  `8a4bafe3d37cc7a44b47ab06ee5a585ca7cc24d0fe9b1c6bef0bac47ed9c1c5e`,
  backup `prev59`): servicio activo, web 302, `HighID: True`, backups podados
  prev58/prev59; MCP 22 herramientas; Playwright 50/50 checks.

## BE. Release v0.5.51 (2026-12-28) — [x]

- Revertida la página BitTorrent dedicada: `/bittorrent` vuelve a
  `render_home`; eliminados `render_bittorrent_page`, guard
  `data-home-downloads` y `successUrl` especial.
- Tests: **485**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261228.tar.gz` (SHA-256
  `d8850d2989dc2f7d8d3a7283f15f215aa42651e09a0dde7ddc11de26795c3ca2`);
  release `v0.5.51` publicada en GitHub (commit `5c1d4e6`, tag anotado), CI
  verde `52387988613`.
- `opi5` (ARM64) actualizado a `0.5.51` (SHA-256
  `cc66efd4e42341a5b973d8772b788c480b0b2ea7b21bd30c3cc2543e0c9fa2a7`,
  backup `prev60`): servicio activo, web 302, `HighID: True`, backups podados
  prev59/prev60.

## BF. Release v0.5.52 (2026-12-30) — [x]

- Port forwarding NAT-PMP/UPnP IGD (`crates/portmap`) activado por
  `UPNPEnabled`: mapeo de eDonkey TCP/UDP, Kad UDP, BitTorrent TCP/UDP e
  híbrido TCP con renovación de leases, reintentos y limpieza al parar; estado
  en `status` y **Status** web (i18n es/eu/fr).
- Tests: **502** (+17); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `c860d291d3c09e64d228dd38153615909cff2fe7b2c445e69d98956724ae9f61`);
  release `v0.5.52` publicada en GitHub (commit `50551ce`, tag anotado), CI
  verde `52811203928`.
- `opi5` (ARM64) actualizado a `0.5.52` (SHA-256
  `581378ad1b95e5a3dc70ec6f3935fa517e35fa42d4213fe43b3190318aea12f1`,
  backup `prev61`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, port mapping NAT-PMP activo (gateway 192.168.2.1,
  local 192.168.2.25, external 91.116.161.248; puertos externos
  4663/4673/51414), backups podados prev60/prev61.

## BG. Release v0.5.53 (2026-12-30) — [x]

- Publicación de compartidos: `OP_OFFERFILES` eDonkey con tags de
  nombre/tamaño/`FileSizeHi`/tipo, límites >4 GiB y compresión, pacing de
  60 s y republish al cambiar `SharedFolders`/completados; publicador Kad de
  fuentes y keywords con TTL/reintentos.
- `lphant-ipfilter`: DAT IPv4/IPv6 con niveles, P2P plaintext, CIDR y gzip;
  reglas “la última gana”; `IpFilterHandle` en caliente; bloqueo de
  servidores/fuentes/peers/subidas; `ipfilter [status|reload]`,
  `IPFilterEnabled` y estado en `status`/web.
- `UserName` usado como nick eDonkey real.
- Tests: **515** (+13); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `b0c96a7acd9da12726cf8330a4947e69b50c246b239aa275633225a183548ebd`);
  release `v0.5.53` publicada en GitHub (commit `d3f4b2b`, tag anotado), CI
  verde `52818513638`.
- `opi5` (ARM64) actualizado a `0.5.53` (SHA-256
  `9a3174415a71dc8e90a058325dd02b26bbf89dca734275a28c9b4e2306678add`,
  backup `prev62`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto (`IPFilterEnabled=False`), publicación verificada
  (`Shared offered: 3`; `Kad shared: 3 source(s), 19 keyword(s)`), backups
  podados prev61/prev62.

## BH. Release v0.5.54 (2026-12-30) — [x]

- `GlobalSourceScheduler` en `ed2k`: presupuesto por servidor (35
  hashes/1300 s, 5 paquetes/min), gaps 15 s nuevos / 60 s antiguos,
  supresión de reask 1300 s, servidores conectados excluidos del UDP global
  y TTL 30 min Kad / 15 min UDP.
- Tests: **520** (+5); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `c1b23a5322a1487a600da41a7668af17d17b9deda0e25b9f7966ecdb8dd53152`);
  release `v0.5.54` publicada en GitHub (commit `e95ad37`, tag anotado), CI
  verde `52832323773`.
- `opi5` (ARM64) actualizado a `0.5.54` (SHA-256
  `7aa5a55e90113374702e4e7d9eb7f0f388fd5c6fca020ffb917f0a9ea191a071`,
  backup `prev63`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, backups podados prev62/prev63.

## BI. Release v0.5.55 (2026-12-30) — [x]

- `PeerReputation` (umbral 32%, ban temporal 1 h, reseteo al expirar) +
  atribución de hash MD4 incorrecto, filtrado de fuentes y rechazo de
  uploads entrantes baneados; línea `Peer reputation` en `status`.
- Tests: **524** (+4); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `16aecea8a9c8a1a7b992ff37dc8e6ec19a8a711311a07aa2c472b3d7fc581713`);
  release `v0.5.55` publicada en GitHub (commit `d3da3e4`, tag anotado), CI
  verde `52833723663`.
- `opi5` (ARM64) actualizado a `0.5.55` (SHA-256
  `907af3388c43f0b26f8422cd089fb19f8370f20491379a24bc4a7b9d0343269e`,
  backup `prev64`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, backups podados prev63/prev64.

## BJ. Release v0.5.56 (2026-12-30) — [x]

- Seguridad de disco: módulo `disk` con `statvfs`, reserva 16 MiB,
  comprobación `size - progress` al iniciar/reanudar descargas eDonkey e
  híbridas, muestreo cacheado 30 s y `Disk free` en `status`.
- Tests: **526** (+2); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `e49af1e4fa30f360d0f264dc1bcb869f4e24051a1b1c08dad4dba46dd02bef87`);
  release `v0.5.56` publicada en GitHub (commit `0e67bc1`, tag anotado), CI
  verde `52834812668`.
- `opi5` (ARM64) actualizado a `0.5.56` (SHA-256
  `07cf2c27a4ad91e32484592e337c2157c0428476421854b6d817748d1d3010d5`,
  backup `prev65`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.69 GB`, backups podados prev64/prev65.

## BK. Release v0.5.57 (2026-12-30) — [x]

- `/metrics` Prometheus autenticado con build, eDonkey, descargas/uploads,
  compartidos, BitTorrent, Kad, disco, reputación y port forwarding.
- `disk_free_bytes`/`reputation` en `WebState`, JSON y UI traducida;
  `copy_snapshot` completo (conserva port_forward/ip_filter/telemetría).
- Tests: **528** (+2); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `7a62cf3b95d090818777a2ae7bae782dfcbe7eabd27ed12cbb6af5bb9e643668`);
  release `v0.5.57` publicada en GitHub (commit `55b3633`, tag anotado), CI
  verde `52837478246`.
- `opi5` (ARM64) actualizado a `0.5.57` (SHA-256
  `183ff0a025bb93b42c6cd06909d45d761f8bb6156c165898d6e219d7c295f549`,
  backup `prev66`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.65 GB`, backups podados prev65/prev66.

## BL. Release v0.5.58 (2026-12-30) — [x]

- `BtSession::enforce_seed_ratio`: pausa torrents completados `live` al
  alcanzar `BTSeedRatio` (porcentaje subida/descarga; `0` desactiva; sin
  bytes descargados no pausa).
- `Session::tick` aplica el ratio y registra el pause; tests: **529** (+1).
- `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `efd5b72cc5403af66f11eb64ea6d046811371a4337976539ed3d731f4f7c5e49`);
  release `v0.5.58` publicada en GitHub (commit `a0e4e22`, tag anotado), CI
  verde `52838587326`.
- `opi5` (ARM64) actualizado a `0.5.58` (SHA-256
  `81eb7b970e074f1654254375367bdf79d670fa7ec00f7c1374e16585833fbe91`,
  backup `prev67`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.62 GB`, backups podados prev66/prev67.

## BM. Release v0.5.59 (2026-12-30) — [x]

- `BTWatchDir` (default vacío, 43 claves de config) + `poll_bt_watch_dir`
  cada 2 s: importa `.torrent` nuevos/modificados, respeta
  `BTAutoaddTorrents` y `BTAutostartTorrents` (pausado si false), sin
  duplicar ficheros ya vistos.
- Tests: **530** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `3ee21b9523ab48a7378560f194f61b81c575b31543daed3e16ffe1218342db93`);
  release `v0.5.59` publicada en GitHub (commit `25ad517`, tag anotado), CI
  verde `52839732419`.
- `opi5` (ARM64) actualizado a `0.5.59` (SHA-256
  `88e1511b3b659dab0ec428402badbc49e95283decbaf2d68758cbb5592c1eb33`,
  backup `prev68`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.58 GB`, backups podados prev67/prev68.

## BN. Release v0.5.60 (2026-12-30) — [x]

- Límites alternativos con horario semanal: 6 claves (`AltSpeedEnabled`,
  `AltDownloadRate`, `AltUploadRate`, `AltScheduleStart`, `AltScheduleEnd`,
  `AltScheduleDays`; esquema 49 claves), parser de horas/días, soporte
  nocturno, `localtime_r`, `RateControl::limits_at` en `tick`/setconfig y
  línea `Alt speeds` en `status`.
- Tests: **531** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `f040e86ca3bcbd1c3fef169ebe31587f34aa7e3d54a74f385a7da9cf4d99e58f`);
  release `v0.5.60` publicada en GitHub (commit `e3357ae`, tag anotado), CI
  verde `52840814830`.
- `opi5` (ARM64) actualizado a `0.5.60` (SHA-256
  `c78262b856e2bf96ace7a6786833ad012bea8eee5a904bd1d96bfe902abfef36`,
  backup `prev69`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.54 GB`, backups podados prev68/prev69.

## BO. Release v0.5.61 (2026-12-30) — [x]

- Alias `GET /api/v1/status` y SSE autenticado `GET /api/v1/events`
  (evento inicial, cambios de JSON, id incremental, retry y keepalive).
- Tests: **532** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `6f5e79527a9c045f276d0a23ef243d9c17fbc0b7bbebb30461b77a61f585a037`);
  release `v0.5.61` publicada en GitHub (commit `15926c1`, tag anotado), CI
  verde `52842073893`.
- `opi5` (ARM64) actualizado a `0.5.61` (SHA-256
  `4bd5469ce8284619172663e516264ca1348298c386fae2e0b7f49f3090d8cea7`,
  backup `prev70`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.5 GB`, backups podados prev69/prev70.

## BP. Release v0.5.62 (2026-12-30) — [x]

- `GET /api/v1/shared/{hash}/content` autenticado con descarga completa,
  `Range` simple/sufijo/abierto, `206`/`416`, streaming por bloques y
  `Accept-Ranges`/`Content-Range`.
- Tests: **533** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `a07bb46038b163709089c881bb42ed43669c18df724a50754c757ee69b4dbf27`);
  release `v0.5.62` publicada en GitHub (commit `b7a64a9`, tag anotado), CI
  verde `52843290853`.
- `opi5` (ARM64) actualizado a `0.5.62` (SHA-256
  `208713677262461b1e701571cafdbf0ef365356b6f9fa9c497c057769e483ecd`,
  backup `prev71`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.47 GB`, backups podados prev70/prev71.

## BQ. Release v0.5.63 (2026-12-30) — [x]

- Comentarios/ratings eDonkey: `OP_FILEDESC` saliente en uploads y
  recepción en downloader, persistencia `.part.met` (tags nombrados),
  rating de resultados de búsqueda, `setcomment`/`setrating`,
  `filecomments`/`filenames` enriquecidos y `set_shared_note`.
- Tests: **539** (+6); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `615747c2e88ee9d8c76789be9b48d415a04957c8eaa3e6ff96cc7845f20e9ec2`);
  release `v0.5.63` publicada en GitHub (commit `d4570e7`, tag anotado), CI
  verde `52845011768`.
- `opi5` (ARM64) actualizado a `0.5.63` (SHA-256
  `e7afd2efbb12d4f7ef4580aacff02c78b228777adc3975759fdd50787c595861`,
  backup `prev72`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.43 GB`, backups podados prev71/prev72.

## BR. Release v0.5.64 (2026-12-30) — [x]

- Notas Kad: `KadNote`/`KadValue::Note`, opcodes `0x35`/`0x45`, tags
  `TAG_FILERATING`/`TAG_DESCRIPTION`, `publish_note`/`lookup_notes`,
  publicación de notas de compartidos con TTL 5 h, `kad notes <key-hex>`.
- Tests: **541** (+2); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `a9cd67d73774693f94baba6a2135a661fc3e1b226c5696af1cded3c5d3ee079a`);
  release `v0.5.64` publicada en GitHub (commit `d35c284`, tag anotado), CI
  verde `52846218927`.
- `opi5` (ARM64) actualizado a `0.5.64` (SHA-256
  `d7ac85065c59db1ea6f24b15708732d82c9437d3305ad9a2653e5d71ab965468`,
  backup `prev73`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.44 GB`, backups podados prev72/prev73.

## BS. Release v0.5.65 (2026-12-30) — [x]

- Persistencia `file_notes.state` (`LPHNOTE1`): carga/guardado, aplicación a
  descargas restauradas y compartidos, aprendizaje de notas de peers en
  eventos y limpieza al vaciar comentario/rating.
- Tests: **542** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `b807fa596c8b1289c7f0277cd72e9fd2f5071e8a6416230b2d9f951509abc44b`);
  release `v0.5.65` publicada en GitHub (commit `a528b0f`, tag anotado), CI
  verde `52847429171`.
- `opi5` (ARM64) actualizado a `0.5.65` (SHA-256
  `4e9b3345dd5e252ca5e277a604f63764eb67e86034949aca00432f5de7f926b2`,
  backup `prev74`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.4 GB`, backups podados prev73/prev74.

## BT. Release v0.5.66 (2026-12-30) — [x]

- PCP RFC 6887 en `portmap`: `pcp.rs` (MAP request/response, nonces,
  cliente UDP/5351), `MappingBackend::Pcp`, leases con nonce para
  renovación/borrado y fallback NAT-PMP → PCP → UPnP.
- Tests: **544** (+2); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `beba19d2ab38d29ae664fbe4fae19b2a384ff363418e0710f785dbbf97f63e4d`);
  release `v0.5.66` publicada en GitHub (commit `239418e`, tag anotado), CI
  verde `52848597022`.
- `opi5` (ARM64) actualizado a `0.5.66` (SHA-256
  `ed4b97a2bf8de8d3a8a6e3b24ce370cbee7caf63fb31f1f72ae53f2e6641736f`,
  backup `prev75`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.37 GB`, backups podados prev74/prev75.

## BU. Release v0.5.67 (2026-12-30) — [x]

- `BTCopyToIncoming`: copia de torrents completados (fichero/árbol) a
  `SharedFolders[0]` sin sobrescribir, `bt_copied` por info-hash y reintento
  de fallos cada 60 s.
- Tests: **545** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `dca5ae485fe9c9a3cf5f3556d45f274a945c52b77e667199f8af63cf0923b8a2`);
  release `v0.5.67` publicada en GitHub (commit `21f2d5c`, tag anotado), CI
  verde `52849755643`.
- `opi5` (ARM64) actualizado a `0.5.67` (SHA-256
  `0672beeeb7e89e11a78210373a5fa5d62d0739292d1af764ae4eb6ddb083fe8e`,
  backup `prev76`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.33 GB`, backups podados prev75/prev76.

## BV. Release v0.5.68 (2026-12-30) — [x]

- `BTSeedIdleTimeout` (minutos, 0 desactiva; 50 claves config) +
  `enforce_bt_seed_idle` en `tick` con seguimiento por info-hash y pausa al
  superar inactividad.
- Tests: **546** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `7247128fc053dff475baf8d376d568e504733c38fa3e9c9e037f8064e06a5629`);
  release `v0.5.68` publicada en GitHub (commit `3fa81c5`, tag anotado), CI
  verde `52850754955`.
- `opi5` (ARM64) actualizado a `0.5.68` (SHA-256
  `e7b70eace656067875919e8ec5264b74c9b7ffe8dd00d357123d6f5606155dc0`,
  backup `prev77`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.3 GB`, backups podados prev76/prev77.

## BW. Release v0.5.69 (2026-12-30) — [x]

- `BTCompletedScript` (51 claves config) ejecuta script por torrent
  completado con ruta/hash/directorio en hilo propio; `bt add` y
  `add_url_paused` respetan `BTAutostartTorrents=False`.
- Tests: **547** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `081d7e97eee16ab3f7bcd2c3931445fdb3e7422284d46fd60b504d479456a69f`);
  release `v0.5.69` publicada en GitHub (commit `92d2e79`, tag anotado), CI
  verde `52851799962`.
- `opi5` (ARM64) actualizado a `0.5.69` (SHA-256
  `e7eed63c767f51a2fd7e3c79309b093e3fb3c8595d071ac072099a85e3ab454c`,
  backup `prev78`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.26 GB`, backups podados prev77/prev78.

## BX. Release v0.5.70 (2026-12-30) — [x]

- Listener BitTorrent dual-stack IPv6/IPv4 con fallback a IPv4 y
  `BtSession::listen_addr()`; prueba de conexión IPv4+IPv6.
- Tests: **548** (+1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20261230.tar.gz` (SHA-256
  `588cc2b6f1366ebe366124fab2205e9f15ee8d3066e130cf73510c572e8b7b1d`);
  release `v0.5.70` publicada en GitHub (commit `6a28c97`, tag anotado), CI
  verde `52853040261`.
- `opi5` (ARM64) actualizado a `0.5.70` (SHA-256
  `9a3e379a10fb3c83afdf200ebdd2ef762fee437f5fd95b9ea8f1093dca58adc2`,
  backup `prev79`): servicio activo, web 302, `HighID: True`, cola vacía,
  `config.xml` intacto, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)` (publicado en el reintento de 60 s), `Disk free: 404.24 GB`,
  backups podados prev78/prev79.

## Criterio de terminación del bucle

El bucle procesa una tarea `- [ ]` por iteración. Si la primera tarea sin
marcar está en una sección `GATED` o pide aprobación del usuario, red real,
release/tag/publicación o decisión de producto, el agente imprime
`SUPERVISION_NEEDED: <id>: <motivo>` y el bucle se detiene escribiendo
`roadmap-loop-report.md`. Si no quedan tareas sin marcar imprime
`ROADMAP_DONE`. No intenta G1–G5 ni release/tag automáticamente.

## BY. API REST v1 de control (2027-01-01) — [x]

- API REST autenticada `/api/v1` para controlar descargas y torrents sin abrir
  comandos nuevos: `POST /api/v1/downloads/{index}/{stop|resume|cancel}`,
  `POST /api/v1/bittorrent/{id}/{pause|resume|remove}` (body JSON opcional
  `{"delete_files":bool}`), `POST /api/v1/connect/{index}` y
  `POST /api/v1/disconnect`.
- Reutiliza la allow-list de `/control` y el reenvío al socket daemon o cola
  foreground, devolviendo JSON `{ok, command, result}` con códigos
  200/202/400/404/405/409; auth por la sesión/cookie web existente.
- Tests: **551** (+3 HTTP: auth/validación/errores, acciones foreground y
  daemon/conflictos); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `6bf33518d140461dbc4aa34b22f38171be7a22540e560034ecc5625bd2151c7f`);
  release `v0.5.71` publicada en GitHub (commit `c70f0e8`, tag anotado), CI
  verde `53124864372`.
- `opi5` (ARM64) actualizado a `0.5.71` (SHA-256
  `431307eeada8fd1f4bfad683abf977512a423a884082454aa57ea8408b39c99c`,
  backup `prev80`): servicio activo, web 302 `/login`, `config.xml` intacto,
  `HighID: True`, `Shared offered: 4`, `Kad shared: 4 source(s), 21
  keyword(s)`, `lphant_status` por MCP OK, backups podados prev79/prev80.


## BZ. API REST v1 shared/servers/config (2027-01-01) — [x]

- Ampliación de la API REST autenticada `/api/v1`:
  `POST /api/v1/shared/{hash}/priority` (`{"priority":0|1|2|3|5}`),
  `POST /api/v1/servers/refresh`, `POST /api/v1/servers/load` (JSON con `url`
  o multipart/body `server.met` reutilizando validación/import existentes) y
  `POST /api/v1/config/{key}` (`{"value":"..."}`) limitado a claves existentes
  no readonly (`ID`/`KadID`/`KadIP`) y sin `RemotePassword`.
- Respuestas JSON consistentes `{ok,command,result}` con auth por cookie web,
  allow-list/reenvío daemon-foreground y códigos 200/202/400/404/405/409/502.
- Tests: **554** (+3 HTTP: auth/validación/errores y foreground; carga URL con
  mock HTTP; reenvío y conflictos en daemon); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256 `f7c8431f8865695bfd29f45f5bbcbbe8d577f69432ed41c7d10b899a8bbe420d`);
  release `v0.5.72` publicada en GitHub (commit `06bedc9`, tag anotado), CI
  verde `53125998329`.
- `opi5` (ARM64) actualizado a `0.5.72` (SHA-256
  `b7b6a16c84ba9aab9943128f00895fa55a0e589c0b373690ecb9d718e3f86a64`,
  backup `prev81`): servicio activo, web 302 `/login`, `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad shared:
  4 source(s), 21 keyword(s)`, `Disk free: 401.49 GB`, `lphant_status` por MCP
  OK, backups podados prev80/prev81.

## CA. Listener web dual-stack IPv6/IPv4 (2027-01-01) — [x]

- `WebServer::bind_dual_stack(port)` enlaza `[::]:port` con `IPV6_V6ONLY=0`
  mediante `socket2` para aceptar IPv4 e IPv6, con fallback a `0.0.0.0:port`
  si IPv6 no está disponible; `Session::start_web` lo usa y expone la
  dirección real en `Session::web_addr`.
- Tests: **555** (+1 web de conexión IPv4 e IPv6 sobre el listener dual-stack
  cuando está disponible); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256 `ee98792670d85fedc227d8e6cceec2aed3aff69411569a75dc0c3a451d154719`);
  release `v0.5.73` publicada en GitHub.

## CB. Listener web dual-stack con SO_REUSEADDR (2027-01-01) — [x]

- Correctiva sobre `v0.5.73`: el socket IPv6 dual-stack de
  `WebServer::bind_dual_stack` activa `SO_REUSEADDR`, de modo que reiniciar
  `lphant.service` con conexiones recientes en `TIME_WAIT` mantiene
  `[::]:4711` en lugar de caer a `0.0.0.0:4711`; el fallback IPv4 se conserva
  para hosts sin IPv6.
- Tests: **555** (+0: cubierto por el test dual-stack existente);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256 `349cfa2364f54059f96208d09d1ef54ff70143b50473772041acb4088cf083a9`);
  release `v0.5.74` publicada en GitHub (commit `5b00657`, tag anotado), CI
  verde `53127978915`.
- `opi5` (ARM64) actualizado a `0.5.74` (SHA-256
  `c9f3a7e1107e895f4f09eb54622444b142f1aa972d7160db0678fb980370b16a`,
  backup `prev83`): listener `[::]:4711` dual-stack verificado con web 302
  `/login` por IPv4 e IPv6, servicio activo, `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad shared:
  4 source(s), 21 keyword(s)`, `Disk free: 399.99 GB`, `lphant_status` por MCP
  OK, backups podados prev82/prev83.


## CC. Listener Kad UDP dual-stack IPv6/IPv4 (2027-01-01) — [x]

- `KadNode::bind`/`KadService::start` intentan enlazar UDP dual-stack
  `[::]:puerto` (`IPV6_V6ONLY=0`, vía `socket2`) para direcciones comodín y
  caen a `0.0.0.0:puerto` si IPv6 no está disponible o no puede ser
  dual-stack; `Session` conserva el arranque de Kad en `UDPPort`.
- Normaliza direcciones IPv4-mapped (`::ffff:a.b.c.d`) a `u32` para fuentes,
  contactos y respuestas firewall, y mapea destinos IPv4 al enviar desde el
  socket dual-stack, manteniendo compatibilidad con nodos IPv4.
- Tests: **558** (+3: recepción IPv4 por dual-stack con normalización y
  respuesta, fallback IPv4 con IPv6 bloqueado y recepción IPv4 en
  `KadService`); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256 `74d5d81f9df805634f2a84df9be4f39957371ef7ccc41b735279af348e1e8172`);
  release `v0.5.75` publicada en GitHub (commit `e5d50b9`, tag anotado), CI
  verde `53128806849`.
- `opi5` (ARM64) actualizado a `0.5.75` (SHA-256
  `e28a1ff63efc23f9018320279a336aff162dde4d4831661187a8d3d6503b6eae`,
  backup `prev84`): Kad `[::]:4672` dual-stack verificado (`ss` y `kad
  status`), servicio activo, web 302 `/login`, `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad shared:
  4 source(s), 21 keyword(s)`, `Disk free: 399.97 GB`, `lphant_status` por MCP
  OK, backups podados prev83/prev84.

## CD. Límite de escritura compartido `MaxWriteRate` (2027-01-01) — [x]

- Nueva propiedad `MaxWriteRate` (`float`, KB/s, `0` = ilimitado, default
  `0`; 52 claves en configs nuevas, grupo **Network** y unidad `KB/s` en la
  web). Las configs existentes sin la clave no se reescriben y quedan
  ilimitadas.
- `TokenBucket` compartido de escritura aplicado a escrituras de payload
  eDonkey (`WriteLimitedStore` sobre `PartFileStore`) e híbridas
  eDonkey/BitTorrent (`HybridFile` en ambas redes), recalculado en `tick` y
  `setconfig`; alcance documentado (torrents nativos de librqbit no
  interceptados).
- `status` muestra `Write limit`, `/metrics` expone
  `lphant_write_limit_bytes_per_second`/`lphant_write_bytes_total` y
  `/api/status` añade `write_limit_bytes_per_second`/`write_bytes`.
- Tests: **563** (+5); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings`
  verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `fc2ab4ef9ad7cd42ceeb8ca0acba1137581005c7bd89d3bc264092aeedc95e56`);
  release `v0.5.76` publicada en GitHub (commit `d3e0ad6`, tag anotado), CI
  verde `53130023686`.
- `opi5` (ARM64) actualizado a `0.5.76` (SHA-256
  `35d7ae3866e2de5c0e2a4f7b62ec204ab2b92b2562729c637066de646c37877c`,
  backup `prev85`): servicio activo, web 302 `/login`, `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad shared:
  4 source(s), 21 keyword(s)`, `Disk free: 399.97 GB`, `Write limit:
  unlimited`, `lphant_status` por MCP OK, backups podados prev84/prev85.

## CE. Preasignación opcional de `.part` e híbridos `PreallocateFiles` (2027-01-01) — [x]

- Nueva propiedad booleana `PreallocateFiles` (default `False`; 53 claves en
  configs nuevas), grupo **Files**. Las configs existentes sin la clave no se
  reescriben y quedan en modo sparse.
- `lphant_core::partfile::set_len_preallocated` intenta `posix_fallocate` para
  el rango completo en ficheros nuevos y cae a `set_len` sparse si el sistema
  o filesystem lo rechaza o falta espacio; `PartFileStore::open_with_preallocate`
  y `HybridFile::open_with_preallocate` solo preasignan al crear y nunca
  reasignan ni truncan ficheros reanudados.
- Integración en la persistencia de cola eDonkey
  (`save_to_dir`/`save_pending_to_dir` con variante `_with_preallocate`),
  descargas directas, `Ed2kConfig.preallocate_files` (worker de transferencia)
  y fichero híbrido compartido; se conservan fastresume, cancelación/borrado
  de `.part`+`.part.met` y la comprobación de espacio libre previa.
- Tests: **569** (+6: preasignación/fallback y reanudación en core,
  persistencia de cola eDonkey, creación/reanudación/borrado híbrido, ciclo de
  vida de `.part` con guard de disco y config legada); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `3e21ed9276bd327d9ac02366ddb7fa2983948fd95f7e6ec0cf356fc06e163eb2`);
  release `v0.5.77` publicada en GitHub (commit `f39a933`, tag anotado), CI
  verde `53131425476`.
- `opi5` (ARM64) actualizado a `0.5.77` (SHA-256
  `fbc9010d21678979939c7911c2c1978a1df2c596d86b5965c515c39e69cd4318`,
  backup `prev86`): servicio activo, web 302 `/login`, `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad shared:
  4 source(s), 21 keyword(s)`, `Disk free: 399.93 GB`, `Write limit:
  unlimited`, `lphant_status` por MCP OK, backups podados prev85/prev86.


## CF. Callback LowID en CLI y API REST (2027-01-01) — [x]

- Comando CLI `callback <client-id-u32|hex>` (decimal, `0x...` o hex sin
  prefijo) que solicita `CallBackRequest` (0x1C) al servidor conectado por el
  servicio eDonkey en segundo plano o por la conexión directa foreground, con
  timeout de 5 s, valida `CallBackRequested` (0x35, 6 bytes, IP/puerto no
  nulos), muestra `<ip>:<puerto>` y registra el error (`callback: ...` y
  `Session::callback_error`) si no hay servidor o la respuesta es inválida.
- API/servicio auxiliar: `Connection::request_callback_response` y
  `Session::request_callback`; `POST /api/v1/callback/{client-id}` autenticada
  reutiliza la allow-list/reenvío de `/control` y responde
  `{ok, command, result}`; `CallbackResponse::parse` rechaza IP/puerto cero.
- Tests: **574** (+5: parser decimal/hex/errores, callback directo con
  servidor mock, respuesta malformada/sin servidor, callback vía servicio
  eDonkey y API v1); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Alcance: NAT-T completo (agujeros UDP/buddy) queda fuera sin red real.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `03c994288bd461a56ffa263bd321d35d7aebf9d984c24a8a2e43517beff94d41`);
  release `v0.5.78` publicada en GitHub (commit `0f2165f`, tag anotado), CI
  verde `53132528031`.
- `opi5` (ARM64) actualizado a `0.5.78` (SHA-256
  `a53cd7dddc1fede79ee827ec0abdc65f6ecd1ff7cf2fc73d66939916361ab7f4`,
  backup `prev87`): servicio activo, web 302 `/login`, `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad shared:
  4 source(s), 21 keyword(s)`, `Disk free: 399.9 GB`, `Write limit:
  unlimited`, `lphant_status` por MCP OK, backups podados prev86/prev87.


## CG. Listener TCP de subida eDonkey dual-stack IPv6/IPv4 (2027-01-01) — [x]

- `Ed2kService` enlaza el listener TCP de subida con un socket dual-stack
  `[::]:puerto` (`IPV6_V6ONLY=0`, `SO_REUSEADDR` vía `socket2`) y cae a
  `0.0.0.0:puerto` si IPv6 no está disponible o no puede ser dual-stack; la
  dirección real se expone en `Ed2kService::listen_addr()`/`status`.
- Normaliza direcciones IPv4-mapped (`::ffff:a.b.c.d`) a IPv4 en
  `handle_upload_peer` antes de aplicar `IpFilter` y reputación, manteniendo
  compatibilidad de `Hello`/uploads IPv4.
- Alcance: el protocolo eDonkey transporta direcciones/IDs IPv4; los peers
  nativos IPv6 pueden conectar por TCP y quedan sujetos al IP filter IPv6, pero
  no hay enrutado/callback IPv6 global ni entrada de reputación IPv6.
- Tests: **579** (+5: normalización IPv4-mapped, conexión local IPv4/IPv6 por
  listener dual-stack, IP filter y reputación sobre peer IPv4-mapped y fallback
  IPv4); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `d9b04a1f5878e884fe3f40d09da5b6f476a52864df057d618f0c928c84ed6ca5`);
  release `v0.5.79` publicada en GitHub (commit `4b559ab`, tag anotado), CI
  verde `53133636612`.
- `opi5` (ARM64) actualizado a `0.5.79` (SHA-256
  `32d682f371b1edb3ebfae0fd761df6211f59d822037517cd2d1226e92a53ed60`,
  backup `prev88`): servicio activo, listener TCP de subida eDonkey `*:4662`
  dual-stack, web 302 `/login` (IPv4 e IPv6), `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad shared:
  4 source(s), 21 keyword(s)`, `Disk free: 399.86 GB`, `Write limit:
  unlimited`, `lphant_status` por MCP OK, backups podados prev87/prev88.


## CH. A4AF mínimo entre ficheros eDonkey (2027-01-01) — [x]

- Nuevo módulo `lphant_ed2k::a4af` con planificador determinista y límite
  compartido `A4afPeerLimit` de 2 swaps por peer: dispara con
  `NoUsefulBlocks` (sin chunk local sin reclamar o `FileStatus` del peer sin
  pieza necesaria) o `NoActiveSources` (sin fuente conectada) y elige otro
  fichero pendiente con fuente común y bloques útiles.
- `downloader` expone `prepare_peer_download_with_queue_callback` y
  `switch_peer_download_with_queue_callback` para conmutar una conexión
  encolada (`QueueRanking`) a otro fichero con `SetRequestFileId`/
  `StartUploadRequest` y validación de `FileState`/hashset.
- `Ed2kService` mantiene un registro de objetivos activos, escribe el progreso
  en el `.part` destino, emite `Completed` una sola vez y aplica
  cuarentena/reputación; la `UploadFairQueue` de subida queda intacta.
- Alcance: A4AF mínimo secuencial sobre una conexión ya encolada; sin
  descarga simultánea de varios ficheros ni transferencia de cola en
  servidor; el fichero original sigue su política normal de reintento.
- Tests: **585** (+6: planificador/triggers/fuente común/límite, conmutación
  de conexión con peer mock y servicio completo con dos peers mock);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `66f11a158314f52458cc9c718ace4cba9495c56b2796d7c14a2ba6219af8fa1f`);
  release `v0.5.80` publicada en GitHub (commit `f297df0`, tag anotado), CI
  verde `53134977242`.
- `opi5` (ARM64) actualizado a `0.5.80` (SHA-256
  `10990047927d58798f5d02a367e3ff06592f66926a396ce4461983a0d670e59a`,
  backup `prev89`): servicio activo, web 302 `/login` (IPv4/IPv6), `config.xml`
  intacto (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.82 GB`,
  `Write limit: unlimited`, `lphant_status` por MCP OK, backups podados
  prev88/prev89.


## CI. Auditoría final del roadmap (2027-01-01) — [x]

- Cola activa de `NEXT.md` vacía: todas las tareas `- [x]`; sin tareas
  bloqueadas ni gated pendientes.
- Documentación revisada y alineada (README, `engine/README.md`, ROADMAP,
  ROADMAP-REMAINING, NEXT, CHANGELOG) en `v0.5.81` y **585 tests**;
  `analysis/amule-transmission-study.md` actualizado con lo implementado y el
  backlog opcional restante.
- Verificación local autenticada: `/metrics` 200 Prometheus,
  `/api/v1/status` 200 JSON, `POST /api/v1/config/MaxConnections` 200/409,
  rutas sin sesión 302 `/login`; tests web/API/MCP en verde.
- Verificación `opi5` (solo lectura): `v0.5.80` activo, `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  listeners `*:4662`/`*:4711` dual-stack, web 302 IPv4/IPv6, `lphant_status`
  por MCP OK, backups `prev88`/`prev89` (2 de cada tipo).
- `git ls-files rust/` vacío (`rust/` no trackeado); todo el código de
  producción del workspace tiene tests y `./tests/all.sh` + `clippy
  -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `165e4a0f0294da7a0dae07bc19e1ef6a12c1720bfd96008205bb8b775eb1c021`);
  release `v0.5.81` publicada en GitHub (commit `79741fa`, tag anotado), CI
  verde `53135749826`.
- `opi5` (ARM64) actualizado a `0.5.81` (SHA-256
  `8c7205b61f88951f63cd1393b57ff90de9258bc8b8f6df28770d617f52be8d70`,
  backup `prev90`): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`), `HighID: True`, `Shared
  offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.82
  GB`, `Write limit: unlimited`, `lphant_status` por MCP OK, backups podados
  prev89/prev90.


## CJ. Instrumentación de arranque para rehashes y restauración BT (2027-01-01) — [x]

- `Session::startup_diag` registra decisiones de caché de `SharedFolders`
  (`exact`, `grace` por `mtime` de arranque, `miss`/hash y `deferred`), bytes y
  tiempo acumulados de hashing (`shared_hash_bytes`/`shared_hash_nanos`) y la
  restauración inicial de torrents BitTorrent (`bt_restore_nanos`,
  `bt_restore_torrents`, `bt_restore_state` y tiempo hasta dejar
  `initializing`). Se emiten logs `shared cache:`, `shared hash:` y
  `bt restore:` para diagnosticar el arranque en `opi5`.
- `status` añade la línea `Startup diag:`; `/metrics` expone
  `lphant_shared_hash_cache_hits_total{kind="exact|grace"}`,
  `lphant_shared_hash_misses_total`, `lphant_shared_hash_deferred_total`,
  `lphant_shared_hash_bytes_total`,
  `lphant_shared_hash_duration_seconds_total`,
  `lphant_bittorrent_restore_duration_seconds`,
  `lphant_bittorrent_restore_settled_seconds`,
  `lphant_bittorrent_restored_torrents` y
  `lphant_bittorrent_restore_state_info`; `/api/status` incluye
  `startup_diag`.
- Tests: **587** (+2: caché/gracia y contadores de bytes/tiempo hasheados;
  restauración BitTorrent con tiempo y estado inicial); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `1de7270d454b3627d9e90ee52021af6a9546fd47c2cb32a30e03fbd3801ef2a5`);
  release `v0.5.82` publicada en GitHub (commit `207df90`, tag anotado), CI
  verde `53144003680`.
- `opi5` (ARM64) actualizado a `0.5.82` (SHA-256
  `5b0cbec0b402878827295e48cfa158d77a18afd00419d6939edf34806c12b1a9`,
  backups prev90/prev91): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`), `lphant_status` por MCP OK y
  `Startup diag: shared cache exact=3 grace=1 miss=0 deferred=0; hashed 0 in
  0 ns; bt restore 290.3 ms (1 torrent(s), state initializing=1, settled
  495.0 ms)`; backups podados prev90/prev91.

## CK. Arreglo de rehash/relectura completa al reiniciar (2027-01-01) — [x]

- `SharedFolders` amplía la gracia de `mtime` que reutiliza el hash cacheado
  para el mismo `path+size`: mientras una restauración de BitTorrent está
  activa (hasta 6 h) y durante 120 s tras asentarse, el `mtime` tocado por
  `ensure_file_length` de librqbit no provoca un rehash del ISO de 193 GiB;
  cambios de tamaño o ediciones fuera de esa ventana siguen invalidando.
- Nuevo `lphant_bittorrent::inspect_fastresume_bitv`/`BtFastresumeReport`
  valida antes de restaurar que cada `.bitv` persistido tiene la longitud
  exacta de piezas (`ceil(pieces/8)`) de su `.torrent` hermano y que el hash
  coincide con el nombre; `BtSession::fastresume_report()` expone el resumen y
  el log `bt restore:` añade `fastresume bitv valid=N invalid=M`.
- Tests: **591** (+4: validez/`invalid` de `.bitv`, fastresume tras toque de
  `mtime` con bitfield intacto, gracia de `SharedFolders` con restore lento y
  matriz de ventanas de gracia); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `208489fd7f4e8ef6b7f2eac5d7e75b16e5b3617d5136237026b7d6b531563b82`);
  release `v0.5.83` publicada en GitHub (commit `fced791`, tag anotado), CI
  verde `53146356526`.
- `opi5` (ARM64) actualizado a `0.5.83` (SHA-256
  `5753a267fef0a041e7dd1db714999a0b2fe0a3eea893fc3751107c281fd73721`,
  backups prev91/prev92): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`), `lphant_status` por MCP OK,
  `read_bytes` 48,357,376 B a 1 s y 55,451,648 B a 5 s tras reiniciar
  (< 2 GB), CPU 1 s a 5 s, `fastresume bitv valid=1 invalid=0`, `shared cache
  exact=3 grace=1 miss=0 deferred=0; hashed 0 in 0 ns`, `Shared offered: 4` y
  `Kad shared: 4 source(s), 21 keyword(s)`; backups podados prev91/prev92.

## CL. Liberar page cache tras hashes secuenciales grandes (2027-01-01) — [x]

- Nuevo `lphant_core::page_cache`: `CACHE_ADVISE_MIN_BYTES = 16 MiB`,
  `should_advise`, `advise_sequential` (`POSIX_FADV_SEQUENTIAL`) y
  `advise_dontneed` (`POSIX_FADV_DONTNEED`) con `posix_fadvise` bajo
  `cfg(unix)` y no-op seguro en otras plataformas; los errores POSIX se
  convierten en `io::Error`.
- `lphant_core::ed2k::hash_file` aplica ambos avisos a ficheros grandes,
  manteniendo intacto el contenido, los descriptores abiertos, el hashing y el
  seeding; cubre el hashing de `SharedFolders` y los trabajos de fondo de la
  CLI.
- Tests: **595** (+4: umbral, avisos sobre fichero real, mapeo de errores POSIX
  y hash de fichero grande por la ruta con avisos); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `5555f97b636683ee88c633202c6088bef4158aa79e7a28ef4ff87cfbd335abce`);
  release `v0.5.84` publicada en GitHub (commit `69edf59`, tag anotado), CI
  verde `53147881383`.
- `opi5` (ARM64) actualizado a `0.5.84` (SHA-256
  `323cb27f3c0f8096814bd16f48a511595530b1026ce23af0e6e09739a18ad481`,
  backups prev92/prev93): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK, `MemoryCurrent` 804,921,344 B antes del
  despliegue y 91,758,592 B a 30 s tras reiniciar (pico 95,207,424 B;
  112,021,504 B tras podar backups), `read_bytes` 76,541,952 B, `Startup diag:
  shared cache exact=3 grace=1 miss=0 deferred=0; hashed 0 in 0 ns; bt restore
  64.9 ms (1 torrent(s), state initializing=1, settled 269.1 ms)`, `Shared
  offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)` y `HighID: True`;
  backups podados prev92/prev93.

## CM. Instantánea única de BitTorrent por tick (2027-01-01) — [x]

- `Session::tick` obtiene una sola instantánea de `BtSession::list()` y la
  reutiliza en ratio de siembra, seed idle, copia a incoming, scripts de
  finalización, totales de subida, límites de velocidad, emparejamiento
  automático, restauración/attachments y snapshot web (`bt_rows`, trackers y
  shared uploads). El refresco de fondo de la web deja de listar BitTorrent;
  el snapshot BT se actualiza desde `tick`.
- `BtTorrent::downloaded_and_checked_bytes`, `BtSession::list_calls`,
  `enforce_seed_ratio_from(&[BtTorrent], ratio)` y
  `transfer_activity_from(&[BtTorrent])`; `pause` comprueba estado por handle
  sin `list()` adicional.
- Tests: **596** (+1 CLI con todos los subsistemas activos verificando una
  única instantánea y snapshot web sobre vista inyectada; ratio desde
  snapshot sin `list()` extra); `fmt`/tests/`./tests/all.sh`/`clippy -D
  warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `2b95f1b36c2cf0b10ebb7b3ff2d759ae0b1cf77c71b967a66b9219667193a037`);
  release `v0.5.85` publicada en GitHub (commit `ab694f4`, tag anotado), CI
  verde `53149541642`.
- `opi5` (ARM64) actualizado a `0.5.85` (SHA-256
  `8611dd18630b5167e7db34675027a185fb0f2087788303fd5ca3d7a1ab18cbb5`,
  backups prev93/prev94): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK, `MemoryCurrent` 985,407,488 B antes del
  despliegue y 49,811,456 B a 1 s tras reiniciar (VmRSS 19,624 kB, 21 hilos),
  `Startup diag: shared cache exact=3 grace=1 miss=0 deferred=0; hashed 0 in
  0 ns; bt restore 49.2 ms (1 torrent(s), state initializing=1, settled
  252.8 ms)`, `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)` y
  `HighID: True`; backups podados prev93/prev94.

## CN. Socket de control/MCP resiliente (2027-01-01) — [x]

- Nuevo módulo `lphant_core::control` con `connect_with_retry`, `request`,
  `is_retryable`, `RETRY_INTERVAL` (25 ms) e `IO_POLL_INTERVAL` (100 ms):
  lectura/escritura en slices breves con reintento de
  `WouldBlock`/`Interrupted`/`TimedOut` hasta el deadline y error `TimedOut`
  limpio en vez de `Resource temporarily unavailable (os error 11)`.
- `daemon::serve` usa un hilo aceptador dedicado que drena conexiones sin
  bloquear y un hilo lector/escritor por conexión que entrega la orden al
  bucle principal por canal `mpsc`; un cliente lento o inactivo no bloquea
  `tick` ni a otros clientes. `ensure_not_running` trata un daemon ocupado
  como `AddrInUse` sin borrar socket/pid. `request_with_timeout` y el reenvío
  web delegan en el cliente compartido.
- Tests: **602** (+6: 3 core de clasificación/slices/timeout limpio, 2 CLI de
  16 clientes concurrentes y cliente inactivo, 1 web de 8 reenvíos
  concurrentes con respuestas lentas); `fmt`/tests/`./tests/all.sh`/`clippy
  -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `1cb561c2dada0de0abce2d27fcfaf9127dbb0c89606bee300a78ade9338a9242`);
  release `v0.5.86` publicada en GitHub (commit `030cb78`, tag anotado), CI
  verde `53151356126`.
- `opi5` (ARM64) actualizado a `0.5.86` (SHA-256
  `c0875f7e4960d318d47d70adfb55ae985bd739daf26def29336236fc899a6f4d`,
  backups prev94/prev95): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`), `MemoryCurrent` 995,680,256 B
  antes del despliegue y 35,749,888 B a 2 s tras reiniciar (VmRSS 22,428 kB,
  16 hilos, `read_bytes` 22,466,560 B); backups podados prev94/prev95.

## CO. Workers Tokio/librqbit acotados (2027-01-01) — [x]

- Nueva clave `BTWorkerThreads` (`int`, default `4`, rango `2..=4`, grupo
  **BitTorrent**, esquema de 54 claves); configs existentes sin la clave usan
  el default sin reescribirse.
- `resolve_worker_threads` (`MIN=2`, `MAX=4`, `DEFAULT=4`) y campos
  `BtConfig::worker_threads`/`BtSession::worker_threads()`; el runtime Tokio
  usa `worker_threads(n)`, `max_blocking_threads(n)` y `thread_name("lphant-bt")`,
  y `SessionOptions::runtime_worker_threads = Some(n)` acota las tareas
  `block_in_place` de librqbit. `Session::start_services` lee la clave de
  `config.xml`.
- Tests: **603** (+1: normalización `2..=4` y runtime con 2 workers);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `ebb7c44cc899032340e1d9eb9a68cf7f89f3475a138d84b6234561c1d096f4e9`);
  release `v0.5.87` publicada en GitHub (commit `b4e9aaf`, tag anotado), CI
  verde `53152431294`.
- `opi5` (ARM64) actualizado a `0.5.87` (SHA-256
  `044c6d59e7ca3784ceaab856dad4dbcf040b22a681d3f89ee7a36b4e08d2e5fe`,
  backups prev95/prev96): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`, sin `BTWorkerThreads` ->
  default 4, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`, seeding activo `Uploaded:458752`/
  `Upload Speed:97178`), hilos `23 -> 16` tras asentarse (`14 -> 8`
  `lphant-bt`/`tokio-rt-worker`), VmRSS 23,040 -> 17,220 kB a 2 s (20,500 kB
  a ~8 s), `MemoryCurrent` 544,890,880 B antes -> 41,750,528 B a 2 s
  (47,980,544 B a ~8 s), CPU 1.23 s/5 s, `read_bytes` delta 1,884,160 B/5 s;
  backups podados prev95/prev96.

## CP. Verificación final OPT-* (2027-01-01) — [x]

- Medición final en `opi5` sobre `v0.5.87`: antes de reiniciar
  `MemoryCurrent` 91,500,544 B, VmRSS 20,968 kB, 17 hilos; tras reiniciar
  `MemoryCurrent` 35,741,696 B a 1 s / 38,895,616 B a 10 s, VmRSS 20,064 kB,
  12 hilos (4 `lphant-bt`), CPU 0.50 s/5 s, `read_bytes` 26,329,088 B a 1 s
  y plano a 5/10 s; seeding activo (`Uploaded:458752`, `Upload Speed:97178
  B/s`), `HighID: True`, `Shared offered: 4`, `Kad shared: 4 source(s), 21
  keyword(s)`.
- Verificación web/API: `/metrics` autenticado 200 (38 líneas `lphant_*`),
  `/api/v1/status` 200 JSON, `/api/v1/config/MaxConnections` 200; sin sesión
  `/metrics` y `/api/v1/status` redirigen 302 a `/login`; `lphant_status` por
  MCP OK; `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`);
  backups podados a 2 por tipo. `analysis/amule-transmission-study.md` y docs
  actualizados; cola activa de `NEXT.md` vacía.
- Tests: **603** (sin cambios de código de producción);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `7fe18f80bb200bd4c7a43fd43ff6b5bc2bc3a6bd5fdbeb7b773efb943fe50a1e`);
  release `v0.5.88` publicada en GitHub (commit `93116dd`, tag anotado), CI
  verde `53153341579`.
- `opi5` (ARM64) actualizado a `0.5.88` (SHA-256
  `c3908438ce8b4371cf773921a5c35805d752487a9809d7b4811174390f50f038`,
  backups prev96/prev97): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`, seeding activo `Uploaded:1376256`/
  `Upload Speed:226851`), `MemoryCurrent` 13,991,936 B a 1 s y 21,291,008 B a
  10 s, VmRSS 20,420 kB, 16 hilos (8 `lphant-bt`; 4 tras asentarse), CPU
  0.44 s/5 s, `read_bytes` 5,386,240 B a 1 s y 8,220,672 B a 10 s; backups
  podados prev96/prev97.

## CQ. OPT-HASHSET-CACHE (2027-01-01) — [x]

- `lphant_core::ed2k::hash_file_parts` devuelve `FileHashes { file_hash,
  part_hashes }` reutilizando un único buffer de `PART_SIZE`; `hash_file`
  delega en ella.
- `SharedFolders` guarda los MD4 de partes en `shared_hashes.state`
  (`LPHFSH2`, decodificando también `LPHFSH1` sin partes) y los pasa a
  `Ed2kService::share_file_with_hashes`; `share_download` reutiliza
  `Download.chunk_hashes` completos.
- `SharedFile` cachea `Arc<[[u8; 16]]>` con path, tamaño registrado, tamaño
  real y mtime; `hashset_answer_packet` responde desde caché sin abrir ni leer
  el fichero, calcula una sola vez en miss y se invalida al cambiar
  path/tamaño/mtime. El handler de `HashSetRequest` persiste la caché
  calculada en el fichero compartido.
- Tests: **606** (+3) incluyendo caché sembrada, fichero modificado, cambio de
  path/tamaño, dos `OP_HASHSETREQUEST` consecutivos, respuesta multi-parte
  correcta y round-trip/legacy del sidecar.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `1353c293787be6cb74db1324dca2b09c2f34747495b1d56062d06724eb4ce0b4`);
  release `v0.5.89` publicada en GitHub (commit `42d8364`, tag anotado), CI
  verde `53200824539`.
- `opi5` (ARM64) actualizado a `0.5.89` (SHA-256
  `21dc6ff8ac8a0a377ddf2b285a91d0785ef0086be76f0cdc9cdec401bc8573f5`,
  backups binario prev97/prev98 y config prev96/prev97): servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:327680`, `Startup diag:
  shared cache exact=4 grace=1 miss=0 deferred=0; hashed 0 in 0 ns; bt
  restore 44.7 ms (1 torrent(s), state initializing=1, settled 249.1 ms)`);
  backups podados a 2 por tipo.

## CR. OPT-OPEN-FILES-PREAD (2027-01-01) — [x]

- Nuevo `lphant_ed2k::open_files` con `SharedOpenFileCache` LRU (16 entradas
  por defecto) y `SharedOpenFile::read_exact_at`; en Unix usa
  `FileExt::read_at` (`pread`) y mantiene fallback portable. `Ed2kService`
  guarda la caché y la pasa al listener de subidas; `share_file*`,
  `share_download` y `unshare_file` incrementan generación e invalidan la
  entrada.
- El bucle de subida ya no clona `SharedFile` ni llama a `File::open` por
  bloque: obtiene el descriptor de la caché LRU (validando path/tamaño/mtime),
  reutiliza un buffer de lectura por conexión y `upload_block_to_peer_cached`
  construye `SendingPart`/`SendingPartI64` sin allocating intermedio extra.
- Tests: **614** (+8: caché LRU/lectura concurrente/EOF y 4 de servicio de
  reutilización sin reapertura, fichero modificado y cambio de path,
  descompartir y lectura concurrente de dos peers); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `8e6b7d00b1fcbc73fb7b82b303c6e4696465c2c90714cfa314a96aa9d1e6069f`);
  release `v0.5.90` publicada en GitHub (commit `9a27b66`, tag anotado), CI
  verde `53202126751`.
- `opi5` (ARM64) actualizado a `0.5.90` (SHA-256
  `63654d9f1d1bb527b9d4dad63b469ab51a27f53653ed3dc2088cd866b57dda54`,
  backups binario prev98/prev99 y config prev97/prev98): servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.47
  GB`, `Write limit: unlimited`); backups podados a 2 por tipo.

## CS. OPT-UPLOAD-STATS-DEBOUNCE (2027-01-01) — [x]

- `Ed2kService` sustituye el mapa de contadores por un `UploadStats` en
  memoria compartido: cada bloque de subida solo suma bytes y marca `dirty`;
  no se escribe ni renombra `uploaded.stats` por bloque.
- El listener de subidas (bucle de 50 ms) y el propio bloque llaman a
  `flush_if_due(now)` con `UPLOAD_STATS_FLUSH_INTERVAL` de 1 s (campo interno
  `Ed2kConfig::upload_stats_flush_interval` para tests deterministas), y
  `Drop` fuerza `flush()` al parar el servicio para no perder contadores;
  `uploaded_for_file` lee la caché en memoria y el arranque recarga el fichero.
- Tests: **616** (+2: debounce/intervalo/recarga sin duplicar y volcado
  periódico con servicio en marcha; `serves_shared_files` verifica que no se
  escribe por bloque y que al parar se persiste); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `7c5c5f8aeb67d5e2b6595edd6ca89776813c8995684b3097ce931d411056d4af`);
  release `v0.5.91` publicada en GitHub (commit `eb99680`, tag anotado), CI
  verde `53203308061`.
- `opi5` (ARM64) actualizado a `0.5.91` (SHA-256
  `08f61bba70355f9051ba6be093f8224574f6e4e529f48e753df3a65fd125d1ea`,
  backups binario prev99/prev100 y config prev98/prev99): servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:3031040`,
  `Disk free: 397.43 GB`, `Write limit: unlimited`); backups podados a 2 por
  tipo.

## CT. OPT-MD4-FAST (2027-01-01) — [x]

- `lphant_core::md4` comprime cada bloque de 64 bytes directamente desde la
  porción de entrada sin copiarlo a un buffer temporal, carga las palabras
  little-endian directamente del bloque y desenrolla las tres rondas del
  compresor con funciones booleanas simplificadas (`F = d ^ (b & (c ^ d))`,
  `G = (b & c) | (d & (b | c))`, `H = b ^ c ^ d`), manteniendo los vectores
  RFC 1320 y el digest idéntico.
- Tests: **619** (+3: `optimized_matches_reference_across_lengths` frente a la
  implementación de referencia en 0–200 bytes y casos límite,
  `incremental_boundaries_match_reference` en todas las fronteras de
  `update`, y `optimized_compressor_outperforms_reference` con mínimo de 5
  muestras sobre 512 KiB; en debug la mejora medida es ~4,4× y en release
  ~1,3× sobre la referencia en bucle); `fmt`/tests/`./tests/all.sh`/`clippy
  -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `18a86e023471eee19313f5c7c623ec6db7a0771a13af69bd2389a28e3f93de2b`);
  release `v0.5.92` publicada en GitHub (commit `6988c3d`, tag anotado), CI
  verde `53204339449`.
- `opi5` (ARM64) actualizado a `0.5.92` (SHA-256
  `3ecdd8c7922d65a47ec3265d918b762b995f3d741e1f25df8e4c53f085a0419a`,
  backups binario prev100/prev101 y config prev99/prev100): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`, `Kad
  shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.38 GB`,
  `Write limit: unlimited`); backups podados a 2 por tipo.

## CU. OPT-WEB-SSE-POLL (2027-01-01) — [x]

- Home sustituye `setInterval(refreshStatus, 1000)` + `fetch('/api/status')`
  completo por `EventSource('/api/v1/events')`: cada evento `status` se aplica
  de forma incremental sobre los marcadores existentes de descargas, torrents,
  subidas, velocidades, peers, botones y firma de `auto_matches` (recarga solo
  si cambia la lista/identidad). `refreshStatus` guarda el último estado y se
  reaplica al volver a la pestaña; el `EventSource` reconecta automáticamente.
- Files elimina el `<meta http-equiv="Refresh">` de 5 s y usa el mismo SSE
  para actualizar el `uploaded` de cada compartido (con desglose
  `edk_uploaded`/`bt_uploaded`), el total, el contador y la prioridad si otro
  cliente la cambia, recargando solo si cambia la lista/identidad. El JSON de
  `shared` añade `edk_uploaded` y `bt_uploaded` de forma aditiva.
- Tests: **620** (+1: `sse_events_push_incremental_home_and_files_updates`
  comprueba el segundo evento `status` con `id` incremental y los datos
  actualizados de descargas/compartidos; actualizadas las aserciones de los
  scripts Home/Files para verificar `EventSource` y ausencia de polling);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `312cfb96dae78777b1d03daeba6036bfe78a8f3215a0453815e8c6842ab68f10`);
  release `v0.5.93` publicada en GitHub (commit `cd48692`, tag anotado), CI
  verde `53205481090`.
- `opi5` (ARM64) actualizado a `0.5.93` (SHA-256
  `15117f7afc4da40d9d28bc64413ccfa6d89f1bc03641b0be0c2669e2eb0b572c`,
  backups binario prev101/prev102 y config prev100/prev101): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`, `Kad
  shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.35 GB`,
  `Write limit: unlimited`); backups podados a 2 por tipo.

## CV. OPT-WATCH-INOTIFY (2027-01-01) — [x]

- Nuevo `WatchBackoff` en `Session` (`WATCH_POLL_INITIAL` 2 s,
  `WATCH_POLL_MAX` 30 s): el intervalo se duplica en cada sondeo sin cambios
  y vuelve a 2 s en cuanto hay un alta, borrado, renombrado o cambio de
  metadata; también se reinicia al cambiar `SharedFolders`, `BTWatchDir` o
  `BTAutoaddTorrents`.
- `refresh_shared_folders_if_changed` y `poll_bt_watch_dir` usan el backoff
  adaptativo como fallback de polling (sin dependencias nuevas ni inotify);
  un directorio de vigilancia ilegible/movido conserva el sondeo rápido y el
  escaneo/sincronización de compartidos mantiene la caché, el defer de
  ficheros grandes y la detección de renombrados/borrados.
- Tests: **623** (+3: `watch_backoff_grows_to_cap_and_resets`,
  `shared_folders_watch_backs_off_and_resets_on_changes` y
  `bt_watch_dir_backoff_detects_add_change_rename_and_remove`);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `0da5c038ebc353a9c74759df9d306cea8aa3361ecc2117cecf51bbfa062a2de3`);
  release `v0.5.94` publicada en GitHub (commit `d6d1891`, tag anotado), CI
  verde `53206490790`.
- `opi5` (ARM64) actualizado a `0.5.94` (SHA-256
  `4d687da209b5735b71f123effdb679ce8c38cfdccba612892039c84d1a6143fd`,
  backups binario prev102/prev103 y config prev100/prev101): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.31
  GB`, `Write limit: unlimited`); backups podados a 2 por tipo.

## CW. OPT-FINAL-VERIFY-2 (2027-01-01) — [x]

- Medición final en `opi5` (ARM64, `v0.5.94`, mismo código que `v0.5.95`)
  con seeding BitTorrent activo (~1,0 MB/s): CPU 1,12 s/5 s (0,50 s/5 s en
  reposo de la ronda anterior), VmRSS 23.648 kB (VmHWM 32.844 kB), 17 hilos
  (8 `lphant-bt`, 2 `lphant-engine`, 1 `futures-timer`, 1 `lphant-control-`,
  1 `lphant-ed2k`, 1 `lphant-ed2k-upl`, 1 `lphant-kad`, 1 `lphant-web`, 1
  `lphant-web-refr`), `MemoryCurrent` 239.214.592 B (anon 14.987.264 B; page
  cache de lectura de seeding 219.480.064 B), `read_bytes` 7.249.920 B/5 s y
  `Startup diag: shared cache exact=8 grace=1 miss=1 deferred=0; hashed 82 in
  109.4 us; bt restore 34.5 ms (1 torrent(s), state initializing=1, settled
  245.8 ms)`. El único miss/hash de 82 B correspondió a `uploaded.stats` tras
  la prueba de subida.
- `status` y MCP: `HighID: True`, `Downloaded:206358904832` (BT),
  `Uploaded:191434752` (EDK 184.320 + BT 191.250.432), `Upload Speed:1039895
  B/s` (BT), `Port mapping: NAT-PMP` activo, `Shared offered: 5`, `Kad shared:
  5 source(s), 29 keyword(s)`, `Disk free: 397.33 GB`, `Write limit:
  unlimited`; MCP `initialize`/`tools/list` (22 herramientas) y
  `lphant_status` OK.
- Hashset eDonkey verificado contra el listener TCP `4662`: `HashSetRequest`
  para el ZIP de 143.010.883 B (`4548b7b3…d5bd06a`) devuelve 15 partes
  (258 B de payload) con MD4 raíz correcto; el EPUB de 4.673.817 B
  (`9326537c…2d116356`) devuelve una parte (count 0), ambos servidos desde la
  caché sin miss adicional.
- Subida eDonkey verificada con `SetRequestFileID`/`StartUploadRequest`/
  `RequestParts` del bloque `0..184320` del EPUB: `SendingPart` idéntico byte a
  byte al fichero compartido, `Uploaded` EDK +184.320 y `uploaded.stats`
  volcado con debounce (~1 s) como `9326537c…2d116356 184320`.
- Web/API: `/metrics` 200 autenticado (38 líneas `lphant_*`),
  `/api/v1/status` 200 JSON (`version` `0.5.94`, `downloads`/`bittorrent`/
  `shared`/`servers`/`startup_diag`), SSE `/api/v1/events` 200 con evento
  `status` incremental `id: 1`; sin sesión `/metrics`, `/api/v1/status` y `/`
  redirigen 302 `/login` en IPv4 e IPv6; `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`) y
  backups podados a 2 por tipo.
- Cierre documental: `analysis/amule-transmission-study.md`, `README.md`,
  `engine/README.md`, `ROADMAP.md`, `ROADMAP-REMAINING.md`, `CHANGELOG.md`
  y `NEXT.md` actualizados; **623 tests** (sin cambios de producción),
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `e0be54eb7764d09815f32fa0af8c855eae8726600d22c2722c564f55e594ce93`);
  release `v0.5.95` publicada en GitHub (commit `bfeb935`, tag anotado), CI
  verde `53207933901`.
- `opi5` (ARM64) actualizado a `0.5.95` (SHA-256
  `1b8da37372371b0e5310fc190dfb0a6eae2bc5a6e130eb9bf91fc86d672cf7e5`,
  backups binario prev103/prev104 y config prev101/prev102, podados a 2):
  servicio activo, web 302 `/login` (IPv4/IPv6), `/metrics` autenticado 200
  (38 líneas `lphant_*`), `/api/v1/status` 200 (`version` `0.5.95`,
  `shared: 5`, `bittorrent: 1`), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`) y
  `lphant_status` por MCP OK (`HighID: True`, `Uploaded:16023552`,
  `Shared offered: 5`, `Kad shared: 5 source(s), 29 keyword(s)`, `Startup diag:
  shared cache exact=4 grace=1 miss=0 deferred=0; hashed 0 in 0 ns; bt restore
  35.0 ms (1 torrent(s), state initializing=1, settled 247.2 ms)`); tras
  reiniciar CPU 1,38 s/5 s, VmRSS 22.264 kB, 17 hilos (8 `lphant-bt`),
  `MemoryCurrent` 70.926.336 B (anon 11.153.408 B; page cache 58.269.696 B) y
  `read_bytes` 57.995.264 B.

## CX. FIX-DIAG-SPAM (2027-01-02) — [x]

- `SharedFolders` congela `Startup diag` (`shared_cache_exact/grace/miss/
  deferred`, `shared_hash_bytes/nanos`) tras la primera pasada; los rescans
  periódicos y la finalización de jobs de hash posteriores actualizan
  `SharedCacheRuntimeStats` sin incrementar el diagnóstico de arranque.
- `SharedCacheLogState` registra `shared cache: ...` una vez por arranque o
  cuando cambia el resumen de decisiones, suprimiendo escaneos idénticos cada
  2 s; `status`/`/metrics`/`/api/status` conservan los contadores de arranque.
- Tests: **625** (+2: `shared_cache_log_state_suppresses_unchanged_scans` y
  `later_shared_folder_ticks_do_not_grow_startup_diag_or_repeat_logs`);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- Release: `v0.5.96` publicada en GitHub (commit `a3c2fd4`, tag anotado,
  CI verde `53296848121`) con paquete `lphant-engine-20270102.tar.gz`
  (SHA-256
  `d30f6e0a1f89df7cbbe3e26aaeca1e0bc6d4ed882efbc5c7982287b6f3e7c7df`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `5b93dc0d15eabf855e264518ab2e146f85d60141ed77f0890fdab86478006184`,
  backups binario prev105 y config prev103/prev102, podados a 2), servicio
  activo, web 302 `/login` (IPv4/IPv6), `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `a28dcc83986637d4dfbfebc04e2f7be602de4accf98a3cce78285bae3217f83c`, rutas
  `/multimedia/lphant` y `/multimedia/lphant/temp`), `lphant_status` por MCP
  OK (`HighID: True`, `Shared offered: 18`, `Kad shared: 17 source(s), 118
  keyword(s)`, `Startup diag: shared cache exact=18 grace=0 miss=0
  deferred=0; hashed 0 in 0 ns; bt restore 33.3 ms (0 torrent(s), state none,
  settled 33.3 ms)`) y un único `shared cache: ...` en journal del proceso
  nuevo tras ticks posteriores (sin repeticiones).
