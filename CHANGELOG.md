# Changelog

## 0.3.0 — 2026-12-09

### Added
- Native Rust CLI (`rust/`) that supervises the Mono host over pipes:
  `--exec`, interactive REPL, `--quiet`, host/Mono/kernel discovery.
- Structural API discovery with Mono.Cecil (`--discover`): session ctor,
  gateway array, config type, start (`INIT_KRN`) and close (`config.d()`).
- Distributable packages: `tools/package.sh` and `tools/package.sh --with-mono`.
- Single-instance lock (`flock`; named Mono mutex is not cross-process).
- Clean shutdown on `SIGINT`/`SIGTERM`/`SIGHUP` via `CloseKernel`.
- Web interface control: `version`, `web on|off|status|url|open`.
- `tools/setup-vendor.sh` and packaging scripts.
- CI workflow: builds the Mono host and the Rust CLI on Ubuntu.

### Fixed
- HTTP status line `HTTP/1.x` → `HTTP/1.1` in a patched sibling copy
  (`eLePhant.http11.dll`); modern browsers and curl rejected the original.
- `setconfig WebInterfacePort` is not in the 3.51 telnet parser; the host
  updates the preference through `ah.b(string, object)` instead.
- EOF handling: the 3.51 command loop crashed on `null` and lost buffered
  lines because it creates a `StreamReader` per line. `LineStream` serves one
  line per read and answers `exit` at EOF.
- Web password hint: the stored `RemotePassword` is a hash; the login password
  is the plaintext given to `setpass`.

## 0.2.0 — 2026-12-09

### Added
- Mono host port of `lphant-CmdLine` 1.08 to the obfuscated 3.51 kernel:
  `l7` (CKernel), `l7.k` (`ff[]` gateways), `l7.f()`/`l7.b()`, `cg` session.
- `--api-check` with SHA-256 verification of the 3.51 kernel.
- Evidence and mapping documentation (`analysis/`).
- Tests: smoke, lifecycle (lock + signals) and web end-to-end.

## 0.1.0 — 2026-12-09

### Added
- Initial decompilation of the 1.08 command line client and the 3.51 kernel.
- In-process reflection bootstrap and telnet session wiring.
