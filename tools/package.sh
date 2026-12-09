#!/usr/bin/env bash
# Build a relocatable lphant-cli distribution.
#
#   tools/package.sh                 # app + kernel, uses system/LPHANT_MONO mono
#   tools/package.sh --with-mono     # also bundles the local Mono runtime
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
MONO="$ROOT/toolchain/monosys/usr"
VERSION=$(sed -n 's/.*public const string Version = "\([^"]*\)".*/\1/p' "$ROOT/src/LphantCli/HostCommands.cs")
WITH_MONO=0

if [[ "${1:-}" == "--with-mono" ]]; then
    WITH_MONO=1
fi

SUFFIX=""
if [[ "${1:-}" == "--with-mono" ]]; then
    SUFFIX="-with-mono"
fi
NAME="lphant-cli-$VERSION-linux-x64$SUFFIX"
DIST="$ROOT/dist/$NAME"

rm -rf "$DIST"
mkdir -p "$DIST/bin/kernel/Language"

echo "== build =="
"$ROOT/build.sh" >/dev/null

echo "== copy app =="
cp "$ROOT/build/lphantCli.exe" "$DIST/bin/"
CECIL="$MONO/lib/mono/gac/Mono.Cecil/0.11.1.0__0738eb9f132ed756/Mono.Cecil.dll"
if [[ ! -f "$CECIL" ]]; then
    CECIL=$(find "$MONO/lib/mono/gac/Mono.Cecil" -name Mono.Cecil.dll | sort | tail -1)
fi
cp "$CECIL" "$DIST/bin/Mono.Cecil.dll"

echo "== copy kernel =="
for file in eLePhant.dll eLePhantRes.dll ICSharpCode.SharpZipLib.dll license.txt server.met; do
    cp "$ROOT/vendor/lphant-3.51/app/$file" "$DIST/bin/kernel/"
done
cp "$ROOT"/vendor/lphant-3.51/app/Language/kernel_*.xml "$DIST/bin/kernel/Language/"

echo "== rust cli =="
if [[ -f "$ROOT/rust/Cargo.toml" ]] && command -v cargo >/dev/null; then
    (cd "$ROOT/rust" && cargo build --release --offline >/dev/null 2>&1 || cargo build --release >/dev/null)
    cp "$ROOT/rust/target/release/lphant-cli" "$DIST/lphant-cli"
else
    echo "cargo not found, skipping the native CLI" >&2
fi

echo "== launcher =="
cat >"$DIST/run.sh" <<'LAUNCHER'
#!/usr/bin/env bash
set -euo pipefail
DIR=$(cd "$(dirname "$0")" && pwd)

MONO_BIN=${LPHANT_MONO:-}
if [[ -z "$MONO_BIN" ]]; then
    if [[ -x "$DIR/runtime/bin/mono" ]]; then
        MONO_BIN="$DIR/runtime/bin/mono"
        export LD_LIBRARY_PATH="$DIR/runtime/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        export MONO_PATH="$DIR/runtime/lib/mono/4.5${MONO_PATH:+:$MONO_PATH}"
    else
        MONO_BIN=$(command -v mono || true)
    fi
fi

if [[ -z "$MONO_BIN" || ! -x "$MONO_BIN" ]]; then
    echo "lphant-cli: Mono not found. Install mono or set LPHANT_MONO=/path/to/mono" >&2
    exit 1
fi

exec "$MONO_BIN" "$DIR/bin/lphantCli.exe" --kernel "$DIR/bin/kernel" "$@"
LAUNCHER
chmod +x "$DIST/run.sh"

cat >"$DIST/README.txt" <<EOF
lphant-cli $VERSION
===================

Port del cliente de consola de Lphant al kernel 3.51.

  ./run.sh --api-check          # Mono host CLI
  ./run.sh
  ./lphant-cli --api-check      # CLI nativa (Rust), gestiona el host Mono
  ./lphant-cli
  ./lphant-cli --help

Comandos propios: version, web [status|on [puerto]|off|url|open].
El resto (help, status, files, servers, uploads, setconfig, setpass, exit)
los ejecuta el kernel 3.51.

Requiere Mono >= 6.12 salvo que este paquete incluya runtime/ (--with-mono).
El binario del kernel se parchea al arrancar (HTTP/1.x -> HTTP/1.1) en una
copia eLePhant.http11.dll; el original no se modifica.

El kernel escribe config.xml/known.met en ~/.local/share/Lphant (o junto a
eLePhant.dll si ya hay un config.xml alli).
EOF

if [[ $WITH_MONO -eq 1 ]]; then
    echo "== bundle mono =="
    mkdir -p "$DIST/runtime"
    cp -a "$MONO/." "$DIST/runtime/"
    # usr/etc is a symlink in the extracted toolchain; give the bundle a real
    # etc/mono tree so prefix detection works from runtime/bin/mono.
    rm -f "$DIST/runtime/etc"
    cp -a "$ROOT/toolchain/monosys/etc" "$DIST/runtime/etc"
fi

echo "== archive =="
mkdir -p "$ROOT/dist"
tar -C "$ROOT/dist" -czf "$ROOT/dist/$NAME.tar.gz" "$NAME"
if command -v sha256sum >/dev/null; then
    (cd "$ROOT/dist" && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
fi

echo "built $ROOT/dist/$NAME.tar.gz"
du -h "$ROOT/dist/$NAME.tar.gz"
