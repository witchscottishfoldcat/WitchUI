#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/probe"
WITCHUI_HARNESS="$PWD/tools/harness" CFLAGS="-DWUI_TEST" cargo build --manifest-path apps/Cargo.toml --release --locked --bin queue
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
"$CARGO_TARGET_DIR/release/queue"
