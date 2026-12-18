# G4 — Validación manual en red real

Fecha: 2026-12-18
Estado: **completada** (eDonkey, Kad y BitTorrent validados con red pública;
descarga pública real de un EPUB de Project Gutenberg y seeding BitTorrent
entrante público con port-forward TCP verificados).

Se ejecutó manualmente con `engine/target/release/lphant-engine` desde este
entorno con salida a Internet. No forma parte de CI. Los artefactos temporales
quedaron en `/tmp/opencode/g4` (fuera del repo).

## eDonkey — OK

Se descargó `server.met` actual de `upd.emule-security.org` (20 servidores) y
se conectó con éxito a varios servidores públicos (`eMule Sunrise`,
`emule-qt.org - eNode`, `ed2k-rust`, `!! Sharing-Devils No.4 !!`,
`Razorback 4`): login, `IDChange` y `ServerIdent` correctos.

- Búsqueda con términos raros: `no results` (respuesta vacía correcta).
- Búsqueda amplia (`search test`): el servidor respondió con paquetes
  `OP_PACKEDPROT` (0xD4) comprimidos con zlib y decenas de resultados; se
  añadió descompresión transparente en `Packet::read` y soporte de tags
  compactos (bit alto + id) y tipos nuevos (`UINT64`, `BSOB`, `STR1..16`).
  La búsqueda devuelve resultados reales; si el recuento anunciado supera el
  límite de 10 000, se devuelve el prefijo seguro parseado en vez de fallar.
- Ver `engine/crates/ed2k/src/packet.rs`, `tags.rs`, `server.rs`.

### Descarga pública real — OK

Se descargó un fichero pequeño y de dominio público desde un par real de la
red eDonkey:

- Servidor público: `146.19.248.158:4325` (entrada de `server.met`), arrancado
  con `--ed2k-server`; búsqueda real `search gutenberg` y descarga en segundo
  plano con `--download-dir /tmp/opencode/g4/ed2k-dl-service`.
- Fichero: `[Gutenberg 14474] _ The Chemical History of a Candle - Faraday,
  Michael.epub` — **231169 bytes**, hash eDonkey
  `4152056EB61A3333D54AEB51BC442B8D`.
- La descarga pasó de `0%` (`running`) a `100%` (`Complete`, `Transfer: idle`)
  en ~0,5 s; el par público observado fue `146.70.65.229:36845` (origen
  publicado en los resultados de búsqueda; también se comprobó la misma
  transferencia con el par directamente).
- Artefacto: `/tmp/opencode/g4/ed2k-dl-service/001.part` + `001.part.met`;
  el `.part` empieza por `PK\x03\x04` (EPUB/ZIP válido, `mimetype =
  application/epub+zip`) y su SHA-256 es
  `13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e`.
  No se versiona el EPUB en el repo.

Esta prueba real destapó y corrigió varios huecos del cliente eDonkey que no
cubrían los mocks iniciales:

- handshake cliente-cliente `Hello`/`HelloAnswer` y `SetRequestFileID` (0x4F,
  no 0x58) antes de entrar en la cola de subida;
- `RequestParts` con el layout legacy real: hash + tres `start` y luego tres
  `end` (antes iban intercalados);
- soporte de `CompressedPart` (eMule `0xC5 0x40`) con fragmentos de un flujo
  zlib y escritura de los bytes descomprimidos;
- detección de `QueueRanking` (`peer queued at position N`) para fallar rápido
  ante pares ocupados y, en modo directo con `--download-dir`, escritura del
  `.part.met` junto al `.part` ya creado para no duplicar el fichero como
  `002.part` vacío.
- endurecimiento posterior (0.5.3): timeout TCP acotado para conexiones a
  peers/servidores y fallback en modo directo consultando `GetSources` (con
  plazo corto) para reintentar fuentes alternativas ante fuentes muertas o
  pares en cola, reutilizando el mismo `.part`.
- endurecimiento 0.5.4: subida compatible con `SetRequestFileID`/`FileStatus`/
  `FileRequestAnswerNoFile`, `status` desconectado sin servidor antiguo y
  `peer_connect_timeout` configurable en los workers de `--ed2k-server`.

