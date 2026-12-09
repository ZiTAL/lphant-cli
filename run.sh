#!/usr/bin/env bash
# Run the Lphant 3.51 console port under the locally extracted Mono toolchain.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")" && pwd)
MONO="$ROOT/toolchain/monosys/usr"

if [[ ! -f "$ROOT/build/lphantCli.exe" ]]; then
    "$ROOT/build.sh"
fi

export LD_LIBRARY_PATH="$MONO/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$MONO/bin/mono" "$ROOT/build/lphantCli.exe" "$@"
