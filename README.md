# lphant-cli

[![CI](https://github.com/ZiTAL/lphant-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/ZiTAL/lphant-cli/actions/workflows/ci.yml)

Motor **Lphant** en Rust: cliente de consola y front-end web para eDonkey2000,
Kad y BitTorrent, sin runtime Mono ni kernel .NET.

El workspace `engine/` contiene los crates `core`, `ed2k`, `kad`,
`bittorrent`, `hybrid`, `ipfilter`, `portmap`, `web` y `cli`, y el binario
`lphant-engine`. Incluye **625 tests** y es el único producto del repositorio; el antiguo host Mono/C# fue
retirado en la versión `0.5.0`; la red real se validó en `0.5.1`, se cerró
con descarga pública real de eDonkey en `0.5.2`, se endureció en `0.5.3` y
quedó completa con seeding BitTorrent entrante público en `0.5.4`, se pulió
en `0.5.5`, se auditó la robustez de red en `0.5.6`, se corrigió el fallback
de búsqueda Kad en `0.5.7`, se cerró el pulido web/CLI en `0.5.8`, se publicó
en `0.5.9` la release con la nueva web/Config, en `0.5.10` se consolidan los
fixes de eDonkey/BitTorrent, el refactor web y la alineación del menú, en
`0.5.11` llegan los fixes y mejoras web/Config/eDonkey acumulados, en
`0.5.12` los fixes de `SharedFolders`, la persistencia de torrents y la
normalización de la web, y en `0.5.13` el fastresume de BitTorrent, límites y
pipeline eDonkey, en `0.5.14` el diagnóstico por peer y en `0.5.15` la
corrección del release para incluir también el pipeline adaptativo RTT/BDP de
eDonkey en el tag, en `0.5.16` la caché persistente de hashes de
`SharedFolders`, en `0.5.17` la subida eDonkey sin bloquear los locks
globales durante E/S, en `0.5.18` la cuarentena de fuentes muertas
eDonkey/Kad por fichero y la cola justa de subida eDonkey por peer, y en
`0.5.19` el híbrido real eDonkey + BitTorrent, el matcher cruzado manual y el
diagnóstico de trackers/DHT BitTorrent, y `0.5.20` el pulido UI/UX de esas
pantallas web, `0.5.21` el pulido del resto de páginas web, `0.5.22` el
listener de seeding híbrido configurable, la Home simplificada con **Detalles**
por elemento y la cross-network automática, `0.5.23` el botón de información
al inicio de cada fila con scroll al detalle y `0.5.24` la Home responsive sin
scroll horizontal ni en detalles.

En `0.5.52` (release publicada en GitHub el 2026-12-30) se activa el **port
forwarding** NAT-PMP/UPnP IGD (`crates/portmap`) para los puertos de
eDonkey/Kad, BitTorrent e híbrido cuando `UPNPEnabled` está activo, con
descubrimiento del gateway, renovación de leases, reintentos y estado visible
en `status` y en **Status** web.

En `0.5.88` (release publicada en GitHub el 2027-01-01) se cierra la cola de
optimización `OPT-*` con la verificación final en `opi5` (12 hilos tras
asentarse, 4 `lphant-bt`, VmRSS ~20 MB, `MemoryCurrent` ~38,9 MB,
`read_bytes` ~26,3 MB plano tras reiniciar, CPU 0.50 s/5 s, seeding activo,
`/metrics`/API v1/MCP y backups a 2) y se actualiza
`analysis/amule-transmission-study.md`; con la cola de esa ronda cerrada
(la cola activa actual tiene 6 tareas `OPT-*` pendientes). Con **603 tests**
en verde.

En `0.5.94` (release publicada en GitHub el 2027-01-01) `SharedFolders` y
`BTWatchDir` usan un backoff adaptativo de sondeo como fallback (2 s al
principio, duplicándose hasta 30 s sin cambios y volviendo a 2 s al detectar
altas, borrados, renombrados o modificaciones), sin dependencias nuevas y
manteniendo el refresco en caliente. Con **623 tests** en verde.

En `0.5.96` (release publicada en GitHub el 2027-01-02) el diagnóstico de
arranque `Startup diag` de `SharedFolders` queda congelado tras la primera
pasada (exact/grace/miss/deferred, bytes y tiempo hasheados no se acumulan en
los ticks periódicos) y el log `shared cache:` solo se escribe una vez por
arranque o cuando cambian realmente las decisiones, manteniendo los
contadores en `status`/`/metrics`/`/api/status`. Con **625 tests** en verde.

En `0.5.95` (release publicada en GitHub el 2027-01-01) se cierra la cola de
optimización `OPT-*` con la verificación final en `opi5` tras la caché de
hashes eDonkey (`HashSetAnswer` de 15 partes con MD4 raíz verificado y sin
relectura del fichero), la caché de descriptores abiertos con `pread`, el
volcado debounced de `uploaded.stats` (subida eDonkey de 184.320 B verificada
byte a byte), el compresor MD4 optimizado, SSE sin polling en Home/Files y el
backoff de vigilancia 2 s → 30 s: CPU 1,12 s/5 s con seeding activo (~1 MB/s;
0,50 s/5 s en reposo), VmRSS ~23,6 MB, 17 hilos (8 `lphant-bt`),
`MemoryCurrent` 239 MB (anon ~15 MB y page cache de seeding), `/metrics`
(38 líneas `lphant_*`), `status`/API v1/SSE/MCP y `config.xml` intacto; la
cola activa de `NEXT.md` queda vacía. Con **623 tests** en verde.

En `0.5.93` (release publicada en GitHub el 2027-01-01) la web deja de
hacer polling periódico en Home y Files: usa el stream SSE
`/api/v1/events` con `EventSource` para actualizar incrementalmente descargas,
torrents, subidas, compartidos y prioridades, eliminando el
`setInterval(refreshStatus, 1000)` + `/api/status` completo y la recarga
automática cada 5 s de Files; el JSON de `shared` añade el desglose
`edk_uploaded`/`bt_uploaded`. Con **620 tests** en verde.

En `0.5.92` (release publicada en GitHub el 2027-01-01) el compresor MD4 de
`lphant-core` comprime directamente cada bloque de 64 bytes sin copia
intermedia, carga las palabras little-endian desde el bloque y desenrolla las
tres rondas con funciones booleanas simplificadas, manteniendo intactos los
vectores RFC 1320 y añadiendo tests de equivalencia y comparación de
rendimiento. Con **619 tests** en verde.

En `0.5.91` (release publicada en GitHub el 2027-01-01) los contadores
`uploaded.stats` de subida eDonkey se acumulan en memoria y se vuelcan con
debounce (1 s por defecto) y al parar el servicio, sin escribir ni renombrar
el fichero tras cada bloque de subida. Con **616 tests** en verde.

En `0.5.90` (release publicada en GitHub el 2027-01-01) las subidas eDonkey
reutilizan una caché LRU de ficheros compartidos abiertos en `Ed2kService`
con lecturas posicionales `pread`/`read_at` y buffer de lectura reutilizado
por conexión, sin `File::open` ni clonar `SharedFile` por cada bloque de
184 KiB; la caché se invalida al descompartir o cambiar el fichero (path,
tamaño o mtime) y comparte descriptor entre peers concurrentes. Con **614
tests** en verde.

En `0.5.89` (release publicada en GitHub el 2027-01-01) los ficheros
compartidos responden `OP_HASHSETREQUEST` desde una caché de MD4 de partes
sembrada por `SharedFolders` (`hash_file_parts`, sidecar `LPHFSH2` compatible
con `LPHFSH1`) o calculada una sola vez con buffer reutilizable, invalidada al
cambiar path/tamaño/mtime; no se relee el fichero completo en cada petición.
Con **606 tests** en verde.

En `0.5.87` (release publicada en GitHub el 2027-01-01) se acotan los hilos
del runtime Tokio/librqbit: nueva clave `BTWorkerThreads` (`2..=4`, default
`4`, 54 claves) leída por `Session::start_services`, runtime con
`worker_threads(n)`, `max_blocking_threads(n)` y `runtime_worker_threads(n)`
en librqbit, reduciendo los hilos `tokio-rt-worker` de `opi5` sin afectar al
seeding. Con **603 tests** en verde.

En `0.5.86` (release publicada en GitHub el 2027-01-01) el socket de
control/MCP deja de fallar con `Resource temporarily unavailable (os error 11)`
cuando el proceso está ocupado: `lphant_core::control` reintenta I/O breve
hasta el deadline con error `TimedOut` limpio, el daemon acepta en un hilo
dedicado y atiende cada conexión en un hilo lector/escritor que encola la
orden al bucle principal, y un cliente inactivo ya no bloquea `tick` ni al
resto de clientes. Con **602 tests** en verde.

En `0.5.85` (release publicada en GitHub el 2027-01-01) el `tick` de la
sesión captura una sola instantánea de `BtSession::list()` y la reutiliza en
las políticas de siembra (ratio e inactividad), copia a incoming, script de
finalización, totales de subida, límites de velocidad, emparejamiento
automático y snapshot web, evitando recorridos y bloqueos repetidos de
librqbit cada 200 ms. Con **596 tests** en verde.

En `0.5.84` (release publicada en GitHub el 2027-01-01) el hashing secuencial
de ficheros grandes (`SharedFolders`/CLI) usa avisos `posix_fadvise`
(`POSIX_FADV_SEQUENTIAL` al empezar y `POSIX_FADV_DONTNEED` al terminar) en
`lphant-core` para liberar page cache limpia tras leer ficheros de 16 MiB o
más, con no-op seguro fuera de Unix (`cfg(unix)`), sin alterar el fichero ni
los descriptores abiertos y sin afectar al seeding. Con **595 tests** en verde.

En `0.5.83` (release publicada en GitHub el 2027-01-01) se evita la relectura
o rehash completo del ISO de 193 GiB al reiniciar: `SharedFolders` reutiliza el
hash cacheado cuando `path+size` coinciden y el `mtime` fue tocado por el
restore de BitTorrent (incluso si el restore/full check tarda más de 120 s o
termina de asentarse), y el arranque valida los `.bitv` de librqbit frente a
su `.torrent` para detectar fastresume inválido, registrando
`fastresume bitv valid/invalid` en el log de restore. Con **591 tests** en
verde.

En `0.5.82` (release publicada en GitHub el 2027-01-01) se añade
instrumentación de arranque para diagnosticar rehashes de `SharedFolders` y la
restauración de BitTorrent: contadores de hits exactos, gracia de `mtime`,
miss/defer, bytes y tiempo hasheados y tiempo/estado de restauración en
`status`, `/metrics` y `/api/status`, con **587 tests** en verde.

En `0.5.81` (release publicada en GitHub el 2027-01-01) se completa la
**auditoría final del roadmap**: cola activa vacía, documentación y
`analysis/amule-transmission-study.md` actualizados, `status`/`/metrics`/API
`/api/v1` y MCP verificados, backups de `opi5` podados a 2 y `rust/` fuera de
git. El port queda cerrado con **585 tests** en verde.

En `0.5.80` (release publicada en GitHub el 2027-01-01) se añade **A4AF
mínimo** en eDonkey: un peer encolado para un fichero sin bloque/parte útil o
cuando el fichero queda sin fuentes activas puede reutilizar su conexión TCP
para otro fichero pendiente con fuente común, con un límite compartido de 2
swaps por peer y sin modificar la cola justa de subida. El alcance es
secuencial (sin descarga simultánea de varios ficheros ni transferencia de
cola en servidor) y el fichero original conserva su reintento normal.

En `0.5.79` (release publicada en GitHub el 2027-01-01) el listener TCP de
subida eDonkey usa un socket dual-stack IPv6/IPv4 (`[::]:puerto`) con fallback
a `0.0.0.0:puerto` y normaliza peers IPv4-mapped (`::ffff:a.b.c.d`) antes de
aplicar `IpFilter` y la reputación, manteniendo compatibilidad con `Hello` y
subidas IPv4. El protocolo eDonkey sigue transportando direcciones IPv4; los
peers nativos IPv6 solo disponen de conexión TCP directa sujeta al IP filter
IPv6, sin enrutado/callback IPv6 global.

En `0.5.78` (release publicada en GitHub el 2027-01-01) se expone el
callback LowID existente con el comando CLI
`callback <client-id-u32|hex>` y `POST /api/v1/callback/{client-id}`:
solicita `CallBackRequest` (0x1C) al servidor conectado (servicio eDonkey o
conexión directa), valida `CallBackRequested` (0x35 con IP/puerto no nulos),
muestra la dirección de callback y registra el error si no hay servidor o la
respuesta es inválida. El NAT-T completo (agujeros UDP/buddy) queda fuera de
esta tarea y no se valida contra red real.

En `0.5.77` (release publicada en GitHub el 2027-01-01) se añade
`PreallocateFiles` (booleano, default `False`, grupo **Files**): al crear
`.part` o ficheros híbridos nuevos preasigna el tamaño completo con
`posix_fallocate` cuando está activo, con fallback seguro a sparse si el
sistema o el espacio en disco no lo permiten. Las reanudaciones no reasignan
ni truncan datos (fastresume/cancelación intactos), las configs existentes sin
la clave no se reescriben y el esquema nuevo pasa a 54 claves (`BTWorkerThreads=4` acota los workers de Tokio/librqbit a 2–4).

En `0.5.76` (release publicada en GitHub el 2027-01-01) se añade el límite de
escritura compartido `MaxWriteRate` (`float` KB/s, `0` = ilimitado, grupo
**Network**) para descargas eDonkey e híbridas eDonkey/BitTorrent, con cambios
en caliente vía `tick`/`setconfig`, línea `Write limit` en `status` y métricas
`lphant_write_limit_bytes_per_second`/`lphant_write_bytes_total` en `/metrics`.
Las configs existentes sin la clave no se reescriben y quedan ilimitadas; las
escrituras internas de torrents nativos de librqbit no se interceptan.

En `0.5.75` (release publicada en GitHub el 2027-01-01) Kad usa un listener
UDP dual-stack IPv6/IPv4 (`[::]:puerto`) con fallback a `0.0.0.0:puerto` y
normaliza direcciones IPv4-mapped (`::ffff:a.b.c.d`) para fuentes, contactos y
respuestas, manteniendo compatibilidad con nodos IPv4.

En `0.5.74` (release publicada en GitHub el 2027-01-01) el front-end web
usa un listener dual-stack IPv6/IPv4 (`[::]:puerto`, con `SO_REUSEADDR` para
reinicios limpios) con fallback a `0.0.0.0:puerto`, exponiendo la dirección
real enlazada (`Session::web_addr`).

En `0.5.72` (release publicada en GitHub el 2027-01-01) se amplía la API REST
autenticada `/api/v1` con prioridad de compartidos
(`/api/v1/shared/{hash}/priority`), recarga y carga de servidores
(`/api/v1/servers/refresh`, `/api/v1/servers/load` con URL JSON o
`server.met` multipart/body) y configuración (`/api/v1/config/{key}`)
limitada a claves existentes no readonly y sin `RemotePassword`.

En `0.5.71` (release publicada en GitHub el 2027-01-01) se añade la API REST
autenticada `/api/v1` de control para descargas, torrents y conexión de
servidor, reutilizando la allow-list y el reenvío daemon/foreground de
`/control`.

En `0.5.70` (release publicada en GitHub el 2026-12-30) el listener
BitTorrent usa dual-stack IPv4/IPv6 con fallback a IPv4.

En `0.5.69` (release publicada en GitHub el 2026-12-30) se añade
`BTCompletedScript` y `bt add` respeta `BTAutostartTorrents`.

En `0.5.68` (release publicada en GitHub el 2026-12-30) se añade
`BTSeedIdleTimeout` para pausar siembras inactivas.

En `0.5.67` (release publicada en GitHub el 2026-12-30) se implementa
`BTCopyToIncoming` para copiar torrents completados a `SharedFolders[0]`.

En `0.5.66` (release publicada en GitHub el 2026-12-30) se añade soporte
PCP (RFC 6887) como backend de port forwarding.

En `0.5.65` (release publicada en GitHub el 2026-12-30) se persisten las
notas de comentarios/ratings en `file_notes.state` y se aplican al restaurar
descargas/compartidos.

En `0.5.64` (release publicada en GitHub el 2026-12-30) se añaden notas Kad
(`SEARCH/PUBLISH_NOTES`, comando `kad notes`) para comentarios/ratings.

En `0.5.63` (release publicada en GitHub el 2026-12-30) se añade intercambio
de comentarios/ratings eDonkey (`OP_FILEDESC`), persistencia en `.part.met`,
comandos `setcomment`/`setrating` y nombres alternativos.

En `0.5.62` (release publicada en GitHub el 2026-12-30) se añade descarga
de compartidos con `Range` en `/api/v1/shared/{hash}/content`.

En `0.5.61` (release publicada en GitHub el 2026-12-30) se añade
`/api/v1/status` y el stream SSE autenticado `/api/v1/events`.

En `0.5.60` (release publicada en GitHub el 2026-12-30) se añaden límites
alternativos programables (`AltSpeedEnabled`, `AltDownloadRate`,
`AltUploadRate`, horario y días).

En `0.5.59` (release publicada en GitHub el 2026-12-30) se añade
`BTWatchDir` para autoañadir `.torrent` depositados en una carpeta (con
`BTAutoaddTorrents`/`BTAutostartTorrents`).

En `0.5.58` (release publicada en GitHub el 2026-12-30) se aplica
`BTSeedRatio` pausando torrents completados al alcanzar el ratio de subida
(`0` lo desactiva).

En `0.5.57` (release publicada en GitHub el 2026-12-30) se añade `/metrics`
en formato Prometheus (autenticado), disco/reputación en API+UI y snapshot web
completo.

En `0.5.56` (release publicada en GitHub el 2026-12-30) se añade comprobación
de espacio libre (`statvfs`, reserva de 16 MiB) antes de iniciar descargas
eDonkey/híbridas y línea `Disk free` en `status`.

En `0.5.55` (release publicada en GitHub el 2026-12-30) se añade reputación
de peers por corrupción con ban temporal al 32% y filtrado global de fuentes
y uploads.

En `0.5.54` (release publicada en GitHub el 2026-12-30) las consultas UDP
globales de fuentes usan un presupuesto por servidor (35 hashes/1300 s,
5 paquetes/min, gaps de 15/60 s y supresión de reask de 1300 s) al estilo de
`GlobalSourceQueue` de aMule, con TTL de 30 min en Kad y 15 min en UDP global.

En `0.5.53` (release publicada en GitHub el 2026-12-30) los ficheros
compartidos se publican en el servidor eDonkey (`OP_OFFERFILES`, con soporte
de >4 GiB y pacing) y periódicamente en Kad (fuentes y keywords), se añade el
**IP filter/blocklist** (`crates/ipfilter`: DAT IPv4/IPv6, P2P plaintext, CIDR
y gzip, con recarga en caliente, comando `ipfilter` y bloqueo en servidores,
peers y subidas) y `UserName` pasa a usarse como nick eDonkey.

En `0.5.12` (release publicada en GitHub el 2026-12-23) el refresco en
caliente de `SharedFolders` escanea y hashea en segundo plano, cachea por
metadata y difiere ficheros grandes en crecimiento o sparse/incompletos para
no bloquear el socket de control; además los torrents añadidos se persisten y
restauran al reiniciar, con iconos de control unificados
torrent/eDonkey/Kad, Speed/progreso `Checking` durante la verificación inicial
(sin mostrar los bytes verificados como descargados), y Uploads normaliza
`File size`/`Status` para eDonkey/Kad y torrent.

En `0.5.14` (release publicada en GitHub el 2026-12-23) se añaden el
diagnóstico por peer de BitTorrent (lista con cliente/estado/bytes y `peers`
en `/api/status`) y la ventana adaptativa RTT/BDP de eDonkey (3–24 bloques
según BDP, hasta 3 rangos por `RequestParts`).

En `0.5.13` (release publicada en GitHub el 2026-12-23) los torrents usan la
persistencia JSON de librqbit (`<config-dir>/bittorrent`: `session.json`,
`.torrent` y `.bitv`) con **fastresume**, de modo que al reiniciar se valida una
muestra de piezas en lugar de rehashear todo el fichero; el antiguo
`bittorrent.state` se migra una vez. También se aplican límites de
conexiones/ventana de peticiones de BitTorrent, se exponen peers del torrent
en API/Home (lista con cliente, estado y bytes recibidos/enviados) y las
descargas eDonkey hacen pipeline de bloques (hasta 4 en vuelo y 3 rangos por
`RequestParts`).

En `0.5.16` (release publicada en GitHub el 2026-12-23) la caché de hashes de
`SharedFolders` se persiste en `shared_hashes.state` junto a `config.xml` para
no rehashear ficheros sin cambios en cada arranque.

En `0.5.17` (release publicada en GitHub el 2026-12-23) el servido de subida
eDonkey libera los mutex globales de `UploadQueue`/`CreditLedger` durante las
lecturas de disco y envíos de socket, registrando grants/créditos por bloque.

En `0.5.18` (release publicada en GitHub el 2026-12-24) las fuentes muertas
eDonkey/Kad se aíslan por fichero con TTL exponencial para fallos transitorios
(60 s → 1 h) y 30 min para fallos duros, con tope de 1.000 entradas y
reintentos diferidos; además la subida eDonkey usa una cola justa por peer
(`UploadFairQueue`, tope 256 bloques, round-robin entre peers y cancelación)
sin retener `UploadQueue`/`CreditLedger` durante E/S.

En `0.5.19` (release publicada en GitHub el 2026-12-24) se añade el
**híbrido real eDonkey + BitTorrent**:
`attach <n> <elink>` empareja manualmente un torrent v1 de un solo fichero con
un elink de igual tamaño/nombre y descarga ambas redes en un único `.part`
compartido (`engine/crates/hybrid`), con verificación cruzada MD4/SHA-1,
estado persistente para reinicios, pausa/reanudación por red
(`stbt`/`resubt`, `sted`/`resued`) y `detachelink`. El worker del híbrido usa
trackers HTTP y UDP, `announce-list`, lookup DHT a través de la sesión
librqbit y su propio listener TCP de seeding al completar; los magnet se
resuelven con librqbit antes de adjuntar y los torrents normales siguen en
librqbit. Se añade también el **matcher cruzado con confirmación manual**:
`match-torrent <torrent_id> [query]` busca candidatos eDonkey/Kad para un
torrent gestionado y `match-torrent ed2k|kad <index> [--torrent <path>]` cruza
un resultado con los torrents gestionados y un `.torrent` local opcional;
`match-attach [torrent_id] <candidate_index>` adjunta solo tras acción
explícita. Exige tamaño exacto (`> 0`) y nombre normalizado (`High`/`Medium`);
los torrents multi-fichero se muestran pero no son adjuntables, y nada se
auto-adjunta. En la web, cada resultado tiene **Find torrent**, cada fila
BitTorrent tiene **Find eDonkey** y la tabla **Cross-network matches** ofrece
el botón **Attach**. Se añade además el **diagnóstico de trackers/DHT
BitTorrent**: `bt dht` muestra las stats de DHT de librqbit, `bt trackers <id>`
lista los trackers configurados (URLs saneadas sin passkeys) y `bt probe <id>`
ejecuta una sonda manual por tracker con timeout; la tarjeta **BitTorrent
diagnostics** de Home/BitTorrent y `/api/status` exponen esos datos (DHT,
trackers, estado/error/latencia y contadores) sin sondear nada en un GET.

En `0.5.11` (release publicada en GitHub el 2026-12-23) se añaden la limpieza
de fallos de descarga directa y la poda de `.part` huérfanos al arrancar,
Logout oculto sin contraseña, formulario **Set/Change web password** en
**Config → Others** (pestañas Advanced/Other fusionadas, controles en una fila
y botón Save azul primario), **eDonkey Username** editable desde **Config →
eDonkey / Kad** y en **Status** como solo lectura, y refresco en caliente de
`SharedFolders` (cambios de config y movimientos/renombrados en disco sin
reinicio).

En `0.5.10` (release publicada en GitHub el 2026-12-23) se añaden
SourceExchange eMule, descargas eDonkey >4 GiB (`RequestPartsI64` y `.part.met`
LFS `0xE2`), cooldown/timeouts de peers, fix 502 en `/search-download`,
hamburguesa responsive, `AutoReconnect=True` por defecto en configs nuevas,
helpers comunes web, tests separados, alineación del toolbar desktop,
limpieza de `shared` fantasma al borrar torrents y Status desconectado sin
tabla vacía.

En `0.5.9` (release publicada en GitHub el 2026-12-22) destacan: pestañas
**Servers** (`/server`, con carga de
`server.met` por URL o fichero y exportación `server.met`) y **Files** (`/files`), **Config** agrupada en
pestañas con controles tipados/unidades/auto-save y 41 claves tras eliminar 15
obsoletas, límites de banda compartidos y reales entre eDonkey/Kad y
BitTorrent, `config.xml` persistente en `~/.config/lphant/config.xml` con
creación/migración automática, `BTListenPort` (51413), Runtime en **Status**
(username editable), búsqueda unificada eDonkey+Kad, filtro Home combinado
eDonkey/Kad, logo/favicon Lphant, iconos de navegación, Logout en color
danger, pulido Cimientos UI/UX y comandos CLI `connect`, `disconnect`,
`servers refresh` y `sharedpriority`. Descargas eDonkey/Kad con búsqueda UDP
global, fuentes ofuscadas, CryptLayer (RC4), tamaño de fichero de 64 bits,
multi-peer (hasta 3 fuentes por fichero con chunks verificados), temporales
`.part`/`.part.met` en `TempFolders[0]` (fallback `<download-dir>/.tmp`) con
finalización renombrada al nombre real sin colisiones, limpieza de `.part.met`
y migración de colas legacy, `SharedFolders` compartidas al arranque y web viva
(Peers en columna propia, auto-refresh cada 5 s, tabla de ancho fijo y filas
cebra).

## Uso

```bash
cd engine
cargo test --workspace
cargo run -p lphant-cli-engine --bin lphant-engine -- --help
```

Ejemplo con Kad, BitTorrent y web en primer plano:

```bash
cargo run -p lphant-cli-engine --bin lphant-engine -- \
  --config /path/config.xml --server-met /path/server.met \
  --kad-port 4672 --bt-port 6881 --bt-dir /path/downloads \
  --ed2k-server 1.2.3.4:4661 \
  --web-port 8080 --web-password secret
```

Servidor MCP (stdio JSON-RPC) contra el daemon en marcha:

```bash
lphant-engine --mcp --daemon-dir /run/lphant
# o directamente por SSH desde tu cliente MCP:
ssh -T pi@opi5 /usr/local/bin/lphant-engine --mcp --daemon-dir /run/lphant
```

Herramientas: `lphant_status`, `lphant_files`, `lphant_shared`,
`lphant_search` (con `download_all`), `lphant_download`, `lphant_add_link`,
`lphant_bittorrent_list`, `lphant_bittorrent_action`, `lphant_sources`,
`lphant_fileinfo`, `lphant_uploads`, `lphant_config`, `lphant_kad`,
`lphant_stop`, `lphant_resume` y `lphant_cancel`.

API REST autenticada (misma sesión/cookie que la web):

```bash
# Control (200 ejecutado en daemon, 202 encolado en foreground)
curl -X POST -b cookies.txt http://127.0.0.1:4711/api/v1/downloads/0/stop
curl -X POST -b cookies.txt http://127.0.0.1:4711/api/v1/bittorrent/0/remove \
  -H 'Content-Type: application/json' -d '{"delete_files":true}'
curl -X POST -b cookies.txt http://127.0.0.1:4711/api/v1/connect/0
curl -X POST -b cookies.txt http://127.0.0.1:4711/api/v1/disconnect

# Shared priority, servers and config (200 daemon, 202 foreground)
curl -X POST -b cookies.txt \
  http://127.0.0.1:4711/api/v1/shared/4152056EB61A3333D54AEB51BC442B8D/priority \
  -H 'Content-Type: application/json' -d '{"priority":2}'
curl -X POST -b cookies.txt http://127.0.0.1:4711/api/v1/servers/refresh
curl -X POST -b cookies.txt http://127.0.0.1:4711/api/v1/servers/load \
  -H 'Content-Type: application/json' -d '{"url":"https://example.test/server.met"}'
curl -X POST -b cookies.txt http://127.0.0.1:4711/api/v1/servers/load \
  -F 'file=@server.met'
curl -X POST -b cookies.txt http://127.0.0.1:4711/api/v1/config/MaxConnections \
  -H 'Content-Type: application/json' -d '{"value":"200"}'
```

Todas las respuestas tienen la forma
`{"ok":bool,"command":string|null,"result":string}`; los errores usan `400`
(entrada inválida, clave readonly o `RemotePassword`), `404`
(índice/torrent/servidor/clave inexistente), `405` (método incorrecto), `409`
(rechazo del daemon o error del socket) y `502` (fallo al descargar la URL de
`server.met`). `/api/v1/config/{key}` solo acepta claves existentes no
readonly y excluye `RemotePassword`; `/api/v1/servers/load` acepta JSON con
`url` o el fichero `server.met` como multipart o body.

Comandos disponibles: `help`, `status`, `config`, `servers` (y
`servers refresh` / `servers load <file.met>`), `connect`, `disconnect`, `search`, `download`, `files`,
`uploads`, `setconfig`, `setpass`, `priority`, `sharedpriority`,
`stop`/`resume`/`cancel`, `sources`, `fileinfo`, `filenames`, `filecomments`,
`shared`, `threads`, `memory`, `addlink`, `displaysearch`, `kad`, `bt`
(incluye `bt dht`, `bt trackers <id>` y `bt probe <id>`) y el matcher cruzado
(`match-torrent`, `match-attach`). Ver `engine/README.md` para el detalle de
cada uno.

La web incluye navegación **Home**, **Search**, **Files**, **Servers**,
**Config**, **Status** y **Logout** (manteniendo alias `.asp` heredados): estado
de conexión/prioridades y acciones de servidor, carga de `server.met` por URL o
fichero, ficheros compartidos con prioridad auto-guardada, configuración
agrupada con controles tipados y auto-save, búsqueda combinada eDonkey+Kad
ordenable y Home simplificada con **Downloads**/**Uploads**, botón **Detalles**
por fila (diagnóstico DHT/trackers, peers, listener híbrido y matcher), y
cross-network automática por torrent con **Attach** manual.

## Build y paquete

```bash
cd engine
cargo build --release --workspace
./scripts/package.sh   # dist/lphant-engine-YYYYMMDD.tar.gz
```

El script `tests/all.sh` ejecuta `cargo fmt --all --check`, la suite completa
de tests y el build de release del workspace Rust.

## Estructura

```
engine/                   workspace Rust: motor, CLI, web, Kad, BitTorrent y tests
tests/all.sh              validación completa del motor (sin Mono)
CHANGELOG.md              historial de versiones
ROADMAP.md                hoja de ruta e historial del port
ROADMAP-REMAINING.md      tareas restantes/bloqueadas
REFACTOR.md               plan de refactor técnico y unificación web
NEXT.md                   handoff y contexto de continuación
analysis/                 evidencias de ingeniería inversa y notas de hitos
reference/                fuentes históricas de Lphant 1.01/1.09 (referencia)
decompiled/               decompilaciones históricas de kernels 1.08/3.51
tools/setup-vendor.sh     extrae binarios originales para análisis (no se usan en build)
tools/mddump.py           volcado de metadatos .NET para análisis histórico
vendor/                   binarios originales locales, no versionados
```

Las carpetas `reference/`, `decompiled/` y `analysis/` se conservan como
documentación histórica del port; no se compilan ni requieren Mono en tiempo de
ejecución.

## Estado

- **G1–G5:** completadas; G4 validada el 2026-12-18 contra nodos y
  trackers públicos reales (login/búsqueda eDonkey, bootstrap/firewall/keyword/
  fuentes Kad, descarga pública real de un EPUB de Project Gutenberg,
  `.torrent`/magnet, seeding BitTorrent local y seeding entrante público con
  port-forward TCP `51500`; regresada sobre `0.5.6` con el arreglo Kad
  publicado en `0.5.7`; ver `analysis/g4-network-validation.md`).
- **Release `v0.5.51`:** publicada en GitHub el 2026-12-28 y desplegada en
  `opi5` (ARM64) revirtiendo la página BitTorrent dedicada: `/bittorrent`
  vuelve a ser alias de **Home**. **485 tests**.
- **Release `v0.5.50`:** publicada en GitHub el 2026-12-28 y desplegada en
  `opi5` (ARM64) con página **BitTorrent** dedicada en `/bittorrent`
  (torrents, uploads, alta y detalle/diagnóstico). **485 tests**.
- **Release `v0.5.49`:** publicada en GitHub el 2026-12-28 y desplegada en
  `opi5` (ARM64) con **MCP ampliado a 22 herramientas** (match/attach y
  diagnóstico/alta BitTorrent). **485 tests**.
- **Release `v0.5.48`:** publicada en GitHub el 2026-12-28 y desplegada en
  `opi5` (ARM64) con reintentos de LowID al arrancar cuando hay `TCPPort`
  anunciado, evitando quedarse en `HighID: False`. **484 tests**.
- **Release `v0.5.47`:** publicada en GitHub el 2026-12-28 y desplegada en
  `opi5` (ARM64) con botón **Download all** en **Search** para encolar todos
  los resultados eDonkey + Kad. **484 tests**.
- **Release `v0.5.46`:** publicada en GitHub el 2026-12-27 y desplegada en
  `opi5` (ARM64) con **Status** pulido (sin kicker redundante y refresco cada
  5 s). **484 tests**.
- **Release `v0.5.45`:** publicada en GitHub el 2026-12-27 y desplegada en
  `opi5` (ARM64) con la tabla de **Servers** simplificada (sin Ping ni
  Description, ancho mínimo 760px). **484 tests**.
- **Release `v0.5.44`:** publicada en GitHub el 2026-12-27 y desplegada en
  `opi5` (ARM64) con espera en cola de peers eDonkey (`QueueRanking`) hasta
  300 s en vez de desconectar. **484 tests**.
- **Release `v0.5.43`:** publicada en GitHub el 2026-12-27 y desplegada en
  `opi5` (ARM64) con **MaxUploadRate por defecto a 1024 KB/s (1 MB/s)** y
  script de poda de backups (`scripts/prune-opi5-backups.sh`). **483 tests**.
- **Release `v0.5.42`:** publicada en GitHub el 2026-12-27 y desplegada en
  `opi5` (ARM64) con MCP ampliado a 16 herramientas
  (`sources/fileinfo/uploads/config/kad/stop/resume/cancel`). **483 tests**.
- **Release `v0.5.41`:** publicada en GitHub el 2026-12-27 y desplegada en
  `opi5` (ARM64) con búsqueda global de fuentes por UDP (`GlobalGetSources`)
  cuando el servidor conectado devuelve 0 fuentes. **482 tests**.
- **Release `v0.5.40`:** publicada en GitHub el 2026-12-27 y desplegada en
  `opi5` (ARM64) con servidor **MCP real** en `lphant-engine --mcp`
  (herramientas `lphant_status/files/shared/search/download/add_link/bittorrent`).
  **480 tests**.
- **Release `v0.5.39`:** publicada en GitHub el 2026-12-26 y desplegada en
  `opi5` (ARM64) con la velocidad **Uploading** del panel **Detalles**
  sincronizada cada segundo con la fila de **Home → Uploads**. **475 tests**.
- **Release `v0.5.38`:** publicada en GitHub el 2026-12-26 y desplegada en
  `opi5` (ARM64) con el error de descarga solo en **Detalles**, sin romper la
  fila principal de **Home**. **475 tests**.
- **Release `v0.5.37`:** publicada en GitHub el 2026-12-26 y desplegada en
  `opi5` (ARM64) con consulta inmediata de fuentes al servidor al descargar
  desde **Search** y mensajes/reintentos correctos ante fuentes en cuarentena.
  **475 tests**.
- **Release `v0.5.36`:** publicada en GitHub el 2026-12-26 y desplegada en
  `opi5` (ARM64) con **Home** actualizándose cada **1 s** y la columna
  **Uploading** refrescándose en vivo para eDonkey/Kad y torrents.
  **474 tests**.
- **Release `v0.5.35`:** publicada en GitHub el 2026-12-26 y desplegada en
  `opi5` (ARM64) con **Home → Uploads** mostrando **Uploading** (velocidad
  actual) en lugar de los bytes acumulados, que siguen en **Files**.
  **474 tests**.
- **Release `v0.5.34`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con caché de `SharedFolders` tolerante a cambios de `mtime`
  por reinicio de torrents grandes. **473 tests**.
- **Release `v0.5.33`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con **Config** simplificada: sin códigos crudos de clave,
  badges de tipo ni títulos duplicados por panel. **473 tests**.
- **Release `v0.5.32`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con `SharedFolders` mostrando ficheros grandes cacheados en
  el primer escaneo y hasheando ficheros grandes nuevos en segundo plano sin
  bloquear al resto. **473 tests**.
- **Release `v0.5.31`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con **Files** sin caché y auto-refrescada cada 5 s para que
  los ficheros propios en `SharedFolders` aparezcan automáticamente.
  **473 tests**.
- **Release `v0.5.30`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con los controles de ordenación de **Search** usando iconos
  de flecha para ascendente/descendente en lugar de texto. **472 tests**.
- **Release `v0.5.29`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con la página **Search** simplificada: sin texto de ayuda ni
  placeholder, sin botón **Apply** y con **Results per page** aplicado
  automáticamente al cambiar el valor. **472 tests**.
- **Release `v0.5.28`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con la Home simplificada: **Add** sin desplegables y los
  controles de enlace y subida `.torrent` siempre visibles en una barra
  compacta. **472 tests**.
- **Release `v0.5.27`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con Files → Uploaded sumando eDonkey + BitTorrent y acumulado
  BitTorrent persistente entre reinicios. **472 tests**.
- **Release `v0.5.26`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con la web traducida al inglés por defecto y seleccionable en
  español, euskara y francés desde `Language` en Config. **469 tests**.
- **Release `v0.5.25`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con el formulario único **Añadir por enlace**
  (eDonkey/magnet/URL `.torrent`) y **Subir archivo .torrent**. **465 tests**.
- **Release `v0.5.24`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con la Home responsive sin scroll horizontal (tarjetas
  apiladas en móvil y detalles en listas que ajustan URLs/hashes/enlaces).
  **463 tests**.
- **Release `v0.5.23`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con el botón de información al inicio de cada fila (columna
  **Info**) y scroll suave al detalle. **463 tests**.
- **Release `v0.5.22`:** publicada en GitHub el 2026-12-25 y desplegada en
  `opi5` (ARM64) con el puerto de
  seeding híbrido configurable (`HybridListenPort` / `--hybrid-port`, 42
  claves), el diagnóstico web/API del listener híbrido, la Home simplificada
  con **Detalles** por elemento y la **cross-network automática** para torrents
  de un fichero con candidatos por torrent en `auto_matches` (Attach manual).
  **463 tests**.
- **Release `v0.5.21`:** publicada en GitHub el 2026-12-24 y desplegada en
  `opi5` (ARM64) con el pulido UI/UX del resto de páginas web (estados vacíos
  accionables, badges neutros, tablas y acciones adaptables y error de login
  asociado al campo).
- **Release `v0.5.20`:** publicada en GitHub el 2026-12-24 y desplegada en
  `opi5` (ARM64) con el pulido UI/UX de Home/BitTorrent y Search (badges
  semánticos, ayuda contextual, tablas adaptables y controles sin recortes).
- **Release `v0.5.19`:** publicada en GitHub el 2026-12-24 y desplegada en
  `opi5` (ARM64) con el híbrido real eDonkey + BitTorrent, la ampliación
  BitTorrent (UDP, DHT y seeding), el matcher cruzado manual CLI+web y el
  diagnóstico de trackers/DHT.
- **Release `v0.5.18`:** publicada en GitHub el 2026-12-24 y desplegada en
  `opi5` (ARM64) con la cuarentena de fuentes muertas eDonkey/Kad por fichero
  y la cola justa de subida eDonkey por peer.
- **Release `v0.5.17`:** publicada en GitHub el 2026-12-23 con la subida
  eDonkey sin bloquear `UploadQueue`/`CreditLedger` durante E/S.
- **Release `v0.5.16`:** publicada en GitHub el 2026-12-23 con la caché
  persistente de hashes de `SharedFolders` (`shared_hashes.state`).
- **Release `v0.5.15`:** publicada en GitHub el 2026-12-23; corrige el release
  `v0.5.14` para incluir en el tag el pipeline eDonkey adaptativo RTT/BDP.
- **Release `v0.5.14`:** publicada en GitHub el 2026-12-23 con diagnóstico
  por peer de BitTorrent y pipeline eDonkey adaptativo RTT/BDP.
- **Release `v0.5.13`:** publicada en GitHub el 2026-12-23 con fastresume,
  límites de conexiones/fuentes, diagnóstico de peers y pipeline eDonkey.
- **Release `v0.5.12`:** publicada en GitHub el 2026-12-23 con `SharedFolders`
  en segundo plano/sparse, persistencia de torrents, iconos y Uploads
  normalizados.
- **Release `v0.5.11`:** publicada en GitHub el 2026-12-23 con la limpieza de
  `.part`, Logout/Config web, **eDonkey Username** editable en Config y solo
  lectura en Status, y refresco en caliente de `SharedFolders`.
- **Release `v0.5.10`:** publicada en GitHub el 2026-12-23 con los fixes
  post-`0.5.9`, SourceExchange, >4 GiB, refactor web y alineación del menú.
- **Release `v0.5.9`:** publicada en GitHub el 2026-12-22 con los cambios
  acumulados posteriores a `0.5.8` y evidencias de validación previas
  T41a–T41e en `analysis/t41-release-validation.md`.
- **T41g:** completada el 2026-12-22 con seeding BitTorrent entrante público en
  `51413` (evidencia en `analysis/t41-release-validation.md`).
- **T41f:** completada el 2026-12-23 con la firma visual del usuario (botón
  Save de Change web password en azul primario). No quedan tareas gated.

Ver `ROADMAP.md`, `ROADMAP-REMAINING.md` y `analysis/hito3.md`.

## Licencia

El motor está bajo **GPL-3.0-or-later** (ver `engine/LICENSE` y `engine/NOTICE`),
con atribución a Lphant, aMule (Kad) y librqbit (BitTorrent). Las referencias
históricas de `reference/` conservan su licencia original (GPLv2).
