# G4 — Validación manual en red real

Fecha: 2026-12-18
Estado: **completada** (eDonkey, Kad y BitTorrent validados con red pública;
seeding comprobado localmente de forma determinista).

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
  las opciones de librqbit). El seeding desde una IP pública no se puede
  comprobar de forma fiable desde este entorno NAT; queda como validación
  manual de red (G4).

## Resultado

eDonkey (login/búsqueda real con paquetes comprimidos y tags compactos), Kad
(bootstrap, firewall, keyword y fuentes con wire real) y BitTorrent
(`.torrent`, magnet real y seeding local) quedan validados. Las correcciones
necesarias para ello están en `engine/` y cubiertas por tests unitarios
(`cargo test --workspace`). Los formatos capturados/saneados quedan fijados como
fixtures binarios en `engine/crates/ed2k/tests/fixtures/` y
`engine/crates/kad/tests/fixtures/` para evitar regresiones de wire.
