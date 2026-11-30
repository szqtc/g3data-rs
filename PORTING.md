# Linux / Windows 移植交接（2026-11-30 更新）

> 基线：`g3data-rs 0.2.0`、`gpui-kit 0.11`（`gpui-pre 0.3.14` / `gpui-base 0.11` /
> `gpui-component 0.11`）、`image 0.25`、Clap 4、edition 2021
> macOS 验证机：Apple Silicon、Rust 1.100、**51 项单元测试 + 离屏快照/交互断言通过**、
> `dist/g3data-rs.app` 可运行
> 本轮验证机：Windows 11（rustc 1.100.1 / MSVC 14.42.34433 / SDK 10.0.22621.0）、
> WSL2 Ubuntu 24.04（rustc 1.96.0，WSLg）

## 0. 现在的状态

| 平台 | 构建 | 测试 | 运行 | 说明 |
| --- | --- | --- | --- | --- |
| macOS | ✅ 零本项目警告 | ✅ **51/51** + 离屏快照 | ✅ 起窗、PDF/SVG/EPS 全部正常 | 2026-11-30 换 gpui-kit 后复验，见 §0.1 |
| Linux / WSLg | ✅ 零警告 | ✅ 49/49（当时） | ✅ 起窗正常 | 真实桌面（GNOME/KDE/Wayland）**仍未实测** |
| Windows 11 | ✅ 零警告 | ✅ 49/49（当时） | ✅ GUI 子系统，PDF/SVG 免装工具，粘贴可用 | 截图与剪贴板需人工点一遍 |

一句话总结：三个平台都能编过、测试全绿；macOS 这轮补齐了回归，并修掉了「`.cargomac` 不被
cargo 读取导致根本编不过」「SVG 文字全部丢失」「所有图片红蓝通道互换」三个问题——后两个在
Windows/Linux 上同样存在，属于跨平台 bug，修完三平台都受益。

测试数从 49 涨到 51，来源：SVG 系统字体渲染 1 项、图像 BGRA 字节序 1 项（两者都是本轮
macOS 实测时发现的问题，见 §1.3）。

---

## 0.1 2026-11-30：从 `gpui`/`gpui-component 0.5` 迁到 `gpui-kit 0.11`

### 为什么要换

`gpui` 这个 crate 停在 **0.2.2** 不再更新；`gpui-component` 从 0.6 起改为依赖
`gpui-base` + `gpui-pre`（Zed gpui 的新发布方式），与 `gpui 0.2.2` 的类型不兼容。
继续单独锁 `gpui = "0.2.2"` + `gpui-component = "=0.5.1"` 只能冻结在旧框架上。

`gpui-kit` 是这套新框架的伞形 crate：一个 `gpui-kit = "0.11"` 同时锁定
`gpui`（`gpui-pre 0.3.14`）、`gpui_platform`（`gpui-pre-platform`）、`gpui-base 0.11`、
`gpui-component 0.11` 与默认图标资源。应用只写 `use gpui_kit::*`（本仓库用
`extern crate gpui_kit as gpui;` 保留原来的 `gpui::` 路径），组件库在
`gpui_kit::component`。

### 框架层改动（与界面无关、必须跟着改的 API）

| 旧（gpui 0.2.2） | 新（gpui-pre 0.3.14 / gpui-kit） |
| --- | --- |
| `Application::new().run(..)` | `gpui_kit::application().with_assets(Assets).run(..)` |
| `cx.open_window(..)`，根视图就是业务视图 | `gpui_kit::open_window(..)`：自动套 `gpui_base::Root`（对话框/菜单/通知的宿主） |
| `window.focus(&handle)` | `window.focus(&handle, cx)` |
| `window.paint_image(bounds, corners, image, frame, gray)` | `window.paint_image(bounds, image_bounds, corners, image, frame, gray)` |
| `cx.on_window_closed(|cx| ..)` | `cx.on_window_closed(|cx, window_id| ..)` |
| `modifiers.secondary()` | `modifiers.secondary(cx)`（按平台信息判断） |
| `ScrollWheelEvent` / `on_scroll_wheel` | `ScrollEvent` / `on_scroll` |
| `KeyBinding::new(&format!(..), ..)`（只收 `&'static str`） | `KeyBinding::load(.., &mut App)`，动态拼出的组合键走这条 |

窗口句柄也随之变化：`gpui_kit::open_window` 的根实体是 `Root`，所以 Values 窗口记录
`(AnyWindowHandle, Entity<ValuesView>)`，`close_orphaned` 通过
`Root::view()` 再 `downcast::<ValuesView>()` 找孤儿子窗口。

### 界面：自绘控件换成 `gpui-component`

