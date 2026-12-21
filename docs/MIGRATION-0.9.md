# Upgrading to WitchUI 0.9

[SDK guide](../SDK.md) · [Application API](API-0.9.md) · [简体中文](MIGRATION-0.9.zh-CN.md)

## Choose your upgrade path

| What you have | What to change |
| --- | --- |
| An app using `App`, `Frame` and `run` | Update the SDK path and lockfile, then rebuild. Existing startup code can stay. |
| A declarative app using `Model` and `Runtime` | Keep your current factory. Optionally use `run_view` for a single default window. |
| A checkout with root-level examples | Run the apps as binaries in the independent Apps workspace. |
| A custom host or direct dependency on the core crate | Upgrade both Rust crates and all native objects together. Recheck any raw drawing commands. |

## 1. Replace the SDK

Keep the old SDK and lockfile until validation is complete. Extract the new SDK into a clean directory. If you need demos or development scripts, merge their matching 0.9.1 archives into the same directory.

```toml
[dependencies]
witchui = { path = "../WitchUI", version = "=0.9.1", default-features = false, features = ["view", "accessibility"] }
```

Select only the features your application uses. From your application directory, run the following commands.

```sh
cargo check
cargo tree -d
cargo test --locked
cargo build --release --locked
```

Check that both `witchui` and `witchui-core` resolve to 0.9.1. The internal host ABI changed from 8 to 9. Rebuild any custom Objective-C or C++ host with the matching headers, struct sizes and feature definitions. Cargo handles this for ordinary consumers.

## 2. Update development commands

Run these from the full checkout or the merged packages.

| Previous command | Current command |
| --- | --- |
| `cargo run --example desk` | `cargo run --manifest-path apps/Cargo.toml --features desk --bin desk` |
| `cargo run --example player --features vector,motion` | `cargo run --manifest-path apps/Cargo.toml --features radio --bin player` |
| `cargo run --example native-smoke` | `cargo run --manifest-path tools/Cargo.toml --bin native-smoke` |

The root workspace now covers the SDK and core. Run `python3 tools/check_workspaces.py` for the two other workspaces. Other demo commands are in the [Apps guide](https://github.com/witchscottishfoldcat/WitchUI/blob/v0.9.1/apps/README.md).

## 3. Check application behavior

- For single-window code, `run_view(window, model)` wraps `Runtime::new(model)`. Keep explicit runtime construction for `with_theme`, `with_planes` and multiple windows.
- Use stable IDs when sorting or filtering rows. Invalidate the relevant topic after style or background changes. A macOS row can move without repainting its full contents.
- Move state changes out of drawing callbacks. The host can redraw several regions with the same frame ID. Resolve pending measurements in `prepare`.
- Verify preedit cancellation, selected-text replacement, clipboard input, emoji and combining characters. Convert UTF-16 offsets at the native boundary. Applications that exhaustively match older events should handle `Magnify` and `OpenFile`.
- Check focus restoration after a modal closes and stop animation clocks when no tracks remain.

## 4. Validate or roll back

With the full checkout, follow the [release checks](RELEASE.md). If you retain a trusted 0.8 checkout, run `python3 tools/check_migration.py ../WitchUI-0.8` after the all-feature build. It compiles the original examples against the current SDK in an offline temporary workspace.

To roll back, restore the old application manifest and lockfile, switch back to the complete 0.8 SDK and rebuild all components. The Desk `--classic` flag changes its interface only.
