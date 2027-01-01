# Estudio aMule y Transmission — ideas para lphant-cli

Fecha: 2026-12-30 (actualizado en la verificación final: 2027-01-01)
Estado: **propuestas 1–4, extras seleccionados y ambas rondas de
optimizaciones OPT-* completadas**; no queda trabajo obligatorio del roadmap y
la cola activa de `NEXT.md` está vacía (`v0.5.95`).
- Port forwarding NAT-PMP/UPnP IGD (`crates/portmap`) en `v0.5.52` y PCP
  RFC 6887 en `v0.5.66`.
- IP filter/blocklist (`crates/ipfilter`) y publicación de compartidos en
  eDonkey/Kad (`OP_OFFERFILES` + fuentes y keywords) en `v0.5.53`.
- Backlog 3 (API REST `/api/v1`, SSE, `Range` y métricas): completado entre
  `v0.5.57` (`/metrics` Prometheus, disco/reputación) y `v0.5.72` (control,
  prioridades, servidores, configuración, `/api/v1/status` y
  `/api/v1/events`); `callback` LowID en `v0.5.78`.
- Backlog 4: límites alternativos programables (`v0.5.60`) y watchdir
  (`BTWatchDir`, `v0.5.59`), además de ratio de siembra (`v0.5.58`),
  `BTSeedIdleTimeout` (`v0.5.68`), `BTCompletedScript` (`v0.5.69`) y
  `BTCopyToIncoming` (`v0.5.67`).
- Extras implementados fuera del estudio inicial: notas/comentarios/ratings
  (`v0.5.63`–`v0.5.65`), reputación de peers (`v0.5.55`), scheduler global de
  fuentes (`v0.5.54`), espacio libre (`v0.5.56`), límite de escritura
  (`v0.5.76`), preasignación (`v0.5.77`), listeners dual-stack web/BT/Kad/
  eDonkey (`v0.5.70`, `v0.5.74`, `v0.5.75`, `v0.5.79`) y A4AF mínimo
  (`v0.5.80`).
- Backlog opcional restante (no requerido por el roadmap): flags por peer
  (cifrado/uTP/dirección) y scrape de trackers, LPD multicast, uTP/BEP55
  holepunch, caché de descriptores abiertos y `PartIndex` detallado.

Referencias locales (solo lectura, fuera del repo):
- `/home/projects/amule` — `amule-org/amule`, commit `37d2a9199` (2026-12-30), GPLv2+.
- `/home/projects/transmission` — `transmission/transmission`, commit `f2eae34df`
  (2026-12-26), GPLv2/GPLv3 (dual).

Objetivo: detectar funciones/ideas que aporten valor a lphant-cli sin copiar
código (reimplementación independiente, compatible con GPL-3.0-or-later).

## Hallazgos principales

### 1. Port forwarding UPnP / NAT-PMP / PCP (alta prioridad) — implementado
- **lphant**: `UPNPEnabled` existe en `config.xml`/Config pero no se usa en
  ningún crate; por eso un router sin reenvío manual puede dejar la sesión en
  `LowID`/sin puerto BT entrante.
- **aMule**: `src/UPnPBase.{h,cpp}` implementa descubrimiento UPnP IGD,
  `AddPortMappings`/`DeletePortMappings`, descriptores SCPD y compatibilidad
  libupnp; también hay integración NAT-PMP en su capa de red.
- **Transmission**: `libtransmission/port-forwarding.{h,cc}` abstrae estado y
  `Mediator`; implementaciones separadas `port-forwarding-upnp.cc` y
  `port-forwarding-natpmp.cc` con reintentos/renovación y estado expuesto por
  RPC.
- **Propuesta lphant**: módulo `port_forward` con NAT-PMP (UDP 5351) + UPnP
  IGD (SSDP/HTTP), mapear TCP `TCPPort` eDonkey y `BTListenPort`, renovar
  lease, exponer `port_mapping` en `/api/status`/MCP y aplicar
  `UPNPEnabled`.

### 2. IP filter / blocklist (alta prioridad) — implementado
- **lphant**: `IPFilterEnabled` existe en config pero no hay implementación.
- **aMule**: `src/IPFilter.{h,cpp}` carga `ipfilter.dat`, soporta rangos
  IPv4/IPv6, recarga y lista `ipfilter_static.dat`.
- **Transmission**: `libtransmission/blocklist.{h,cc}` soporta varias listas
  habilitadas/deshabilitadas, actualización de lista primaria, cache binaria
  de rangos y notificación de cambios.
