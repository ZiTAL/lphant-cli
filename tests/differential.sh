#!/usr/bin/env bash
# Differential parity checks: Rust engine vs the verified 3.51 kernel.
#
# Covers the deterministic, offline surface:
#   - `status` header lines
#   - the 3.51 help commands (the Rust help is a superset)
#   - `setpass` -> RemotePassword MD5 in config.xml
#   - `ed2k://` -> 001.part.met bytes (date field excluded)
#   - empty `files`/`uploads`/`shared` messages
#   - network login/search wire against a local mock server (T23):
#     search compared byte for byte, login by tags with the volatile
#     user hash / user name / version fields normalized
#
# Requires Mono and the vendor kernel (same prerequisites as smoke.sh);
# the network section also needs python3 and is skipped without it.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
KERNEL="$ROOT/vendor/lphant-3.51/app"
ENGINE="$ROOT/engine/target/debug/lphant-engine"

if ! command -v mono >/dev/null 2>&1; then
    echo "differential: skip (mono not installed)"
    exit 0
fi

if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1090
    source "$HOME/.cargo/env"
fi
cargo build --quiet --manifest-path "$ROOT/engine/Cargo.toml" -p lphant-cli-engine --bin lphant-engine

TMP=$(mktemp -d /tmp/lphant-differential.XXXXXX)
MOCK_PID=""
cleanup_mock() {
    if [ -n "$MOCK_PID" ]; then
        kill "$MOCK_PID" 2>/dev/null || true
        wait "$MOCK_PID" 2>/dev/null || true
        MOCK_PID=""
    fi
}
trap 'cleanup_mock; rm -rf "$TMP"' EXIT
mkdir -p "$TMP/rust-downloads"

run_oracle() {
    local home=$1
    shift
    mkdir -p "$home"
    printf '%s\n' "$@" | HOME="$home" timeout 120 \
        "$ROOT/run.sh" --kernel "$KERNEL" 2>&1 | tr -d '\r'
}

run_engine() {
    printf '%s\n' "$@" | "$ENGINE" 2>&1 | tr -d '\r'
}

fail() {
    echo "differential: $*" >&2
    exit 1
}

# 1. status header lines.
ORACLE_STATUS=$(run_oracle "$TMP/oracle-status" status exit |
    grep -E '^(Connected to:|HighID:|Downloaded:|Uploaded:|Avg\. Down speed:|Download Speed:|Upload Speed:|Connections:)' |
    head -8 || true)
RUST_STATUS=$(run_engine status exit |
    grep -E '^(Connected to:|HighID:|Downloaded:|Uploaded:|Avg\. Down speed:|Download Speed:|Upload Speed:|Connections:)' |
    head -8 || true)
if [ "$ORACLE_STATUS" != "$RUST_STATUS" ]; then
    echo "--- oracle status ---" >&2
    printf '%s\n' "$ORACLE_STATUS" >&2
    echo "--- rust status ---" >&2
    printf '%s\n' "$RUST_STATUS" >&2
    fail "status differs"
fi
echo "differential: status ok"

# 2. Every help line of 3.51 must exist in the Rust help (superset).
ORACLE_HELP=$(run_oracle "$TMP/oracle-help" help exit |
    sed -n '/^lphant help$/,/^shared : display your shared files$/p' || true)
RUST_HELP=$(run_engine help exit)
MISSING=0
while IFS= read -r line; do
    [ -z "$line" ] && continue
    if ! grep -Fqx -- "$line" <<<"$RUST_HELP"; then
        echo "differential: missing help line: $line" >&2
        MISSING=1
    fi
done <<<"$ORACLE_HELP"
[ "$MISSING" -eq 0 ] || fail "help differs"
echo "differential: help ok"

# 3. setpass stores the same MD5 hash as the kernel.
run_oracle "$TMP/oracle-pass" 'setpass secret' exit >/dev/null
ORACLE_CFG=$(find "$TMP/oracle-pass" -name config.xml | head -1)
ORACLE_HASH=$(sed -n 's/.*key="RemotePassword" value="\([^"]*\)".*/\1/p' "$ORACLE_CFG" | head -1)

cat >"$TMP/rust-config.xml" <<'XML'
<?xml version="1.0"?>
<lphantKernel version="0.02"><properties>
<property key="RemotePassword" value="" type="string" />
</properties></lphantKernel>
XML
printf 'setpass secret\nexit\n' | "$ENGINE" --config "$TMP/rust-config.xml" >/dev/null
RUST_HASH=$(sed -n 's/.*key="RemotePassword" value="\([^"]*\)".*/\1/p' "$TMP/rust-config.xml" | head -1)
if [ -z "$ORACLE_HASH" ] || [ "$ORACLE_HASH" != "$RUST_HASH" ]; then
    fail "RemotePassword hash differs (oracle=$ORACLE_HASH rust=$RUST_HASH)"
fi
echo "differential: setpass ok"

