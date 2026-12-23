# Validación de release T41 — `lphant-engine` 0.5.8

Fecha: 2026-12-20
Binario: `engine/target/release/lphant-engine` (`lphant-engine 0.5.8`)
Temporales: `/tmp/opencode/t41` (fuera del repo; sin binarios ni descargas en
el árbol de trabajo).

## T41a — eDonkey en red pública — OK

Servidor público usado: `85.17.116.222:6082` (`ed2k-rust`, entrada del
`server.met` actual de `upd.emule-security.org`; también usado en G4). Se
intentó primero `146.19.248.158:4325`, que respondió a `search gutenberg` pero
no devolvió el EPUB objetivo en la búsqueda ni respondió a `GetSources` en el
plazo; se cambió a `ed2k-rust`, que devolvió el objetivo y sirvió el fichero.

Comando de arranque (entrada por stdin en primer plano):

```bash
/tmp/opencode/t41/run_t41a_v2.py
# equivalente:
engine/target/release/lphant-engine \
  --ed2k-server 85.17.116.222:6082 \
  --download-dir /tmp/opencode/t41/ed2k-dl
```

Secuencia de comandos enviada y salidas clave:

```text
status
Connected to: 85.17.116.222:6082 (Files: 0 Users: 0)
HighID: False
Downloaded:0 (EDK: 0)(BT: 0)(Webcache: 0)
...
Connections:0 (EDK: 0)(BT: 0)

search gutenberg
   0: [Gutenberg 15716] _ The Great Round World and W A Weekly Magazine for Boys and Girls - Various.emulecollection (2656180 bytes) sources=6
   ...
 224: La Galaxia Gutenberg - Marshall McLuhan - 7193 - spa.epub (660950 bytes) sources=1
# 225 resultados reales devueltos por el servidor

search Chemical History Candle
   0: [Gutenberg 14474] _ The Chemical History of a Candle - Faraday, Michael.epub (231169 bytes) sources=2

download 0
queued [Gutenberg 14474] _ The Chemical History of a Candle - Faraday, Michael.epub (231169 bytes) with 1 source(s)

sources 0 /D
   0: 146.70.65.229:36845

sources 0
   0: 146.70.65.229:36845

files
+----------------------------------+----------+------+------------+-----------+
| n - File Name                    |      size|    % |    Sources |     Speed |
+----------------------------------+----------+------+------------+-----------+
| 0 E! [Gutenberg 14474] _ The Chem|    225 KB| 100% |      0/0/0 |      0KB/s|

fileinfo 0
Name : [Gutenberg 14474] _ The Chemical History of a Candle - Faraday, Michael.epub
PercentCompleted : 100
RemainingBytes : 0
Size : 231169
Status : Complete
Transfer : idle
Hash : 4152056EB61A3333D54AEB51BC442B8D

status
Connected to: 85.17.116.222:6082 (Files: 1 Users: 0)
Downloaded:231169 (EDK: 231169)(BT: 0)(Webcache: 0)

sources 0 /D
No sources found
```

El filtro `/D` mostró la fuente activa (`146.70.65.229:36845`) durante la
transferencia y quedó vacío al completarse; `sources 0` listó todas las
fuentes (la misma fuente devuelta por el servidor). El par público observado
coincide con el documentado en G4.

Verificación del fichero descargado:

```bash
ls -l /tmp/opencode/t41/ed2k-dl/001.part
# -rw-r--r-- 1 zital zital 231169 ... 001.part (más 001.part.met)
sha256sum /tmp/opencode/t41/ed2k-dl/001.part
# 13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e
```

Coincide con los 231169 B, el hash eDonkey
`4152056EB61A3333D54AEB51BC442B8D` y el SHA-256 esperados en `NEXT.md`; el
`.part` empieza por `PK\x03\x04` (EPUB/ZIP). La transcripción completa de la
sesión quedó en `/tmp/opencode/t41/t41a-transcript.log` (no versionada). El
árbol del repo no contiene ficheros de descarga.

## T41b — Kad en red pública — OK

Comprobación ejecutada el 2026-12-20 con el binario release 0.5.8 y
`nodes.dat` público actual de `https://upd.emule-security.org/nodes.dat`
(155 contactos Kad2 en formato v2). Se usaron como semillas 10 contactos
actuales del fichero (decodificando la IP little-endian en orden inverso,
p. ej. `212.169.217.36:4672`) y, antes de ellos, una semilla inalcanzable
(`127.0.0.1:1`) para comprobar que `kad bootstrap` no bloquea la sesión.

