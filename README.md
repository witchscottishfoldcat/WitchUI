# WitchUI

[![Native SDK checks](https://github.com/witchscottishfoldcat/WitchUI/actions/workflows/native.yml/badge.svg?branch=main)](https://github.com/witchscottishfoldcat/WitchUI/actions/workflows/native.yml)
[**0.9.1 release notes**](docs/releases/v0.9.1.md) · [SDK guide](SDK.md) · [API](docs/API-0.9.md) · [Migration](docs/MIGRATION-0.9.md) · [简体中文](README.zh-CN.md)

WitchUI is an event-driven Rust framework for **macOS and Windows**. Build a desktop app from declarative components, draw a custom canvas, or combine the two. WitchUI uses AppKit and Core Graphics on macOS and Win32, Direct2D and DirectWrite on Windows. It does not embed a browser.

## Install WitchUI

**0.9.1 preparation.** Use this checkout until the [release](https://github.com/witchscottishfoldcat/WitchUI/releases) is available. The versioned download links below are for release day.

Once published, add the crate to an existing project with `cargo add witchui@0.9.1 --features view`. For custom drawing alone, omit `--features view`. The headless [core library](core/README.md) can be used separately. Both libraries require Rust 1.89 or newer. The SDK retains host ABI 9.

## Source packages for 0.9.1

**Start with the SDK.** These are source packages for both platforms. The two add-ons are independent of each other.

| Download | What's inside | Required |
| --- | --- | --- |
| [**SDK**](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-SDK-0.9.1.zip) | Rust libraries, native hosts, build script, locked dependencies and [setup guide](SDK.md) | Rust and platform build tools |
| [**Apps**](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-Apps-0.9.1.zip) | [Seven runnable demos](apps/README.md), including a task manager, curve editor and animation demo | SDK |
| [**DevTools**](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-DevTools-0.9.1.zip) | [Project templates](templates/README.md), tests, profiling tools, CI and packaging scripts | SDK. App-specific checks also need Apps |

[SHA-256 checksums](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/SHA256SUMS) · [All releases](https://github.com/witchscottishfoldcat/WitchUI/releases)

Extract the SDK and any add-ons into the same parent directory. Each archive contributes different files to one `WitchUI/` folder. The complete checkout already contains all three components. GitHub's automatic **Source code** links download that entire checkout.

## Run your first app

Install stable Rust and Cargo. On macOS, install Xcode Command Line Tools. On Windows, use the MSVC Rust toolchain with Visual Studio C++ Build Tools and the Windows SDK.

With **SDK + Apps**, run this from the directory containing `WitchUI/` to try the 10,000-row task manager.

```sh
cargo run --release --locked --manifest-path WitchUI/apps/Cargo.toml --features desk --bin desk
```

With **just the SDK**, create a sibling project and add the local dependency.

```sh
cargo new --bin hello-witch
cd hello-witch
cargo add witchui --path ../WitchUI --features view
```

Replace `src/main.rs` with this counter and run `cargo run`.

```rust
use witchui::prelude::*;

struct Counter(u32);

impl Model for Counter {
    type Msg = ();
    type Topic = ();

    fn view(&self) -> Element<Self> {
        Element::column([
            Element::bind((), |m: &Self, _| {
                Element::label(format!("Count: {}", m.0), Text::new(24., 0x222735))
            }),
            Element::button("Add one", Button::Primary, ()).fixed(44.),
        ])
    }

    fn update(&mut self, _: (), changes: &mut Changes<()>) {
        let next = self.0.saturating_add(1);
        changes.set(&mut self.0, next, ());
    }
}

fn main() -> std::io::Result<()> {
    run_view(Window::new("Counter", 320., 160.), Counter(0))
}
```

The button sends a message. The model changes the count, and only the bound label needs a new declaration. For a custom renderer, implement `App` and use `run`. For independent windows, pass a factory to `run_windows`.

## Explore the demos

| [Canvas](apps/canvas/main.rs) | [Witch Radio](apps/player/main.rs) |
| --- | --- |
| ![Curve editor with draggable nodes and Bézier handles](https://raw.githubusercontent.com/witchscottishfoldcat/WitchUI/v0.9.0/docs/images/canvas.png) | ![Animation demo with an illustrated sleeve, waveform, volume dial and queue](https://raw.githubusercontent.com/witchscottishfoldcat/WitchUI/v0.9.0/docs/images/player.png) |
| Pan, zoom, drag nodes and edit curves. | Interrupt transitions, drag the playhead and try reduced motion. Playback is simulated. |

The screenshots show the included Chinese-language demo interfaces. See [all commands and controls](apps/README.md) or [create a standalone project](templates/README.md).

## Pick the features you need

| Cargo feature | What it adds |
| --- | --- |
| Default | Native windows, input, text, drawing primitives, layout and basic widgets |
| `view` | Declarative components, keyed identity, batched state changes and virtual lists |
| `vector` | Paths, transforms, gradients, image drawing and retained planes |
| `motion` | Interruptible transitions, keyframes, springs and an on-demand clock |
| `accessibility` | AccessKit adapters for native accessibility services |
| `image-decode`, `svg`, `effects` | PNG/JPEG decoding, SVG rendering and image effects, each selectable separately |
| `studio` | Combined graphics features and a native image picker |
| `telemetry` | Diagnostic timing and resource logs |

These features are opt-in. The SDK can be used without Python, the demo assets or the developer harness.

## Development and status

- [SDK integration](SDK.md) covers installation, Cargo paths and standalone builds.
- [API contract](docs/API-0.9.md) covers the supported 0.9 surface and event lifecycle.
- [Migration guide](docs/MIGRATION-0.9.md) explains the split workspaces and ABI 9.
- [Developer tools](tools/README.md) and [CI checks](docs/RELEASE.md) cover native tests and package isolation.
- [Benchmark results](docs/benchmarks/0.9/README.md) include the 30-minute macOS workload, raw samples and measurement limits.

This is a preview. Verify IME behavior, screen-reader navigation and mixed-DPI transitions on your target hardware. Please include OS, display scale, enabled features and reproduction steps when [reporting a problem](https://github.com/witchscottishfoldcat/WitchUI/issues).

## License

Choose either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). See [third-party notices](THIRD_PARTY_NOTICES.md) and [contribution terms](CONTRIBUTING.md).
