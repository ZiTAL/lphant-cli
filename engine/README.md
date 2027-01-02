# engine/ — motor Lphant en Rust (R3)

Reescritura del motor en Rust para eliminar Mono. `lphant-engine` es un
binario Rust que habla eDonkey/Kad/BitTorrent y sirve el front-end web sin
reescribir nada en C#; el host Mono/C# fue retirado en `0.5.0`. Estado actual
(2027-01-02): port completado en la versión `0.5.96` (release publicada en
GitHub), con validación real G4/G5, suite completa en verde y auditoría final
del roadmap cerrada (625 tests, `/metrics` y API
`/api/v1` verificados, `rust/` no trackeado). `0.5.96` congela `Startup diag`
de `SharedFolders` tras la primera pasada y limita el log `shared cache:` a
la primera pasada o cambios reales de decisiones (sin spam cada 2 s),
manteniendo los contadores en `status`/`/metrics`/`/api/status`; la cola
activa queda vacía. `0.5.95` cerró la cola
`OPT-*` con la verificación final en `opi5` (CPU 1,12 s/5 s con seeding
activo, VmRSS ~23,6 MB, 17 hilos/8 `lphant-bt`, `MemoryCurrent` 239 MB con
anon ~15 MB, `status`/`/metrics`/API v1/SSE/MCP, hashset eDonkey de 15 partes
con MD4 raíz verificado, subida eDonkey de 184.320 B con `uploaded.stats`
debounced, web IPv4/IPv6 y `config.xml` intacto).
`0.5.94` añade backoff
adaptativo de sondeo para `SharedFolders` y `BTWatchDir` (2 s → 30 s sin
cambios, vuelta a 2 s al detectar altas/borrados/renombrados/cambios), sin
inotify ni dependencias nuevas. `0.5.93` cambia el polling web
de Home y Files por SSE `/api/v1/events` con `EventSource` y actualización
incremental del DOM (sin `setInterval` + `/api/status` completo ni recarga
automática de Files cada 5 s), con desglose `edk_uploaded`/`bt_uploaded` en
`shared`. `0.5.92` optimiza
`lphant-core::md4` (compresión directa del bloque de 64 bytes sin copia,
palabras little-endian cargadas del bloque, tres rondas desenrolladas con
funciones booleanas simplificadas y tests de equivalencia/rendimiento); la
cola activa conserva 3 tareas `OPT-*` pendientes. `0.5.91` difiere en memoria los
contadores `uploaded.stats` de subida eDonkey (`UploadStats`) y los vuelca con
debounce (1 s por defecto) y al parar el servicio, sin escribir por bloque.
`0.5.90` añade una caché LRU de
ficheros compartidos abiertos en `Ed2kService` (`open_files.rs`) con lectura
`pread`/`read_at` concurrente, buffer de lectura reutilizado por conexión,
sin `File::open` ni clonar `SharedFile` por bloque e invalidación al
descompartir/cambiar path/tamaño/mtime. `0.5.89` cachea los MD4 de
partes eDonkey por fichero compartido (`hash_file_parts`, sidecar
`LPHFSH2`/legacy `LPHFSH1` y caché por path/tamaño/mtime) para responder
`OP_HASHSETREQUEST` sin releer el fichero ni asignar `PART_SIZE` por parte. `0.5.88` cerró la ronda
anterior de optimización con la verificación final en `opi5` (12 hilos/4
`lphant-bt`, VmRSS ~20 MB, `MemoryCurrent` ~38,9 MB, `read_bytes` ~26,3 MB
plano, CPU 0.50 s/5 s, seeding activo, métricas/API v1/MCP/backups
verificados); `0.5.87` acota el runtime
Tokio/librqbit a `2..=4` workers mediante `BTWorkerThreads` (default `4`,
esquema de 54 claves), `max_blocking_threads(n)` y
`SessionOptions::runtime_worker_threads`, con hilos nombrados `lphant-bt`;
`0.5.86` hace resiliente el
socket de control/MCP cuando el proceso está ocupado: `lphant_core::control`
reintenta I/O en slices breves hasta el deadline (error `TimedOut` limpio en
vez de `os error 11`), el daemon usa un hilo aceptador dedicado y un hilo
lector/escritor por conexión que encola órdenes al bucle principal, y un
cliente lento o inactivo no bloquea `tick` ni a otros clientes. `0.5.85` captura una única
instantánea de `BtSession::list()` por `tick` y la reutiliza en ratio/seed
idle, copy incoming, scripts, totales, límites y snapshot web; `0.5.84` añade
`lphant_core::page_cache` (`posix_fadvise(POSIX_FADV_SEQUENTIAL)` antes y
`POSIX_FADV_DONTNEED` después de hashear ficheros grandes de 16 MiB o más en
`hash_file`) para liberar page cache limpia sin afectar seeding ni
descriptores abiertos, con no-op seguro fuera de Unix. `0.5.83` evita rehashes
completos del ISO GTA de 193 GiB al reiniciar: la gracia de `mtime` de
`SharedFolders` cubre restauraciones lentas de BitTorrent (activas y 120 s
tras asentarse) y el arranque valida los `.bitv` de librqbit frente a su
`.torrent` (`inspect_fastresume_bitv`/`fastresume_report`, log `bt restore:
... fastresume bitv valid=... invalid=...`), reutilizando el fastresume sin
relecturas completas. `0.5.82` añade
instrumentación de arranque para diagnosticar rehashes de `SharedFolders` y la
restauración de BitTorrent (`Startup diag` en `status`, contadores en
`/metrics` y `startup_diag` en `/api/status`: decisiones de caché exacta/
gracia/miss/defer, bytes y tiempo hasheados y tiempo/estado de restauración
BT). `0.5.80` añade
A4AF mínimo en eDonkey (`crates/ed2k/src/a4af.rs`): un peer encolado para un
fichero sin bloque/parte útil o cuando el fichero queda sin fuentes activas
reutiliza su conexión TCP para otro fichero pendiente con fuente común,
limitado a 2 swaps por peer y sin tocar la `UploadFairQueue` de subida; alcance
secuencial sin descarga simultánea ni transferencia de cola en servidor.
`0.5.79` añade
listener TCP de subida eDonkey dual-stack IPv6/IPv4 (`[::]:puerto` con
fallback IPv4) y normalización de peers IPv4-mapped para `IpFilter` y
reputación, manteniendo `Hello`/subidas IPv4 y documentando que eDonkey no
transporta direcciones IPv6 nativas (solo conexión TCP directa sujeta al IP
filter IPv6). `0.5.78` expone
el callback LowID existente en CLI (`callback <client-id-u32|hex>`) y API
REST (`POST /api/v1/callback/{client-id}`), con
`Connection::request_callback_response`/`Session::request_callback`,
validación del `CallBackRequested` (6 bytes, IP/puerto no nulos), dirección `<ip>:<puerto>` y
registro de error sin servidor; el NAT-T completo (agujeros UDP/buddy) queda
fuera y no se valida contra red real. `0.5.77` añade
`PreallocateFiles` (booleano, default `False`, grupo **Files**) para
preasignar el tamaño completo de `.part` y ficheros híbridos nuevos con
`posix_fallocate` y fallback sparse seguro, sin reasignar ficheros reanudados
ni romper fastresume/cancelación/límites de disco (54 claves en configs
nuevas); `0.5.76` añade
el límite compartido de escritura `MaxWriteRate` (KB/s, `0` = ilimitado) para
descargas eDonkey e híbridas eDonkey/BitTorrent, con `Write limit` en `status`
y métricas `lphant_write_limit_bytes_per_second`/`lphant_write_bytes_total`
(los torrents nativos de librqbit mantienen sus escrituras internas); `0.5.75`
añade listener UDP dual-stack IPv6/IPv4 en Kad con fallback a IPv4 y normalización de direcciones IPv4-mapped para fuentes y contactos; `0.5.74` añade listener web dual-stack IPv6/IPv4 con `SO_REUSEADDR`, fallback a IPv4 y dirección real expuesta (corrige el reinicio con sockets en `TIME_WAIT` de `0.5.73`); `0.5.72` amplía la API REST `/api/v1` autenticada con prioridad de compartidos, recarga/carga de servidores y configuración limitada; `0.5.71` añade la API REST `/api/v1` de control autenticada (descargas, torrents, conexión de servidor) reutilizando `/control`; `0.5.70` añade listener BitTorrent dual-stack IPv6/IPv4; `0.5.69` añade `BTCompletedScript` y `BTAutostartTorrents` en `bt add`; `0.5.68` añade `BTSeedIdleTimeout`; `0.5.67` implementa `BTCopyToIncoming`; `0.5.66` añade PCP RFC 6887 al port forwarding; `0.5.65` persiste notas en `file_notes.state`; `0.5.64` añade notas Kad (búsqueda/publicación de comentarios y ratings) y `kad notes`; `0.5.63` añade comentarios/ratings eDonkey y nombres alternativos; `0.5.62` añade descarga `Range` de compartidos por `/api/v1/shared/{hash}/content`; `0.5.61` añade `/api/v1/status` y SSE `/api/v1/events`; `0.5.60` añade límites alternativos con horario semanal; `0.5.59` añade `BTWatchDir` para autoimportar `.torrent`; `0.5.58` aplica el ratio de siembra `BTSeedRatio`; `0.5.57` añade `/metrics` Prometheus, disco/reputación en API+UI y snapshot web completo; `0.5.56` añade comprobación de espacio libre con reserva de 16 MiB antes de descargas; `0.5.55` añade la reputación de peers por corrupción (umbral 32% y ban temporal) y filtra fuentes/uploads baneados; `0.5.54` añade
el `GlobalSourceScheduler` (presupuestos/gaps por servidor para UDP global de
fuentes y TTL 30 min Kad / 15 min UDP); `0.5.53` añade
la publicación de compartidos en eDonkey (`OP_OFFERFILES`) y Kad (fuentes y
keywords), el **IP filter/blocklist** (`crates/ipfilter`, DAT IPv4/IPv6,
P2P/CIDR/gzip, recarga en caliente y comando `ipfilter`) y usa `UserName`
como nick eDonkey; `0.5.52` activa el **port forwarding NAT-PMP/UPnP IGD**
(`crates/portmap`) según `UPNPEnabled`, con renovación/borrado de mapeos y
estado en `status`/web; `0.5.47` añade
**Download all** en **Search**; `0.5.46` pule
**Status** (sin kicker redundante, refresco cada 5 s); `0.5.45` simplifica
la tabla de **Servers** quitando Ping/Description; `0.5.44` espera
en la cola de peers eDonkey (`QueueRanking`) hasta 300 s; `0.5.43` sube el
default de `MaxUploadRate` a 1024 KB/s (1 MB/s); `0.5.42` amplía
el MCP a 16 herramientas; `0.5.41` añade
`GlobalGetSources` UDP a todos los servidores como respaldo cuando el servidor
conectado devuelve 0 fuentes; `0.5.40` añade el
servidor MCP stdio (`--mcp`); `0.5.39` sincroniza
la velocidad **Uploading** de **Detalles** con la fila de **Home → Uploads**;
`0.5.38` mueve el
error de descarga de la fila principal de **Home** solo a **Detalles**;
`0.5.37` consulta
`GetSources` inmediatamente al descargar desde **Search** y conserva los errores
de peers en cuarentena con reintentos ajustados; `0.5.36` refresca
**Home** cada 1 s y actualiza en vivo la velocidad **Uploading**; `0.5.35` muestra
la velocidad de subida en **Home → Uploads** (columna **Uploading**) en lugar
de los bytes acumulados; `0.5.34` evita
rehashear ficheros grandes de `SharedFolders` cuando un torrent toca su
`mtime` al reiniciar; `0.5.33` simplifica **Config** quitando códigos crudos, badges de tipo y títulos duplicados; `0.5.32` comparte
en el primer escaneo los ficheros grandes ya cacheados de `SharedFolders` y
hashea los nuevos en segundo plano sin bloquear al resto; `0.5.31` hace que
**Files** refresque cada 5 s sin caché y documenta que los ficheros propios en
`SharedFolders` se comparten automáticamente; `0.5.30` cambia
el texto `ascending`/`descending` de los controles de orden de **Search** por
iconos de flecha; `0.5.29` limpia
**Search** (sin texto de ayuda, sin placeholder `ubuntu`, sin botón **Apply** y
con **Results per page** aplicado automáticamente al cambiar el valor);
`0.5.28` simplifica la Home quitando los desplegables de **Add** y dejando los
controles de enlace y subida `.torrent` siempre visibles; `0.5.27` suma
en Files las subidas eDonkey + BitTorrent por fichero con acumulado BitTorrent
persistente; `0.5.26` añade
i18n completa de la web (inglés por defecto, `es-ES`, `eu-ES`, `fr-FR` desde
`Language`); `0.5.25` unifica
el alta por enlace (eDonkey/magnet/URL `.torrent`) y añade subida de `.torrent`
en Home; `0.5.24` hace la Home responsive sin scroll horizontal (tablas
apiladas en móvil y detalles en listas/cards) y `0.5.23` mueve
el botón de detalles a un icono de información al inicio de cada fila con
scroll suave al panel; `0.5.22` añade
el listener de seeding híbrido configurable con `HybridListenPort` /
`--hybrid-port`, Home con solo **Downloads** y **Uploads** y botón **Detalles**
por elemento, y la **cross-network** automática para torrents de un fichero;
`0.5.21` pule el
resto de páginas web (estados vacíos accionables, badges neutros, tablas y
acciones adaptables y error de login asociado al campo); `0.5.20` pule la
UI web de Home/BitTorrent y Search (badges semánticos, ayuda contextual,
tablas adaptables y controles sin recortes); `0.5.19` añade
el híbrido real eDonkey + BitTorrent (`crates/hybrid`) con `attach` funcional,
`.part` compartido, verificación cruzada MD4/SHA-1, persistencia, UDP
trackers/DHT/seeding, matcher cruzado manual (`match-torrent`/`match-attach`,
también en la web) y diagnóstico de trackers/DHT BitTorrent; `0.5.18` añade
la cuarentena de fuentes muertas eDonkey/Kad por fichero (TTL y reintentos
diferidos) y la cola justa de subida eDonkey por peer (`UploadFairQueue`,
tope 256 bloques y round-robin); `0.5.17` libera
los locks globales de subida eDonkey (`UploadQueue`/`CreditLedger`) durante
lecturas y envíos; `0.5.16` añadió la caché persistente de hashes de
`SharedFolders` (`shared_hashes.state`);
`0.5.15` corrigió `0.5.14` para incluir en el tag el pipeline eDonkey
adaptativo RTT/BDP ya presente en el binario; `0.5.14` añade diagnóstico por
peer de BitTorrent y pipeline eDonkey adaptativo RTT/BDP;
`0.5.13` incluyó fastresume de librqbit, límites de conexiones/fuentes,
diagnóstico de peers y pipeline eDonkey; `0.5.12` incluye
`SharedFolders` en segundo plano/sparse, persistencia de torrents, iconos y
Uploads normalizados; `0.5.11` incluyó la limpieza de `.part`,
Logout/Config web, **eDonkey Username** editable en Config y solo lectura en
Status, y refresco en caliente de `SharedFolders`; `0.5.10` consolidó
SourceExchange, >4 GiB, fixes
eDonkey/BitTorrent, refactor web, hamburguesa responsive y alineación del menú
desktop; `0.5.9` incluyó las
pestañas Servers/Files, Config agrupada con controles tipados y auto-save,
búsqueda unificada eDonkey+Kad, temporales `.part`/`.part.met` en
`TempFolders[0]` con finalización al nombre real y migración legacy,
logo/favicon, pulido Cimientos UI/UX y comandos `connect`, `disconnect`,
`servers refresh` y `sharedpriority`.

