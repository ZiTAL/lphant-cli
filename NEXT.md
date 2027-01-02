# NEXT — cola del bucle de cierre (T20–T34)

Una tarea atómica por iteración. El bucle es `scripts/roadmap-loop.sh` y el
contexto completo está en `ROADMAP-REMAINING.md`.

## Cola activa del loop (2027-01-01)

Cada tarea `- [ ]` es un bloque atómico: implementación + tests + release/deploy. El bucle debe tomar siempre la primera `- [ ]`, completarla y marcarla `[x]` solo tras CI verde y despliegue verificado en `opi5`.

- [x] FIX-DIAG-SPAM — El diagnóstico de arranque `Startup diag` no debe acumular los escaneos periódicos de `SharedFolders` (`exact/grace/miss/deferred`, bytes/tiempo hasheados deben quedar congelados en el arranque/primera pasada) ni escribir `shared cache: ...` en journal cada 2 s cuando no cambia nada. Registrar solo cambios reales o una vez por arranque, mantener contadores útiles en `status`/métricas y añadir tests de que ticks posteriores no incrementan el diagnóstico ni generan logs repetidos.
- [x] OPT-HASHSET-CACHE — Cachear los hashes de partes eDonkey por fichero compartido: `hashset_answer_packet` no debe releer el fichero completo ni asignar `PART_SIZE` por parte en cada `OP_HASHSETREQUEST`. Reutilizar los MD4 de partes calculados por `hash_file`/`SharedFolders` (ampliar caché/sidecar o lazy cache por hash de fichero), invalidar al cambiar path/size/mtime, y añadir tests de caché, fichero modificado y respuesta hashset correcta.
- [x] OPT-OPEN-FILES-PREAD — Caché LRU de ficheros compartidos abiertos en `Ed2kService` y lectura con `pread`/`read_at` sin `File::open` por cada bloque de 184 KB; evitar clonar `SharedFile` completo por bloque y reutilizar buffers de lectura. Tests de lectura concurrente, invalidación al descompartir/cambiar fichero y envío correcto de bloques.
- [x] OPT-UPLOAD-STATS-DEBOUNCE — No persistir `uploaded.stats` (tmp+rename) tras cada bloque de subida: acumular en memoria, volcar cada 1–2 s y al parar el servicio, con test de que no se pierde el contador y no se escribe por bloque.
- [x] OPT-MD4-FAST — Optimizar `lphant-core::md4`: evitar copia por bloque de 64 bytes y desenrollar rondas/simplificar el compresor manteniendo vectores de prueba RFC y comparación de rendimiento; ideally 1.5–2× más rápido en hashing de ficheros grandes.
- [x] OPT-WEB-SSE-POLL — Reducir el polling web: sustituir `setInterval(refreshStatus, 1000)` + `/api/status` completo por SSE `/api/v1/events` o endpoint ligero/ETag con actualización incremental de Home/Files; tests de actualización y compatibilidad con el JS actual.
- [x] OPT-WATCH-INOTIFY — Añadir vigilancia inotify en Linux o backoff adaptativo para `SharedFolders` y `BTWatchDir` (2 s → 30 s sin cambios), manteniendo detección de altas/borrados/renombrados; tests de fallback y escaneo.
- [x] OPT-FINAL-VERIFY-2 — Medición final en `opi5` tras las optimizaciones (CPU, RSS, hilos, `/metrics`, `status`, hashset eDonkey, subida, web) y cierre documental de la cola.
- [x] OPT-REHASH-DIAG — Instrumentar el arranque para localizar la lectura/rehash de ~210 GB del ISO GTA en `opi5`: registrar decisiones de caché de `SharedFolders` (hit exacto, gracia de `mtime`, miss/hash), bytes y tiempo hasheados, y el tiempo/estado inicial de restauración de torrents BitTorrent. Exponer contadores útiles en `status` o `/metrics` si es viable; tests de aceptación de caché/gracia y de los contadores.
- [x] OPT-REHASH-FIX — Eliminar la relectura/rehash completo del ISO de 193 GiB en cada reinicio: aprovechar correctamente `.bitv`/`session.json` de librqbit y/o el hash cacheado de `SharedFolders` cuando `path+size` coincidan y el `mtime` lo haya tocado el reinicio. Aceptación en `opi5`: tras reiniciar el servicio, `read_bytes` delta < 2 GB, CPU de arranque baja y `Shared offered`/Kad/BitTorrent siguen correctos; tests deterministas del caso de caché y fastresume.
- [x] OPT-FADVISE-CACHE — Liberar page cache tras hashes secuenciales grandes (usar `posix_fadvise(POSIX_FADV_SEQUENTIAL/DONTNEED)` en `lphant-core`/CLI tras leer ficheros enormes) sin afectar seeding; medir `MemoryCurrent` en `opi5` y añadir tests/portabilidad segura (`cfg(unix)`).
- [x] OPT-TICK-BT-SNAPSHOT — Obtener una sola instantánea de `BtSession::list()` por `tick` y reutilizarla en seed ratio, seed idle, copy incoming, scripts, totales y snapshot web; evitar recorridos/locks repetidos y añadir test de que los subsistemas usan la misma vista.
- [x] OPT-CONTROL-RETRY — Corregir `Resource temporarily unavailable (os error 11)` en el socket de control/MCP cuando el proceso está ocupado (reintentos breves/aceptación bloqueante o hilo dedicado), con tests de concurrencia y sin bloquear el bucle principal.
- [x] OPT-TOKIO-WORKERS — Acotar workers del runtime de librqbit/Tokio a un valor razonable (2–4 o configurable) para 25 hilos actuales en `opi5`, manteniendo rendimiento de seeding; medir RSS/CPU/hilos y añadir tests/config si aplica.
- [x] OPT-FINAL-VERIFY — Medición final en `opi5` antes/después: CPU, RSS, `MemoryCurrent`, `read_bytes` tras reinicio, `/metrics`, `status`, API v1, MCP y backups; actualizar `analysis/amule-transmission-study.md`/docs y cerrar la cola de optimización.
- [x] API-V1-CONTROL — API REST `/api/v1` autenticada para control: `POST /api/v1/downloads/{index}/{stop|resume|cancel}`, `POST /api/v1/bittorrent/{id}/{pause|resume|remove}` (body opcional `{"delete_files":bool}`), `POST /api/v1/connect/{index}` y `POST /api/v1/disconnect`. Reutilizar la allow-list/reenvío de `/control` (socket daemon o cola foreground), devolver JSON `{ok, command, result}` con códigos 200/202/400/404/405/409, sin abrir comandos nuevos fuera de la allow-list. Tests HTTP de auth, acciones válidas/inválidas y daemon/foreground.
- [x] API-V1-SHARED-SERVERS — API REST `/api/v1` autenticada para `POST /api/v1/shared/{hash}/priority` (`{"priority":0|1|2|3|5}`), `POST /api/v1/servers/refresh`, `POST /api/v1/servers/load` (JSON con `url` o multipart/body `server.met` reutilizando los handlers existentes) y `POST /api/v1/config/{key}` (`{"value":"..."}`) limitado a claves existentes no readonly y sin `RemotePassword`. Respuestas JSON consistentes y tests de validación/errores.
- [x] WEB-DUALSTACK — `Session::start_web`/`WebServer::bind` deben intentar listener dual-stack IPv6/IPv4 (`[::]:port`) con fallback a `0.0.0.0:port`, exponiendo la dirección real; test local de conexión IPv4 y IPv6 cuando esté disponible y mantener todos los tests web existentes.
- [x] KAD-DUALSTACK — `KadService::start`/`KadNode` deben intentar bind UDP dual-stack `[::]:port` con fallback IPv4; normalizar direcciones IPv4-mapped (`::ffff:a.b.c.d`) a `u32` para fuentes/contactos y mantener compatibilidad con nodos IPv4. Tests de recepción IPv4 a través de socket dual-stack y fallback.
- [x] DISK-WRITE-BUDGET — Añadir configuración `MaxWriteRate` (float KB/s, `0` = ilimitado; agrupar en Network, unidad KB/s) con limitador de escritura compartido para descargas eDonkey e híbridas/BitTorrent, aplicado en `tick`/setconfig y visible en `status` y `/metrics`. Tests de cálculo del limitador, token bucket y configuración.
- [x] DISK-PREALLOC — Añadir configuración booleana `PreallocateFiles` (default `False`, grupo Files): al crear `.part`/ficheros híbridos nuevos preasignar el tamaño completo cuando esté activo, conservar sparse/incompleto seguro y no romper fastresume, cancelación ni límites de disco. Tests de creación, reanudación y borrado.
- [x] NATT-CALLBACK-CLI — Exponer el callback LowID existente en CLI (`callback <client-id-u32>` o hex) y API/servicio auxiliar: solicita `CallBackRequest` al servidor conectado, valida `CallBackRequested`, muestra IP/puerto y registra error si no hay servidor. Tests con servidor mock y parser de comandos; documentar que NAT-T completo (agujeros UDP/buddy) queda fuera si no hay red real.
- [x] IPV6-ED2K-DUALSTACK — Listener TCP de subida eDonkey dual-stack IPv6/IPv4 con fallback IPv4 y normalización de peers IPv4-mapped; aplicar `IpFilter`/reputación sobre la IPv4 normalizada, mantener compatibilidad de `Hello`/uploads IPv4 y añadir test de conexión local. Documentar límites del protocolo eDonkey IPv4 para peers nativos IPv6.
- [x] A4AF-SWAP — Implementar A4AF mínimo en `ed2k`: cuando un peer encolado para un fichero no tenga bloque/parte útil o el fichero haya quedado sin fuentes activas, reutilizar su conexión/fuente para otro fichero pendiente con fuentes comunes, con límite por peer y sin romper la cola justa de subida. Tests con peers mock y documentación del alcance.
- [x] ROADMAP-FINAL-AUDIT — Auditoría final del roadmap: comprobar cola vacía, README/CHANGELOG/ROADMAP/NEXT coherentes, `status`/`/metrics`/API v1, MCP y backups `opi5`; actualizar `analysis/amule-transmission-study.md` y docs de cierre; no dejar código sin tests ni `rust/` trackeado.

Estado actual (2027-01-02): **625 tests** en `main` (455 en `v0.5.21`, 414 en
`v0.5.18`, 395 en `v0.5.17`); todas las tareas autónomas (T20–T44), la
primera ronda de optimización OPT-* y `FIX-DIAG-SPAM` (diagnóstico de
arranque de `SharedFolders` congelado tras la primera pasada y log
`shared cache:` solo en la primera pasada o cambios reales) están completas,
y en la cola activa
**`OPT-HASHSET-CACHE`**, **`OPT-OPEN-FILES-PREAD`**,
**`OPT-UPLOAD-STATS-DEBOUNCE`**, **`OPT-MD4-FAST`**,
**`OPT-WEB-SSE-POLL`** y **`OPT-WATCH-INOTIFY`** ya están completadas
(caché de MD4 de partes en `SharedFolders`/`SharedFile` con invalidación por
path/tamaño/mtime y respuesta `OP_HASHSETREQUEST` sin releer el fichero, caché
LRU de ficheros compartidos abiertos en `Ed2kService` con lectura
`pread`/`read_at`, invalidación al descompartir/cambiar fichero y buffer de
lectura reutilizado por conexión, contadores de subida en memoria con volcado
debounced de `uploaded.stats` cada segundo y al parar el servicio, compresor
MD4 sin copia por bloque con rondas desenrolladas y tests de
equivalencia/rendimiento, y Home/Files actualizados incrementalmente por SSE
`/api/v1/events` sin polling de `/api/status` ni recarga periódica, y backoff
adaptativo de sondeo 2 s → 30 s para `SharedFolders`/`BTWatchDir` con reset
inmediato en altas/borrados/renombrados); **`OPT-FINAL-VERIFY-2`** también
está completada, por lo que **la cola activa queda vacía** (sin tareas
`- [ ]`). **`v0.5.96`**
está publicada en GitHub y desplegada en `opi5` (ARM64); la verificación
final (**`v0.5.95`**, mismo código que `v0.5.94`) dejó con seeding activo
(~1 MB/s) CPU 1,12 s/5 s, VmRSS ~23,6 MB, 17 hilos (8 `lphant-bt`),
`MemoryCurrent` 239 MB (anon ~15 MB + 219 MB de page cache de seeding),
`read_bytes` 7,25 MB/5 s, `Startup diag` exact=8/grace=1/miss=1/hashed 82 B,
hashset eDonkey de 15 partes con MD4 raíz verificado, subida eDonkey de
184.320 B con `uploaded.stats` debounced, `/metrics` (38 líneas
`lphant_*`)/`status`/API v1/SSE/MCP, `config.xml` intacto y backups a 2; la
verificación anterior (**`v0.5.88`**) dejó 12 hilos/4 `lphant-bt`, VmRSS
~20 MB, `MemoryCurrent` ~38,9 MB, `read_bytes` ~26,3 MB plano, CPU 0.50 s/5 s,
seeding activo y `/metrics`/API v1/MCP/backups, además de workers
Tokio/librqbit acotados a 2–4 (`BTWorkerThreads`,
`max_blocking_threads`, `runtime_worker_threads` de librqbit e hilos
`lphant-bt`), del socket de control/MCP resiliente cuando el proceso está
ocupado (`lphant_core::control` con reintentos por slices y timeout limpio,
hilo aceptador dedicado y hilo lector/escritor por conexión que encola
órdenes al bucle principal), y de una única instantánea de
`BtSession::list()` por `tick`
reutilizada en ratio/seed idle, copy incoming, scripts, totales, límites y
snapshot web, además de la liberación de page cache tras hashes secuenciales
grandes (`lphant_core::page_cache` con `posix_fadvise` `SEQUENTIAL`/`DONTNEED`
para ficheros de 16 MiB+, no-op fuera de Unix y sin afectar seeding), el
arreglo de rehash/relectura al reiniciar (`SharedFolders` reutiliza el hash
cacheado también tras restores lentos de BitTorrent y valida `.bitv` de
librqbit con `inspect_fastresume_bitv`/`fastresume_report`), la
instrumentación de arranque (`Startup diag:` en `status`, contadores en
`/metrics` y `startup_diag` en `/api/status`) y la cola de optimización
`OPT-*` activa; además, **`v0.5.81`** quedó desplegada en `opi5`
(ARM64) con auditoría final del roadmap y cola vacía, A4AF mínimo en eDonkey (reutilización de conexión encolada para
otro fichero pendiente con fuente común, 2 swaps por peer y alcance
secuencial), listener TCP de subida eDonkey dual-stack IPv6/IPv4 (`[::]:4662`
con fallback IPv4) y normalización IPv4-mapped para IP filter/reputación
(límite documentado: eDonkey no transporta IPv6 nativo), callback LowID en CLI/API (`callback <client-id-u32|hex>` y `POST /api/v1/callback/{client-id}`, NAT-T completo fuera de alcance), preasignación opcional `PreallocateFiles` (`posix_fallocate` con fallback sparse), límite de escritura compartido `MaxWriteRate` (`status`/`/metrics`), la API REST `/api/v1` autenticada de control, prioridades de compartidos, servidores y configuración, listeners dual-stack IPv6/IPv4 web, BitTorrent y Kad, `BTCompletedScript`, `BTSeedIdleTimeout`, `BTCopyToIncoming`, PCP, persistencia de notas (`file_notes.state`), notas Kad y comentarios/ratings eDonkey, descarga `Range` de compartidos, `/api/v1/events` SSE, límites alternativos programables, `BTWatchDir`, ratio de siembra `BTSeedRatio`, `/metrics` Prometheus, comprobación de espacio libre, reputación de peers por corrupción y `GlobalSourceScheduler` (presupuesto/gaps por servidor y TTL
30 min Kad/15 min UDP); `v0.5.53` dejó la publicación de compartidos en
eDonkey/Kad e IP filter/blocklist
(`v0.5.52` dejó el **port forwarding NAT-PMP/UPnP IGD**; `v0.5.51` dejó `/bittorrent` revertido a alias de Home; `v0.5.50` había añadido
página dedicada, revertida; `v0.5.49` dejó **MCP de 22 herramientas**; `v0.5.48` dejó los reintentos de LowID al arrancar; `v0.5.47` dejó **Download all** en **Search**; `v0.5.46` dejó **Status** pulido;
`v0.5.45` dejó la tabla de **Servers**
simplificada; `v0.5.44` dejó la espera en
cola de peers eDonkey (`QueueRanking` hasta 300 s); `v0.5.43` dejó `MaxUploadRate` default a 1024 KB/s y poda de backups;
`v0.5.42` dejó el MCP ampliado a 16 herramientas; `v0.5.41` dejó el respaldo de
fuentes por UDP global (`GlobalGetSources`); `v0.5.40` dejó el servidor **MCP real** (`lphant-engine --mcp`); `v0.5.39` dejó la
velocidad **Uploading** de **Detalles** sincronizada con la fila de
**Home → Uploads**; `v0.5.38` dejó el error de descarga solo en **Detalles**;
`v0.5.37` dejó la
consulta inmediata de fuentes al servidor desde **Search** y errores de
cuarentena conservados; `v0.5.36` dejó **Home**
refrescándose cada 1 s y **Uploading** en vivo; `v0.5.35` dejó **Home → Uploads** con **Uploading** en lugar de los bytes
acumulados; `v0.5.34` dejó la caché de `SharedFolders` tolerante al
`mtime` tocado al reiniciar; `v0.5.33` dejó **Config** simplificada sin códigos crudos, badges de tipo ni
títulos duplicados; `v0.5.32` dejó `SharedFolders` compartiendo ficheros
grandes cacheados en el primer escaneo y hasheando los nuevos en segundo
plano; `v0.5.31` dejó
**Files** sin caché y auto-refrescada cada 5 s para mostrar los ficheros
propios en `SharedFolders`; `v0.5.30` dejó los controles de orden de
**Search** con iconos de flecha; `v0.5.29` dejó **Search** sin texto de ayuda, sin
placeholder `ubuntu`, sin botón **Apply** y con **Results per page**
auto-aplicado; `v0.5.28` dejó la Home **Add** sin desplegables; `v0.5.27` sumó en Files Uploaded eDonkey + BitTorrent
persistente; `v0.5.26` añadió i18n completa en/es/eu/fr; `v0.5.25` el alta
unificada por enlace y la subida de `.torrent`; `v0.5.24`
añadió la Home responsive sin scroll horizontal; `v0.5.23` el botón de info
con scroll; `v0.5.22` `HybridListenPort` / `--hybrid-port`, 42 claves, la Home
simplificada y la cross-network automática)
(híbrido real eDonkey + BitTorrent, ampliación BitTorrent con UDP/DHT/seeding,
matcher cruzado automático CLI+web, Home simplificada con **Detalles** por
elemento y diagnóstico de trackers/DHT BitTorrent;
incluye la cuarentena de fuentes muertas eDonkey/Kad y la cola justa de subida
de `v0.5.18`, la subida eDonkey sin locks globales de `v0.5.17`, la caché
persistente de hashes de `SharedFolders` y la corrección de `v0.5.14` con el
pipeline adaptativo). `UploadFairQueue` aplica tope de 256 bloques, round-robin
y cancelación por peer. Incluye fastresume de librqbit, límites BT/eDonkey,
diagnóstico por peer de BitTorrent (`peers` en API y tabla **Torrent peers** en
Home con cliente/estado/fetched/uploaded) y pipeline eDonkey adaptativo
RTT/BDP (3–24 bloques, hasta 3 rangos por `RequestParts`), además de los fixes
de `v0.5.12`/`v0.5.13`.
T42, T41g y **T41f** quedaron completadas: T41f recibió la firma visual del
usuario el 2026-12-23 tras corregir el color del botón **Save** de **Change web
password** al azul primario (sin `secondary`). No queda ninguna tarea gated.
`v0.5.11` incluye los fixes post-`v0.5.10`: poda de `.part` huérfanos y
limpieza de fallos de descarga directa (`75dce63`, `8821647`), Logout oculto
sin contraseña y contraseña web en Config → Others con Set/Change, pestañas
Advanced/Other fusionadas y controles en una fila (`e746962`, `03fa8da`,
`f2a8737`, `86240dd`), refresco en caliente de `SharedFolders` (`03fa8da`) y
**eDonkey Username** editable desde Config → eDonkey / Kad (Status solo
lectura). `v0.5.10` incluye los fixes post-`v0.5.9`, el refactor web, la
alineación del toolbar y la limpieza de `shared` fantasma. Suite actual:
**455 tests** en verde.

