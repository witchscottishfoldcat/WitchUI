#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/windows-probe"
CFLAGS="-DWUI_TEST -DWUI_MULTI" cargo build --release --locked --features view,motion,accessibility,vector --example desk
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
"$CARGO_TARGET_DIR/release/examples/desk"
