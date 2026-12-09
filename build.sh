#!/usr/bin/env bash
# Compile lphantCli.exe. Uses the local Mono toolchain when present, otherwise
# the system Mono (mcs + mono) installed by the CI or the user.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")" && pwd)

CECIL="$ROOT/tools/lib/Mono.Cecil.dll"
if [[ ! -f "$CECIL" ]]; then
    MONO="$ROOT/toolchain/monosys/usr"
    CECIL=$(find "$MONO/lib/mono/gac/Mono.Cecil" -name Mono.Cecil.dll 2>/dev/null | sort | tail -1 || true)
fi
if [[ ! -f "$CECIL" ]]; then
    echo "error: Mono.Cecil.dll not found (tools/lib or the Mono GAC)" >&2
    exit 1
fi

mkdir -p "$ROOT/build"

if [[ -x "$ROOT/toolchain/monosys/usr/bin/mono" ]]; then
    MONO="$ROOT/toolchain/monosys/usr"
    export LD_LIBRARY_PATH="$MONO/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    COMPILER=("$MONO/bin/mono" "$MONO/lib/mono/4.5/mcs.exe")
elif command -v mcs >/dev/null 2>&1; then
    COMPILER=("$(command -v mcs)")
elif command -v mono >/dev/null 2>&1 && [[ -f /usr/lib/mono/4.5/mcs.exe ]]; then
    COMPILER=("$(command -v mono)" "/usr/lib/mono/4.5/mcs.exe")
else
    echo "error: Mono/mcs not found (install mono-devel or populate toolchain/)" >&2
    exit 1
fi

"${COMPILER[@]}" \
    -langversion:5 \
    -target:exe \
    -optimize+ \
    -r:"$CECIL" \
    -out:"$ROOT/build/lphantCli.exe" \
    "$ROOT"/src/LphantCli/*.cs

# Keep Cecil next to the executable so the runtime resolves it without a GAC.
cp "$CECIL" "$ROOT/build/Mono.Cecil.dll"

echo "built $ROOT/build/lphantCli.exe"
