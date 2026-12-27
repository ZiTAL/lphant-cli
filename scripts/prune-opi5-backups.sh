#!/usr/bin/env bash
# Keeps only the two newest lphant-engine and config.xml backups on opi5.
set -euo pipefail
ssh pi@opi5 'bash -s' <<'REMOTE'
set -euo pipefail
prune() {
  local dir="$1" pattern="$2" keep="$3"
  mapfile -t files < <(find "$dir" -maxdepth 1 -type f -name "$pattern" -printf '%T@ %p\n' | sort -nr | cut -d' ' -f2-)
  local i
  for ((i = keep; i < ${#files[@]}; i++)); do
    rm -f -- "${files[$i]}"
  done
  printf 'kept %d, removed %d from %s\n' \
    "$(( ${#files[@]} < keep ? ${#files[@]} : keep ))" \
    "$(( ${#files[@]} > keep ? ${#files[@]} - keep : 0 ))" "$dir"
}
prune /home/pi 'lphant-engine.bak*' 2
prune /home/pi/.config/lphant 'config.xml.bak-*' 2
REMOTE
