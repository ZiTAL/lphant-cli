# Hito 1 — Base Rust: `core` + `ed2k`

Fecha: 2026-12-10 (actualizado 2026-12-20)
Estado: **completado** — cubierto por `engine/` (R3) y validado en red real;
el host Mono/C# fue retirado en `0.5.0` y la versión actual es `0.5.7`.

## Objetivo

Arrancar el motor Rust (R3) sin Mono, usando como spec el fuente GPL de
Lphant 1.01 y como oráculo el kernel 3.51 verificado.

## Referencia nueva: Lphant 1.01 (GPLv2)

`reference/lphant-1.01/` contiene el fuente C# **sin ofuscar** de Lphant 1.01
(la última versión GPL). Es el motor **solo eDonkey/eMule**: no tiene Kad,
BitTorrent ni web (eso llegó en 3.x). Aporta nombres y algoritmos reales:

Además, `reference/lphant-1.09/` es la decompilación con ILSpy de la 1.09
(2005, **sin ofuscar**): incluye `CTelnetSession` (CLI), `CWebServer`/
`CWebServerSession` (web + plantillas) y el núcleo `CClient`/`CFile`/`CHash`.
Es la referencia nombrada más cercana a 3.51. Ver
`analysis/lphant-1.09-mapping.md`.

| 1.01 | 3.51 |
|---|---|
| `CKernel` (`Kernel.cs`) | `l7` |
| `CInterfaceGateway` (`InterfaceGateway.cs`) | `ff` |
| `Config` (`Classes/Config.cs`) | `ah` |
| `Constants` (`Types/Types.cs`) | `d0` |
| `MD4` (`eDonkey/Hash.cs`) | `dy` |
| `Protocol` (`eDonkey/Protocol.cs`) | constantes del kernel |

## Workspace Rust

```
engine/
  Cargo.toml                 workspace
  crates/core/               lphant-core
    src/md4.rs               MD4 RFC 1320
    src/ed2k.rs              hashing ed2k (partes y crumbs)
  crates/ed2k/               lphant-ed2k
    src/protocol.rs          constantes eDonkey/eMule
```

## Implementado y validado

- **MD4** completo (incremental y one-shot) con los 7 vectores de RFC 1320.
- **Hashing ed2k** idéntico a `CHash` de 1.01:
  - `PART_SIZE = 9.728.000`, `CRUMB_SIZE = 486.400`, `BLOCK_SIZE = 184.320`.
  - `hash`, `hash_file` (streaming), `hash_chunk`, `hash_from_chunks`,
    `hash_crumbs`, `chunk_count`, `crumb_count`.
- **Protocolo**: `ProtocolType`, `ServerCommand`, `ClientCommand`,
  `ClientCommandExt`, `FileTag`, `PartMet`, versiones y límites.
- **Codec de tags/parámetros** (`DonkeyHeader`, `TagId`, `TagValue`, `Tag`)
  portado de `CParameterReader`/`ParameterWriter`: ids numéricos y con nombre,
  tipos 1–9 (hash, string, u32, f32, bool, bool array, blob, u16, u8), con
  round-trip y vector de bytes para el tag `u32`.
- **`.part.met` eMule** (`PartFile`): magic `0xE0`, fecha, hash del fichero,
  hashes de chunks y tags. Validado con un `.met` **real** generado por el
  kernel 3.51 (`001.part.met`, 123 bytes) además de round-trip sintético.
- **`config.xml`** (`Config`, `Property`, `Value`): lectura/escritura de
  `lphantKernel/properties/property` con los tipos `bool`, `int`, `uint`,
  `short`, `ushort`, `float`, `string`, `enum` y `string[]`, entidades XML y
  `quick-xml`. Validado con el `config.xml` real de 3.51 (55 propiedades).
- **CLI parser** (`lphant-cli-engine`): gramática de `CTelnetSession` 1.09
  (`exit/help/status/files/servers/uploads/setpass/setconfig/search/download/
  priority/stop/resume/...`), con `ed2k://...` enviado solo (sin `addlink`),
  `FilesFilter`, `displaysearch`, `priority` y errores tipados. El binario
  `lphant-engine` conecta todos esos comandos con los servicios reales del
  motor (ver `analysis/hito2.md` y `engine/README.md`).
