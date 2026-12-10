#!/usr/bin/env bash
# Hito 0: de-ofusca la decompilación del kernel 3.51 e intenta recompilarla.
#
# Requiere:
#   - dotnet SDK 8 (Roslyn: soporta C# 8/9, que mcs no acepta)
#   - Mono 4.5 reference assemblies (/usr/lib/mono/4.5)
#   - python3
#
# Salidas en reference/build/:
#   eLePhant.renamed.cs   fuente de-ofuscada (solo renombrado)
#   eLePhant.fixed.cs     + arreglos estructurales (interfaces/abstract/ref)
#   *.log                 diagnósticos del compilador
set -uo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
REF="$ROOT/reference"
OUT="$REF/build"
mkdir -p "$OUT"

CSC=$(ls /usr/lib/dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)
if [[ -z "$CSC" ]]; then
    echo "csc no encontrado; instala dotnet-sdk-8.0" >&2
    exit 2
fi

REFS=()
for a in mscorlib System System.Core System.Xml System.Web System.Drawing \
         System.Runtime.Remoting System.Runtime.Serialization.Formatters.Soap \
         ICSharpCode.SharpZipLib; do
    REFS+=("-r:/usr/lib/mono/4.5/$a.dll")
done

echo "== deobfuscate =="
dotnet run --project "$REF/Deobfuscate" -c Release -- \
    fastrename "$ROOT/decompiled/kernel351/eLePhant.decompiled.cs" "$OUT/eLePhant.renamed.cs"

echo "== structural fixups =="
python3 "$REF/fixups.py" "$OUT/eLePhant.renamed.cs" "$OUT/eLePhant.fixed.cs"

echo "== compile de-obfuscated =="
dotnet "$CSC" -nologo -nostdlib -unsafe -target:library \
    -out:"$OUT/eLePhant.renamed.dll" "${REFS[@]}" \
    "$OUT/eLePhant.renamed.cs" > "$OUT/renamed.log" 2>&1
echo "renamed: $(grep -cE ': error CS[0-9]+' "$OUT/renamed.log") errors"

echo "== compile with fixups =="
dotnet "$CSC" -nologo -nostdlib -unsafe -target:library \
    -out:"$OUT/eLePhant.ref.dll" "${REFS[@]}" \
    "$OUT/eLePhant.fixed.cs" > "$OUT/fixed.log" 2>&1
echo "fixed:   $(grep -cE ': error CS[0-9]+' "$OUT/fixed.log") errors"

grep -oE 'error CS[0-9]+' "$OUT/fixed.log" | sort | uniq -c | sort -rn
