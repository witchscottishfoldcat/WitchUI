# WitchUI 0.9 · Rust 原生桌面 UI 试用版

[English](README.md) · [最小 API](docs/API-0.9.zh-CN.md) · [从 0.8 迁移](docs/MIGRATION-0.9.zh-CN.md) · [独立应用模板](templates/README.zh-CN.md) · [双平台 CI](.github/workflows/native.yml) · [版本和许可检查](docs/RELEASE.zh-CN.md) · [本次实测](docs/benchmarks/0.9/README.zh-CN.md)

WitchUI 是面向 macOS 和 Windows 的事件驱动桌面框架。基础窗口不加载 WebView。可选模块提供声明式布局、虚拟列表、动画、辅助功能与绘图。0.9 是试用候选，应用与原生宿主需要同步构建。


## 安装 0.9.1

当前为发布准备分支，请先使用本地源码。下方下载地址将在 [GitHub Release](https://github.com/witchscottishfoldcat/WitchUI/releases) 发布后生效。待 crates.io 上架后，可在项目中执行 `cargo add witchui@0.9.1 --features view`。只使用基础绘图时可省去 `--features view`。SDK 最低支持 Rust 1.89，原生宿主 ABI 保持为 9。

项目采用 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 双许可证，使用者任选其一。另见[第三方声明](THIRD_PARTY_NOTICES.md)和[贡献说明](CONTRIBUTING.md)。

## 选择安装内容

| 包 | 内容 | 依赖 |
|---|---|---|
| [WitchUI-SDK-0.9.1.zip](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-SDK-0.9.1.zip) | Rust 接口、核心库、双平台原生后端、锁文件、构建脚本和依赖声明 | 可单独使用 |
| [WitchUI-Apps-0.9.1.zip](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-Apps-0.9.1.zip) | 七个演示应用及演示素材 | SDK |
| [WitchUI-DevTools-0.9.1.zip](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/WitchUI-DevTools-0.9.1.zip) | 模板、测试、性能驱动、打包工具、开发文档和 CI | SDK，应用专项检查还需 Apps |

[所有发行版本](https://github.com/witchscottishfoldcat/WitchUI/releases) · [SHA-256 校验文件](https://github.com/witchscottishfoldcat/WitchUI/releases/download/v0.9.1/SHA256SUMS)

三个包均为源码包。仅开发应用时，下载 SDK 并解压即可。所有包都以 WitchUI 为顶层目录，安装附加包时合并目录。SDK 仍可通过原来的 `path = "../WitchUI"` 依赖。框架不要求 Python、Zig、演示应用或诊断工具。需要本地平台编译工具和对应的 Cargo 依赖。

完整仓库运行 `python3 tools/distribute.py` 可在 dist/ 生成三个独立压缩包和 SHA256SUMS。用 `python3 tools/check_packages.py` 在临时目录验证 SDK 单独构建、外部消费者以及互不依赖的附加包。CI 工作流将 SDK 和附加包作为不同工件保存。

### 从旧版开发命令迁移

开发仓库的根 Cargo 工程只构建 SDK 与核心库。七个示例移到 apps/ 并成为独立二进制目标。原 `cargo run --example desk` 改为 `cargo run --manifest-path apps/Cargo.toml --features desk --bin desk`。原生自测入口改为 `cargo run --manifest-path tools/Cargo.toml --bin native-smoke`。根目录的 `cargo test --workspace` 不会运行其他两个工程，请另执行 `python3 tools/check_workspaces.py`。

### 从零创建应用（需开发工具包）

要求 Rust stable、Cargo、Python 3.11 以上。macOS 需要 Xcode Command Line Tools，Windows 需要 MSVC 桌面 C++ 工具和 Windows SDK。从本目录运行以下命令，Windows 可将 python3 换成 py -3。

```sh
python3 tools/create_app.py notebook ../Notes
cargo run --locked --release --manifest-path ../Notes/Cargo.toml
```

也可以选择 hello 色卡或 orbit 动画。模板生成在新的独立目录中，通过本地路径引用当前 SDK。现有项目可以使用 `witchui::prelude::*`。声明式单窗口可直接调用 `run_view(window, model)`。

### 复现性能测试

在有 1× 屏幕的 macOS 桌面执行。对照需要可信的 0.8 源码目录，脚本会编译并运行两个目录的应用。请分开采集截图和性能数据。

```sh
python3 tools/compare_desk.py ../ab-output --baseline ../WitchUI-0.8 --runs 10
tools/soak-probe.sh > ../mixed.log
python3 tools/soak_report.py ../mixed.log --csv ../mixed.csv --require-budget
```

长测默认 1,800 秒。它使用真实窗口、原生事件和连续单调时钟，在同一进程做滚动、输入、保存、筛选、排序与切换。记录物理内存生命周期峰值，包含每 5 秒采样之间的瞬时高水位。若要快速检查脚本，可设 `WUI_SECONDS=16`，此时报告校验也要显式指定 `--minimum 16`。短测不能视为稳定性验收。

## 原生辅助功能、输入法与文档绘制

[系统桥接](src/accessibility.rs) · [声明式视图适配](src/view/access.rs) · [输入法](src/widgets/input.rs) · [文档叶节点](src/document.rs) · [跨平台测试](tests/platform.rs)

```sh
cargo run --manifest-path apps/Cargo.toml --locked --release --features view,motion,accessibility,vector --bin desk
cargo run --manifest-path apps/Cargo.toml --locked --release --features vector,motion,accessibility --bin player
cargo test --locked --features view,accessibility --test platform
```

- 宿主 ABI 为 9，Rust、Objective-C 与 C++ 要一起重编。默认依赖不包含 AccessKit。启用 `accessibility` 时使用 AccessKit 的 macOS 和 Windows 适配器。声明式 Runtime 自动提供语义树。手绘应用实现 `App::supports_accessibility`、`accessibility` 和 `perform`。仅视觉动画不需要同步语义，语义值确实变化时通过 `accessibility_revision` 标记。
- 系统请求激活后才生成树。辅助功能操作进入所属窗口的 UI 队列。当前焦点域只包含已挂载内容，弹窗打开时背景控件不接受后台请求。按代际识别控件，失效的节点 ID 不再生效。同一轮提交合并通知，节点顺序稳定时仅发送变化的节点，比较缓存最多 256 个节点。
- `Ime` 和 `TextState` 的替换、选区和预编辑范围都按 UTF-16 单元计数。组件内部用 UTF-8 字节，替换对齐字素边界。自绘编辑器在 `prepare` 处理点按与测量，在 `draw` 用 `Frame::caret` 提交逻辑坐标。应用未提供文本接口时仍投递原有 Compose 和 Text 事件。
- macOS 换屏清理位图、滚动条带和图层，按当前屏幕比例重算选区和候选框。Windows 使用每显示器 DPI v2，在实际 HWND 创建后读取 DPI，按 WM_DPICHANGED 的建议矩形移动并更新尺寸、字形和渲染目标。系统输入法使用 IMM32。辅助功能边界换算为物理像素，布局和指针仍使用逻辑单位。
- `Runtime::with_planes()` 需要 vector 特性。在 macOS 上按列表和周边区域独立复用图层。等高列表可按环形槽位复用完整行，边缘行的缓存键带有裁剪位置。非整数位置、菜单、弹窗或多个列表自动走区域绘制。Windows 由 Direct2D 处理失效区域。只需直接绘制时可去掉 vector 运行工作台。
- `DocumentLeaf` 为使用原始 Draw 协议的文档提供单节点接入。它即时返回测量结果，拷贝本帧会失效的文字、样式、图片，按横条复用绘制。原始数据只能在同步回调中借用。文档模型、历史、排版、语法着色和数据源由应用持有。含 WitchNotion 试验工程的集成包在 `experiments/native` 中提供 host 功能。

### 复现平台测试

macOS 运行 `tools/platform-probe.sh`，脚本通过原生辅助功能调用新建按钮、设置文本与选区，验证预编辑、候选框和筛选。设置 `WUI_SHOTS` 为已有目录可保存截图。截图会影响内存，单独采集。运行 `WUI_CYCLES=100 tools/windows-probe.sh` 测试 macOS 多窗口回收。脚本名称中的 windows 表示多个窗口。

Windows 可在 PowerShell 中运行以下命令，脚本启动一个独立的演示进程并通过 UI Automation 操作。需要桌面会话。系统只有一种实际 DPI 时会提示跳过混合倍率检查。

```powershell
cargo build --manifest-path apps/Cargo.toml --locked --release --features view,motion,accessibility,vector --bin desk
.\tools\platform-windows.ps1 -Desk .\apps\target\release\desk.exe
```

还需手动复核 VoiceOver 和 Narrator 的朗读顺序、中文和日文输入法候选窗、长组合串、不同倍率显示器之间移动时的命中与光标。单元测试覆盖模拟缩放和文本范围，不代替这些系统验收。

## 动画与按需刷新

[动画时间线](src/motion.rs) · [自绘播放器](apps/player/main.rs) · [声明式视图](src/view/mod.rs) · [时间线测试](tests/motion.rs)

```sh
cargo run --manifest-path apps/Cargo.toml --release --locked --features vector,motion --bin player -- --play
cargo run --manifest-path apps/Cargo.toml --release --locked --features view,motion --bin desk
cargo test --release --locked --features motion,view --test motion
```

Witch Radio 是动画演示，使用模拟时间、自绘封面和 10,000 条曲目记录。没有音频解码或声音输出。按空格暂停或继续，左右键切歌，上下键调节旋钮，拖动波形定位。Tab 在主视图和曲库间切换。切换过程中可立即反向。切到曲库后模拟播放时钟也暂停。搜索支持曲名、艺人、专辑与编号。退出后不保存操作。右上角可以减少动态效果，系统偏好优先。工作台在侧栏切换和紧凑模式开关中使用同一条动画路径。

### 接入动画

独立启用 `motion` 只新增 simple-easing，不要求 view、vector 或图像解码。禁用时宿主不安装帧时钟。宿主 ABI 已升到 9，需同步重编 Rust 和原生端。

```rust
use std::time::Duration;
use witchui::motion::{ease, Timeline, Transition};

let mut tracks = Timeline::default();
let mut x = 0.0;
let old = tracks.start("x", x, Transition::ease(250, ease::cubic_out).to(120.0));
tracks.advance(Duration::from_millis(100), false, |s| x = s.value);
tracks.start("x", x, Transition::spring(4.5, 0.8).to(0.0));
assert!(!tracks.cancel(old));
```

- 在 `App::event` 中设置目标，`wants_frame` 按需返回 true。在 `App::advance(delta, reduced)` 推进时间线、保存采样值并报告更新。让 `damage` 覆盖新旧位置。绘制只读采样结果，同一帧可以重放多次。旧输入路径仍然即时提交。
- 每个 key 表示一条标量轨道，多个 key 并行。使用 `sequence` 顺序执行关键帧，`delayed` 延迟，`stop` 停止某个属性，`cancel` 按票据取消。原目标被替换后，旧票据不能取消新目标。弹簧继承当前速度，使用欠阻尼闭式解，到时限强制落到目标值。回调里的 `finished` 只在自然结束或减少动态时报告一次。用 `position`、`color` 与 `Transform::between` 将进度映射到位置、颜色、缩放、旋转和透明度；命中可用 `unmap` 逆变换。
- 声明式 Canvas 可以用 `watch(topic).transition(target, transition)`，然后读取 `Paint::animated`。动画默认只标记节点自身区域。需要跨出节点边界的效果应改用足够大的 Canvas 或在自定义 App 显式合并边界。带代际的节点卸载时取消其轨道。
- macOS 使用视图的显示链接，旧系统回退一次性定时器。Windows 用一个可等待定时器与消息队列，按窗口维护截止时间。默认隐藏后暂停，`catch_up_when_shown` 可以选择在恢复时追上实际时间。没有活动时停止唤醒。减少动态时可用 `coarse_clock` 请求秒级更新。
- 在 macOS 运行 `tools/motion-probe.sh` 做窗口测试。可设置 `WUI_ANIM_ONLY=1`、`WUI_SCROLL_ONLY=1`、`WUI_STEPS=1800 WUI_IDLE_TEST=1`、`WUI_THREE=1 WUI_HIDE=1` 分别测量。设置 `WUI_SHOTS` 保存调试截图，截图内存须与测量分开。

## 声明式视图与局部更新

[声明式工作台](apps/desk/declarative.rs) · [运行时](src/view/mod.rs) · [焦点、捕获和测量测试](tests/views.rs)

```sh
cargo run --manifest-path apps/Cargo.toml --release --locked --features view --bin desk
cargo run --manifest-path apps/Cargo.toml --release --locked --features view --bin desk -- --classic
cargo test --locked --features view --test views
cargo test --manifest-path apps/Cargo.toml --locked --features view --bin desk -- --nocapture
```

启用 `view` 后，工作台默认运行声明式版本。点击任务名称、所属项目或优先级的表头可依次升序、降序和恢复原序。点击任务名称编辑，点击方框勾选。方向键翻行，空格勾选，回车编辑。输入框支持组合输入。可通过 ⌘N 或 Ctrl+N 打开独立窗口。每个窗口包含 10,000 条演示任务，关闭后丢弃修改。保留了 `--classic` 入口。要复现旧版本性能，请单独构建相应版本。

### 最小示例

```rust
use witchui::{Text, widgets::Button, view::{Element, Model, Changes, Runtime}};

struct Count(u32);
impl Model for Count {
    type Msg = ();
    type Topic = ();
    fn view(&self) -> Element<Self> {
        Element::row([
            Element::bind((), |m: &Self, _| {
                Element::label(m.0.to_string(), Text::new(16., 0x242640))
            }),
            Element::button("增加", Button::Primary, ()).fixed(88.),
        ])
    }
    fn update(&mut self, _: (), c: &mut Changes<()>) {
        let next = self.0.saturating_add(1);
        c.set(&mut self.0, next, ());
    }
}
let app = Runtime::new(Count(0));
```

用 `run_windows` 的工厂为每个窗口创建一个 `Runtime`。默认特性不引入新的运行依赖，`view` 单独引入 slotmap。宿主 ABI 为 9，Rust 和原生后端需一起重编。图像与矢量特性仍然独立。

- **更新**　`Model::view` 建立常驻结构。`bind(topic, builder)` 在该主题失效时重新声明子树，`watch(topic)` 用于直接读取模型的绘制和测量逻辑。`Changes::set` 比较新旧值，`invalidate` 显式通知，`Runtime::batch` 合并主题。应用负责声明依赖。一次事务扫描已挂载的节点，避免按数据全集遍历。通过 `stats()` 查看最近一次事务与绘制计数。
- **布局**　行列使用现有 Flex。通过 `fixed`、`track`、`below`、`background` 和 `with_theme` 配置尺寸和样式。绑定的外部轨道设在 `bind` 本身。直接放在 Flow 下的元素可用 `measure` 根据模型和父区域返回 Track，尺寸未变时跳过父布局。Canvas 收到自己的逻辑边界，绘制应留在边界内。需要严格裁剪时使用 `Frame::clipped`。
- **身份与输入**　同一父级和类型下，显式 key 优先匹配，未指定时按位置匹配。兄弟节点的 key 须唯一。窗口内使用带代际的 NodeId。输入框保留光标、选区与预编辑，模型保存已提交的文字。列表按业务 ID 复用视口内的行，离屏节点销毁。行的动态属性使用 `bind` 或读取最新模型的 Canvas，行结构由 row 构造。跨视口的草稿保存在模型中。
- **自绘**　`canvas` 配合 `on_event` 可接收指针、拖动、键盘、预编辑和提交文字。通过 `describe` 提供可读名称，`Runtime::semantics` 查询角色、焦点、勾选及文本选区。此接口供宿主查询，尚未接入系统读屏服务。
- **局部绘制**　每次提交最多保留八个分离矩形，超出时合并。宿主可以扩大或合并重画区域。同一帧只准备一次，绘制阶段只读模型。大幅滚动回退到视口重画，小幅滚动在 macOS 上复用条带。实际绘制量以宿主给出的区域为准。

## 体验 Studio

```sh
cargo run --manifest-path apps/Cargo.toml --locked --release --features studio --bin studio
cargo run --manifest-path apps/Cargo.toml --locked --release --features vector --bin canvas
```

[图层实验室](apps/studio/main.rs) 用内置 PNG 和 SVG 图标演示本地合成。点击导入，PNG/JPEG 替换底图，SVG 替换上方图案。拖动图案或底图、滚轮缩放、点击百分比复位。右侧可选择图标、正常/正片叠底/滤色、图案透明度、底图模糊、圆角蒙版和投影。查看原图可暂时绕过这些效果，还原会恢复示例。Esc 取消未完成的导入。每个窗口独立，关闭后丢弃编辑，未提供导出。

| Cargo 特性 | 功能 |
|---|---|
| 默认 | 现有工作台和控件，无图片解码器和 SVG 引擎 |
| accessibility | 原生读屏适配、语义树和辅助功能操作 |
| motion | 按需时钟、时间线、关键帧与弹簧 |
| view | 声明式视图、消息、虚拟列表与局部失效 |
| vector | 矢量、原始 BGRA 位图、透明组和顶层分层接口 |
| image-decode | 启用 vector 和 image 的 PNG/JPEG 解码 |
| svg | 启用 vector 和 resvg 静态图标子集，不启用系统字体或外部资源 |
| effects | 启用 vector 和 CPU 分层合成、蒙版、阴影、分块模糊 |
| studio | 启用上述所有图形特性与本地图像选择器，不会自动启用 telemetry |

### 使用与预算

```rust
use witchui::{assets::{self, Budget, Result}, effects::{self, Layer, Blend}, graphics::{Color, Image}};

fn card(png: &[u8], mark: &[u8]) -> Result<(Image, Image)> {
    let budget = Budget::default();
    let photo = assets::decode(png, 768, budget)?;
    let badge = assets::svg(mark, 96, 96, budget)?;
    let soft = effects::blur(&photo, 3, budget)?;
    let composite = effects::compose(photo.width(), photo.height(), &[
        Layer::new(&soft),
        Layer::new(&badge).at(32, 24).opacity(210).blend(Blend::Screen),
    ], budget)?;
    let shadow = effects::shadow(&composite, 4, Color::rgba(0x151630, 100), budget)?;
    Ok((shadow, composite))
}
```

- [assets](src/assets.rs) 接受本地字节，默认限制压缩数据 8 MiB、单图 4,194,304 像素、模糊暂存 1 MiB。像素预算在 PNG/JPEG 完整解码前检查，解码后按长边生成缩略图。资源 ID 对不可变 Image 克隆保持不变。ImageCache 按项目数与字节数淘汰。应用保留的克隆不会因缓存淘汰而失效。上限控制具体资源，不等同进程物理占用上限。
- SVG 只允许静态形状、路径、分组、线性/径向渐变、裁剪等受限子集。按比例居中栅格化，最大 2 MiB 源数据和 16,384 个 XML 节点。拒绝 DTD、外部引用、嵌入图片、脚本、文字、use 和滤镜。此接口不承诺兼容所有 SVG。解码器和平台仍有单独的内部工作内存。
- Loader 每个实例按需启动一个工作线程，保留一个最新待处理请求。新版本、取消和销毁会使旧结果失效，已执行中的解码可自行结束。Studio 在 UI 线程获取 WindowId::notifier，后台完成后只发送刷新通知，下一次 prepare 接收结果。窗口生命周期变化使晚到通知失效。App::trim 用于释放可重建的缓存。异步应用层需自行安排任务提交和结果检查。
- [effects](src/effects.rs) 使用预乘 BGRA8、sRGB 分量。图层按从后到前排列，负偏移按交集裁切。单层蒙版与源图同尺寸，compose_masked 的组蒙版与输出同尺寸。模糊为三次可分离滑动盒式滤波，块周围保留三倍半径的邻域。shadow 返回独立阴影，按偏移减去三倍半径绘制。最大半径 64，过小的暂存预算会返回 Limit。大图片处理建议放入 Loader。Studio 的局部效果在有变化时重新计算，不在每次画布缩放时解码。
- Frame::opacity_group 对一组绘制结果施加一次透明度。App::retained_planes 在创建窗口时选择是否使用顶层图层。选择使用时，根层只提交背景矩形、平铺图与 overlay，其余内容放在 Frame::plane 或 scaled_plane 中。图层不能嵌套。复用版本覆盖所有影响外观的属性，0 表示重绘。位置变化时只更新合成位置，绘制回调可能被跳过，因此不能使用回调推进状态。要裁剪内容应在图层内部执行。Windows 使用即时裁剪绘制，不使用 macOS 的图层缓存。
- macOS 矢量画布使用按屏幕裁剪的独立图层，单层最多 16,777,216 像素，活跃层合计预算 12 MiB，超过预算回退至整帧绘制。额外的系统图层与在途图像没有计入这一预算。画布在 1×～2× 之间复用高分辨率节点图层，不改变窗口尺寸或缩放操作数量。缓存和平台光栅化会造成边缘像素差异。
- 本次宿主 ABI 为 9，请一起重编两端。新增 Event::OpenFile，使用穷举匹配的应用需更新。Windows 交叉编译可用 tools/cross.sh --features studio。Windows 原生文件对话框、DPI、渲染和性能仍需实机复核。

### 复测

在 macOS 运行 tools/studio-probe.sh。WUI_SHOTS 为已有截图目录，WUI_FILE 为测试文件绝对路径，WUI_CYCLES=1 执行 100 次开关窗口和每十次回收。WUI_LONG_ZOOM=1 tools/canvas-probe.sh 执行 2,000 次缩放。截图回读与性能统计应分开。


WitchUI 是面向 macOS 与 Windows 的事件驱动 Rust 桌面框架。默认构建延续 0.3，启用 `vector` 后增加 Kurbo 几何计算、Core Graphics 与 Direct2D 矢量绘制。应用使用相同的 Rust 接口。

## 快速体验画布

```sh
cargo run --manifest-path apps/Cargo.toml --release --locked --bin canvas --features vector
cargo run --manifest-path apps/Cargo.toml --release --locked --bin canvas --features vector -- --stress
```

普通模式有四个示例节点。压力场景为 1,000 节点、2,000 条曲线。节点图案是内置矢量绘制示例，连接线体现图的拓扑关系，不执行颜色合成或音频处理。画布只在内存中编辑，窗口之间独立，关闭后清空。

| 操作 | 控制方式 |
|---|---|
| 选择与拖动 | V 选择工具，拖节点移动。点击连线后拖白色圆柄编辑两个切向量，直接拖线身也可弯曲。右下角可恢复自动曲线 |
| 平移和缩放 | 拖空白处，或按住空格拖动。H 切换抓手。滚轮围绕指针缩放，macOS 支持捏合；Shift 加滚轮平移。范围 10%～600% |
| 视图 | 左下角减号、当前百分比、加号、四角图标。0 返回 100%，F 将内容居中适配，缩放受上下限约束 |
| 节点与连线 | 右上新节点。节点右端圆点拖到另一节点，或 C 连线工具从节点内拖出。双击或 Enter 改名，Enter 确认，Esc 取消 |
| 历史 | Delete / Backspace 删除选中项。⌘Z / Ctrl+Z 撤销，Shift 配合重做，最多 64 步。拖动过程中 Esc 放弃本次手势 |

## 2D API

使用本地依赖时设置 `witchui = { path = "../WitchUI", features = ["vector"] }`。以下函数可由 App::draw 调用。

```rust
use witchui::{Frame, Point, graphics::{PathBuilder, Stroke, Transform, Result}};

fn curve(f: &mut Frame<'_>) -> Result {
    let mut b = PathBuilder::new();
    b.move_to(Point { x: 0., y: 0. }).cubic_to(
        Point { x: 80., y: 0. }, Point { x: 60., y: 90. }, Point { x: 140., y: 90. }
    );
    let path = b.finish();
    f.transformed(Transform::translate(20., 20.), |f| {
        f.stroke_path(&path, 0x6851e6, Stroke::new(3.).round())
    })?
}
```

- [几何接口](core/src/graphics.rs) 提供直线、二次和三次曲线、椭圆弧、填充规则、虚线、线帽、连接方式、线性和径向渐变。路径要先 move_to，close 后另起子路径。角度使用弧度。非法构造参数会触发断言，加载外部路径前需先校验。画刷与位图参数错误通过 Result 返回。
- Transform::then 按调用顺序组合。Path::contains 做填充命中，Path::distance 在屏幕坐标下计算到中心线的距离，调用者决定选择容差。奇异矩阵不参与命中。clip_path 和 transformed 在作用域结束后恢复状态。
- Image::bgra 接受调用方解码的预乘 BGRA8，行序从上到下，步长以字节计。单图最大边长 16,384，字节上限 64 MiB。image 绘制单图，tile_image 重复填充当前裁剪区域。没有默认引入 SVG 或图片解码器。
- [macOS](native/mac/graphics.h) 与 [Windows](native/windows/graphics.h) 使用独立的带类型矢量命令。每个几何缓存最多 64 项，只接收元素数不超过 32 的路径。macOS 额外保留一张不超过 128 KiB 的位图；Windows 目标相关画刷与图像在命令结束时释放。Windows 变换嵌套上限 32。
- 同一个逻辑帧先调用一次 App::prepare，随后可分区域多次调用 draw。Frame::info 返回窗口内帧序号与启动后经过时间。旧控件可以沿用 draw，新代码建议显式调用 Input::prepare 和只读取状态的 paint / paint_content。避免在 draw 中推进时间或修改业务状态。原生桥接 ABI 已更新为 9，必须一并重新构建两端。穷举匹配 Event 的应用需要处理 Magnify。

### 诊断与构建

- macOS 运行 `tools/canvas-probe.sh`，测试空闲、节点、控制柄、缩放和文本输入。需要截图时把 WUI_SHOTS 设为已存在的绝对目录，截图回读测试与性能测试分开运行。
- 使用 `--features vector,telemetry` 输出诊断。EVENT 记录输入处理，PASS 记录帧序号、是否首次准备、准备与绘制纳秒及脏区面积。macOS SURFACE 输出文字缓存估算与部分已持有位图字节，未覆盖系统在途图层。Windows END_DRAW 记录提交耗时、文本槽位上限和 DPI 比例。日志会扰动测量，不在默认版本开启。
- Windows 原生环境运行 `cargo run --manifest-path apps/Cargo.toml --release --features vector --bin canvas`。诊断时在 PowerShell 执行 `.\tools\windows-canvas-probe.ps1`。WINDOW 输出含进程私有提交和工作集，压力序列结束自动关窗。交叉构建使用 `tools/cross.sh --features vector`。
- 本版已在 Apple Silicon macOS 运行。Windows x64 已交叉编译链接，尚未实机核对字体、DPI、裁剪与性能。

## 基础应用与组件

一个事件驱动的 Rust 原生桌面 UI 框架。单独解压 SDK 即可独立构建。无需编辑器源码、WebView 或前置代码生成。默认配置的本地 witchui-core 没有第三方依赖。单行输入组件使用 unicode-segmentation 划分用户可见字符。构建期使用 cc 编译平台代码。

## 快速体验

需要支持 Rust 2024 的工具链。macOS 需要 Xcode 命令行工具，Windows 原生构建使用带有 Windows SDK 和 C++ 桌面工具的 MSVC 工具链。已验证 macOS arm64 和从 macOS 交叉构建 Windows x64 GNU，拆分版本的 Windows 原生结果以对应的 CI 运行为准。

```sh
cargo run --manifest-path apps/Cargo.toml --release --locked --features desk --bin desk
cargo run --manifest-path apps/Cargo.toml --release --locked --bin counter
cargo run --manifest-path apps/Cargo.toml --release --locked --bin queue
cargo test --locked --workspace --release --all-targets
cargo clippy --locked --workspace --release --all-targets -- -D warnings
```

- [任务工作台](apps/desk/main.rs) 提供 10,000 条演示任务。可搜索名称、项目、纯数字编号，在左侧切换状态或项目，选择优先级。点击复选框完成任务，点击任务正文编辑。Tab 与 Shift+Tab 切换焦点，弹窗内 Enter 确认输入，Esc 取消。左下角开关切换行高，保留滚动位置。示例在退出时丢弃修改。
- [计数器](apps/counter.rs) 支持点击和空格累加，Esc 关闭。
- [任务队列](apps/queue.rs) 包含 10,000 行变高数据。输入编号按回车定位，上下键选中，空格切换状态，点击右侧状态也可切换。支持滚轮、拖动滚动条和首尾跳转。示例状态保存在内存中。
- macOS 运行 `tools/package-mac.sh` 生成本地签名的七个 app。默认输出到 target/dist，也可指定输出目录。示例应用的 Info.plist 设置进程内分配器参数，框架不会改系统设置。直接 cargo run 时不会自动应用这些参数。
- 在 macOS 上交叉编译需安装 `rustup target add x86_64-pc-windows-gnu` 和 Zig。运行 `tools/cross.sh --all-features`，可用 ZIG 指定 Zig 可执行文件路径。已测试 Zig 0.14.1。产物在 Cargo 目标目录的 x86_64-pc-windows-gnu/release 下。

## 在自己的应用中使用

把下列依赖加入应用的 Cargo.toml，路径以应用目录为准。

```toml
[dependencies]
witchui = { path = "../WitchUI" }
```

```rust
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use witchui::*;

struct Hello;
impl App for Hello {
    fn event(&mut self, event: Event<'_>) -> Update {
        match event {
            Event::Key { key: Key::Escape, pressed: true, .. } => Update::Close,
            _ => Update::Idle,
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>) {
        let v = frame.viewport();
        frame.fill(Rect::new(0., 0., v.width, v.height), 0xffffff, 0.);
        frame.label(Point { x: 24., y: 28. }, v.width - 48.,
                    "你好，WitchUI", Text::new(20., 0x2459cf).bold());
    }
}
fn main() -> std::io::Result<()> {
    run(Window::new("Hello", 480., 320.), Hello)
}
```

## 使用约定

- 从主线程调用 run 启动单窗，或调用 run_windows 启动窗口组。窗口尺寸、指针、滚动量和输入光标使用逻辑坐标，原点在左上。滚动增量为正时内容向前推进，颜色为 0xRRGGBB。
- [App 和 Frame](core/src/lib.rs) 使用同步借用。应用拥有业务状态，event 返回 Idle、Redraw 或 Close，系统也可因遮挡恢复或缩放触发重绘。正常构建没有帧定时器。draw 内的命令即时消费，不能跨帧保存 Frame。
- 用 Key 处理导航，用 Compose 显示预编辑文字，用 Text 提交 Unicode。收到 Text 后清空预编辑，Compose 空串表示取消。通过 Frame::caret 提供输入法候选位置。Input 支持单行选择、复制剪切粘贴、按 Unicode 字素移动和删除。候选窗采用基础定位，完整富文本替换范围、双向文字选区和跨窗口焦点树仍需专门实现。
- [高度索引](core/src/lib.rs) 提供 O(log n) 更新与定位，visible 返回半开区间。中间折叠行由调用方跳过。一万行的两个 f32 数组占用 80,004 字节，另有容器头和分配器开销。
- [窗口桥接](src/lib.rs) 与 [C 接口](native/window.h) 只在 UI 线程同步调用。业务层使用安全 Rust API。自定义渲染宿主如需直接调用 raw，必须保证指针、样式范围及图片长度有效，延后使用前复制所有借用数据。不要从回调重入应用或让异常穿过 FFI。
- [macOS](native/mac/window.m) 通过 AppKit、Core Text 和 Core Graphics 绘制。[Windows](native/windows/window.cpp) 通过 Win32、Direct2D 和 DirectWrite 绘制。两端已有基础输入法事件，真实候选窗、跨屏 DPI 和无障碍需独立验证。

## 性能复测

macOS 下运行 `tools/probe.sh`。它构建专用测试窗口，检查静止时不重复绘制、200 次滚动、组合输入、提交、光标和缩放。输出依次为阶段、累计帧数、进程物理占用 MB、生命周期峰值 MB、累计 CPU 时间 ms。设置 WUI_SHOT 为绝对路径可额外保存截图。截图分配会抬高内存，需与正常性能测试分开。真实窗口主要受屏幕倍率、字体、工作区和缓存影响，不能按固定 MB 数推算任意应用。

## 布局与组件接口

[Flex 和 Grid](src/layout.rs) 直接输出矩形，绘制和命中检测共用同一个布局。通过嵌套 split 组合行和列。固定长度、可增长权重、基准长度、收缩比例和上下限可以混用。约束不可能满足时裁掉越界部分。Grid 支持指定列数、最小列宽自适应和跨列。暂不解析 CSS，也没有自动多行 Flex 换行。

```rust
use witchui::{Rect, layout::{Flex, Grid, Track, Insets}};
let outer = Rect::new(0., 0., 800., 500.);
let [sidebar, body] = Flex::row().gap(16.).padding(Insets::xy(12.,12.))
    .split(outer, [Track::fixed(180.), Track::flex(1.)]);
let [header, list] = Flex::column().split(body, [Track::fixed(48.), Track::flex(1.)]);
let cells = Grid::adaptive(list, 120., 40., 8.);
let first = cells.cell(0);
```

| 模块 | 用法 |
|---|---|
| [Controls、Target](src/widgets/mod.rs) | 每个焦点范围内使用稳定且唯一的 ID。将当前可交互目标按 Tab 顺序传入 handle，检查 clicked 和 redraw。按下和释放需命中同一目标。 |
| Button、Switch、Checkbox | 使用 Theme 和受控状态绘制，状态由应用根据点击事件更新。 |
| [Input](src/widgets/input.rs) | 仅将焦点输入框的事件传入 handle。Changed 更新筛选，Submit 确认。失焦调用 blur。draw_content 可用于带搜索图标的输入框。 |
| Dropdown、Dialog | 弹层先接收事件，打开时阻止背景交互。使用 Dialog::show 和 close 保存和还原焦点。弹出菜单最后绘制。 |
| [VirtualList](src/widgets/list.rs) | 固定行高时仅保留偏移和拖动位置。用 range、hit、reveal 或 draw 只处理视口内的行。变高用 Heights。 |

macOS 支持局部失效。App::damage 在返回 Redraw 后提供可选矩形。Frame::dirty 是系统本次要求重绘的实际区域，可能比请求范围大。多个事件合并时应按实际区域绘制，无法确定时绘制整帧。Windows 通用宿主保留画面并以实际失效区裁剪，渲染目标重建后重绘全窗。窗口默认使用不透明背景。

## 任务工作台自动检查

macOS 运行 `tools/desk-probe.sh` 会在独立测试窗口中执行滚动 200 次、打开下拉菜单、新建任务、组合输入、交替插入和删除 120 次、勾选、搜索、紧凑布局与缩放。设置 WUI_SHOTS 为已有目录可保存各步截图，内存对照时请移除该变量。测量从输入回调开始，到同步绘制返回为止。

## 多窗口

工作台使用同一事件循环管理独立窗口。每个窗口各有自己的任务修改、筛选、选区、输入和滚动位置。首个窗口保持原有标题，后续窗口标题带序号。关闭任意窗口只释放该窗口的数据。关闭最后一个窗口后退出。示例没有保存或跨窗口同步。

| 操作 | macOS | Windows |
|---|---|---|
| 新建 | ⌘N | Ctrl+N |
| 前一个、后一个窗口 | ⌘[、⌘] | Ctrl+[、Ctrl+] |
| 关闭当前窗口 | ⌘W | Ctrl+W |

```rust
use witchui::{App, Limits, Window, WindowId, run_windows};

fn start<A: App>(factory: impl Fn(WindowId) -> A) -> std::io::Result<()> {
    let limits = Limits { windows: 8, text_bytes: 192 * 1024 };
    run_windows(Window::new("Demo", 800., 600.), limits, factory)
}
```

工厂在主线程按需调用。ID 在本事件循环内有效，关闭后不复用。可从 UI 线程调用 new_window、WindowId::focus、redraw、close 及 trim_caches，返回值表示请求是否入队。需要共享文档时由应用显式传入 Rc，其他窗口可通过 ID 请求重绘。原 run 仍使用单窗口。

### 资源及重绘约束

- 窗口数量可以设置为 1 至 128，默认上限 8。工作台复用静态文案，窗口状态按需创建。系统窗口、字形和合成器内存由系统分配，不能按框架缓存上限推断应用占用。
- macOS 两代排版共享缓存均按源文本、样式与估计布局成本准入，每代最多 256 项，默认每代 96 KiB。Windows 按窗口数分配 DirectWrite 短文本布局缓存，单个窗口最多 96 项，每项计费 2 KiB，画刷最多 32 个。text_bytes 为零禁用排版保留。最小化、显式清理及 macOS 内存压力会触发资源回收。
- App::scroll_hint 是可选契约。仅当 damage 左上方的矩形内容纯竖向位移时返回 ScrollHint。正数表示画面上移。行内容、悬停、选中状态、缩放或布局变化时不要发出提示。macOS 可多次调用 draw 分别绘制条带、侧栏及页脚，业务状态不要随绘制次数变化。
- macOS 只对不超过 450,000 物理像素且坐标与位移对齐的区域复用。条带数量上限 24，累计高度超过视口的 1.75 倍时重建。连续同步事件有三次复用额度，之后回退常规重绘，等主队列再次调度后恢复。输入框补丁最多 40,960 物理像素。Windows 保持失效区重绘，尚未实现相同的滚动条带复用。
- 单独计时用 tools/paced-probe.sh。该脚本在输入和滚动之间返回主事件循环。tools/desk-probe.sh 保留原有的突发测试。tools/windows-probe.sh 是 macOS 的多窗口测试，包含三窗、关闭首窗、四次重开及末窗退出。

Windows 构建已在 macOS 上交叉链接为 x64 GNU GUI 程序，Windows 实机性能、窗口消息与输入法仍需复测。万块编辑器使用共享绘制代码，仍保留独立宿主。
