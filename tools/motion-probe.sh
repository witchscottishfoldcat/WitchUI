#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/motion-probe"
WITCHUI_HARNESS="$PWD/tools/harness" CFLAGS="-DWUI_TEST -DWUI_MOTION_PROBE" cargo build --manifest-path apps/Cargo.toml --release --locked --features vector,motion,accessibility --bin player
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
"$CARGO_TARGET_DIR/release/player"
