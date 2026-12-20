# Hito 2 — Kad 128-bit, BitTorrent (librqbit) y web en el motor

Fecha: 2026-12-11 (actualizado 2026-12-20)
Estado: **completado** — integrado en `lphant-engine` `0.5.7`, con validación
real G4 y sin runtime Mono.

## Decisiones

- **Licencia del binario combinado: GPL-3.0-or-later**. Lphant es
  GPL-2.0-or-later, aMule GPL-2.0-or-later y librqbit Apache-2.0; el salto a
  GPLv3 es válido y Apache-2.0 es compatible con GPLv3. Queda registrado en
  `engine/LICENSE` y `engine/NOTICE`.
- **Kad se porta a Rust** siguiendo `aMule/src/kademlia` (`CUInt128`,
  `CRoutingZone`/`CRoutingBin`, `CContact`, `CKadPacket`), **sin FFI C++**.
- **BitTorrent se delega en `librqbit`** mediante una fachada bloqueante;
  nuestro `bencode`/`.torrent`/tracker/peer siguen como modelo y tests.

## Cambios

| Área | Antes | Ahora |
|---|---|---|
| `NodeId` Kad | 160 bits (modelo genérico) | **128 bits** (Kad2 eDonkey/eMule) |
| Nodo Kad | sin bucle UDP | `KadService`: hilo receptor, bootstrap, ping, find_node, get_peers, publish/store |
| BitTorrent | esqueleto propio | `BtSession` sobre librqbit: add/list/pause/resume/remove |
| CLI | solo core/ed2k | flags `--kad-port`, `--bt-port`, `--bt-dir`, `--web-port`, `--web-password`, `--ed2k-server`; comandos `kad ...`, `bt ...` y comandos de sesión |
| Web | páginas amuleweb eDonkey | + `/KadPage.asp`, `/BittorrentPage.asp` y estado Kad/BT en `/api/status` |
| Servicios | ninguno | `lphant-engine` arranca Kad/BT/web/eDonkey y los reenvía al daemon |

## Detalles de integración

- `Session::start_services` enciende Kad si `--kad-port` o si el
  `config.xml` trae `KadID`/`AutoReconnectKad`; BitTorrent si `--bt-port`,
  `--bt-dir` o `BitTorrentEnabled=true`; web si `--web-port` o
  `WebInterfaceEnabled=true` + `WebInterfacePort`.
- El `KadID` del `config.xml` (base64, 16 bytes) se usa como ID local; si
  falta se deriva con MD4 de host+pid+tiempo.
- La web comparte `Arc<RwLock<WebState>>`: el CLI refresca la instantánea tras
  cada comando y un hilo actualiza Kad/BitTorrent cada segundo.
- `librqbit` necesita un runtime Tokio; `BtSession` lo posee y expone una API
  bloqueante para que el resto del motor siga siendo síncrono.
- El servicio eDonkey (`--ed2k-server`) mantiene login, `IDChange`,
  `ServerIdent`, búsquedas y reconexión en un hilo propio; `connect`,
  `search` y `status` lo usan cuando está activo.

## Limitaciones y evolución posterior

- Pausar un torrent **durante el chequeo inicial** en librqbit 9.1.0 deja el
  estado atascado en `initializing`; la fachada espera a que termine el
  chequeo antes de pausar (documentado en `BtSession::pause`).
- Kad completó después la búsqueda por keyword (`KADEMLIA2_SEARCH_KEY_REQ`,
  `kad searchkey`), el firewall UDP (`kad firewall`), el wire real
  aMule/eMule y el fallback de contactos inalcanzables; el detalle está en
  `analysis/hito3.md` y `CHANGELOG.md`.
- La validación real G4 (2026-12-18, regresada sobre `0.5.6` con el arreglo
  Kad de `0.5.7`) cubrió eDonkey, Kad y BitTorrent contra red pública; los
  tests de CI siguen usando sockets locales y torrents sintéticos.
- La web está completa: amuleweb, login por sesión, búsqueda eDonkey/Kad,
  configuración, subidas, `/control` y `/api/status`; las conexiones se atienden
  de forma concurrente y el estado se refresca periódicamente en primer plano y
  daemon.
