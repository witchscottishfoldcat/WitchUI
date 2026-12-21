# WitchUI SDK 0.9.1

The SDK contains the public Rust crate, its core library, macOS and Windows backends, build script and Cargo lockfile. It builds independently of the demo applications, Python tools and CI files.

[Download SDK](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-SDK-0.9.1.zip) · [Release history](https://github.com/witchscottishfoldcat/WitchUI/releases) · [API guide](https://github.com/witchscottishfoldcat/WitchUI/blob/main/docs/API-0.9.md) · [简体中文](https://github.com/witchscottishfoldcat/WitchUI/blob/main/docs/SDK.zh-CN.md)

## Install

Use Rust 1.89 or newer. Cargo invokes the native toolchain through the build script. Install Xcode Command Line Tools on macOS or the MSVC C++ desktop tools and Windows SDK on Windows. The first build downloads dependencies unless they are already cached.

### Registry installation

In a new binary project, use `cargo add witchui@0.9.1` once the crate is published. Skip the archive steps and use the Rust example below. For declarative UI, enable `view`. Other optional features include `motion`, `accessibility`, `vector` and `studio`.

### Source checkout or SDK archive

Use the checkout before the versioned downloads are available. Extract the archive into a new working directory. The path to the crate is the folder containing both `Cargo.toml` and `core/`. From that folder, check the SDK and generate local API documentation.

```sh
cargo build --release --locked --lib
cargo doc --locked --all-features --no-deps --open
```

## Use it in a Rust project

Keep your app next to the extracted folder, for example `work/MyApp/` and `work/WitchUI/`. Add this line to the application's dependencies.

```toml
[dependencies]
witchui = { path = "../WitchUI", version = "=0.9.1", default-features = false }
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

Extract [Apps](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-Apps-0.9.1.zip) or [DevTools](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-DevTools-0.9.1.zip) into the same parent directory as the SDK. Merge the `WitchUI/` folders so the add-ons live at `WitchUI/apps/` and `WitchUI/tools/`. All three packages are source archives. To check an archive before extraction, compare its SHA-256 against [SHA256SUMS](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/SHA256SUMS).

Licensed under either [MIT](https://opensource.org/license/mit) or [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0), at your option. Both license texts and THIRD_PARTY_NOTICES.md are included. See the [dependency inventory](https://github.com/witchscottishfoldcat/WitchUI/blob/main/docs/dependencies.tsv).
