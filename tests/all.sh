#!/usr/bin/env bash
# Run the full Rust engine validation suite (no external runtime required).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT/engine"

if ! command -v cargo >/dev/null 2>&1 && [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1090
    source "$HOME/.cargo/env"
fi

cargo fmt --all --check
cargo test --workspace
cargo build --release --workspace

echo "all tests: ok"