原实现里除画布外全是手写 `div`（按钮、复选/单选、输入框、菜单、模态框）。迁移后：

- 菜单栏：三个 `Button` + `dropdown_menu(PopupMenu)`；菜单项用
  `PopupMenuItem::action(actions::*)`，快捷键提示、禁用态、勾选态由组件按 keymap 解析生成。
- 轴值输入：`Input` + `InputState`（自写的 `src/entry.rs` 整个删掉）。`InputState::set_value`
  需要 `Window`，而有些调用点（文件加载、后台任务）没有窗口，所以文本先放进
  `pending_text`，在 `render` 里统一写入。
- 复选框/单选框：`Checkbox`、`RadioGroup`/`Radio`。
- About 与错误提示：`window.open_dialog` / `window.open_alert_dialog`（`Dialog`/`AlertDialog`）。
  错误可能发生在窗口的 `Root` 还不存在时（命令行传入的文件在 `new` 里就加载失败），所以
  先记到 `error_message`，`render` 里用 `cx.defer_in` 打开对话框。
- 数值窗口：`Table` → `DataTable`；表尾按钮/单选框换成组件；错误条换成 `Alert::error`。
- `src/theme.rs` 新增 `apply()`：把 GTK2 灰调映射到组件的设计 token（前景/边框/按钮/主色/
  弹层/表格/遮罩），并把圆角收到 3px。**字号**是这里最关键的参数：组件 Root 会把
  `theme.font_size` 当作窗口 rem（`gpui-component/src/root.rs` 的
  `window.set_rem_size(cx.theme().font_size)`），而组件的字号/间距都是 rem 的分数。
  本项目把 rem 定为 **14**（`COMPONENT_REM`），于是统一的 `Size::Small` 档 = `text_sm`
  约 12.25 px，和自绘部分的 12 px 视觉一致，下拉菜单项也不例外；按钮再显式
  `.h(px(23.)).px(8.)` 补回原版行高与内边距。
  **坑**：不要把 `font_size` 设成 12——`text_sm` 会变成 10.5 px、`text_xs` 9 px，
  菜单与复选框会小到看不清（本项目踩过一次）；也不要在 rem 14 下用 `Size::XSmall`
  （那同样是 10.5 px）。仍然自绘的只有图像视口（图片、标记、缩放镜、滚动条）与只读数值格。

### 可测性：lib/bin 拆分 + 离屏快照

`src/lib.rs` 承载全部逻辑，`src/main.rs` 只调 `g3data_rs::run()`；`run()` 与
`tests/snapshot.rs` 共用 `g3data_rs::init()`（GPUI Kit 初始化 + 配色 + 快捷键）。
`tests/snapshot.rs` 用 GPUI 的 headless 平台和 Metal 离屏渲染真实窗口，模拟点击/按键，
把每帧写成 PNG，并断言三条交互：Help ▸ About 打开对话框、⌘⇧V 触发粘贴动作、View 打开
Values 窗口。它必须 `harness = false` 在平台主线程跑（macOS 后端拒绝在其他线程创建）。

```sh
G3DATA_SNAPSHOT_DIR=/tmp/g3shots cargo test --test snapshot
```

### 本轮验证结果（macOS）

- `cargo build --release` 通过（约 4 分钟，全新依赖树）；`./scripts/make-app.sh` 产出
  `dist/g3data-rs.app` 并能启动。
- 51 项单元测试全绿；`cargo clippy --all-targets` **零警告**；`cargo fmt` 后无差异。
- 离屏快照：空窗口、带图窗口、File/View/Help 菜单、About 对话框、坐标未校准的错误
  AlertDialog、Values 表格窗口均正常；三条交互断言通过。
- **注意**：Linux/Windows 本轮没有实测。新框架在这两个平台上的依赖（Wayland/X11 特性、
  Windows 的 D3D 后端）与旧版不同，移植时请先跑 `cargo build` 与
  `G3DATA_SNAPSHOT_DIR=... cargo test --test snapshot`。

---

## 1. macOS 回归结果（2026-11-28 实测）

结论：**能编、能跑、PDF / SVG / EPS 都正常**。但第一次 `cargo build` 直接失败，随后又发现两个
跨平台的渲染 bug（SVG 文字全丢、图片红蓝互换）。三项都已修，下面是修完之后的实测记录。

### 1.1 三个问题（已修）

