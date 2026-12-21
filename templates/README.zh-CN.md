# 独立应用模板

在包含开发工具包的 WitchUI 根目录执行一条创建命令。Python 需要 3.11 或更高版本，Windows 可以用 `py -3` 代替 `python3`。

| 模板 | 使用场景 | 创建命令 |
|---|---|---|
| [hello](hello/src/main.rs) | 无可选功能的原生色卡，点击或空格切换 | `python3 tools/create_app.py hello ../Palette` |
| [notebook](notebook/src/main.rs) | 声明式文字输入、消息、按钮、辅助功能，演示记录只存于内存 | `python3 tools/create_app.py notebook ../Notes` |
| [orbit](orbit/src/main.rs) | 点击或空格反向，弹簧结束后停止刷新 | `python3 tools/create_app.py orbit ../Orbit` |

创建工具不会覆盖已存在的目录。它复制独立 Cargo 项目、锁文件和测试，并换算到本地 SDK 的路径。无需安装 WitchUI 命令行程序。以随手记为例，创建后可在当前目录运行以下命令。

```sh
cargo test --release --locked --manifest-path ../Notes/Cargo.toml
cargo run --release --locked --manifest-path ../Notes/Cargo.toml
```

复制到另一台机器时同时携带 SDK，并检查 Cargo.toml 的 path。每个模板都带独立的 workspace，放在另一 Cargo 工作区下也不会自动加入父工作区。如果更改自己的包名，先运行 `cargo check` 更新锁文件，再使用 --locked。

`python3 tools/check_templates.py` 会在系统临时目录测试全部三个项目。指定 `--out` 可以保留生成的项目。交叉构建传入 `--target` 只做构建与链接，测试要在目标系统运行。
