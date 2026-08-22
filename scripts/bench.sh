#!/usr/bin/env sh
# Drive the Panelbench emulator (sunrise-web) with the shared harness/viewer.
# Expects the panelbench repo as a sibling: ../panelbench
#
# Usage:
#   scripts/bench.sh test            build wasm + run the Node smoke suite
#   scripts/bench.sh shots [millis]  render contact-sheet PNGs to out/bench/
#                                    (sweep maps millis→minutes: minute*50,
#                                     e.g. 20250 = 6:45 mid-dawn)
#   scripts/bench.sh serve           build + open in the shared browser viewer
set -eu
cd "$(dirname "$0")/.."

PB=../panelbench
WASM=target/wasm32-unknown-unknown/release/sunrise_web.wasm
[ -d "$PB" ] || { echo "panelbench repo not found at $PB" >&2; exit 1; }

build() {
    cargo build --release -p sunrise-web --target wasm32-unknown-unknown
}

case "${1:-test}" in
test)
    build
    node "$PB/harness/smoke.mjs" "$WASM"
    ;;
shots)
    build
    node "$PB/harness/contact-sheet.mjs" "$WASM" out/bench "${2:-5000}"
    ;;
serve)
    build
    cp "$WASM" "$PB/viewer/sunrise.wasm"
    echo "→ http://localhost:8941/?wasm=sunrise.wasm"
    python3 -m http.server 8941 -d "$PB/viewer"
    ;;
*)
    echo "usage: scripts/bench.sh [test|shots|serve]" >&2
    exit 2
    ;;
esac
