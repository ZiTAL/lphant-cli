# Web interface (amuleweb style)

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

- The login form POSTs `Password` to `/LoginPage.asp`.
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
POST /LoginPage.asp        -> 302 WelcomePage.asp (when password matches)
GET  /WelcomePage.asp      -> 200 "Home" with nav (Downloads/Config/Servers/...)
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