- **Propuesta lphant**: parser de rangos IPv4/IPv6 + recarga en caliente +
  bloqueo previo a conectar en eDonkey y BitTorrent, con estado en Status/MCP.

### 3. Web API REST/JSON + eventos SSE + métricas (alta prioridad) — implementado
- **lphant**: web HTML server-rendered + MCP stdio; no hay API HTTP pública
  documentada para terceros.
- **aMule** (`src/webapi/`): API REST `/api/v1` completa (descargas, shared,
  clients, servers, network, search, categories, preferences, logs,
  statistics), paginación keyset (`limit/offset/sort/order/after`), auth
  admin/guest con cookies/JWT, **SSE** `GET /api/v1/events` reanudable,
  `Range` para descargar contenido shared, límites de seguridad, métricas
  Prometheus opcionales con token.
- **Transmission** (`libtransmission/rpcimpl.cc`, `rpc-server.cc`): JSON-RPC
  sobre HTTP (`session-get/set`, `torrent-get/add/start/stop/remove`,
  `queue-move`, `port-test`, `free-space`), CSRF `X-Transmission-Session-Id`,
  respuestas de error estructuradas y campos ricos por peer (cliente, cifrado,
  uTP, bytes, flag).
- **Propuesta lphant**: añadir `/api/v1` JSON (+CSRF/session o token) y
  `/api/v1/events` SSE sobre el servidor actual; reutilizar la lógica del MCP
  y permitir `GET /api/v1/shared/{hash}/content` con `Range`.

### 4. Scheduler de límites alternativos (media) — implementado
- **Transmission**: `libtransmission/session-alt-speeds.{h,cc}` tiene
  límites alternativos + scheduler horario por días de la semana.
- **aMule**: `DownloadBandwidthThrottler`/`UploadBandwidthThrottler`.
- **Propuesta lphant**: ventana horaria opcional para `MaxDownloadRate`/
  `MaxUploadRate` alternativo (p. ej. noche ilimitado, día limitado).

### 5. Watchdir de torrents (media) — implementado
- **Transmission**: `libtransmission/watchdir-*` (inotify/kqueue/win32)
  añade automáticamente `.torrent` depositados en carpeta.
- **lphant**: `SharedFolders` ya escanea ficheros compartidos; se podría
  añadir `BTWatchDir` para autocar `.torrent`/magnet en cola BitTorrent.

### 6. Enriquecimiento de diagnóstico de peers/trackers (baja/media)
- Transmission expone flags por peer (cifrado, uTP, dirección in/out) y por
  tracker (scrape timeouts, announces, seeds/leechers); lphant ya muestra
  peers/trackers/DHT; faltaría marcar cifrado/uTP/dirección y scrape.
- aMule `DeadSourceList` es análoga a nuestra cuarentena; su `IP2Country` no
  es prioritaria.

### 7. Extras opcionales
- aMule `PartIndex` + webapi `Range` para servir partes de shared files.
- Transmission `tr-lpd` (Local Peer Discovery por multicast) para LAN.
- Cache de descriptores/ficheros abiertos (`open-files`), uTP y BEP55
  holepunch: complejidad alta, poco retorno inmediato.

## Propuesta priorizada (estado final)

1. **Port forwarding (NAT-PMP + UPnP IGD + PCP)** y estado en Status/MCP —
   implementado y desplegado (`v0.5.52`, `v0.5.66`).
2. **IPFilter** (rangos IPv4/IPv6, recarga caliente) aplicando
   `IPFilterEnabled` — implementado y desplegado (`v0.5.53`).
3. **Web API v1 JSON + SSE**, `/metrics` y descarga `Range` de shared files —
   implementado y desplegado (`v0.5.57`–`v0.5.72`).
4. **Scheduler de límites** y **watchdir** de torrents — implementado y
   desplegado (`v0.5.59`, `v0.5.60`).

Auditoría final (2027-01-01): todos los puntos anteriores tienen tests
unitarios/mock; `./tests/all.sh` y `clippy -D warnings` en verde con **603
tests**; `/metrics` (200, 38 líneas `lphant_*`), `/api/v1/status` (200 JSON) y
`/api/v1/config/MaxConnections` (200) verificados de forma autenticada sobre
instancia local, `lphant_status` por MCP verificado contra `opi5`, backups
podados a 2 y `config.xml` intacto. No quedan tareas `- [ ]` en la cola
activa de `NEXT.md` ni código de producción sin cobertura en el workspace.