Comando de arranque (entrada por stdin en primer plano):

```bash
engine/target/release/lphant-engine --kad-port 44673
```

Secuencia de comandos y salidas clave:

```text
kad bootstrap 127.0.0.1:1
kad: bootstrap sent to 127.0.0.1:1          # respuesta en 0,32 s

kad bootstrap 212.169.217.36:4672
kad bootstrap 31.10.139.214:42208
kad bootstrap 223.166.167.196:4679
kad bootstrap 77.240.228.204:4672
kad bootstrap 151.67.204.82:4672
kad bootstrap 71.40.46.41:16076
kad bootstrap 95.234.131.223:7890
kad bootstrap 115.171.5.82:4678
kad bootstrap 93.144.229.67:5672
kad bootstrap 223.122.130.53:4673

kad status
kad: listening on 0.0.0.0:44673
kad id: 25526a33b85fca44b0dba6b0d005592d
nodes: 53
value keys: 0

kad firewall
kad: UDP firewall open, external ip 91.116.161.248   # respuesta en 0,62 s

kad searchkey 2a85d7a56b404d264a2a682dd1b68fa8
kad: 209 keyword result(s) for 2a85d7a56b404d264a2a682dd1b68fa8
  ...
  ubuntu-25.10-desktop-amd64.iso size=5702520832 hash=77c6b32086c1bf4dd14724a0ad5ddb2f
  ...                                         # respuesta en 2,33 s

kad search 77c6b32086c1bf4dd14724a0ad5ddb2f
kad: 2 source(s) for 77c6b32086c1bf4dd14724a0ad5ddb2f
  88.10.87.63:4672 tcp=4662
  88.2.254.182:4672 tcp=4662                # respuesta en 2,02 s

kad status
nodes: 79
```

Se probaron también varios hashes de los resultados de `searchkey` que no
devolvieron fuentes en el plazo acotado (2–4 s por consulta), y el hash
`77c6...` devolvió 2 fuentes reales; ninguna búsqueda quedó bloqueada. Las
consultas completaron en menos de 5 s incluso con la semilla inalcanzable
presente en la secuencia, y la tabla creció de 0 a 53 y luego a 79 nodos. La
transcripción completa quedó en `/tmp/opencode/t41/kad/t41b-v2-transcript.log`
(no versionada); el repo no contiene `nodes.dat` ni artefactos de esta prueba.

## T41c — BitTorrent público saliente — OK

Comprobación ejecutada el 2026-12-20 con el binario release 0.5.8 y
`--bt-port 0` (solo saliente) en `/tmp/opencode/t41/bt`. Se usó el `.torrent`
público oficial de Debian 13.8.0 netinst
(`https://cdimage.debian.org/debian-cd/current/amd64/bt-cd/debian-13.8.0-amd64-netinst.iso.torrent`,
794820608 B, info-hash `e75a1a6b922815d64cfa9b8904208d3a85143495`) y su
magnet equivalente con el tracker oficial
`http://bttracker.debian.org:6969/announce`.

Comando de arranque (entrada por stdin en primer plano):

```bash
engine/target/release/lphant-engine --bt-port 0 --bt-dir /tmp/opencode/t41/bt/dl
```

Secuencia de comandos y salidas clave:

```text
bt
bt: 0 torrents

bt add https://cdimage.debian.org/debian-cd/current/amd64/bt-cd/debian-13.8.0-amd64-netinst.iso.torrent
bt: added torrent 0

bt
bt: 1 torrents
    0 live        6.4% 50593792/794820608 uploaded=0 debian-13.8.0-amd64-netinst.iso
# avance observado tras unos segundos: 15.2% y 23.4% (progreso y peers reales)

bt pause 0
bt: paused 0
bt
    0 paused     24.7% 196345856/794820608 uploaded=0 debian-13.8.0-amd64-netinst.iso

bt resume 0
bt: resumed 0
bt
    0 live       31.1% 246939648/794820608 uploaded=0 debian-13.8.0-amd64-netinst.iso

bt remove 0 /delete
bt: removed 0
bt
bt: 0 torrents

bt add magnet:?xt=urn:btih:e75a1a6b922815d64cfa9b8904208d3a85143495&dn=debian-13.8.0-amd64-netinst.iso&tr=http%3A%2F%2Fbttracker.debian.org%3A6969%2Fannounce
bt: added torrent 1

bt
    1 live        7.9% 62914560/794820608 uploaded=0 debian-13.8.0-amd64-netinst.iso
# avance observado: 17.7% y 28.1% (metadata y peer reales por magnet)

bt pause 1
bt: paused 1
bt
    1 paused     29.1% 231473152/794820608 uploaded=0 debian-13.8.0-amd64-netinst.iso

bt resume 1
bt: resumed 1
bt
    1 live       35.6% 283115520/794820608 uploaded=0 debian-13.8.0-amd64-netinst.iso

bt remove 1 /delete
bt: removed 1
bt
bt: 0 torrents
```

La URL HTTP(S) funcionó en `bt add` sin descargar el contenido completo
(se pausó/eliminó al ~31%), y el magnet real descargó metadata/progreso antes
de pausarse/eliminarse al ~36%. `pause`, `resume` y `remove /delete`
funcionaron en ambos casos; el directorio de descarga quedó vacío tras
eliminar los torrents. La transcripción completa quedó en
`/tmp/opencode/t41/bt/t41c-transcript.log` (no versionada); el repo no
contiene ficheros descargados ni datos de la prueba.

## T41d — Web/API automatizada — OK

Comprobación ejecutada el 2026-12-20 con el binario release
`engine/target/release/lphant-engine` (`lphant-engine 0.5.8`) en modo
`--daemon`, con contraseña web `t41d-secret`, `config.xml` y cola de descargas
temporales en `/tmp/opencode/t41/t41d/work`. Para que la prueba sea
determinista y no dependa de la red pública se usaron dos mocks en loopback:
un servidor eDonkey TCP (resultados `alpha.bin` 5000 B/2 fuentes,
`beta.bin` 1000 B/5 fuentes y `gamma.bin` 3000 B/1 fuente) y un nodo Kad UDP
(keywords `kad-alpha.bin` 200 B, `kad-beta.bin` 800 B y `kad-gamma.bin` 400 B).
El script reproducible y su transcripción completa quedan en
`/tmp/opencode/t41/t41d/run_t41d.py` y
`/tmp/opencode/t41/t41d/t41d-transcript.log` (no versionados).

Arranque efectivo (puertos libres elegidos por el script):

```bash
engine/target/release/lphant-engine --daemon --daemon-dir /tmp/opencode/t41/t41d/work/daemon \
  --config /tmp/opencode/t41/t41d/work/config.xml \
  --download-dir /tmp/opencode/t41/t41d/work/downloads \
  --web-port <puerto> --web-password t41d-secret \
  --ed2k-server 127.0.0.1:<mock-ed2k> --kad-port <udp-kad>
```

Salidas clave verificadas por HTTP contra el proceso real:

```text
GET / sin sesión                                  -> 302 /login
POST /LoginPage.asp Password=wrong                -> 200 "Incorrect password. Try again." sin Set-Cookie
POST /LoginPage.asp Password=t41d-secret          -> 302 /WelcomePage.asp
Set-Cookie: lphant_session=<32 hex>; Path=/; HttpOnly; SameSite=Strict
GET /WelcomePage.asp cookie=lphant_session=ok     -> 302 /login
GET /api/status cookie=lphant_session=deadbeef    -> 302 /login
GET /WelcomePage.asp sesión válida                -> 200 (Home/Search/Config/Status/Logout)
GET /logout sesión válida                         -> 302 /login + Set-Cookie lphant_session=;
GET /api/status con el token revocado             -> 302 /login

POST /search engine=ed2k query=alpha              -> 302 /search
GET /search?sort=size&dir=asc                     -> beta.bin, gamma.bin, alpha.bin
GET /search?sort=size&dir=desc                    -> alpha.bin, gamma.bin, beta.bin
GET /search?sort=availability&dir=asc             -> gamma.bin, alpha.bin, beta.bin
GET /search?sort=availability&dir=desc            -> beta.bin, alpha.bin, gamma.bin
POST /search engine=kad query=ubuntu              -> 302 /search
GET /search?sort=size&dir=asc                     -> Kad: kad-alpha.bin, kad-gamma.bin, kad-beta.bin
GET /search?sort=size&dir=desc                    -> Kad: kad-beta.bin, kad-gamma.bin, kad-alpha.bin
GET /search?sort=availability&dir=desc            -> Kad: kad-alpha.bin, kad-beta.bin, kad-gamma.bin
# controles de ordenación presentes en el HTML con href
# /search?sort={size|availability}&dir={asc|desc} escapados como &amp;.

POST /addlink elink=ed2k://|file|t41d-ed2k.bin|1024|1111...|/ -> 302 /downloads
POST /addlink elink=not-a-link                                  -> 400 invalid eDonkey link
POST /config key=Language value=es-ES                           -> 302 /config
config.xml -> <property key="Language" value="es-ES" type="string" />
downloads  -> 001.part.met persistido

# reinicio con el mismo config.xml y download-dir:
GET /api/status -> config.Language = "es-ES"
                   downloads = [{"name":"t41d-ed2k.bin","network":"ed2k",...}]

# fase 2 tras reiniciar:
POST /search-download engine=kad index=0 -> 302 /?network=kad
GET /                    -> muestra t41d-ed2k.bin y kad-alpha.bin
GET /?network=ed2k      -> solo t41d-ed2k.bin
GET /?network=kad       -> solo kad-alpha.bin + panel "Kad network"
GET /?network=torrent   -> ninguno + "No Torrent downloads yet."
POST /control action=stop&index=0&return_to=/downloads   -> 302 /downloads;
  fileinfo 0 -> Status : Stopped
POST /control action=resume&index=0&return_to=/downloads -> 302 /downloads;
  fileinfo 0 -> Status : Ready
POST /control action=cancel&index=1&return_to=/downloads -> 302 /downloads;
  /api/status downloads -> solo t41d-ed2k.bin
POST /control action=bogus&index=0 -> 400 invalid control command
GET /control                       -> 405
```

`/api/status` mantiene los campos anteriores (`version`, `downloads`,
`servers`, `uploads`, `kad`, `bittorrent`) y añade/actualiza los nuevos:
`version = "0.5.8"`, `config` con `Language = "es-ES"` y
`MaxConnections = "140"`, `downloads[].network` con `ed2k` y `kad` en la
misma sesión, `uploads[].network` presente en el esquema (la lista quedó
vacía), `ed2k_search` y `kad_search` con `query`/`results`/`error`:

```json
{"ed2k_search":{"query":"alpha","results":[
  {"name":"alpha.bin","size":5000,"sources":2},
  {"name":"beta.bin","size":1000,"sources":5},
  {"name":"gamma.bin","size":3000,"sources":1}],"error":null},
 "kad_search":{"query":"ubuntu","results":[
  {"name":"kad-alpha.bin","size":200,"sources":0},
  {"name":"kad-beta.bin","size":800,"sources":0},
  {"name":"kad-gamma.bin","size":400,"sources":0}],"error":null}}
```

Tras el reinicio `ed2k_search` queda vacía (`query=""`, `results=[]`,
`error=null`) y `kad_search` se repuebla con la nueva búsqueda Kad. La prueba
de concurrencia abrió un `POST /addlink` lento con `Content-Length: 1000` y
solo parte del cuerpo; mientras seguía abierto, un `GET /api/status`
independiente respondió `200` en 0 ms (< 1,5 s). La sesión y los ficheros
temporales no se versionaron en el repo; el árbol solo incorpora este
informe y el estado de `NEXT.md`.

## T41e — Cierre del informe de validación

Revisión realizada el 2026-12-20 sobre el binario release
`engine/target/release/lphant-engine` (`lphant-engine 0.5.8`). El informe cubre
las cuatro tareas automatizadas con comandos reproducibles y resultados
observados:

- **T41a (eDonkey público)**: servidor `85.17.116.222:6082`, login/`status`,
  `search gutenberg`, descarga del EPUB de 231169 B
  (`4152056EB61A3333D54AEB51BC442B8D`), `fileinfo`, `sources 0` y
  `sources 0 /D`, más SHA-256
  `13398afb8774af7c0be222a1bb8468c8edfd98955edc4728da3d5afa1fe7269e`.