## Estado

| Área | Estado |
|---|---|
| eDonkey (login, búsqueda, descargas/subidas, fuentes, LowID/callback) | ✅ con tests y validación real |
| Kad (routing, bootstrap, búsqueda de fuentes/keyword, firewall, refresh) | ✅ con tests y validación real |
| BitTorrent (`.torrent`, magnet, tracker/peer, fachada `librqbit`, seeding) | ✅ con tests y validación real |
| Web (shell Home/Search/Files/Servers/Config/Status, alias amuleweb, login por sesión, Config tipada/auto-save, búsqueda unificada, `/control`, `/api/v1` control, `/api/status`, logo) | ✅ con tests |
| CLI (comandos de sesión, daemon, tablas ASCII, señales, prioridades, `connect`/`disconnect`/`servers refresh`/`sharedpriority`/`callback`) | ✅ con tests |
| Velocidades y métricas reales en `status`, `files`, web y `/api/status` | ✅ con tests |
| Empaquetado, CI (fmt/clippy/tests/release) y documentación | ✅ |

| Crate | Contenido | Estado |
|---|---|---|
| `crates/core` | MD4 (RFC 1320), hashing ed2k (partes y crumbs) | ✅ con tests |
| `crates/core` | `config.xml` (lectura/escritura, tipos 1.01/3.51) | ✅ con tests |
| `crates/core` | `RateLimiter` compartido (token bucket + reparto justo eDonkey/BitTorrent) | ✅ con tests |
| `crates/core` | `GapList` y `.part` store posicional (preasignación opcional con fallback sparse) | ✅ con tests |
| `crates/ipfilter` | IP filter/blocklist DAT IPv4/IPv6, P2P, CIDR, gzip y handle en caliente | ✅ con tests |
| `crates/portmap` | NAT-PMP y UPnP IGD (SSDP, SOAP, leases, renovación y borrado) | ✅ con tests |
| `crates/ed2k` | Constantes del protocolo eDonkey/eMule | ✅ con tests |
| `crates/ed2k` | `DonkeyHeader` + codec de tags (`Tag`/`TagValue`) | ✅ con tests |
| `crates/ed2k` | `.part.met` eMule + eDonkeyOld (`0xE0 0x02`) / eDonkeyNew (`0xE1`) | ✅ con tests |
| `crates/ed2k` | `Packet`, login/ident/IDChange, búsqueda y `server.met` | ✅ con tests |
| `crates/ed2k` | `ServerConnection` TCP + mock server | ✅ con tests |
| `crates/ed2k` | Hello cliente/cliente y modelo de descarga/progreso | ✅ con tests |
| `crates/ed2k` | Transferencia de bloques (mock peer end-to-end) | ✅ con tests |
| `crates/ed2k` | `.met` con gaps, verificación MD4 y cola de descargas | ✅ con tests |
| `crates/ed2k` | Descargador de bloques desde peer (end-to-end) | ✅ con tests |
| `crates/ed2k` | Cola de subidas y créditos (modelo) | ✅ con tests |
| `crates/ed2k` | Servicio persistente (login/search/fuentes/descargas/subidas) | ✅ con tests |
| `crates/ed2k` | Lista de servidores (`GetServerList`) y merge persistente | ✅ con tests |
| `crates/hybrid` | Híbrido real eDonkey + BitTorrent (`.part` compartido, MD4/SHA-1, BT worker HTTP/UDP/DHT y seeding) y matcher cruzado (normalización, tamaño exacto, `High`/`Medium`; búsqueda automática por torrent en web) | ✅ con tests |
| `crates/web` | HTTP + login/cookie por sesión, `addlink`, Config agrupada/tipada con auto-save, `/files`, `/servers`, búsqueda unificada, logo/favicon | ✅ con tests |
| `crates/kad` | `NodeId` 128-bit, routing, mensajes Kad2 y nodo UDP | ✅ con tests |
| `crates/kad` | `KadService` (hilo receptor, bootstrap/get_peers/publish) | ✅ con tests |
| `crates/bittorrent` | bencode, `.torrent`, tracker, peer wire y SHA-1 | ✅ con tests |
| `crates/bittorrent` | fachada bloqueante sobre `librqbit` (torrents, peers, DHT stats y sonda manual de trackers HTTP/UDP) | ✅ con tests |
| `crates/web` | HTTP, login, páginas Kad/BitTorrent y JSON | ✅ con tests |
| `crates/web` | Controles de daemon (`POST /control` y API REST `/api/v1`) | ✅ con tests |
| `crates/cli` | CLI + daemon + servicios Kad/BT/web | ✅ con tests |

