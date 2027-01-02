# Roadmap — lphant-cli

> Estado actual (2027-01-02): release `v0.5.96` publicada en GitHub y
> desplegada en `opi5` (ARM64); **625 tests** en `main`;
> **cola activa cerrada** (sin tareas `- [ ]` en `NEXT.md`) con
> `FIX-DIAG-SPAM` completada (diagnóstico de arranque `Startup diag` de
> `SharedFolders` congelado tras la primera pasada y log `shared cache:` solo
> en la primera pasada o cambios reales de decisiones) y la cola de
> optimización `OPT-*` cerrada con `OPT-FINAL-VERIFY-2`,
> `OPT-HASHSET-CACHE`,
> `OPT-OPEN-FILES-PREAD`, `OPT-UPLOAD-STATS-DEBOUNCE`, `OPT-MD4-FAST`,
> `OPT-WEB-SSE-POLL` y `OPT-WATCH-INOTIFY` completadas (caché de
> MD4 de partes por fichero compartido, sidecar `LPHFSH2` compatible con
> `LPHFSH1`, invalidación por path/tamaño/mtime y respuesta
> `OP_HASHSETREQUEST` sin releer el fichero; caché LRU de ficheros
> compartidos abiertos con `pread`/`read_at`, invalidación al
> descompartir/cambiar fichero y buffer de lectura reutilizado; contadores de
> subida en memoria con volcado debounced de `uploaded.stats` y flush al
> parar; compresor MD4 sin copia por bloque con rondas desenrolladas y tests
> de equivalencia/rendimiento; Home/Files actualizados incrementalmente por
> SSE `/api/v1/events` sin polling; backoff adaptativo de sondeo 2 s → 30 s
> para `SharedFolders`/`BTWatchDir` con reset en altas/borrados/renombrados;
> verificación final en `opi5`: CPU 1,12 s/5 s con seeding activo (~1 MB/s),
> VmRSS ~23,6 MB, 17 hilos/8 `lphant-bt`, `MemoryCurrent` 239 MB con anon
> ~15 MB, `status`/`/metrics`/API v1/SSE/MCP, hashset eDonkey de 15 partes con
> MD4 raíz verificado y subida eDonkey de 184.320 B con `uploaded.stats`
> debounced, `config.xml` intacto y backups a 2). La ronda anterior cerró con `OPT-FINAL-VERIFY`,
> `OPT-TOKIO-WORKERS`, `OPT-CONTROL-RETRY`, `OPT-TICK-BT-SNAPSHOT`,
> `OPT-FADVISE-CACHE` y `OPT-REHASH-FIX` completadas: verificación final en
> `opi5` (12 hilos/4 `lphant-bt`, VmRSS ~20 MB, `MemoryCurrent` ~38,9 MB,
> `read_bytes` ~26,3 MB, CPU 0.50 s/5 s, seeding activo,
> `/metrics`/API v1/MCP/backups), workers Tokio/librqbit acotados a 2–4 con
> `BTWorkerThreads`, socket de control/MCP con hilo aceptador dedicado, hilos de
> conexión y reintentos breves (`lphant_core::control`, sin `os error 11`), una sola instantánea de
> `BtSession::list()` por `tick` reutilizada por los subsistemas y snapshot
> web, avisos `posix_fadvise` (`SEQUENTIAL`/`DONTNEED`) tras hashes grandes de
> 16 MiB+, gracia de `mtime` de `SharedFolders` extendida a restores lentos y
> validación de `.bitv` de librqbit, además de la instrumentación de arranque
> (`Startup diag`, `/metrics`, `startup_diag` en `/api/status`) (455 en
> `v0.5.21`, 414 en `v0.5.18`;
> incluye auditoría final y cierre del roadmap, A4AF mínimo en eDonkey (conexión encolada reutilizada para otro fichero pendiente con fuente común, 2 swaps por peer), listener TCP de subida eDonkey dual-stack IPv6/IPv4 con normalización IPv4-mapped para IP filter/reputación, callback LowID en CLI/API (`callback`/`POST /api/v1/callback/{client-id}`, NAT-T completo fuera de alcance), `PreallocateFiles` (preasignación de `.part`/híbridos con fallback sparse), límite de escritura compartido `MaxWriteRate` (`status`/`/metrics`), API REST `/api/v1` autenticada de control, prioridad de compartidos, servidores y configuración, listeners dual-stack IPv6/IPv4 web, BitTorrent y Kad, `BTCompletedScript`, `BTSeedIdleTimeout`, `BTCopyToIncoming`, PCP (RFC 6887), persistencia de notas (`file_notes.state`), notas Kad y comentarios/ratings eDonkey, descarga `Range` de compartidos, `/api/v1/events` SSE, límites alternativos programables, `BTWatchDir`, ratio de siembra `BTSeedRatio`, `/metrics` Prometheus, comprobación de espacio libre (`Disk free`), reputación de peers por corrupción, `GlobalSourceScheduler` (rate-limit UDP de fuentes y TTL 30/15 min), publicación de compartidos en eDonkey/Kad, **IP filter/blocklist** con recarga en caliente, **port forwarding NAT-PMP/UPnP IGD** según `UPNPEnabled`, **MCP de 22 herramientas**, reintentos de LowID al arrancar, **Download all** en **Search**, **Status** pulido y tabla de
> **Servers** simplificada, espera en cola de peers eDonkey,
> default de subida 1 MB/s y poda de backups,
> servidor **MCP real** ampliado a 16 herramientas, respaldo de fuentes
> UDP global, velocidad
> **Uploading** de **Detalles** sincronizada en vivo, error de
> descarga solo en **Detalles**, descargas desde **Search**
> consultando `GetSources` al instante y
> errores de fuentes en cuarentena preservados, **Home** refrescando cada 1 s
> con **Uploading** en vivo, **Config**
> simplificada sin códigos crudos, badges de tipo ni títulos duplicados,
> `SharedFolders` con ficheros grandes cacheados
> compartidos al arrancar (caché tolerante al `mtime` tocado por torrents al
> reiniciar) y hash nuevo en segundo plano, **Files** sin caché y con
> auto-refresco cada 5 s, **Search** con orden por iconos de flecha, sin
> texto de ayuda/placeholder/Apply y con **Results per page** auto-aplicado, la Home **Add** sin desplegables con enlace y subida
> `.torrent` siempre visibles, Files con Uploaded eDonkey + BitTorrent persistente, i18n completa de
> la web (inglés por defecto; español/euskara/francés),
> el alta unificada por enlace y la subida de `.torrent`, la Home
> responsive sin scroll horizontal, el botón de info al inicio de cada fila con
> scroll al detalle y el puerto de seeding híbrido configurable con `HybridListenPort` /
> `--hybrid-port` (42 claves), el diagnóstico web/API del listener híbrido
> (`hybrid_listeners`), la Home simplificada con **Detalles** por elemento y la
> cross-network automática (`auto_matches`);
> `0.5.19` añade el híbrido real
> eDonkey + BitTorrent con `.part` compartido, verificación cruzada MD4/SHA-1,
> persistencia, matcher cruzado manual CLI+web con confirmación explícita y
> diagnóstico de trackers/DHT BitTorrent) (incluye
> cuarentena de fuentes muertas eDonkey/Kad por fichero y cola justa de subida
> eDonkey por peer) (subida eDonkey sin bloquear `UploadQueue`/`CreditLedger`
> durante E/S; incluye caché persistente de hashes de `SharedFolders`, pipeline
> eDonkey adaptativo RTT/BDP, fastresume BT, límites, diagnóstico por peer y
> fixes de `v0.5.12`/`v0.5.13`);
> T41g completado, Ubuntu 26.04 descargado/verificado y
> **T41f completada con firma visual del usuario** (2026-12-23, botón Save
> azul primario verificado en `opi5`); sin tareas gated pendientes. Port R3
> completado.
> Host Mono/C# retirado en 0.5.0
> y producto único el workspace Rust `engine/` con eDonkey, Kad, BitTorrent,
> CLI, web, empaquetado y CI; G4 y la validación en red real completas
> (regresadas el 2026-12-18), auditoría de robustez de red y fallback Kad
> corregido. `v0.5.10` consolida SourceExchange, descargas >4 GiB (`I64` y
> `.part.met` LFS `0xE2`), cooldown/timeouts eDonkey, fix 502, hamburguesa
> responsive, `AutoReconnect=True` por defecto en configs nuevas, refactor
> web/tests, alineación del toolbar desktop, limpieza de `shared` fantasma al
> borrar torrents y Status desconectado sin tabla vacía. `v0.5.9` incluye las pestañas Servers/Files con carga de
> `server.met` por URL o fichero, Config agrupada/tipada con auto-save,
> unidades y 41 claves tras eliminar 15 obsoletas, límites de banda compartidos
> y reales entre eDonkey/Kad y BitTorrent, `config.xml` persistente en
> `~/.config/lphant/config.xml` con creación/migración automática,
> `BTListenPort` (51413), Runtime (`ID`/`UserName`/`KadID`/`KadIP`) en Status
> con username editable, búsqueda unificada eDonkey+Kad, filtro Home
> eDonkey/Kad combinado, logo/favicon, iconos de navegación, Logout en color
> danger, pulido Cimientos UI/UX y comandos
> `connect`/`disconnect`/`servers refresh`/`sharedpriority`, descargas
> eDonkey/Kad con CryptLayer, fuentes ofuscadas, tamaño de 64 bits y multi-peer
> (3 fuentes), temporales `.part`/`.part.met` en `TempFolders[0]` con
> finalización al nombre real, web viva con auto-refresh 5 s/columna
> Peers/tabla fija/filas cebra y exportación de `server.met`. Ver
> `ROADMAP-REMAINING.md` para el historial de tareas y `CHANGELOG.md`.

- Repositorio: <https://github.com/ZiTAL/lphant-cli>
- Release actual: <https://github.com/ZiTAL/lphant-cli/releases/tag/v0.5.96>
- T41f quedó **completada** el 2026-12-23 con la firma visual del usuario
  (corregido el botón **Save** de **Change web password** al azul primario).
  T41g se completó el 2026-12-22 (seeding entrante público en `51413`). No
  quedan tareas gated pendientes.
- Post-`v0.5.10` (**incluidos en `v0.5.11`**, `75dce63..3249680`, código hasta
  `86240dd` + fix del botón Save azul y **eDonkey Username** editable en
  Config → eDonkey / Kad, 387 tests): limpieza de fallos de descarga
  directa/`.part` huérfanos, Logout oculto sin contraseña, Config → **Others**
  (Advanced+Other fusionadas) con **Set/Change web password** en una fila y
  botón Save primario azul, `RemotePassword` fuera de Config/API, eDonkey
  Username editable en Config → eDonkey / Kad (solo lectura en Status) y
  refresco en caliente de `SharedFolders` (config y cambios en disco sin
  reinicio). Publicado como **`v0.5.11`** el 2026-12-23.
- Historial: refactor técnico y alineación del toolbar **completados** e
  incluidos en `v0.5.10`. Detalle en `REFACTOR.md` y secciones N/O de
  `ROADMAP-REMAINING.md`.

## Estado de partida (v0.1, verificado)

- Port Mono del cliente de consola 1.08 sobre el kernel 3.51 ofuscado.
- Arranque in-process por reflexión: `l7` (CKernel), `l7.k[0]` (`ff` gateway),
  `l7.f()` (StartKernel), `new cg(gw, out, in, true)` (sesión telnet),
  `l7.b()` (CloseKernel).
- `LineStream` resuelve las dos regresiones del kernel 3.51: `null` en EOF y
  `StreamReader` nuevo por línea. Paginador incluido.
- Verificado: `help`, `status`, `files`, `servers` (paginado), `uploads`,
  cierre limpio. `tests/smoke.sh` en verde (~10 s).
- Solo perfilado el build `eLePhant.dll` SHA-256
  `20fb2ff1d5d0af2e998e2f9a872e19663915e0d7ccf97e86221cb0d636d10a8b`.

## Estado histórico (v0.3.0)

- [x] Fase 0 — baseline, tests y documentación.
- [x] Fase 1 — cierre con SIGINT/SIGTERM/SIGHUP, `CloseKernel` único y lock
      de instancia (`flock`; el mutex nombrado de Mono no es cross-process).
- [x] Fase 2 — router de comandos propios (`version`, `web ...`), paridad
      revisada y web amuleweb verificada (login, WelcomePage, addelink).
- [x] Fase 3 — descubrimiento estructural con Cecil (`--discover`).
- [x] Fase 4 — paquetes `dist/...tar.gz` con y sin runtime Mono.
- [x] Fase 5 — CLI nativa en Rust (R1): host Mono por pipes, `--exec`,
      señales, localización de host/Mono/kernel; empaquetada junto al host.

Desviaciones respecto al borrador inicial:

- `setconfig WebInterfacePort` no existe en el parser telnet del 3.51; la web
  se activa con `ah.b(string, object)` (dispara el evento que crea el listener).
- El kernel responde `HTTP/1.x`, inaceptable para clientes modernos: se genera
  `eLePhant.http11.dll` parcheado (4 literales, mismo tamaño).
- `RemotePassword` guarda un hash; el login usa el texto de `setpass`.

## Decisiones fijadas

- Objetivo: **una última build estable del CLI en Mono** y después **port a
  Rust**.
- No se quiere un “front-end” independiente: el producto es **CLI + acceso
  web** al mismo kernel.
- Acceso web = **el servidor HTTP interno del kernel 3.51**, estilo amuleweb:
  plantillas embebidas `LoginPage.asp`, `ConfigurationPage.html`,
  `DownloadsPage.html`, `addlink.asp`, `servers`, `uploads`, `status`, JS/CSS.
  El CLI lo activa, configura puerto/password y muestra la URL.
- `WebInterfacePort` no tiene valor por defecto (es `0`): el servidor queda
  desactivado hasta `setconfig WebInterfacePort <puerto>` +
  `setconfig WebInterfaceEnabled true`.
- El kernel .NET sigue siendo el motor; el port a Rust no reescribe
  eDonkey/Kad/BitTorrent.

## Fase 0 — Baseline

- `git init`, tag `v0.1.0`, README y `analysis/api-map.md` ya existentes.
- Criterio: `tests/smoke.sh` verde y `--api-check` ok.

## Fase 1 — Apagado limpio + instancia única

- `SIGINT`/`SIGTERM`/`SIGHUP` → cierre ordenado con `l7.b()` una sola vez.
- `l7.b()` idempotente; no cerrar dos veces si la sesión ya terminó.
- Lock de instancia:
  - preferencia: mutex nombrado `{lphantbt-DD14EC11-CB90-4956-B8F4-F5D6D708DC33}`
    (el mismo del GUI), o
  - fallback: `flock` sobre `$XDG_DATA_HOME/Lphant/.lock`.
- Criterio de aceptación:
  - `kill -TERM` durante una sesión: exit 0, `config.xml` actualizado, sin
    ficheros temporales.
  - Segunda instancia rechazada con mensaje claro.
  - Ctrl-D y Ctrl-C cierran igual que `exit`.

## Fase 2 — Paridad de comandos 1.08 ↔ 3.51

- Extraer la tabla de comandos de `CTelnetSession` (1.08) y `cg` (3.51).
- Matriz: comando, argumentos, comportamiento, estado (ok / cambiado /
  eliminado / nuevo).
- Router en el host para comandos propios antes de reenviar al kernel
  (p. ej. `version`, ayuda extendida).
- Web amuleweb: comandos `web on [puerto]`, `web off`, `web status`, `web url`;
  gestionar `WebInterfaceEnabled`, `WebInterfacePort` y `setpass`.
- Verificar la web con HTTP real: login, configuración, añadir elink/descarga,
  estado y listas de descargas/uploads.
- Documentar en `analysis/commands.md` y `analysis/web-interface.md`.
- Criterio: cada comando 1.08 funciona o tiene reemplazo documentado; tests por
  grupo (`status`, `files`, `servers`, `uploads`, `setconfig`, web).

## Fase 3 — Descubrimiento estructural

- Resolver sin nombres de Dotfuscator:
  - sesión: tipo con ctor `(T, Stream, Stream, bool)` y `T : MarshalByRefObject`;
  - gateway: primer parámetro del ctor;
  - kernel: tipo con campo estático `T[]`;
  - start: método estático `void()` cuyo IL carga `INIT_KRN`;
  - close: método estático `void()` que guarda config (`ah::d`/`c.d()`), con
    ranking y validación.
- Fallback al perfil `l7/ff/cg/f/b` si el descubrimiento es ambiguo.
- Criterio: `--api-check --discover` pasa con el build conocido sin usar el
  perfil; error claro si hay ambigüedad.

## Fase 4 — Build estable Mono