- **T41b (Kad público)**: `kad bootstrap` con semilla inalcanzable y contactos
  públicos, `kad status`, `kad firewall`, `kad searchkey` de `ubuntu` y
  `kad search` de un hash con fuentes, sin bloqueos.
- **T41c (BitTorrent público saliente)**: `bt add` con URL `.torrent` y magnet
  reales de Debian 13.8.0, progreso/estado, `pause`/`resume`/`remove /delete`,
  sin descargar el contenido completo ni dejar ficheros en el repo.
- **T41d (web/API automatizada)**: login/logout y revocación de cookies,
  Home/filtros de red, búsquedas eDonkey/Kad con ordenación
  `size`/`availability`, `addlink` y `config` persistidos, `/control`,
  `/api/status` completo y concurrencia durante una petición lenta.

Al momento de esta revisión, `./tests/all.sh` está en verde. El informe no
incluye evidencias inventadas: las transcripciones completas y datos de prueba
permanecen solo en `/tmp/opencode/t41` (no versionados).

## T41f-auto — Auditoría web automatizada con Playwright/Chromium

Fecha: 2026-12-21. Binario release `engine/target/release/lphant-engine`
(`lphant-engine 0.5.8`, recompilado con los cambios de `main`). Temporales,
scripts, informes JSON y capturas solo en `/tmp/opencode/t41/browser` (fuera del
repo). Se usaron mocks locales deterministas en loopback: servidor eDonkey TCP
(3 resultados `alpha.bin` 5000 B, `beta.bin` 1000 B, `gamma.bin` 3000 B) y nodo
Kad UDP (`kad-alpha.bin` 2048 B), `config.xml` y `server.met` de prueba. El
script `node /tmp/opencode/t41/browser/audit2.js` lanza el binario release en
primer plano con:

```bash
engine/target/release/lphant-engine \
  --config /tmp/opencode/t41/browser/config-v2.xml \
  --server-met /tmp/opencode/t41/browser/server.met \
  --download-dir /tmp/opencode/t41/browser/dl-v2 \
  --web-port <puerto> --web-password audit-secret \
  --ed2k-server 127.0.0.1:<mock-ed2k> --kad-port 0 --bt-port 0
```

Scripts ejecutados con Playwright 1.62.1 + Chromium 158 (`/usr/bin/chromium`):
`node /tmp/opencode/t41/browser/audit2.js` (flujo completo con datos) y
`node /tmp/opencode/t41/browser/audit-empty.js` (estados vacíos móviles), más
`node /tmp/opencode/t41/browser/audit.js` para login inválido/validación
inicial. Informes: `audit-v2-report.json`, `audit-report.json` y
`audit-empty-report.json`.
Capturas relevantes en `/tmp/opencode/t41/browser`: `desktop-login.png`,
`desktop-login-error.png`, `v3-home-empty.png`, `v3-home-populated.png`,
`v3-addlink-invalid.png`, `v2-config-saved.png`, `v2-config-advanced.png`,
`v2-config-bt.png`, `v3-servers-priority-saved.png`, `v2-servers.png`,
`v2-servers-disconnected.png`, `v2-servers-reconnected.png`,
`v2-status.png`, `v2-status-username-saved.png`, `v4-mobile-home-empty.png`,
`v4-mobile-files-empty.png`, `v4-mobile-servers-empty.png`,
`v2-mobile-home.png`, `v2-mobile-search.png`, `v2-mobile-files.png`,
`v2-mobile-servers.png`, `v2-mobile-config.png`, `v2-mobile-status.png`.

Flujo verificado en navegador (escritorio `1366×768` y móvil `390×844`):

- Login: contraseña incorrecta muestra `Incorrect password. Try again.` sin
  sesión; contraseña correcta entra a `/`; Logout redirige a `/login`.
- Home: estados vacíos y con descarga (`audit-sample.bin`, 1048576 B,
  `eDonkey`, controles Stop/Resume/Cancel), filtros `All` / `eDonkey / Kad` /
  `Torrent`; el filtro Torrent muestra `No Torrent downloads yet.`.
- Búsqueda combinada: `POST /search` devuelve resultados eDonkey + Kad
  (`alpha.bin`, `beta.bin`, `gamma.bin`, `kad-alpha.bin`), la ordenación
  `Size descending` queda `alpha.bin`, `gamma.bin`, `kad-alpha.bin`,
  `beta.bin`; búsqueda sin resultados muestra `No results.` (el refresco de
  carga tarda ~2,2 s en primer plano, ver observación).