```bash
cargo test
cargo run -p lphant-cli-engine --bin lphant-engine
```

`lphant-engine` carga `config.xml`/`server.met`, arranca los servicios de red
que se le pidan y responde a `help`, `status`, `config`, `servers` (y
`servers refresh`), `connect`, `disconnect`, `search`, `download`, `files`,
`uploads`, `status` real, `setconfig`, `setpass`, `priority`,
`sharedpriority`, `callback`, `stop`/`resume`/`cancel`, `sources`, `fileinfo`, `shared`,
`threads`, `memory`, `addlink`, `kad` y `bt`:

```bash
# Kad + BitTorrent + web, en primer plano
cargo run -p lphant-cli-engine --bin lphant-engine -- \
  --config /path/config.xml --server-met /path/server.met \
  --kad-port 4672 --bt-port 6881 --hybrid-port 51414 --bt-dir /path/downloads \
  --ed2k-server 1.2.3.4:4661 \
  --web-port 8080 --web-password secret

# Comandos nuevos
kad status
kad bootstrap 1.2.3.4:4672
kad getpeers <32-hex>
kad search <32-hex>
kad searchkey <32-hex>
kad refresh
bt add /path/file.torrent
bt add "magnet:?xt=urn:btih:..."
bt
bt pause 0
bt dht                             # stats DHT de librqbit (o disabled)
bt trackers 0                      # trackers configurados + última sonda
bt probe 0                         # announce manual de diagnóstico por tracker

# Matcher cruzado (confirmación manual; nunca adjunta solo)
match-torrent 0                    # candidatos eDonkey/Kad para el torrent 0
match-torrent 0 alternative query  # consulta alternativa con filtro nombre/tamaño
match-torrent ed2k 0 --torrent /path/file.torrent
match-torrent kad 1
match-attach 0                     # adjunta el candidato 0 vía híbrido
match-attach 0 0                   # forma explícita torrent_id + candidato
# attach/match-attach informan del listener BT híbrido:
#   hybrid bt listener: 0.0.0.0:51414
#   hybrid bt listener disabled: bind 0.0.0.0:51414: Address already in use (...)

# Servidores y ficheros compartidos
servers refresh
servers load /path/server.met
connect 1
disconnect
sharedpriority 4152056EB61A3333D54AEB51BC442B8D 2
callback 0x00abcdef                # pide CallBackRequested al servidor conectado
```

