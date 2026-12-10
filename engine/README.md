# engine/ — motor Lphant en Rust (R3)

Reescritura del motor en Rust para eliminar Mono. El objetivo es un binario
Rust que hable eDonkey/Kad/BitTorrent y sirva el front-end web, sin reescribir
nada en C#.

## Estado (Hito 1, en curso)

| Crate | Contenido | Estado |
|---|---|---|
| `crates/core` | MD4 (RFC 1320), hashing ed2k (partes y crumbs) | ✅ con tests |
| `crates/ed2k` | Constantes del protocolo eDonkey/eMule | ✅ con tests |
| `crates/ed2k` | `DonkeyHeader` + codec de tags (`Tag`/`TagValue`) | ✅ con tests |
| `crates/kad` | DHT Kademlia | pendiente |
| `crates/bittorrent` | bencode, trackers, piezas | pendiente |
| `crates/web` | HTTP + plantillas | pendiente |
| `crates/cli` | CLI + daemon | pendiente |

```bash
cargo test
```

## Referencias

- `../reference/lphant-1.01/`: fuente C# **sin ofuscar** de Lphant 1.01
  (GPLv2). Spec nombrada del núcleo eDonkey: `Hash.cs`, `Protocol.cs`,
  `File.cs`, `Config.cs`, `Client.cs`, `Server.cs`…
- `../vendor/lphant-3.51/app/eLePhant.dll`: kernel 3.51 verificado
  (SHA-256 `20fb2ff1…d10a8b`), usado como **oráculo**.
- `../analysis/hito0.md`: por qué no se recompiló la decompilación de 3.51.
- `../analysis/hito1.md`: estado y siguientes pasos del port.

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

## Siguiente sub-paso

- `core`: formato `.part.met` (magic `0xE0/0xE1/0xE2`, tags `FileTag`,
  hashset y estado de chunks) desde `File.cs`. El codec de tags ya está en
  `lphant-ed2k::tags`.
- `core`: `config.xml` (claves y tipos) desde `Config.cs`.
- `ed2k`: cliente TCP (Hello, login, búsqueda, fuentes, descarga de un fichero)
  contra el oráculo 3.51.