### Post-v0.5.18 — híbrido real (2026-12-24)
- Nuevo crate `hybrid` + `SharedDownload` en `ed2k`: `attach` empareja un
  torrent v1 single-file con un elink de igual tamaño/nombre y descarga ambas
  redes en un único `.part` con verificación cruzada MD4/SHA-1, aborto por
  mismatch, persistencia `.hybrid.state` para reinicio, `detachelink`,
  `stbt`/`resubt`/`sted`/`resued` y progreso en la cola normal.
- Worker BT híbrido propio sobre `lphant-bittorrent`: trackers HTTP y UDP,
  `announce-list`, lookup DHT vía librqbit, magnet resuelto por librqbit,
  listener TCP propio de seeding con `Bitfield`/`Unchoke`/`Request`/`Piece`,
  evento `Completed` y worker que sigue sembrando tras completar; `attach`
  pendiente para metadatos aún no listos.
- **Matcher cruzado eDonkey/Kad ↔ BitTorrent** (`lphant-hybrid::matching` +
  CLI/web): tamaño exacto > 0, nombre normalizado `High`/`Medium`, enlaces
  ed2k con hash mayúscula y validación de nombre de `HybridSpec` alineada;
  `match-torrent <torrent_id> [query]`, `match-torrent ed2k|kad <index>
  [--torrent <path>]`, `match-attach [torrent_id] <candidate_index>`; fuentes
  torrents gestionados + `.torrent` local; multi-fichero no adjuntable; nunca
  auto-adjunta. Web con **Find torrent**, **Find eDonkey** y tabla **Cross-
  network matches** con **Attach**, recarga de primer plano y socket daemon.
  Docs actualizadas (`CHANGELOG.md`, `README.md`, `engine/README.md`,
  `ROADMAP.md`, `ROADMAP-REMAINING.md` sección U, `NEXT.md`).
- **Diagnóstico de trackers/DHT BitTorrent**: stats DHT de librqbit y
  trackers configurados por torrent (URLs saneadas sin passkeys);
  `BtSession::probe_trackers` con announce manual HTTP/UDP en paralelo para
  ok/error/latencia/intervalo/seeders/leechers/peers. CLI `bt dht`,
  `bt trackers <id>` y `bt probe <id>` (caché por torrent, limpieza en
  `bt remove`). Web: tarjeta **BitTorrent diagnostics** con resumen DHT, tabla
  de trackers y **Check trackers** (`POST /bt-probe`, cola/reload en primer
  plano y socket daemon); `/api/status` añade `bt_dht`, `bt_trackers_enabled`
  y `bt_trackers`. Docs actualizadas (`CHANGELOG.md`, `README.md`,
  `engine/README.md`, `ROADMAP.md`, `ROADMAP-REMAINING.md` sección V,
  `NEXT.md`). Validación real en `opi5` tras el despliegue aprobado (ver
  **Cierre v0.5.19**).
- **Línea base `opi5` (solo lectura, 2026-12-24)**: `lphant-engine 0.5.18`
  activo, `config.xml` intacto (`2cc432...5e16a5f`); torrent GTA `live` al
  `35.1%` (`72,334,114,816 / 206,358,904,832` bytes, `uploaded=155,271,168`),
  descarga `421,239 B/s` y subida `32,403 B/s` observadas por el socket de
  control (`bt`/`status`, sin escrituras). Los campos `bt_dht`/`bt_trackers`
  no existen aún en el binario desplegado (`v0.5.18`); su observación en vivo
  queda para un despliegue aprobado.
- **455 tests** (+41 sobre `v0.5.18`: +20 híbrido/ampliación BT, +13 matcher,
  +8 diagnóstico BT); `cargo test --workspace`, `./tests/all.sh`, `fmt` y
  `clippy -D warnings` con `/usr/bin/rustc` verdes. Release `v0.5.19`
  publicada en GitHub el 2026-12-24 (tag `v0.5.19`) y desplegada en `opi5`
  (ver **Cierre v0.5.19**).

### Cierre v0.5.19 (2026-12-24)
- Release `v0.5.19` publicada en GitHub (commit `456bdb8`, tag anotado
  `v0.5.19`, paquete `lphant-engine-20261224.tar.gz`, SHA-256
  `4f91041393336ae7e0f296d12e4a1c6513443b052f08e41d667c3965130c55e4`);
  CI verde run `51583453462`.
- `opi5` actualizado a ARM64 `0.5.19` (SHA-256
  `9031e5145de096ece4cfcaac7b2a73569c8cb95f3f8f285fcfc953cf6677fb0e`,
  backup `/home/pi/lphant-engine.bak-0.5.18-prev28`): `/home/pi/lphant/src`
  sincronizado con el tag y recompilado en ARM64; `lphant.service` activo,
  `lphant-engine --version` 0.5.19 y web 302 `/login`.
- Verificación de solo lectura: `config.xml` intacto (`2cc432...5e16a5f`);
  torrent GTA `live` al `35.9%` (`74,011,836,416 / 206,358,904,832` bytes)
  tras el reinicio, descarga reanudada (~32,429 B/s); `bt dht` habilitado
  (`[::]:33355`, `ipv4_nodes=1194`, `ipv6_nodes=0`, `outstanding=174`);
  `bt trackers 0` informa de que el torrent no tiene trackers configurados y
  usa DHT. Sin cambios en config/torrent/ISO ni `opencode.sh`.

### Post-v0.5.19 — pulido UI web nueva (2026-12-24)
- Auditoría Cimientos UI/UX sobre Home/BitTorrent y Search: badges semánticos
  (`ok`/`neutral`/`danger`), ayuda contextual del diagnóstico y del matcher,
  estados vacíos más claros (DHT activo/desactivado), tablas DHT/trackers
  envueltas para móvil, URLs/errores/nombres largos con salto seguro, acciones
  de búsqueda con separación y celda de controles BitTorrent más ancha con
  ajuste en varias filas para evitar recortes.
- **Check trackers** se omite en torrents sin trackers configurados (solo DHT)
  para no ofrecer una acción sin efecto; los torrents GTA/DHT-only muestran
  solo **Find eDonkey** y el diagnóstico explica que usan DHT.
- Release `v0.5.20` publicada en GitHub el 2026-12-24 (commit `dad73c5`, tag
  `v0.5.20`, paquete `lphant-engine-20261224.tar.gz`, SHA-256
  `485fce6868f66e68ef6e68787da5eabc44f47c53948fd8be67abfb300c81cee0`, CI
  verde run `51593393274`) y desplegada en `opi5` (ARM64, binario SHA-256
  `350e2a085f82eecc4ae6422d5bc04d91c378011990a8f8ca34a3bea7ab55abf1`,
  backup `/home/pi/lphant-engine.bak-0.5.19-prev29`): `lphant.service` activo,
  `lphant-engine --version` 0.5.20, web 302 `/login`, `config.xml` intacto
  (`2cc432...5e16a5f`), torrent GTA `live` al `39.4%`
  (`81,385,422,848 / 206,358,904,832` bytes), DHT habilitado (`[::]:33355`,
  `ipv4_nodes=1194`, `outstanding=183`) y `bt trackers 0` sin trackers
  configurados (usa DHT). Sin cambios en config/torrent/ISO/`opencode.sh`.

### Post-v0.5.20 — pulido del resto de la web (2026-12-24)
- Auditoría Cimientos UI/UX de Downloads/Home, Search, Files, Servers, Config,
  Status y Login: badges neutros para metadatos/desconectado, estados vacíos
  accionables (descargas, uploads, búsqueda, ficheros compartidos, config),
  tablas de ficheros y servidores con anchos/overflow seguros, filas de
  acciones de servidor con wrap, carpetas compartidas en flex-wrap y error de
  login asociado al campo (`aria-invalid`/`aria-describedby`).
- Release `v0.5.21` publicada en GitHub el 2026-12-24 (commit `9c6d2cb`, tag
  anotado `v0.5.21`, paquete `lphant-engine-20261224.tar.gz`, SHA-256
  `020792fc0bd35a207a5c7250cbabf9fbb44b264ff3c446d6e030972fc46900f7`, CI
  verde run `51625888985`) y desplegada en `opi5` (ARM64, binario SHA-256
  `81bc3a7d54bf90c170f7376d612d88407925a6d1dcca2d945593ac33fdd21a55`,
  backup `/home/pi/lphant-engine.bak-0.5.20-prev30`): `lphant.service` activo,
  `lphant-engine --version` 0.5.21, web 302 `/login` en el puerto 4711,
  `config.xml` intacto (`2cc432...5e16a5f`), torrent GTA `live` al `59.4%`
  (`122,506,379,264 / 206,358,904,832` bytes), DHT habilitado (`[::]:33355`,
  `ipv4_nodes=1245`, `ipv6_nodes=0`) y `bt trackers 0` sin trackers
  configurados (usa DHT). Sin cambios en config/torrent/ISO/`opencode.sh`.
- Validación UI posterior con Playwright 1.62.1 + Chromium sobre el binario
  release `0.5.21` (instancia local temporal): 28/28 checks OK en escritorio
  `1366×768` y móvil `390×844`, sin errores de consola ni overflow; login con
  error asociado al campo y búsqueda vacía con guía concreta. Seguimiento de
  solo lectura en `opi5`: servicio activo `0.5.21`, torrent GTA `live` al
  `59.7%` (`123,215,216,640 / 206,358,904,832` bytes), DHT con 1.248 nodos
  IPv4 y web 302 `/login`.
- Mantiene intactas rutas legacy, nombres de campos y flujos existentes;
  **455 tests** (`./tests/all.sh` y `clippy -D warnings` con `/usr/bin/rustc`
  verdes).

### Post-v0.5.21 — puerto de seeding híbrido configurable (2026-12-25)
- Nueva clave `HybridListenPort` (`ushort`, default `0` = efímero, 42 claves
  con migración de configs existentes) y flag CLI `--hybrid-port PORT`
  (reenviado por `--daemon`), con resolución CLI > config en
  `Session::start_services` hacia `HybridBtConfig::listen_port`.
- Web Config agrupa la clave en **BitTorrent** como **Hybrid Seeding Listen
  Port** con límites 0–65535; `BtHybridWorker::listen_error()` reporta fallos
  de bind y `attach`/`match-attach` muestran `hybrid bt listener: <addr>` o
  `hybrid bt listener disabled: <error>`.
- Tests: **457** (+2: bind fijo/conflicto en híbrido; resolución, migración y
  diagnóstico en attach); `fmt`, `cargo test --workspace`, `./tests/all.sh` y
  `clippy -D warnings` con `/usr/bin/rustc` en verde.
- Publicado y desplegado en `v0.5.22` (ver **Cierre v0.5.22**).

### Post-v0.5.21 — diagnóstico web/API del listener híbrido (2026-12-25)
- `HybridListenerRow`/`hybrid_listeners` en `WebState` y `/api/status`
  (`name`/`address`/`error`), calculado desde los workers híbridos activos.
- Tabla **Hybrid seeding listeners** en la tarjeta **BitTorrent diagnostics**
  (Home/BitTorrent) con badges `Listening`/`Bind error`/`Disabled`, dirección
  y error saneado, visible incluso sin DHT/trackers.
- Tests: **458** (+1 web; snapshot en attach híbrido); `fmt`,
  `cargo test --workspace`, `./tests/all.sh` y `clippy -D warnings` con
  `/usr/bin/rustc` en verde.
- Release `v0.5.22` publicada en GitHub y desplegada en `opi5` (el arranque
  migra `config.xml` a 42 claves con `HybridListenPort=0`).

### Post-v0.5.21 — Home simplificada y cross-network automática (2026-12-25)
- Home: **Añadir** en drawers colapsados, **Downloads**/**Uploads** y botón
  **Detalles** por fila con panel desplegable (bytes exactos, error/fuentes/
  reintentos, peers, DHT/trackers, listener híbrido, candidatos cruzados,
  **Buscar coincidencias**/**Check trackers**); fuera las tarjetas permanentes
  de diagnostics/matches/peers. `Esc` cierra y el panel abierto se conserva
  tras refresco.
- Cross-network automática: `Ed2kSearchHandle` + worker de fondo en sesiones
  con web para torrents de un fichero (eDonkey/UDP/Kad, reintentos 30 s ×3),
  cruce local de resultados de búsqueda, `auto_matches` por torrent en
  `WebState`/`/api/status`, multi-fichero `skipped`, **Attach** manual con
  `match-attach <torrent_id> <index>`.
- Tests: **463** (+5: 2 web + 3 sesión con mock TCP eDonkey); `fmt`,
  `cargo test --workspace`, `./tests/all.sh` y `clippy -D warnings` con
  `/usr/bin/rustc` en verde. Playwright 21/21 checks en `1366×768` y
  `390×844`, sin errores de consola ni overflow.
- Release `v0.5.22` publicada en GitHub y desplegada en `opi5` (el arranque
  migra `config.xml` a 42 claves con `HybridListenPort=0`).

### Cierre bucle de mantenimiento (2026-12-27)
- **Cola limpia en `opi5`**: canceladas las 6 descargas de “mitologia vasca”
  sin fuentes (`no sources yet`: `.cbr` + 5 PDFs). Se conservan el `.epub`
  completado y los ficheros compartidos de GTA; `files` responde
  `No files to download yet.`.
- **Auditoría UI/UX final (Playwright)**: **46/46** checks en escritorio
  `1366×768` y móvil `390×844` sobre Home, Search, Files, Servers, Config y
  Status (render, sin overflow, sin errores de consola, quick-add, Uploading,
  Search sin Apply/placeholder con iconos y auto-submit, Servers sin
  Ping/Description, Config limpia con tabs, Status refresco 5 s).
- **eDonkey revisado**: respaldo UDP global + espera en cola de peers (300 s)
  y reintentos por cuarentena activos; no quedan descargas pendientes en cola.
- **MCP verificado** por SSH: `initialize`, `tools/list` (16 herramientas),
  `lphant_sources`, `lphant_config`; la sesión abierta actual mantiene 8 hasta
  reconectar/recargar.
- Sin cambios de código en este bucle; última release sigue siendo `v0.5.46`.

### Cierre v0.5.96 (2027-01-02)
- Release `v0.5.96` publicada en GitHub (commit `a3c2fd4`, tag anotado, CI
  verde `53296848121`) con paquete `lphant-engine-20270102.tar.gz` (SHA-256
  `d30f6e0a1f89df7cbbe3e26aaeca1e0bc6d4ed882efbc5c7982287b6f3e7c7df`);
  tarea FIX-DIAG-SPAM completada (diagnóstico de arranque `Startup diag` de
  `SharedFolders` congelado tras la primera pasada, log `shared cache: ...`
  solo en la primera pasada o cambios reales de decisiones, contadores
  runtime internos, `status`/`/metrics`/`/api/status` conservan los de
  arranque; 625 tests) y **cola activa de `NEXT.md` vacía**.