| # | 现象 | 原因 | 修法 |
| --- | --- | --- | --- |
| P0-5 | `cargo build` 在 gpui 的 build script 处 panic：`src/platform/mac/dispatch.h:1:10: fatal error: 'dispatch/dispatch.h' file not found` | macOS SDK 的 `BINDGEN_EXTRA_CLANG_ARGS` 放在了 `.cargomac/config.toml`，而 **cargo 只读 `.cargo/config.toml`**，那个目录对它完全不可见 | 放回 `.cargo/config.toml`，但变量名带目标三元组：`BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_darwin` / `_x86_64_apple_darwin`。bindgen 先查 `BINDGEN_EXTRA_CLANG_ARGS_<target>`，查不到才用通用名，所以 Linux/Windows 构建根本不会读到这个 macOS SDK 路径 |
| P1-8 | SVG 里的 `<text>` 全部不显示，只剩坐标轴和曲线 | `usvg::Options::default()` 的 `fontdb` 是**空库**；`system-fonts` 特性只是把加载器编进来，不会替调用者调用（`usvg` 自带的命令行工具是在自己的 `main.rs` 里调的） | 新增 `vector::svg_options()`：首次渲染时 `load_system_fonts()`，结果用 `OnceLock<Arc<Database>>` 缓存，`Tree::from_data` 用它 |
| P1-9 | 所有图片的红蓝通道互换：`#c00000` 的红线画成 `#0000c0` 的蓝线 | `RenderImage` 要求 **BGRA**（gpui `assets.rs` 原文「in BGRA format」，Metal 与 Blade 都是 BGRA8 纹理），`image` 解出来是 RGBA，中间少一次 swap | `image_doc::decode()` 在 `Frame::new` 之前把每个像素的 R/B 对调 |

P1-9 **旧 macOS 版就有**（`g3data-gpui_old/src/image_doc.rs` 是同一行代码），因为一直如此所以
没被当成 bug：示例 PDF 的图例和彩色曲线其实全部偏色。修完后 PDF 里的红（本工作）、蓝
（Fermi 2014）、绿（虚线）与 Ghostscript 参考渲染一致。

### 1.2 逐项清单（实测）

```sh
cargo build -r    # 首次要编 resvg/hayro 依赖树，约 8 分钟；之后增量几十秒
cargo test -r     # 51 passed
```

- [x] `../example_pdf.pdf` 默认方式打开：页面尺寸/方向正确，数学公式与上下标清晰，蓝色阴影
      半透明正常，背景纯白，没有被裁切。
- [x] 与旧渲染对比（`G3DATA_VECTOR=external`，本机走 `gs` 150 dpi）：同一文档、同一尺寸，
      肉眼一致；逐像素不完全相同（抗锯齿与字体微调差异），截图哈希不同属正常。
- [x] `../example_eps.eps`：仍走外部工具（本机 `gs`），渲染正常，`10⁻⁹` 之类的上标正常。
- [x] 空窗口底部格式列表含 `PostScript/EPS`（`sips` 与 `gs` 都在，`can_render_postscript()`
      为真）。
- [x] 带 `<text>` 的 SVG：用系统字体渲染，刻度、`λ`、上标 `10⁻³` 都在（修 P1-8 之前这里是空的）。
- [x] 放大到 156%：几百毫秒内按更高 dpi 重渲染，文字变锐利，已取的标记仍贴在同一处
      （用 SVG 里一个已知圆心做基准，放大前后标记相对圆心的位置不变）。
- [x] `File ▸ Capture Screen…` 是**可用**（不是灰色），菜单里显示 `⇧⌘C`。
- [x] 截图失败路径有可读提示（「No new screenshot appeared on the clipboard…」），不是静默失败。
      完整的框选交互需要给该可执行文件授「屏幕录制」权限，本轮只验证了错误分支。
- [x] 空窗口提示语含 `Capture Screen… (⇧⌘C)`。
- [x] `./scripts/make-app.sh` 打包后，用「Finder 式最小环境」
      （`env -i HOME=… PATH=/usr/bin:/bin:/usr/sbin:/sbin`）直接跑 bundle 里的二进制打开 PDF：
      渲染结果与终端启动逐字节相同的截图，说明 PDF/SVG 确实不再依赖 `PATH`。
      EPS 仍依赖 `sips`（`/usr/bin/sips`，最小 `PATH` 里也有）。
- [x] `cargo tree -i clipboard-win` 报「nothing to print」——Windows 专属依赖没漏进 macOS 构建。
- [x] ~~`cargo tree -i libc` 只有 `0.2.189` 一个版本~~（pin 已于 2026-11-30 移除，见 §4）。
- [ ] 粘贴（Preview / 浏览器复制图片）：未做交互验证——键盘注入在这台机器上没拿到辅助功能
      权限，点击又会被其它窗口抢焦点。代码路径本轮没改（`clipboard_image()` 只是多了个
      `#[cfg(windows)]` 的回落），macOS 行为与原版一致；`clipboard_image_bytes()` 的提取逻辑
      有单测覆盖。
