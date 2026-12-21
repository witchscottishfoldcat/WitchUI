# WitchUI third-party notices

WitchUI source is offered under MIT OR Apache-2.0. The project licenses cover the project's own contributions. Upstream crates retain their respective copyrights and terms.

## Source distributions

Cargo fetches dependencies separately. The SDK and crate archives do not vendor third-party crates, compiler toolchains, platform SDKs or system fonts. The SDK archive includes the reviewed [dependency inventory](docs/dependencies.tsv) for the workspace lockfile, including build dependencies and optional features on both platforms. In a registry download, inspect Cargo.lock and the package manifests. An application's resolved versions may differ.

Default builds use unicode-segmentation and the cc build toolchain. Optional features use AccessKit and platform adapters, windows-rs, kurbo, slotmap, simple-easing, image and resvg. Review the resolved graph with `cargo tree --locked --target <target-triple>` and the license files in each downloaded package before redistributing binaries. Retain applicable copyright, license and attribution notices, including any modification notices. In particular, unicode-ident carries Unicode-3.0 in addition to the MIT or Apache choice. The tiny-skia packages use BSD-3-Clause. The inventory also includes BSD-2-Clause and Zlib terms.

## Optional material

The Studio landscape files originated in the WitchUI 0.5 Studio example archive. They are confined to Apps. The Canvas and Player screenshots in the repository illustrate those demos and are outside the SDK. User-selected images, fonts and other external application resources require their own review.