- `opi5` (ARM64) actualizado a `0.5.96` (SHA-256
  `5b93dc0d15eabf855e264518ab2e146f85d60141ed77f0890fdab86478006184`,
  backups binario prev105 y config prev103/prev102, podados a 2): servicio
  activo, web 302 `/login` (IPv4/IPv6), `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `a28dcc83986637d4dfbfebc04e2f7be602de4accf98a3cce78285bae3217f83c`, rutas
  `/multimedia/lphant` y `/multimedia/lphant/temp`), `lphant_status` por MCP
  OK (`HighID: True`, `Shared offered: 18`, `Kad shared: 17 source(s), 118
  keyword(s)`, `Startup diag: shared cache exact=18 grace=0 miss=0
  deferred=0; hashed 0 in 0 ns; bt restore 33.3 ms (0 torrent(s), state none,
  settled 33.3 ms)`) y un único `shared cache: ...` en journal del proceso
  nuevo tras ticks posteriores.

### Cierre v0.5.95 (2027-01-01)
- Release `v0.5.95` publicada en GitHub (commit `bfeb935`, tag anotado, CI
  verde `53207933901`) con paquete `lphant-engine-20270101.tar.gz` (SHA-256
  `e0be54eb7764d09815f32fa0af8c855eae8726600d22c2722c564f55e594ce93`);
  tarea OPT-FINAL-VERIFY-2 completada (medición final en `opi5` de CPU, RSS,
  hilos, `/metrics`, `status`, hashset eDonkey, subida y web; 623 tests) y
  **cola activa de `NEXT.md` vacía** (sin tareas `- [ ]`, optimización OPT-*
  cerrada).
- `opi5` (ARM64) actualizado a `0.5.95` (SHA-256
  `1b8da37372371b0e5310fc190dfb0a6eae2bc5a6e130eb9bf91fc86d672cf7e5`,
  backups binario prev103/prev104 y config prev101/prev102, podados a 2):
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `/metrics` 200
  autenticado (38 líneas `lphant_*`), `/api/v1/status` 200 (`version`
  `0.5.95`, `shared: 5`, `bittorrent: 1`), `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`) y
  `lphant_status` por MCP OK (`HighID: True`, `Uploaded:16023552`,
  `Upload Speed:1038853`, `Shared offered: 5`, `Kad shared: 5 source(s), 29
  keyword(s)`, `Startup diag: shared cache exact=4 grace=1 miss=0 deferred=0;
  hashed 0 in 0 ns; bt restore 35.0 ms (1 torrent(s), state initializing=1,
  settled 247.2 ms)`); tras reiniciar CPU 1,38 s/5 s, VmRSS 22.264 kB, 17
  hilos (8 `lphant-bt`), `MemoryCurrent` 70.926.336 B (anon 11.153.408 B;
  page cache 58.269.696 B) y `read_bytes` 57.995.264 B.

### Cierre v0.5.94 (2027-01-01)
- Release `v0.5.94` publicada en GitHub (commit `d6d1891`, tag anotado,
  CI verde `53206490790`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `0da5c038ebc353a9c74759df9d306cea8aa3361ecc2117cecf51bbfa062a2de3`);
  tarea OPT-WATCH-INOTIFY completada (backoff adaptativo de sondeo para
  `SharedFolders` y `BTWatchDir` de 2 s a 30 s sin cambios y vuelta a 2 s en
  altas/borrados/renombrados/modificaciones, sin inotify ni dependencias
  nuevas; 623 tests). Queda 1 tarea `- [ ]` activa en la cola
  (`OPT-FINAL-VERIFY-2`).
- `opi5` (ARM64) actualizado a `0.5.94` (SHA-256
  `4d687da209b5735b71f123effdb679ce8c38cfdccba612892039c84d1a6143fd`,
  backups binario prev102/prev103 y config prev100/prev101): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`, `Kad
  shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.31 GB`,
  `Write limit: unlimited`, `Startup diag: shared cache exact=4 grace=1 miss=0
  deferred=0; hashed 0 in 0 ns; bt restore 34.5 ms (1 torrent(s), state
  initializing=1, settled 245.8 ms)`); backups podados a 2 por tipo.

### Cierre v0.5.93 (2027-01-01)
- Release `v0.5.93` publicada en GitHub (commit `cd48692`, tag anotado,
  CI verde `53205481090`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `312cfb96dae78777b1d03daeba6036bfe78a8f3215a0453815e8c6842ab68f10`);
  tarea OPT-WEB-SSE-POLL completada (Home y Files consumen SSE
  `/api/v1/events` con `EventSource` y actualizan el DOM de forma incremental,
  sin `setInterval(refreshStatus, 1000)` + `/api/status` completo ni recarga
  automática de Files cada 5 s; `shared` incluye `edk_uploaded`/`bt_uploaded`;
  620 tests). Quedan 2 tareas `- [ ]` activas en la cola.
- `opi5` (ARM64) actualizado a `0.5.93` (SHA-256
  `15117f7afc4da40d9d28bc64413ccfa6d89f1bc03641b0be0c2669e2eb0b572c`,
  backups binario prev101/prev102 y config prev100/prev101): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`, `Kad
  shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.35 GB`,
  `Write limit: unlimited`, `Startup diag: shared cache exact=4 grace=1 miss=0
  deferred=0; hashed 0 in 0 ns; bt restore 42.2 ms (1 torrent(s), state
  initializing=1, settled 254.8 ms)`); backups podados a 2 por tipo.

### Cierre v0.5.92 (2027-01-01)
- Release `v0.5.92` publicada en GitHub (commit `6988c3d`, tag anotado,
  CI verde `53204339449`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `18a86e023471eee19313f5c7c623ec6db7a0771a13af69bd2389a28e3f93de2b`);
  tarea OPT-MD4-FAST completada (compresor MD4 sin copia por bloque de 64
  bytes, palabras little-endian cargadas del bloque, tres rondas desenrolladas
  con funciones booleanas simplificadas, vectores RFC 1320 y tests de
  equivalencia/rendimiento; 619 tests). Quedan 3 tareas `- [ ]` activas en la
  cola.
- `opi5` (ARM64) actualizado a `0.5.92` (SHA-256
  `3ecdd8c7922d65a47ec3265d918b762b995f3d741e1f25df8e4c53f085a0419a`,
  backups binario prev100/prev101 y config prev99/prev100): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`, `Kad
  shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.38 GB`,
  `Write limit: unlimited`); backups podados a 2 por tipo.

### Cierre v0.5.91 (2027-01-01)
- Release `v0.5.91` publicada en GitHub (commit `eb99680`, tag anotado,
  CI verde `53203308061`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `7c5c5f8aeb67d5e2b6595edd6ca89776813c8995684b3097ce931d411056d4af`);
  tarea OPT-UPLOAD-STATS-DEBOUNCE completada (contadores en memoria
  `UploadStats`, volcado debounced de `uploaded.stats` cada 1 s y flush al
  parar sin escribir por bloque; 616 tests). Quedan 4 tareas `- [ ]` activas
  en la cola.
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

### Cierre v0.5.90 (2027-01-01)
- Release `v0.5.90` publicada en GitHub (commit `9a27b66`, tag anotado,
  CI verde `53202126751`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `8e6b7d00b1fcbc73fb7b82b303c6e4696465c2c90714cfa314a96aa9d1e6069f`);
  tarea OPT-OPEN-FILES-PREAD completada (caché LRU de ficheros compartidos
  abiertos en `Ed2kService`, lectura `pread`/`read_at` concurrente con buffer
  reutilizado por conexión, invalidación al descompartir/cambiar path/tamaño/
  mtime y sin clonar `SharedFile` ni `File::open` por bloque; 614 tests).
  Quedan 5 tareas `- [ ]` activas en la cola.
- `opi5` (ARM64) actualizado a `0.5.90` (SHA-256
  `63654d9f1d1bb527b9d4dad63b469ab51a27f53653ed3dc2088cd866b57dda54`,
  backups binario prev98/prev99 y config prev97/prev98): servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.47
  GB`, `Write limit: unlimited`).

### Cierre v0.5.89 (2027-01-01)
- Release `v0.5.89` publicada en GitHub (commit `42d8364`, tag anotado,
  CI verde `53200824539`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `1353c293787be6cb74db1324dca2b09c2f34747495b1d56062d06724eb4ce0b4`);
  tarea OPT-HASHSET-CACHE completada (`hash_file_parts`, sidecar `LPHFSH2`
  compatible con `LPHFSH1`, caché por path/tamaño/mtime en `SharedFile` y
  respuesta `OP_HASHSETREQUEST` sin releer el fichero; 606 tests). Quedan 6
  tareas `- [ ]` activas en la cola.
- `opi5` (ARM64) actualizado a `0.5.89` (SHA-256
  `21dc6ff8ac8a0a377ddf2b285a91d0785ef0086be76f0cdc9cdec401bc8573f5`,
  backups binario prev97/prev98 y config prev96/prev97): servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:327680`,
  `Startup diag: shared cache exact=4 grace=1 miss=0 deferred=0; hashed 0 in
  0 ns; bt restore 44.7 ms (1 torrent(s), state initializing=1, settled
  249.1 ms)`).

### Cierre v0.5.88 (2027-01-01)
- Release `v0.5.88` publicada en GitHub (commit `93116dd`, tag anotado,
  CI verde `53153341579`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `7fe18f80bb200bd4c7a43fd43ff6b5bc2bc3a6bd5fdbeb7b773efb943fe50a1e`);
  tarea OPT-FINAL-VERIFY completada y **cola activa vacía** (optimización
  OPT-* cerrada; 603 tests).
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

### Cierre v0.5.87 (2027-01-01)
- Release `v0.5.87` publicada en GitHub (commit `b4e9aaf`, tag anotado,
  CI verde `53152431294`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `ebb7c44cc899032340e1d9eb9a68cf7f89f3475a138d84b6234561c1d096f4e9`);
  tarea OPT-TOKIO-WORKERS completada (`BTWorkerThreads` 2–4 default 4,
  `max_blocking_threads`, `SessionOptions::runtime_worker_threads` e hilos
  `lphant-bt`; 603 tests).
- `opi5` (ARM64) actualizado a `0.5.87` (SHA-256
  `044c6d59e7ca3784ceaab856dad4dbcf040b22a681d3f89ee7a36b4e08d2e5fe`,
  backups prev95/prev96): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`, seeding activo `Uploaded:458752`,
  `Upload Speed:97178`), hilos `23 -> 16` tras asentarse (`14 -> 8`
  `lphant-bt`/`tokio-rt-worker`), VmRSS 23,040 -> 17,220 kB a 2 s (20,500 kB
  a ~8 s), `MemoryCurrent` 544,890,880 B antes -> 41,750,528 B a 2 s
  (47,980,544 B a ~8 s), CPU 1.23 s/5 s, `read_bytes` delta 1,884,160 B/5 s;
  backups podados prev95/prev96.

### Cierre v0.5.86 (2027-01-01)
- Release `v0.5.86` publicada en GitHub (commit `030cb78`, tag anotado,
  CI verde `53151356126`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `1cb561c2dada0de0abce2d27fcfaf9127dbb0c89606bee300a78ade9338a9242`);
  tarea OPT-CONTROL-RETRY completada (`lphant_core::control` con reintentos
  breves y timeout limpio, hilo aceptador dedicado e hilos lector/escritor
  por conexión sin bloquear el bucle principal; 602 tests).
- `opi5` (ARM64) actualizado a `0.5.86` (SHA-256
  `c0875f7e4960d318d47d70adfb55ae985bd739daf26def29336236fc899a6f4d`,
  backups prev94/prev95): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`), `MemoryCurrent` 995,680,256 B
  antes del despliegue y 35,749,888 B a 2 s tras reiniciar (VmRSS 22,428 kB,
  16 hilos, `read_bytes` 22,466,560 B); backups podados prev94/prev95.

### Cierre v0.5.85 (2027-01-01)
- Release `v0.5.85` publicada en GitHub (commit `ab694f4`, tag anotado,
  CI verde `53149541642`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `2b95f1b36c2cf0b10ebb7b3ff2d759ae0b1cf77c71b967a66b9219667193a037`);
  tarea OPT-TICK-BT-SNAPSHOT completada (una sola instantánea de
  `BtSession::list()` por `tick` reutilizada por seed ratio, seed idle, copy
  incoming, scripts, totales, límites y snapshot web; `list_calls`,
  `enforce_seed_ratio_from` y `transfer_activity_from`; 596 tests).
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

### Cierre v0.5.84 (2027-01-01)
- Release `v0.5.84` publicada en GitHub (commit `69edf59`, tag anotado,
  CI verde `53147881383`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `5555f97b636683ee88c633202c6088bef4158aa79e7a28ef4ff87cfbd335abce`);
  tarea OPT-FADVISE-CACHE completada (`lphant_core::page_cache` con
  `POSIX_FADV_SEQUENTIAL`/`POSIX_FADV_DONTNEED` para hashes grandes de 16 MiB+,
  `cfg(unix)` con no-op seguro, 595 tests).
- `opi5` (ARM64) actualizado a `0.5.84` (SHA-256
  `323cb27f3c0f8096814bd16f48a511595530b1026ce23af0e6e09739a18ad481`,
  backups prev92/prev93): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK, `MemoryCurrent` 804,921,344 B antes del
  despliegue y 91,758,592 B a 30 s tras reiniciar (pico 95,207,424 B;
  112,021,504 B tras podar backups), `read_bytes` 76,541,952 B, `Startup
  diag: shared cache exact=3 grace=1 miss=0 deferred=0; hashed 0 in 0 ns;
  bt restore 64.9 ms (1 torrent(s), state initializing=1, settled 269.1 ms)`,
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)` y
  `HighID: True`; backups podados prev92/prev93.

### Cierre v0.5.83 (2027-01-01)
- Release `v0.5.83` publicada en GitHub (commit `fced791`, tag anotado,
  CI verde `53146356526`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `208489fd7f4e8ef6b7f2eac5d7e75b16e5b3617d5136237026b7d6b531563b82`);
  tarea OPT-REHASH-FIX completada (gracia de `mtime` extendida a restores
  lentos, validación de `.bitv`/`.torrent` y fastresume, 591 tests).
- `opi5` (ARM64) actualizado a `0.5.83` (SHA-256
  `5753a267fef0a041e7dd1db714999a0b2fe0a3eea893fc3751107c281fd73721`,
  backups prev91/prev92): servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`), `lphant_status` por MCP OK,
  `read_bytes` 48,357,376 B a 1 s y 55,451,648 B a 5 s tras reiniciar, CPU
  1 s a 5 s, `fastresume bitv valid=1 invalid=0`, `shared cache exact=3
  grace=1 miss=0 deferred=0; hashed 0 in 0 ns`, `Shared offered: 4` y
  `Kad shared: 4 source(s), 21 keyword(s)`; backups podados prev91/prev92.

### Cierre v0.5.82 (2027-01-01)
- Release `v0.5.82` publicada en GitHub (commit `207df90`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `1de7270d454b3627d9e90ee52021af6a9546fd47c2cb32a30e03fbd3801ef2a5`, CI
  verde `53144003680`) y desplegada en `opi5` (ARM64, binario SHA-256
  `5b0cbec0b402878827295e48cfa158d77a18afd00419d6939edf34806c12b1a9`,
  backups prev90/prev91): tarea OPT-REHASH-DIAG con `Startup diag:` en
  `status`, contadores en `/metrics` y `startup_diag` en `/api/status`; 587
  tests.
