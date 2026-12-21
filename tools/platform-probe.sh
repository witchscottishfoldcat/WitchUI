#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CFLAGS="-DWUI_TEST -DWUI_PLATFORM"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/platform"
cargo build --release --locked --features view,motion,accessibility,vector --example desk
export MallocMaxMagazines=1 MallocSpaceEfficient=1 MallocNanoZone=0
export WUI_READ=1
"$CARGO_TARGET_DIR/release/examples/desk"
