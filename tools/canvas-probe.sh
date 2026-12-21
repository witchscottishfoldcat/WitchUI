#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/canvas-probe"
WITCHUI_HARNESS="$PWD/tools/harness" CFLAGS="-DWUI_TEST -DWUI_CANVAS" cargo build --manifest-path apps/Cargo.toml --features vector --release --locked --bin canvas
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
"$CARGO_TARGET_DIR/release/canvas"