- Verificación `opi5`: `lphant.service` activo, web 302 `/login`
  (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK y `Startup diag: shared cache exact=3 grace=1
  miss=0 deferred=0; hashed 0 in 0 ns; bt restore 290.3 ms (1 torrent(s),
  state initializing=1, settled 495.0 ms)`; backups podados prev90/prev91.

### Cierre v0.5.81 (2027-01-01)
- Release `v0.5.81` publicada en GitHub (commit `79741fa`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `165e4a0f0294da7a0dae07bc19e1ef6a12c1720bfd96008205bb8b775eb1c021`, CI
  verde `53135749826`) y desplegada en `opi5` (ARM64, SHA-256
  `8c7205b61f88951f63cd1393b57ff90de9258bc8b8f6df28770d617f52be8d70`,
  backup `prev90`): auditoría final del roadmap y cola vacía; 585 tests;
  servicio activo, web 302 `/login` (IPv4/IPv6), `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad
  shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.82 GB`, `Write limit:
  unlimited`, `lphant_status` por MCP OK, backups podados prev89/prev90.

### Cierre v0.5.80 (2027-01-01)
- Release `v0.5.80` publicada en GitHub (commit `f297df0`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `66f11a158314f52458cc9c718ace4cba9495c56b2796d7c14a2ba6219af8fa1f`, CI
  verde `53134977242`) y desplegada en `opi5` (ARM64, SHA-256
  `10990047927d58798f5d02a367e3ff06592f66926a396ce4461983a0d670e59a`,
  backup `prev89`): A4AF mínimo en eDonkey (conexión encolada reutilizada para
  otro fichero pendiente con fuente común, 2 swaps por peer, alcance
  secuencial); 585 tests; servicio activo, web 302 `/login` (IPv4/IPv6),
  `config.xml` intacto (`IPFilterEnabled=False`), `HighID: True`, `Shared
  offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.82
  GB`, `Write limit: unlimited`, `lphant_status` por MCP OK, backups podados
  prev88/prev89.

### Cierre v0.5.79 (2027-01-01)
- Release `v0.5.79` publicada en GitHub (commit `4b559ab`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `d9b04a1f5878e884fe3f40d09da5b6f476a52864df057d618f0c928c84ed6ca5`, CI
  verde `53133636612`) y desplegada en `opi5` (ARM64, SHA-256
  `32d682f371b1edb3ebfae0fd761df6211f59d822037517cd2d1226e92a53ed60`,
  backup `prev88`): listener TCP de subida eDonkey dual-stack IPv6/IPv4
  (`*:4662`, fallback IPv4) con normalización de peers IPv4-mapped para
  `IpFilter`/reputación, `Hello`/uploads IPv4 intactos y límite documentado
  de eDonkey IPv4 para peers nativos IPv6; 579 tests; servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`),
  `HighID: True`, `Shared offered: 4`, `Kad shared: 4 source(s), 21
  keyword(s)`, `Disk free: 399.86 GB`, `Write limit: unlimited`,
  `lphant_status` por MCP OK, backups podados prev87/prev88.

### Cierre v0.5.78 (2027-01-01)
- Release `v0.5.78` publicada en GitHub (commit `0f2165f`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `03c994288bd461a56ffa263bd321d35d7aebf9d984c24a8a2e43517beff94d41`, CI
  verde `53132528031`) y desplegada en `opi5` (ARM64, SHA-256
  `a53cd7dddc1fede79ee827ec0abdc65f6ecd1ff7cf2fc73d66939916361ab7f4`,
  backup `prev87`): callback LowID expuesto en CLI (`callback
  <client-id-u32|hex>`) y API REST (`POST /api/v1/callback/{client-id}`),
  `CallBackRequest`/`CallBackRequested` validado (6 bytes, IP/puerto no
  nulos), `<ip>:<puerto>` y error sin servidor; NAT-T completo (agujeros
  UDP/buddy) fuera de alcance; 574 tests; servicio activo, web 302 `/login`,
  `config.xml` intacto (`IPFilterEnabled=False`), `HighID: True`, `Shared
  offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.9
  GB`, `Write limit: unlimited`, `lphant_status` por MCP OK, backups podados
  prev86/prev87.

### Cierre v0.5.77 (2027-01-01)
- Release `v0.5.77` publicada en GitHub (commit `f39a933`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `3e21ed9276bd327d9ac02366ddb7fa2983948fd95f7e6ec0cf356fc06e163eb2`, CI
  verde `53131425476`) y desplegada en `opi5` (ARM64, SHA-256
  `fbc9010d21678979939c7911c2c1978a1df2c596d86b5965c515c39e69cd4318`,
  backup `prev86`): preasignación opcional `PreallocateFiles` (default
  `False`, grupo **Files**, 53 claves) para `.part`/híbridos nuevos con
  `posix_fallocate` y fallback sparse seguro, sin afectar reanudación,
  fastresume, cancelación ni límites de disco; 569 tests; servicio activo,
  web 302 `/login`, `config.xml` intacto (`IPFilterEnabled=False`), `HighID:
  True`, `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk
  free: 399.93 GB`, `Write limit: unlimited`, `lphant_status` por MCP OK,
  backups podados prev85/prev86.

### Cierre v0.5.76 (2027-01-01)
- Release `v0.5.76` publicada en GitHub (commit `d3e0ad6`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `fc2ab4ef9ad7cd42ceeb8ca0acba1137581005c7bd89d3bc264092aeedc95e56`, CI
  verde `53130023686`) y desplegada en `opi5` (ARM64, SHA-256
  `35d7ae3866e2de5c0e2a4f7b62ec204ab2b92b2562729c637066de646c37877c`,
  backup `prev85`): límite de escritura compartido `MaxWriteRate` (KB/s,
  `0` = ilimitado) para descargas eDonkey e híbridas eDonkey/BitTorrent, con
  `Write limit: unlimited` en `status` y métricas
  `lphant_write_limit_bytes_per_second`/`lphant_write_bytes_total`; 563
  tests; servicio activo, web 302 `/login`, `config.xml` intacto
  (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`, `Kad shared:
  4 source(s), 21 keyword(s)`, `Disk free: 399.97 GB`, `lphant_status` por
  MCP OK, backups podados prev84/prev85.

### Cierre v0.5.75 (2027-01-01)
- Release `v0.5.75` publicada en GitHub (commit `e5d50b9`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `74d5d81f9df805634f2a84df9be4f39957371ef7ccc41b735279af348e1e8172`, CI
  verde `53128806849`) y desplegada en `opi5` (ARM64, SHA-256
  `e28a1ff63efc23f9018320279a336aff162dde4d4831661187a8d3d6503b6eae`,
  backup `prev84`): listener UDP de Kad dual-stack `[::]:4672` con fallback
  IPv4 y normalización de direcciones IPv4-mapped; 558 tests; servicio activo,
  web 302 `/login`, `config.xml` intacto (`IPFilterEnabled=False`), `HighID:
  True`, `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk
  free: 399.97 GB`, `lphant_status` por MCP OK, backups podados prev83/prev84.

### Cierre v0.5.74 (2027-01-01)
- Release `v0.5.74` publicada en GitHub (commit `5b00657`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `349cfa2364f54059f96208d09d1ef54ff70143b50473772041acb4088cf083a9`, CI
  verde `53127978915`) y desplegada en `opi5` (ARM64, SHA-256
  `c9f3a7e1107e895f4f09eb54622444b142f1aa972d7160db0678fb980370b16a`,
  backup `prev83`): listener web dual-stack `[::]:4711` con `SO_REUSEADDR`
  (corrige el fallback a IPv4 de `v0.5.73` al reiniciar con `TIME_WAIT`);
  555 tests; servicio activo, web 302 `/login` por IPv4 y IPv6, `config.xml`
  intacto (`IPFilterEnabled=False`), `HighID: True`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.99 GB`,
  `lphant_status` por MCP OK, backups podados prev82/prev83.

### Cierre v0.5.72 (2027-01-01)
- Release `v0.5.72` publicada en GitHub (commit `06bedc9`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `f7c8431f8865695bfd29f45f5bbcbbe8d577f69432ed41c7d10b899a8bbe420d`, CI
  verde `53125998329`) y desplegada en `opi5` (ARM64, SHA-256
  `b7b6a16c84ba9aab9943128f00895fa55a0e589c0b373690ecb9d718e3f86a64`,
  backup `prev81`): API REST `/api/v1` ampliada
  (`/shared/{hash}/priority`, `/servers/refresh`, `/servers/load` JSON o
  multipart/body, `/config/{key}`); 554 tests; servicio activo, web 302
  `/login`, `config.xml` intacto (`IPFilterEnabled=False`), `HighID: True`,
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free:
  401.49 GB`, `lphant_status` por MCP OK, backups prev80/prev81.

### Cierre v0.5.71 (2027-01-01)
- Release `v0.5.71` publicada en GitHub (commit `c70f0e8`, tag anotado,
  paquete `lphant-engine-20270101.tar.gz`, SHA-256
  `6bf33518d140461dbc4aa34b22f38171be7a22540e560034ecc5625bd2151c7f`, CI
  verde `53124864372`) y desplegada en `opi5` (ARM64, SHA-256
  `431307eeada8fd1f4bfad683abf977512a423a884082454aa57ea8408b39c99c`,
  backup `prev80`): API REST `/api/v1` de control autenticada
  (`/downloads`, `/bittorrent`, `/connect`, `/disconnect`); 551 tests;
  servicio activo, web 302 `/login`, `config.xml` intacto, `HighID: True`,
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, backups
  prev79/prev80.

### Cierre v0.5.70 (2026-12-30)
- Release `v0.5.70` publicada en GitHub (commit `6a28c97`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `588cc2b6f1366ebe366124fab2205e9f15ee8d3066e130cf73510c572e8b7b1d`, CI
  verde `52853040261`) y desplegada en `opi5` (ARM64, SHA-256
  `9a3e379a10fb3c83afdf200ebdd2ef762fee437f5fd95b9ea8f1093dca58adc2`,
  backup `prev79`): listener BitTorrent dual-stack IPv6/IPv4; 548 tests;
  servicio activo, web 302, `HighID: True`, `Shared offered: 3`, `Kad shared:
  3 source(s), 19 keyword(s)`, `Disk free: 404.24 GB`, backups prev78/prev79.

### Cierre v0.5.69 (2026-12-30)
- Release `v0.5.69` publicada en GitHub (commit `92d2e79`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `081d7e97eee16ab3f7bcd2c3931445fdb3e7422284d46fd60b504d479456a69f`, CI
  verde `52851799962`) y desplegada en `opi5` (ARM64, SHA-256
  `e7eed63c767f51a2fd7e3c79309b093e3fb3c8595d071ac072099a85e3ab454c`,
  backup `prev78`): `BTCompletedScript` y `bt add` pausado si
  `BTAutostartTorrents=False`; 547 tests; servicio activo, web 302,
  `HighID: True`, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.26 GB`, backups prev77/prev78.

### Cierre v0.5.68 (2026-12-30)
- Release `v0.5.68` publicada en GitHub (commit `3fa81c5`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `7247128fc053dff475baf8d376d568e504733c38fa3e9c9e037f8064e06a5629`, CI
  verde `52850754955`) y desplegada en `opi5` (ARM64, SHA-256
  `e7b70eace656067875919e8ec5264b74c9b7ffe8dd00d357123d6f5606155dc0`,
  backup `prev77`): `BTSeedIdleTimeout`; 546 tests; servicio activo, web 302,
  `HighID: True`, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.3 GB`, backups prev76/prev77.

### Cierre v0.5.67 (2026-12-30)
- Release `v0.5.67` publicada en GitHub (commit `21f2d5c`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `dca5ae485fe9c9a3cf5f3556d45f274a945c52b77e667199f8af63cf0923b8a2`, CI
  verde `52849755643`) y desplegada en `opi5` (ARM64, SHA-256
  `0672beeeb7e89e11a78210373a5fa5d62d0739292d1af764ae4eb6ddb083fe8e`,
  backup `prev76`): `BTCopyToIncoming`; 545 tests; servicio activo, web 302,
  `HighID: True`, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.33 GB`, backups prev75/prev76.

### Cierre v0.5.66 (2026-12-30)
- Release `v0.5.66` publicada en GitHub (commit `239418e`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `beba19d2ab38d29ae664fbe4fae19b2a384ff363418e0710f785dbbf97f63e4d`, CI
  verde `52848597022`) y desplegada en `opi5` (ARM64, SHA-256
  `ed4b97a2bf8de8d3a8a6e3b24ce370cbee7caf63fb31f1f72ae53f2e6641736f`,
  backup `prev75`): PCP RFC 6887; 544 tests; servicio activo, web 302,
  `HighID: True`, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.37 GB`, backups prev74/prev75.

### Cierre v0.5.65 (2026-12-30)
- Release `v0.5.65` publicada en GitHub (commit `a528b0f`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `b807fa596c8b1289c7f0277cd72e9fd2f5071e8a6416230b2d9f951509abc44b`, CI
  verde `52847429171`) y desplegada en `opi5` (ARM64, SHA-256
  `4e9b3345dd5e252ca5e277a604f63764eb67e86034949aca00432f5de7f926b2`,
  backup `prev74`): persistencia de notas; 542 tests; servicio activo, web
  302, `HighID: True`, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.4 GB`, backups prev73/prev74.

### Cierre v0.5.64 (2026-12-30)
- Release `v0.5.64` publicada en GitHub (commit `d35c284`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `a9cd67d73774693f94baba6a2135a661fc3e1b226c5696af1cded3c5d3ee079a`, CI
  verde `52846218927`) y desplegada en `opi5` (ARM64, SHA-256
  `d7ac85065c59db1ea6f24b15708732d82c9437d3305ad9a2653e5d71ab965468`,
  backup `prev73`): notas Kad y `kad notes`; 541 tests; servicio activo,
  web 302, `HighID: True`, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.44 GB`, backups prev72/prev73.

### Cierre v0.5.63 (2026-12-30)
- Release `v0.5.63` publicada en GitHub (commit `d4570e7`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `615747c2e88ee9d8c76789be9b48d415a04957c8eaa3e6ff96cc7845f20e9ec2`, CI
  verde `52845011768`) y desplegada en `opi5` (ARM64, SHA-256
  `e7afd2efbb12d4f7ef4580aacff02c78b228777adc3975759fdd50787c595861`,
  backup `prev72`): comentarios/ratings eDonkey, nombres alternativos; 539
  tests; servicio activo, web 302, `HighID: True`, `Shared offered: 3`,
  `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free: 404.43 GB`, backups
  prev71/prev72.

### Cierre v0.5.62 (2026-12-30)
- Release `v0.5.62` publicada en GitHub (commit `b7a64a9`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `a07bb46038b163709089c881bb42ed43669c18df724a50754c757ee69b4dbf27`, CI
  verde `52843290853`) y desplegada en `opi5` (ARM64, SHA-256
  `208713677262461b1e701571cafdbf0ef365356b6f9fa9c497c057769e483ecd`,
  backup `prev71`): descarga `Range` de compartidos; 533 tests; servicio
  activo, web 302, `HighID: True`, `Shared offered: 3`, `Kad shared: 3
  source(s), 19 keyword(s)`, `Disk free: 404.47 GB`, backups prev70/prev71.

### Cierre v0.5.61 (2026-12-30)
- Release `v0.5.61` publicada en GitHub (commit `15926c1`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `6f5e79527a9c045f276d0a23ef243d9c17fbc0b7bbebb30461b77a61f585a037`, CI
  verde `52842073893`) y desplegada en `opi5` (ARM64, SHA-256
  `4bd5469ce8284619172663e516264ca1348298c386fae2e0b7f49f3090d8cea7`,
  backup `prev70`): `/api/v1/status` y SSE `/api/v1/events`; 532 tests;
  servicio activo, web 302, `HighID: True`, `Shared offered: 3`, `Kad shared:
  3 source(s), 19 keyword(s)`, `Disk free: 404.5 GB`, backups prev69/prev70.

### Cierre v0.5.60 (2026-12-30)
- Release `v0.5.60` publicada en GitHub (commit `e3357ae`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `f040e86ca3bcbd1c3fef169ebe31587f34aa7e3d54a74f385a7da9cf4d99e58f`, CI
  verde `52840814830`) y desplegada en `opi5` (ARM64, SHA-256
  `c78262b856e2bf96ace7a6786833ad012bea8eee5a904bd1d96bfe902abfef36`,
  backup `prev69`): límites alternativos programables (49 claves config);
  531 tests; servicio activo, web 302, `HighID: True`, `Shared offered: 3`,
  `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free: 404.54 GB`, backups
  prev68/prev69.

### Cierre v0.5.59 (2026-12-30)
- Release `v0.5.59` publicada en GitHub (commit `25ad517`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `3ee21b9523ab48a7378560f194f61b81c575b31543daed3e16ffe1218342db93`, CI
  verde `52839732419`) y desplegada en `opi5` (ARM64, SHA-256
  `88e1511b3b659dab0ec428402badbc49e95283decbaf2d68758cbb5592c1eb33`,
  backup `prev68`): `BTWatchDir` (43 claves config); 530 tests; servicio
  activo, web 302, `HighID: True`, `Shared offered: 3`, `Kad shared: 3
  source(s), 19 keyword(s)`, `Disk free: 404.58 GB`, backups prev67/prev68.

### Cierre v0.5.58 (2026-12-30)
- Release `v0.5.58` publicada en GitHub (commit `a0e4e22`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `efd5b72cc5403af66f11eb64ea6d046811371a4337976539ed3d731f4f7c5e49`, CI
  verde `52838587326`) y desplegada en `opi5` (ARM64, SHA-256
  `81eb7b970e074f1654254375367bdf79d670fa7ec00f7c1374e16585833fbe91`,
  backup `prev67`): ratio de siembra `BTSeedRatio`; 529 tests; servicio
  activo, web 302, `HighID: True`, `Shared offered: 3`, `Kad shared: 3
  source(s), 19 keyword(s)`, `Disk free: 404.62 GB`, backups prev66/prev67.

### Cierre v0.5.57 (2026-12-30)
- Release `v0.5.57` publicada en GitHub (commit `55b3633`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `7a62cf3b95d090818777a2ae7bae782dfcbe7eabd27ed12cbb6af5bb9e643668`, CI
  verde `52837478246`) y desplegada en `opi5` (ARM64, SHA-256
  `183ff0a025bb93b42c6cd06909d45d761f8bb6156c165898d6e219d7c295f549`,
  backup `prev66`): `/metrics` Prometheus, telemetría disco/reputación en
  API+UI y snapshot web completo; 528 tests; servicio activo, web 302,
  `HighID: True`, `Shared offered: 3`, `Kad shared: 3 source(s), 19
  keyword(s)`, `Disk free: 404.65 GB`, backups prev65/prev66.

### Cierre v0.5.56 (2026-12-30)
- Release `v0.5.56` publicada en GitHub (commit `0e67bc1`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `e49af1e4fa30f360d0f264dc1bcb869f4e24051a1b1c08dad4dba46dd02bef87`, CI
  verde `52834812668`) y desplegada en `opi5` (ARM64, SHA-256
  `07cf2c27a4ad91e32484592e337c2157c0428476421854b6d817748d1d3010d5`,
  backup `prev65`): comprobación de espacio libre + `Disk free`; 526 tests;
  servicio activo, web 302, `HighID: True`, `Shared offered: 3`, `Kad shared:
  3 source(s), 19 keyword(s)`, `Disk free: 404.69 GB`, backups prev64/prev65.

### Cierre v0.5.55 (2026-12-30)
- Release `v0.5.55` publicada en GitHub (commit `d3da3e4`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `16aecea8a9c8a1a7b992ff37dc8e6ec19a8a711311a07aa2c472b3d7fc581713`, CI
  verde `52833723663`) y desplegada en `opi5` (ARM64, SHA-256
  `907af3388c43f0b26f8422cd089fb19f8370f20491379a24bc4a7b9d0343269e`,
  backup `prev64`): `PeerReputation` (32%, ban 1 h) y filtrado de fuentes/
  uploads; 524 tests; servicio activo, web 302, `HighID: True`, `Shared
  offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, backups prev63/prev64.

### Cierre v0.5.54 (2026-12-30)
- Release `v0.5.54` publicada en GitHub (commit `e95ad37`, tag anotado,
  paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `c1b23a5322a1487a600da41a7668af17d17b9deda0e25b9f7966ecdb8dd53152`, CI
  verde `52832323773`) y desplegada en `opi5` (ARM64, SHA-256
  `7aa5a55e90113374702e4e7d9eb7f0f388fd5c6fca020ffb917f0a9ea191a071`,
  backup `prev63`): `GlobalSourceScheduler` y TTL 30/15 min; 520 tests;
  servicio activo, web 302, `HighID: True`, `Shared offered: 3`, `Kad shared:
  3 source(s), 19 keyword(s)`, backups podados prev62/prev63.

### Cierre v0.5.53 (2026-12-30)
- Release `v0.5.53` publicada en GitHub (commit `d3f4b2b`, tag anotado
  `v0.5.53`, paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `b0c96a7acd9da12726cf8330a4947e69b50c246b239aa275633225a183548ebd`, CI
  verde run `52818513638`) y desplegada en `opi5` (ARM64, binario SHA-256
  `9a3174415a71dc8e90a058325dd02b26bbf89dca734275a28c9b4e2306678add`,
  backup `/home/pi/lphant-engine.bak-0.5.52-prev62`).
- Publicación de compartidos operativa y verificada en `opi5`:
  `Shared offered: 3` (`OP_OFFERFILES`) y `Kad shared: 3 source(s), 19
  keyword(s)`; **515 tests**; `HighID: True`, cola vacía, web 302,
  `config.xml` intacto (`IPFilterEnabled=False`), backups podados
  prev61/prev62.

### Cierre v0.5.52 (2026-12-30)
- Release `v0.5.52` publicada en GitHub (commit `50551ce`, tag anotado
  `v0.5.52`, paquete `lphant-engine-20261230.tar.gz`, SHA-256
  `c860d291d3c09e64d228dd38153615909cff2fe7b2c445e69d98956724ae9f61`, CI
  verde run `52811203928`) y desplegada en `opi5` (ARM64, binario SHA-256
  `581378ad1b95e5a3dc70ec6f3935fa517e35fa42d4213fe43b3190318aea12f1`,
  backup `/home/pi/lphant-engine.bak-0.5.51-prev61`).
- Port forwarding NAT-PMP/UPnP IGD operativo en `opi5`:
  `NAT-PMP · gateway 192.168.2.1 · local 192.168.2.25 · external
  91.116.161.248` con TCP 4662/UDP 4672/TCP+UDP 51413 mapeados (el router
  asignó puertos externos consecutivos 4663/4673/51414). **502 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `HighID: True`, cola
  vacía, `config.xml` intacto, backups podados prev60/prev61.

### Cierre v0.5.51 (2026-12-28)
- Release `v0.5.51` publicada en GitHub (commit `5c1d4e6`, tag anotado
  `v0.5.51`, paquete `lphant-engine-20261228.tar.gz`, SHA-256
  `d8850d2989dc2f7d8d3a7283f15f215aa42651e09a0dde7ddc11de26795c3ca2`, CI
  verde run `52387988613`) y desplegada en `opi5` (ARM64, binario SHA-256
  `cc66efd4e42341a5b973d8772b788c480b0b2ea7b21bd30c3cc2543e0c9fa2a7`,
  backup `/home/pi/lphant-engine.bak-0.5.50-prev60`).
- Revertida la página BitTorrent dedicada: `/bittorrent` vuelve a alias de
  **Home** (`render_home`); eliminados `render_bittorrent_page`, guard
  `data-home-downloads` y `successUrl` especial. **485 tests**; `HighID: True`.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto,
  backups podados prev59/prev60.

### Cierre v0.5.50 (2026-12-28)
- Release `v0.5.50` publicada en GitHub (commit `f16dd9d`, CI verde
  `52385211746`, paquete `lphant-engine-20261228.tar.gz`, SHA-256
  `88ba66f691cec999c024fa6d43b6dc4897fdc264b43cb773c421cc0060fe1d0a`) y
  desplegada en `opi5` (binario SHA-256
  `8a4bafe3d37cc7a44b47ab06ee5a585ca7cc24d0fe9b1c6bef0bac47ed9c1c5e`, backup
  `/home/pi/lphant-engine.bak-0.5.49-prev59`). **485 tests**.
- `/bittorrent` con página dedicada (alta magnet/URL/`.torrent`, tabla
  **Torrents** con detalle y **Uploads** solo de torrents).
- Auditoría Playwright final **50/50** checks escritorio/móvil sobre Home,
  Search, BitTorrent, Files, Servers, Config y Status; sin errores de consola.
- MCP verificado por SSH y recargado en OpenCode: **22 herramientas**;
  `HighID: True` tras el arranque; backups podados a prev58/prev59.

### Cierre v0.5.49 (2026-12-28)
- Release `v0.5.49` publicada en GitHub (commit `d303797`, CI verde
  `52384686699`, paquete `lphant-engine-20261228.tar.gz`, SHA-256
  `bd995aaa12f64266361ca8352e2438b6ca6bcc6ac64399a92943023ebe3ff508`) y
  desplegada en `opi5` (binario SHA-256
  `217a9d7edb8ed2d12b93d2e7cde9925de3a6ff265e679712fdb2e38ddb7fffbe`, backup
  `/home/pi/lphant-engine.bak-0.5.48-prev58`).
- MCP ampliado a **22 herramientas** (`lphant_match`, `lphant_match_attach`,
  `lphant_bt_add`, `lphant_bt_trackers`, `lphant_bt_probe`, `lphant_bt_dht`);
  **485 tests**; `HighID: True`.

### Cierre v0.5.48 (2026-12-28)
- Release `v0.5.48` publicada en GitHub (commit `bce20be`, CI verde
  `52384184496`, paquete `lphant-engine-20261228.tar.gz`, SHA-256
  `f065ff5c3cbe86b2d8337f1a40019634d465674cbe75ef3e7815ed7474f0f80b`) y
  desplegada en `opi5` (binario SHA-256
  `fbfde6bbf1b7b28df4518d85c55c2e01b834b4877631641faf9706386646e7ad`, backup
  `/home/pi/lphant-engine.bak-0.5.47-prev57`). **484 tests**.
- `LowIdRetryHelper::new` concede 3 reintentos de LowID al arrancar si hay
  `TCPPort` anunciado; `HighID: True` verificado tras el deploy.

### Cierre v0.5.47 (2026-12-28)
- Release `v0.5.47` publicada en GitHub (commit `d4b16ec`, tag anotado
  `v0.5.47`, paquete `lphant-engine-20261228.tar.gz`, SHA-256
  `ada3036b334690c3012e78690e3e1126969b945e6cfe89cfcb5c40224fa45563`, CI
  verde run `52372639246`) y desplegada en `opi5` (ARM64, binario SHA-256
  `896b42a5eebfdda3569b5d6e1cfd72c0c791c259437746ab28721e511a6f928c`,
  backup `/home/pi/lphant-engine.bak-0.5.46-prev56`).
- Search: botón **Download all** (`POST /search-download-all`) que encola todos
  los resultados eDonkey/Kad; en daemon manda comandos en segundo plano.
  **484 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`3d44cf34...c234d7b3e`), backups podados a prev55/prev56.

### Cierre v0.5.46 (2026-12-27)
- Release `v0.5.46` publicada en GitHub (commit `5e86fa4`, tag anotado
  `v0.5.46`, paquete `lphant-engine-20261227.tar.gz`, SHA-256
  `a9f740fd31d09a014566133971b1b23a3b7b960f7aa20c8dd430762ff1f954d4`, CI
  verde run `52172880508`) y desplegada en `opi5` (ARM64, binario SHA-256
  `0e6829d0538eee650767ae1871e76163370008e6162337e1e0863775bb3d2dc8`,
  backup `/home/pi/lphant-engine.bak-0.5.45-prev55`).
- **Status** sin kicker `Server connection` y refresco cada 5 s. **484 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`3d44cf34...c234d7b3e`), backups podados a prev54/prev55.

### Cierre v0.5.45 (2026-12-27)
- Release `v0.5.45` publicada en GitHub (commit `815bdee`, tag anotado
  `v0.5.45`, paquete `lphant-engine-20261227.tar.gz`, SHA-256
  `692e2ede3f13b9d7270b7390f37a0e4d18989f6de90068c6449e5b15838c238d`, CI
  verde run `52170582922`) y desplegada en `opi5` (ARM64, binario SHA-256
  `1ff9ecf380037c33c3ce0a81ab77b9f5eaf15241eb2cfd47fe8ba39cef107946`,
  backup `/home/pi/lphant-engine.bak-0.5.44-prev54`).
- **Servers** sin columnas Ping/Description y `min-width` 760px. **484 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`3d44cf34...c234d7b3e`), backups podados a prev53/prev54.

### Cierre v0.5.44 (2026-12-27)
- Release `v0.5.44` publicada en GitHub (commit `6aebded`, tag anotado
  `v0.5.44`, paquete `lphant-engine-20261227.tar.gz`, SHA-256
  `d03261120c708717c013805cf84b65382570191c0bdd3ed496b0216dab7071ba`, CI
  verde run `52167479149`) y desplegada en `opi5` (ARM64, binario SHA-256
  `c6956655bae0f5084fb1ec0fc6dbe8fd2e46e789a17573aa2e9b3f6ed3e610b6`,
  backup `/home/pi/lphant-engine.bak-0.5.43-prev53`).
- `wait_for_upload_slot` espera en la cola del peer hasta 300 s al recibir
  `QueueRanking`, en vez de desconectar de inmediato. **484 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`3d44cf34...c234d7b3e`); backups podados (máx. 2):
  binario `prev52`/`prev53`, config `prev52`/`prev53`.

### Cierre v0.5.43 (2026-12-27)
- Release `v0.5.43` publicada en GitHub (commit `fc37e49`, tag anotado
  `v0.5.43`, paquete `lphant-engine-20261227.tar.gz`, SHA-256
  `b8429b2a6e0ed11a3fb51a5d5906d0b2d3c52930824288f5517ea1ab587cda03`, CI
  verde run `52165517116`) y desplegada en `opi5` (ARM64, binario SHA-256
  `840ef4b00307baf4942bd362e5b9bb316cf4c525a2fff099a186f030d1d453db`,
  backup `/home/pi/lphant-engine.bak-0.5.42-prev52`).
- Default `MaxUploadRate` subido a 1024 KB/s (1 MB/s). `scripts/prune-opi5-
  backups.sh` ejecutado tras el deploy: conserva los 2 backups más recientes
  de config (`prev51`/`prev52`) y 1 de binario (`prev52`); **483 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`3d44cf34...c234d7b3e`).

### Cierre v0.5.42 (2026-12-27)
- Release `v0.5.42` publicada en GitHub (commit `2b0a1ea`, tag anotado
  `v0.5.42`, paquete `lphant-engine-20261227.tar.gz`, SHA-256
  `c599fd73e40898e62425008200bf330b3feb2d74dd0f80a51b9c6554ea360eed`, CI
  verde run `52150313162`) y desplegada en `opi5` (ARM64, binario SHA-256
  `8d7dddd3d93a4d31548a0647883420ed2b02b9ef294babaea396b02d0d7cc465`,
  backup `/home/pi/lphant-engine.bak-0.5.41-prev51`).
- MCP ampliado a **16 herramientas** (`lphant_sources/fileinfo/uploads/config/
  kad/stop/resume/cancel` además de las 8 previas). Verificado por SSH MCP:
  `tools/list`=16, `lphant_sources`=“No sources found”, `lphant_config`=
  `MaxUploadRate = 1024`. **483 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` con
  `MaxUploadRate=1024` (`3d44cf34...c234d7b3e`,
  backup `config.xml.bak-0.5.41-prev51`).

### Cierre v0.5.41 (2026-12-27)
- Release `v0.5.41` publicada en GitHub (commit `df7e27c`, tag anotado
  `v0.5.41`, paquete `lphant-engine-20261227.tar.gz`, SHA-256
  `481edc8ae8a5d3549be65c1d17595ebd445dd9b07184eb291e7b33dbbbe14cc3`, CI
  verde run `52093138990`) y desplegada en `opi5` (ARM64, binario SHA-256
  `80c0084acf2985525746d12757447571527caa13c899762801b47d42e1f5b2bb`,
  backup `/home/pi/lphant-engine.bak-0.5.40-prev50`).
- Diagnóstico: el servidor conectado (`ed2k-rust`) responde `FoundSources` con
  **0 fuentes** para los hashes de “mitologia vasca”; `GlobalGetSources` UDP a
  todos los servidores encuentra 1 fuente válida para el `.cbr`
  (`79.148.207.189:25871`) y `168.46.0.0:4662` (inválida/filtrada) para 5 PDFs.
  El `.cbr` quedó reintentando con el peer en cola (pos. 129, cuarentena 60 s).
- **482 tests**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`3d44cf34...c234d7b3e`, backup `config.xml.bak-0.5.40-prev50`).

