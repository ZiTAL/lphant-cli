#!/usr/bin/env bash
# Run every test suite sequentially.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)

"$ROOT/tests/smoke.sh"
"$ROOT/tests/lifecycle.sh"
"$ROOT/tests/web.sh"
"$ROOT/tests/differential.sh"

echo "all tests: ok"