- Config: pestañas `eDonkey / Kad`, `BitTorrent`, `Network`,
  `Files / Sharing`, `Advanced`; auto-save de `MaxConnections` 140→150 y
  `Language` en-US→es-ES con toast `Saved` y valores persistidos en
  `/api/status`; controles tipados y unidades visibles.
- Servers: carga de `server.met` por fichero (HTTP 200, texto
  `servers loaded: 2 server(s)`, 2 filas), cambio de prioridad a High
  (`Saved`, `priority=2` en `/api/status`), Disconnect → `Not Connected` con
  `Refresh list` deshabilitado, Connect → `Connected`.
- Files: estado vacío (`0` ficheros, `0 bytes`, `Shared folders` y aviso de
  que las descargas completadas se comparten).
- Status: conexión, Runtime, guardado de `UserName` (`audit-user` en input y
  en `/api/status`).
- Consola/red: sin errores ni fallos de red inesperados; único 400 registrado
  es el `POST /addlink` inválido intencional de la prueba. Sin overflow
  horizontal del documento en móvil (`scrollWidth = clientWidth = 390`).

Hallazgos concretos corregidos (con tests en
`engine/crates/web/src/server.rs`):

1. **Alta de enlace obsoleta y error crudo (UX 01/09, severidad 3)**: en modo
   primer plano `POST /addlink` redirigía antes de que el bucle REPL ejecutara
   el comando encolado; `/downloads` mostraba la lista vacía/antigua
   (`hasRowImmediate=false`) y un enlace inválido reemplazaba la página por
   texto plano `invalid eDonkey link`. Se añadió mejora progresiva al formulario
   (`HOME_SCRIPT`): envía por `fetch`, muestra estado inline
   `Sending…`/`Added`/error con `aria-live`, marca `aria-invalid`, conserva el
   valor introducido y explica el formato esperado
   (`ed2k://|file|<name>|<size>|<32-character hash>|/`), y navega a
   `/downloads` tras 500 ms para reflejar el estado ya aplicado. Se aplicó el
   mismo patrón al formulario de torrent (`bt-add-form` → `/control`). Test:
   `home_forms_report_inline_feedback_and_refresh_state`. Verificado tras el
   cambio: `inlineStatus="Added"`, `hasRowImmediate=true` y error inline
   `Error: Use an eDonkey link like ...` con `aria-invalid="true"` en
   `v3-addlink-invalid.png`.
2. **Estados vacíos recortados en móvil (UI P03/responsive, severidad 2)**: las
   tablas vacías conservaban `min-width:640px` y cabeceras `nowrap`, por lo que
   el mensaje centrado se cortaba en `390px`. Se marca la tabla vacía con
   `empty-table` en Home (descargas/uploads), Files y Servers y se aplica en
   móvil un bloque a ancho completo sin cabeceras. Test:
   `empty_tables_use_mobile_friendly_layout_class`. Verificado en
   `v4-mobile-*-empty.png`: `tableViewportFit=true`, `emptyWithinWrap=true`.
3. **Guardado de username de Status con página obsoleta (UX 01/09, severidad
   3)**: el `POST /status/username` redirigía a `/status` antes de aplicar el
   comando en primer plano y el campo seguía mostrando el valor anterior aunque
   `/api/status` ya tuviera `audit-user`. Se añadió `STATUS_SCRIPT` con envío
   `fetch`, estados `Saving…`/`Saved`/`Error`, `aria-invalid` y recarga de
   `/status` a los 500 ms; se conserva el POST normal sin JavaScript. Test
   ampliado en `status_page_shows_only_version_and_connection_details`.
   Verificado: `value="audit-user"` y `apiUserName="audit-user"`.

Observaciones sin cambio: en primer plano la búsqueda encola los comandos y
`/search` usa `meta refresh` de 2 s, así que la página muestra
`Searching eDonkey + Kad…` hasta ~2,2 s aunque el backend termine antes; se
mantiene por compatibilidad con el refresco existente (los tests esperan
`content="2;URL=..."`). La tabla de descargas en móvil conserva scroll
horizontal interno para sus columnas de datos (patrón responsive existente).

## T41f — Revisión visual en Chromium real sobre `v0.5.9`