- [ ] 无 Ghostscript 的纯 `sips` EPS 兜底：本机装了 `gs`，没构造出这个场景。

### 1.3 环境备注（踩过的坑）

- `.cargo/config.toml` 里的 `force = false` 意味着 `export BINDGEN_EXTRA_CLANG_ARGS=...` 仍然
  优先。只装了 Command Line Tools 的机器，SDK 在
  `/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk`，用 `xcrun --show-sdk-path` 取值即可。
- 脚本从 Windows/WSL 拷回来会丢可执行位，`./scripts/make-app.sh` 直接报 `permission denied`，
  `chmod +x scripts/*.sh` 即可。
- 这台机器是 2x Retina：`screencapture -l<window id>` 出来的图是逻辑尺寸的 2 倍，点击坐标要用
  「窗口原点 + 像素/2」换算；同名进程可能有两个实例、窗口坐标完全重合，判断界面前先用
  `CGWindowList` 拿到 pid + window id 核对。
- `screencapture` 出现在自动化脚本里时可能让前台菜单收起，菜单截图要「点开菜单后立刻截」。

---

## 2. 环境准备

### 2.1 通用

- **Rust ≥ 1.92**（`hayro` 的 MSRV）。实测 1.96（WSL）、1.100（macOS）与 1.100.1（Windows）都能编。
- macOS 的 bindgen SDK 参数放在 `.cargo/config.toml` 里，但**变量名带目标三元组**：

  ```toml
  [env]
  BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_darwin = { value = "-isysroot …/MacOSX.sdk", force = false }
  BINDGEN_EXTRA_CLANG_ARGS_x86_64_apple_darwin  = { value = "-isysroot …/MacOSX.sdk", force = false }
  ```

  bindgen 先找 `BINDGEN_EXTRA_CLANG_ARGS_<target>`、再找下划线写法、最后才用通用名，所以
  Linux/Windows 构建（target 是别的三元组）根本读不到它，不会像通用 `BINDGEN_EXTRA_CLANG_ARGS`
  那样把 macOS SDK 路径塞给非 mac 的 clang。旧方案是把配置放进 `.cargomac/` 躲开 cargo，
  代价是 **macOS 上也读不到、根本编不过**（P0-5）。
- 三个平台**不要共用 `target/`**：WSL 用默认 `target/`，Windows 用 `CARGO_TARGET_DIR=target-windows`。

### 2.2 macOS

- Xcode 命令行工具即可；`cargo build -r`，打包用 `./scripts/make-app.sh`。
- 矢量：PDF/SVG 不需要任何外部工具；EPS/PS 依赖系统 `sips` 或自装 Ghostscript。

### 2.3 Linux / WSL

- 系统库、Vulkan 驱动、字体按 README 的 Linux 章节装。
- 矢量只需 `ghostscript`（**仅 EPS/PS**）；PDF/SVG 已不需要 poppler / librsvg / ImageMagick。
- `xdg-desktop-portal` 仍是文件对话框的前提；缺了会「点 Open 没反应」（P1-1 未修）。
- WSLg：程序会自动删 `WAYLAND_DISPLAY` 改走 X11（P1-5 已修）；要强制时用
  `G3DATA_DISPLAY=wayland` / `G3DATA_DISPLAY=x11`。
- 注意：从非交互会话（CI、服务方式调起的 `wsl.exe`）运行，X 服务器会报
  `your 131072x1 screen size is bogus`，那是 WSLg 桌面没挂到该会话，不是程序问题。

### 2.4 Windows

**已在 Windows 11 + VS 2022 Build Tools 实机验证（release 构建零警告、49 项测试全绿）。**

- **Rust ≥ 1.90**（实测 1.88 会被 `tree-sitter-language@0.1.9`（1.90）与 `uuid@1.29.3`（1.89）挡住；
  现在 `hayro` 又把下限抬到 1.92）。官方源不稳时用镜像：

  ```powershell
  $env:RUSTUP_DIST_SERVER = 'https://mirrors.aliyun.com/rustup'
  $env:RUSTUP_UPDATE_ROOT = 'https://mirrors.aliyun.com/rustup/rustup'
  rustup update stable
  ```

- **MSVC + Windows SDK**：VS Build Tools 2022「使用 C++ 的桌面开发」+ Windows SDK。
  实测组合 MSVC 14.42.34433 + SDK 10.0.22621.0。`cl.exe`/`link.exe` 不在 PATH 是正常的，
  rustc 通过 vswhere 自己找。
