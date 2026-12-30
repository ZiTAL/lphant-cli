# Estudio aMule y Transmission — ideas para lphant-cli

Fecha: 2026-12-30
Estado: propuesta 1 (port forwarding NAT-PMP/UPnP IGD) implementada en
`v0.5.52` (`crates/portmap`); en `v0.5.53` se implementan además la
publicación de compartidos en eDonkey/Kad (`OP_OFFERFILES` + Kad sources y
keywords) y el IP filter/blocklist (`crates/ipfilter`); el resto queda como
backlog.

Referencias locales (solo lectura, fuera del repo):
- `/home/projects/amule` — `amule-org/amule`, commit `37d2a9199` (2026-12-30), GPLv2+.
- `/home/projects/transmission` — `transmission/transmission`, commit `f2eae34df`
  (2026-12-26), GPLv2/GPLv3 (dual).

Objetivo: detectar funciones/ideas que aporten valor a lphant-cli sin copiar
código (reimplementación independiente, compatible con GPL-3.0-or-later).

## Hallazgos principales

### 1. Port forwarding UPnP / NAT-PMP / PCP (alta prioridad)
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

### 2. IP filter / blocklist (alta prioridad)
- **lphant**: `IPFilterEnabled` existe en config pero no hay implementación.
- **aMule**: `src/IPFilter.{h,cpp}` carga `ipfilter.dat`, soporta rangos
  IPv4/IPv6, recarga y lista `ipfilter_static.dat`.
- **Transmission**: `libtransmission/blocklist.{h,cc}` soporta varias listas
  habilitadas/deshabilitadas, actualización de lista primaria, cache binaria
  de rangos y notificación de cambios.
- **Propuesta lphant**: parser de rangos IPv4/IPv6 + recarga en caliente +
  bloqueo previo a conectar en eDonkey y BitTorrent, con estado en Status/MCP.

### 3. Web API REST/JSON + eventos SSE + métricas (alta prioridad)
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

### 4. Scheduler de límites alternativos (media)
- **Transmission**: `libtransmission/session-alt-speeds.{h,cc}` tiene
  límites alternativos + scheduler horario por días de la semana.
- **aMule**: `DownloadBandwidthThrottler`/`UploadBandwidthThrottler`.
- **Propuesta lphant**: ventana horaria opcional para `MaxDownloadRate`/
  `MaxUploadRate` alternativo (p. ej. noche ilimitado, día limitado).

### 5. Watchdir de torrents (media)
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

## Propuesta priorizada

1. **Port forwarding (NAT-PMP + UPnP IGD)** y estado en Status/MCP — mejora
   real de conectividad (`HighID`, seeding BT entrante).
2. **IPFilter** (rangos IPv4/IPv6, recarga caliente) aplicando
   `IPFilterEnabled`.
3. **Web API v1 JSON + SSE** y descarga `Range` de shared files.
4. **Scheduler de límites** y **watchdir** de torrents.

Cada mejora se implementaría con tests unitarios/mock (SSDP/HTTP/NAT-PMP/UDP,
parser de blocklist, endpoints API) y release/deploy en `opi5`.
