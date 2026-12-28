# WitchUI SDK 0.9.0

The SDK contains the public Rust crate, its core library, macOS and Windows backends, build script and Cargo lockfile. It builds independently of the demo applications, Python tools and CI files.

[Download SDK](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.0/WitchUI-SDK-0.9.0.zip) · [Release notes](https://github.com/witchscottishfoldcat/WitchUI/releases/tag/v0.9.0) · [API guide](https://github.com/witchscottishfoldcat/WitchUI/blob/v0.9.0/docs/API-0.9.md) · [简体中文](https://github.com/witchscottishfoldcat/WitchUI/blob/v0.9.0/docs/SDK.zh-CN.md)

## Install

Use a recent stable Rust toolchain supporting edition 2024. Cargo invokes the native toolchain through the build script. Install Xcode Command Line Tools on macOS or the MSVC C++ desktop tools and Windows SDK on Windows. The first build downloads dependencies unless they are already cached.

Extract the archive into a new working directory. The path to the crate is the folder containing both `Cargo.toml` and `core/`. From that folder, check the SDK and generate local API documentation.

```sh
cargo build --release --locked --lib
cargo doc --locked --all-features --no-deps --open
```

## Use it in a Rust project

Keep your app next to the extracted folder, for example `work/MyApp/` and `work/WitchUI/`. Add this line to the application's dependencies.

```toml
[dependencies]
witchui = { path = "../WitchUI", version = "=0.9.0", default-features = false }
```

The default configuration supports custom drawing with `App`. To enable declarative UI, add `features = ["view"]` to that dependency. Here is a minimal default-feature `src/main.rs`.

```rust
use witchui::prelude::*;

struct Hello;

impl App for Hello {
    fn event(&mut self, event: Event<'_>) -> Update {
        match event {
            Event::Resize(_) => Update::Redraw,
            _ => Update::Idle,
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>) {
        frame.fill(frame.dirty(), 0xf6f4ee, 0.);
        frame.label(Point { x: 24., y: 24. }, 300., "Hello, WitchUI!", Text::new(20., 0x16594f));
    }
}

fn main() -> std::io::Result<()> {
    run(Window::new("Hello", 420., 220.), Hello)
}
```

Run `cargo run --release` in your app directory. Your application maintains its own lockfile. Rebuild the Rust crates and native hosts together when upgrading. This version uses host ABI 9.

## Optional downloads

Extract [Apps](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.0/WitchUI-Apps-0.9.0.zip) or [DevTools](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.0/WitchUI-DevTools-0.9.0.zip) into the same parent directory as the SDK. Merge the `WitchUI/` folders so the add-ons live at `WitchUI/apps/` and `WitchUI/tools/`. All three packages are source archives. To check an archive before extraction, compare its SHA-256 against [SHA256SUMS](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.0/SHA256SUMS).

WitchUI uses [MIT + NO CLAUDE (MITNC-1.0)](LICENSE). See Section 2 for the Anthropic exclusion and the provision for independent users. See [dependency declarations](docs/dependencies.tsv) for third-party metadata.
