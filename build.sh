#!/usr/bin/env bash
# Compile lphantCli.exe with the locally extracted Mono toolchain.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")" && pwd)
MONO="$ROOT/toolchain/monosys/usr"

if [[ ! -x "$MONO/bin/mono" ]]; then
    echo "error: Mono toolchain not found at $MONO" >&2
    exit 1
fi

export LD_LIBRARY_PATH="$MONO/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
CECIL="$MONO/lib/mono/gac/Mono.Cecil/0.11.1.0__0738eb9f132ed756/Mono.Cecil.dll"
if [[ ! -f "$CECIL" ]]; then
    CECIL=$(find "$MONO/lib/mono/gac/Mono.Cecil" -name Mono.Cecil.dll | sort | tail -1)
fi
if [[ ! -f "$CECIL" ]]; then
    echo "error: Mono.Cecil.dll not found in the Mono toolchain" >&2
    exit 1
fi

mkdir -p "$ROOT/build"

"$MONO/bin/mono" "$MONO/lib/mono/4.5/mcs.exe" \
    -langversion:5 \
    -target:exe \
    -optimize+ \
    -r:"$CECIL" \
    -out:"$ROOT/build/lphantCli.exe" \
    "$ROOT"/src/LphantCli/*.cs

echo "built $ROOT/build/lphantCli.exe"