`kad search` busca fuentes por hash de fichero y `kad searchkey` busca
ficheros publicados bajo un hash de keyword (`KADEMLIA2_SEARCH_KEY_REQ`).
El servicio eDonkey distingue HighID/LowID (con reintentos tras un HighID) y
expone `request_callback`/`Connection::request_callback_response` como API
auxiliar del callback (`CallBackRequest` 0x1C / `CallBackRequested` 0x35); el
CLI lo usa con `callback <client-id-u32|hex>` (decimal, `0x...` o hex) y la
API v1 con `POST /api/v1/callback/{client-id}`. La respuesta debe medir 6
bytes y llevar IP/puerto no nulos, se muestra como `<ip>:<puerto>` y se
registra error si no hay servidor. NAT-T completo (agujeros UDP/buddy) queda
fuera de este alcance sin red real.
Con `--ed2k-server`, `addlink` arranca la descarga en segundo plano: el CLI
sigue respondiendo y `files`/`status` reflejan el progreso. `stop` cancela el
worker, `resume` lo relanza y `cancel` lo elimina y limpia su par temporal. Los
`.part`/`.part.met` incompletos se guardan en `TempFolders[0]` (o
`<download-dir>/.tmp` si no está configurada); al completar se renombran al
nombre real saneado (con sufijo ` (n)` ante colisión) en `--download-dir` o
`SharedFolders[0]` y se borran los `.part.met`, migrando al arrancar pares
legacy de `--download-dir` y compartiendo los ficheros de `SharedFolders`. El
servicio abre además `TCPPort` para subidas y comparte automáticamente las
descargas completadas (`shared`/`uploads` muestran su estado). En modo
`--daemon`, la web incluye botones de stop/resume/cancel y BitTorrent que
reenvían por `/control`. La API REST autenticada `/api/v1` expone las mismas
acciones (`POST /api/v1/downloads/{index}/{stop|resume|cancel}`,
`POST /api/v1/bittorrent/{id}/{pause|resume|remove}` con body opcional
`{"delete_files":bool}`, `POST /api/v1/connect/{index}` y
`POST /api/v1/disconnect`) reutilizando la allow-list y devolviendo
`{"ok","command","result"}` con códigos 200/202/400/404/405/409. El listener
web intenta primero un socket dual-stack `[::]:puerto` (IPv6 con IPv4-mapped)
y cae a `0.0.0.0:puerto` si IPv6 no está disponible, exponiendo la dirección
real en `Session::web_addr`. El listener UDP de Kad aplica el mismo esquema
dual-stack (`[::]:puerto` con fallback `0.0.0.0:puerto`) y normaliza
direcciones IPv4-mapped (`::ffff:a.b.c.d`) a `u32` para fuentes, contactos y
respuestas, manteniendo compatibilidad con nodos IPv4. La API se
amplía con `POST /api/v1/shared/{hash}/priority` (`{"priority":0|1|2|3|5}`),
`POST /api/v1/servers/refresh`, `POST /api/v1/servers/load` (JSON con `url` o
multipart/body `server.met`) y `POST /api/v1/config/{key}`
(`{"value":"..."}`), limitado a claves existentes no readonly y sin
`RemotePassword`. También expone `POST /api/v1/callback/{client-id}` para
solicitar el callback LowID al servidor conectado.