### Cierre v0.5.40 (2026-12-27)
- Release `v0.5.40` publicada en GitHub (commit `2f9aace`, tag anotado
  `v0.5.40`, paquete `lphant-engine-20261227.tar.gz`, SHA-256
  `06339895352e643273a51dc25634139cb77c287aa092531cf566d81b4c4917a6`, CI
  verde run `52083103864`) y desplegada en `opi5` (ARM64, binario SHA-256
  `0f0d89f53c8502cd62c305c86dc5a5c832f180689ce2c2d3822e8cdd8b01c70c`,
  backup `/home/pi/lphant-engine.bak-0.5.39-prev49`).
- MCP real `lphant-engine --mcp`: servidor stdio JSON-RPC con 8 herramientas
  (`lphant_status/files/shared/search/download/add_link/bittorrent_list/
  bittorrent_action`). **480 tests**.
- OpenCode `/home/zital/.config/opencode/opencode.json` con servidor local
  `lphant` vía `ssh -T pi@opi5 /usr/local/bin/lphant-engine --mcp
  --daemon-dir /run/lphant` (backup
  `opencode.json.bak-pre-lphant-mcp-20261227`); namespace `lphant` conectado y
  probado con `status`, `shared` y `bittorrent_list`.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` con
  `MaxUploadRate=1024` intacto
  (`3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `shared` con GTA ZIP + ISO.

### Cierre v0.5.39 (2026-12-26)
- Release `v0.5.39` publicada en GitHub (commit `4179ba1`, tag anotado
  `v0.5.39`, paquete `lphant-engine-20261226.tar.gz`, SHA-256
  `3a1187ac4a7c9d7799cc5a9a86b8e21e8feba95f04f95be974caa3ca5f9b7446`, CI
  verde run `51976325009`) y desplegada en `opi5` (ARM64, binario SHA-256
  `04fb073d68bd417e106441af54758b39dc874f0df5065756a40306cb566da4cf`,
  backup `/home/pi/lphant-engine.bak-0.5.38-prev48`).
- Home: `updateUploadSpeed(row, bytesPerSec)` actualiza cada segundo la celda
  `.upload-speed` y el `.detail-upload-speed` del panel **Detalles** enlazado
  por `aria-controls` (eDonkey/Kad y torrents). **475 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` con
  `MaxUploadRate=1024` (SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`, backup
  `config.xml.bak-0.5.38-prev48`), `shared` con los 4 ficheros a los ~2 s,
  torrent GTA 100% en seeding.

### Cierre v0.5.38 (2026-12-26)
- Release `v0.5.38` publicada en GitHub (commit `538aadb`, tag anotado
  `v0.5.38`, paquete `lphant-engine-20261226.tar.gz`, SHA-256
  `a67528024ae648150dd6f6dc213063a292f0e58a7883e431077daa6ec88eecf0`, CI
  verde run `51949049683`) y desplegada en `opi5` (ARM64, binario SHA-256
  `f4233080e2cd2d02e2cad4841dc0d98f6eb79ceb1bcac3b7838e12a129c15a53`,
  backup `/home/pi/lphant-engine.bak-0.5.37-prev47`).
- Home: error de descarga retirado de la fila principal (Progress) y
  conservado solo en **Detalles**; sin CSS/JS `.download-error`. **475 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.37-prev47`), `shared` con
  los 4 ficheros (GTA ISO cacheado) a los ~2 s, torrent GTA 100% en seeding.

### Cierre v0.5.37 (2026-12-26)
- Release `v0.5.37` publicada en GitHub (commit `cf40afb`, tag anotado
  `v0.5.37`, paquete `lphant-engine-20261226.tar.gz`, SHA-256
  `0eb6407038811627413db61f435672d32980e4381373a349bb6b0414e49e1fb5`, CI
  verde run `51945195473`) y desplegada en `opi5` (ARM64, binario SHA-256
  `1f29f005e007b6bdf8736b98ed4dab200f5007e276ae80736d3ce6fa42faf7a5`,
  backup `/home/pi/lphant-engine.bak-0.5.36-prev46`).
- Search → Download eDonkey consulta `GetSources` inmediatamente (además de
  la fuente del resultado); `note_sources_exhausted` conserva el error del
  peer en cuarentena y espera a que expire. **475 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.36-prev46`), `shared` con
  los 4 ficheros (GTA ISO cacheado) a los ~2 s, torrent GTA 100% en seeding.

### Cierre v0.5.36 (2026-12-26)
- Release `v0.5.36` publicada en GitHub (commit `0f8b364`, tag anotado
  `v0.5.36`, paquete `lphant-engine-20261226.tar.gz`, SHA-256
  `abbeee33100581e1efb18404e3f9501ebd601a2bdc22a8bea8d641061a127435`, CI
  verde run `51921960162`) y desplegada en `opi5` (ARM64, binario SHA-256
  `13cde7882d4fa8616292d7ec00572ea5192a36efd4c42e0b7159f6b0f9237896`,
  backup `/home/pi/lphant-engine.bak-0.5.35-prev45`).