Fecha: 2026-12-22. Binario release `lphant-engine 0.5.9`, daemon aislado en
`http://127.0.0.1:8091` con config/descargas/carpetas temporales en
`/tmp/opencode/t41-0.5.9` (el daemon temporal se detuvo al terminar).
Chromium real 156 vía Playwright 1.62; capturas e informe en
`/tmp/opencode/t41-0.5.9/shots` y `/tmp/opencode/t41-0.5.9/report.json`.

Revisadas escritorio (`1366×768`) y móvil (`390×844`): login correcto y error,
Home, Search, Files, Servers, Config y Status, además de Logout.

- Sin errores JavaScript, sin peticiones fallidas y sin overflow horizontal en
  ninguna vista (`scrollWidth == clientWidth`, también en móvil).
- Home: estados vacíos legibles, formularios eDonkey/Torrent y tablas responsivas.
- `addlink` inválido: borde rojo, `aria-invalid="true"`, valor preservado y
  toast de error claro; único 400 esperado en consola.
- Config: pestañas y unidades correctas; auto-save `MaxConnections` 140→141
  con toast `Saved`, persistido en `/api/status` y restaurado a 140.
- Servers/Files/Status: conexión `Not Connected`, carga de `server.met`,
  contadores vacíos y `Runtime` legibles en ambos tamaños.
- Observaciones menores sin cambio: en primer plano Search refresca ~2 s; con
  Status desconectado la tabla de conexión queda vacía (borde sutil); el input
  de username en móvil limita el texto visible por su ancho.

Sin defectos bloqueantes. Esta revisión no sustituye la firma visual del
usuario para marcar T41f como cerrada. T41g se completó después el 2026-12-22
(ver sección T41g más abajo).

T41g y T42 quedaron completadas el 2026-12-22 y T41f se cerró el 2026-12-23
con la firma visual del usuario (ver «Cierre de T41f» más abajo).

## Tareas gated y estado de T41

T41 quedó **completada**:

- **T41f — Comprobación visual en navegador real**: completada el 2026-12-23
  con la firma visual del usuario tras corregir el botón Save de Change web
  password al azul primario (ver «Cierre de T41f»).
- **T41g — Seeding BitTorrent entrante público**: completada el 2026-12-22 con
  port-forward `51413 → 192.168.2.25:51413` (ver sección T41g).
- **T42 — Publicación en GitHub**: completada el 2026-12-22 con la release
  `v0.5.9` y el paquete `lphant-engine-20261222.tar.gz`, por aprobación
  explícita del usuario.

No quedan tareas gated ni `SUPERVISION_NEEDED` pendientes.

## T41f — Revisión visual live sobre `opi5` (2026-12-22, post-v0.5.9)

Revisión con Chromium/Playwright contra la web real `http://192.168.2.25:4711`
en escritorio (`1366×768`) y móvil (`390×844`), con Ubuntu 26.04 descargando
(~72 %) y las 5 descargas antiguas en `no sources yet`. Capturas e informe
temporal en `/tmp/opencode/t41f-live`.

- **Menú responsive/hamburguesa**:
  - Escritorio: `nav-toggle` oculto (`display:none`), `nav` horizontal
    (`flex-direction:row`).
  - Móvil: toolbar en una fila (`61 px`, logo y botón alineados), `nav`
    oculto por defecto.
  - Al pulsar hamburguesa: `aria-expanded=true`, `aria-label="Close
    navigation"`, panel `flex-direction:column` de `390 px` de ancho, debajo
    del toolbar (`top = 60`, `toolbar bottom = 61`), los 7 enlaces en columna
    con el mismo eje `x=16` y ancho `358 px` (Home→Logout).
  - Cierre con `Escape` verificado (`aria-expanded=false`, `display:none`).
- **Home**: cabeceras `Name | Network | Size | Progress | Speed | Peers |
  Controls`; columna Peers separada (`2/2`, tooltip `2 downloading / 2
  connected`); errores `no sources yet` bajo la barra; sin overflow
  horizontal; auto-refresh consultó `/api/status` en el intervalo de 5 s.
- **Servers**: `Export server.met` dentro de la tarjeta `eDonkey servers`, con
  fondo primario `rgb(31, 78, 121)` y texto blanco.