La web actual sirve una shell con navegación **Home**, **Search**, **Files**,
**Servers**, **Config**, **Status** y **Logout**, manteniendo los alias `.asp`
heredados (`/KadPage.asp`, `/BittorrentPage.asp`, etc.) y exponiendo estado en
`/api/status` (con `network`, `config`, búsqueda eDonkey/Kad, `shared`,
`bt_dht`/`bt_trackers_enabled`/`bt_trackers`, `hybrid_listeners` con
`name`/`address`/`error`, `auto_matches` por torrent con
`torrent_id`/`query`/`status`/`error`/`candidates` y
`write_limit_bytes_per_second`/`write_bytes`, además de los campos
previos):

- `/server` (alias `/servers`): estado de conexión eDonkey, ID/HighID/LowID,
  reconexiones y último error; tabla `server.met` con usuarios, ficheros, ping,
  prioridad auto-guardada y acciones `Connect`/`Refresh list`/`Disconnect`.
  Incluye carga de `server.met` mediante URL HTTP(S) (`ServerMetUri`, guardado
  al cargar) o selector de fichero; ambos validan el formato, reemplazan la
  lista y persisten si se configuró `--server-met PATH`.
- `/files`: ficheros eDonkey compartidos con tamaño, hash, prioridad de subida
  auto-guardada, ruta, peers y carpetas compartidas configuradas.
