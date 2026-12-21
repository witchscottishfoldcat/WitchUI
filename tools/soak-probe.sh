#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/soak"
WITCHUI_HARNESS="$PWD/tools/harness" CFLAGS="-DWUI_TEST -DWUI_SOAK" cargo build --manifest-path apps/Cargo.toml --locked --release --features view,motion,accessibility,vector --bin desk
unset WUI_SHOTS WUI_MOVING
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
exec caffeinate -di "$CARGO_TARGET_DIR/release/desk"
