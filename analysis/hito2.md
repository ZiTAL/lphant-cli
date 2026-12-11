# Hito 2 — Kad 128-bit, BitTorrent (librqbit) y web en el motor

Fecha: 2026-12-11
Estado: **en curso**.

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
| CLI | solo core/ed2k | flags `--kad-port`, `--bt-port`, `--bt-dir`, `--web-port`, `--web-password`; comandos `kad ...`, `bt ...` y comandos de sesión |
| Web | páginas amuleweb eDonkey | + `/KadPage.asp`, `/BittorrentPage.asp` y estado Kad/BT en `/api/status` |
| Servicios | ninguno | `lphant-engine` arranca Kad/BT/web y los reenvía al daemon |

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

## Limitaciones conocidas

- Pausar un torrent **durante el chequeo inicial** en librqbit 9.1.0 deja el
  estado atascado en `initializing`; la fachada espera a que termine el
  chequeo antes de pausar (documentado en `BtSession::pause`).
- La búsqueda iterativa de fuentes ya está portada (`kad search`, cuatro
  rondas sobre los contactos más cercanos). Faltan la búsqueda por keyword,
  el firewall de Kad y el refresco periódico de buckets.
- Sin tests contra la red real (Kad/BT/trackers/DHT); los tests usan sockets
  locales y torrents sintéticos.
- `sources` aún no tiene un modelo de fuentes por fichero y responde
  "No sources found"; `shared` se deriva de las descargas completas y
  `memory` lee `VmRSS` de `/proc`.
- `status` no mide velocidades/instantáneas de sesión: muestra 0 en esas
  líneas y el progreso acumulado de la cola en `Downloaded`.
- T14 sigue bloqueada hasta tener tests diferenciales contra 3.51 y validar
  el ciclo de red completo (el CLI ya no tiene comandos sin implementar).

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

## Validación

- `cargo fmt --all` limpio.
- `cargo test --workspace`: **184 tests** (bittorrent 27, cli 30+1, core 18,
  ed2k 61, kad 33, web 13).
- Smoke manual: `lphant-engine --kad-port 0 --bt-port 0 --web-port 18081`
  responde en `/api/status`, `/KadPage.asp` y `/BittorrentPage.asp`; `bt add`
  con un `.torrent` sintético lista, pausa, reanuda y elimina.

## Siguiente

1. Portar la búsqueda iterativa de Kad y el firewall desde aMule.
2. Conectar los comandos de sesión del CLI al estado real (desbloquea T14).
3. Tests diferenciales contra el oráculo 3.51 y validación en red real.
