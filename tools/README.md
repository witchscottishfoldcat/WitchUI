# WitchUI DevTools

**0.9.1 preparation.** Use this checkout until the [release](https://github.com/witchscottishfoldcat/WitchUI/releases) is available. The versioned download links below are for release day.

[Download DevTools](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-DevTools-0.9.1.zip) · [Required SDK](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-SDK-0.9.1.zip) · [简体中文](README.zh-CN.md)

DevTools includes a project generator, three templates, integration tests, the native smoke application, packaging scripts, performance probes and CI configuration. Extract it next to the SDK so that you have both `WitchUI/Cargo.toml` and `WitchUI/tools/Cargo.toml`. Run the commands below from `WitchUI/`.

## SDK + DevTools

| Task | Command |
| --- | --- |
| Create a project | `python3 tools/create_app.py notebook ../Notes` |
| Choose another SDK | `python3 tools/create_app.py hello ../Colors --sdk /path/to/WitchUI` |
| Test the templates in independent workspaces | `python3 tools/check_templates.py` |
| Run SDK tests | `cargo test --workspace --release --locked --all-features --all-targets` |
| Open, render and close a native window | `cargo run --release --locked --manifest-path tools/Cargo.toml --bin native-smoke` |

The scripts require Python 3.11 or later. Windows users can use `py -3` in place of `python3`. The smoke application requires an interactive desktop.

## With the Apps add-on or a full checkout

Install [Apps](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-Apps-0.9.1.zip) to run demo-specific checks or package all three archives.

| Task | Command |
| --- | --- |
| Check dependency direction | `python3 tools/check_consumers.py` |
| Build and test the two independent workspaces | `python3 tools/check_workspaces.py` |
| Create and validate archives | `python3 tools/distribute.py` followed by `python3 tools/check_packages.py` |
| Measure macOS burst and paced input | `tools/desk-probe.sh` and `tools/paced-probe.sh` |
| Check macOS accessibility, canvas, layers and motion | `tools/platform-probe.sh`, `tools/canvas-probe.sh`, `tools/studio-probe.sh`, `tools/motion-probe.sh` |
| Package macOS demos with local signatures | `tools/package-mac.sh` |
| Run the Windows canvas probe in PowerShell | `.\tools\windows-canvas-probe.ps1` |
| Cross-link the demos from macOS using Zig | `tools/cross.sh --all-features` |

The native drivers live in `tools/harness/`. Only diagnostic builds set `WITCHUI_HARNESS`. This variable points to native code that the compiler will execute as part of the resulting application. Set it only for a trusted build and keep it out of your global environment.

See [release checks](../docs/RELEASE.md) and [benchmark methods](../docs/benchmarks/0.9/README.md).
