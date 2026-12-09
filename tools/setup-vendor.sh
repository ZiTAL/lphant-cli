#!/usr/bin/env bash
# Populate vendor/ with the original Lphant artifacts (not redistributed here).
#
#   tools/setup-vendor.sh lphant-CmdLine-v1.08.zip 3.51_Lphant-v3.51-Installer.exe
#
# Requires 7z (p7zip) and innoextract.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
CMDLINE=${1:-}
INSTALLER=${2:-}

if [[ -z "$CMDLINE" || -z "$INSTALLER" ]]; then
    echo "usage: $0 <lphant-CmdLine-v1.08.zip> <3.51_Lphant-v3.51-Installer.exe>" >&2
    exit 1
fi

for file in "$CMDLINE" "$INSTALLER"; do
    [[ -f "$file" ]] || { echo "error: not found: $file" >&2; exit 1; }
done

command -v 7z >/dev/null || { echo "error: 7z (p7zip) is required" >&2; exit 1; }
command -v innoextract >/dev/null || { echo "error: innoextract is required" >&2; exit 1; }

mkdir -p "$ROOT/vendor/lphantcli-1.08" "$ROOT/vendor/lphant-3.51"

echo "== lphant-CmdLine 1.08 =="
7z x -y "-o$ROOT/vendor/lphantcli-1.08" "$CMDLINE" >/dev/null

echo "== Lphant 3.51 installer =="
innoextract -e -d "$ROOT/vendor/lphant-3.51" "$INSTALLER" >/dev/null
# Toolbar payload is not needed by the CLI.
rm -rf "$ROOT/vendor/lphant-3.51/tmp"

echo "vendor ready:"
ls "$ROOT/vendor/lphantcli-1.08/lphantCmdLine.exe" \
   "$ROOT/vendor/lphant-3.51/app/eLePhant.dll"
