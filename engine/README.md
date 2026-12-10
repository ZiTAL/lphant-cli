# engine/ — motor Lphant en Rust (R3)

Reescritura del motor en Rust para eliminar Mono. El objetivo es un binario
Rust que hable eDonkey/Kad/BitTorrent y sirva el front-end web, sin reescribir
nada en C#.

## Estado (Hito 1, en curso)

| Crate | Contenido | Estado |
|---|---|---|
| `crates/core` | MD4 (RFC 1320), hashing ed2k (partes y crumbs) | ✅ con tests |
| `crates/core` | `config.xml` (lectura/escritura, tipos 1.01/3.51) | ✅ con tests |
| `crates/core` | `GapList` y `.part` store posicional | ✅ con tests |
| `crates/ed2k` | Constantes del protocolo eDonkey/eMule | ✅ con tests |
| `crates/ed2k` | `DonkeyHeader` + codec de tags (`Tag`/`TagValue`) | ✅ con tests |
| `crates/ed2k` | `.part.met` eMule + eDonkeyOld (`0xE0 0x02`) / eDonkeyNew (`0xE1`) | ✅ con tests |
| `crates/ed2k` | `Packet`, login/ident/IDChange, búsqueda y `server.met` | ✅ con tests |
| `crates/ed2k` | `ServerConnection` TCP + mock server | ✅ con tests |
| `crates/ed2k` | Hello cliente/cliente y modelo de descarga/progreso | ✅ con tests |
| `crates/ed2k` | Transferencia de bloques (mock peer end-to-end) | ✅ con tests |
| `crates/ed2k` | `.met` con gaps, verificación MD4 y cola de descargas | ✅ con tests |
| `crates/ed2k` | Descargador de bloques desde peer (end-to-end) | ✅ con tests |
| `crates/ed2k` | Cola de subidas y créditos (modelo) | ✅ con tests |
| `crates/web` | HTTP + login/cookie, `addlink`, `config`/`uploads` | ✅ con tests |
| `crates/kad` | `NodeId`, distancia XOR y routing table (modelo) | ✅ con tests |
| `crates/bittorrent` | bencode y metadatos `.torrent` (modelo) | ✅ con tests |
| `crates/cli` | Parser de comandos del CLI (gramática 1.09) | ✅ con tests |
| `crates/kad` | DHT Kademlia | pendiente |
| `crates/bittorrent` | bencode, trackers, piezas | pendiente |
| `crates/web` | HTTP + plantillas | pendiente |
| `crates/cli` | CLI + daemon | pendiente |

```bash
cargo test
cargo run -p lphant-cli-engine --bin lphant-engine
```

`lphant-engine` carga `config.xml`/`server.met` y ya responde a `help`,
`status`, `config`, `servers`, `connect` y `search`; el resto de comandos se
reportan como pendientes hasta integrar la capa de red correspondiente:

```bash
cargo run -p lphant-cli-engine --bin lphant-engine -- \
  --config /path/config.xml --server-met /path/server.met
```

## Referencias

- `../reference/lphant-1.01/`: fuente C# **sin ofuscar** de Lphant 1.01
  (GPLv2). Spec nombrada del núcleo eDonkey: `Hash.cs`, `Protocol.cs`,
  `File.cs`, `Config.cs`, `Client.cs`, `Server.cs`…
- `../reference/lphant-1.09/`: decompilación ILSpy de la 1.09 (2005, sin
  ofuscar). Incluye `CTelnetSession`, `CWebServer`/`CWebServerSession` con
  plantillas, y el núcleo con nombres reales.
- `../vendor/lphant-3.51/app/eLePhant.dll`: kernel 3.51 verificado
  (SHA-256 `20fb2ff1…d10a8b`), usado como **oráculo**.
- `../analysis/hito0.md`: por qué no se recompiló la decompilación de 3.51.
- `../analysis/hito1.md`: estado y siguientes pasos del port.
- `../analysis/lphant-1.09-mapping.md`: mapeo 1.09 → 3.51 y superficie del
  CLI/web.

## Validación

Los vectores de hash se generaron de forma independiente con
`openssl dgst -md4 -provider legacy` y coinciden con la implementación C# de
`CHash` de Lphant 1.01:

| Entrada | ed2k |
|---|---|
| vacío | `31d6cfe0d16ae931b73c59d7e0c089c0` |
| `abc` | `a448017aaf21d8525fc10ae87aa6729d` |
| 1 parte (9.728.000 B) | `2249b8cab51dc43112d14248e623abc8` |
| 2 partes | `599cfb2bbc0a6d2e84a11b0498291823` |
| 3 partes | `f353970ac8013951efed6f0a029156e0` |

El lector `.part.met` se validó contra un fichero **real** generado por el
kernel 3.51 (`001.part.met`, 123 bytes) tras añadir
`ed2k://|file|test.txt|100|0123456789ABCDEF0123456789ABCDEF|/`. El test
`parses_real_lphant_351_part_met` fija esos bytes y comprueba nombre, tamaño,
hash y tags.

El parser de `config.xml` se validó con el `config.xml` real generado por el
kernel 3.51 (`crates/core/tests/fixtures/lphant351-config.xml`): 55
propiedades con tipos `bool`, `int`, `uint`, `short`, `ushort`, `float`,
`string`, `enum` y `string[]`, incluidas entidades XML.

```bash
cargo run -p lphant-ed2k --example dump_met -- archivo.part.met
```

## Build y paquete

```bash
cargo build --release --workspace
./scripts/package.sh   # dist/lphant-engine-YYYYMMDD.tar.gz
```

El motor **aún no sustituye** al host Mono 3.51: la paridad funcional no está
completa (T14 bloqueada). Los codecs de Kad/BitTorrent y el peer/piece manager
existen, pero falta integrarlos en `lphant-engine` y validarlos contra el
oráculo.

## Siguiente sub-paso

- Integrar Kad/BitTorrent/web en `lphant-engine` y validar contra el oráculo.
- Completar los comandos del CLI que aún devuelven `not implemented`:
  `setconfig`, `setpass`, `priority`, `stop/resume`, `sources`, `fileinfo`,
  `addlink`, etc.
- Tests diferenciales y retirada de Mono (T14).