- `dist/lphant-cli-<ver>-linux-x64.tar.gz` con:
  - `lphantCli.exe`, `eLePhant.dll`, `eLePhantRes.dll`,
    `ICSharpCode.SharpZipLib.dll`, `Language/kernel_*.xml`;
  - runtime Mono mínimo o dependencia declarada de `mono` del sistema;
  - launcher + `install.sh` + manifiesto SHA-256.
- Criterio: en HOME limpio, `--api-check` y una sesión `status` funcionan; el
  launcher no requiere variables de entorno manuales.
- `--machine` opcional (NDJSON/marcadores) para consumo por la futura CLI Rust
  y por la capa web.

## Fase 5 — Port a Rust (CLI + acceso web)

Objetivo: binario Rust que ofrece la consola y el acceso web, sin reescribir el
motor. Decisión de implementación: **R1**, Rust gestiona el host Mono headless
por pipes (el binario Rust es la CLI; no hay interfaz gráfica). El acceso web
sigue siendo el del kernel (W1), gestionado por la CLI.

- **R1 (host)** — Rust lanza el host Mono headless y habla con él por
  pipes. Dos procesos, más simple y robusto. *(elegido)*
- **R2 (embedding)** — Rust embebe `libmono`. Un solo proceso, requiere runtime
  Mono y FFI; queda como evolución futura.
- **R3 (reescritura del motor)** — fuera de alcance.

El acceso web es **W1**: el servidor HTTP interno del kernel 3.51. Rust no
reimplementa la UI; gestiona su ciclo de vida (activar, puerto, password,
estado) y puede abrir el navegador o exponer un proxy. Una UI propia queda como
opción futura, no como requisito.

Sub-fases:

1. Protocolo estable CLI ↔ kernel (texto o NDJSON), versión y handshake.
2. Cliente Rust: interactivo, `-e/--exec`, scripting, parseo de `status`,
   paginación, reconexión, perfiles.
3. Web: activar/desactivar, puerto, password (`setpass`), comprobación de
   estado/URL y paridad con las páginas amuleweb del kernel.
4. Empaquetado (cargo, binario + runtime Mono si aplica).

Criterio: paridad funcional del front-end (comandos Fase 2), sesión web
accesible desde navegador, tests de integración, binario reproducible.

## Bucle de trabajo

Por fase: implementar → `tests/smoke.sh` → actualizar docs y evidencias →
tag. Cada fase termina con un checkpoint funcional y un informe corto.

## Riesgos

- Mutex nombrado en Mono/Linux (validar; fallback `flock`).
- `SIGTERM` sin `Mono.Posix`: P/Invoke a `signal(2)`.
- Nombres de Dotfuscator no estables entre builds.
- GUI + CLI comparten `config.xml`: el lock debe cubrirlo.
- Puerto por defecto y autenticación del servidor web del kernel: verificar en
  Fase 2 (el banner menciona 4662, que también es el puerto eDonkey).
- Mono fijado a 6.12; probar la build estable en una máquina/HOME limpios.
- La web del kernel usa `System.Web` (`HttpUtility`) y su propio `TcpListener`;
  validar en Mono 6.12 que sirve plantillas, login y formularios.
- Elegir un puerto libre: el banner menciona 4662, que choca con el puerto
  eDonkey TCP; por defecto `WebInterfacePort` es 0 (desactivado).

## R3 — Motor en Rust (sustituye a Mono)

Objetivo: un binario **Rust** que ejecute eDonkey/Kad/BitTorrent y sirva el
front-end web, sin Mono ni C#. El kernel .NET no se reescribe desde cero: se
porta dirigido por fuente.

Referencias:

- `reference/lphant-1.01/`: fuente C# GPL sin ofuscar (eDonkey puro).
- `reference/lphant-1.09/`: decompilación ILSpy de la 1.09, **sin ofuscar**
  (eDonkey + CLI telnet + web básica). Ver `analysis/lphant-1.09-mapping.md`.
- `vendor/lphant-3.51/app/eLePhant.dll`: oráculo verificado
  (SHA-256 `20fb2ff1…d10a8b`).

Estado: **completado** (release `v0.5.10`; sin Mono). Ver
`analysis/hito1.md`, `analysis/hito2.md`, `analysis/hito3.md` y
`engine/README.md`.

### M0 — Referencias y oráculo ✅

- [x] Kernel 3.51 verificado; `--api-check` y `tests/smoke.sh` en verde.
- [x] Fuente 1.01 y decompilación 1.09 integradas.
- [x] Mapeo 1.09 → 3.51 (`analysis/lphant-1.09-mapping.md`).

### M1 — Core ✅ (salvo eDonkeyOld)

- [x] MD4 (RFC 1320) y hashing ed2k (partes/crumbs) con vectores
  independientes (OpenSSL legacy).
- [x] `.part.met` eMule (0xE0) validado con un `.met` real de 3.51.
- [x] `config.xml` (tipos y entidades) validado con el config real de 3.51.
- [x] Codec de tags y cabecera `DonkeyHeader`.
- [x] `.part.met` eDonkeyOld 0xE1/0xE2 (en disco `0xE0 0x02`/`0xE1`).

### M2 — Protocolo eDonkey TCP ✅

- [x] Framing TCP y conexión (`Packet`, `ServerConnection`).
- [x] Login de servidor: `LoginRequest`, `ServerIdent`, `IDChange`,
  `ServerMessage`.
- [x] Lista de servidores (`ServerList`) y búsqueda (`SearchRequest`/
  `SearchResult`).
- [x] Hello cliente/cliente (`ClientHello`/`HelloInfo`).
- [x] `server.met` (118 servidores reales de 1.09).
- [x] Tests con servidor mock en localhost (login + búsqueda).
- [x] LowID (límite 0x01000000 y reintento tras HighID) y callback del
  servidor (`CallBackRequest` 0x1C / `CallBackRequested` 0x35).
- [x] `FileRequest`/`FileState` (0x58/0x50; verificado con los tests mock del
  downloader).

Criterio cumplido: login + búsqueda contra el mock devuelven resultados.

### M3 — Descargas y ficheros ✅

- [x] `.part` store posicional, `GapList` y progreso de chunks
  (`Download`).
- [x] `server.met`.
- [x] transferencia de bloques: `FileRequest`, `FileState`,
  `RequestParts`, `SendingPart` (bitfield de chunks).
- [x] corte vertical con mock peer: petición → estado → bloque → `.part` →
  descarga completa.
- [x] hashset y `.met` de descarga con gaps (`GapStart`/`GapEnd`).
- [x] verificación de hash de chunk (MD4).
- [x] cola de descargas (`DownloadQueue`).
- [x] descarga end-to-end desde un peer (bloques + verificación) y comandos
  `download`/`files` en el CLI.
- [x] fuentes (`FoundSources`) y reask UDP (modelo).
- [x] multi-chunk con hashset remoto.
- [x] red UDP real y cola persistente en disco.

### M4 — Subidas y colas (modelo) ✅

- [x] Cola de subidas con slots, deduplicado y grants.
- [x] Ledger de créditos (balance y ratio).
- [x] Protocolo de subida (`StartUploadRequest`/`AcceptUploadRequest`/`SendingPart`).

### M5 — Web ✅

- [x] Servidor HTTP + `/`, `/status`, `/downloads`, `/servers`, `/api/status`.
- [x] Login/password con cookie, `logout`, `addlink`, `uploads` y `config`.
- [x] Plantillas amuleweb 1.09/3.51 exactas y paridad de páginas.
- [x] Controles `POST /control` (stop/resume/cancel y BitTorrent) con
  allow-list: reenvío al socket en daemon y cola para el REPL en primer plano.
- [x] Pestañas `Servers` (`/server`) y `Files` (`/files`) con estado de
  conexión/prioridades, acciones `connect`/`refresh`/`disconnect` y prioridad
  de subida por fichero compartido con auto-save; `Status` centrado en versión
  y conexión; `ConfigurationPage.asp` agrupada en pestañas con controles
  tipados/read-only y auto-save por campo.
- [x] Búsqueda unificada eDonkey+Kad en una sola consulta/resultado con badge
  de red, ordenación `size`/`availability` y errores independientes; logo
  Lphant y favicon en `/assets/lphant-logo.svg`; feedback Working/Done/Error y
  pulido UI/UX (Cimientos) en acciones y formularios.

### M6 — CLI ✅

- [x] Parser de comandos (gramática 1.09).
- [x] `status`, `config` y `servers` conectados a `config.xml`/`server.met`.
- [x] `connect` (login + IDChange) y `search` (TCP bloqueante).
- [x] `download` (peer + bloques + verificación) y `files` (cola).
- [x] `uploads`.
- [x] `setconfig`/`setpass` persistentes (password con MD5, como el kernel).
- [x] `priority`, `stop`/`resume`, `cancel`, `sources`, `fileinfo`,
  `filenames`, `filecomments`, `shared`, `threads`, `memory`, `addlink`,
  `displaysearch`, `disconnect`, `servers refresh` y `sharedpriority`
  (prioridad de subida por hash compartido).
- [x] Foreground y daemon; Kad/BitTorrent/web arrancados desde el CLI.
- [x] Servicio eDonkey persistente (`--ed2k-server`): login, `IDChange`,
  `ServerIdent`, búsquedas, fuentes (`sources`) y reconexión con backoff.
- [x] Descargas en segundo plano con worker por fichero y eventos de progreso
  (`addlink` descarga sin bloquear el CLI).
- [x] Subidas compartidas: listener TCP, handshake, `RequestParts` desde
  disco y registro de ficheros completados.
- [x] Ciclo de vida de transferencias: cancelación, `stop`/`resume`/`cancel`
  reales, reintentos por prioridad y errores visibles.
- [x] Refresco de fuentes entre reintentos (`GetSources` desde el worker).
- [x] Lista de servidores (`GetServerList`) con merge y persistencia.
- [x] Tablas ASCII de 3.51 para `files`, `servers` y `uploads`.
- [x] Prioridad de subida por fichero compartido y orden de slots.

### M7 — Kad (nodo UDP) ✅

- [x] `NodeId` de 128 bits (Kad2 de eDonkey/eMule), distancia XOR e índice de bucket.
- [x] Routing table con buckets, refresh y `closest(k)`.
- [x] Bootstrap y mensajes de red (PING/PONG/FIND_NODE/GET_PEERS/PUBLISH/STORE).
- [x] Bucle UDP del nodo Kad (`KadService`: hilo receptor + dispatch).
- [x] Port del modelo de aMule (`CUInt128`, contactos, valores) con licencia GPL-3.0-or-later.
- [x] Búsqueda iterativa de fuentes (`kad search`) con rondas y test de dos nodos.
- [x] Refresco de buckets (expirado + ping de nodos antiguos) y `kad refresh`.
- [x] Firewall UDP (`KADEMLIA_FIREWALLED_REQ/RES`) y `kad firewall`.
- [x] Búsqueda por keyword (`KADEMLIA2_SEARCH_KEY_REQ` 0x33) y `kad searchkey`.

### M8 — BitTorrent (integración) ✅

- [x] bencode (decode/encode, enteros, bytes, listas, dicts).
- [x] Metadatos `.torrent` (single/multi-file, piece length, hashes).
- [x] Tracker HTTP, peer wire y piece manager (SHA-1).
- [x] Fachada bloqueante sobre `librqbit` (add/list/pause/resume/remove).
- [x] Integración en el orquestador (`bt ...` en el CLI y estado en la web).
- [x] Validación real de magnet/DHT/seeding (2026-12-18; ver
  `analysis/g4-network-validation.md`); diferenciales retirados con Mono en 0.5.0.

### M9 — Empaquetado ✅

- [x] `engine/scripts/package.sh` (release + tarball).
- [x] `tests/differential.sh`: paridad de `status`, ayuda, `setpass` (MD5),
  `.part.met` (3.51 byte a byte), mensajes de cola vacía y login/search de
  red contra el oráculo (búsqueda byte a byte).
- [x] Release v0.4.0 del motor Rust: versión `0.4.0`, CI de `engine/`,
  apagado limpio y velocidades reales.
- [x] Paquete sin Mono: host Mono/C#, CLI envoltorio, empaquetado Mono, CI y
  tests dependientes retirados en 0.5.0; `lphant-engine` es el único producto.
- [x] CI de `engine/` con `cargo fmt`, `clippy --workspace --all-targets
  -- -D warnings`, tests y build de release; versión y documentación al día
  (`0.5.10`, release publicada en GitHub).

## Post-0.5.8 — descargas eDonkey/Kad, UI viva y Config (incluidas en v0.5.9)

Sesión de operación sobre `pi@opi5` (ARM64 Debian/Armbian, `lphant.service`
activo; aMule detenido/deshabilitado) y mejoras en `main` publicadas en
`v0.5.9` (356 tests en release; 376 en `main` actual):

- **eDonkey/Kad**: búsqueda global UDP (`FoundSources`/`GetSourcesObfu`), Kad,
  fuentes ofuscadas, CryptLayer/RC4, `FileSizeHi` 64 bits, coordinador de hasta
  3 peers por fichero con chunks verificados y rollback/reintento, reanudación
  y eventos de progreso/velocidad. Validación real: descarga GTA avanzando con
  peer eDonkey ofuscado (~50 KB/s).
- **Web**: búsqueda paginada (25/50/100) y tamaños legibles; alta inline;
  Home sin filtros con formularios separados; botones de control con iconos,
  confirmación y toasts; tablas vacías `Empty`; Uploads activas; Files con
  bytes subidos; Servers con `Load from File` primario, título `eDonkey / Kad`
  y `Export server.met` azul dentro de **eDonkey servers**; Downloads con
  columna **Peers** (`descargando/conectados`), auto-refresh cada 5 s sin
  recargar, anchos fijos y filas alternas.
- **Config**: 41 claves por defecto; `MaxSourcesPerFile=20`,
  `AutoReconnectKad=True`, `MaxConnections=100`, `BTMaxConnectionsPerFile=20`,
  `BTMaxConnectionsTotal=100`, `BTSeedRatio=200`; eliminadas
  `StartNextStoppedFile` y `BTSeedTime`; `AutoReconnect`, `TCPPort`, `UDPPort`,
  `MaxServerFails` y `UpdateServerListFromServer` en **eDonkey / Kad**.
- **Despliegue**: binario ARM64 instalado en `/usr/local/bin/lphant-engine`,
  `lphant.service` activo y `config.xml` de `opi5` con
  `MaxDownloadRate=5120`, `BTMaxConnectionsPerFile=20`,
  `BTMaxConnectionsTotal=100`, `BTSeedRatio=200`, `MaxSourcesPerFile=20`,
  `AutoReconnectKad=True`, `MaxConnections=100` y sin claves eliminadas.

## Historial v0.5.9 — commits incorporados (pull 2026-12-22)

`git pull` incorporó `d33b108..bb9cca5` sobre `main` (tag `v0.5.9`):

- `d33b108` — `ed2k/web: reliable obfuscated multi-peer downloads and live UI;
  update roadmap`: descargas eDonkey/Kad con CryptLayer/RC4, fuentes
  ofuscadas, `FileSizeHi` 64 bits, multi-peer (3 fuentes), web con columna
  Peers/auto-refresh 5 s/tabla fija/filas cebra, `Export server.met` y Config
  con 41 claves y defaults/migración de esta sesión.
- `0bfc6a9` — `ed2k: finalize completed downloads and isolate temp parts`:
  temporales `.part`/`.part.met` en `TempFolders[0]` (fallback
  `<download-dir>/.tmp`), finalización a nombre real saneado/sin colisiones,
  limpieza de `.part.met`, migración de pares legacy, recuperación de
  completados en temp, registro de `SharedFolders` al arranque y limpieza al
  cancelar.
- `3169d81` — `release: v0.5.9 with web, config and eDonkey download
  improvements`: versión `0.5.9` y publicación de la release en GitHub.
- `d27bc29` — `docs: record v0.5.9 Chromium visual audit for T41f`: evidencia
  de la auditoría visual automatizada en `analysis/t41-release-validation.md`.
- `bb9cca5` — `config: default AutoReconnect on and keep existing configs
  untouched`: `AutoReconnect=True` por defecto en configs nuevas
  (`AutoReconnectKad`, `ICHEnabled`, `AutoExtendSearch` también `True`), sin
  forzar migración de valores explícitos existentes; sin clave
  `UseKadProtocol`.

Tras el pull la suite quedó en 357 tests; tras los fixes post-`v0.5.9` pasó
a **379 tests** y actualmente suma **386 tests** en `main` (`./tests/all.sh`
verde).

### Validación y reparación en `opi5` (2026-12-22 tarde)

- Recompilado/instalado `v0.5.9` + fix de cola eDonkey; `lphant.service`
  activo/habilitado y web operativa.
- `Config` verificada: 41 claves, `AutoReconnect=True`, `AutoReconnectKad=True`,
  `MaxDownloadRate=5120`, sin `StartNextStoppedFile`/`BTSeedTime`.
