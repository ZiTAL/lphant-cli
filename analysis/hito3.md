# Hito 3 — cierre automático T20–T25

Fecha: 2026-12-11
Estado: **completado** (rama `roadmap-completion`).

## Contexto

El bucle `scripts/roadmap-loop.sh` ejecutó una tarea atómica por iteración
hasta vaciar `NEXT.md` (T20–T25). Terminó en 7 iteraciones, con el árbol
limpio y `ROADMAP_DONE`.

## Tareas completadas

| Tarea | Resultado |
|---|---|
| T20 | El worker pide fuentes frescas (`GetSources`) entre reintentos vía el hilo del servidor; test de fuente nueva en el reintento. |
| T21 | `GetServerList`/`ServerList`, merge por `ip:port` y persistencia de `server.met`; test de deduplicado y relectura. |
| T22 | Tablas ASCII 3.51 para `files`, `servers` y `uploads`, con `SizeToString` y truncado equivalentes. |
| T23 | Diferencial de red: mock server local + oráculo 3.51; búsqueda byte a byte y login por tags normalizados. |
| T24 | `POST /control` autenticado y con allow-list; botones en Downloads/BitTorrent y reenvío al socket del daemon. |
| T25 | `SharedFile.priority` heredada de `Download.up_priority`; cola de subidas ordenada por prioridad (FIFO en empate). |

## Fase 1 de release

- Apagado acotado de los workers de transferencia (`Drop` cancela y espera
  como máximo 2 s; los rezagados se desacoplan).
- Velocidades reales de descarga/subida en `status`, tabla `files` y web.
- Versión del workspace `0.4.0`, `CHANGELOG.md`, job de CI para `engine/` y
  paquete `engine/dist/lphant-engine-YYYYMMDD.tar.gz`.

## Fase 2 de release

- Controles web en primer plano: `WebState.pending_commands` + bucle REPL con
  canal de stdin y drenaje cada 200 ms; en daemon se mantiene el reenvío
  directo al socket.
- Test web de cola en primer plano y test CLI de `take_web_commands`.

## G1 — Búsqueda por keyword de Kad

- `KADEMLIA2_SEARCH_KEY_REQ` (0x33) con wire exacto `sender | key` y
  round-trip de bytes; la respuesta reutiliza `KADEMLIA2_SEARCH_RES` (0x3B).
- `KadNode::search_key` y `KadService::lookup_keywords` convierten la
  búsqueda en iterativa (cuatro rondas) y filtran valores `KadKeyword`.
- `kad searchkey <key-hex>` muestra nombre, tamaño y hash de cada fichero
  publicado; test con dos nodos locales y test de render del CLI.

## G2 — Firewall UDP de Kad

- Mensajes `KADEMLIA_FIREWALLED_REQ` (0x50), `KADEMLIA_FIREWALLED2_REQ`
  (0x53) y `KADEMLIA_FIREWALLED_RES` (0x51), con round-trip de bytes.
- `KadNode` responde con la IP de origen; `KadService::probe_firewall` espera
  la respuesta y `kad firewall` muestra `UDP open` o timeout.
- Test entre dos nodos locales.

## G3 — LowID y callback

- Límite `LOW_ID_LIMIT` (0x01000000) y `LowIdRetryHelper` fiel a Lphant 1.01:
  un LowID tras un HighID se rechaza hasta tres veces antes de aceptarlo.
- `IdChange::is_high_id`/`is_low_id`, `Ed2kStatus.high_id` corregido y
  reintento de conexión en el bucle del servicio.
- `CallBackRequest` (0x1C) y `CallBackRequested` (0x35) con round-trip de
  bytes, `Connection::request_callback` y `Ed2kService::request_callback`.
- Tests con servidor mock: callback, LowID en el límite y reintento tras un
  HighID previo.

## Validación

- `cargo fmt --all --check`: limpio.
- `cargo test --workspace`: **269 tests** (bittorrent 34, cli 51+1, core 18,
  ed2k 112, kad 34, web 19).
- `tests/differential.sh`: status, ayuda, setpass, `.part.met`, mensajes
  vacíos, login y búsqueda de red.
- `tests/all.sh`: ok (smoke, lifecycle, web, differential).
- `cargo build --release --workspace`: ok.

## Informe del bucle

`roadmap-loop-report.md` (ignorado por git) resume commits, HEAD y tareas
pendientes. El log completo está en `roadmap-loop.log`.

## G5 — Retirada de Mono

- Ejecutada en 0.5.0 por decisión de producto: retirados host Mono/C#, CLI
  `rust/`, `build.sh`/`run.sh`, empaquetado Mono y tests/CI dependientes.
- `tests/all.sh` valida `engine/` sin Mono; `reference/`, `decompiled/` y
  `analysis/` quedan como documentación histórica.

## G4 — Validación en red real

- Ejecutada el 2026-12-18 (ver `../analysis/g4-network-validation.md`).
- eDonkey: login/búsqueda pública con paquetes comprimidos `OP_PACKEDPROT`
  (zlib), tags compactos y recorte seguro de resultados; descarga pública real
  de `[Gutenberg 14474] The Chemical History of a Candle` (231169 bytes, MD4
  verificado, EPUB/ZIP válido) desde un par eDonkey real. La prueba destapó y
  corrigió el handshake cliente-cliente (`Hello`/`SetRequestFileID` 0x4F),
  el orden real de `RequestParts` (tres inicios y tres finales), el soporte de
  `CompressedPart` (zlib `C5 0x40`) y la persistencia directa del
  `.part.met` sin duplicar `002.part`.
- Kad: wire real aMule/eMule Kad2 portado (contactos, bootstrap, ping/pong,
  `KADEMLIA2_REQ/RES`, firewall 0x58, tag lists, zlib 0xE5); bootstrap,
  firewall, keyword y fuentes validados contra nodos públicos.
- BitTorrent: `.torrent` y magnet reales, descarga y seeding local; fichero
  existente ya completo verificado y compartido al añadirlo. El *inbound*
  público quedó validado con port-forward TCP `51500:51502` en el ASUS
  `192.168.2.1` → `10.8.0.6`: `check-host.net` conectó desde Alemania, Irán y
  Polonia, y un peer externo en `vf2` descargó las 15 piezas del EPUB de
  dominio público por `91.116.161.248:51500` con SHA-256 correcto.
- `0.5.4`: T26 (subida eDonkey con handshake real), T27 (`status`
  desconectado) y T28 (`peer_connect_timeout` en workers) integrados.
- Regresión real sobre `0.5.6` (2026-12-18): eDonkey (EPUB de 231169 B al
  100%), Kad (bootstrap/firewall, `kad searchkey` con 100 resultados y
  `kad search` con 4 fuentes) y BitTorrent (seeding 100%, 3 nodos externos de
  `check-host.net` y peer `vf2` con 15/15 piezas y 297 paquetes capturados).
  Destapó y corrigió el fallback de `lookup_keywords` para saltar contactos
  Kad inalcanzables (publicado en `0.5.7`), con test de regresión.

## Pendiente (gated)

- Ninguna tarea de implementación o validación pendiente; no quedan bloqueos
  de red abiertos.

Estas tareas no las intenta el bucle: dependen de referencia externa
(aMule/eMule), red real o una decisión de producto.