- `/config`: claves agrupadas en pestañas (`eDonkey / Kad`, `BitTorrent`,
  `Network`, `Files / Sharing`, `Others`) con
  claves ordenadas alfabéticamente por etiqueta dentro de cada pestaña y
  controles tipados (selectores, números
  acotados con unidad visible como `KB/s`, `%`, `ratio (0–1)` o
  `connections`, listas separadas por comas) y auto-save al cambiar. `Others`
  agrupa las claves avanzadas, las personalizadas y la contraseña web
  (`POST /config/password`: **Set web password** si está vacía o **Change web
  password** si ya hay una configurada).
  El CLI
  usa siempre un `config.xml`: `--config PATH` o por defecto
  `$XDG_CONFIG_HOME/lphant/config.xml` (`~/.config/lphant/config.xml`); si no
  existe se crea con las 54 claves por defecto (claves estándar vigentes +
  `BTListenPort`, puerto BitTorrent por defecto 51413, `HybridListenPort`,
  puerto del listener de seeding híbrido, 0 = efímero y configurable con
  `--hybrid-port` o `setconfig HybridListenPort <puerto>`; debe ser distinto
  de `BTListenPort`, `MaxWriteRate`, límite de escritura en KB/s, 0 =
  ilimitado, y `PreallocateFiles`, preasignación de `.part`/híbridos nuevos
  con `posix_fallocate` y fallback sparse, default `False`; las opciones obsoletas
  legadas se eliminan al migrar configs existentes, que reciben
  `HybridListenPort=0` si faltaba y mantienen intactas las que no incluyen
  `MaxWriteRate` (ilimitadas) ni `PreallocateFiles` (sparse)). Las
  **eDonkey Username** (`UserName`) se edita en **Config → eDonkey / Kad**
  (auto-save; `POST /status/username` queda como alias legacy). En la tarjeta
  **Runtime** de `/status` las claves `ID`, `UserName`, `KadID` y `KadIP` se
  muestran como `eDonkey ID`, `eDonkey Username` (solo lectura), `Kad ID` y
  `Kad IP`. `MaxDownloadRate`/`MaxUploadRate`/`MaxWriteRate` (KB/s, `0` =
  ilimitado) están en **Network**: los dos primeros limitan el total
  combinado eDonkey/Kad + BitTorrent con reparto justo automático y el tercero
  comparte el presupuesto de escritura entre descargas eDonkey e híbridas
  eDonkey/BitTorrent (las escrituras internas de torrents nativos de librqbit
  no se interceptan), todos con cambios en caliente.
