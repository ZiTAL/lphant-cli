# Mapeo Lphant 1.09 → 3.51

`reference/lphant-1.09/decompiled/` es la decompilación de `eLePhant.dll` 1.09
(2005, sin ofuscar). 3.51 es posterior (2008) y está ofuscado con
Dotfuscator. 1.09 aporta **nombres reales** para el núcleo, el CLI telnet y la
web; 3.51 añade Kad, BitTorrent y la web amuleweb.

## Tipos

| 1.09 | 3.51 | Notas |
|---|---|---|
| `CKernel` | `l7` | `StartKernel`→`f()`, `CloseKernel`→`b()`, `InterfaceGateway[]`→`k`, `Preferences`→`c` |
| `CInterfaceGateway` | `ff` | `MarshalByRefObject` |
| `CTelnetSession` | `cg` | parser de comandos del CLI |
| `CWebServer` | `de` | `TcpListener` del kernel |
| `CWebServerSession` | `al` | parseo HTTP y plantillas |
| `Config` | `ah` | `GetBool`→`c`, `GetUShort`→`t`, `GetString`→`b`, `SetProperty`→`b(string,object)` |
| `Constants` | `d0` | prioridades, tipos, logs |
| `CHash` / `MD4` | `dy` | MD4 y hashing ed2k |
| `CFile` | `File` | `.part` / `.met` |
| `CClient` | (equiv.) | protocolo cliente |
| `CServer` | (equiv.) | servidor eDonkey |
| `CConnection` | (equiv.) | conexión TCP |
| `CQueue` | (equiv.) | cola de subida |
| `CSourcesList` | (equiv.) | fuentes |
| `CFilesList` | (equiv.) | lista de descargas |
| `CWebCache` | (equiv.) | webcache (no es la web UI) |

Los nombres `l7`, `ff`, `cg`, `ah`, `d0` y `dy` están verificados en
`analysis/api-map.md`; el resto son equivalencias funcionales por estructura.

## Comandos del CLI (1.09 `CTelnetSession`)

```
exit | quit | bye | close
help
connect ...
files ...
shared
sources ...
cancel ...
stop ...
resume ...
fileinfo ...
filenames ...
filecomments ...
uploads
status
setpass <password>
ed2k ...              (el enlace se pasa solo, sin "addlink")
search ... / displaysearch
download ...
servers ...
setconfig ...
config
priority files|shared|servers ...
threads
memory
```

Esto confirma el comportamiento de 3.51: el enlace `ed2k://...` se añade
enviándolo **solo**, no con `addlink` (por eso el `addlink` fallaba en el
parser 3.51).

`setconfig` reconoce claves como `MaxConnections`, `RemoteControlPort`,
`MaxSourcesPerFile`, `QueueLength`, `MaxServerFails`, `UDPPort`, `TCPPort`,
`TelnetInterfacePort`, `WebCachePort`…

## Web (1.09)

- `CWebServer` (listener) + `CWebServerSession` (request/response).
- Plantillas embebidas: `logon.asp`, `main.asp`, `addlink.asp`, `list.xml`,
  `list.xsl`, `style.xsl`, `status.asp`, `uploads.asp`, `servers.asp`,
  `preferences.asp`.
- Login con `m_Variables["psw"]` y `CKernel.InterfaceGateway[0].CheckPw(...)`.

3.51 reescribe esta capa al estilo amuleweb (`LoginPage.asp`,
`DownloadsPage.html`, `ConfigurationPage.html`, etc.), pero el modelo
(listener + sesión + plantillas + `RemotePassword`) es el mismo.

## Diferencias con 3.51

- 3.51 añade Kad, BitTorrent y la web amuleweb; 1.09 no los tiene.
- 1.09 es .NET 1.1; 3.51 es .NET 2.0.
- El bug de EOF/`StreamReader` de 1.09 es el mismo que 3.51; el port 3.51 lo
  resuelve con `LineStream`.
- La 1.09 CLI se puede ejecutar con Mono (`vendor/lphant-1.09/lphantCmdLine.exe`)
  como referencia de comportamiento, pero crashea con `exit` al final de un
  pipe por ese mismo bug de EOF.

## Uso en el port

- `core`/`ed2k`: usar `CFile`, `CHash`, `CClient`, `CConnection`, `CQueue`,
  `CSourcesList` como spec nombrada.
- CLI Rust: usar `CTelnetSession` como spec de comandos y salida.
- Web Rust: usar `CWebServerSession` + plantillas de 1.09 como base, y las
  páginas amuleweb de 3.51 para paridad.
- Kad/BitTorrent: solo están en 3.51 (decompilación ofuscada).
