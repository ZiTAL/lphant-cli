#!/usr/bin/env bash
# End-to-end web interface: enable, login, add an elink, verify it.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
HOME_DIR=$(mktemp -d /tmp/lphant-cli-web.XXXXXX)
PORT=${LPHANT_TEST_PORT:-4729}
JAR="$HOME_DIR/cookies.txt"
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

echo "== start kernel with web interface on :$PORT =="
( printf 'setpass test123\nweb on %s\n' "$PORT"; sleep 40; printf 'exit\n' ) |
    HOME="$HOME_DIR" "$ROOT/run.sh" >"$HOME_DIR/web.log" 2>&1 &
PID=$!

ready=""
for _ in $(seq 1 80); do
    code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$PORT/" 2>/dev/null || true)
    if [[ "$code" == "200" ]]; then ready=1; break; fi
    sleep 0.5
done
[[ -n "$ready" ]] || { echo "web interface did not answer on $PORT"; tail -30 "$HOME_DIR/web.log"; exit 1; }

echo "== login =="
curl -s --compressed -c "$JAR" -o /dev/null "http://127.0.0.1:$PORT/"
code=$(curl -s -o /dev/null -w '%{http_code}' --compressed -b "$JAR" -c "$JAR" \
    -d "Password=test123" "http://127.0.0.1:$PORT/LoginPage.asp")
[[ "$code" == "302" ]] || { echo "login returned $code (expected 302)"; exit 1; }

echo "== home page =="
curl -s --compressed -b "$JAR" -c "$JAR" -o "$HOME_DIR/home.html" \
    "http://127.0.0.1:$PORT/WelcomePage.asp"
grep -q "<title>Home</title>" "$HOME_DIR/home.html" || { echo "home page not rendered"; exit 1; }

echo "== add elink =="
LINK='ed2k://|file|test.txt|100|0123456789ABCDEF0123456789ABCDEF|/'
curl -s --compressed -b "$JAR" -c "$JAR" \
    --data-urlencode "op=addelink" --data-urlencode "elink=$LINK" \
    -o /dev/null "http://127.0.0.1:$PORT/DownloadsPage.asp"
curl -s --compressed -b "$JAR" -c "$JAR" -o "$HOME_DIR/downloads.html" \
    "http://127.0.0.1:$PORT/DownloadsPage.asp"
grep -q "test.txt" "$HOME_DIR/downloads.html" || { echo "elink was not added"; exit 1; }

echo "web: ok"
