#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/canvas-probe"
CFLAGS="-DWUI_TEST -DWUI_CANVAS" cargo build --features vector --release --locked --example canvas
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
"$CARGO_TARGET_DIR/release/examples/canvas"
