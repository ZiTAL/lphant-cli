# lphant-cli

[![CI](https://github.com/ZiTAL/lphant-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/ZiTAL/lphant-cli/actions/workflows/ci.yml)

Port del cliente de consola de **Lphant** (`lphant-CmdLine-v1.08`) al kernel
**Lphant 3.51**, que está ofuscado con Dotfuscator. El kernel se arranca en
proceso por reflexión y su sesión telnet local se conecta a stdin/stdout. La
interfaz web del propio kernel (estilo amuleweb) se activa desde la CLI.


## Motor Rust (`engine/`)

El objetivo del proyecto es sustituir el host Mono por un motor nativo en Rust.
El workspace `engine/` contiene eDonkey, Kad, BitTorrent (librqbit), web y el
binario `lphant-engine`, con 233 tests y una suite diferencial contra el kernel
3.51 verificado:

```bash
cd engine
cargo test --workspace
cargo run -p lphant-cli-engine --bin lphant-engine -- --help
```

Ver `engine/README.md`, `ROADMAP-REMAINING.md` y `analysis/hito3.md`.

Hay dos frontales equivalentes:

- `run.sh` — host Mono (C#), la implementación de referencia.
- `rust/target/release/lphant-cli` — CLI nativa en Rust que gestiona el host
  Mono por pipes (REPL, `--exec`, señales, tiempos de espera).

```
./build.sh
./run.sh --api-check
./run.sh
```

CLI nativa:

```
cd rust && cargo build --release
./target/release/lphant-cli --api-check
./target/release/lphant-cli
./target/release/lphant-cli -e "setpass mipassword" -e "web on 4711"
```

## Obtener los binarios originales

Este repositorio **no redistribuye** los binarios de Lphant. Antes de compilar o
ejecutar, copia los artefactos originales a `vendor/`:

```
./tools/setup-vendor.sh ~/Downloads/lphant-CmdLine-v1.08.zip \
                       ~/Downloads/3.51_Lphant-v3.51-Installer.exe
```

Requiere `7z` (p7zip) e `innoextract`; deja `vendor/lphantcli-1.08/` y
`vendor/lphant-3.51/app/` con las DLLs y ejecutables originales.

Requiere el toolchain de Mono incluido en `toolchain/monosys` (extraído de los
paquetes de Arch `mono` y `libgdiplus`; no se instala nada en el sistema).

## Uso

```
lphant-cli [--kernel PATH] [--api-check] [--discover] [--no-lock]
           [--no-web-patch] [--version]

  --kernel PATH    directorio (o DLL) con eLePhant.dll
                   por defecto: $LPHANT_KERNEL o vendor/lphant-3.51/app
  --api-check      valida el mapeo de la API y sale
  --discover       resuelve la API ofuscada por estructura (Cecil) en vez de
                   por nombre; se usa solo si el perfil no coincide
  --no-lock        no toma el lock de instancia (tests)
  --no-web-patch   no parchea la línea HTTP/1.x del kernel
  --version        versión del port
```

Comandos propios (no llegan al kernel):

| comando | efecto |
|---|---|
| `version` | versión de lphant-cli y del kernel |
| `web` / `web status` | estado de la interfaz web y listener |
| `web on [puerto]` | activa la web (puerto por defecto 4711) |
| `web off` | desactiva la web y destruye el listener |
| `web url` / `web open` | imprime / abre la URL |

El resto lo ejecuta el kernel 3.51: `help`, `status`, `files`, `servers`,
`uploads`, `setconfig`, `setpass`, `search`, `addlink`, `exit`…

Para entrar en la web:

```
lphant> setpass mipassword
lphant> web on 4711
# navegador: http://127.0.0.1:4711/  (usuario: sin usuario; password: mipassword)
```

## CLI nativa (Rust)

`rust/src/main.rs` es un binario sin dependencias externas:

- lanza `mono lphantCli.exe` y reenvía stdout/stderr byte a byte (mantiene el
  prompt `lphant> ` y los colores);
- lee stdin en un hilo y un canal, de modo que `SIGINT`/`SIGTERM`/`SIGHUP`
  interrumpen y piden `exit` al kernel (cierre limpio, `config.xml` guardada);
- `--exec CMD` (repetible) ejecuta comandos y termina;
- localiza host, Mono y kernel por argumentos, entorno, layout del paquete o
  árbol de desarrollo; `--quiet`, `--version`.

Los comandos `web ...` y `version` los atiende el host Mono (que ve la config
en vivo); la CLI nativa controla el terminal, los tiempos y los códigos de
salida. No reimplementa el motor ni la UI web.

## Estructura

```
CHANGELOG.md              historial de versiones
build.sh, run.sh          compilación y ejecución (toolchain local o Mono del sistema)
rust/                     CLI nativa (Rust, sin dependencias)
tools/package.sh          tarball distribuible (opcional --with-mono)
tools/lib/                Mono.Cecil 0.11.1 (MIT) para --discover
tools/mddump.py           volcado de metadatos .NET (dnfile)
tests/smoke.sh            api-check + sesiones básicas
tests/lifecycle.sh        SIGTERM limpio + lock de instancia
tests/web.sh              login web + addelink de punta a punta
analysis/api-map.md       evidencias REA, mapeo 1.08 -> 3.51
analysis/web-interface.md web amuleweb: activación, login, bug HTTP/1.x
analysis/rea-session.json evidencias REA (local, no versionado)
analysis/eLePhant351.il   IL del kernel 3.51 (local, no versionado)
decompiled/               ILSpy: cliente 1.08, kernels y bootstrap del GUI
vendor/                   ZIP 1.08 e instalador 3.51 (local, no versionado)
src/LphantCli/            host C# (Program, LineStream, WebPatch, ...)
toolchain/                Mono 6.12 + libgdiplus + ILSpy (local)
```

## Cómo funciona

El `Main` original solo hacía:

```csharp
kernel = new CKernel();
krnGateway = CKernel.InterfaceGateway[0];
krnGateway.StartKernel();
krnGateway.InitializeLocalTelnetSession(stdout, stdin);
krnGateway.CloseKernel();
```

En 3.51 esos miembros están renombrados. Equivalente verificado:

```csharp
object kernel   = Activator.CreateInstance(l7Type);    // CKernel
Array  gateways = (Array)l7Type.GetField("k").GetValue(null);
object gateway  = gateways.GetValue(0);                 // ff (CInterfaceGateway)
l7Type.GetMethod("f", ...).Invoke(null, null);          // StartKernel
new cg(gateway, stdout, stdin, true);                   // sesión telnet local
l7Type.GetMethod("b", ...).Invoke(null, null);          // CloseKernel
```

`--discover` recupera esos nombres sin confiar en el perfil:

- sesión: ctor único `(T, Stream, Stream, bool)` con `T : MarshalByRefObject`;
- gateway: `T`; kernel: tipo con campo estático `T[]`;
- config: tipo con `c(string)->bool`, `t(string)->ushort`, `b(string)->string`
  y `b(string,object)`;
- start: `static void()` cuyo IL carga `INIT_KRN`;
- close: `static void()` que llama `config.d()` y para los listeners.

## Compatibilidad con el kernel 3.51

- **Lock de instancia**: Mono no implementa mutex nombrados entre procesos
  (verificado), así que en Linux se usa `flock` sobre
  `~/.local/share/Lphant/.lphant.lock`. En Windows se usa además el mutex del
  GUI.
- **Señales**: `SIGINT`/`SIGTERM`/`SIGHUP` cierran la sesión y ejecutan
  `CloseKernel`, guardando `config.xml` y `known.met`.
- **stdin**: el kernel 3.51 falla con `null` en EOF y `cg.l()` crea un
  `StreamReader` nuevo por línea (pierde el buffer). `LineStream` entrega una
  línea por `Read` y responde `exit` en EOF; el paginador también funciona.
- **Web HTTP/1.x**: el binario responde `HTTP/1.x 200 ok`, que los clientes
  modernos rechazan. Se genera una copia parcheada `eLePhant.http11.dll`
  (`HTTP/1.1`, mismas 4 cadenas) sin tocar el original.
- **Password web**: `RemotePassword` guarda el hash de lo que se pasa a
  `setpass`; el login usa ese texto plano, no el valor almacenado.

## Distribución

```
tools/package.sh                # dist/lphant-cli-0.3.0-linux-x64.tar.gz (~570K)
tools/package.sh --with-mono    # ...-with-mono.tar.gz (~92M, runtime incluido)
```

El paquete con Mono funciona sin `mono` en el sistema:

```
tar -xzf lphant-cli-0.3.0-linux-x64-with-mono.tar.gz
./lphant-cli-0.3.0-linux-x64-with-mono/run.sh        # host Mono
./lphant-cli-0.3.0-linux-x64-with-mono/lphant-cli    # CLI Rust
```

## Tests

```
tests/smoke.sh       # ~10 s
tests/lifecycle.sh   # ~15 s: lock + SIGTERM + config guardada
tests/web.sh         # ~30 s: login, WelcomePage, addelink
tests/all.sh
```

## Notas

- Solo está perfilado el build 3.51 con SHA-256
  `20fb2ff1d5d0af2e998e2f9a872e19663915e0d7ccf97e86221cb0d636d10a8b`;
  otros builds se resuelven con `--discover` o fallan con un mensaje claro.
- El arranque hace trabajo de red (UPnP, `server.met`, comprobación de versión);
  si no hay red se registra en el log y la consola sigue funcionando.
- La web del kernel escucha en `0.0.0.0`; usa password y firewall.

## Licencia

Lphant es GPL (Copyright (C)2003 Juanjo). Este port es código nuevo que se
enlaza en tiempo de ejecución con los binarios originales que aporta el usuario;
no redistribuye `eLePhant.dll` ni el instalador.
