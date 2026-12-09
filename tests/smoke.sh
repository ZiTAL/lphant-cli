#!/usr/bin/env bash
# Smoke test: validate the obfuscated API mapping and run one console session.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
HOME_DIR=$(mktemp -d /tmp/lphant-cli-test.XXXXXX)
trap 'rm -rf "$HOME_DIR"' EXIT

echo "== api-check =="
"$ROOT/run.sh" --api-check --kernel "$ROOT/vendor/lphant-3.51/app"

echo "== session: status =="
output=$(printf 'status\nexit\n' | HOME="$HOME_DIR" timeout 90 \
    "$ROOT/run.sh" --kernel "$ROOT/vendor/lphant-3.51/app" 2>&1)

printf '%s\n' "$output" | grep -q "Connected to:"
printf '%s\n' "$output" | grep -q "lphant closed"
printf '%s\n' "$output" | grep -q "Closing lphant!"

echo "== session: eof without exit =="
output=$(printf 'status\n' | HOME="$HOME_DIR" timeout 90 \
    "$ROOT/run.sh" --kernel "$ROOT/vendor/lphant-3.51/app" 2>&1)

printf '%s\n' "$output" | grep -q "lphant closed"

echo "smoke: ok"
