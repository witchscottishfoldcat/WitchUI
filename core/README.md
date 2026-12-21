# witchui-core

Platform-independent events, layout metrics, drawing contracts and text input types for WitchUI. Use this crate for headless model tests or custom rendering integrations. For native windows on macOS and Windows, use [witchui](https://github.com/witchscottishfoldcat/WitchUI) and its re-exports.

## Variable-height lists

In a Rust 1.89+ project, add `witchui-core = "0.9.1"` to your dependencies. The default feature set has no external dependencies. Heights are in logical pixels.

```rust
use witchui_core::Heights;

fn main() {
    let mut rows = Heights::zeroed(3);
    rows.set(0, 20.);
    rows.set(1, 30.);
    rows.set(2, 10.);
    assert_eq!(rows.at(24.), 1);
    assert_eq!(rows.visible(0., 50.), 0..2);
}
```

Enable `vector` for path geometry, `motion` for animation events and `accessibility` for AccessKit. Keep the core and native host on the same patch when consuming both directly.

Licensed under either [MIT](https://opensource.org/license/mit) or [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0), at your option. Both texts and the third-party notices are included.
