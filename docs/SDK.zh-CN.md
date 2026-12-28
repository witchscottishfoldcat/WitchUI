# WitchUI SDK 0.9

适用于 macOS 和 Windows 的 Rust 原生桌面 UI 源码包。保留整个 WitchUI 文件夹。使用支持 2024 edition 的稳定版 Rust，macOS 需 Xcode 命令行工具，Windows 需 MSVC C++ 桌面工具和 Windows SDK。

在应用的 Cargo.toml 中加入以下依赖，按实际位置修改路径。

```toml
[dependencies]
witchui = { path = "../WitchUI", version = "=0.9.0", default-features = false }
```

窗口和基础组件可直接使用。需要声明式组件时启用 `view`，动画选 `motion`，辅助功能选 `accessibility`，2D 矢量选 `vector`。图片、SVG 与合成可以分别启用 `image-decode`、`svg`、`effects`。`studio` 是这些图形能力与系统文件选择器的组合开关。演示应用和开发工具由独立包提供。

在 SDK 目录执行 `cargo build --locked --release --lib` 构建，在 `cargo doc --locked --all-features --no-deps --open` 中查看 API。第一次构建需从 Cargo 注册表获取第三方依赖，第三方声明见 `docs/dependencies.tsv`。本包不包含预编译运行时。原生宿主 ABI 9，需与 Rust 库同步构建。

如果还需要运行演示或使用开发工具，将相应附加包解压到同一父目录，与现有 WitchUI 目录合并。三个包均附带相同的 [MITNC-1.0 许可证](../LICENSE)，其他文件互不覆盖。