- Backup en `/home/pi/lphant/backup-20261222-174740`; limpieza de `tmp`:
  eliminados huérfanos `001/002` (Ubuntu sin `.met`) y duplicados
  `004/007/008/010/012` de 1984; conservados 5 pares únicos (`003/005/006/009/011`).
- `Lords of Dogtown` reparado a `7,929,322,707` bytes; bug del motor corregido:
  deduplicación de `.part.met` por hash al cargar y fin de gap `u32::MAX` como
  EOF en ficheros >4 GiB. Dos reinicios sin crear nuevos `NNN.part`.
- GTA y Ultimate Impact completos en su nombre final y compartidos.
- Diagnóstico 0/0 y corrección: TTL de 60 s para repetir búsquedas Kad de
  fuentes, fallback de `GetSourcesObfu` a `GetSources` plano a los 500 ms, y
  diagnóstico visible en `/api/status` (`known_sources`, `retry_pending`,
  `error`) y Home. Ubuntu 26.04 reañadido con tamaño correcto
  `6,518,974,464` bytes: descargando con 2/2 peers y 4 fuentes conocidas
  (10.25% al cierre de la sesión).
- Reintento desde búsqueda sin duplicar cola: `download <index>` reutiliza la
  entrada existente por hash y usa la IP/puerto del resultado como fuente
  directa; `Command::Download` filtra fuentes inválidas antes de `GetSources`.
  Investigación de las 5 antiguas: 1984 tiene 1 peer (`82.65.188.208:81`) que
  da timeout; SAP tiene 1 resultado sin fuente válida; Lords, lphant v1.11 y
  v2.00 no tienen resultados; permanecen en cola con reintento.
- eMule SourceExchange (0xC5 0x81/0x82): codecs v1/v2 con `user_hash`, tope
  200 y validación; petición tras `HelloAnswer` según versión del tag `0xFA`,
  procesado intercalado en handshake/bloques, fuentes nuevas encoladas y
  cacheadas, y respuesta desde `handle_upload_peer` excluyendo al solicitante.
  Validado con tests y desplegado en `opi5`.
- Robustez de timeouts: Ubuntu se paró a ~66% por `EAGAIN` al superar
  `peer_read_timeout=10 s`; subido a 30 s (también descarga directa) y los
  errores transitorios a mitad de chunk conservan los bloques ya recibidos
  (rollback completo solo para hash/protocolo). Test de regresión; Ubuntu
  retomó desde 4.29 GB (~66%) tras desplegar. Las 5 antiguas siguen sin peer
  inicial alcanzable.
- Fix 502 en `/search-download`: reintentos de `Session::tick` limitados a uno
  por tick y timeout del socket de control web de 30 s; validado en `opi5`
  con `302 /search` en ~4.3 s para SAP (antes 502).
- Cooldown de fuentes eDonkey: `source_health` por peer con fallos y backoff
  exponencial 15–240 s, priorización de fuentes sanas, reset al completar
  chunk y log en journal; test de cooldown y timeout parcial. Desplegado en
  `opi5`; Ubuntu en ~66% con peers intermitentes.
- Comparativa de servidores eDonkey: solo `ed2k-rust` devolvió fuentes
  (Ubuntu 4; las 5 antiguas 0); `eMule Sunrise` cae en LowID/retry y
  Sharing-Devils/MO-Server devuelven 0. Se mantiene `ed2k-rust`; Ubuntu
  avanzó a 4.30 GB (~66%).
- Fix >4 GiB (causa real del atasco al 66% de Ubuntu): `RequestParts` 32-bit
  cruzando 4 GiB se truncaba y eMule lo descartaba. Implementados
  `RequestPartsI64` (0xA3, 0xC5), `SendingPartI64` (0xA2),
  `CompressedPartI64` (0xA1), subida I64 y fallo rápido ante
  `OutOfPartRequest`; tests wire/selección. Desplegado en `opi5`: Ubuntu pasó
  de 4.29 GB a 4.345 GB (~66.65%) tras el fix.
- Persistencia LFS `.part.met`: magic `0xE2` con tags `UINT64` para Size,
  Transfered y gaps; antes los gaps >4 GiB se truncaban a `u32::MAX` y el
  reinicio devolvía Ubuntu a 4,294,967,295 bytes. Test de round-trip; tras
  reiniciar en `opi5` se conservaron 4,341,637,120 bytes.
- Menú responsive con hamburguesa `<=720px`: toolbar en una línea, panel
  vertical desplegable, accesible con `aria-expanded`/Escape/click fuera;
  tests en `server.rs` y desplegado en `opi5`.
- T41g completado (2026-12-22): `check-host.net` confirmó
  `91.116.161.248:51413` desde nodos externos; peer BitTorrent Python desde
  `vf2` por IP pública descargó 15/15 piezas (231169 B, SHA-256 verificado) e
  `uploaded_bytes` subió a 462338. Corregido bug de `librqbit` que fallaba con
  límites de subida <16 KiB (mínimo `16384 B/s` para límites BT); evidencia en
  `analysis/t41-release-validation.md`.
- Ubuntu 26.04 completado y verificado (2026-12-22): `ubuntu-26.04-desktop-amd64.iso`
  de `6,518,974,464` bytes, SHA-256
  `487f87faaf547ea30e0aba4d5b53346292571256b25333a978db1692bcee9dd2` idéntico
  al `SHA256SUMS` oficial; compartido en `shared` y temporales de Ubuntu
  eliminados.
- T41f revisión visual live en `opi5` (Chromium/Playwright, escritorio/móvil):
  hamburguesa y panel vertical validados, sin overflow/errores consola/red,
  Home/Servers/Config/Search/Files/Status correctos; evidencia en
  `analysis/t41-release-validation.md`; T41f sigue pendiente de firma visual
  del usuario (capturas temporales `/tmp/opencode/t41f-live`).

## Handoff post-v0.5.9 — estado para el siguiente agente (2026-12-22)

- **Tests**: 379 entonces; **387** actualmente en `main` (`./tests/all.sh`
  OK; clippy con `--config 'build.rustc="/usr/bin/rustc"'` OK por el shim
  local de Cargo).
- **Commits post-`v0.5.9`** (último `c398fdc`): `4c4e225` dedupe `.part.met`;
  `b3fbb6d` TTL Kad/fallback `GetSources`; `b597924` reutilizar cola desde
  búsqueda/filtrar fuentes inválidas; `4cc3433`+`8130a4d` SourceExchange;
  `746ea0a` timeout 30 s/progreso parcial; `42631cf` fix 502/retry seriado;
  `a252c02` cooldown de fuentes; `fae4787` clippy; `53822c3`
  `RequestPartsI64`; `428d92e` `.part.met` LFS `0xE2`; `843e565` menú
  hamburguesa; `103db0c` T41f live; `e95d8c8` clamp límites BT + evidencia
  T41g; `c398fdc` Ubuntu verificado.
- **`opi5`**: `lphant.service` activo/habilitado; binario ARM64 con todos los
  fixes; config 41 claves (`MaxDownloadRate=5120`, `MaxUploadRate=10`,
  `AutoReconnect=True`, `AutoReconnectKad=True`, `MaxSourcesPerFile=20`,
  `MaxConnections=100`, BT 20/100/200); backup
  `/home/pi/lphant/backup-20261222-174740`.
- **Completados**: `ubuntu-26.04-desktop-amd64.iso` (`6,518,974,464` B,
  SHA-256 `487f87fa...9dd2` coincide con `SHA256SUMS` oficial), GTA y
  Ultimate Impact; `shared` limpio con esos tres.
- **Pendientes**: 5 descargas antiguas al 0% (`no sources yet`; sin peer
  inicial alcanzable: 1984/SAP peers muertos, Lords/lphant sin resultados);
  T41f pendiente solo de firma visual; opcional desregistrar de eDonkey al
  borrar con `bt remove /delete` un fichero de `SharedFolders`; valorar
  release `v0.5.10` con aprobación del usuario.
- **Red**: IP pública `91.116.161.248`; eDonkey `ed2k-rust`
  (`85.17.116.222:6082`, único servidor con fuentes); Kad ~80 nodos;
  BitTorrent `51413` con port-forward `51413 → 192.168.2.25` y T41g validado.

## Post-v0.5.21 en `main` — puerto de seeding híbrido configurable (2026-12-25)

- **Implementado sin release**: `HybridListenPort` (`ushort`, `0` = efímero,
  42 claves y migración de configs existentes), `--hybrid-port PORT`
  (reenviado por `--daemon`), resolución CLI > config en
  `Session::start_services` y paso a `HybridBtConfig::listen_port`.
- **Diagnóstico**: `BtHybridWorker::listen_error()` reporta fallos de bind sin
  detener descargas salientes; `attach`/`match-attach` imprimen
  `hybrid bt listener: <addr>` o `hybrid bt listener disabled: <error>`.
- **Diagnóstico web/API**: `hybrid_listeners` en `WebState`/`/api/status` y
  listeners híbridos visibles en los detalles de cada torrent/descarga.
- **Home simplificada y cross-network automática**: solo **Añadir**
  (drawers), **Downloads** y **Uploads** con botón **Detalles** por fila;
  búsqueda automática de eDonkey/UDP/Kad para torrents de un fichero con
  `auto_matches` por torrent en `/api/status`, cruce local de resultados y
  **Attach** manual (`match-attach <torrent_id> <index>`), multi-fichero
  `skipped`; Playwright 21/21 checks escritorio/móvil.
- **Tests**: **463** en `main`; `fmt`, `cargo test --workspace`,
  `./tests/all.sh` y `clippy -D warnings` con `/usr/bin/rustc` en verde.
- **Release `v0.5.22`**: publicada en GitHub y desplegada en `opi5`; el
  arranque migra `config.xml` a 42 claves con `HybridListenPort=0`.
- **Torrent GTA completado** (2026-12-25 03:51 CET): `206,358,904,832 /
  206,358,904,832` bytes (100.0%), `.iso` completo en
  `/home/pi/lphant/downloads/`, seeding ~32 KB/s; `config.xml` intacto.

## Handoff post-bucle mantenimiento (2026-12-27)

- **Repositorio**: `main` con `v0.5.46` (`5e86fa4`, CI verde `52172880508`) más
  cierre documental; sin cambios de código en el bucle de mantenimiento.
- **Tests**: **484**; `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- **Auditoría UI/Playwright**: 46/46 checks escritorio/móvil en las 6 páginas
  principales; sin overflow ni errores de consola.
- **`opi5`**: `0.5.46` activo, web 302 `/login`, `config.xml` intacto
  (`3d44cf34...c234d7b3e`, `MaxUploadRate=1024`, `HighID: True`), backups
  podados a `prev54`/`prev55`; **cola de descargas vacía** tras cancelar las 6
  descargas de mitología sin fuentes; `shared` mantiene el `.epub` completado y
  GTA ZIP/ISO.
- **MCP**: 16 herramientas verificadas por SSH; la sesión abierta actual
  mantiene la lista de 8 hasta reconectar/recargar.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.96 — diagnóstico de arranque sin spam (2027-01-02)

- **Repositorio**: `main` con la release `v0.5.96` publicada y el cierre
  documental; **625 tests** en `main`; tag anotado `v0.5.96` publicado;
  tarea `FIX-DIAG-SPAM` completada y **cola activa de `NEXT.md` vacía**
  (sin tareas `- [ ]`).
- **Cambio**: `startup_shared_diag_frozen` cierra la captura de
  `shared_cache_exact/grace/miss/deferred` y `shared_hash_bytes/nanos` tras
  la primera pasada/resultado de escaneo; los rescans y jobs de hash
  posteriores actualizan `SharedCacheRuntimeStats` sin tocar `Startup diag`.
  `SharedCacheLogState` emite `shared cache: ...` solo en la primera pasada o
  cuando cambia el resumen de decisiones, suprimiendo escaneos idénticos.
  `status`/`/metrics`/`/api/status` mantienen los contadores de arranque
  (ayuda de métricas ajustada a startup/first pass).
- **Tests**: **625** (+2:
  `shared_cache_log_state_suppresses_unchanged_scans` y
  `later_shared_folder_ticks_do_not_grow_startup_diag_or_repeat_logs`;
  adaptados los tests previos de diagnóstico/gracia para comprobar el
  congelado y los contadores runtime); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- **Release**: `v0.5.96` publicada en GitHub (commit `a3c2fd4`, tag anotado,
  CI verde `53296848121`) con paquete `lphant-engine-20270102.tar.gz`
  (SHA-256
  `d30f6e0a1f89df7cbbe3e26aaeca1e0bc6d4ed882efbc5c7982287b6f3e7c7df`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `5b93dc0d15eabf855e264518ab2e146f85d60141ed77f0890fdab86478006184`,
  backups binario prev105 y config prev103/prev102, podados a 2): servicio
  activo, web 302 `/login` (IPv4/IPv6), `config.xml` intacto
  (`IPFilterEnabled=False`, SHA-256
  `a28dcc83986637d4dfbfebc04e2f7be602de4accf98a3cce78285bae3217f83c`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 18`,
  `Kad shared: 17 source(s), 118 keyword(s)`, `Startup diag: shared cache
  exact=18 grace=0 miss=0 deferred=0; hashed 0 in 0 ns; bt restore 33.3 ms
  (0 torrent(s), state none, settled 33.3 ms)`) y un único `shared cache: ...`
  en journal del proceso nuevo tras ticks posteriores.

## Handoff post-v0.5.95 — verificación final OPT-* y cierre de cola (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.95` publicada y el cierre
  documental; **623 tests** en `main`; tag anotado `v0.5.95` publicado;
  tarea `OPT-FINAL-VERIFY-2` completada y **cola activa de `NEXT.md` vacía**
  (sin tareas `- [ ]`).
- **Cambio**: verificación final en `opi5` de CPU, RSS, hilos,
  `MemoryCurrent`, `read_bytes`, `/metrics`, `status`, hashset eDonkey,
  subida eDonkey, web/API/SSE y MCP; actualización de
  `analysis/amule-transmission-study.md` y cierre documental; sin cambios de
  código de producción (solo bump de versión y docs).
- **Medición** (`v0.5.94`, mismo código que `v0.5.95`, seeding activo
  ~1 MB/s): CPU 1,12 s/5 s, VmRSS 23.648 kB (VmHWM 32.844 kB), 17 hilos
  (8 `lphant-bt`), `MemoryCurrent` 239.214.592 B (anon 14.987.264 B; page
  cache de seeding 219.480.064 B), `read_bytes` 7.249.920 B/5 s,
  `Startup diag: shared cache exact=8 grace=1 miss=1 deferred=0; hashed 82 in
  109.4 us; bt restore 34.5 ms (1 torrent(s), state initializing=1, settled
  245.8 ms)`; `HighID: True`, `Downloaded:206358904832` (BT),
  `Uploaded:191434752` (EDK 184.320 + BT 191.250.432), `Upload Speed:1039895
  B/s`, `Port mapping: NAT-PMP`, `Shared offered: 5`, `Kad shared: 5
  source(s), 29 keyword(s)`, `Disk free: 397.33 GB`, `Write limit:
  unlimited`.
- **Verificación funcional**: hashset eDonkey por listener `4662` (ZIP de
  143.010.883 B → 15 partes/MD4 raíz OK; EPUB de 4.673.817 B → 1 parte, sin
  miss adicional de caché); subida eDonkey `0..184320` del EPUB con
  `SendingPart` byte a byte idéntico y `uploaded.stats` debounced (~1 s);
  `/metrics` 200 autenticado (38 líneas `lphant_*`), `/api/v1/status` 200
  JSON (`version` `0.5.94`), SSE `/api/v1/events` 200 con evento `status`
  incremental, sin sesión 302 `/login` en IPv4/IPv6; MCP 22 herramientas y
  `lphant_status` OK; `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`) y
  backups podados a 2 por tipo.
- **Tests**: **623** (sin cambios de código de producción);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- **Release**: `v0.5.95` publicada en GitHub (commit `bfeb935`, tag anotado,
  CI verde `53207933901`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `e0be54eb7764d09815f32fa0af8c855eae8726600d22c2722c564f55e594ce93`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `1b8da37372371b0e5310fc190dfb0a6eae2bc5a6e130eb9bf91fc86d672cf7e5`,
  backups binario prev103/prev104 y config prev101/prev102, podados a 2):
  servicio activo, web 302 `/login` (IPv4/IPv6), `/metrics` 200 autenticado
  (38 líneas `lphant_*`), `/api/v1/status` 200 (`version` `0.5.95`, `shared:
  5`, `bittorrent: 1`), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`) y
  `lphant_status` por MCP OK (`HighID: True`, `Uploaded:16023552`,
  `Shared offered: 5`, `Kad shared: 5 source(s), 29 keyword(s)`, `Startup
  diag: shared cache exact=4 grace=1 miss=0 deferred=0; hashed 0 in 0 ns; bt
  restore 35.0 ms`); tras reiniciar CPU 1,38 s/5 s, VmRSS 22.264 kB, 17 hilos
  (8 `lphant-bt`), `MemoryCurrent` 70.926.336 B (anon 11.153.408 B) y
  `read_bytes` 57.995.264 B.

## Handoff post-v0.5.94 — backoff adaptativo de vigilancia (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.94` publicada y el cierre
  documental; **623 tests** en `main`; tag anotado `v0.5.94` publicado; tarea
  `OPT-WATCH-INOTIFY` completada y queda 1 tarea `- [ ]` activa
  (`OPT-FINAL-VERIFY-2`) en `NEXT.md`.