# 4. ed2k link -> 001.part.met (ignore the 4-byte date after the magic).
LINK='ed2k://|file|test.txt|100|0123456789ABCDEF0123456789ABCDEF|/'
run_oracle "$TMP/oracle-elink" "$LINK" exit >/dev/null
ORACLE_MET=$(find "$TMP/oracle-elink" -name '001.part.met' | head -1)
printf '%s\nexit\n' "$LINK" | "$ENGINE" --download-dir "$TMP/rust-downloads" >/dev/null
RUST_MET=$(find "$TMP/rust-downloads" -name '001.part.met' | head -1)
[ -n "$ORACLE_MET" ] || fail "oracle did not create 001.part.met"
[ -n "$RUST_MET" ] || fail "rust engine did not create 001.part.met"
if ! cmp <(tail -c +6 "$ORACLE_MET") <(tail -c +6 "$RUST_MET"); then
    fail "001.part.met differs (excluding date)"
fi
echo "differential: part.met ok"

# 5. Empty queue messages.
ORACLE_EMPTY=$(run_oracle "$TMP/oracle-empty" files uploads shared exit |
    grep -oE 'No files to download yet\.|No uploads right now\.|There is no shared files yet\.' || true)
RUST_EMPTY=$(run_engine files uploads shared exit |
    grep -oE 'No files to download yet\.|No uploads right now\.|There is no shared files yet\.' || true)
if [ "$ORACLE_EMPTY" != "$RUST_EMPTY" ]; then
    fail "empty queue messages differ (oracle='$ORACLE_EMPTY' rust='$RUST_EMPTY')"
fi
echo "differential: empty messages ok"

# 6. Network login/search against a local mock eDonkey server (T23).
#    Each client gets a temporal one-server `server.met` on loopback:
#    the Rust engine via --server-met, the oracle via a private copy of
#    the kernel tree (the 3.51 kernel loads server.met next to its own
#    assembly when one exists there, so pointing HOME elsewhere is not
#    enough and the vendor tree must stay untouched).
if ! command -v python3 >/dev/null 2>&1; then
    echo "differential: network login/search skip (python3 not installed)"
else
    run_network_capture() {
        local kind=$1 home=$2 capture=$3 log=$4
        mkdir -p "$home"
        python3 "$ROOT/tests/mock_ed2k_server.py" "$capture" 60 >"$log" 2>&1 &
        MOCK_PID=$!
        local port="" _try
        for _try in $(seq 1 100); do
            grep -q '^PORT ' "$log" 2>/dev/null && break
            sleep 0.1
        done
        port=$(sed -n 's/^PORT //p' "$log" | head -1)
        [ -n "$port" ] || fail "mock server did not start ($kind): $(cat "$log")"
        if [ "$kind" = oracle ]; then
            mkdir -p "$TMP/oracle-kernel"
            cp -r "$KERNEL"/. "$TMP/oracle-kernel/"
            python3 "$ROOT/tests/mock_ed2k_server.py" \
                --write-server-met "$TMP/oracle-kernel/server.met" "$port"
            {
                printf 'servers\n'; sleep 1
                # UPnP discovery and the login handshake can take several
                # seconds in the Mono host; wait long enough before searching.
                printf 'connect 0\n'; sleep 8
                printf 'search testquery\n'; sleep 4
                printf 'exit\n'
            } | HOME="$home" timeout 60 \
                "$ROOT/run.sh" --kernel "$TMP/oracle-kernel" \
                >"$TMP/oracle-network.log" 2>&1 || true
        else
            python3 "$ROOT/tests/mock_ed2k_server.py" \
                --write-server-met "$TMP/rust-server.met" "$port"
            {
                printf 'connect 0\n'; sleep 2
                printf 'search testquery\n'; sleep 3
                printf 'exit\n'
            } | HOME="$home" timeout 30 "$ENGINE" \
                --config "$TMP/rust-network-config.xml" \
                --server-met "$TMP/rust-server.met" \
                --download-dir "$TMP/rust-downloads" \
                >"$TMP/rust-network.log" 2>&1 || true
        fi
        # Let the mock flush the last capture, then stop it.
        sleep 1
        cleanup_mock
        [ -s "$capture" ] || fail "mock capture missing ($kind)"
    }

    run_network_capture oracle "$TMP/oracle-net-home" \
        "$TMP/oracle-capture.json" "$TMP/oracle-mock.log"
    run_network_capture rust "$TMP/rust-net-home" \
        "$TMP/rust-capture.json" "$TMP/rust-mock.log"
    if ! python3 "$ROOT/tests/compare_wire.py" \
        "$TMP/oracle-capture.json" "$TMP/rust-capture.json"; then
        echo "--- oracle network log ---" >&2
        cat "$TMP/oracle-network.log" >&2 || true
        echo "--- rust network log ---" >&2
        cat "$TMP/rust-network.log" >&2 || true
        fail "network login/search differs"
    fi
    echo "differential: network login/search ok"
fi

echo "differential: ok"