Tests nuevos/fijados: `block_request_uses_three_starts_then_three_ends`,
`downloads_one_chunk_from_compressed_parts`, mocks de descarga con el
handshake real, timeouts de conexión, fallback directo y subida con handshake
real (112 tests en `lphant-ed2k`, 268 en total).

## Kad — OK

Se descargó `nodes.dat` v2 actual (161 contactos Kad2) y se validó:

- `kad bootstrap` contra nodos públicos: tabla con decenas de contactos
  (p. ej. 35–60 nodos), incluyendo respuestas comprimidas `0xE5`.
- `kad firewall`: respuesta real `KADEMLIA_FIREWALLED_RES` (0x58) con IP
  pública `91.116.161.248`; el CLI muestra `UDP firewall open`.
- `kad searchkey` con el hash de keyword `ubuntu` (MD4 en orden de wire):
  encontró 5 ficheros reales (nombres, tamaños y hashes) mediante búsqueda
  iterativa `KADEMLIA2_REQ` y peticiones `KADEMLIA2_SEARCH_KEY_REQ` (0x33).
- `kad search` con un hash de fichero real de esos resultados: encontró 7
  fuentes reales mediante `KADEMLIA2_SEARCH_SOURCE_REQ` (0x34) y
  `KADEMLIA2_SEARCH_RES` (0x3B) con tag lists.
- Se portó el wire real aMule/eMule Kad2: contactos de 25 B, bootstrap
  real, `PING`/`PONG` reales (2 B de puerto), `KADEMLIA2_REQ`/`RES`,
  `FIREWALLED_RES` 0x58, descompresión zlib `0xE5` y codec de tags Kad.

## BitTorrent — OK

- `.torrent` real de Ubuntu (`ubuntu-24.04.5.1-desktop-amd64.iso`, infohash
  `43519d14444904f6015e1a0d92018068fb0a49fa`): `bt add` → `live`,
  tracker real respondió y descargó ~9.7 MB (0.2%) en 6 s; `pause` y
  `remove /delete` limpiaron el estado.
- **Magnet real** con el mismo infohash + tracker de Ubuntu: resolvió
  metadatos y quedó `live` con ~23 MB (0.4%) descargados en 15 s;
  `pause`/`remove /delete` OK.
- **Seeding**: prueba local determinista con tracker HTTP local y un peer
  BitTorrent mínimo en Python. Un `lphant-engine` descargó 50 000 B hasta
  `100.0%` (`live`) y un segundo `lphant-engine` descargó desde el primero la
  copia exacta byte a byte. También se validó que `bt add` acepte un fichero
  ya completo y lo verifique hasta `100.0%` para seeding (`overwrite=true` en
  las opciones de librqbit).
- **Seeding entrante público — OK (port-forward TCP 51500)**:
  - En una primera sonda con `--bt-port 6881` detrás de NAT/VPN, la prueba
    externa de `check-host.net` (petición `60bf44cak761`, Bulgaria/Suiza/
    Indonesia) contra `91.116.161.248:6881` devolvió `Connection timed out`
    en los tres; por eso se documentó el requisito de port-forward.
  - Se abrió en el router ASUS `192.168.2.1` el reenvío TCP/UDP
    `51500:51502` hacia `10.8.0.6` (`tun0`), con salida pública
    `91.116.161.248`. Se arrancó
    `lphant-engine --bt-port 51500 --bt-dir /tmp/opencode/g4/bt-public-seed`
    y `ss -ltnp` confirmó `0.0.0.0:51500` (`lphant-engine`).
  - Se sembró un `.torrent` directo (sin tracker) con el EPUB público
    `lphant-g4-public-domain.epub`: **231169 bytes**, SHA-256
    `13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e`,
    infohash `e1b035c2ff5eebf01e4e55b8c4b9cd7f8f48fb5e`, 15 piezas de 16 KiB.
    `bt add` mostró `live 100.0% 231169/231169`.
  - Verificación del puerto desde Internet: `check-host.net`, petición
    `60c2ef36k373`, contra `91.116.161.248:51500` desde tres nodos externos:
    Alemania `0.217 s`, Irán `0.236 s`, Polonia `0.208 s` (todos conectados).
  - Prueba real de datos: desde `ssh zital@vf2` (`192.168.2.30`, host distinto
    en la LAN del router) se ejecutó un peer BitTorrent Python contra
    `91.116.161.248:51500`. El handshake fue correcto, recibió `unchoke`, las
    **15/15 piezas** pasaron SHA-1 y terminó con
    `REMOTE_DOWNLOAD_OK size=231169 pieces=15
    sha256=13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e`.
    La captura `tcpdump` registró la conexión entrante
    `192.168.2.30.44612 > 10.8.0.6.51500` (SYN, handshake BitTorrent de 68 B
    y 107 paquetes entrantes). Como `vf2` está en la LAN del ASUS, la
    transferencia de datos usó NAT loopback; el alcance WAN quedó acreditado
    por los nodos externos de `check-host.net`.