- **Cambio**: `WatchBackoff` adaptativo (2 s → 4 → 8 → 16 → 30 s sin cambios,
  reset a 2 s en altas/borrados/renombrados/modificaciones y al cambiar
  `SharedFolders`/`BTWatchDir`/`BTAutoaddTorrents`) aplicado a
  `SharedFolders` y `BTWatchDir` como fallback de polling, sin dependencias
  nuevas.
- **Tests**: **623** (+3: `watch_backoff_grows_to_cap_and_resets`,
  `shared_folders_watch_backs_off_and_resets_on_changes` y
  `bt_watch_dir_backoff_detects_add_change_rename_and_remove`);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- **Release**: `v0.5.94` publicada en GitHub (commit `d6d1891`, tag anotado,
  CI verde `53206490790`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `0da5c038ebc353a9c74759df9d306cea8aa3361ecc2117cecf51bbfa062a2de3`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `4d687da209b5735b71f123effdb679ce8c38cfdccba612892039c84d1a6143fd`,
  backups binario prev102/prev103 y config prev100/prev101): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`, `Kad
  shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.31 GB`,
  `Write limit: unlimited`).

## Handoff post-v0.5.93 — SSE incremental en Home/Files (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.93` y cierre documental;
  **620 tests** en `main`; tag anotado `v0.5.93` publicado; tarea
  `OPT-WEB-SSE-POLL` completada y quedan 2 tareas `- [ ]` activas en `NEXT.md`.
- **Cambio**: Home y Files consumen `EventSource('/api/v1/events')` y aplican
  los eventos `status` de forma incremental sobre los marcadores existentes;
  Home ya no usa `setInterval(refreshStatus, 1000)` ni `fetch('/api/status')` y
  Files elimina su `<meta http-equiv="Refresh">` de 5 s. El payload `shared`
  incluye `edk_uploaded`/`bt_uploaded` para refrescar la tabla sin recargar.
- **Tests**: **620** (+1: `sse_events_push_incremental_home_and_files_updates`
  verifica el segundo evento SSE tras mutar descargas/compartidos y sus
  campos incrementales; aserciones de scripts Home/Files actualizadas);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- **Release**: `v0.5.93` publicada en GitHub (commit `cd48692`, tag anotado,
  CI verde `53205481090`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `312cfb96dae78777b1d03daeba6036bfe78a8f3215a0453815e8c6842ab68f10`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `15117f7afc4da40d9d28bc64413ccfa6d89f1bc03641b0be0c2669e2eb0b572c`,
  backups binario prev101/prev102 y config prev100/prev101): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`, `Kad
  shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.35 GB`,
  `Write limit: unlimited`).

## Handoff post-v0.5.92 — compresor MD4 optimizado (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.92` y cierre documental;
  **619 tests** en `main`; tag anotado `v0.5.92` publicado; tarea
  `OPT-MD4-FAST` completada y quedan 3 tareas `- [ ]` activas en `NEXT.md`.
- **Cambio**: `lphant_core::md4` comprime directamente el bloque de 64 bytes
  sin copia intermedia, carga palabras little-endian del bloque y desenrolla
  las tres rondas con funciones booleanas simplificadas; vectores RFC 1320
  intactos.
- **Tests**: **619** (+3: equivalencia con la referencia en múltiples
  longitudes, fronteras de `update` incremental y comparación de rendimiento
  con mínimo de 5 muestras sobre 512 KiB); `fmt`/tests/`./tests/all.sh`/`clippy
  -D warnings` verdes.
- **Release**: `v0.5.92` publicada en GitHub (commit `6988c3d`, tag anotado,
  CI verde `53204339449`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `18a86e023471eee19313f5c7c623ec6db7a0771a13af69bd2389a28e3f93de2b`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `3ecdd8c7922d65a47ec3265d918b762b995f3d741e1f25df8e4c53f085a0419a`,
  backups binario prev100/prev101 y config prev99/prev100): servicio activo,
  web 302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`, `Kad
  shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.38 GB`,
  `Write limit: unlimited`).

## Handoff post-v0.5.91 — debounce de `uploaded.stats` eDonkey (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.91` y cierre documental;
  **616 tests** en `main`; tag anotado `v0.5.91` publicado; tarea
  `OPT-UPLOAD-STATS-DEBOUNCE` completada y quedan 4 tareas `- [ ]` activas en
  `NEXT.md`.
- **Cambio**: `UploadStats` agrupa los contadores por fichero en memoria; los
  bloques de subida solo acumulan y el listener de subidas vuelca
  `uploaded.stats` con tmp+rename como mucho una vez por intervalo (1 s por
  defecto, campo interno `Ed2kConfig::upload_stats_flush_interval`), forzando
  el flush en `Drop` al parar el servicio.
- **Tests**: **616** (+2: debounce/intervalo/recarga y volcado periódico con
  servicio activo; `serves_shared_files` comprueba ausencia de escritura por
  bloque y persistencia al parar); `fmt`/tests/`./tests/all.sh`/`clippy
  -D warnings` verdes.
- **Release**: `v0.5.91` publicada en GitHub (commit `eb99680`, tag anotado,
  CI verde `53203308061`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `7c5c5f8aeb67d5e2b6595edd6ca89776813c8995684b3097ce931d411056d4af`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `08f61bba70355f9051ba6be093f8224574f6e4e529f48e753df3a65fd125d1ea`,
  backups binario prev99/prev100 y config prev98/prev99): servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:3031040`,
  `Disk free: 397.43 GB`, `Write limit: unlimited`).

## Handoff post-v0.5.90 — caché LRU de ficheros compartidos abiertos (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.90` y cierre documental;
  **614 tests** en `main`; tag anotado `v0.5.90` publicado; tarea
  `OPT-OPEN-FILES-PREAD` completada y quedan 5 tareas `- [ ]` activas en
  `NEXT.md`.
- **Cambio**: nuevo `SharedOpenFileCache` LRU (16 entradas) en
  `Ed2kService` con `SharedOpenFile::read_exact_at` (`pread`/`read_at` en
  Unix), validación de path/tamaño/mtime, invalidación en
  `share_file`/`share_download`/`unshare_file`, `upload_block_to_peer_cached`
  con buffer de lectura reutilizado por conexión y sin clonar `SharedFile`
  ni abrir el fichero por bloque.
- **Tests**: **614** (+8: 4 de caché LRU/lectura concurrente/LRU/EOF y 4 de
  servicio de reutilización, fichero modificado y cambio de path,
  descompartir y peers concurrentes); `fmt`/tests/`./tests/all.sh`/`clippy
  -D warnings` verdes.
- **Release**: `v0.5.90` publicada en GitHub (commit `9a27b66`, tag anotado,
  CI verde `53202126751`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `8e6b7d00b1fcbc73fb7b82b303c6e4696465c2c90714cfa314a96aa9d1e6069f`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `63654d9f1d1bb527b9d4dad63b469ab51a27f53653ed3dc2088cd866b57dda54`,
  backups binario prev98/prev99 y config prev97/prev98): servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:0`, `Disk free: 397.47
  GB`, `Write limit: unlimited`).

## Handoff post-v0.5.89 — caché de hasheset eDonkey (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.89` y cierre documental;
  **606 tests** en `main`; tag anotado `v0.5.89` publicado; tarea
  `OPT-HASHSET-CACHE` completada y quedan 6 tareas `- [ ]` activas en
  `NEXT.md`.
- **Cambio**: `hash_file_parts` devuelve hash completo y MD4 de partes con un
  buffer reutilizable; `SharedFolders` persiste las partes en `shared_hashes.state`
  (`LPHFSH2`, legacy `LPHFSH1` sin partes) y las siembra en
  `Ed2kService::share_file_with_hashes`; `SharedFile` cachea
  `Arc<[[u8; 16]]>` validado por path/tamaño/mtime, invalida al cambiar y
  atiende `OP_HASHSETREQUEST` sin releer el fichero.
- **Tests**: **606** (+3: caché/invalidación, `OP_HASHSETREQUEST` con caché
  en servicio y decodificación `LPHFSH1`; ampliados partes/hashset/sidecar);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- **Release**: `v0.5.89` publicada en GitHub (commit `42d8364`, tag anotado,
  CI verde `53200824539`) con paquete `lphant-engine-20270101.tar.gz`
  (SHA-256
  `1353c293787be6cb74db1324dca2b09c2f34747495b1d56062d06724eb4ce0b4`);
  desplegada en `opi5` (ARM64, binario SHA-256
  `21dc6ff8ac8a0a377ddf2b285a91d0785ef0086be76f0cdc9cdec401bc8573f5`,
  backups binario prev97/prev98 y config prev96/prev97): servicio activo, web
  302 `/login` (IPv4/IPv6), `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant_status` por MCP OK (`HighID: True`, `Shared offered: 5`,
  `Kad shared: 5 source(s), 29 keyword(s)`, `Uploaded:327680`, `Startup diag:
  shared cache exact=4 grace=1 miss=0 deferred=0; hashed 0 in 0 ns; bt
  restore 44.7 ms (1 torrent(s), state initializing=1, settled 249.1 ms)`).

## Handoff post-v0.5.88 — verificación final OPT-* (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.88` y cierre documental;
  **603 tests** en `main`; tag anotado `v0.5.88` publicado; **cola activa de
  `NEXT.md` vacía** (optimización OPT-* cerrada).
- **Cambio**: verificación final en `opi5` de CPU, RSS, `MemoryCurrent`,
  `read_bytes` tras reinicio, `/metrics`, `status`, API v1, MCP y backups;
  actualización de `analysis/amule-transmission-study.md`; sin cambios de
  código de producción.
- **Tests**: **603** (sin cambios de código; `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes).
- **`opi5`**: binario ARM64 `0.5.88` desplegado (SHA-256
  `c3908438ce8b4371cf773921a5c35805d752487a9809d7b4811174390f50f038`,
  backups prev96/prev97) con `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256 `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `lphant_status` por
  MCP OK (`HighID: True`, `Shared offered: 4`, `Kad shared: 4 source(s), 21
  keyword(s)`, seeding activo `Uploaded:1376256`/`Upload Speed:226851`).
  Reinicio medido: `MemoryCurrent` 13,991,936 B a 1 s y 21,291,008 B a 10 s,
  VmRSS 20,420 kB, 16 hilos (8 `lphant-bt`; 4 tras asentarse), CPU 0.44 s/5 s,
  `read_bytes` 5,386,240 B a 1 s y 8,220,672 B a 10 s; backups podados
  prev96/prev97.

## Handoff post-v0.5.87 — workers Tokio/librqbit acotados (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.87` y cierre documental;
  **603 tests** en `main`; tag anotado `v0.5.87` publicado.
- **Cambio**: nueva clave `BTWorkerThreads` (`int`, default `4`, rango
  `2..=4`, grupo **BitTorrent**, 54 claves), `resolve_worker_threads` +
  `BtConfig::worker_threads`/`BtSession::worker_threads()`; el runtime Tokio
  usa `worker_threads(n)`, `max_blocking_threads(n)` y nombre `lphant-bt`, y
  librqbit recibe `runtime_worker_threads = Some(n)`.
- **Tests**: **603** (+1: clamp `2..=4` y runtime con 2 workers); `fmt`/
  tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- **`opi5`**: binario ARM64 `0.5.87` desplegado (SHA-256
  `044c6d59e7ca3784ceaab856dad4dbcf040b22a681d3f89ee7a36b4e08d2e5fe`,
  backups prev95/prev96) con `config.xml` intacto (`IPFilterEnabled=False`,
  sin `BTWorkerThreads` -> default 4, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `lphant_status` por
  MCP OK (`HighID: True`, `Shared offered: 4`, `Kad shared: 4 source(s), 21
  keyword(s)`, seeding activo `Uploaded:458752`/`Upload Speed:97178`). Hilos
  `23 -> 16` tras asentarse (`14 -> 8` `lphant-bt`/`tokio-rt-worker`; 4
  workers + 4 blocking), VmRSS 23,040 -> 17,220 kB a 2 s (20,500 kB a ~8 s),
  `MemoryCurrent` 544,890,880 B antes -> 41,750,528 B a 2 s (47,980,544 B a
  ~8 s), CPU 1.23 s/5 s, `read_bytes` delta 1,884,160 B/5 s; backups podados
  prev95/prev96.

## Handoff post-v0.5.86 — socket de control/MCP resiliente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.86` y cierre documental;
  **602 tests** en `main`; tag anotado `v0.5.86` publicado.
- **Cambio**: nuevo `lphant_core::control` (`connect_with_retry`, `request`,
  riesgos reintentables, slices de 100 ms y reintento cada 25 ms) que agota
  con `TimedOut` limpio en vez de `Resource temporarily unavailable (os error
  11)`; `daemon::serve` usa hilo aceptador dedicado y un hilo lector/escritor
  por conexión que encola órdenes al bucle principal, sin bloquear el `tick`
  con clientes lentos; `ensure_not_running` no borra el socket de un daemon
  ocupado; CLI/MCP/web comparten el cliente.
- **Tests**: **602** (+6: 3 core de errores reintentables/slices/timeout
  limpio; 2 CLI de 16 clientes concurrentes y cliente inactivo sin bloquear
  el bucle principal; 1 web de 8 reenvíos concurrentes con respuestas
  lentas); `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- **`opi5`**: binario ARM64 `0.5.86` desplegado (SHA-256
  `c0875f7e4960d318d47d70adfb55ae985bd739daf26def29336236fc899a6f4d`,
  backups prev94/prev95) con `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256 `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `lphant_status` por
  MCP OK (`HighID: True`, `Shared offered: 4`, `Kad shared: 4 source(s), 21
  keyword(s)`). `MemoryCurrent` 995,680,256 B antes del despliegue y
  35,749,888 B a 2 s tras reiniciar (VmRSS 22,428 kB, 16 hilos, `read_bytes`
  22,466,560 B); backups podados prev94/prev95.

## Handoff post-v0.5.85 — instantánea única BitTorrent por tick (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.85` y cierre documental;
  **596 tests** en `main`; tag anotado `v0.5.85` publicado.
- **Cambio**: `Session::tick` toma una sola instantánea de `BtSession::list()`
  y la comparte con ratio de siembra, seed idle, copy incoming, script de
  finalización, totales de subida, límites de velocidad, emparejamiento
  automático, restauración/attachments y snapshot web; `BtSession` añade
  `list_calls`, `enforce_seed_ratio_from`, `transfer_activity_from` y
  `downloaded_and_checked_bytes`; el refresco de fondo web ya no lista BT.
- **Tests**: **596** (+1 CLI de instantánea única y vista inyectada en web;
  cobertura de ratio desde snapshot sin `list()` extra); `fmt`/tests/
  `./tests/all.sh`/`clippy -D warnings` verdes.
- **`opi5`**: binario ARM64 `0.5.85` desplegado (SHA-256
  `8611dd18630b5167e7db34675027a185fb0f2087788303fd5ca3d7a1ab18cbb5`,
  backups prev93/prev94) con `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256 `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `lphant_status` por
  MCP OK. `MemoryCurrent` medido: 985,407,488 B antes del despliegue y
  49,811,456 B a 1 s tras reiniciar (VmRSS 19,624 kB, 21 hilos), con
  `Startup diag: shared cache exact=3 grace=1 miss=0 deferred=0; hashed 0 in
  0 ns; bt restore 49.2 ms (1 torrent(s), state initializing=1, settled
  252.8 ms)`, `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)` y
  `HighID: True`; backups podados prev93/prev94.

## Handoff post-v0.5.84 — liberar page cache tras hashes grandes (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.84` y cierre documental;
  **595 tests** en `main`; tag anotado `v0.5.84` publicado.
- **Cambio**: nuevo `lphant_core::page_cache` (`advise_sequential`/
  `advise_dontneed`, umbral 16 MiB, `cfg(unix)` con no-op seguro fuera de
  Unix); `ed2k::hash_file` aplica `POSIX_FADV_SEQUENTIAL` antes de leer y
  `POSIX_FADV_DONTNEED` al terminar ficheros grandes, sin cambiar contenido ni
  descriptores abiertos y sin afectar seeding.
- **Tests**: **595** (+4: umbral, avisos sobre fichero real, mapeo de errores
  POSIX y hash grande por la ruta con avisos); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- **`opi5`**: binario ARM64 `0.5.84` desplegado (SHA-256
  `323cb27f3c0f8096814bd16f48a511595530b1026ce23af0e6e09739a18ad481`,
  backups prev92/prev93) con `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256 `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `lphant_status` por
  MCP OK. `MemoryCurrent` medido: 804,921,344 B antes del despliegue y
  91,758,592 B a 30 s tras reiniciar (pico 95,207,424 B; 112,021,504 B tras la
  poda de backups), con `read_bytes` 76,541,952 B, `Startup diag: shared cache
  exact=3 grace=1 miss=0 deferred=0; hashed 0 in 0 ns; bt restore 64.9 ms
  (1 torrent(s), state initializing=1, settled 269.1 ms)`, `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)` y `HighID: True`; backups podados
  prev92/prev93.

## Handoff post-v0.5.83 — arreglo de rehash al reiniciar (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.83` (commit `fced791`, CI
  verde `53146356526`) y cierre documental; **591 tests** en `main`; tag
  anotado `v0.5.83` publicado.
- **Cambio**: `SharedFolders` acepta el hash cacheado para el mismo
  `path+size` cuando el `mtime` fue tocado por una restauración de BitTorrent
  (activa o en los 120 s tras asentarse, cubriendo full checks lentos), y el
  arranque valida `.bitv` de librqbit frente a su `.torrent`
  (`inspect_fastresume_bitv`/`BtSession::fastresume_report`, log `bt restore:
  ... fastresume bitv valid=... invalid=...`).
- **Tests**: **591** (+4: validez `.bitv`, fastresume tras toque de `mtime`,
  gracia de `SharedFolders` con restore lento y matriz de ventanas de gracia);
  `fmt`/tests/`./tests/all.sh`/`clippy -D warnings` verdes.
- **`opi5`**: binario ARM64 `0.5.83` desplegado (SHA-256
  `5753a267fef0a041e7dd1db714999a0b2fe0a3eea893fc3751107c281fd73721`,
  backups prev91/prev92) con `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256 `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `lphant_status` por
  MCP OK, `read_bytes` 48,357,376 B a 1 s y 55,451,648 B a 5 s tras el
  reinicio (< 2 GB), CPU 1 s a 5 s, `bt restore: 69 ms ... fastresume bitv
  valid=1 invalid=0` (settled 293.9 ms), `shared cache exact=3 grace=1
  miss=0 deferred=0; hashed 0 in 0 ns`, `Shared offered: 4` y `Kad shared:
  4 source(s), 21 keyword(s)`; backups podados prev91/prev92.

## Handoff post-v0.5.82 — instrumentación de arranque (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.82` (commit `207df90`, CI
  verde `53144003680`) y cierre documental; **587 tests** en `main`; tag
  anotado `v0.5.82` publicado.