- **`rc.exe`**：gpui 默认 feature `windows-manifest` 走 `embed-resource`，需要资源编译器。
- **`fxc.exe`（关键坑）**：GPUI 用它编译 HLSL（`gpui-0.2.2/build.rs`）。只认三种来源：
  `GPUI_FXC_PATH` → PATH 里的 `where.exe fxc.exe` → **硬编码的 `...\bin\10.0.26100.0\x64\fxc.exe`**。
  SDK 不是 26100 时第 3 条必然落空，报 `panic: Failed to find fxc.exe`。

  ```powershell
  $env:GPUI_FXC_PATH = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.22621.0\x64\fxc.exe"
  ```

- **独立 target 目录**（与 WSL 的 Linux 产物分开）：

  ```powershell
  $env:CARGO_TARGET_DIR = "target-windows"
  cargo build -r     # 产物 target-windows\release\g3data-rs.exe
  ```

- 不需要 Linux 那批图形库；GPUI 的 Windows 后端是 Win32 + D3D11 + DirectWrite，全部来自系统与 SDK。
- 首次构建下载约 400 个 crate，target 约 2 GB；增量重建约 35 秒。
- `xattr` 是 `cfg(unix)`，Windows 完全不编译；旧版为此加的 `libc` pin 已随新依赖树移除。
- **release 是 GUI 子系统**（`Subsystem = 2`），双击不弹控制台；代价是终端里 `--help` 看不到输出，
  需要帮助时用 `cargo run -r -- --help` 或 debug 版。

---

## 3. 本轮已修

| # | 问题 | 做法 | 验证 |
| --- | --- | --- | --- |
| P0-1 | macOS SDK 硬编码进 Cargo 全局 env | 通用 `BINDGEN_EXTRA_CLANG_ARGS` 会把 macOS SDK 路径塞给非 mac 的 clang；改用带目标三元组的变量名（见 §2.1） | 三平台构建；macOS 真机 |
| P0-2 | 单元测试用 `sh` 造退出码 | `interpret()` 改收纯值 `Run{success,stdout,stderr}`，测试不再起进程 | Windows 上原 4 个失败项转绿 |
| P0-3 | Windows 读不到 `CF_DIB`/`CF_DIBV5` | 新模块 `src/clipboard_image.rs`：`RawData(8)`/`Bitmap`/`RawData(17)` → `BmpDecoder::new_without_file_header` → PNG | 手写 2×2 DIB 单测 + 真机 |
| P1-4 | 矢量图在 Windows 找不到转换器 | PDF→`hayro`、SVG→`resvg` 进程内渲染；外部表作兜底；`find_program` 补 `.exe`、扫描 `%ProgramFiles%\gs\*\bin` | `example_pdf.pdf` 单测 + Windows 实测 |
| P1-5 | WSLg Wayland 版本不兼容、启动即 panic | `main.rs::select_display_backend()` 检测 WSLg 后删 `WAYLAND_DISPLAY` 走 X11 | WSLg 实机起窗 |
| P2-1 | Windows 多一个控制台窗口 | release 加 `#![cfg_attr(windows_subsystem)]` | PE `Subsystem = 2` |
| P0-5 | macOS 上 `cargo build` 直接失败（bindgen 找不到 `dispatch/dispatch.h`） | 配置原在 `.cargomac/`，cargo 不读；改为 `.cargo/config.toml` + 目标专用变量名 | macOS 实机构建 |
| P1-8 | SVG 的 `<text>` 全部丢失 | `svg_options()` 加载并缓存系统字体（`usvg` 默认只给空 fontdb） | 新增单测：带文字的 SVG 必须画出字形；Linux/Windows 同样受益 |
| P1-9 | 所有图片红蓝互换 | `image_doc::decode()` 在交给 `RenderImage` 前转 BGRA | 新增单测：红像素必须以 `00 00 ff` 到达渲染器；PDF 配色与 gs 参考一致 |

### P0-3 细节

GPUI 0.2.2 的 Windows 剪贴板白名单只有 `CF_UNICODETEXT`/`PNG`/`GIF`/`JFIF`/`image/svg+xml`/`CF_HDROP`，
而 `Win+Shift+S` 发布的正是 DIB。取到裸 DIB 后注意：DIB 不含 `BITMAPFILEHEADER`、行序可能自下而上、
32bpp 的 `BI_RGB` 没有 alpha（`image` 会按 `RGB32` 解码并补 255，不会被「透明底铺白」误判成全白）、
V5 头（124 字节）解码器也支持。`window_view::clipboard_image()` 只在 GPUI 没给出图片条目时才回落，
所以 macOS/Linux 的取图路径没变。

### P1-4 细节

