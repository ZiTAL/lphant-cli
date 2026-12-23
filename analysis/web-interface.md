# Web interface (amuleweb style)

> **Estado actual del port Rust (`main`, release `0.5.10`):**
> el front-end web de `lphant-engine` conserva la inspiración amuleweb y los
> alias `.asp`, pero sirve una shell propia con navegación **Home**, **Search**,
> **Files**, **Servers**, **Config**, **Status** y **Logout**. La versión
> publicada es `v0.5.10` (release en GitHub del 2026-12-23). Capacidades
> presentes:
>
> - **Login/sesión:** password con hash, token de sesión aleatorio por login
>   (cookie `HttpOnly; SameSite=Strict`), rechazo de cookies falsificadas,
>   revocación al hacer logout o cambiar la password y conexiones atendidas de
>   forma concurrente.
> - **Servers (`/server`, alias `/servers`/`ServerPage.asp`/`ServersPage.asp`):**
>   resumen de conexión eDonkey (servidor, dirección, HighID/LowID, client ID,
>   reconexiones, último error), tabla de `server.met` con usuarios, ficheros,
>   ping, prioridad auto-guardada y acciones `Connect`, `Refresh list` y
>   `Disconnect`.
> - **Files (`/files`, alias `/shared`/`FilesPage.asp`/`SharedPage.asp`):**
>   ficheros eDonkey compartidos con tamaño, hash, prioridad de subida
>   auto-guardada por fila, ruta, peers y `SharedFolders` configuradas.
> - **Config (`/config`, alias `.asp`):** claves agrupadas en pestañas
>   (`eDonkey / Kad`, `BitTorrent`, `Network`, `Files / Sharing`, `Others`)
>   con controles tipados por tipo (selectores para bool/enum/idioma, números
>   acotados, listas separadas por comas), auto-save al cambiar cada campo
>   editable y formulario de contraseña web en `Others` (**Set** si está vacía
>   o **Change** si ya existe).
> - **Search (`/search`):** una sola consulta ejecuta búsqueda eDonkey y Kad a
>   la vez y pinta una tabla combinada con badge de red, ordenación
>   `size`/`availability` (`asc`/`desc`), acciones de descarga y errores
>   independientes por motor.
> - **Status (`/status`):** centrado en versión y conexión eDonkey; el detalle
>   completo sigue en `/api/status`, que mantiene compatibilidad y añade
>   `network`, `config`, búsqueda eDonkey/Kad y `shared`.
> - **Controles:** `POST /control` con allow-list reenvía al socket del daemon
>   o encola para el REPL en primer plano (stop/resume/cancel y BitTorrent);
>   los formularios muestran feedback Working…/Done/Error y botones
>   deshabilitados mientras trabajan.
> - **Marca y pulido:** `/assets/lphant-logo.svg` (sin login) como logo de
>   toolbar/login y favicon; pulido Cimientos de UI/UX en jerarquía, badges
>   semánticos y accesibilidad.
> - **CLI relacionado:** `connect`, `disconnect`, `servers refresh` y
>   `sharedpriority <hash-hex> <priority>`.
>
> En `Unreleased`, **eDonkey Username** (`UserName`) se edita en Config →
> eDonkey / Kad y se muestra solo lectura en Status → Runtime (`POST
> /status/username` queda como alias legacy).
>
> Validación automatizada en `engine/crates/web` y CLI/config; T41f
> (comprobación visual en navegador real) quedó completada el 2026-12-23 con
> la firma del usuario (botón Save de Change web password en azul primario) y
> T41g (seeding BitTorrent entrante público) el 2026-12-22. T42 se completó
> con la publicación de `v0.5.9` en GitHub. El resto de este documento
> describe el kernel histórico 3.51.

## Kernel original 3.51 (referencia histórica)

Lphant 3.51 already ships a browser UI inside the kernel. It is not an ASP.NET
application: `de : eo` is a raw `TcpListener` and `al` parses HTTP requests and
renders embedded templates.

## Enabling it

```
lphant> setpass mypassword
lphant> web on 4711
[lphant-cli] web: enabled on port 4711 -> http://127.0.0.1:4711/
```

- `WebInterfacePort` defaults to **0** (disabled).
- `WebInterfaceEnabled` gates whether pages are served.
- Setting the port through the preferences object (`ah.b(string, object)`)
  creates/destroys the listener at runtime (`l7.a(object, l6)` handler).
- `setconfig WebInterfacePort` is **not** accepted by the 3.51 telnet parser
  (only `WebInterfaceEnabled` is in its switch), which is why the host does not
  forward it; it updates the preference directly.

## Login

- The login form POSTs `Password` to `/login`.
- Canonical routes are `/` (home) and `/login`; historical `.asp` aliases
  (`LoginPage.asp`, `WelcomePage.asp`, `logon.asp`, ...) redirect there.
- `RemotePassword` stores `hex(MD5(bytes(char codes)))` of the value given to
  `setpass`; `CheckPw` hashes the submitted text the same way and compares.
- Therefore the **stored value is not the login password**. Use the plaintext
  you passed to `setpass`.
- A random-looking `RemotePassword` is generated on first run; until `setpass`
  is used, there is no known plaintext.

## HTTP/1.x bug and patch

The shipped binary writes the status line as:

```
HTTP/1.x 200 ok
```

Modern clients reject that (`curl: Unsupported HTTP/1 subversion`; browsers
fail the same way). The literal appears four times (200/302/404/500) in the
`#US` metadata heap as UTF-16. Replacing `HTTP/1.x` with `HTTP/1.1` is the same
byte length, so no metadata rebuild is needed.

`WebStatusLinePatch` writes a patched sibling assembly `eLePhant.http11.dll` in
the kernel directory (keeps `Language`/`config.xml` resolution intact). If the
directory is read-only it builds a private copy under `$XDG_CACHE_HOME/lphant-cli`.
The original `eLePhant.dll` is never modified. `--no-web-patch` disables it.

## Pages (embedded resources)

`LoginPage.asp`, `WelcomePage.html`, `DownloadsPage.html`,
`ConfigurationPage.html`, `ServersPage.html`, `UploadsPage.html`,
`StatusPage.html`, `DetailsPage.html`, `addlink.asp` (old templates),
`preferences.asp`, `lphant.js`, `Style.css`, error pages.

## Verified flow

```
GET  /                     -> 200 LoginPage, sets lphantSessionID
POST /login              -> 302 / (when password matches)
GET  /                    -> 200 "Home" with nav (Downloads/Config/Servers/...)
GET  /WelcomePage.asp     -> 302 / (legacy alias)
POST /DownloadsPage.asp    -> op=addelink, elink=<ed2k link>
GET  /DownloadsPage.asp    -> the added file appears
```

The same file also appears in the telnet `files` command, confirming both
interfaces share the same kernel state.

## Notes and risks

- The listener binds `0.0.0.0`, not loopback. Use `setpass` and a firewall.
- No TLS; do not expose it to untrusted networks.
- The banner suggests `http://127.0.0.1:4662/`, but 4662 is the eDonkey TCP
  port; pick a free port (4711 is the aMule convention).
- Responses are always gzip-encoded; `curl --compressed` is needed to read them.