- **Release**: `v0.5.82` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `1de7270d454b3627d9e90ee52021af6a9546fd47c2cb32a30e03fbd3801ef2a5`);
  instrumentación de arranque (`Session::startup_diag`) para decisiones de
  caché de `SharedFolders` (exacta/gracia/miss/defer), bytes y tiempo
  hasheados y tiempo/estado de restauración BitTorrent en `status`
  (`Startup diag:`), `/metrics` y `/api/status` (`startup_diag`), con logs
  `shared cache:`/`shared hash:`/`bt restore:`.
- **Tests**: **587** (+2: caché/gracia y bytes/tiempo hasheados; restauración
  BitTorrent con tiempo y estado inicial); `fmt`/tests/`./tests/all.sh`/
  `clippy -D warnings` verdes.
- **`opi5`**: binario ARM64 `0.5.82` desplegado (SHA-256
  `5b0cbec0b402878827295e48cfa158d77a18afd00419d6939edf34806c12b1a9`,
  backups prev90/prev91) con `config.xml` intacto (`IPFilterEnabled=False`,
  SHA-256 `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `lphant_status` por
  MCP OK y `Startup diag` visible (`exact=3 grace=1 miss=0 deferred=0`,
  `hashed 0 in 0 ns`; BT restore 290.3 ms, `initializing=1`, settled
  495.0 ms); backups podados prev90/prev91. Cola de optimización `OPT-*`
  pendiente.

## Handoff post-v0.5.81 — cierre final del roadmap (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.81` (commit `79741fa`, CI
  verde `53135749826`) y cierre documental; **585 tests** en `main`; tag
  anotado `v0.5.81` publicado; cola activa de `NEXT.md` vacía.
- **Release**: `v0.5.81` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `165e4a0f0294da7a0dae07bc19e1ef6a12c1720bfd96008205bb8b775eb1c021`);
  auditoría final del roadmap: documentación coherente,
  `analysis/amule-transmission-study.md` actualizado, `status`/`/metrics`/API
  `/api/v1` y MCP verificados, `rust/` no trackeado.
- **`opi5`**: binario ARM64 `0.5.81` desplegado (SHA-256
  `8c7205b61f88951f63cd1393b57ff90de9258bc8b8f6df28770d617f52be8d70`,
  backup `prev90`) con `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `HighID: True`,
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free:
  399.82 GB`, `Write limit: unlimited` y `lphant_status` por MCP OK; backups
  podados prev89/prev90. **Roadmap completado; no quedan tareas pendientes.**

## Handoff post-v0.5.80 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.80` (commit `f297df0`, CI
  verde `53134977242`) y cierre documental; **585 tests** en `main`; tag
  anotado `v0.5.80` publicado.
- **Release**: `v0.5.80` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `66f11a158314f52458cc9c718ace4cba9495c56b2796d7c14a2ba6219af8fa1f`);
  A4AF mínimo en eDonkey: un peer encolado sin bloque/parte útil o con el
  fichero sin fuentes activas reutiliza su conexión TCP para otro fichero
  pendiente con fuente común, con límite de 2 swaps por peer y sin tocar la
  cola justa de subida. Alcance secuencial sin descarga simultánea
  multi-fichero ni transferencia de cola en servidor.
- **`opi5`**: binario ARM64 `0.5.80` desplegado (SHA-256
  `10990047927d58798f5d02a367e3ff06592f66926a396ce4461983a0d670e59a`,
  backup `prev89`) con `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `HighID: True`,
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free:
  399.82 GB`, `Write limit: unlimited` y `lphant_status` por MCP OK; backups
  podados prev88/prev89.

## Handoff post-v0.5.79 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.79` (commit `4b559ab`, CI
  verde `53133636612`) y cierre documental; **579 tests** en `main`; tag
  anotado `v0.5.79` publicado.
- **Release**: `v0.5.79` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `d9b04a1f5878e884fe3f40d09da5b6f476a52864df057d618f0c928c84ed6ca5`);
  el listener TCP de subida eDonkey usa dual-stack IPv6/IPv4 (`*:4662`, con
  fallback IPv4) y normaliza peers IPv4-mapped antes de aplicar
  `IpFilter`/reputación, manteniendo `Hello`/uploads IPv4. Límite: eDonkey no
  transporta direcciones IPv6 nativas (solo TCP directo sujeto al IP filter
  IPv6).
- **`opi5`**: binario ARM64 `0.5.79` desplegado (SHA-256
  `32d682f371b1edb3ebfae0fd761df6211f59d822037517cd2d1226e92a53ed60`,
  backup `prev88`) con `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login` (IPv4/IPv6), `HighID: True`,
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free:
  399.86 GB`, `Write limit: unlimited` y `lphant_status` por MCP OK; backups
  podados prev87/prev88.

## Handoff post-v0.5.78 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.78` (commit `0f2165f`, CI
  verde `53132528031`) y cierre documental; **574 tests** en `main`; tag
  anotado `v0.5.78` publicado.
- **Release**: `v0.5.78` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `03c994288bd461a56ffa263bd321d35d7aebf9d984c24a8a2e43517beff94d41`);
  expone el callback LowID existente en CLI (`callback <client-id-u32|hex>`)
  y API REST (`POST /api/v1/callback/{client-id}`), con validación de
  `CallBackRequested` (IP/puerto no nulos), `<ip>:<puerto>` y error sin
  servidor; NAT-T completo (agujeros UDP/buddy) queda fuera de alcance.
- **`opi5`**: binario ARM64 `0.5.78` desplegado (SHA-256
  `a53cd7dddc1fede79ee827ec0abdc65f6ecd1ff7cf2fc73d66939916361ab7f4`,
  backup `prev87`) con `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login`, `HighID: True`, `Shared offered:
  4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.9 GB`,
  `Write limit: unlimited` y `lphant_status` por MCP OK; backups podados
  prev86/prev87.

## Handoff post-v0.5.77 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.77` (commit `f39a933`, CI
  verde `53131425476`) y cierre documental; **569 tests** en `main`; tag
  anotado `v0.5.77` publicado.
- **Release**: `v0.5.77` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `3e21ed9276bd327d9ac02366ddb7fa2983948fd95f7e6ec0cf356fc06e163eb2`);
  `PreallocateFiles` (default `False`, grupo **Files**, 53 claves) para
  preasignar `.part`/híbridos nuevos con `posix_fallocate` y fallback sparse
  seguro, sin afectar reanudación, fastresume, cancelación ni límites de
  disco.
- **`opi5`**: binario ARM64 `0.5.77` desplegado (SHA-256
  `fbc9010d21678979939c7911c2c1978a1df2c596d86b5965c515c39e69cd4318`,
  backup `prev86`) con `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login`, `HighID: True`, `Shared offered:
  4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.93 GB`,
  `Write limit: unlimited` y `lphant_status` por MCP OK; backups podados
  prev85/prev86.

## Handoff post-v0.5.76 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.76` (commit `d3e0ad6`, CI
  verde `53130023686`) y cierre documental; **563 tests** en `main`; tag
  anotado `v0.5.76` publicado.
- **Release**: `v0.5.76` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `fc2ab4ef9ad7cd42ceeb8ca0acba1137581005c7bd89d3bc264092aeedc95e56`);
  límite de escritura compartido `MaxWriteRate` (KB/s, `0` = ilimitado)
  para descargas eDonkey e híbridas eDonkey/BitTorrent, visible en
  `status`/`/metrics`/`/api/status`; alcance documentado (torrents nativos de
  librqbit no interceptados).
- **`opi5`**: binario ARM64 `0.5.76` desplegado (SHA-256
  `35d7ae3866e2de5c0e2a4f7b62ec204ab2b92b2562729c637066de646c37877c`,
  backup `prev85`) con `config.xml` intacto (`IPFilterEnabled=False`, SHA-256
  `3d44cf3466f3a83aa796f3fcd03643e079a19e4b90ccac67b7ba436c234d7b3e`),
  `lphant.service` activo, web 302 `/login`, `HighID: True`, `Shared offered:
  4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.97 GB`,
  `Write limit: unlimited` y `lphant_status` por MCP OK; backups podados
  prev84/prev85.

## Handoff post-v0.5.75 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.75` (commit `e5d50b9`, CI verde
  `53128806849`) más el cierre documental; tag anotado `v0.5.75` publicado.
- **Tests**: **558** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.75` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `74d5d81f9df805634f2a84df9be4f39957371ef7ccc41b735279af348e1e8172`);
  Kad UDP dual-stack IPv6/IPv4 `[::]:puerto` con fallback IPv4 y
  normalización de direcciones IPv4-mapped para fuentes/contactos.
- **`opi5`**: binario ARM64 `0.5.75` desplegado (SHA-256
  `e28a1ff63efc23f9018320279a336aff162dde4d4831661187a8d3d6503b6eae`,
  backup `/home/pi/lphant-engine.bak-0.5.74-prev84`), `lphant.service` activo,
  Kad escuchando en `[::]:4672` dual-stack, web 302 `/login`, `HighID: True`,
  `config.xml` intacto (`IPFilterEnabled=False`), `Shared offered: 4`,
  `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free: 399.97 GB`,
  `lphant_status` por MCP OK, backups podados prev83/prev84.

## Handoff post-v0.5.74 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.74` (commit `5b00657`, CI verde
  `53127978915`) más el cierre documental; tag anotado `v0.5.74` publicado.
- **Tests**: **555** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.74` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `349cfa2364f54059f96208d09d1ef54ff70143b50473772041acb4088cf083a9`);
  listener web dual-stack IPv6/IPv4 con `SO_REUSEADDR` y fallback IPv4
  (`v0.5.73` fue la entrega inicial; `v0.5.74` corrige el fallback a IPv4 al
  reiniciar con conexiones en `TIME_WAIT`).
- **`opi5`**: binario ARM64 `0.5.74` desplegado (SHA-256
  `c9f3a7e1107e895f4f09eb54622444b142f1aa972d7160db0678fb980370b16a`,
  backup `/home/pi/lphant-engine.bak-0.5.73-prev83`), `lphant.service` activo,
  listener `*:4711` (`[::]:4711`) dual-stack con web 302 `/login` por IPv4 e
  IPv6, `HighID: True`, `config.xml` intacto (`IPFilterEnabled=False`),
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free:
  399.99 GB`, `lphant_status` por MCP OK, backups podados prev82/prev83.

## Handoff post-v0.5.72 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.72` (commit `06bedc9`, CI verde
  `53125998329`) más el cierre documental; tag anotado `v0.5.72` publicado.
- **Tests**: **554** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.72` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `f7c8431f8865695bfd29f45f5bbcbbe8d577f69432ed41c7d10b899a8bbe420d`);
  API REST `/api/v1` ampliada con prioridad de compartidos, servidores y
  configuración limitada.
- **`opi5`**: binario ARM64 `0.5.72` desplegado (SHA-256
  `b7b6a16c84ba9aab9943128f00895fa55a0e589c0b373690ecb9d718e3f86a64`,
  backup `/home/pi/lphant-engine.bak-0.5.71-prev81`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, `config.xml` intacto
  (`IPFilterEnabled=False`), `Shared offered: 4`, `Kad shared: 4 source(s), 21
  keyword(s)`, `Disk free: 401.49 GB`, `lphant_status` por MCP OK, backups
  podados prev80/prev81.

## Handoff post-v0.5.71 — estado para el siguiente agente (2027-01-01)

- **Repositorio**: `main` con la release `v0.5.71` (commit `c70f0e8`, CI verde
  `53124864372`) más el cierre documental; tag anotado `v0.5.71` publicado.
- **Tests**: **551** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.71` publicada en GitHub con paquete
  `lphant-engine-20270101.tar.gz` (SHA-256
  `6bf33518d140461dbc4aa34b22f38171be7a22540e560034ecc5625bd2151c7f`);
  API REST `/api/v1` de control autenticada reutilizando `/control`.
- **`opi5`**: binario ARM64 `0.5.71` desplegado (SHA-256
  `431307eeada8fd1f4bfad683abf977512a423a884082454aa57ea8408b39c99c`,
  backup `/home/pi/lphant-engine.bak-0.5.70-prev80`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, `config.xml` intacto,
  `Shared offered: 4`, `Kad shared: 4 source(s), 21 keyword(s)`, `Disk free:
  401.54 GB`, `lphant_status` por MCP OK, backups podados prev79/prev80.

## Handoff post-v0.5.70 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.70` (commit `6a28c97`, CI verde
  `52853040261`) más el cierre documental; tag anotado `v0.5.70` publicado.
- **Tests**: **548** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.70` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `588cc2b6f1366ebe366124fab2205e9f15ee8d3066e130cf73510c572e8b7b1d`);
  listener BitTorrent dual-stack IPv6/IPv4 con fallback IPv4.
- **`opi5`**: binario ARM64 `0.5.70` desplegado (SHA-256
  `9a3e379a10fb3c83afdf200ebdd2ef762fee437f5fd95b9ea8f1093dca58adc2`,
  backup `/home/pi/lphant-engine.bak-0.5.69-prev79`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.24 GB`, backups podados prev78/prev79.

## Handoff post-v0.5.69 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.69` (commit `92d2e79`, CI verde
  `52851799962`) más el cierre documental; tag anotado `v0.5.69` publicado.
- **Tests**: **547** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.69` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `081d7e97eee16ab3f7bcd2c3931445fdb3e7422284d46fd60b504d479456a69f`);
  `BTCompletedScript`, `BTAutostartTorrents` en `bt add`, 51 claves config.
- **`opi5`**: binario ARM64 `0.5.69` desplegado (SHA-256
  `e7eed63c767f51a2fd7e3c79309b093e3fb3c8595d071ac072099a85e3ab454c`,
  backup `/home/pi/lphant-engine.bak-0.5.68-prev78`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.26 GB`, backups podados prev77/prev78.

## Handoff post-v0.5.68 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.68` (commit `3fa81c5`, CI verde
  `52850754955`) más el cierre documental; tag anotado `v0.5.68` publicado.
