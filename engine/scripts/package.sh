#!/usr/bin/env bash
# Build the Rust engine and produce a distributable tarball.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

cargo build --release --workspace

DIST="$ROOT/dist"
NAME="lphant-engine-$(date +%Y%m%d)"
STAGE="$DIST/$NAME"

mkdir -p "$DIST"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp target/release/lphant-engine "$STAGE/"
cp README.md "$STAGE/"
tar -czf "$DIST/$NAME.tar.gz" -C "$DIST" "$NAME"

echo "packaged $DIST/$NAME.tar.gz"