- Home: vista simple con la barra **Add** siempre visible (enlace unificado
  eDonkey/magnet/URL `.torrent` y subida de `.torrent`, sin desplegables),
  **Downloads** y **Uploads**; cada fila tiene **Detalles**
  (`aria-expanded`/`aria-controls`, `Esc` cierra) que abre bajo la fila la
  información adicional: bytes exactos, error/fuentes/reintentos, peers de
  torrent, **BitTorrent diagnostics** (DHT, trackers configurados y última
  sonda), listener híbrido y **Cross-network matches** automáticos por torrent
  (candidatos `High`/`Medium` con **Attach** explícito y **Buscar
  coincidencias** manual). Los torrents de un fichero buscan automáticamente
  en eDonkey/Kad en segundo plano al resolver metadatos y al recibir
  resultados de búsqueda; nunca se adjunta nada sin pulsar **Attach**.
- `/search`: una consulta lanza búsqueda eDonkey y Kad a la vez y muestra una
  tabla combinada con badge de red, orden `size`/`availability` y errores
  independientes; conserva las acciones de descarga y añade **Find torrent**
  por resultado para cruzar un resultado con torrents gestionados o un
  `.torrent` local.
- `/assets/lphant-logo.svg`: logo/favicon servido sin login; el pulido
  Cimientos UI/UX añade jerarquía en Status, badges semánticos y feedback
  Working/Done/Error en formularios y acciones de servidor.

Con `--daemon`, los mismos flags se reenvían al proceso hijo.

`--mcp` arranca un servidor **Model Context Protocol** por stdio (JSON-RPC por
líneas) que se conecta al socket del daemon (`--daemon-dir`/`--socket`). Expone
`lphant_status`, `lphant_files`, `lphant_shared`, `lphant_search` (eDonkey +
Kad, con `download_all`), `lphant_download`, `lphant_add_link`,
`lphant_bittorrent_list`, `lphant_bittorrent_action`, `lphant_sources`,
`lphant_fileinfo`, `lphant_uploads`, `lphant_config`, `lphant_kad`,
`lphant_stop`, `lphant_resume` y `lphant_cancel` (16 herramientas). Ejemplo
para un cliente MCP local conectado por SSH:

