#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/soak"
CFLAGS="-DWUI_TEST -DWUI_SOAK" cargo build --locked --release --features view,motion,accessibility,vector --example desk
unset WUI_SHOTS WUI_MOVING
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
exec caffeinate -di "$CARGO_TARGET_DIR/release/examples/desk"
