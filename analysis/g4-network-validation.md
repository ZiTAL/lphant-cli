# G4 — Validación manual en red real

Fecha: 2026-12-18
Estado: **parcial** (eDonkey y BitTorrent OK; Kad real bloqueado por
diferencias de wire).

Se ejecutó manualmente con `engine/target/release/lphant-engine` desde este
entorno con salida a Internet. No forma parte de CI. Los artefactos temporales
quedaron en `/tmp/opencode/g4` (fuera del repo).

## eDonkey — OK (login/búsqueda; límite de resultados observado)

Se descargó `server.met` actual de `upd.emule-security.org` (20 servidores) y
se probó `connect <índice>` contra varios servidores públicos:

- `eMule Sunrise` (`176.123.5.89:4725`): `Connected ... (ID Some(...))`.
- `emule-qt.org - eNode` (`176.125.242.230:5555`): conectado.
- `ed2k-rust` (`85.17.116.222:6082`): conectado.
- `!! Sharing-Devils No.4 !!` (`91.208.162.87:4232`): conectado.
- `Razorback 4` (`176.116.0.62:7555`): conectado.

`search lphantnonexistentxyz12345` respondió `no results` (login, `IDChange`,
`SearchRequest` y respuesta vacía funcionan contra servidor real).

Observación: búsquedas amplias (`test`, `emule`, `ubuntu iso`, etc.) hacen que
el servidor devuelva un recuento superior a `MAX_ITEMS = 10_000` y
`SearchResultItem::parse_all` responde `search: too many search results`.
No se validó una descarga eDonkey real en esta pasada.

## BitTorrent — OK (magnet real, descarga y seeding local)

- `.torrent` real de Ubuntu (`ubuntu-24.04.5.1-desktop-amd64.iso`, infohash
  `43519d14444904f6015e1a0d92018068fb0a49fa`): `bt add` → `live`,
  tracker real respondió y descargó ~9.7 MB (0.2%) en 6 s; `pause` y
  `remove /delete` limpiaron el estado.
- **Magnet real** con el mismo infohash + `tr=https://torrent.ubuntu.com/announce`:
  resolvió metadatos y quedó `live` con ~23 MB (0.4%) descargados en 15 s;
  `pause`/`remove /delete` OK.
- **Seeding**: prueba local determinista con tracker HTTP local y un peer
  BitTorrent mínimo en Python. Un proceso `lphant-engine` descargó 50 000 B de
  un torrent sintético hasta `100.0%` (`live`) y un segundo `lphant-engine`
  descargó desde el primero el mismo fichero, verificando coincidencia byte a
  byte. El seeding de un fichero ya completo *preexistente* al arrancar falla
  al añadirlo (`allow_overwrite = false`, `File exists`).

## Kad — BLOQUEADO por wire real distinto al modelo local

Se descargó `nodes.dat` actual de `upd.emule-security.org` (formato v2, 161
contactos Kad2). Los nodos públicos responden a sondas UDP, pero el parser
actual del motor espera el layout del modelo local y descarta las respuestas;
`kad bootstrap` deja `nodes: 0`.

Diferencias observadas entre el wire real y el modelo del crate:

| Mensaje | Wire real observado | Modelo actual |
|---|---|---|
| `KADEMLIA2_BOOTSTRAP_RES` (0x09) | `sender_id[16] + tcp_port:u16 + version:u8 + count:u16 + count*contacto[25]` (respuesta de 523 B con 20 contactos) | `sender_contact[25] + count:u16 + contactos[25]` |
| `KADEMLIA2_PONG` (0x61) | 4 bytes totales (`e4 61` + 2 B) | `sender_id[16]` |
| `KADEMLIA_FIREWALLED_RES` | opcode `0x58` + IP[4] (devuelve la IP pública observada, p. ej. `91.116.161.248`); responde a `0x50` y `0x53` | opcode `0x51` + payload de 4 B |
| `KADEMLIA2_REQ` (0x21) / búsquedas 0x33/0x34 | petición genérica `0x21` con tipo de request, tags/valores reales; las sondas `0x21 sender+target`, `0x33/0x34 sender+key` no obtuvieron respuesta | `FindNode`/`GetPeers`/`SearchKey` como opcodes directos y valores simplificados sin tag lists |

Conclusión: la validación real de Kad (bootstrap, firewall, búsqueda de fuentes
y keyword) requiere portar el wire real de `KADEMLIA2_REQ`, contactos,
respuestas y tag lists de eMule/aMule. G1/G2/G3 quedan validados solo con mocks
locales hasta entonces. No se modificó el código en esta pasada.