- **Protocolo TCP (M2)**: `Packet` (framing `length = command + payload`),
  `LoginRequest`, `ServerIdent`, `IdChange`, `ServerMessage`, `ServerList`,
  `SearchRequest`/`SearchResultItem`, `ClientHello`/`HelloInfo`,
  `ServerConnection` y `server.met` (validado con el fichero real de 1.09:
  118 servidores). Tests con servidor mock en localhost.
- **Descargas (M3)**: `GapList` (rangos faltantes), `PartFileStore`
  (`.part` posicional) y `Download` (estado de chunks y progreso).
- **Transferencia de bloques (M3)**: `FileRequest`, `FileState`,
  `RequestParts`, `SendingPart` y bitfield de chunks. Test con mock peer:
  petición → estado → bloque → escritura en `.part` → descarga completa.
- **`.met` de descarga**: gaps como tags `GapStart`/`GapEnd` (3.51 style),
  round-trip `.met`, verificación MD4 por chunk y `DownloadQueue`
  (añadir/buscar/quitar y progreso total).
- **Multi-chunk y fuentes**: `HashSetRequest`/`HashSetResponse` con
  verificación del hashset, descarga de un fichero de 2 chunks contra un
  mock peer, parser de `FoundSources` y paquete UDP de reask (`0xC5 0x90`).
- **CLI local y de red (M6)**: `Session` carga `config.xml` y `server.met`; el
  binario `lphant-engine` responde a `help`, `status`, `config`, `servers`,
  `connect` (login + IDChange), `search` (resultados parseados), `download`
  (peer + bloques + verificación) y `files` (cola). Tests de
  `connect`+`search` y `download` con mock server/peer.
- **Subidas (M4, modelo)**: `UploadQueue` (slots, deduplicado, grants) y
  `CreditLedger` (balance/ratio).
- **Web (M5)**: `lphant-web` sirve `/`, `/status`, `/downloads`, `/servers`,
  `/api/status`, `/uploads` y `/config`; login con password + cookie,
  `logout` y `addlink` POST. Tests de login/302, acceso autenticado y addlink.
- **Kad (M7, modelo)**: `NodeId`, distancia XOR, índice de bucket y routing
  table con `closest(k)`.
- **BitTorrent (M8, modelo)**: bencode y metadatos `.torrent`
  (single/multi-file, piece length y hashes).
- **Empaquetado (M9)**: `cargo build --release --workspace`,
  `engine/scripts/package.sh` y CI con fmt/clippy/tests/release.
- Vectores de hash generados **independientemente** con
  `openssl dgst -md4 -provider legacy` y contrastados con la implementación
  C# de 1.01.

```
cargo test
# bittorrent: 25 passed
# cli:        18 passed (17 unit + 1 daemon integration)
# core:       16 passed
# ed2k:       60 passed
# kad:        29 passed
# web:        12 passed   (160 en total)
```

## Autoloop T1–T13

El bucle autónomo completó T1–T13:

- T1 `.part.met` eDonkeyOld.
- T2/T3 web: downloads con formulario, config POST y uploads.
- T4/T5 protocolo de subida y `SendingPart` con créditos.
- T6 CLI `uploads` + daemon con PID/socket.
- T7 persistencia de la cola de descargas.
- T8 reask UDP real sobre `UdpSocket`.
- T9/T10 Kad: mensajes, bootstrap, GET_PEERS/PUBLISH/STORE.
- T11 tracker HTTP de BitTorrent.
- T12 peer wire + piece manager con SHA-1.
- T13 paridad de plantillas amuleweb.

T14 (retirada de Mono) se completó en `0.5.0` por decisión explícita de
producto: todos los comandos del CLI (`setconfig`, `setpass`, `priority`,
`stop/resume`, `sources`, `fileinfo`, `addlink`, etc.) y la integración de
Kad/BitTorrent/web ya operan sobre `lphant-engine`.

## Estado posterior

Las tareas de este hito quedaron cerradas: `.part.met` eDonkeyOld, cliente TCP
eDonkey, descargas/subidas, Kad, BitTorrent, web y empaquetado están en
`engine/` con tests, CI y validación real G4 (ver `analysis/hito2.md`,
`analysis/hito3.md` y `analysis/g4-network-validation.md`). El estado vigente
del workspace está en `engine/README.md` y `ROADMAP.md`.
