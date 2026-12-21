# 试用候选的本地检查

`release.toml` 记录 SDK 版本、宿主 ABI 和渠道。框架主库与核心库应使用同一版本，原生桥接的 ABI 独立递增。模板自身是独立示例应用，版本与 SDK 无关；模板清单中的 SDK 约束应与发行版本一致。

### 开发与 CI

在完整仓库根目录使用 Rust stable、Python 3.11 以上和平台编译工具。

```sh
python3 tools/verify_release.py --publication
cargo publish --workspace --locked --dry-run
python3 tools/check_crates.py
python3 tools/check_consumers.py
cargo fmt --all --check
cargo clippy --locked --release --workspace --all-targets --all-features -- -D warnings
cargo test --locked --release --workspace --all-targets
cargo test --locked --release --workspace --all-targets --all-features
python3 tools/check_features.py
cargo test --locked --release --workspace --doc --all-features
cargo doc --locked --workspace --all-features --no-deps
python3 tools/check_workspaces.py
python3 tools/distribute.py
python3 tools/check_packages.py
cargo run --manifest-path tools/Cargo.toml --locked --release --bin native-smoke
```

[原生 CI](../.github/workflows/native.yml) 在 push、pull request 和手工触发时分别使用 macOS 与 Windows 托管运行器。任务使用只读仓库权限，不发布 crate、二进制或 Git 标签。编译测试与实际运行测试分开。native-smoke 在主线程创建真正窗口、测量文字、完成首帧、请求关闭，并检查是否收到关闭事件。它需要可用的图形会话，无法打开窗口或超时都会失败。

CI 在没有演示或工具源码的目录先构建 SDK，再用它编译并测试仓库外的三个项目。随后分别验证 SDK 与 Apps、SDK 与 DevTools 两种安装方式。SDK 单独保存为下载工件，附加包和校验文件在另一个工件中。保留的工件包含 Cargo.lock、版本清单、依赖声明与 API 文档。Windows 交叉链接可提前发现编译问题，不能代替 Windows 任务成功的记录。实体输入法、读屏器、不同倍率屏幕拖动和长期性能仍需单独验收。

### 依赖与许可证

- [dependencies.tsv](dependencies.tsv) 用锁文件对应的 Cargo 元数据生成，覆盖可选特性、两端目标和构建依赖。每行记录名称、版本、上游许可声明和来源。默认特性的常规依赖与构建依赖另行核对。
- 修改依赖后，先复核 Cargo.lock，再运行 `python3 tools/verify_release.py --refresh` 并检查清单差异。常规检查不会自行更新清单，发现依赖版本、声明、宿主 ABI、模板或应用版本漂移会失败。
- 只有 witchui 和 witchui-core 面向 crates.io，采用 MIT OR Apache-2.0。两份许可原文和第三方说明随库交付。Apps、DevTools 和模板继续禁用发布。
- CI 使用 Rust 1.89 验证最低版本，并用最新稳定版进行工作区发布预演。独立项目用本地补丁加载两份打包文件。所有步骤均不上传到 crates.io。正式发布需单独授权，先发布核心库，再发布主库。详见[发布清单](RELEASE.md#registry-checklist)。

### 性能与异常

同一台机器使用相同的 1× 显示倍率和 1000 × 704 逻辑点窗口。每轮对照交替启动两个进程，正常节奏与突发操作分别看 CPU、P95、P99、最差峰值及中位数。输入时间从原生回调开始，到同步绘制提交返回为止。排队时间、显示合成、GPU 耗时和物理键盘到屏幕的延迟不在此数值内。

30 分钟混合压力测试使用一个独立诊断进程，持续打开同一窗口，轮流执行 120 次普通滚动、80 次突发滚动、优先级筛选、中文预编辑、80 次交替输入和退格、保存、勾选、搜索、排序、切换密度和侧栏、打开并取消编辑。脚本不重启或清空模型。报告会拒绝不完整的进程日志、时间缺口、计数器回退和停绘的完整采样间隔。20 MB 指十进制进程物理占用，不等于 RSS 或所有系统图形资源之和。观察到超标就应披露，独立列出后续优化的结果。
