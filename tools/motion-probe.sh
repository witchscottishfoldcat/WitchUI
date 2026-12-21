#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/motion-probe"
CFLAGS="-DWUI_TEST -DWUI_MOTION_PROBE" cargo build --release --locked --features vector,motion,accessibility --example player
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
"$CARGO_TARGET_DIR/release/examples/player"