```bash
ssh -T pi@opi5 /usr/local/bin/lphant-engine --mcp --daemon-dir /run/lphant
```

Licencia: **GPL-3.0-or-later** (ver `engine/LICENSE` y `engine/NOTICE`), con
atribución a Lphant, aMule (Kad) y librqbit (BitTorrent).

## Referencias

- `../reference/lphant-1.01/`: fuente C# **sin ofuscar** de Lphant 1.01
  (GPLv2). Spec nombrada del núcleo eDonkey: `Hash.cs`, `Protocol.cs`,
  `File.cs`, `Config.cs`, `Client.cs`, `Server.cs`…
- `../reference/lphant-1.09/`: decompilación ILSpy de la 1.09 (2005, sin
  ofuscar). Incluye `CTelnetSession`, `CWebServer`/`CWebServerSession` con
  plantillas, y el núcleo con nombres reales.
- `../vendor/lphant-3.51/app/eLePhant.dll`: kernel 3.51 verificado
  (SHA-256 `20fb2ff1…d10a8b`), usado como **oráculo**.
- `../analysis/hito0.md`: por qué no se recompiló la decompilación de 3.51.
- `../analysis/hito1.md`: estado y siguientes pasos del port.
- `../analysis/lphant-1.09-mapping.md`: mapeo 1.09 → 3.51 y superficie del
  CLI/web.

## Validación

Los vectores de hash se generaron de forma independiente con
`openssl dgst -md4 -provider legacy` y coinciden con la implementación C# de
`CHash` de Lphant 1.01:

| Entrada | ed2k |
|---|---|
| vacío | `31d6cfe0d16ae931b73c59d7e0c089c0` |
| `abc` | `a448017aaf21d8525fc10ae87aa6729d` |
| 1 parte (9.728.000 B) | `2249b8cab51dc43112d14248e623abc8` |
| 2 partes | `599cfb2bbc0a6d2e84a11b0498291823` |
| 3 partes | `f353970ac8013951efed6f0a029156e0` |

El lector y el escritor `.part.met` se validaron contra ficheros **reales**
generados por el kernel 3.51 (`001.part.met`, 123 bytes) tras añadir
`ed2k://|file|test.txt|100|0123456789ABCDEF0123456789ABCDEF|/`. Los tests
`parses_real_lphant_351_part_met` y
`download_writer_matches_real_lphant_351_bytes` fijan esos bytes y comprueban
nombre, tamaño, hash, tags y escritura byte a byte. Las comparaciones
diferenciales contra el oráculo 3.51 se hicieron durante el desarrollo antes de
la retirada de Mono; los fixtures congelados siguen en los tests del workspace.

El parser de `config.xml` se validó con el `config.xml` real generado por el
kernel 3.51 (`crates/core/tests/fixtures/lphant351-config.xml`): 55
propiedades con tipos `bool`, `int`, `uint`, `short`, `ushort`, `float`,
`string`, `enum` y `string[]`, incluidas entidades XML.

```bash
cargo run -p lphant-ed2k --example dump_met -- archivo.part.met
```

## Build y paquete

```bash
cargo build --release --workspace
./scripts/package.sh   # dist/lphant-engine-YYYYMMDD.tar.gz
```

El host Mono/C# fue retirado en `0.5.0`: `lphant-engine` es el único producto y
se construye, prueba y empaqueta sin Mono. La red pública real quedó validada
en `0.5.1`–`0.5.7` y regresada el 2026-12-18 (eDonkey con descarga pública
real y fallback de fuentes, Kad, BitTorrent/magnet, seeding local y seeding
entrante público con port-forward TCP `51500`); `0.5.8` cerró el pulido
web/CLI como release local, `0.5.9` publicó en GitHub los cambios acumulados
(validación T41a–T41e en `../analysis/t41-release-validation.md`), `0.5.10`
consolidó fixes de eDonkey/BitTorrent, refactor web y alineación del toolbar,
y `0.5.11` añadió los fixes web/Config/eDonkey acumulados; `0.5.12` añadió
`SharedFolders` no bloqueante, persistencia BT y normalización web; `0.5.13`
añadió fastresume, límites y pipeline eDonkey; `0.5.14` añade diagnóstico por
peer y ventana adaptativa RTT/BDP en eDonkey.
T41f (firma visual en navegador real) quedó completada el 2026-12-23 con el
visto bueno del usuario (botón Save de Change web password en azul primario);
T41g (seeding entrante público en `51413`) se completó el 2026-12-22. Ver
`../analysis/g4-network-validation.md`. La suite se ejecuta con
`../tests/all.sh` (fmt, tests y build de release) y el CI añade
`clippy --workspace --all-targets -- -D warnings`.
