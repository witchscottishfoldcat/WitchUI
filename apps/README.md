# WitchUI Apps

**0.9.1 preparation.** Use this checkout until the [release](https://github.com/witchscottishfoldcat/WitchUI/releases) is available. The versioned download links below are for release day.

[Download Apps](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-Apps-0.9.1.zip) · [Required SDK](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-SDK-0.9.1.zip) · [简体中文](README.zh-CN.md)

Seven native Rust applications share the [SDK](../SDK.md). This archive includes their source, demo assets and an independent Cargo lockfile. DevTools is optional.

Extract **SDK + Apps** into the same parent directory, then enter `WitchUI/apps/`. The SDK manifest should be one level up, at `../Cargo.toml`. Run any command below.

| App | Command | Try this |
| --- | --- | --- |
| [Empty](empty.rs) | `cargo run --release --locked --bin empty` | Inspect the smallest window and its idle behavior. |
| [Counter](counter.rs) | `cargo run --release --locked --bin counter` | Click or press Space to count. |
| [Queue](queue.rs) | `cargo run --release --locked --bin queue` | Jump to an item by number and navigate a variable-height list. |
| [Desk](desk/declarative.rs) | `cargo run --release --locked --features desk --bin desk` | Filter 10,000 tasks, sort by column, edit a title and switch to compact rows. |
| [Canvas](canvas/main.rs) | `cargo run --release --locked --features vector --bin canvas` | Drag nodes, edit Bézier handles, pan, zoom and undo. |
| [Studio](studio/main.rs) | `cargo run --release --locked --features studio --bin studio` | Combine a bitmap and an SVG, then change blending, masking, blur and shadows. |
| [Witch Radio](player/main.rs) | `cargo run --release --locked --features radio --bin player -- --play` | Scrub a waveform, drag the dial and interrupt a page transition. |

Desk accepts `-- --classic` for the earlier immediate-mode interface. Press Space to pause Radio, or Tab to switch views. Radio simulates playback and produces no audio. Demo data is held in memory. Several interfaces use Chinese labels.

## Build the whole set

```sh
cargo build --release --locked --all-features --bins
cargo test --release --locked --all-features --all-targets
```

From the repository root, add `--manifest-path apps/Cargo.toml` to the Cargo command. The old root-level `--example` targets now use `--bin` in this workspace. The `desk` and `radio` presets enable their respective graphics, input and accessibility features.