- **Tests**: **546** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.68` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `7247128fc053dff475baf8d376d568e504733c38fa3e9c9e037f8064e06a5629`);
  `BTSeedIdleTimeout` y 50 claves de configuración.
- **`opi5`**: binario ARM64 `0.5.68` desplegado (SHA-256
  `e7b70eace656067875919e8ec5264b74c9b7ffe8dd00d357123d6f5606155dc0`,
  backup `/home/pi/lphant-engine.bak-0.5.67-prev77`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.3 GB`, backups podados prev76/prev77.

## Handoff post-v0.5.67 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.67` (commit `21f2d5c`, CI verde
  `52849755643`) más el cierre documental; tag anotado `v0.5.67` publicado.
- **Tests**: **545** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.67` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `dca5ae485fe9c9a3cf5f3556d45f274a945c52b77e667199f8af63cf0923b8a2`);
  `BTCopyToIncoming` copia torrents completados a `SharedFolders[0]`.
- **`opi5`**: binario ARM64 `0.5.67` desplegado (SHA-256
  `0672beeeb7e89e11a78210373a5fa5d62d0739292d1af764ae4eb6ddb083fe8e`,
  backup `/home/pi/lphant-engine.bak-0.5.66-prev76`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.33 GB`, backups podados prev75/prev76.

## Handoff post-v0.5.66 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.66` (commit `239418e`, CI verde
  `52848597022`) más el cierre documental; tag anotado `v0.5.66` publicado.
- **Tests**: **544** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.66` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `beba19d2ab38d29ae664fbe4fae19b2a384ff363418e0710f785dbbf97f63e4d`);
  PCP RFC 6887 y fallback NAT-PMP → PCP → UPnP.
- **`opi5`**: binario ARM64 `0.5.66` desplegado (SHA-256
  `ed4b97a2bf8de8d3a8a6e3b24ce370cbee7caf63fb31f1f72ae53f2e6641736f`,
  backup `/home/pi/lphant-engine.bak-0.5.65-prev75`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.37 GB`, backups podados prev74/prev75.

## Handoff post-v0.5.65 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.65` (commit `a528b0f`, CI verde
  `52847429171`) más el cierre documental; tag anotado `v0.5.65` publicado.
- **Tests**: **542** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.65` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `b807fa596c8b1289c7f0277cd72e9fd2f5071e8a6416230b2d9f951509abc44b`);
  persistencia de notas en `file_notes.state`.
- **`opi5`**: binario ARM64 `0.5.65` desplegado (SHA-256
  `4e9b3345dd5e252ca5e277a604f63764eb67e86034949aca00432f5de7f926b2`,
  backup `/home/pi/lphant-engine.bak-0.5.64-prev74`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.4 GB`, backups podados prev73/prev74.

## Handoff post-v0.5.64 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.64` (commit `d35c284`, CI verde
  `52846218927`) más el cierre documental; tag anotado `v0.5.64` publicado.
- **Tests**: **541** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.64` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `a9cd67d73774693f94baba6a2135a661fc3e1b226c5696af1cded3c5d3ee079a`);
  notas Kad (`SEARCH/PUBLISH_NOTES`) y comando `kad notes`.
- **`opi5`**: binario ARM64 `0.5.64` desplegado (SHA-256
  `d7ac85065c59db1ea6f24b15708732d82c9437d3305ad9a2653e5d71ab965468`,
  backup `/home/pi/lphant-engine.bak-0.5.63-prev73`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.44 GB`, backups podados prev72/prev73.

## Handoff post-v0.5.63 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.63` (commit `d4570e7`, CI verde
  `52845011768`) más el cierre documental; tag anotado `v0.5.63` publicado.
- **Tests**: **539** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.63` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `615747c2e88ee9d8c76789be9b48d415a04957c8eaa3e6ff96cc7845f20e9ec2`);
  comentarios/ratings eDonkey (`OP_FILEDESC`), persistencia `.part.met`,
  `setcomment`/`setrating`, nombres alternativos.
- **`opi5`**: binario ARM64 `0.5.63` desplegado (SHA-256
  `e7afd2efbb12d4f7ef4580aacff02c78b228777adc3975759fdd50787c595861`,
  backup `/home/pi/lphant-engine.bak-0.5.62-prev72`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.43 GB`, backups podados prev71/prev72.

## Handoff post-v0.5.62 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.62` (commit `b7a64a9`, CI verde
  `52843290853`) más el cierre documental; tag anotado `v0.5.62` publicado.
- **Tests**: **533** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.62` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `a07bb46038b163709089c881bb42ed43669c18df724a50754c757ee69b4dbf27`);
  descarga `Range` de compartidos en `/api/v1/shared/{hash}/content`.
- **`opi5`**: binario ARM64 `0.5.62` desplegado (SHA-256
  `208713677262461b1e701571cafdbf0ef365356b6f9fa9c497c057769e483ecd`,
  backup `/home/pi/lphant-engine.bak-0.5.61-prev71`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.47 GB`, backups podados prev70/prev71.

## Handoff post-v0.5.61 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.61` (commit `15926c1`, CI verde
  `52842073893`) más el cierre documental; tag anotado `v0.5.61` publicado.
- **Tests**: **532** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.61` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `6f5e79527a9c045f276d0a23ef243d9c17fbc0b7bbebb30461b77a61f585a037`);
  alias `/api/v1/status` y SSE `/api/v1/events`.
- **`opi5`**: binario ARM64 `0.5.61` desplegado (SHA-256
  `4bd5469ce8284619172663e516264ca1348298c386fae2e0b7f49f3090d8cea7`,
  backup `/home/pi/lphant-engine.bak-0.5.60-prev70`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.5 GB`, backups podados prev69/prev70.

## Handoff post-v0.5.60 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.60` (commit `e3357ae`, CI verde
  `52840814830`) más el cierre documental; tag anotado `v0.5.60` publicado.
- **Tests**: **531** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.60` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `f040e86ca3bcbd1c3fef169ebe31587f34aa7e3d54a74f385a7da9cf4d99e58f`);
  límites alternativos programables (`AltSpeedEnabled` + horario/días).
- **`opi5`**: binario ARM64 `0.5.60` desplegado (SHA-256
  `c78262b856e2bf96ace7a6786833ad012bea8eee5a904bd1d96bfe902abfef36`,
  backup `/home/pi/lphant-engine.bak-0.5.59-prev69`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.54 GB`, backups podados prev68/prev69.

## Handoff post-v0.5.59 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.59` (commit `25ad517`, CI verde
  `52839732419`) más el cierre documental; tag anotado `v0.5.59` publicado.
- **Tests**: **530** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.59` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `3ee21b9523ab48a7378560f194f61b81c575b31543daed3e16ffe1218342db93`);
  `BTWatchDir` + autoimportación de `.torrent` en `tick`.
- **`opi5`**: binario ARM64 `0.5.59` desplegado (SHA-256
  `88e1511b3b659dab0ec428402badbc49e95283decbaf2d68758cbb5592c1eb33`,
  backup `/home/pi/lphant-engine.bak-0.5.58-prev68`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.58 GB`, backups podados prev67/prev68.

## Handoff post-v0.5.58 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.58` (commit `a0e4e22`, CI verde
  `52838587326`) más el cierre documental; tag anotado `v0.5.58` publicado.
- **Tests**: **529** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.58` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `efd5b72cc5403af66f11eb64ea6d046811371a4337976539ed3d731f4f7c5e49`);
  límite de ratio de siembra `BTSeedRatio` aplicado en `tick`.
- **`opi5`**: binario ARM64 `0.5.58` desplegado (SHA-256
  `81eb7b970e074f1654254375367bdf79d670fa7ec00f7c1374e16585833fbe91`,
  backup `/home/pi/lphant-engine.bak-0.5.57-prev67`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.62 GB`, backups podados prev66/prev67.

## Handoff post-v0.5.57 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.57` (commit `55b3633`, CI verde
  `52837478246`) más el cierre documental; tag anotado `v0.5.57` publicado.
- **Tests**: **528** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.57` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `7a62cf3b95d090818777a2ae7bae782dfcbe7eabd27ed12cbb6af5bb9e643668`);
  `/metrics` Prometheus autenticado, disco/reputación en API+UI y
  `copy_snapshot` completo.
- **`opi5`**: binario ARM64 `0.5.57` desplegado (SHA-256
  `183ff0a025bb93b42c6cd06909d45d761f8bb6156c165898d6e219d7c295f549`,
  backup `/home/pi/lphant-engine.bak-0.5.56-prev66`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.65 GB`, backups podados prev65/prev66.

## Handoff post-v0.5.56 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.56` (commit `0e67bc1`, CI verde
  `52834812668`) más el cierre documental; tag anotado `v0.5.56` publicado.
- **Tests**: **526** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.56` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `e49af1e4fa30f360d0f264dc1bcb869f4e24051a1b1c08dad4dba46dd02bef87`);
  guard de espacio libre (`disk.rs`, reserva 16 MiB) y `Disk free` en status.
- **`opi5`**: binario ARM64 `0.5.56` desplegado (SHA-256
  `07cf2c27a4ad91e32484592e337c2157c0428476421854b6d817748d1d3010d5`,
  backup `/home/pi/lphant-engine.bak-0.5.55-prev65`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, `Disk free:
  404.69 GB`, backups podados prev64/prev65.

## Handoff post-v0.5.55 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.55` (commit `d3da3e4`, CI verde
  `52833723663`) más el cierre documental; tag anotado `v0.5.55` publicado.
- **Tests**: **524** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.55` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `16aecea8a9c8a1a7b992ff37dc8e6ec19a8a711311a07aa2c472b3d7fc581713`);
  `PeerReputation` (32%/ban 1 h) y filtrado global de fuentes/uploads.
- **`opi5`**: binario ARM64 `0.5.55` desplegado (SHA-256
  `907af3388c43f0b26f8422cd089fb19f8370f20491379a24bc4a7b9d0343269e`,
  backup `/home/pi/lphant-engine.bak-0.5.54-prev64`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, backups
  podados prev63/prev64.

## Handoff post-v0.5.54 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.54` (commit `e95ad37`, CI verde
  `52832323773`) más el cierre documental; tag anotado `v0.5.54` publicado.
- **Tests**: **520** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.54` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `c1b23a5322a1487a600da41a7668af17d17b9deda0e25b9f7966ecdb8dd53152`);
  `GlobalSourceScheduler` en `ed2k` y TTL 30 min Kad / 15 min UDP.
- **`opi5`**: binario ARM64 `0.5.54` desplegado (SHA-256
  `7aa5a55e90113374702e4e7d9eb7f0f388fd5c6fca020ffb917f0a9ea191a071`,
  backup `/home/pi/lphant-engine.bak-0.5.53-prev63`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto,
  `Shared offered: 3`, `Kad shared: 3 source(s), 19 keyword(s)`, backups
  podados prev62/prev63.

## Handoff post-v0.5.53 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.53` (commit `d3f4b2b`, CI verde
  `52818513638`) más el cierre documental; tag anotado `v0.5.53` publicado.
- **Tests**: **515** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes.
- **Release**: `v0.5.53` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `b0c96a7acd9da12726cf8330a4947e69b50c246b239aa275633225a183548ebd`);
  publicación de compartidos eDonkey (`OP_OFFERFILES`) y Kad (fuentes +
  keywords), `lphant-ipfilter` con recarga en caliente y `ipfilter`
  CLI/Status web, y `UserName` como nick real.
