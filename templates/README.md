# Standalone project templates

**0.9.1 preparation.** Use this checkout until the [release](https://github.com/witchscottishfoldcat/WitchUI/releases) is available. The versioned download links below are for release day.

[Download DevTools](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-DevTools-0.9.1.zip) · [SDK](../SDK.md) · [简体中文](README.zh-CN.md)

Run the generator from `WitchUI/` after installing the SDK and DevTools. Use Python 3.11 or later. On Windows, replace `python3` with `py -3` if needed.

| Template | What you get | Create a project |
| --- | --- | --- |
| [hello](hello/src/main.rs) | A color swatch controlled by clicks and Space, using only the default SDK | `python3 tools/create_app.py hello ../Palette` |
| [notebook](notebook/src/main.rs) | Declarative text input, a button, state changes and accessibility. The last note lives in memory. | `python3 tools/create_app.py notebook ../Notes` |
| [orbit](orbit/src/main.rs) | A reversible spring animation that stops requesting frames once settled | `python3 tools/create_app.py orbit ../Orbit` |

The generator creates a standalone Rust workspace with a lockfile and tests. It computes a local SDK path and refuses to overwrite an existing directory. You can also pass `--sdk /path/to/WitchUI` to select a different SDK installation.

## Test and run Notebook

```sh
python3 tools/create_app.py notebook ../Notes
cargo test --release --locked --manifest-path ../Notes/Cargo.toml
cargo run --release --locked --manifest-path ../Notes/Cargo.toml
```

If you move the project, check the path in its Cargo.toml. After renaming a package, run `cargo check` once to refresh its lockfile before using `--locked`.

Use `python3 tools/check_templates.py` to create and test all three projects in a temporary directory. Pass `--out` to keep them. Passing a cross-compilation target with `--target` only builds and links them.
