#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export PATH="$PWD/tools:$PATH"
export CXX_x86_64_pc_windows_gnu="$PWD/tools/zig-cxx"
export AR_x86_64_pc_windows_gnu="$PWD/tools/zig-ar"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$PWD/tools/zig-cxx"
cargo build --manifest-path apps/Cargo.toml --locked --release --target x86_64-pc-windows-gnu --bins "$@"