## Verificación final de la cola OPT-* (2027-01-01)

- **OPT-REHASH-DIAG / OPT-REHASH-FIX / OPT-FADVISE-CACHE** (`v0.5.82`–`v0.5.84`):
  instrumentación `Startup diag`/`/metrics`/`startup_diag`, caché de
  `SharedFolders` tolerante a `mtime` con fastresume `.bitv` validado y
  `posix_fadvise(SEQUENTIAL/DONTNEED)` tras hashes grandes. En `opi5` el
  arranque registra `shared cache exact=3 grace=1 miss=0 deferred=0; hashed 0
  in 0 ns` y `read_bytes` estable en ~26.3 MB tras reiniciar (antes decenas de
  GB al rehashear el ISO de 193 GiB).
- **OPT-TICK-BT-SNAPSHOT** (`v0.5.85`): una sola instantánea
  `BtSession::list()` por `tick` compartida por ratio/idle/copy/scripts/
  totales/límites/snapshot web.
- **OPT-CONTROL-RETRY** (`v0.5.86`): `lphant_core::control` con reintentos
  breves y timeout limpio, hilo aceptador dedicado e hilos lector/escritor por
  conexión; un cliente inactivo ya no bloquea `tick` ni al resto de
  clientes/MCP y desaparece `Resource temporarily unavailable (os error 11)`.
- **OPT-TOKIO-WORKERS** (`v0.5.87`): `BTWorkerThreads` (2–4, default 4),
  `max_blocking_threads`, `SessionOptions::runtime_worker_threads` e hilos
  `lphant-bt`.
