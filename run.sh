#!/usr/bin/env bash
# Run the Lphant 3.51 console port (local Mono toolchain or system mono).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")" && pwd)

if [[ ! -f "$ROOT/build/lphantCli.exe" ]]; then
    "$ROOT/build.sh"
fi

if [[ -x "$ROOT/toolchain/monosys/usr/bin/mono" ]]; then
    MONO_DIR="$ROOT/toolchain/monosys/usr"
    export LD_LIBRARY_PATH="$MONO_DIR/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    MONO_BIN="$MONO_DIR/bin/mono"
else
    MONO_BIN=$(command -v mono || true)
fi

if [[ -z "$MONO_BIN" || ! -x "$MONO_BIN" ]]; then
    echo "lphant-cli: mono not found (install mono or populate toolchain/)" >&2
    exit 1
fi

exec "$MONO_BIN" "$ROOT/build/lphantCli.exe" "$@"