- **SVG**：宽度仍按 `dpi × 8 inch` 折算（与原 `rsvg-convert -w` 一致），缩放重渲染仍出更多像素。
- **PDF**：用户空间 72 dpi，请求的 dpi 直接变缩放因子；白底渲染，单边上限 16000 px 防止溢出。
- 内置失败才走外部表；错误信息里会附上内置渲染器的报错，方便判断是文件坏了还是不支持的 PDF 特性。
- **EPS/PS 仍必须外部工具**：PostScript 是图灵完备语言，没有可用的纯 Rust 解释器。
- 空窗口的「支持格式」按能力生成（`vector::can_render_postscript()`，`OnceLock` 缓存）：
  找不到解释器就不显示 `PostScript/EPS`，装了之后下次启动出现。

### P1-8 / P1-9 细节

- `usvg` 的 `Options::default()` 里 `fontdb: Arc::new(Database::new())` 是**空的**；`system-fonts`
  只负责把 `fontdb/fs`、`fontdb/fontconfig` 编进来。`usvg` 的 CLI 自己调了 `load_system_fonts()`，
  库用户必须自己调。扫描一次几毫秒到几百毫秒（看字体数量），所以缓存在 `OnceLock<Arc<Database>>` 里，
  缩放重渲染不会重复扫。默认字体族是 `Times New Roman`，找不到时默认 selector 会退到 serif。
- `RenderImage` 的 BGRA 约定在 gpui 里是**全局**的：`assets.rs` 的文档注释、`img.rs` 里
  「Convert from RGBA to BGRA」、Metal 的 `BGRA8Unorm`、Blade 的 `Bgra8Unorm` 三处一致。
  所以这一条不是 macOS 特有，Windows/Linux 同样是错的——之前没人发现是因为示例图多为黑白，
  只有彩色图（PDF 图例、SVG 曲线）才看得出来。
- 我们的图片在 `decode()` 里已经把所有透明像素铺到白底上（alpha 全 255），所以 BGRA 的
  「预乘 alpha」问题不存在，直接 R/B 对调即可。

### P0-4 现状

Windows 仍然**没有**一键框选截图（`capture()` 是降级分支）。界面侧已处理：`screenshot::is_supported()`
为假时 `File ▸ Capture Screen…` 画成灰色（`menu_item_disabled`）、`Ctrl/Cmd+Shift+C` 不绑定、
空窗口提示不提这一项。接 WinRT 框选 UI 仍未做。

---

## 4. 仍未解决

| # | 问题 | 位置 | 影响 |
| --- | --- | --- | --- |
| P1-1 | 文件对话框 `Err` 被吞 | `window_view.rs` `do_open` / `do_save_as` | 无 portal 或对话框报错时，点 Open/Save As **毫无反应** |
| P1-2 | Linux 截图工具链与协议/版本强耦合 | `screenshot.rs` | 找不到工具、参数不兼容、Snap/Flatpak 临时目录不一致 |
| P1-3 | Linux 截图后窗口可能不回前台 | `window_view.rs` `do_capture_screen` | Wayland 下尤其明显，需手动点回窗口 |
| P1-4 | macOS 快速拖拽缩放后窗口偶尔丢失原生标题栏（红绿灯与标题一起消失，窗口仍可交互、内容被裁） | `gpui-pre-macos` 的 live resize；应用侧 `repair_native_titlebar()` | 已加缓解：窗口重新激活、或拖拽停止 300ms 后（拖拽过程中不碰 AppKit），若不在全屏/简单全屏则调用 `set_native_titlebar_visibility(true)` 复原；全屏动作加了 600ms 防抖，避免在 AppKit 转场中二次切换。**上游没有 getter 可查询标题栏是否隐藏，无法彻底修复** |
| P1-5 | macOS 拖动窗口边缘实时缩放时，界面元素会短暂缩放一下再刷新到正确位置（gpui 0.2.2 版本无此现象） | `gpui-pre-macos` 的 live resize 合成路径：窗口尺寸变化的中间帧沿用上一个 drawable，被合成器拉伸到新尺寸 | **已用用户的录屏逐帧确认**：菜单栏下边框在正常帧位于第 148–149 行，尺寸跳变的帧里变成 146/151/154/156 行，而内容顶边恒为 100——即整块内容被纵向拉伸到新高度，下一帧才正确。应用侧布局无误（`resize_stability` 断言尺寸变化后第一帧就正确），实时缩放期间也不再调用 AppKit。已加 `gpui-fast` 可选引擎（`cargo build --features gpui-fast`，`make-app.sh --features gpui-fast` 产出独立 bundle）供对比；若仍复现，下一步是 macOS-only 的图层补丁（`CAMetalLayer.needsDisplayOnBoundsChange` / `contentsGravity`，需要一小段 unsafe FFI）或上报上游 |
| P1-6 | `cmd-*` 绑定在 Windows 撞系统键 | `main.rs::bind_keys` | `cmd-shift-s` = Win+Shift+S、`cmd-o` = Win+O 等（截图那条已不绑定） |
| P1-7 | Linux 剪贴板图片 flavor 未实测 | `window_view.rs` | X11/Wayland 下 `Paste Image` 可能只读到文本 |
| P2-2 | 打包脚本只有 macOS | `scripts/` | 图标已齐（`.ico` + `hicolor` + `.desktop`，见 §5）；仍缺 Windows manifest、免安装目录与 Linux 打包脚本 |
| P2-3 | Unicode 字形 | 界面文案 | 极简字体环境下 `log₁₀`、`▸` 显示方块 |
| P2-4 | Windows 路径/编码 | `vector.rs` `resolve_arg`、`temp_path` | 中文用户名、带空格路径、`-sOutputFile=` 拼接需实测 |
| P2-5 | 高 DPI | `window_view.rs` 的 `zoom * screen_scale` | Windows 125%/150% 与 Linux 分数缩放下，重渲染时机与准星对齐需确认 |
| P2-6 | F11 / Ctrl+滚轮 / 拖放 | 各平台后端 | Wayland 全屏依赖 compositor，修饰键映射需各测一次 |
| P2-7 | 文档口径 | `README.md`、`main.rs` 顶部注释 | 已随本轮更新，后续实测结论继续回写 |

