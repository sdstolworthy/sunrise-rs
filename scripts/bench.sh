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
#   scripts/bench.sh site            rebuild site/: wasm + re-vendored viewer
#                                    (commit the result; the Dockerfile ships
#                                    site/ as-is, no Rust at deploy time)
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
site)
    build
    node "$PB/harness/smoke.mjs" "$WASM"
    cp "$PB/viewer/index.html" "$PB/viewer/panelbench.js" site/
    cp "$WASM" site/app.wasm
    echo "site/ refreshed — review 'git diff --stat site' and commit"
    ;;
*)
    echo "usage: scripts/bench.sh [test|shots|serve|site]" >&2
    exit 2
    ;;
esac
