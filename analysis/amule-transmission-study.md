# Estudio aMule y Transmission — ideas para lphant-cli

Fecha: 2026-12-30 (actualizado en la verificación final: 2027-01-01)
Estado: **propuestas 1–4, extras seleccionados y optimizaciones OPT-*
completados**; no queda trabajo obligatorio del roadmap y la cola activa de
`NEXT.md` está vacía.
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