- Home refresca `/api/status` cada **1 s** con guard `refreshInFlight`;
  **Uploading** se actualiza en vivo (eDonkey/Kad vía `uploads[].speed` y
  torrents vía `bittorrent[].upload_bytes_per_sec`) en las celdas
  `.upload-speed`. **474 tests**; Playwright 3 peticiones en 3,3 s sin errores.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.35-prev45`), `shared` con
  los 4 ficheros (GTA ISO cacheado) a los ~2 s, torrent GTA 100% en seeding.

### Cierre v0.5.35 (2026-12-26)
- Release `v0.5.35` publicada en GitHub (commit `e388dfa`, tag anotado
  `v0.5.35`, paquete `lphant-engine-20261226.tar.gz`, SHA-256
  `558aaa4325f2e08bb3d34f6f9fe827021321c907fa6fc55c51fe0de3395d068e`, CI
  verde run `51920467306`) y desplegada en `opi5` (ARM64, binario SHA-256
  `616cf8ca1b2230f89765d8b7cb0a5b8acfc28a4b245dda5a79ff386b4f1e45de`,
  backup `/home/pi/lphant-engine.bak-0.5.34-prev44`).
- Home → Uploads muestra **Uploading** (velocidad actual, B/s) en lugar de
  **Uploaded**; detalle igual; eDonkey/Kad por peer muestreado y BitTorrent
  con `upload_bytes_per_sec`. **474 tests**; Playwright Home escritorio/móvil.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.34-prev44`), `shared` con
  los 4 ficheros (GTA ISO cacheado) a los ~2 s, torrent GTA 100% en seeding.

### Cierre v0.5.34 (2026-12-25)
- Release `v0.5.34` publicada en GitHub (commit `f14709f`, tag anotado
  `v0.5.34`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `5d9afe958311bc6851398f6477872f6226e8cdbb80476acd9456d7c17f522473`, CI
  verde run `51860473526`) y desplegada en `opi5` (ARM64, binario SHA-256
  `00fe58ee05e66af923191d8241584a9ca8e8cabe87bb89b670e7ded79b6520cf`,
  backup `/home/pi/lphant-engine.bak-0.5.33-prev43`).
- `SharedFolders`: caché de hashes acepta cambios de `mtime` en una ventana
  de gracia alrededor del arranque (misma ruta/tamaño) para no rehashear el
  GTA ISO de 206 GB cuando librqbit lo toca al reiniciar; la caché guardada
  conserva los 4 hashes (`2ecc77...1999` para GTA ISO) y `shared` muestra los
  4 ficheros a los ~2 s. **473 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.33-prev43`), torrent GTA
  100% en seeding.

### Cierre v0.5.33 (2026-12-25)
- Release `v0.5.33` publicada en GitHub (commit `d6082ce`, tag anotado
  `v0.5.33`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `59c6338a71c58bd7863a68f1c37918936201de4c7746dcffb122e5ef7002553c`, CI
  verde run `51860166469`) y desplegada en `opi5` (ARM64, binario SHA-256
  `6025c0116c1c7ef11cf340d71c59392f13f6c1259a8ceaeb6f5af47ef380477c`,
  backup `/home/pi/lphant-engine.bak-0.5.32-prev42`).
- **Config** simplificada (sin códigos crudos, badges de tipo, títulos
  duplicados ni descripción larga de contraseña); Playwright Config e i18n
  26/26. **473 tests**. El reinicio mostró que librqbit actualiza el `mtime`
  del GTA ISO, resuelto en `v0.5.34`.

### Cierre v0.5.32 (2026-12-25)
- Release `v0.5.32` publicada en GitHub (commit `1720307`, tag anotado
  `v0.5.32`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `4530b3864f975ca366e0641fe739dfae72d448cf5812ec18e3aaa0b455089400`, CI
  verde run `51844684003`) y desplegada en `opi5` (ARM64, binario SHA-256
  `237cc5e354cb6cc82afa024a9a97c4d1b2b38c05d66e8d35792ed5ba401ae049`,
  backup `/home/pi/lphant-engine.bak-0.5.31-prev41`).
- `SharedFolders`: primer escaneo acepta ficheros grandes con hash cacheado
  (en `opi5` los 3 cacheados aparecen a los ~2 s del arranque) y el hash de
  grandes nuevos corre en `shared_folder_hash_jobs` en segundo plano sin
  bloquear el resto; GTA ISO (206 GB) se está hasheando en segundo plano para
  quedar cacheado y compartirse al terminar. **473 tests**.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.31-prev41`).

### Cierre v0.5.31 (2026-12-25)
- Release `v0.5.31` publicada en GitHub (commit `531d04c`, tag anotado
  `v0.5.31`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `cef633e4bf19b8a9f307769ba268a491f0b69ec0d63e7127bdee7d89043b6aec`, CI
  verde run `51844072283`) y desplegada en `opi5` (binario SHA-256
  `4fe3a4e180aa55ab3285c37a458976ac179d5f7be20fbee81eead257a7bd6c03`,
  backup `/home/pi/lphant-engine.bak-0.5.30-prev40`).
- **Files** con `Cache-Control: no-store`, auto-refresco cada 5 s y mensaje
  vacío aclarando ficheros propios en **Shared folders**; **473 tests**. El
  reinicio reveló que `SharedFolders` aún tardaba en poblar por el hash de
  ficheros grandes, corregido en `v0.5.32`.

### Cierre v0.5.30 (2026-12-25)
- Release `v0.5.30` publicada en GitHub (commit `7579c90`, tag anotado
  `v0.5.30`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `47c56a5f353bcbe115bd5a48272d7615d795c54301e7e04cb8df92638820f10a`, CI
  verde run `51835789427`) y desplegada en `opi5` (ARM64, binario SHA-256
  `60a698c49737cbd2ae309f6a31be01ed6993909573df7cc2042e961035bbed6f`,
  backup `/home/pi/lphant-engine.bak-0.5.29-prev39`).
- Search: controles de orden con icono SVG de flecha ascendente/descendente
  en lugar de `ascending`/`descending`; `Size`/`Availability` visibles y texto
  completo traducido en `aria-label`/`title`. **472 tests**; Playwright Search
  escritorio/móvil OK.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.29-prev39`), torrent GTA
  100% en seeding.

### Cierre v0.5.29 (2026-12-25)
- Release `v0.5.29` publicada en GitHub (commit `aa893b0`, tag anotado
  `v0.5.29`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `1ae2b7603bc081d52b4d4a2801e74b7ccb52c854b1cb76562adb77352c82ce5b`, CI
  verde run `51833654064`) y desplegada en `opi5` (ARM64, binario SHA-256
  `08376cdf1d4b22347db71e315d5dd0897fba1e91416677fd040b4bc934ed6774`,
  backup `/home/pi/lphant-engine.bak-0.5.28-prev38`).
- Search: sin párrafo de ayuda ni `placeholder="ubuntu"`; botón **Apply**
  eliminado y **Results per page** aplicado automáticamente al cambiar de
  valor (GET a `/search` conservando `sort`/`dir`). **472 tests**; Playwright
  Search escritorio/móvil OK.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.28-prev38`), torrent GTA
  100% en seeding.

### Cierre v0.5.28 (2026-12-25)
- Release `v0.5.28` publicada en GitHub (commit `9a26a2c`, tag anotado
  `v0.5.28`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `41824b1d185cd721508c214cad0db8e28e9ca0a885845cf1e0baa11c0b7e303e`, CI
  verde run `51832066568`) y desplegada en `opi5` (ARM64, binario SHA-256
  `6b80e8a184d93739458d1c106d0e5e967a005403c9759a295d63fe43c081038a`,
  backup `/home/pi/lphant-engine.bak-0.5.27-prev37`).
- Home: eliminados los `<details>` de **Add** y sustituidos por la barra
  compacta `.quick-add` con enlace unificado y subida `.torrent` siempre
  visibles; botones **Add** / **Upload**, mismas rutas/validaciones/toasts e
  i18n. **472 tests**; Playwright Home 39/39 e i18n 26/26.
- `lphant.service` activo, web 302 `/login` en `:4711`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.27-prev37`), torrent GTA
  100% en seeding.

### Cierre v0.5.27 (2026-12-25)
- Release `v0.5.27` publicada en GitHub (commit `8cbf174`, tag anotado
  `v0.5.27`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `236fce375c5d5260170fdb44520c1e6c705135ced5868c7e9d8415699430accd`, CI
  verde run `51808415333`) y desplegada en `opi5` (ARM64, binario SHA-256
  `4ce7229c3e67a88ec0c106164a9558f66776b3c69c239afb33a400ccc53aba37`,
  backup `/home/pi/lphant-engine.bak-0.5.26-prev36`).
- Files Uploaded suma eDonkey + BitTorrent (matching por tamaño exacto +
  basename contra cada entrada de `TorrentInfo.files`, multi-fichero incluido)
  con tooltip de desglose; acumulado BitTorrent persistido en
  `<bt persistence dir>/uploaded.stats` con manejo de reset tras reinicio.
  **472 tests** (+3).
- `lphant.service` activo, web 302 `/login`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.26-prev36`), torrent GTA
  100% en seeding.

### Cierre v0.5.26 (2026-12-25)
- Release `v0.5.26` publicada en GitHub (commit `1337273`, tag anotado
  `v0.5.26`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `ca57a472c383ba8e756f73c0d226b724e28349b0bd0d7d287c10a27d5a3d5738`, CI
  verde run `51803228199`) y desplegada en `opi5` (ARM64, binario SHA-256
  `781365709d4d2b32b7415f23b3f2cb9ca4a7e79f5e244946f1ce281b51c8bc5a`,
  backup `/home/pi/lphant-engine.bak-0.5.25-prev35`).
- i18n web completa: inglés por defecto; `Language` en Config selecciona
  English/Español/Euskara/Français (recarga al guardar); catálogos `es-ES`,
  `eu-ES`, `fr-FR` con fallback a inglés; HTML/attrs dinámicos localizados y
  `window.LPHANT_I18N`/`window.tr` para scripts. **469 tests** (+4);
  Playwright Home 39/39 e i18n 26/26 checks.
- `lphant.service` activo, web 302 `/login`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, `Language=en-US`, backup `config.xml.bak-0.5.25-prev35`),
  torrent GTA 100% en seeding.

### Cierre v0.5.25 (2026-12-25)
- Release `v0.5.25` publicada en GitHub (commit `af6c7dd`, tag anotado
  `v0.5.25`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `d1a71f56ae6baacf63b221f87069643f61e78f62e8b007beb4bb6fc4564faf82`, CI
  verde run `51793647663`) y desplegada en `opi5` (ARM64, binario SHA-256
  `a0819ab55940c5272fc05a228e06097731b53850fee51bb21d8ff35fcca003ed`,
  backup `/home/pi/lphant-engine.bak-0.5.24-prev34`).
- Home: formulario único **Añadir por enlace** (eDonkey/magnet/URL
  `.torrent`, `POST /add-link`) y **Subir archivo .torrent**
  (`POST /bt-upload`, binario hasta 8 MiB validado con `TorrentInfo::parse`);
  JS `enhanceForm` y rutas legacy intactas. Playwright 39/39 checks.
- `lphant.service` activo, web 302 `/login`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.24-prev34`), torrent GTA
  100% en seeding; **465 tests**.

### Cierre v0.5.24 (2026-12-25)
- Release `v0.5.24` publicada en GitHub (commit `9d61cc5`, tag anotado
  `v0.5.24`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `e44c3eb7c100c5dbdda7ce683b58ae4179f424e27c30a3459a866bed89397be3`, CI
  verde run `51788658657`) y desplegada en `opi5` (ARM64, binario SHA-256
  `18483af0ba57a577b01d15848adeb209f7a3702fd85a8549de945d9a68759c4a`,
  backup `/home/pi/lphant-engine.bak-0.5.23-prev33`).
- Home responsive sin scroll horizontal: tablas fluidas y cards apiladas en
  `≤1024px`; detalles con `detail-list`/`detail-item` (peers, trackers,
  matches) y wrap seguro de URLs/hashes/ed2k; `detail-row[hidden]` blindado
  en responsive. Playwright 37/37 checks escritorio/móvil.
- `lphant.service` activo, web 302 `/login`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.23-prev33`), torrent GTA
  100% en seeding; **463 tests**.

### Cierre v0.5.23 (2026-12-25)
- Release `v0.5.23` publicada en GitHub (commit `d7512a3`, tag anotado
  `v0.5.23`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `e3f98780613cb218cb0c7605c95117917aac9684b76632100a78745c9d4b125c`, CI
  verde run `51787030917`) y desplegada en `opi5` (ARM64, binario SHA-256
  `ec8bf6938d20decd6f351e17a55d8ec7e3728b5ceed0672bbb49684150c083f0`,
  backup `/home/pi/lphant-engine.bak-0.5.22-prev32`).
- Home: botón-icono de info en primera columna **Info** de cada fila (44×44,
  `aria-label`/`title`, SVG info) y scroll suave del panel de detalle
  (`scrollIntoView`, `prefers-reduced-motion`); `Esc`, panel único y
  persistencia intactos. Playwright 31/31 checks escritorio/móvil.
- `lphant.service` activo, web 302 `/login`, `config.xml` intacto
  (`557aa5...7f814d7cbe`, backup `config.xml.bak-0.5.22-prev32`), torrent GTA
  100% en seeding; **463 tests**.

### Cierre v0.5.22 (2026-12-25)
- Release `v0.5.22` publicada en GitHub (commit `6c6195c`, tag anotado
  `v0.5.22`, paquete `lphant-engine-20261225.tar.gz`, SHA-256
  `e81f8965d26a51eec88fbe1424a8476217242466b8b5c3c0a500c45557054542`, CI
  verde run `51785277837`).
- `opi5` (ARM64) actualizado a `0.5.22` (SHA-256
  `99436c1de9b5c9a0c465193b270208e3e907a5f49f33e9917c59dfd73bffd802`,
  backup `/home/pi/lphant-engine.bak-0.5.21-prev31`): `lphant.service`
  activo, web 302 `/login` en 4711, `/home/pi/lphant/src` sincronizado y
  recompilado; `config.xml` migrado a 42 claves añadiendo solo
  `HybridListenPort=0` (SHA-256
  `557aa5237507d00aebce42b7bd9211d0b03d0f434a8bd30414c4917f814d7cbe`,
  backup `config.xml.bak-0.5.21-prev31`); torrent GTA completo
  (`206,358,904,832` bytes, MD5 `25b20a4783b13e76b71abc05e354ded9`) en
  seeding.
- **463 tests** (+5); Playwright 21/21 checks en Home simplificada.

### Seguimiento torrent GTA — completado (2026-12-25)
- Monitor read-only en `opi5` hasta 100%: `206,358,904,832 / 206,358,904,832`
  bytes (03:51:31 CET), fichero `/home/pi/lphant/downloads/Grand Theft Auto VI.iso`
  completo, seeding con `uploaded≈604 MB` y subida ~32 KB/s, `lphant.service`
  activo, web 302 `/login`, `config.xml` intacto (`2cc432...5e16a5f`).
- Sin cambios en config/torrent/ISO/`opencode.sh`.

### Cierre v0.5.18 (2026-12-24)
- Release `v0.5.18` publicada en GitHub (commit `4bb3403`, tag anotado,
  paquete `lphant-engine-20261224.tar.gz`, SHA-256
  `9ecddef0ee742cccba1270e69b45b1cfc9ac4969586d0cbd0b446a103fa46d49`).
- `opi5` actualizado a ARM64 `0.5.18` (SHA-256
  `f92c38da9f7a248340f8949ddc38bf4b1c27e4795293aeb5c84eef980203896d`,
  backup `/home/pi/lphant-engine.bak-0.5.17-prev27`): `lphant.service`
  activo, web 302 login, `/home/pi/lphant/src` sincronizado/recompilado y
  `config.xml` intacto (`2cc432...5e16a5f`).
- CI del push en verde (run `51554850144`, rerun); se corrigió la colisión de
  directorios temporales de `session/tests.rs` en `main` (sin cambio de
  binario). `./tests/all.sh` y clippy con `/usr/bin/rustc` verdes; **414
  tests**.
- Siguiente candidato: diagnóstico de trackers/DHT de BitTorrent y
  seguimiento del torrent GTA; no tocar config/`.iso`/torrent sin
  confirmación.

Criterio global: `cargo fmt --all` y `cargo test --workspace` en `engine/` en
verde. No se tocan las tareas G1–G5 ni `opencode.sh`.

**Política de release/deploy (2026-12-25):** el usuario autorizó publicar
release y desplegar siempre; no detener el bucle para pedir aprobación de
release/tag/publicación/despliegue en `opi5`.

## Handoff para el siguiente agente (2026-12-22)

### Estado de `pi@opi5` (verificado 2026-12-23)
- `lphant.service` activo/habilitado; `amule.service` detenido/deshabilitado.
- Binario ARM64 `/usr/local/bin/lphant-engine` actualizado el 2026-12-23
  23:00 (`lphant-engine 0.5.17` con subida eDonkey sin locks globales durante
  E/S, SHA-256
  `694f53aaa246793bcaf9171dcb386d54078944b638157cbe6e32348ba85eff5f`),
  con
  `config/password`, `Set/Change web password`, botón **Save** azul primario,
  **eDonkey Username** editable en Config → eDonkey / Kad (solo lectura en
  Status), refresco de `SharedFolders` no bloqueante, torrents persistentes
  en `/home/pi/.config/lphant/bittorrent/` (`session.json`/`.bitv`), iconos
  unificados torrent/eDonkey y Speed `Checking…` durante `initializing`. `/home/pi/lphant/src`
  está sincronizado con `engine/` y recompilado en ARM64; backup previo en
  `/home/pi/lphant-engine.bak-0.5.16-prev26` (anteriores `prev*`);
  persistencia librqbit en `/home/pi/.config/lphant/bittorrent/`
  (`session.json` + `.torrent` + `.bitv`), `bittorrent.state` migrado y
  eliminado.
- Config `/home/pi/.config/lphant/config.xml`: 41 claves de config + 42
  propiedades con `RemotePassword` y `UserName=lphant` (SHA-256 del fichero
  `2cc432013b032206aee8a5292c9e39e959ae310b7d9215ce7d8e05dc08e16a5f`);
  `MaxDownloadRate=5120`, `MaxUploadRate=10` (restaurado),
  `MaxSourcesPerFile=20`, `MaxConnections=100`, `AutoReconnect=True`,
  `AutoReconnectKad=True`, `BTMaxConnectionsPerFile=20`,
  `BTMaxConnectionsTotal=100`, `BTSeedRatio=200`, sin
  `StartNextStoppedFile`/`BTSeedTime`. `server.met` con 24 servidores
  (SHA-256 `57bd4df375c1f37eae65626ea8da46256fdeed07015755bbe63178c8a5a6ec26`).
