# 从 WitchUI 0.8 迁移到 0.9

## 开发仓库拆分

应用依赖的 SDK 路径和 API 保持不变。只需要开发应用时，解压 SDK 即可。演示使用 `cargo run --manifest-path apps/Cargo.toml --features desk --bin desk`；原生自测使用 `cargo run --manifest-path tools/Cargo.toml --bin native-smoke`。原根工程的 `--example` 目标已迁出。详见[演示命令](../apps/README.zh-CN.md)和[开发工具](../tools/README.zh-CN.md)。

## 先选升级路径

| 原有项目 | 本次操作 |
|---|---|
| 只用 Rust 的 App、Frame 和 run | 可以保留调用方式。更新版本和锁文件后，重编完整 SDK 和应用 |
| 已用 Model、Runtime、run_windows | 原有入口保留。单窗口默认配置可选用 run_view |
| 自行编译宿主、静态库或插件 | Rust 与原生端全部切到 ABI 9。旧 ABI 8 二进制不能混用 |
| 直接使用 witchui-core 或原始绘制协议 | 将核心库与主库一起升级到 0.9.0。检查下游对原始结构、平台对象和隐藏方法的使用 |
| 从公开仓库的早期版本接入 | 先取得包含本次变更的完整目录。检查新事件分支和 IME 处理，再逐项开启 view、motion、accessibility 和 vector |

### 1. 更新依赖

WitchUI 当前为本地路径依赖。保留可回退的 0.8 目录、应用源码、锁文件及旧构建产物。在应用的 Cargo.toml 中按相对路径指定完整 SDK。仅对原来就需要的能力启用特性。

```toml
[dependencies]
witchui = { path = "../WitchUI", version = "=0.9.0", default-features = false, features = ["view", "accessibility"] }
```

若直接依赖核心库，路径也要指向同一份 SDK 的 core 目录。首次更新在应用目录运行以下命令。之后的 CI 构建使用 --locked。

```sh
cargo check
cargo tree -d
cargo test --locked
cargo build --release --locked
```

核对 Cargo.lock 中 witchui 和 witchui-core 均为 0.9.0，检查其余变动是否符合预期。不要在一个进程加载两份宿主。若自定义 C/C++ 构建，核对 `WUI_HOST_ABI`、`WuiHost` 大小与特性宏。新版本为行图层增加可见切片参数，Rust 与原生桥接都要重编。常规 Cargo 构建已经接入 build.rs。

### 2. 迁移启动入口

以下两种写法对单窗默认配置等价。旧写法仍然受支持。

```rust
use witchui::{run, Window, view::Runtime};
run(Window::new("随手记", 540., 268.), Runtime::new(Notes::default()))
```

```rust
use witchui::prelude::*;
run_view(Window::new("随手记", 540., 268.), Notes::default())
```

已有 with_theme、with_planes 或窗口工厂时，继续显式构造 Runtime。下例需要 view、vector 和已有的 Notes 模型。

```rust
use witchui::prelude::*;
run_windows(
    Window::new("随手记", 540., 268.),
    Limits::default(),
    |_id| Runtime::new(Notes::default()).with_planes(),
)
```

### 3. 核对绘制与输入

- 用稳定的业务 ID 作为行 key。行的绘制计算应基于传入的边界和模型，不依赖行当前是否被裁去一半。全局背景或样式变化要通知对应主题。
- 保留图层是可选路径。声明式列表在 macOS 上缓存整行并裁出可见部分。非整数位置、多个列表或弹层等场景回退到区域绘制。就地比较应用去掉 with_planes 后的表现，可以区分业务耗时与合成开销。
- 在 update 或 event 处理输入。draw 保持只读，prepare 处理当前帧的延迟命中和测量。重复绘制不应重复提交文字。
- 系统文本范围仍按 UTF-16 计数，组件内部选区按 UTF-8 字节计数。请覆盖预编辑取消、选中替换、粘贴、表情和组合字符。避免将 Key 和 Text 同时解释为字符。
- 应用无需实现新的辅助功能方法。单输入框的局部提交由 Runtime 自动选择。结构变化、焦点切换、组合更新仍使用完整语义快照。
- 处理所有已知 Event 时，较早版本的项目要补齐 Magnify 和 OpenFile，或明确忽略不需要的事件。需要动画的应用只在有活动轨道时请求帧。

### 4. 验收与回退

在完整仓库根目录运行 `python3 tools/verify_release.py`、`python3 tools/check_templates.py` 和 `cargo test --workspace --all-targets --all-features --locked`。macOS 使用 `tools/platform-probe.sh` 检查合成输入与辅助功能。Windows 在交互桌面用 `tools/platform-windows.ps1` 核对 UI Automation，并另测真实输入法。两端都应验证窗口销毁后无无效回调。

如果保留了可信的 0.8 源码，可执行 `python3 tools/check_migration.py ../WitchUI-0.8`。检查工具将旧示例原样复制进独立临时项目，使用当前 SDK 编译并运行旧示例测试。它使用离线依赖，请先按发行检查完成全特性构建。

需要回退时，恢复旧应用清单和旧 Cargo.lock，切回整套 0.8 SDK，重新构建宿主与应用。不要只替换包内单个动态库或可执行文件。示例中的 `--classic` 是旧界面入口，不能代替真正的 0.8 性能基线。

参阅 [0.9 API](API-0.9.zh-CN.md) 和 [从模板新建应用](../templates/README.zh-CN.md)。