- **`opi5`**: binario ARM64 `0.5.53` desplegado (SHA-256
  `9a3174415a71dc8e90a058325dd02b26bbf89dca734275a28c9b4e2306678add`,
  backup `/home/pi/lphant-engine.bak-0.5.52-prev62`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto
  (`3d44cf34...c234d7b3e`, `IPFilterEnabled=False`), publicación verificada
  (`Shared offered: 3`; `Kad shared: 3 source(s), 19 keyword(s)`), backups
  podados prev61/prev62.
- **MCP**: 22 herramientas activas; recargable con `opencode reload`.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.52 — estado para el siguiente agente (2026-12-30)

- **Repositorio**: `main` con la release `v0.5.52` (commit `50551ce`, CI verde
  `52811203928`) más el cierre documental; tag anotado `v0.5.52` publicado.
- **Tests**: **502** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` verdes (clippy con `RUSTC` real por el
  shim local; CI Linux convencional verde).
- **Release**: `v0.5.52` publicada en GitHub con paquete
  `lphant-engine-20261230.tar.gz` (SHA-256
  `c860d291d3c09e64d228dd38153615909cff2fe7b2c445e69d98956724ae9f61`);
  nuevo crate `portmap` con NAT-PMP/UPnP IGD y estado en `status`/web.
- **`opi5`**: binario ARM64 `0.5.52` desplegado (SHA-256
  `581378ad1b95e5a3dc70ec6f3935fa517e35fa42d4213fe43b3190318aea12f1`,
  backup `/home/pi/lphant-engine.bak-0.5.51-prev61`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto
  (`3d44cf34...c234d7b3e`), NAT-PMP activo con gateway 192.168.2.1/local
  192.168.2.25/external 91.116.161.248 y puertos externos 4663/4673/51414,
  backups podados prev60/prev61.
- **MCP**: 22 herramientas activas; recargable con `opencode reload`.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.51 — estado para el siguiente agente (2026-12-28)

- **Repositorio**: `main` con la release `v0.5.51` (commit `5c1d4e6`, CI verde
  `52387988613`) más el cierre documental; tag anotado `v0.5.51` publicado.
- **Tests**: **485** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  **50/50** checks.
- **Release**: `v0.5.51` publicada en GitHub con paquete
  `lphant-engine-20261228.tar.gz` (SHA-256
  `d8850d2989dc2f7d8d3a7283f15f215aa42651e09a0dde7ddc11de26795c3ca2`);
  `/bittorrent` revertido a alias de Home, MCP 22 herramientas y reintentos de
  LowID mantenidos.
- **`opi5`**: binario ARM64 `0.5.51` desplegado (SHA-256
  `cc66efd4e42341a5b973d8772b788c480b0b2ea7b21bd30c3cc2543e0c9fa2a7`,
  backup `/home/pi/lphant-engine.bak-0.5.50-prev60`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto
  con `MaxUploadRate=1024` (`3d44cf34...c234d7b3e`), backups podados
  prev59/prev60.
- **MCP**: 22 herramientas activas; recargable con `opencode reload`.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.50 — estado para el siguiente agente (2026-12-28)

- **Repositorio**: `main` con la release `v0.5.50` (commit `f16dd9d`, CI verde
  `52385211746`) más el cierre documental; tags `v0.5.48`, `v0.5.49` y
  `v0.5.50` publicados.
- **Tests**: **485** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  **50/50** checks escritorio/móvil.
- **Releases**: `v0.5.48` reintentos LowID; `v0.5.49` MCP 22 herramientas;
  `v0.5.50` página **BitTorrent** dedicada. Paquete vigente
  `lphant-engine-20261228.tar.gz` (SHA-256
  `88ba66f691cec999c024fa6d43b6dc4897fdc264b43cb773c421cc0060fe1d0a`).
- **`opi5`**: binario ARM64 `0.5.50` desplegado (SHA-256
  `8a4bafe3d37cc7a44b47ab06ee5a585ca7cc24d0fe9b1c6bef0bac47ed9c1c5e`,
  backup `/home/pi/lphant-engine.bak-0.5.49-prev59`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `HighID: True`, cola vacía, `config.xml` intacto
  con `MaxUploadRate=1024` (`3d44cf34...c234d7b3e`), backups podados
  prev58/prev59.
- **MCP**: 22 herramientas activas en OpenCode (recargado con
  `opencode reload`).
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.47 — estado para el siguiente agente (2026-12-28)

- **Repositorio**: `main` con la release `v0.5.47` (commit `d4b16ec`, CI verde
  run `52372639246`) más el cierre documental; tag anotado `v0.5.47` publicado.
- **Tests**: **484** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.47` publicada en GitHub con paquete
  `lphant-engine-20261228.tar.gz` (SHA-256
  `ada3036b334690c3012e78690e3e1126969b945e6cfe89cfcb5c40224fa45563`);
  **Download all** en **Search**.
- **`opi5`**: binario ARM64 `0.5.47` desplegado (SHA-256
  `896b42a5eebfdda3569b5d6e1cfd72c0c791c259437746ab28721e511a6f928c`,
  backup `/home/pi/lphant-engine.bak-0.5.46-prev56`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto con `MaxUploadRate=1024`
  (`3d44cf34...c234d7b3e`), backups podados a prev55/prev56.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.46 — estado para el siguiente agente (2026-12-27)

- **Repositorio**: `main` con la release `v0.5.46` (commit `5e86fa4`, CI verde
  run `52172880508`) más el cierre documental; tag anotado `v0.5.46` publicado.
- **Tests**: **484** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.46` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `a9f740fd31d09a014566133971b1b23a3b7b960f7aa20c8dd430762ff1f954d4`);
  **Status** pulido (sin kicker, refresco cada 5 s).
- **`opi5`**: binario ARM64 `0.5.46` desplegado (SHA-256
  `0e6829d0538eee650767ae1871e76163370008e6162337e1e0863775bb3d2dc8`,
  backup `/home/pi/lphant-engine.bak-0.5.45-prev55`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto con `MaxUploadRate=1024`
  (`3d44cf34...c234d7b3e`), backups podados a prev54/prev55.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.45 — estado para el siguiente agente (2026-12-27)

- **Repositorio**: `main` con la release `v0.5.45` (commit `815bdee`, CI verde
  run `52170582922`) más el cierre documental; tag anotado `v0.5.45` publicado.
- **Tests**: **484** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.45` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `692e2ede3f13b9d7270b7390f37a0e4d18989f6de90068c6449e5b15838c238d`);
  **Servers** sin columnas Ping/Description y ancho mínimo 760px.
- **`opi5`**: binario ARM64 `0.5.45` desplegado (SHA-256
  `1ff9ecf380037c33c3ce0a81ab77b9f5eaf15241eb2cfd47fe8ba39cef107946`,
  backup `/home/pi/lphant-engine.bak-0.5.44-prev54`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto con `MaxUploadRate=1024`
  (`3d44cf34...c234d7b3e`), backups podados a prev53/prev54.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.44 — estado para el siguiente agente (2026-12-27)

- **Repositorio**: `main` con la release `v0.5.44` (commit `6aebded`, CI verde
  run `52167479149`) más el cierre documental; tag anotado `v0.5.44` publicado.
- **Tests**: **484** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.44` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `d03261120c708717c013805cf84b65382570191c0bdd3ed496b0216dab7071ba`);
  peers eDonkey esperan en cola hasta 300 s al recibir `QueueRanking`.
- **`opi5`**: binario ARM64 `0.5.44` desplegado (SHA-256
  `c6956655bae0f5084fb1ec0fc6dbe8fd2e46e789a17573aa2e9b3f6ed3e610b6`,
  backup `/home/pi/lphant-engine.bak-0.5.43-prev53`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto con `MaxUploadRate=1024`
  (`3d44cf34...c234d7b3e`), `HighID: True`, backups podados (máx. 2):
  `lphant-engine.bak-0.5.4{2,3}-prev{52,53}` y
  `config.xml.bak-0.5.4{2,3}-prev{52,53}`.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.43 — estado para el siguiente agente (2026-12-27)

- **Repositorio**: `main` con la release `v0.5.43` (commit `fc37e49`, CI verde
  run `52165517116`) más el cierre documental; tag anotado `v0.5.43` publicado.
- **Tests**: **483** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.43` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `b8429b2a6e0ed11a3fb51a5d5906d0b2d3c52930824288f5517ea1ab587cda03`);
  default `MaxUploadRate=1024` KB/s y `scripts/prune-opi5-backups.sh`.
- **`opi5`**: binario ARM64 `0.5.43` desplegado (SHA-256
  `840ef4b00307baf4942bd362e5b9bb316cf4c525a2fff099a186f030d1d453db`,
  backup `/home/pi/lphant-engine.bak-0.5.42-prev52`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto con `MaxUploadRate=1024`
  (`3d44cf34...c234d7b3e`), backups podados (máx. 2):
  `lphant-engine.bak-0.5.42-prev52` y `config.xml.bak-0.5.4{1,2}-prev{51,52}`.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.42 — estado para el siguiente agente (2026-12-27)

- **Repositorio**: `main` con la release `v0.5.42` (commit `2b0a1ea`, CI verde
  run `52150313162`) más el cierre documental; tag anotado `v0.5.42` publicado.
- **Tests**: **483** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.42` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `c599fd73e40898e62425008200bf330b3feb2d74dd0f80a51b9c6554ea360eed`);
  MCP ampliado a 16 herramientas.
- **`opi5`**: binario ARM64 `0.5.42` desplegado (SHA-256
  `8d7dddd3d93a4d31548a0647883420ed2b02b9ef294babaea396b02d0d7cc465`,
  backup `/home/pi/lphant-engine.bak-0.5.41-prev51`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` con `MaxUploadRate=1024`
  (`3d44cf34...c234d7b3e`), MCP verificado por SSH (16 tools).
- **Nota MCP**: las conexiones MCP ya abiertas en OpenCode mantienen la lista
  antigua de 8 herramientas hasta reconectar/recargar; las nuevas sesiones
  reciben las 16.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.41 — estado para el siguiente agente (2026-12-27)

- **Repositorio**: `main` con la release `v0.5.41` (commit `df7e27c`, CI verde
  run `52093138990`) más el cierre documental; tag anotado `v0.5.41` publicado.
- **Tests**: **482** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.41` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `481edc8ae8a5d3549be65c1d17595ebd445dd9b07184eb291e7b33dbbbe14cc3`);
  respaldo de fuentes `GlobalGetSources` UDP a todos los servidores cuando el
  conectado devuelve 0 fuentes.
- **`opi5`**: binario ARM64 `0.5.41` desplegado (SHA-256
  `80c0084acf2985525746d12757447571527caa13c899762801b47d42e1f5b2bb`,
  backup `/home/pi/lphant-engine.bak-0.5.40-prev50`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` con `MaxUploadRate=1024`
  (`3d44cf34...c234d7b3e`), MCP `lphant` operativo.
- **Descargas mitología**: el `.cbr` recibió fuente global
  `79.148.207.189:25871` y quedó en cola del peer (pos. 129, cuarentena 60 s);
  los 5 PDFs solo obtienen `168.46.0.0:4662` (filtrada) o ninguna; el `.epub`
  sin fuentes.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.40 — estado para el siguiente agente (2026-12-27)

- **Repositorio**: `main` con la release `v0.5.40` (commit `2f9aace`, CI verde
  run `52083103864`) más el cierre documental; tag anotado `v0.5.40` publicado.
- **Tests**: **480** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.40` publicada en GitHub con paquete
  `lphant-engine-20261227.tar.gz` (SHA-256
  `06339895352e643273a51dc25634139cb77c287aa092531cf566d81b4c4917a6`);
  servidor MCP real `lphant-engine --mcp` (stdio JSON-RPC, 8 herramientas).
- **MCP OpenCode**: servidor local `lphant` en
  `/home/zital/.config/opencode/opencode.json` usando
  `ssh -T pi@opi5 /usr/local/bin/lphant-engine --mcp --daemon-dir /run/lphant`;
  namespace `lphant` conectado en runtime y verificado (`status`, `shared`,
  `bittorrent_list`).
- **`opi5`**: binario ARM64 `0.5.40` desplegado (SHA-256
  `0f0d89f53c8502cd62c305c86dc5a5c832f180689ce2c2d3822e8cdd8b01c70c`,
  backup `/home/pi/lphant-engine.bak-0.5.39-prev49`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` con `MaxUploadRate=1024`
  (`3d44cf34...c234d7b3e`), `shared` con GTA ZIP + ISO.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.39 — estado para el siguiente agente (2026-12-26)

- **Repositorio**: `main` con la release `v0.5.39` (commit `4179ba1`, CI verde
  run `51976325009`) más el cierre documental; tag anotado `v0.5.39` publicado.
- **Tests**: **475** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.39` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `3a1187ac4a7c9d7799cc5a9a86b8e21e8feba95f04f95be974caa3ca5f9b7446`);
  **Uploading** de **Detalles** sincronizado cada segundo con la fila de
  **Home → Uploads**.
- **`opi5`**: binario ARM64 `0.5.39` desplegado (SHA-256
  `04fb073d68bd417e106441af54758b39dc874f0df5065756a40306cb566da4cf`,
  backup `/home/pi/lphant-engine.bak-0.5.38-prev48`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` con `MaxUploadRate=1024` (1 MB/s,
  SHA-256 `3d44cf34...c234d7b3e`, backups `config.xml.bak-before-uploadrate-1mb`
  y `config.xml.bak-0.5.38-prev48`), `shared` con los 4 ficheros a los ~2 s,
  torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.38 — estado para el siguiente agente (2026-12-26)

- **Repositorio**: `main` con la release `v0.5.38` (commit `538aadb`, CI verde
  run `51949049683`) más el cierre documental; tag anotado `v0.5.38` publicado.
- **Tests**: **475** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.38` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `a67528024ae648150dd6f6dc213063a292f0e58a7883e431077daa6ec88eecf0`);
  error de descarga solo en **Detalles**, fila principal de **Home** limpia.
- **`opi5`**: binario ARM64 `0.5.38` desplegado (SHA-256
  `f4233080e2cd2d02e2cad4841dc0d98f6eb79ceb1bcac3b7838e12a129c15a53`,
  backup `/home/pi/lphant-engine.bak-0.5.37-prev47`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.37-prev47`), `shared` con los 4 ficheros a los ~2 s,
  torrent GTA 100% en seeding. El borrado de ficheros descargados será manual
  (decisión del usuario: no añadir borrado con la X).
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.37 — estado para el siguiente agente (2026-12-26)

- **Repositorio**: `main` con la release `v0.5.37` (commit `cf40afb`, CI verde
  run `51945195473`) más el cierre documental; tag anotado `v0.5.37` publicado.
- **Tests**: **475** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.37` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `0eb6407038811627413db61f435672d32980e4381373a349bb6b0414e49e1fb5`);
  descargas desde **Search** consultan `GetSources` al instante y conservan
  errores de peers en cuarentena con reintento ajustado.
- **`opi5`**: binario ARM64 `0.5.37` desplegado (SHA-256
  `1f29f005e007b6bdf8736b98ed4dab200f5007e276ae80736d3ce6fa42faf7a5`,
  backup `/home/pi/lphant-engine.bak-0.5.36-prev46`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.36-prev46`), `shared` con los 4 ficheros a los ~2 s,
  torrent GTA 100% en seeding. Descarga MKV 1984 sigue en cola (`Ready`,
  `no sources yet`, 0 fuentes en servidor).
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.36 — estado para el siguiente agente (2026-12-26)

- **Repositorio**: `main` con la release `v0.5.36` (commit `0f8b364`, CI verde
  run `51921960162`) más el cierre documental; tag anotado `v0.5.36` publicado.
- **Tests**: **474** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  Home (1 s) OK.
- **Release**: `v0.5.36` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `abbeee33100581e1efb18404e3f9501ebd601a2bdc22a8bea8d641061a127435`);
  **Home** refresca cada 1 s con **Uploading** en vivo.
- **`opi5`**: binario ARM64 `0.5.36` desplegado (SHA-256
  `13cde7882d4fa8616292d7ec00572ea5192a36efd4c42e0b7159f6b0f9237896`,
  backup `/home/pi/lphant-engine.bak-0.5.35-prev45`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.35-prev45`), `shared` con los 4 ficheros a los ~2 s,
  torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.35 — estado para el siguiente agente (2026-12-26)

- **Repositorio**: `main` con la release `v0.5.35` (commit `e388dfa`, CI verde
  run `51920467306`) más el cierre documental; tag anotado `v0.5.35` publicado.
- **Tests**: **474** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  Home escritorio/móvil OK.
- **Release**: `v0.5.35` publicada en GitHub con paquete
  `lphant-engine-20261226.tar.gz` (SHA-256
  `558aaa4325f2e08bb3d34f6f9fe827021321c907fa6fc55c51fe0de3395d068e`);
  **Home → Uploads** con columna **Uploading** (velocidad) en lugar de
  **Uploaded** (total sigue en **Files**).
- **`opi5`**: binario ARM64 `0.5.35` desplegado (SHA-256
  `616cf8ca1b2230f89765d8b7cb0a5b8acfc28a4b245dda5a79ff386b4f1e45de`,
  backup `/home/pi/lphant-engine.bak-0.5.34-prev44`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.34-prev44`), `shared` con los 4 ficheros a los ~2 s
  (GTA ISO cacheado), torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.34 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` con la release `v0.5.34` (commit `f14709f`, CI verde
  run `51860473526`) más el cierre documental `cb5453f` (CI verde run
  `51860848305`); tags `v0.5.33` y `v0.5.34` publicados.
- **Contexto de commits recientes** (2026-12-25/26):
  `9a26a2c` Home Add sin desplegables · `aa893b0` Search simplificado ·
  `7579c90` iconos de orden en Search · `531d04c` Files sin caché/refresco 5 s ·
  `1720307` SharedFolders caché + hash en segundo plano · `d6082ce` Config
  simplificada · `f14709f` caché tolerante al `mtime` de reinicio.
- **Tests**: **473** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  Config e i18n 26/26 OK.
- **Release**: `v0.5.34` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `5d9afe958311bc6851398f6477872f6226e8cdbb80476acd9456d7c17f522473`);
  **Config** simplificada (`v0.5.33`) y caché de `SharedFolders` tolerante al
  `mtime` tocado por torrents al reiniciar.
- **`opi5`**: binario ARM64 `0.5.34` desplegado (SHA-256
  `00fe58ee05e66af923191d8241584a9ca8e8cabe87bb89b670e7ded79b6520cf`,
  backup `/home/pi/lphant-engine.bak-0.5.33-prev43`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.33-prev43`), `shared` muestra los **4** ficheros
  (ZIP, GTA ISO, CBR, Ubuntu ISO) a los ~2 s con caché de 4 entradas; torrent
  GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.32 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` con la release `v0.5.32` (commit `1720307`, CI verde
  run `51844684003`) más el cierre documental; tags anotados `v0.5.31` y
  `v0.5.32` publicados.
- **Tests**: **473** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  Files (fichero nuevo por auto-refresh) y Search OK.
- **Release**: `v0.5.32` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `4530b3864f975ca366e0641fe739dfae72d448cf5812ec18e3aaa0b455089400`);
  `SharedFolders` comparte ficheros grandes cacheados en el primer escaneo y
  hashea los nuevos en segundo plano sin bloquear el resto; **Files** sin caché
  y con auto-refresco cada 5 s.
- **`opi5`**: binario ARM64 `0.5.32` desplegado (SHA-256
  `237cc5e354cb6cc82afa024a9a97c4d1b2b38c05d66e8d35792ed5ba401ae049`,
  backup `/home/pi/lphant-engine.bak-0.5.31-prev41`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.31-prev41`), torrent GTA 100% en seeding;
  `shared` muestra al instante ZIP/CBR/Ubuntu ISO cacheados y el GTA ISO se
  hashea en segundo plano para cachearse.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.30 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` con la release `v0.5.30` (commit `7579c90`, CI verde
  run `51835789427`) más el cierre documental; tag anotado `v0.5.30` publicado.
- **Tests**: **472** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  Search escritorio/móvil OK.
- **Release**: `v0.5.30` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `47c56a5f353bcbe115bd5a48272d7615d795c54301e7e04cb8df92638820f10a`);
  **Search** con iconos de flecha ascendente/descendente en los controles de
  orden y etiquetas accesibles traducidas.
- **`opi5`**: binario ARM64 `0.5.30` desplegado (SHA-256
  `60a698c49737cbd2ae309f6a31be01ed6993909573df7cc2042e961035bbed6f`,
  backup `/home/pi/lphant-engine.bak-0.5.29-prev39`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.29-prev39`), torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.29 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` con la release `v0.5.29` (commit `aa893b0`, CI verde
  run `51833654064`) más el cierre documental; tag anotado `v0.5.29` publicado.
- **Tests**: **472** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  Search escritorio/móvil OK.
- **Release**: `v0.5.29` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `1ae2b7603bc081d52b4d4a2801e74b7ccb52c854b1cb76562adb77352c82ce5b`);
  **Search** sin texto de ayuda ni placeholder `ubuntu`, sin botón **Apply** y
  **Results per page** auto-aplicado al cambiar el valor.
- **`opi5`**: binario ARM64 `0.5.29` desplegado (SHA-256
  `08376cdf1d4b22347db71e315d5dd0897fba1e91416677fd040b4bc934ed6774`,
  backup `/home/pi/lphant-engine.bak-0.5.28-prev38`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.28-prev38`), torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.28 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` con la release `v0.5.28` (commit `9a26a2c`, CI verde
  run `51832066568`) más el cierre documental; tag anotado `v0.5.28` publicado.
- **Tests**: **472** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  Home 39/39 e i18n 26/26 checks.
- **Release**: `v0.5.28` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `41824b1d185cd721508c214cad0db8e28e9ca0a885845cf1e0baa11c0b7e303e`);
  Home **Add** sin desplegables con barra `.quick-add` (enlace + subida
  `.torrent` siempre visibles).
- **`opi5`**: binario ARM64 `0.5.28` desplegado (SHA-256
  `6b80e8a184d93739458d1c106d0e5e967a005403c9759a295d63fe43c081038a`,
  backup `/home/pi/lphant-engine.bak-0.5.27-prev37`), `lphant.service` activo,
  web 302 `/login` en `:4711`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.27-prev37`), torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.27 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` en `8cbf174` (release `v0.5.27`, CI verde run
  `51808415333`) más el cierre documental; tag anotado `v0.5.27` publicado.
- **Tests**: **472** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.27` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `236fce375c5d5260170fdb44520c1e6c705135ced5868c7e9d8415699430accd`);
  Files Uploaded suma eDonkey + BitTorrent con acumulado persistente.
