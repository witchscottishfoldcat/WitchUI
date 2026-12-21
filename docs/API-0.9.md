# WitchUI 0.9 application API

[Quick start](../SDK.md) · [Migration](MIGRATION-0.9.md) · [简体中文](API-0.9.zh-CN.md)

Start with `use witchui::prelude::*;`. The following entry points form the supported application API for the 0.9.x line. Generate the full Rust reference with `cargo doc --locked --all-features --no-deps --open` in the SDK directory.

## Windows and events

| API | Contract |
| --- | --- |
| `Window::new(title, width, height).minimum(w, h)` | Sizes use logical points. Dimensions must be finite, in the range 1–32,768, and at least the configured minimum. |
| `run(window, app)` | Start a single window on the main thread. Returns an I/O result after the event loop exits. Borrowed state is supported. |
| `run_windows(window, limits, factory)` | The factory receives a fresh `WindowId` and creates one app per window. The default limit is eight windows. The accepted range is 1–128. |
| `WindowId::get`, `focus`, `redraw`, `close` | IDs belong to one event loop. The last three methods queue requests. Their return value tells you whether the host accepted the request. |
| `App::event` | Change the model and return `Update::Idle`, `Redraw` or `Close`. Handle character input separately from physical keys. |
| `App::prepare` | Resolve measurements and pending hit tests once before the first draw pass of a logical frame. |
| `App::draw` | Render the current state. Multiple damage regions can replay the same frame. Keep model updates, timers and I/O outside this callback. |
| `App::damage` and `damage_regions` | Optional hints after Redraw. Hosts may merge, expand or ignore regions. Honor the actual `Frame::dirty()`. |

`Point`, `Rect` and `Viewport` use a top-left origin and logical coordinates. Use `Frame::info` for the frame ID and elapsed time. Draw with `fill`, `line`, `label`, `overlay` and `clipped`. Construct text styles with `Text::new(size, rgb)` and `bold()`. Measure and hit-test using `text_width` and `text_hit`.

## Text services

- `Event::Compose` carries preedit text. An empty preedit cancels composition. `Event::Text` delivers committed characters. Avoid inserting the same text again on a physical key event.
- Custom editors implement `App::ime` and `App::text_state`. Native replacement ranges, selections and marked text use half-open UTF-16 offsets. `widgets::Input::selection()` uses UTF-8 byte positions internally.
- Call `Frame::caret` with a logical rectangle. The host converts it to screen coordinates for the IME.
- The optional `accessibility` feature connects to AccessKit. Declarative windows supply a semantic tree. Custom apps can implement `supports_accessibility`, `accessibility`, `perform` and `accessibility_revision`.

## Declarative components

Enable `view` to use `run_view(window, model)`. It is equivalent to `run(window, Runtime::new(model))`. Construct the runtime explicitly to use a custom theme, retained planes or a window factory.

| API | Use |
| --- | --- |
| `Model::view`, `Model::update` | Return an Element. Update the model from a cloneable message and a Changes transaction. Topics must implement Copy and Eq. |
| `Element::row`, `column`, `flow` | Arrange arrays of children with Track and Flex. Set size, padding, spacing, background and keys on the relevant boundaries. |
| `label`, `button`, `checkbox`, `switch`, `input`, `dropdown` | Create controls. Inputs take initial text, a hint, a change callback and optional submit and escape messages. |
| `canvas`, `on_click`, `on_event` | Read the model when painting and return messages from input handlers. Use the supplied bounds. |
| `bind`, `watch` | Rebuild a subscribed subtree or invalidate existing drawing and measurement logic. Declare dependencies explicitly. |
| `Changes::set`, `invalidate` | Preserve equal values or explicitly invalidate a topic. Repeated notifications coalesce within a transaction. |
| `Runtime::dispatch`, `batch`, `model` | Apply a message or batch and inspect the resulting model, including from tests. |

A node can be reused when its parent, control type and key match. Use business IDs for reorderable items. Keep offscreen drafts in the model and never persist a window-local NodeId as a business ID. With `vector`, `Runtime::with_planes()` enables retained rendering on macOS. Windows uses Direct2D damage regions.

## Animation

Enable `motion` to start, sequence, redirect, cancel or stop timeline tracks. Select `Transition::ease` or `Transition::spring`, then set a delay and target. Advance tracks from `App::advance` and forward the system's reduced-motion preference. Return false from `wants_frame` when idle. See the [Orbit template](../templates/orbit/src/main.rs).

## Compatibility limits

Raw drawing commands, native handles, layer protocols, diagnostics, hidden methods and the implementation of accessibility patches are outside the minimum API. Host ABI 9 requires matching Rust and native objects. The [API tests](../tests/api_contract.rs), [external template checks](../tools/check_templates.py) and [feature checks](../tools/check_features.py) exercise the supported entry points.
