# WitchUI 0.9 应用接口

本页列出的接口是 0.9.x 的最小兼容范围。补丁版本保留这些入口的名称、参数和行为。新应用可从 `use witchui::prelude::*;` 开始。完整签名可在 SDK 根目录运行 `cargo doc --locked --all-features --no-deps --open` 查看。

## 窗口与事件循环

| 入口 | 约定 |
|---|---|
| `Window::new(title, width, height).minimum(w, h)` | 标题为借用字符串，尺寸为逻辑点。每个维度需有限且在 1 到 32768 之间，初始值不能小于最小值 |
| `run(window, app) -> std::io::Result<()>` | 从主线程进入单窗口事件循环，窗口关闭后返回。支持借用应用状态 |
| `run_windows(window, limits, factory)` | 工厂为 `Fn(WindowId) -> A`，每次新建窗口都产生一个实现 App 的实例。窗口上限为 1 到 128。默认上限为 8，文本预算为进程内共用的 192 KiB 估算值 |
| `WindowId::get / focus / redraw / close` | ID 只在当前事件循环内有效。后三项将请求加入 UI 队列，返回值表示是否接收。等事件处理结束后再检查关闭结果 |
| `App::event(Event) -> Update` | 处理离散事件和状态变更，返回 Idle、Redraw 或 Close。按键和已提交文字是不同的输入，文字只提交一次 |
| `App::prepare(&Frame)` | 逻辑帧首次绘制前执行一次，处理测量或延迟命中。没有待绘制帧时不会周期性执行 |
| `App::draw(&mut Frame)` | 宿主可能为同一逻辑帧回放多块区域。保持可重放，不在此推进时钟、改变业务数据或发送网络请求 |
| `App::damage / damage_regions` | Redraw 后的可选提示。空的分区列表使用包围框；宿主可能扩大、合并或忽略提示。绘制应服从实际 dirty |

`Point`、`Rect` 和 `Viewport` 使用左上角原点的逻辑坐标。传入平台辅助功能边界时再按 scale 转物理像素。帧可通过 `info`、`viewport`、`dirty` 获取时序、尺寸和区域。基础绘制使用 `fill`、`line`、`label`、`overlay`、`clipped`。测量使用 `text_width` 和 `text_hit`。文字样式通过 `Text::new(size, rgb)` 和 `bold()` 构造。

## 文本与输入法

- `Event::Compose` 是预编辑，空串取消。只有 `Event::Text` 提交字符，物理 Key 处理移动、命令与快捷键。通过匹配的兜底分支处理应用不关心的事件。
- 自绘输入控件可以实现 `App::ime(Ime)` 和 `App::text_state()`。替换范围、预编辑选区和系统查询均使用 UTF-16 的半开区间。内部 `widgets::Input::selection()` 返回 UTF-8 字节位置。具体看[字符范围测试](../tests/platform.rs)。
- 在绘制中用 `Frame::caret(rect)` 提交当前插入点的逻辑矩形。系统端转换候选框坐标。不要手动乘两次缩放比例。

## 声明式 UI

启用 `view` 后，`run_view(window, model)` 等同于 `run(window, Runtime::new(model))`。如果需要自定义主题、多窗或保留图层，可以显式构造 Runtime。

| 入口 | 约定 |
|---|---|
| `Model::view / update` | view 返回 Element。update 接收可克隆消息和 Changes。主题实现 Copy + Eq |
| `Element::row / column / flow` | 接收定长数组，固定宽高和弹性比例由 Track 决定。可用 fixed、track、below、background、enabled 和 key 修饰 |
| `Element::label / button / checkbox / switch / input / dropdown` | 保持控件构造和消息传递方式。输入框的初值、提示、变更消息、提交消息和取消消息分开传入 |
| `Element::canvas / on_click / on_event` | 使用宿主分配的边界。绘制回调读取模型；输入回调将动作转换成消息 |
| `Element::bind / watch` | bind 重新计算局部声明，watch 标记已有的测量或绘制逻辑。依赖由应用明确指定 |
| `Changes::set / invalidate` | set 对相等值不发通知；invalidate 显式标记依赖。一个事务内同主题合并 |
| `Runtime::dispatch / batch / model` | 对一个窗口提交一条或一批消息，并只读访问模型。可用这些方法在单元测试中验证状态 |

相同父级、控件类型和业务 key 可以复用节点。不要将行号当作可重排数据的身份，也不要将 NodeId 序列化成业务标识。虚拟列表的离屏草稿应交给模型保存。`Runtime::with_planes()` 仅在启用 vector 时可用。macOS 复用非重叠区域和完整行，Windows 保留即时绘制路径；两端都应能在失效后重绘相同内容。

## 动画与可选能力

`motion` 提供 `Timeline::start / sequence / cancel / stop / advance / is_empty` 和 `Transition::ease / spring / delayed / to`。输入改变目标，`App::advance` 推进活动轨道，`wants_frame` 返回 false 后宿主停止请求。支持减少动态效果时，把系统传入的 reduced 交给时间线。参考[轨道模板](../templates/orbit/src/main.rs)。

`accessibility`、矢量路径、图片、SVG、特效、自绘文档和性能统计有各自的特性开关。原始绘制命令、平台对象、内部图层协议、统计字段、辅助功能差异通知实现以及显式隐藏的接口不在上述最小兼容范围。ABI 9 是本版的内部宿主协议，单独复制旧二进制后端不受支持。

## 如何核对

- [接口契约](../tests/api_contract.rs) 以外部使用者身份编译，检查最小入口与基础行为。
- [模板检查](../tools/check_templates.py) 在临时目录创建独立项目，按实际功能组合编译、静态检查并运行测试。
- [特性检查](../tools/check_features.py) 单独构建可选模块，避免全特性构建掩盖隐式依赖。
- [发布前检查](../tools/verify_release.py) 核对 crate 版本、ABI、模板依赖约束和锁定的第三方声明。检查并不等同于完整的公共符号差异扫描。