- **`opi5`**: binario ARM64 `0.5.27` desplegado (SHA-256
  `4ce7229c3e67a88ec0c106164a9558f66776b3c69c239afb33a400ccc53aba37`,
  backup `/home/pi/lphant-engine.bak-0.5.26-prev36`), `lphant.service` activo,
  web 302 `/login`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  backup `config.xml.bak-0.5.26-prev36`), torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.26 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` en `1337273` (release `v0.5.26`, CI verde run
  `51803228199`) más el cierre documental; tag anotado `v0.5.26` publicado.
- **Tests**: **469** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  Home 39/39 + i18n 26/26 checks.
- **Release**: `v0.5.26` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `ca57a472c383ba8e756f73c0d226b724e28349b0bd0d7d287c10a27d5a3d5738`);
  incluye i18n completa de la web (inglés por defecto; `es-ES`, `eu-ES`,
  `fr-FR`).
- **`opi5`**: binario ARM64 `0.5.26` desplegado (SHA-256
  `781365709d4d2b32b7415f23b3f2cb9ca4a7e79f5e244946f1ce281b51c8bc5a`,
  backup `/home/pi/lphant-engine.bak-0.5.25-prev35`), `lphant.service` activo,
  web 302 `/login`, `config.xml` intacto (`557aa5...7f814d7cbe`,
  `Language=en-US`, backup `config.xml.bak-0.5.25-prev35`), torrent GTA 100%
  en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.25 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` en `af6c7dd` (release `v0.5.25`, CI verde run
  `51793647663`) más el cierre documental; tag anotado `v0.5.25` publicado.
- **Tests**: **465** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  39/39 checks escritorio/móvil.
- **Release**: `v0.5.25` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `d1a71f56ae6baacf63b221f87069643f61e78f62e8b007beb4bb6fc4564faf82`);
  incluye el alta unificada por enlace (`ed2k://`/`magnet:`/URL `.torrent`) y
  la subida de `.torrent` en Home.
- **`opi5`**: binario ARM64 `0.5.25` desplegado (SHA-256
  `a0819ab55940c5272fc05a228e06097731b53850fee51bb21d8ff35fcca003ed`,
  backup `/home/pi/lphant-engine.bak-0.5.24-prev34`), `lphant.service` activo,
  web 302 `/login`, `config.xml` intacto (`557aa5...7f814d7cbe`, backup
  `config.xml.bak-0.5.24-prev34`), torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.24 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` en `9d61cc5` (release `v0.5.24`, CI verde run
  `51788658657`) más el cierre documental; tag anotado `v0.5.24` publicado.
- **Tests**: **463** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  37/37 checks escritorio/móvil sin overflow de página ni interno.
- **Release**: `v0.5.24` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `e44c3eb7c100c5dbdda7ce683b58ae4179f424e27c30a3459a866bed89397be3`);
  incluye Home responsive sin scroll horizontal y detalles en listas/cards.
- **`opi5`**: binario ARM64 `0.5.24` desplegado (SHA-256
  `18483af0ba57a577b01d15848adeb209f7a3702fd85a8549de945d9a68759c4a`,
  backup `/home/pi/lphant-engine.bak-0.5.23-prev33`), `lphant.service` activo,
  web 302 `/login`, `config.xml` intacto (`557aa5...7f814d7cbe`, backup
  `config.xml.bak-0.5.23-prev33`), torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.23 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` en `d7512a3` (release `v0.5.23`, CI verde run
  `51787030917`) más el cierre documental; tag anotado `v0.5.23` publicado.
- **Tests**: **463** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes; Playwright
  31/31 checks en escritorio/móvil.
- **Release**: `v0.5.23` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `e3f98780613cb218cb0c7605c95117917aac9684b76632100a78745c9d4b125c`);
  incluye el botón de info al inicio de cada fila con scroll al detalle.
- **`opi5`**: binario ARM64 `0.5.23` desplegado (SHA-256
  `ec8bf6938d20decd6f351e17a55d8ec7e3728b5ceed0672bbb49684150c083f0`,
  backup `/home/pi/lphant-engine.bak-0.5.22-prev32`), `lphant.service` activo,
  web 302 `/login`, `config.xml` intacto (`557aa5...7f814d7cbe`, backup
  `config.xml.bak-0.5.22-prev32`), torrent GTA 100% en seeding.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.22 — estado para el siguiente agente (2026-12-25)

- **Repositorio**: `main` en `6c6195c` (release `v0.5.22`, CI verde run
  `51785277837`) más el cierre documental; tag anotado `v0.5.22` publicado.
- **Tests**: **463** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.22` publicada en GitHub con paquete
  `lphant-engine-20261225.tar.gz` (SHA-256
  `e81f8965d26a51eec88fbe1424a8476217242466b8b5c3c0a500c45557054542`);
  incluye `HybridListenPort`/`--hybrid-port` (42 claves), diagnóstico web/API
  del listener híbrido, Home simplificada con **Detalles** y cross-network
  automática (`auto_matches`, Attach manual).
- **`opi5`**: binario ARM64 `0.5.22` desplegado (SHA-256
  `99436c1de9b5c9a0c465193b270208e3e907a5f49f33e9917c59dfd73bffd802`,
  backup `/home/pi/lphant-engine.bak-0.5.21-prev31`), `lphant.service` activo,
  web 302 `/login` en 4711, `/home/pi/lphant/src` sincronizado y recompilado;
  `config.xml` migrado a 42 claves añadiendo solo `HybridListenPort=0`
  (SHA-256 `557aa5237507d00aebce42b7bd9211d0b03d0f434a8bd30414c4917f814d7cbe`,
  backup `config.xml.bak-0.5.21-prev31`). Torrent GTA completo
  (`206,358,904,832 / 206,358,904,832` bytes, MD5
  `25b20a4783b13e76b71abc05e354ded9` verificado) en seeding. No tocar
  config/ISO/estado del torrent sin confirmación.
- **Política**: el usuario autorizó el 2026-12-25 **publicar y desplegar
  siempre**; futuras releases/deploys no requieren pedir aprobación.

## Handoff post-v0.5.21 — estado para el siguiente agente (2026-12-24)

- **Repositorio**: `main` en `9c6d2cb` (release `v0.5.21`, CI verde run
  `51625888985`) más el cierre documental; tag anotado `v0.5.21` publicado.
- **Tests**: **455** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.21` publicada en GitHub con paquete
  `lphant-engine-20261224.tar.gz` (SHA-256
  `020792fc0bd35a207a5c7250cbabf9fbb44b264ff3c446d6e030972fc46900f7`);
  incluye el pulido UI/UX del resto de páginas web (estados vacíos
  accionables, badges neutros, tablas/acciones adaptables y error de login
  asociado al campo).
- **`opi5`**: binario ARM64 `0.5.21` desplegado (SHA-256
  `81bc3a7d54bf90c170f7376d612d88407925a6d1dcca2d945593ac33fdd21a55`,
  backup `/home/pi/lphant-engine.bak-0.5.20-prev30`), `lphant.service` activo,
  web HTTP 302 `/login` en el puerto 4711, `/home/pi/lphant/src` sincronizado
  con `engine/` y recompilado en ARM64; `config.xml` sin cambios (SHA-256
  `2cc432013b032206aee8a5292c9e39e959ae310b7d9215ce7d8e05dc08e16a5f`).
  Torrent GTA `live` al `59.4%` (`122,506,379,264 / 206,358,904,832` bytes),
  DHT habilitado (`[::]:33355`, `ipv4_nodes=1245`, `ipv6_nodes=0`) y sin
  trackers configurados (usa DHT). No tocar config/`.iso` sparse/estado del
  torrent sin confirmación.
- **Siguiente candidato**: seguimiento del torrent GTA y validación real del
  híbrido/matcher/seeding; opcionalmente revisar las descargas eDonkey sin
  fuentes con confirmación. `rust/` local sin trackear (no commitear).

## Handoff post-v0.5.18 — estado para el siguiente agente (2026-12-24)

- **Repositorio**: `main` en `4bb3403` (release `v0.5.18`, CI verde run
  `51554850144` tras rerun) más el cierre documental y el fix de aislamiento
  de directorios temporales en `session/tests.rs` (sin cambio de binario).
  Tag anotado `v0.5.18` publicado.
- **Tests**: **414** en `main`; `./tests/all.sh`, `fmt`, `cargo test
  --workspace` y `clippy -D warnings` con `/usr/bin/rustc` verdes.
- **Release**: `v0.5.18` publicada en GitHub con paquete
  `lphant-engine-20261224.tar.gz` (SHA-256
  `9ecddef0e...f46d49`); incluye cuarentena de fuentes muertas eDonkey/Kad
  por fichero y cola justa de subida eDonkey por peer (`UploadFairQueue`).
- **`opi5`**: binario ARM64 `0.5.18` desplegado (SHA-256
  `f92c38da...203896d`; backup `/home/pi/lphant-engine.bak-0.5.17-prev27`),
  `lphant.service` activo, web HTTP 302 (login), `/home/pi/lphant/src`
  sincronizado con `engine/` y recompilado; `config.xml` sin cambios (SHA-256
  `2cc432013b032206aee8a5292c9e39e959ae310b7d9215ce7d8e05dc08e16a5f`).
  No tocar config/`.iso` sparse/estado del torrent sin confirmación.
- **Siguiente candidato**: diagnóstico de trackers/DHT de BitTorrent y
  seguimiento del torrent GTA; opcionalmente revisar `opi5` sin cambios de
  config.

## Handoff post-v0.5.17 — estado para el siguiente agente (2026-12-23)

- **Repositorio**: `main` sincronizado con `origin/main` en `6600a23`
  (CI verde run `51448717833`), tag `v0.5.17` publicado; incluye subida
  eDonkey sin locks globales durante E/S, caché persistente de hashes de
  `SharedFolders`,
  diagnóstico por peer de BitTorrent, pipeline
  eDonkey adaptativo RTT/BDP, fastresume/persistencia librqbit, límites
  BT/eDonkey,
  `SharedFolders` en segundo plano/sparse, iconos/Speed `Checking` y Uploads
  normalizado. Único cambio local: `rust/` sin trackear (artefactos antiguos;
  no commitear).
- **Tests**: **395** en `main`; `./tests/all.sh` verde (fmt, tests y release
  build). Clippy con `--config 'build.rustc="/usr/bin/rustc"'` verde. Nota:
  `./tests/all.sh` no ejecuta clippy.
- **Documentación**: `REFACTOR.md` documenta el refactor web/tests completado
  e incluido en `v0.5.10`; `ROADMAP-REMAINING.md` secciones N (refactor) y O
  (post-`v0.5.10`); `CHANGELOG.md` con `0.5.12` (y anteriores); contexto
  detallado en `NEXT.md` → sesión 2026-12-23.
- **Release**: **`v0.5.17` publicada** en GitHub (2026-12-23, CI verde run
  `51448717833`) con paquete `lphant-engine-20261223.tar.gz`; incluye subida
  eDonkey sin locks globales durante E/S, caché persistente de hashes de
  `SharedFolders`, pipeline eDonkey adaptativo, diagnóstico por peer y fixes
  anteriores. No hay bump/tag/push de release pendiente.
- **Pendientes**: ninguno gated (T41f firmada el 2026-12-23); no quedan
  descargas eDonkey en cola; el torrent de GTA queda persistido con fastresume
  en `/home/pi/.config/lphant/bittorrent/` y el `.iso` sparse de 206 GB en
  `opi5` (no borrar sin confirmación).
- **Próxima sesión (2026-12-24)**: partir de `6600a23` y `opi5` en `0.5.17`.
  Candidatos: (1) Kad/fuentes muertas aMule (`DeadSourceList`/`PartFile.cpp`,
  TTL/límites/reintentos); (2) cola/pipeline de subida eDonkey
  (`MAX_BLOCK_REQUESTS=256`, fairness entre peers, tras liberar locks en
  `v0.5.17`); (3) diagnóstico de trackers/DHT de BitTorrent y seguimiento del
  torrent GTA. `v0.5.18` solo con aprobación explícita.
- **Post-`v0.5.11` (incluidos en `v0.5.12`)**: refresco de `SharedFolders` en hilo de
  fondo con caché por metadata, defer de ficheros grandes en crecimiento y
  skip de sparse/incompletos (evita bloquear el socket de control y permite
  cancelar descargas mientras un torrent grande escribe en la carpeta);
  persistencia de torrents en `bittorrent.state` junto a `config.xml`
  (URL/magnet o bytes `.torrent`, restaurados al arrancar y eliminados con
  `bt remove`); iconos unificados torrent/eDonkey/Kad y Speed `Checking…`
  durante `initializing` (progreso `Checking XX%`, sin bytes verificados como
  descargados) y tabla Uploads normalizada (`Uploaded`, `File size`,
  `Status` con `Uploading`/`Waiting`/`Seeding`/`Checking`/`Paused`/`Error`)
  en web. Tests de regresión; 390 tests.
- **Post-`v0.5.12` (incluidos en `v0.5.13`)**: fastresume de librqbit (`session.json`,
  `.torrent` y `.bitv` en `<config-dir>/bittorrent`) con migración automática
  de `bittorrent.state`; verificado en `opi5` (segundo reinicio directo a
  `live` con ~5.14 GB conservados). Optimizaciones: `peer_limit` desde
  `BTMaxConnectionsPerFile`/`Total`, `max_request_window=500`, diagnóstico de
  peers BT en API/Home y pipeline eDonkey de 4 bloques/3 rangos por
  `RequestParts` con `MaxSourcesPerFile` aplicado. Tests **391**.
- **Post-`v0.5.16` (incluidos en `v0.5.17`)**: subida eDonkey con
  `handle_upload_peer` usando `upload_file_to_peer_shared` (locks de
  `UploadQueue`/`CreditLedger` solo para comprobar slot y registrar grants/
  créditos por bloque, nunca durante lecturas de disco o envíos de socket);
  tests de contabilidad y de liberación de locks con peer bloqueado en
  `send()`. Publicado como `v0.5.17` y desplegado en `opi5` (395 tests;
  SHA-256 `694f53aa...`; backup `/home/pi/lphant-engine.bak-0.5.16-prev26`).
- **Post-`v0.5.15` (incluidos en `v0.5.16`)**: caché persistente de hashes de
  `SharedFolders` en `shared_hashes.state` junto a `config.xml` (formato
  LPHFSH1, escritura atómica, carga al arranque y conservación de entradas
  válidas para ficheros grandes diferidos); evita rehashear el ISO de 6,5 GB
  en cada reinicio. Verificado en `opi5` (`shared` con 3 ficheros en ~21 s;
  caché 349 B persistente).
- **Post-`v0.5.13` (incluidos en `v0.5.14`)**: diagnóstico por peer de BitTorrent
  (`peers` en API y tabla **Torrent peers** en Home con cliente/estado/
  fetched/uploaded); verificado en `opi5` con clientes reales (Zona/μTorrent).
  Prueba de `BTMaxConnectionsPerFile` en `opi5` (config restaurada a 20): 20 →
  2 vivos/0 B/s; 50 → 5 vivos, progreso 0; 100 → 6–9 vivos/~190 KB/s sin
  piezas nuevas en 40 s; cuello aparente: seeders/piezas, no solo el límite.
  Tests 391.
- **`opi5`**: `lphant.service` activo/habilitado; binario ARM64 `0.5.17`
  desplegado el 2026-12-23 23:00 (SHA-256 `694f53aa...`), con
  Logout/Config → Others/Set-Change password (botón Save azul primario),
  **eDonkey Username** editable en Config → eDonkey / Kad (solo lectura en
  Status) y refresco en caliente de `SharedFolders`; login web verificado con
  contraseña configurada (`RemotePassword` presente), Status con badge
  `v0.5.17` y username `lphant` sin formulario, Config con `UserName` editable
  y **Others**/**Change web password**, `/api/status` sin el hash; config de
  41 claves (`MaxDownloadRate=5120`, `MaxUploadRate=10`, `AutoReconnect=True`,
  `AutoReconnectKad=True`, `MaxSourcesPerFile=20`, `MaxConnections=100`, BT
  20/100/200); `/home/pi/lphant/src` sincronizado con `engine/` y recompilado
  en ARM64; backup `/home/pi/lphant-engine.bak-0.5.16-prev26` (y anteriores) y
  `/home/pi/lphant/backup-20261222-174740`; red pública `91.116.161.248`,
  LAN `192.168.2.25`, puerto BT `51413` con port-forward.