- `status`, `files`, web y `/api/status` muestran velocidades reales de
  descarga/subida y métricas BitTorrent reales (T29); `shared`, `threads` y
  `memory` operan sobre el estado real del motor.
- T14/G5 (retirada de Mono) se completó en `0.5.0`; el host Mono/C# ya no
  forma parte del producto.

## T15 — comandos de sesión

- `setconfig` respeta el tipo de la propiedad, infiere el tipo de claves
  nuevas y persiste `config.xml`.
- `setpass` guarda `RemotePassword` como MD5 en mayúsculas (igual que
  `CKernel.HashToString`) y actualiza el login web en caliente.
- `priority` (servers/files/shared), `stop`/`resume`/`cancel`,
  `fileinfo`/`filenames`/`filecomments`, `shared`/`threads`/`memory`,
  `displaysearch` y `addlink` ya operan sobre la cola real.
- El estado `Stopped`/prioridades se persiste en `.part.met` con los tags
  `State`, `Priority` y `UploadPriority`.

## T16 — búsqueda iterativa de Kad

- `KadService::lookup_sources` hace cuatro rondas sobre los contactos más
  cercanos y el CLI expone `kad search <hash>`.
- Test con dos nodos locales: uno publica una fuente y el otro la encuentra.

## T17 — diferencial contra el oráculo 3.51

`tests/differential.sh` (integrado en `tests/all.sh`) compara:

- las 8 líneas de cabecera de `status`;
- que todas las líneas de ayuda de 3.51 existan en el CLI Rust;
- el hash MD5 de `setpass secret` en `config.xml`;
- `001.part.met` byte a byte (ignorando solo la fecha), incluidos
  `Priority`, `UploadPriority`, `State`, `Transfered`, `LastSeenComplete` y
  los gaps;
- los mensajes de cola vacía (`files`, `uploads`, `shared`).

## T18 — servicio eDonkey en segundo plano

- `Ed2kService`: conexión persistente en su propio hilo con login,
  `IDChange`, `ServerIdent`, búsquedas, comandos y reconexión con backoff.
- `--ed2k-server IP:PORT` lo arranca; `AutoReconnect=True` usa el primer
  servidor de `server.met`.
- `GetSources`/`FoundSources` con caché por hash: `sources <n>` consulta al
  servidor y muestra IP/puerto.
- Descargas en segundo plano: `addlink` (y `download` con servicio activo)
  lanzan un worker por fichero que conecta a las fuentes, escribe el `.part`
  con `PartFileStore` y publica `TransferEvent` (progreso/completado/error).
  El CLI drena esos eventos en cada comando y actualiza gaps/estado.
- Subidas compartidas: el servicio abre un listener TCP (`TCPPort`), hace el
  handshake `Hello`/`HelloAnswer`, registra los ficheros completados y sirve
  `RequestParts` leyendo del `.part` en disco con slots y créditos.
- Ciclo de vida: cada transferencia registra un flag de cancelación; `stop`
  lo activa, `resume` relanza el worker y `cancel` cancela y elimina. Los
  reintentos dependen de la prioridad (High 2, VeryHigh 3, Auto 2) y hay
  backoff configurable. `fileinfo` muestra `Transfer : running|idle`.
- T20/T25 completaron el refresco de fuentes contra el servidor entre
  reintentos (`GetSources`) y la prioridad de subida con orden de slots
  (`UploadQueue`).

## Validación

- `cargo fmt --all` limpio.
- `cargo test --workspace`: **200 tests** (bittorrent 27, cli 35+1, core 18,
  ed2k 70, kad 36, web 13).
- `tests/differential.sh`: ok.
- `tests/all.sh`: ok.
- Smoke manual: `lphant-engine --kad-port 0 --bt-port 0 --web-port 18081`
  responde en `/api/status`, `/KadPage.asp` y `/BittorrentPage.asp`; `bt add`
  con un `.torrent` sintético lista, pausa, reanuda y elimina.

## Estado de las líneas anteriores

Las tres líneas siguientes quedaron completadas: refresco de fuentes/prioridad
en T20/T25, Kad keyword/firewall en G1/G2, y diferenciales de red más retirada
de Mono en G5/`0.5.0`. El estado vigente está en `engine/README.md`,
`ROADMAP.md` y `CHANGELOG.md`.