- Web `http://opi5:4711` / `http://192.168.2.25:4711`, ahora con contraseña
  web configurada (`RemotePassword` presente; login con la contraseña actual
  devuelve `302 /`, incorrecta `200`, Logout visible y Config → Others muestra
  **Change web password**). `RemotePassword` no aparece en `/api/status`.
- `shared`: `GTA 6 Grand Theft Auto VI-The Album 2026.zip` (`143,010,883` B),
  `Ultimate Impact Reborn 03 (Panini) [Tildoras, CRG].cbr` (`65,817,139` B) y
  `ubuntu-26.04-desktop-amd64.iso` (`6,518,974,464` B, SHA-256
  `487f87faaf547ea30e0aba4d5b53346292571256b25333a978db1692bcee9dd2`,
  idéntico a `releases.ubuntu.com/26.04/SHA256SUMS`).
- Cola pendiente (5, 0% con `no sources yet`): 1984, Lords of Dogtown, SAP,
  lphant v1.11 y lphant v2.00; pares en `/home/pi/lphant/tmp`
  `003/005/006/009/011.part` + `.met` (Ubuntu ya finalizado y limpio).
- Backup de la sesión: `/home/pi/lphant/backup-20261222-174740`.
- Red: IP pública `91.116.161.248`; eDonkey connected a
  `85.17.116.222:6082` (`ed2k-rust`, único servidor con fuentes; los demás
  probados devuelven 0); Kad ~80 nodos; BitTorrent escucha `0.0.0.0:51413`
  con port-forward del router `51413 → 192.168.2.25:51413`; T41g validado
  (`check-host.net` + transferencia 15/15 por IP pública).
- T41f: **completada y firmada por el usuario el 2026-12-23**. Revisión live
  Chromium/Playwright (`analysis/t41-release-validation.md`); el usuario
  aprobó todo salvo el color del botón **Save** de **Change web password**, que
  se cambió a azul primario y se verificó en `opi5`.

### Próximos pasos sugeridos
1. No hay tareas gated pendientes: T41f quedó cerrada con la firma visual del
   usuario (2026-12-23).
2. Decidir si insistir en las 5 descargas sin fuentes (no hay peer inicial
   alcanzable en `ed2k-rust`; 1984/SAP tienen resultados pero peers muertos;
   Lords/lphant sin resultados). No borrar sin confirmación.
3. CI de `v0.5.17` en verde el 2026-12-23 (run `51448717833`, commit
   `6600a23`).
4. `opi5` actualizado y verificado el 2026-12-23 (binario `0.5.17`, servicio
   activo y web con login funcionando; `shared` con 3 ficheros y torrent GTA
   `live` con fastresume ~8.74 GB).
5. `v0.5.17` publicada el 2026-12-23 con la subida eDonkey sin bloquear
   `UploadQueue`/`CreditLedger` durante E/S (395 tests); no quedan releases
   pendientes.

### Próxima sesión — candidatos (2026-12-24)

Estado de partida: `main` en `6600a23`, CI verde, `opi5` en `0.5.17`, **395
tests**, árbol limpio salvo `rust/` sin trackear. No hay tareas gated ni
releases pendientes.

1. **Recomendado: Kad/fuentes muertas estilo aMule**
   - Revisar `reference/`/`decompiled/` (`DeadSourceList`, `PartFile.cpp`) y
     aplicar políticas de fuentes muertas/TTL/reintentos (`GetMaxSources`,
     `MAX_SOURCES_FILE_SOFT/UDP`) en `engine/crates/ed2k`/`kad`.
   - Tests: fuente muerta entra en cuarentena y deja de pedirse hasta TTL;
     límite de fuentes por fichero respetado; reintento no bloquea.
2. **eDonkey subida: siguiente paso tras liberar locks**
   - Cola de peticiones por peer (`MAX_BLOCK_REQUESTS=256` estilo aMule
     `UploadClient.cpp`/`UploadQueue`) y fairness entre peers; estado actual
     ya libera `UploadQueue`/`CreditLedger` durante E/S.
   - Tests con varias `RequestParts` encoladas, cancelación y reparto entre
     dos peers sin bloquear grants/créditos.
3. **BitTorrent: diagnóstico de trackers/DHT**
   - Exponer estado/errores de trackers/DHT (si librqbit lo permite) en
     `/api/status`/Home y seguir la evolución del torrent GTA (~8.74 GB,
     `live`, fastresume).
4. **No tocar sin confirmación**: config de `opi5` (SHA-256 `2cc432...`),
   `Grand Theft Auto VI.iso` sparse de 206 GB ni estado del torrent; `rust/`
   local no se commitea.
5. Al cerrar un bloque: `./tests/all.sh`, clippy con
   `--config 'build.rustc="/usr/bin/rustc"'`, revisar docs y publicar
   `v0.5.18` solo con aprobación explícita.

### Notas de entorno
- El shim local de Cargo (`~/.cargo/config.toml`, `build.rustc=...shim.sh`)
  rompe `cargo clippy`; ejecutar:
  `cargo clippy --config 'build.rustc="/usr/bin/rustc"' --workspace --all-targets -- -D warnings`.
- `./tests/all.sh` ejecuta fmt, tests y release build; no incluye clippy.
- `rust/` en la raíz es un directorio local sin trackear (artefactos antiguos),
  no incluirlo en commits.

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

## Post-0.5.8 — validación T41 (T41a–T41e)

T41 se divide en comprobaciones atómicas. Evidencias temporales en
`/tmp/opencode/t41` (no versionar binarios grandes); el informe final va en
`analysis/t41-release-validation.md`. Si la red pública/servicio no está
disponible o hace falta una acción manual, detenerse con
`SUPERVISION_NEEDED` sin inventar evidencias.

### T41a — Validación eDonkey en red pública

- [x] Con el binario release `lphant-engine`, conectar a un servidor público
  (p.ej. el usado en G4), verificar login/`status`, `search gutenberg`,
  descargar el EPUB conocido de 231169 B (`4152056EB61A3333D54AEB51BC442B8D`),
  comprobar finalización, tamaño y SHA-256
  (`13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e`), y
  comprobar `sources <n>` y `sources <n> /D`.
- Aceptación: evidencia reproducible anotada (comandos, salida clave, hash) en
  `analysis/t41-release-validation.md`; sin ficheros temporales en el repo;
  `./tests/all.sh` verde.

### T41b — Validación Kad en red pública

- [x] Arrancar Kad con `--kad-port`, hacer `kad bootstrap` con contactos
  públicos, `kad firewall`, `kad searchkey` de `ubuntu`
  (`2a85d7a56b404d264a2a682dd1b68fa8`) y `kad search` de un hash encontrado;
  comprobar que no se queda bloqueado en contactos inalcanzables.
- Aceptación: evidencia reproducible anotada en
  `analysis/t41-release-validation.md`; sin binarios/estado en el repo;
  `./tests/all.sh` verde.

### T41c — Validación BitTorrent pública (saliente)

- [x] `bt add` con una URL `.torrent` pública real y un magnet real,
  comprobar `bt` con estado/progreso, `pause`/`resume`/`remove`; validar que
  la URL HTTP(S) funciona en `bt add` sin descargar el contenido completo.
- Aceptación: evidencia reproducible anotada en
  `analysis/t41-release-validation.md`; sin ficheros descargados en el repo;
  `./tests/all.sh` verde.

### T41d — Validación web/API automatizada de 0.5.8

- [x] Arrancar `lphant-engine` con web y password, y verificar por HTTP:
  login correcto/incorrecto, token de sesión y rechazo de cookie falsificada,
  logout/revocación, Home y filtros de red, búsqueda eDonkey/Kad con
  ordenación `size`/`availability`, `addlink` y configuración persistidos,
  controles `/control`, campos nuevos de `/api/status` y concurrencia durante
  una petición lenta.
- Aceptación: evidencia reproducible anotada en
  `analysis/t41-release-validation.md`; sin datos de prueba en el repo;
  `./tests/all.sh` verde.

### T41e — Cierre del informe de validación T41

- [x] Revisar que `analysis/t41-release-validation.md` cubra T41a–T41d con
  fecha, versión `0.5.8`, comandos y resultados; documentar explícitamente
  que T41f queda pendiente de supervisión (T41g y T42 se completaron después) y
  no marcar T41 como plenamente cerrado.
- Aceptación: informe coherente con el estado real; `./tests/all.sh` verde.

## Post-0.5.8 — cierre de cambios web sin release (T43–T44)

### T43 — Sincronizar documentación con los cambios web post-0.5.8

- [x] Actualizar `ROADMAP.md`, `ROADMAP-REMAINING.md`, `README.md`,
  `engine/README.md`, `analysis/web-interface.md` y `CHANGELOG.md` para reflejar
  el trabajo ya presente en `main` bajo `Unreleased`: pestañas Servers/Files,
  Config agrupada con controles tipados y auto-save, búsqueda unificada
  eDonkey+Kad, logo/favicon, pulido Cimientos UI/UX y comandos CLI nuevos
  (`connect`, `disconnect`, `servers refresh`, `sharedpriority`). Mantener la
  nota de release local `0.5.8` y los pendientes gated (T41f, T41g, T42).
- Sin bumpear versión, sin tag, sin push ni publicación.
- Aceptación: documentación coherente con el código y `CHANGELOG.md`;
  `./tests/all.sh` verde.

### T44 — Cobertura y calidad de la web post-0.5.8

- [x] Revisar y ampliar los tests de `engine/crates/web` (y CLI/config si
  aplica) para cubrir los cambios nuevos: Config agrupada con controles
  tipados/read-only y auto-save, `/server` (estado de conexión, prioridad,
  connect/refresh/disconnect), `/files` (prioridad compartida y auto-save),
  búsqueda unificada eDonkey+Kad con badges/errores independientes,
  `/assets/lphant-logo.svg` y feedback Working/Done/Error en acciones.
- Ejecutar `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` y `./tests/all.sh`;
  corregir avisos o regresiones razonables sin romper APIs existentes.
- Aceptación: tests nuevos/actualizados en verde, clippy limpio y suite
  completa verde.

## Post-0.5.8 — auditoría web automatizada previa a T41f

### T41f-auto — Auditoría web automatizada con Playwright/Chromium

- [x] Arrancar el binario release `lphant-engine` con `config.xml` y
  `server.met` de prueba (temporales en `/tmp/opencode/t41/browser`) y usar
  Playwright/Chromium para recorrer:
  - login (password correcta/incorrecta) y logout;
  - navegación Home, Search, Files, Servers, Config y Status;
  - auto-save de Config y prioridades, búsqueda combinada eDonkey+Kad, carga de
    `server.met`/acciones de Servers, y estados vacíos;
  - consola/errores de red y estados de carga.
- Capturar screenshots de escritorio (`1366×768`) y móvil (`390×844`) en
  `/tmp/opencode/t41/browser` (no versionar imágenes ni temporales).
- Revisar las capturas y el flujo con los skills locales
  `.opencode/skills/cimientos-de-ui` y `.opencode/skills/cimientos-de-ux`;
  corregir problemas concretos de UI/UX que aparezcan, con tests, sin romper
  rutas/API existentes ni cambiar la identidad visual.
- Aceptación: evidencia (capturas + hallazgos + cambios) anotada en
  `analysis/t41-release-validation.md`; `./tests/all.sh` verde; sin ficheros
  temporales en el repo. NO marcar T41f (firma visual del usuario), T41g ni
  T42; al terminar, el bucle debe detenerse en T41f con `SUPERVISION_NEEDED`.

## GATED — requieren supervisión explícita del usuario

### v0.5.22 — Release y despliegue en `opi5` — [x]

- [x] Subir versión a `0.5.22`, actualizar `CHANGELOG.md`/README/roadmap,
  empaquetar con `./engine/scripts/package.sh`, commit + tag anotado
  `v0.5.22`, publicar release en GitHub con el paquete y esperar CI verde.
- [x] Desplegar en `opi5` (ARM64) con backup del binario/config, instalación,
  reinicio de `lphant.service` y verificación (el arranque migra `config.xml` a
  42 claves añadiendo `HybridListenPort=0`).
- Incluye: puerto de seeding híbrido configurable (`HybridListenPort` /
  `--hybrid-port`, 42 claves), diagnóstico web/API del listener híbrido
  (`hybrid_listeners`), Home simplificada con **Detalles** por elemento y
  cross-network automática (`auto_matches`); **463 tests**.

### T40 — Release 0.5.8 y publicación

- [x] Revisión humana de los cambios pendientes, subir versión del workspace,
  README y `CHANGELOG.md`, ejecutar `./tests/all.sh`, commit de release, tag
  `v0.5.8` y publicar release/paquete si el usuario lo aprueba.
- Aceptación: aprobación explícita del usuario antes de cualquier bump de
  versión, tag o publicación; el bucle debe detenerse aquí.
- Completado como release local `v0.5.8` (commit `4092534`) por aprobación
  explícita del usuario; sin tag `v0.5.8` presente, sin push ni publicación en
  GitHub.

### T41 — Validación manual en red real y navegador (paraguas; ver T41a–T41g)

### T41f — Comprobación visual en navegador real

- [x] Abrir la web de `0.5.8` en un navegador real y revisar manualmente
  login/logout, navegación, filtros, búsqueda/ordenación, formularios
  `addlink`/config, botones de control y aspecto responsive.
- Revisión live Chromium/Playwright realizada el 2026-12-22 sobre `opi5`
  (escritorio/móvil, hamburguesa, Home/Servers/Config/Search/Files/Status;
  evidencia en `analysis/t41-release-validation.md` y
  `/tmp/opencode/t41f-live`).
- **Firma visual del usuario (2026-12-23)**: todo OK salvo el botón **Save**
  de **Change web password**, que debía usar el azul primario del resto de
  botones. Corregido en `render_web_password_item` (sin `class="secondary"`),
  con test de regresión, `./tests/all.sh`/clippy en verde, desplegado y
  verificado en `opi5`; T41f cerrada.

### T41g — Seeding BitTorrent entrante público

- [x] Probar la descarga desde un peer externo por el puerto público
  (p.ej. `51500`) con port-forward TCP/UDP en el router y documentar la
  evidencia (captura/peer/hash).
- Completada el 2026-12-22 en puerto `51413` (`91.116.161.248`: nodos
  externos `check-host.net` conectados; peer Python desde `vf2` por IP pública
  descargó 15/15 piezas de 231169 B con SHA-256 verificado; `uploaded_bytes`
  subió a 462338). Evidencia en `analysis/t41-release-validation.md`.
- Aceptación: requiere abrir reenvío de puertos y red pública; el bucle debe
  detenerse con `SUPERVISION_NEEDED: T41g: ...`.

### T42 — Publicación de v0.5.9 en GitHub

- [x] Publicar la release (v0.5.9 con los cambios acumulados): push de `main`
  y tag, crear release en GitHub y adjuntar el paquete opcional.
- Aceptación: requiere aprobación explícita del usuario antes de cualquier
  push, tag remoto o publicación; el bucle debe detenerse con
  `SUPERVISION_NEEDED: T42: ...`.
- Completada el 2026-12-22 con `v0.5.9` publicada en GitHub y paquete
  `lphant-engine-20261222.tar.gz` adjunto.

## Contexto de continuación (sesión 2026-12-22)

- `main` sincronizado con `origin/main` tras `git pull` (`d33b108..bb9cca5`).
  Commits incorporados después del commit de sesión `d33b108`:
  - `0bfc6a9` — `ed2k: finalize completed downloads and isolate temp parts`:
    temporales `.part`/`.part.met` en `TempFolders[0]` (fallback
    `<download-dir>/.tmp`), finalización a nombre real saneado/sin colisiones en
    `--download-dir` o `SharedFolders[0]`, limpieza de `.part.met`, migración
    de pares legacy, recuperación de completados en temp, registro de
    `SharedFolders` al arranque y limpieza al cancelar.
  - `3169d81` — `release: v0.5.9 with web, config and eDonkey download
    improvements`: bump a `0.5.9`, release publicada en GitHub con tag
    `v0.5.9` y paquete `lphant-engine-20261222.tar.gz`.
  - `d27bc29` — `docs: record v0.5.9 Chromium visual audit for T41f`:
    evidencia de la auditoría visual automatizada en
    `analysis/t41-release-validation.md`.
  - `bb9cca5` — `config: default AutoReconnect on and keep existing configs
    untouched`: `AutoReconnect=True` por defecto en configs nuevas (junto con
    `AutoReconnectKad`, `ICHEnabled`, `AutoExtendSearch`); los `config.xml`
    existentes conservan sus valores explícitos sin migración forzada; Kad se
    controla con `AutoReconnectKad`/`KadID`/`UDPPort`/`--kad-port` (no existe
    clave `UseKadProtocol`).
- Release `v0.5.9` publicada en GitHub (tag `v0.5.9`); `./tests/all.sh` en
  verde con 357 tests en ese punto (último commit `bb9cca5`; `main` actual
  tiene 376 tests con los fixes post-release).
- Despliegue actual en `pi@opi5`: `/usr/local/bin/lphant-engine` recompilado
  en ARM64 desde `/home/pi/lphant/src` (workspace sincronizado con `main` +
  fix de deduplicación de `.part.met`), `lphant.service` activo y habilitado;
  `amule.service` detenido/deshabilitado. Config en
  `/home/pi/.config/lphant/config.xml` (`MaxDownloadRate=5120`, 41 claves,
  `BTMaxConnectionsPerFile=20`, `BTMaxConnectionsTotal=100`, `BTSeedRatio=200`,
  `MaxSourcesPerFile=20`, `AutoReconnect=True`, `AutoReconnectKad=True`,
  `MaxConnections=100`, sin `StartNextStoppedFile`/`BTSeedTime`) y `server.met`
  con 24 servidores.
