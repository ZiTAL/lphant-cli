#!/usr/bin/env bash
# Single-instance lock and clean signal shutdown.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
HOME_DIR=$(mktemp -d /tmp/lphant-cli-life.XXXXXX)
PID=""

cleanup() {
    if [[ -n "$PID" ]] && kill -0 "$PID" 2>/dev/null; then
        kill -TERM "$PID" 2>/dev/null || true
        wait "$PID" 2>/dev/null || true
    fi
    rm -rf "$HOME_DIR"
}
trap cleanup EXIT

"$ROOT/build.sh" >/dev/null

echo "== start first instance =="
( sleep 90 ) | HOME="$HOME_DIR" "$ROOT/run.sh" >"$HOME_DIR/first.log" 2>&1 &
PID=$!

for _ in $(seq 1 60); do
    grep -q "lphant>" "$HOME_DIR/first.log" 2>/dev/null && break
    sleep 0.25
done
grep -q "lphant>" "$HOME_DIR/first.log" || { echo "first instance did not start"; exit 1; }

echo "== second instance is rejected =="
set +e
HOME="$HOME_DIR" timeout 30 "$ROOT/run.sh" </dev/null >"$HOME_DIR/second.log" 2>&1
second=$?
set -e
[[ $second -eq 3 ]] || { echo "second instance exit=$second (expected 3)"; cat "$HOME_DIR/second.log"; exit 1; }
grep -q "already running" "$HOME_DIR/second.log" || { echo "missing lock message"; exit 1; }

echo "== SIGTERM closes the kernel cleanly =="
kill -TERM "$PID"
set +e
wait "$PID"
status=$?
set -e
PID=""
[[ $status -eq 0 ]] || { echo "kernel exit=$status (expected 0)"; exit 1; }
grep -q "lphant closed" "$HOME_DIR/first.log" || { echo "missing clean shutdown"; exit 1; }

CONFIG="$HOME_DIR/.local/share/Lphant/config.xml"
[[ -f "$CONFIG" ]] || { echo "config.xml was not written"; exit 1; }

echo "lifecycle: ok"
