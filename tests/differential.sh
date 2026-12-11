#!/usr/bin/env bash
# Differential parity checks: Rust engine vs the verified 3.51 kernel.
#
# Covers the deterministic, offline surface:
#   - `status` header lines
#   - the 3.51 help commands (the Rust help is a superset)
#   - `setpass` -> RemotePassword MD5 in config.xml
#   - `ed2k://` -> 001.part.met bytes (date field excluded)
#   - empty `files`/`uploads`/`shared` messages
#
# Requires Mono and the vendor kernel (same prerequisites as smoke.sh).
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
trap 'rm -rf "$TMP"' EXIT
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

echo "differential: ok"
