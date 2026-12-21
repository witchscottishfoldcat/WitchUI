#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/studio-probe"
CFLAGS="-DWUI_TEST -DWUI_STUDIO_TEST" cargo build --features studio --release --locked --example studio
export MallocSpaceEfficient=1 MallocMaxMagazines=1 MallocNanoZone=0
"$CARGO_TARGET_DIR/release/examples/studio"