- Validación/limpieza 2026-12-22 tarde: backup previo en
  `/home/pi/lphant/backup-20261222-174740` (config, tmp y downloads). En
  `/home/pi/lphant/tmp` se eliminaron huérfanos `001/002.part` sin `.met`
  (Ubuntu heredado) y copias duplicadas `004/007/008/010/012` (mismo hash de
  `1984`, todos sparse a 0 bytes); se conservaron `003` (1984), `005` (Lords),
  `006` (SAP), `009` y `011` (lphant rar). `Lords of Dogtown` reparado a su
  tamaño real `7,929,322,707` bytes (antes `4,294,967,295`); el fix del motor
  deduplica `.part.met` por hash y trata `u32::MAX` como EOF en gaps >4 GiB.
  Verificado tras dos reinicios: 5 descargas únicas, 5 pares en `tmp`, sin
  nuevos `NNN.part`.
- Completados en `/home/pi/lphant/downloads`: GTA (`143,010,883` bytes) y
  Ultimate Impact (`65,817,139` bytes), sin `.part`/`.part.met` y registrados
  en `shared`.
- Fuentes eDonkey/Kad (2026-12-22): corregido el ciclo de descubrimiento:
  `kad_lookup_done` ahora caduca a los 60 s (`KAD_SOURCE_LOOKUP_TTL`) para
  repetir búsquedas Kad en reintentos; `run_sources` y
  `Connection::request_sources` prueban `GetSourcesObfu` y a los 500 ms caen
  a `GetSources` plano si el servidor ignora el obfuscado. `/api/status`
  expone `known_sources`, `retry_pending` y `error`, y Home muestra el último
  error bajo la barra de progreso (actualizado por polling). Ubuntu 26.04 se
  volvió a añadir desde búsqueda con tamaño 64-bit correcto
  (`6,518,974,464` bytes) y descarga con peers/sources reales (38 MB+
  descargados, ~1.3 MB/s observado) usando el servidor `ed2k-rust`.
- Investigación de las 5 descargas sin fuentes (2026-12-22): `download <index>`
  ahora reutiliza una entrada existente de la cola por hash y lanza el worker
  con la fuente directa del resultado de búsqueda (sin duplicar); los resultados
  de búsqueda directos como Ubuntu traen IP/puerto del peer. Si el peer falla
  se registra error y se programa reintento. Además `Command::Download` filtra
  fuentes iniciales inválidas antes de decidir si consulta `GetSources`.
  Resultados reales: 1984 devuelve 1 resultado pero su peer
  `82.65.188.208:81` da connect timeout; SAP devuelve 1 resultado pero no
  produce fuentes válidas (`no sources yet`); Lords of Dogtown, lphant v1.11 y
  lphant v2.00 no devuelven resultados por nombre exacto. Quedan en cola con
  reintento periódico (Kad TTL 60 s).
- eMule SourceExchange (2026-12-22): añadidos `SourcesRequest` (0x81) y
  `SourcesResult` (0x82) en protocolo eMule (v1 12 bytes/fuente, v2 28 bytes
  con `user_hash`, tope 200); el worker pide fuentes tras `HelloAnswer` si el
  peer anuncia SourceExchange en tag `0xFA`, procesa `SourcesResult`
  intercalado en handshake/bloques, encola peers nuevos y los guarda en la
  caché del servicio; `handle_upload_peer` responde a `SourcesRequest` con las
  fuentes conocidas excluyendo al solicitante. Tests de wire, handshake,
  respuesta de subida y descarga completa usando una fuente descubierta vía
  SourceExchange.
- Robustez de timeouts (2026-12-22): Ubuntu se paró a ~66% con
  `Resource temporarily unavailable (os error 11)` al superar el timeout de
  lectura de 10 s; `peer_read_timeout` y `DIRECT_PEER_READ_TIMEOUT` pasan a
  30 s. En errores transitorios a mitad de chunk (`TimedOut`/`WouldBlock`,
  reset/abort/EOF/broken-pipe/not-connected) se conservan los bloques ya
  recibidos en el progreso compartido; los errores de hash/protocolo siguen
  haciendo rollback del chunk completo. Test nuevo de peer que envía un bloque
  y se cuelga. Desplegado y Ubuntu retomó desde 4,295,761,920 bytes (65.9%).
- Fix 502 búsqueda/descarga (2026-12-22): `retry_pending_transfers` lanza como
  máximo un `start_transfer_with_sources` por tick (el resto queda en
  `pending_transfers`), y `CONTROL_SOCKET_TIMEOUT` sube de 12 s a 30 s con
  helper testeable. Validado en `opi5`: búsqueda SAP + `POST /search-download`
  devuelve `302 /search` en ~4.3 s (antes 502); Ubuntu conserva 6 descargas en
  cola (65.9%, 4.29 GB, 4 known sources).
- Diagnóstico/cooldown de peers mudos (2026-12-22): `Ed2kService` mantiene
  `source_health` por `ip:puerto` con fallos y cooldown exponencial
  (15/30/60/120/240 s); al iniciar transferencias se filtran fuentes en
  cooldown si hay alguna sana (si todas están en cooldown se conservan
  ordenadas por reintento más próximo); un chunk completado limpia la salud y
  los fallos se registran en journal (`ed2k: peer ... failed ...; cooldown`).
  Test de cooldown y ampliación del test de timeout parcial. Desplegado en
  `opi5`; Ubuntu sigue en ~65.9% con fuentes lentas/intermitentes y se
  observan cooldowns en journal.
- Comparativa de servidores (2026-12-22): probados en caliente
  `ed2k-rust` (85.17.116.222:6082), `eMule Sunrise`
  (176.123.5.89:4725), `Sharing-Devils No.4/No.2/No.3` y `MO-Server` con
  `sources` para los 6 ficheros. Solo `ed2k-rust` devuelve fuentes
  (Ubuntu 4 fuentes, las 5 antiguas 0); eMule Sunrise entra en LowID/retry y
  el resto devuelve 0/No sources. Se restauró `ed2k-rust` (`connect 0`);
  Ubuntu avanzó a 4,301,291,520 bytes (~66%) con 4 known sources. No procede
  cambiar `systemd` ni añadir fallback todavía; el límite son las fuentes
  remotas.
- Causa real del atasco al 66% de Ubuntu (2026-12-22): no eran (solo) peers
  mudos; al cruzar 4 GiB (`4,294,967,296`) las peticiones `RequestParts`
  truncaban `offset/end` a `u32`, eMule las descartaba y los workers esperaban
  hasta timeout. Implementado `BlockRequestI64`/`OP_REQUESTPARTS_I64` (0xA3,
  protocolo eMule 0xC5), recepción de `SendingPartI64` (0xA2) y
  `CompressedPartI64` (0xA1), subida con `RequestPartsI64`/`SendingPartI64` y
  fallo rápido ante `OutOfPartRequest`. Tests de selección 32/64-bit y wire.
  Desplegado en `opi5`: Ubuntu superó el límite y avanzó de 4.29 GB a 4.345 GB
  (~66.65%) con 4 known sources.
- Persistencia `part.met` >4 GiB (2026-12-22): tras el fix I64 se detectó que
  los gaps guardados en `.part.met` se truncaban a `u32::MAX` y al reiniciar
  Ubuntu volvía a `4,294,967,295` bytes. Implementado formato eMule LFS
  (`0xE2`, magic `PARTFILE_VERSION_LARGEFILE`) con tags `TAGTYPE_UINT64` para
  Size/Transfered/GapStart/GapEnd (reader acepta 0xE2 y 0xE0/32-bit). Test de
  round-trip con huecos >4 GiB; verificado en `opi5`: tras reiniciar se
  conservaron `4,341,637,120` bytes (`001.part.met` magic `e2`).
- Menú responsive (2026-12-22): en `<=720px` toolbar en una fila con botón
  hamburguesa (`nav-toggle`, `aria-controls="primary-nav"`,
  `aria-expanded`), panel vertical full-width debajo del toolbar, cierre por
  click/Escape/resize; escritorio sigue horizontal. Tests en `server.rs`;
  desplegado en `opi5`.
- T41f live review (2026-12-22, pendiente solo de firma visual del usuario):
  Chromium/Playwright contra `http://192.168.2.25:4711` en `1366×768` y
  `390×844`; hamburguesa verificada (toolbar 61px en una fila, panel vertical
  full-width debajo, Escape/aria-expanded), sin overflow horizontal, sin
  errores de consola/red; Home con Peers `2/2` y errores `no sources yet`,
  Servers export azul dentro de eDonkey servers, Config agrupada. Capturas en
  `/tmp/opencode/t41f-live`; informe en `analysis/t41-release-validation.md`.
- T41g seeding BitTorrent entrante público (2026-12-22): `check-host.net`
  confirmó `91.116.161.248:51413` conectado desde Canadá/Suiza; peer Python
  desde `vf2` por IP pública (NAT loopback) descargó 15/15 piezas (231169 B,
  SHA-256 `b193e504...`) e infohash `b04250a3...`; `uploaded_bytes` subió a
  462338. Detectado que `librqbit` falla con límites <16 KiB (`MaxUploadRate`
  por defecto 10 KB/s): límites BT ahora con mínimo `16384 B/s`; test y
  evidencia en `analysis/t41-release-validation.md`. Temporales limpiados.
- Commits post-`v0.5.9` en `main` (último `c398fdc`): `4c4e225` dedupe
  `.part.met`, `b3fbb6d` retry Kad/fallback `GetSources`, `b597924` reutilizar
  cola desde búsqueda/filtrar fuentes inválidas, `4cc3433`+`8130a4d`
  SourceExchange, `746ea0a` timeouts/parcial, `42631cf` fix 502/retry seriado,
  `a252c02` cooldown de fuentes, `fae4787` clippy, `53822c3` `RequestPartsI64`,
  `428d92e` `.part.met` LFS `0xE2`, `843e565` hamburguesa, `103db0c` T41f live,
  `e95d8c8` clamp límites BT + T41g, `c398fdc` Ubuntu verificado.
- UBUNTU COMPLETADO (2026-12-22): `ubuntu-26.04-desktop-amd64.iso`
  finalizado al 100% en `/home/pi/lphant/downloads`, tamaño exacto
  `6,518,974,464` bytes y SHA-256
  `487f87faaf547ea30e0aba4d5b53346292571256b25333a978db1692bcee9dd2`,
  coincidente con `releases.ubuntu.com/26.04/SHA256SUMS`. `shared` incluye el
  ISO junto a GTA y Ultimate Impact; eliminados `001.part`/`001.part.met` de
  Ubuntu (quedan solo los 5 pares antiguos). Servicio activo.
- Web: `http://opi5:4711` / `http://192.168.2.25:4711`, sin password.
  Las 5 descargas antiguas quedan a 0% con `no sources yet` o timeout del único
  peer (SourceExchange necesita al menos un peer conectado para un fichero);
  `kad` con ~80 nodos y eDonkey conectado (HighID) a `85.17.116.222:6082`.
- Roadmap: no hay cola automática; T42 y T41g completadas; pendiente gated
  solo T41f (firma visual del usuario en navegador real).

## Contexto de continuación (sesión 2026-12-23)

- `git pull --ff-only` incorporó `bb9cca5..788bb92` (18 commits: fixes
  post-`v0.5.9` de eDonkey/Kad/BitTorrent, hamburguesa web, validación T41f
  live y T41g, Ubuntu verificado y handoff). `main` queda en `788bb92`, 376
  tests y `cargo fmt --all --check` / suite completa en verde.
- Estado del roadmap: `v0.5.9` publicada en GitHub; T42/T41g completadas; T41f
  pendiente solo de firma visual del usuario; sin cola automática.
- Siguiente trabajo solicitado: **refactor técnico** del código y de la web
  para reutilizar elementos comunes existentes sin crear componentes nuevos ni
  cambiar comportamiento/rutas/API/UI. Plan y hallazgos detallados en
  `REFACTOR.md`; sección N en `ROADMAP-REMAINING.md`.
- Refactor ejecutado el 2026-12-23: helpers comunes de
  documento/JS/tablas en `lphant-web`, Config usa `#app-toast` (sin
  `#config-toast`), tests de `server.rs`/`session.rs` movidos a
  `server/tests.rs`/`session/tests.rs`; 376 tests, fmt/clippy/`tests/all.sh` y
  regresión visual Playwright OK.
- Release `v0.5.10` publicada el 2026-12-23 con los fixes post-`v0.5.9`, el
  refactor web/tests, alineación del toolbar desktop, limpieza de `shared`
  fantasma al borrar torrents y Status desconectado sin tabla vacía; 378 tests,
  CI en verde. Sin cola automática; T41f sigue pendiente de firma visual.
- Post-`v0.5.10` (`Unreleased`, commits `75dce63`, `8821647`, `e746962`,
  `03fa8da`, `f2a8737`, `86240dd`; 386 tests):
  - descargas directas fallidas antes de la cola eliminan `.part`/sidecars
    recién creados y `cancel_download` reutiliza el helper; al cargar la cola
    se podan `.part` sin `.part.met`/`.part.met.backup` válido conservando
    pares/backups válidos (`direct_download_reports_queued_peer_without_alternatives`,
    `startup_prunes_orphan_and_corrupt_temp_parts`);
  - web: Logout oculto sin contraseña; `RemotePassword` fuera de filas de
    Config y `/api/status`; Config fusiona Advanced+Other en **Others** y
    muestra siempre **Set web password** o **Change web password**
    (`POST /config/password`, alias `/status/password`) con validación,
    guardado del hash, cierre de sesiones y redirección a `/login`; password,
    confirmación y Save en una sola fila en escritorio y móvil;
  - `SharedFolders`: cambio de config reconcilia `shared` al instante y un
    escaneo limitado cada 2 s sigue ficheros añadidos/movidos/renombrados/
    borrados/editados, conservando prioridades y descargas completadas fuera
    de las carpetas (`shared_folders_refresh_without_restart_on_config_change`,
    `shared_folders_refresh_automatically_when_entries_move`).

## Contexto de continuación (sesión 2026-12-23 — pull y documentación)

- `git pull --ff-only` incorporó `788bb92..3249680` (10 commits, incluido el
  tag `v0.5.10` y el commit de docs `3249680`). El remoto trajo el refactor
  web/tests separado en `server/tests.rs` y `session/tests.rs`, el documento
  nuevo **`REFACTOR.md`** (decisiones, implementación y validación del
  refactor), la release `v0.5.10`, los fixes post-`v0.5.10` (`75dce63`,
  `8821647`, `e746962`, `03fa8da`, `f2a8737`, `86240dd`) y la actualización
  de contexto/roadmap (`579f11d`, `3249680`).
- Documentación nueva/actualizada revisada y asumida en el contexto:
  `REFACTOR.md`, `ROADMAP.md`, `ROADMAP-REMAINING.md` (secciones N/O),
  `CHANGELOG.md` (`Unreleased` + `0.5.10`), `README.md`, `engine/README.md`,
  `analysis/web-interface.md` y `NEXT.md`.
- Verificación local tras el pull: `./tests/all.sh` verde (fmt, **387 tests** y
  build release) y clippy limpio; `main` sincronizado con `origin/main` tras
  el commit de contexto posterior a `3249680`, árbol limpio salvo `rust/` sin
  trackear (no versionar).
- Verificación `opi5` (2026-12-23): `lphant.service` activo; binario ARM64
  `0.5.12` + fastresume desplegado a las 22:08 (SHA-256 `83abe411...`); el
  primer arranque migró `bittorrent.state`, creó
  `/home/pi/.config/lphant/bittorrent/` (`session.json`, `.torrent`, `.bitv`
  de 6150 B) y verificó una vez; un segundo reinicio entró directamente en
  `live` con ~5.14 GB de progreso conservado y velocidad real, sin rehashear
  los 206 GB. 0 descargas eDonkey en cola y 3 ficheros `shared` tras el
  escaneo de fondo. `/home/pi/lphant/src` sincronizado con `engine/` y
  recompilado en ARM64; backup `/home/pi/lphant-engine.bak-0.5.16-prev26`.
  Verificado además que `shared_hashes.state` (349 B) persiste entre reinicios
  y `shared` vuelve con los 3 ficheros en ~21 s sin rehashear el ISO.
- Estado para el siguiente agente: **T41f cerrada con firma visual del
  usuario (2026-12-23)**; no quedan tareas gated. **`v0.5.17` es la última
  release publicada** (2026-12-23) e incluye `SharedFolders` en segundo
  plano/sparse, persistencia de torrents, iconos y Speed/progreso `Checking`,
  y Uploads normalizado (391 tests). Límites BT (`BTMaxConnectionsPerFile` min
  `BTMaxConnectionsTotal`) y `max_request_window=500` activos; `/api/status`
  expone `live_peers`/`seeders`/`connecting_peers`/`queued_peers` y `peers`
  (address/state/client/uploaded_bytes/fetched_bytes); Home muestra la tabla
  **Torrent peers** cuando hay peers vivos; `MaxSourcesPerFile` se aplica en
  eDonkey con pipeline de 4 bloques/3 rangos por `RequestParts`. Prueba
  controlada de `BTMaxConnectionsPerFile` en `opi5` (config restaurada a 20):
  con 20 → 2 peers vivos/18 conectando/0 B/s; con 50 → 5 vivos/45 conectando/
  progreso 0 en 60 s; con 100 → 6–9 vivos/91–94 conectando/~190 KB/s pero sin
  avanzar piezas en 40 s; el cuello observado parece disponibilidad de
  seeders/piezas más que solo el límite de conexiones. No quedan descargas eDonkey en cola;
  el torrent de GTA permanece persistido con fastresume en
  `/home/pi/.config/lphant/bittorrent/` en `opi5`.
