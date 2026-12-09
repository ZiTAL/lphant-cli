# Lphant 3.51 console port — API map

## Targets

| Artifact | SHA-256 | Notes |
|---|---|---|
| `vendor/lphantcli-1.08/lphantCmdLine.exe` | `b0ccbe70…4d71b005b` | .NET 1.1, 2 methods, no obfuscation |
| `vendor/lphantcli-1.08/eLePhant.dll` | — | kernel 1.08, public names |
| `vendor/lphant-3.51/app/eLePhant.dll` | `20fb2ff1d5d0af2e998e2f9a872e19663915e0d7ccf97e86221cb0d636d10a8b` | kernel 3.51, **Dotfuscator** |
| `vendor/lphant-3.51/app/eLePhantClient.exe` | — | WinForms client 3.51 |

REA evidence (session bundle in `analysis/rea-session.json`):

- `inspect_managed_artifact` 1.08 `lphantCmdLine.exe`: `ev_0b5516dc…` (assembly `ClientCmdLine 1.0.6.30729`, runtime v1.1.4322)
- `inspect_managed_members` 1.08 `lphantCmdLine.exe`: `ev_00bd4e2c…` (type `eLePhant.ClientCmdLine.ClientCmd`, 2 methods)
- `inspect_managed_artifact` 3.51 `eLePhant.dll`: `ev_d157deae…` (`eLePhant 3.51.0.21753`, 459 types, 3154 methods)
- `inspect_managed_members` 3.51 `eLePhant.dll` (`type_names: ["f"]`): `ev_048d5f65…` (discarded candidate)
- `inspect_managed_members` 3.51 `eLePhant.dll` (`type_names: ["cg"]`): `ev_2fbe5c8b…` (`cg::e(string)` = token `0x060005e4`, IL offset `0x86` on `StartsWith`)

C# reconstruction: ILSpy 9.1.0.7988 (`toolchain/ilspy`), outputs in `decompiled/`.

## Original client (1.08)

```csharp
internal class ClientCmd {
    private static CKernel kernel;
    private static CInterfaceGateway krnGateway;

    [STAThread]
    public static void Main(string[] args) {
        Console.WriteLine("Starting lphant!");
        kernel = new CKernel();
        krnGateway = CKernel.InterfaceGateway[0];
        krnGateway.StartKernel();
        krnGateway.InitializeLocalTelnetSession(
            Console.OpenStandardOutput(), Console.OpenStandardInput());
        Console.WriteLine("Closing lphant!");
        krnGateway.CloseKernel();
        Console.WriteLine("lphant closed");
    }
}
```

- `CKernel.StartKernel()` → static `CKernel.StartKernel()`:
  shared files, UDP/TCP listeners, telnet listener, IP filter, `server.met`, version check, auto-reconnect.
- `InitializeLocalTelnetSession(out, in)` → `CKernel.LocalTelnetSession =
  new CTelnetSession(this, out, in, in_IsLocal: true)`.
  The `CTelnetSession` constructor **runs the whole command loop synchronously**
  (banner → prompt → commands → `exit`), then returns.
- `CloseKernel()` → static `CKernel.CloseKernel()`.

## Changes in 3.51

`eLePhant.dll` is Dotfuscator-renamed; there are no `CKernel`, `CInterfaceGateway`
or `CTelnetSession` names. Structural mapping recovered from IL and metadata:

| 1.08 | 3.51 | Evidence |
|---|---|---|
| `CKernel` | `l7` (`sealed class`, static fields, `config.xml`) | `eLePhant.decompiled.cs` `class l7` |
| `CKernel.InterfaceGateway` (`CInterfaceGateway[]`) | `public static ff[] k = new ff[5]` | `l7.k`, element `k[0]` created in ctor |
| `CKernel.StartKernel()` | `internal static void l7.f()` (logs `INIT_KRN`) | decompiled body |
| `CKernel.CloseKernel()` | `internal static void l7.b()` | decompiled body |
| `CInterfaceGateway` | `public class ff : MarshalByRefObject` | 2525-line class |
| `CTelnetSession(gw, out, in, isLocal)` | `public class cg(ff, Stream, Stream, bool)` | `cg` ctor |
| `InitializeLocalTelnetSession` | direct `new cg(l7.k[0], out, in, true)` | `hr` uses `new cg(l7.k[0], stream, stream, false)` |

The kernel constructor `l7()` already creates the gateway:

```csharp
l7.k[0] = new ff();
l7.k[0].a = true;
```

So the port does not need the old `InterfaceGateway[0]` lookup semantics; it reads
the static array after construction.

## Port flow (`src/LphantCli/Program.cs`)

1. `Assembly.LoadFrom(eLePhant.dll)` + `AssemblyResolve` from the kernel directory.
2. Verify SHA-256 against the known 3.51 build (warning only).
3. Resolve `l7`, `ff`, `cg`; validate the shape:
   - static array field `l7.k`, element type derives `MarshalByRefObject`
   - static void `l7.f()` / `l7.b()`
   - ctor `cg(ff, Stream, Stream, bool)`
4. `new l7()`.
5. `l7.k[0]`.
6. `l7.f()` — start kernel.
7. `new cg(gateway, stdout, stdio-wrapper, isLocal: true)` — blocking session.
8. `l7.b()` — close kernel in a `finally`.

## Behaviour found while testing

- Kernel 3.51 boots and the telnet console works under Mono 6.12
  (`eLePhant v3.51 … Kernel Initialized`, 43 servers, `help`, `files`, `servers`).
- **EOF bug**: unlike 1.08, the 3.51 session reads `null` at EOF and calls
  `string.StartsWith` on it (`cg.e`, IL offset `0x86`, `ldarg.1` +
  `ldstr "connect"`), throwing `NullReferenceException`.
- **Per-line reader bug**: `cg.l()` creates a new `StreamReader` for every line
  (`new StreamReader(x, Encoding.Default); return ReadLine();`). With a pipe,
  the first reader buffers every line and the rest are lost, so the session sees
  EOF immediately. The kernel works on sockets because data arrives line by
  line.
- **Pager**: paged commands (`servers`, `files`) print `Press Enter` and consume
  one line, so an injected EOF marker can be swallowed by the pager.

The port wraps stdin in `LineStream`: a background thread reads stdin line by
line and the stream serves at most one line per `Read`. At EOF it answers every
read with `exit`, so a pager may consume one and the command loop still gets the
next, reproducing 1.08 behaviour (clean shutdown + `CloseKernel`).
- `l7()` reads `config.xml` from the directory of `eLePhant.dll` when present,
  otherwise from `$XDG_DATA_HOME/Lphant` (`~/.local/share/Lphant`).
- Language files are expected at `<kernel dir>/Language/kernel_*.xml`.
- `l7.f()` performs network work (UPnP, `server.met`, version check); failures
  are logged but do not stop the console.

## Remaining unknowns

- The 3.51 telnet command set differs from 1.08: `version` is not a command
  (`help` lists the 3.51 commands). The port does not change command semantics.
- `ff` is a `MarshalByRefObject`; in-process use is fine, but .NET Remoting
  compatibility with the 3.51 GUI has not been exercised.
- Only the exact 3.51 build above is mapped by name. Other builds would need a
  new profile (or structural discovery) because Dotfuscator renames are not stable.