- **Medición final en `opi5`** (ARM64, `v0.5.87`, 2027-01-01): antes de
  reiniciar `MemoryCurrent` 91,500,544 B, VmRSS 20,968 kB y 17 hilos; tras
  reiniciar `MemoryCurrent` 35,741,696 B a 1 s / 38,895,616 B a 10 s, VmRSS
  20,064 kB y **12 hilos** (4 `lphant-bt`; frente a 21 hilos/13-14
  `tokio-rt-worker` en `v0.5.85` y 23 hilos en `v0.5.86`), CPU 0.50 s/5 s,
  `read_bytes` 26,329,088 B a 1 s y plano a 5/10 s, seeding activo
  (`Uploaded:458752`, `Upload Speed:97178 B/s`), `HighID: True`,
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, web 302
  `/login` IPv4/IPv6 (302 sin sesión en `/metrics` y `/api/v1/status`),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`) y
  backups podados a 2 por tipo.
- Repliegue final `v0.5.88` (mismo código que `v0.5.87`, 2027-01-01):
  `MemoryCurrent` 13,991,936 B a 1 s y 21,291,008 B a 10 s, VmRSS 20,420 kB,
  16 hilos (8 `lphant-bt`; 4 tras asentarse), CPU 0.44 s/5 s, `read_bytes`
  5,386,240 B a 1 s y 8,220,672 B a 10 s, seeding activo (`Uploaded:1376256`,
  `Upload Speed:226851 B/s`), backups prev96/prev97.

## Cierre de la segunda cola OPT-* — `OPT-FINAL-VERIFY-2` (2027-01-01)

- **OPT-HASHSET-CACHE / OPT-OPEN-FILES-PREAD** (`v0.5.89`–`v0.5.90`): caché
  de MD4 de partes por fichero compartido (sidecar `LPHFSH2`/`LPHFSH1`,
  invalidación por path/tamaño/mtime) y caché LRU de descriptores abiertos con
  `pread`/`read_at`, invalidación al descompartir/cambiar el fichero y buffer
  de lectura reutilizado por conexión.
- **OPT-UPLOAD-STATS-DEBOUNCE** (`v0.5.91`): contadores de subida en memoria
  (`UploadStats`) con volcado debounced de `uploaded.stats` cada ~1 s y flush
  al parar el servicio.
- **OPT-MD4-FAST** (`v0.5.92`): compresor MD4 sin copia por bloque, palabras
  little-endian directas y rondas desenrolladas con vectores RFC 1320.
- **OPT-WEB-SSE-POLL** (`v0.5.93`): Home y Files usan
  `EventSource('/api/v1/events')` con actualización incremental, sin
  `setInterval(refreshStatus, 1000)` ni recarga automática de Files.
- **OPT-WATCH-INOTIFY** (`v0.5.94`): `WatchBackoff` adaptativo 2 s → 30 s y
  reset inmediato para `SharedFolders`/`BTWatchDir`, sin dependencias nuevas.
- **Medición final en `opi5`** (ARM64, `v0.5.94`, mismo código que `v0.5.95`,
  2027-01-01, seeding BitTorrent activo ~1,0 MB/s): CPU 1,12 s/5 s (0,50 s/5 s
  en reposo en la ronda anterior), VmRSS 23.648 kB (VmHWM 32.844 kB), 17 hilos
  (8 `lphant-bt`, 2 `lphant-engine`, 1 `futures-timer`, 1 `lphant-control-`,
  1 `lphant-ed2k`, 1 `lphant-ed2k-upl`, 1 `lphant-kad`, 1 `lphant-web`, 1
  `lphant-web-refr`), `MemoryCurrent` 239.214.592 B (anon 14.987.264 B; page
  cache de lectura de seeding 219.480.064 B), `read_bytes` 7.249.920 B/5 s y
  `Startup diag: shared cache exact=8 grace=1 miss=1 deferred=0; hashed 82 in
  109.4 us; bt restore 34.5 ms (1 torrent(s), state initializing=1, settled
  245.8 ms)` (el único miss/hash de 82 B fue `uploaded.stats` tras la prueba
  de subida).
- **`status`/MCP**: `HighID: True`, `Downloaded:206358904832` (BT),
  `Uploaded:191434752` (EDK 184.320 + BT 191.250.432), `Upload Speed:1039895
  B/s`, `Port mapping: NAT-PMP`, `Shared offered: 5`, `Kad shared: 5
  source(s), 29 keyword(s)`, `Disk free: 397.33 GB`, `Write limit:
  unlimited`; MCP `initialize`/`tools/list` (22 herramientas) y
  `lphant_status` OK.
- **Hashset eDonkey**: `HashSetRequest` contra el listener TCP `4662` para el
  ZIP de 143.010.883 B (`4548b7b3…d5bd06a`) devuelve 15 partes (258 B de
  payload) con MD4 raíz correcto; el EPUB de 4.673.817 B (`9326537c…2d116356`)
  devuelve una parte (count 0), ambos desde caché sin miss adicional.
- **Subida eDonkey**: `SetRequestFileID`/`StartUploadRequest`/`RequestParts`
  del bloque `0..184320` del EPUB devuelve `SendingPart` idéntico byte a byte,
  suma `Uploaded` EDK +184.320 y persiste `uploaded.stats` con debounce (~1 s)
  como `9326537c…2d116356 184320`.
- **Web/API**: `/metrics` 200 autenticado (38 líneas `lphant_*`),
  `/api/v1/status` 200 JSON (`version` `0.5.94`), SSE `/api/v1/events` 200 con
  evento `status` incremental `id: 1`; sin sesión `/metrics`, `/api/v1/status`
  y `/` redirigen 302 `/login` en IPv4 e IPv6; `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`) y
  backups podados a 2 por tipo. **623 tests** en verde; cola activa vacía.
- **Despliegue `v0.5.95`** (2027-01-01): release publicada en GitHub (commit
  `bfeb935`, CI verde `53207933901`, paquete SHA-256
  `e0be54eb7764d09815f32fa0af8c855eae8726600d22c2722c564f55e594ce93`) y
  desplegada en `opi5` (ARM64, binario SHA-256
  `1b8da37372371b0e5310fc190dfb0a6eae2bc5a6e130eb9bf91fc86d672cf7e5`,
  backups binario prev103/prev104 y config prev101/prev102, podados a 2):
  servicio activo, web 302 `/login` IPv4/IPv6, `/metrics` autenticado 200 (38
  líneas `lphant_*`), `/api/v1/status` 200 (`version` `0.5.95`, `shared: 5`,
  `bittorrent: 1`), `lphant_status` por MCP OK (`HighID: True`,
  `Uploaded:16023552`, `Shared offered: 5`, `Startup diag: shared cache
  exact=4 grace=1 miss=0 deferred=0; hashed 0 in 0 ns; bt restore 35.0 ms`),
  `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`); tras
  reiniciar CPU 1,38 s/5 s, VmRSS 22.264 kB, 17 hilos (8 `lphant-bt`),
  `MemoryCurrent` 70.926.336 B (anon 11.153.408 B) y `read_bytes` 57.995.264
  B.
