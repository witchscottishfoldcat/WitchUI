# WitchUI 演示应用

本目录是独立的 Cargo 工程。它使用上级目录的 WitchUI SDK，无需开发工具包。解压 SDK 和 Apps 到同一父目录，进入 `WitchUI/apps` 后执行下列命令。

| 应用 | 命令 |
|---|---|
| 空白窗口 | `cargo run --release --locked --bin empty` |
| 计数器 | `cargo run --release --locked --bin counter` |
| 虚拟队列 | `cargo run --release --locked --bin queue` |
| 万行工作台 | `cargo run --release --locked --features desk --bin desk` |
| 矢量画布 | `cargo run --release --locked --features vector --bin canvas` |
| 图层实验室 | `cargo run --release --locked --features studio --bin studio` |
| 模拟播放器 | `cargo run --release --locked --features radio --bin player -- --play` |

工作台可以追加 `-- --classic` 使用原界面。演示数据只存于进程内。播放器使用模拟时间，不输出声音。执行 `cargo test --release --locked --all-features --all-targets` 可在本工程运行演示测试。直接运行 Cargo 时默认构建目录是 apps/target。

旧版的 `cargo run --example NAME` 改为在本目录使用 `cargo run --bin NAME`，保留相应特性。两个组合开关 desk 和 radio 分别对应原工作台与播放器的发布配置。单独启用 view、vector、motion、accessibility、telemetry 和 studio 的方式也仍可用。