## Regresión real v0.5.6 — OK

Repetición de humo el 2026-12-18 con `lphant-engine 0.5.6` y el arreglo Kad
posterior descrito abajo (publicado en `0.5.7`); artefactos en
`/tmp/opencode/g4/regression-056`.

- **eDonkey**: conexión a `146.19.248.158:4325`, `search gutenberg` y descarga
  del mismo EPUB de `[Gutenberg 14474]` (índice 44, 231169 B). Terminó
  `Complete`, `PercentCompleted : 100`, hash eDonkey
  `4152056EB61A3333D54AEB51BC442B8D`; `001.part` de 231169 B con cabecera
  `PK\x03\x04` y SHA-256
  `13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e`.
- **Kad**: bootstrap con 7 contactos de `nodes.dat` (tabla de 42–69 nodos),
  `kad firewall` → `UDP firewall open, external ip 91.116.161.248`. Tras
  corregir el fallback, `kad searchkey 2a85d7a56b404d264a2a682dd1b68fa8`
  (MD4 de `ubuntu` en orden de wire) devolvió 100 resultados reales y
  `kad search 7ed697181b94e5f60762d4aaf492a68c` encontró 4 fuentes reales.
  - **Corrección detectada por la regresión**: `lookup_values` limitaba la
    segunda fase a los 8 contactos más cercanos y no avanzaba a los siguientes
    si esos nodos no respondían. Ahora selecciona lotes de 8 contactos no
    consultados recorriendo hasta 64 contactos cercanos. Test:
    `iterative_keyword_lookup_falls_back_past_unresponsive_closest_nodes`.
- **BitTorrent entrante público**: `--bt-port 51500` con el EPUB de dominio
  público (`231169 B`, infohash `e1b035c2ff5eebf01e4e55b8c4b9cd7f8f48fb5e`,
  15 piezas de 16 KiB) mostró `live 100.0% 231169/231169` y
  `uploaded=231169` tras la transferencia.
  - `check-host.net` petición `60c6684ek5f2` contra
    `91.116.161.248:51500`: Austria `0.082 s`, Eslovenia `0.077 s`, Vietnam
    `0.262 s` (todos conectados).
  - Peer remoto en `vf2`: `REMOTE_DOWNLOAD_OK size=231169 pieces=15
    sha256=13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e`.
  - `tcpdump` capturó **297 paquetes**, con SYN entrante
    `192.168.2.30.42082 > 10.8.0.6.51500` y handshake BitTorrent de 68 B.
  - Artefactos: `/tmp/opencode/g4/regression-056/bt-inbound.pcap`,
    `remote_peer.log`, `checkhost_results.json`.

## Resultado

eDonkey (login/búsqueda real con paquetes comprimidos y tags compactos, más
descarga pública real de un EPUB de Project Gutenberg con verificación MD4 y
zlib), Kad (bootstrap, firewall, keyword y fuentes con wire real) y BitTorrent
(`.torrent`, magnet real, seeding local determinista y seeding entrante
público con port-forward TCP `51500` verificado desde nodos externos y un peer
`vf2`) quedan validados. Las correcciones necesarias están en `engine/` y
cubiertas por tests (`cargo test --workspace`, 268 tests; `./tests/all.sh`
OK). La regresión real del 2026-12-18 sobre `0.5.6` revalidó los tres
protocolos y corrigió el fallback de `lookup_keywords` en Kad. Los formatos
capturados/saneados quedan fijados como fixtures binarios
en `engine/crates/ed2k/tests/fixtures/` y `engine/crates/kad/tests/fixtures/`
para evitar regresiones de wire.
