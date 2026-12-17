# WitchUI 0.3 · 多窗口与渲染预算

一个事件驱动的 Rust 原生桌面 UI 框架。将整个 WitchUI 目录复制到任意位置即可独立构建。无需编辑器源码、WebView 或前置代码生成。本地 witchui-core 没有第三方依赖。单行输入组件使用 unicode-segmentation 划分用户可见字符。构建期使用 cc 编译平台代码。

## 快速体验

需要支持 Rust 2024 的工具链。macOS 需要 Xcode 命令行工具，Windows 原生构建使用带有 Windows SDK 和 C++ 桌面工具的 MSVC 工具链。已验证 macOS arm64 和从 macOS 交叉构建 Windows x64 GNU，Windows 本机编译和运行仍待实机验收。

```sh
cargo run --release --locked --example desk
cargo run --release --locked --example counter
cargo run --release --locked --example queue
cargo test --locked --workspace --release --all-targets
cargo clippy --locked --workspace --release --all-targets -- -D warnings
```

- [任务工作台](examples/desk/main.rs) 提供 10,000 条演示任务。可搜索名称、项目、纯数字编号，在左侧切换状态或项目，选择优先级。点击复选框完成任务，点击任务正文编辑。Tab 与 Shift+Tab 切换焦点，弹窗内 Enter 确认输入，Esc 取消。左下角开关切换行高，保留滚动位置。示例在退出时丢弃修改。
- [计数器](examples/counter.rs) 支持点击和空格累加，Esc 关闭。
- [任务队列](examples/queue.rs) 包含 10,000 行变高数据。输入编号按回车定位，上下键选中，空格切换状态，点击右侧状态也可切换。支持滚轮、拖动滚动条和首尾跳转。示例状态保存在内存中。
- macOS 运行 `tools/package-mac.sh` 生成本地签名的三个 app。默认输出到 target/dist，也可指定输出目录。示例应用的 Info.plist 设置进程内分配器参数，框架不会改系统设置。直接 cargo run 时不会自动应用这些参数。
- 在 macOS 上交叉编译需安装 `rustup target add x86_64-pc-windows-gnu` 和 Zig。运行 `tools/cross.sh`，可用 ZIG 指定 Zig 可执行文件路径。已测试 Zig 0.14.1。产物在 Cargo 目标目录的 x86_64-pc-windows-gnu/release/examples 下。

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