**P1-1 修法**：`do_open()` 目前是 `match rx.await { Ok(Ok(Some(paths))) => …, Ok(Ok(None)) => return, _ => return }`，
把 `Err` 也吞了。Linux 缺 `xdg-desktop-portal` 时 `prompt_for_paths()` 返回 `Err(PortalNotFound)`，
用户只看到「点了没反应」。`do_save_as()` 同样。两个分支都应把 `Err(error)` 转成 `self.show_error(...)`。

**P1-2 排查顺序**：`which gnome-screenshot spectacle flameshot grim slurp scrot maim` +
`echo $XDG_SESSION_TYPE` → 注意 GNOME 45+ 已移除 `gnome-screenshot`、Wayland 下 `scrot`/`maim` 只能截 X11、
`grim` 只能截 Wayland → 参数差异（`spectacle -r -b -n -o`、`flameshot gui -r -s`）→
`is_incompatible_flag_error()` 只认 5 个英文关键字 → Snap/Flatpak 的私有 `/tmp`。

**libc pin 已移除（2026-11-30）**：`libc = "=0.2.189"` 原本是为了让 `xattr 0.2.3`
（旧 gpui → `gpui_http_client` → `zed-async-tar`）在 Linux 上能编过——它引用了 libc 在
0.2.190 删掉的 `ENOATTR` 别名。新的 `gpui-pre` 依赖树里已经没有 `xattr`（`cargo tree -i
xattr` 为空），pin 失去意义，因此删掉，`libc` 正常跟随 0.2.x 最新版。

---

## 5. 平台相关代码索引