- **Config**: pestañas `eDonkey / Kad`, `BitTorrent`, `Network`, `Files /
  Sharing`, `Advanced`; `AutoReconnect`/`TCPPort` en eDonkey/Kad y
  `MaxDownloadRate` en Network (sin `TCPPort` en Network).
- **Search/Files/Status/Uploads**: render correcto en ambos tamaños, sin
  errores de consola JavaScript ni peticiones fallidas; `scrollWidth ==
  clientWidth` en todas las páginas (sin overflow horizontal del documento).
- Observación visual menor: en móvil la tabla de Downloads mantiene su scroll
  horizontal interno (patrón responsive existente); no se detectaron defectos
  bloqueantes que requieran cambio de código.

Esta revisión automática/asistida no sustituye la firma visual del usuario
para cerrar T41f.

## Cierre de T41f — firma visual del usuario (2026-12-23)

El usuario revisó la web real de `opi5` (`http://192.168.2.25:4711`, con
contraseña web activa) tras las mejoras post-`v0.5.10` y dio el visto bueno:
login/logout, navegación, Home/Search/Files/Servers/Config/Status, formularios,
controles y responsive **OK**. Único ajuste solicitado: el botón **Save** de
**Change web password** debía tener el azul primario del resto de botones.

- Corregido en `render_web_password_item`
  (`engine/crates/web/src/server.rs`): eliminado `class="secondary"`, por lo
  que aplica el estilo primario `button` (`var(--accent)`).
- Test de regresión en `server/tests.rs`: el formulario renderiza
  `<button type="submit">Save</button>` sin `secondary`.
- `./tests/all.sh` (fmt, **386 tests**, release build) y `clippy -D warnings`
  en verde.
- Desplegado en `opi5` el 2026-12-23 19:55 (ARM64 SHA-256
  `4c3a87210285dc6427a5c910b0ff46f21b57f1d6ac7fe3cf58f0cd1a87e0c072`), servicio
  activo; verificado por HTTP que Config → Others sirve el botón Save primario.
- **T41f completada y firmada**; no quedan tareas gated.

## T41g — Seeding BitTorrent entrante público (2026-12-22, post-v0.5.9)

Validación en `pi@opi5` con `lphant-engine 0.5.9` (ARM64), puerto BitTorrent
`51413` y reenvío del router apuntando a `192.168.2.25:51413`. IP pública
`91.116.161.248`.

- **Semilla temporal**: `/tmp/opencode/t41g/lphant-t41g-public.bin` de
  `231169` bytes, `15` piezas de `16384` bytes, infohash
  `b04250a3f2ac628970d5102db4b7cc7373e71605`, SHA-256
  `b193e5040bc5969a6d7d9fc756e25afde5fab81c1f1b3f8ba9ae49f867c60d15`.
  `bt add` mostró `live 100.0% 231169/231169`; tracker temporal local en
  puerto `6969` y `bt remove /delete` limpiaron el estado al terminar.
- **Alcance WAN**: `check-host.net` petición `6246efbck543` contra
  `91.116.161.248:51413`: Canadá `2.20 s`, Suiza `1.08 s` (conectados; India
  `null`). El puerto `51500` antiguo ya no responde (`Connection timed out`).
- **Prueba real de datos**: peer BitTorrent Python (BEP 3) contra
  `91.116.161.248:51413` desde `vf2` (`192.168.2.30`, NAT loopback del router):
  handshake correcto, `bitfield fffe`, `unchoked`, 15/15 piezas recibidas y
  verificadas SHA-1:
  `REMOTE_DOWNLOAD_OK size=231169 pieces=15
  sha256=b193e5040bc5969a6d7d9fc756e25afde5fab81c1f1b3f8ba9ae49f867c60d15`.
  También se verificó transferencia directa por LAN y el contador
  `uploaded_bytes` de `lphant-engine` subió a `462338` (dos transferencias
  completas de 231169 bytes).
- **Bug detectado y corregido**: con `MaxUploadRate=10` KB/s,
  `librqbit`/governor rechazaba cada petición de bloque de 16 KiB
  (`InsufficientCapacity`) y cerraba la conexión. Los límites de tasa pasados
  a `librqbit` se limitan ahora a un mínimo de `16384` B/s; verificado con
  transferencia completa de 15/15 piezas vía IP pública.
- Temporales de `vf2` y del tracker local eliminados; no se versionan
  binarios ni torrents de prueba.
