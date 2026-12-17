#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/probe"
CFLAGS="-DWUI_TEST" cargo build --release --locked --example queue
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
"$CARGO_TARGET_DIR/release/examples/queue"