| 位置 | 内容 |
| --- | --- |
| `Cargo.toml` | `gpui-kit`、`resvg`/`hayro`（矢量）、`[target.'cfg(windows)'.dependencies] clipboard-win`、`[[test]] snapshot` |
| `.cargo/config.toml` | macOS bindgen 的 SDK 参数，按目标三元组命名（P0-5） |
| `src/main.rs` | Windows release 用 GUI 子系统（P2-1）；其余只调 `g3data_rs::run()` |
| `src/lib.rs` | `run()` / `init()`：参数解析、GPUI Kit 初始化、快捷键、窗口 |
| `src/lib.rs` | `select_display_backend()`：WSLg 下改走 X11（P1-5） |
| `src/lib.rs` | `bind_keys()`：`ctrl`/`cmd` 两份绑定；截图那条在 Windows 不绑 |
| `src/vector.rs:52` | `can_render_postscript()`：空窗口格式列表的能力判断 |
| `src/vector.rs:111` / `:185` | `extra_paths()`（含 `%ProgramFiles%\gs\*\bin`）/ `find_program()`（补 `.exe`） |
| `src/vector.rs:307` | `rasterize()`：内置优先 + 外部兜底 + `G3DATA_VECTOR=external` 开关 |
| `src/vector.rs:432` / `:488` | `render_svg()`（resvg）/ `render_pdf()`（hayro） |
| `src/vector.rs:468` | `svg_options()`：加载并缓存系统字体（P1-8） |
| `src/image_doc.rs:158` | 交给 `RenderImage` 前转 BGRA（P1-9） |
| `src/clipboard_image.rs` | Windows `CF_DIB`/`CF_BITMAP`/`CF_DIBV5` → PNG（P0-3） |
| `src/screenshot.rs:40` | `is_supported()`：Windows 为假，菜单据此置灰 |
| `src/screenshot.rs:45` / `:89` / `:323` | macOS `screencapture` / Linux 工具探测 / 其它平台降级 |
| `src/screenshot.rs:231` / `:251` | 纯值 `Run` 与 `interpret()`（P0-2） |
| `src/window_view.rs` | `do_paste_image` / `do_capture_screen` |
| `src/window_view.rs` | `do_open` / `do_save_as`（P1-1 的 `Err` 被吞） |
| `src/window_view.rs` | `menubar()` / `menu_button()`：菜单项与快捷键提示由组件生成；不可用项用 `.disabled()` |
| `src/window_view.rs` | `empty_state()`：空窗口三行提示 |
| `src/window_view.rs` | `clipboard_image()`：GPUI 条目 → 平台 DIB 的二级取图入口 |
| `src/window_view.rs` | `start_hint()` / `format_hint()`：按能力生成的提示语 |
| `scripts/make-app.sh`、`make-icon.swift` | macOS 专用打包（P2-2） |
| `scripts/make-platform-icons.sh` | 由 `assets/g3data.icns` 采样 `.ico` 与 `assets/icons/hicolor/`（P2-2） |
| `assets/g3data.ico`、`assets/icons/`、`assets/g3data-rs.desktop` | Windows / Linux 图标与菜单项（P2-2）；`app_id` 见 `src/lib.rs` 的 `open_window()` |

---

## 6. 回归基准

以下行为在 macOS 上验证过，改动后回归时以此为准。带 ✅ 的是 2026-11-28 / 2026-11-30 复核过的：

- [x] `cargo test -r`：**51 项**全绿（debug 与 release 各跑一遍）
- [x] `cargo clippy --all-targets`：零警告（2026-11-30 迁到 gpui-kit 后）
- [x] `G3DATA_SNAPSHOT_DIR=... cargo test --test snapshot`：空窗口/带图窗口/菜单/About 对话框/
      错误 AlertDialog/Values 表格窗口全部渲染正常；三条交互断言（About、⌘⇧V、View）通过；
      关闭主窗口会连带关闭 Values 窗口（`close_orphaned` 的 `Root -> view` 查找）
- [ ] 未校准时 `Save As` 报错且不开对话框（本轮未点，逻辑未改动）
- [ ] `log₁₀` 数值与原 C 版一致（txt / csv / npy 逐字节）
- [x] 矢量页放大后按更高 dpi 重渲染：156% 下文字变锐利，已取的标记相对图面位置不变
- [x] 图像颜色保真：`#c00000` 的线渲染出来仍是红（P1-9 之前会变蓝），PDF 配色与 `gs` 一致
- [x] 透明 PNG 铺白（单测）、`Save As` 默认目录（单测）
- [x] `./scripts/make-app.sh` 生成的 `.app` 能启动；用最小 `PATH` 跑 bundle 里的二进制打开 PDF，
      结果与终端启动逐字节相同（说明 PDF/SVG 不依赖外部工具）
- [x] `./scripts/make-platform-icons.sh` 可重复：连跑两次产物字节相同；`assets/g3data.ico` 的
      7 个条目尺寸/位深正确、四角 `alpha=0` 且 AND 掩码逐像素一致、用系统 ImageIO 解码后
      红蓝未互换（`sips -s format png assets/g3data.ico`）
- [ ] `assets/g3data-rs.desktop` 在真实桌面（GNOME/KDE）里装完能显示图标（macOS 上无法验证）
- [ ] Windows `.exe` 内嵌 `.ico`（`winresource`，README 里的可选片段）未实测
- [ ] `Close Image` 只清图不关窗（本轮未点）

---

## 7. 与 README 的关系

`README.md` 是功能说明的主文档，本文是**移植期的状态、风险与验证清单**。
本轮已把「矢量图」「Windows 粘贴」「控制台窗口」的结论回写到 README，macOS 回归后补了
「SVG 用系统字体」一条，并给 macOS 构建段加上了脚本可执行位的提示。

剩下没回写的只有两件事：本文 §1.2 里两个未做的交互验证（粘贴、Capture 的完整框选），
以及 §4 里的 P1-1（`do_open` / `do_save_as` 吞掉 `Err`）——后者修好之后，
「Linux 缺 portal 时点 Open 没反应」这条也就能从 README 的 Linux 段里删掉。
