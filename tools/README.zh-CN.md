# WitchUI 开发工具

所有命令均从完整仓库根目录执行。工具与 SDK 分别锁定依赖。可单独把 DevTools 附加包与 SDK 解压到同一父目录，运行模板生成、SDK 测试和原生窗口检查。对照、演示压测和应用打包还需要 Apps 附加包。

| 用途 | 命令 |
|---|---|
| 创建应用 | `python3 tools/create_app.py notebook ../Notes` |
| 指定另一份 SDK | `python3 tools/create_app.py hello ../Colors --sdk /path/to/WitchUI` |
| 测试模板 | `python3 tools/check_templates.py` |
| 验证原生窗口 | `cargo run --manifest-path tools/Cargo.toml --release --locked --bin native-smoke` |
| 验证三个工程的依赖方向 | `python3 tools/check_consumers.py` |
| 打包及隔离验证 | `python3 tools/distribute.py` 后运行 `python3 tools/check_packages.py` |
| macOS 工作台性能 | `tools/desk-probe.sh` 和 `tools/paced-probe.sh` |
| macOS 首帧、功能与动画检查 | `tools/platform-probe.sh`、`tools/canvas-probe.sh`、`tools/studio-probe.sh`、`tools/motion-probe.sh` |
| Windows 画布诊断 | 在 Windows PowerShell 中执行 `.\tools\windows-canvas-probe.ps1` |

原生测试驱动位于 `tools/harness`，由对应脚本仅在诊断构建时显式传入绝对路径。常规 SDK 构建不查找该目录，开启 telemetry 时也不会安装自动输入计时器。不要将 `WITCHUI_HARNESS` 设为全局环境变量。它会编译指定目录的原生代码，只应指向可信的本地驱动。

参考 [CI 和验收](../docs/RELEASE.zh-CN.md)。Mac 应用打包与交叉编译脚本沿用仓库的 target 输出目录，也可以指定 CARGO_TARGET_DIR。
