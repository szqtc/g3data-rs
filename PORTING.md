# 跨平台移植与调试笔记（macOS / Linux / Windows）

## 1. 开发交接（2026-12-18）

**当前为未发布工作区**。包名和版本仍为 `g3data-rs 0.3.2`，与 12 月 10 日发布记录有差异。
用户可见的改动见 [CHANGELOG.md](CHANGELOG.md#unreleased)，使用说明见 [中文 README](README.zh-CN.md)。
以下命令均在含 `Cargo.toml` 的目录运行。交接时保留 `Cargo.lock`，并确认包含
[`src/vector/`](src/vector/)、[`benches/`](benches/) 和 [`tests/fixtures/`](tests/fixtures/)。
两份 EPS 样本都在仓库内。运行 `python3 tests/make_example_figure.py` 只会更新五份 Matplotlib 样本。

### 1.1 本轮验证

| 范围 | 结果 | 边界 |
| --- | --- | --- |
| macOS arm64，Rust 1.100.0 | 默认引擎与 `gpui-fast` 均通过 73/73 单测，Metal 离屏测试各生成 46 张快照、全部断言通过 | 两种引擎的 46 张中 45 张逐字节相同；`keys-1-paste.png` 的 OK 按钮蓝色焦点框只有默认引擎绘制，未定位原因。覆盖五种图像格式、方向键取点、Values 开关、行选中高亮及列宽、窗口缩放。未复测真实桌面和打包产物 |
| Linux x86_64（Ubuntu 20.04），Rust 1.100.0 | 默认引擎与 `gpui-fast` 均通过 73/73 单测，WGPU 离屏测试各生成 46 张快照、全部断言通过 | 两种引擎的 46 张中 45 张逐字节相同；`keys-1-paste.png` 的差异与 macOS 相同（1,620 像素、最大单通道差 97、x 1278–1359、y 378–445）。`format-eps` 由内置 stet 载入（本机 gs 9.50 也可用）；未复测真实桌面和打包产物 |
| 编译与静态检查 | 默认引擎与 `gpui-fast` 在 macOS 和 Linux 上都通过 `cargo check --locked --all-targets` 和 `cargo clippy --locked --all-targets -- -D warnings` | `cargo fmt --check` 的差异见 §4.1 |
| 矢量图加载 | PDF、SVG 六组 BGRA 与旧路径逐字节一致。EPS 两个样本、三档 DPI 均成功，Ghostscript 回退用例通过 | 文末有基准数据和测量口径。EPS 字体与抗锯齿有差异，无法据此推断所有 PS 文件兼容；Linux 本轮由快照和单测验证内置 stet 与 gs 回退，未跑基准 |
| Windows x86_64（Rust 1.100.1） | 默认引擎与 `gpui-fast` 均通过 74/74 单测及 `cargo clippy --all-targets -- -D warnings`；WGPU 与原生 D3D11 离屏测试各生成 46 张快照、全部断言通过（2026-12-19） | 两种引擎 43/46 逐字节相同（`keys-1-paste.png`、`menu-2-about.png`、`menu-2-about-2.png` 有差异）；EPS 由内置 stet 载入；快照仍无文字。Windows 真实桌面与打包未复测 |
| WSL2 / Ubuntu 24.04.2（Rust 1.100.1） | 默认引擎与 `gpui-fast` 各通过 73/73 单测及 `cargo clippy --all-targets -- -D warnings`；WGPU 离屏测试各生成 46 张快照、全部断言通过（2026-12-19） | 两引擎只有 8/46 张逐字节相同；其余 38 张的差异集中在文字渲染（最多 8,993 个像素，最大单通道差 228），原因尚未定位；布局与断言一致，不能当作两引擎的字节基线。本机 gs 10.02.1，EPS 与 Ghostscript 回退单测通过；真实窗口与打包未复测 |

目录重组后复跑了 73 项单测、Metal 离屏测试、Clippy 和两组基准。与重组前的本机输出逐字节对照，
46 张界面快照、6 份 PDF/SVG 原始 BGRA 和 12 张 EPS 对照 PNG 均一致。之后又用
`--features gpui-fast` 跑完同一套单测和 46 张快照：73/73 通过，45 张与默认引擎逐字节相同，
只有 `keys-1-paste.png` 缺少 OK 按钮外的蓝色焦点框（在 1880×1580 帧上差 1,620 个像素、
最大单通道差 97，位置为 x 1278–1359、y 378–445）。Linux（Ubuntu 20.04 / Rust 1.100.0 /
Ghostscript 9.50）于同日按同一套命令复跑默认引擎与 `gpui-fast`：各 73/73 + 46 张快照，
45 张逐字节相同，`keys-1-paste.png` 的差异与 macOS 完全一致；`formats: eps loaded` 由内置
stet 完成，Ghostscript 回退单测通过。2026-12-19 在 Windows 11（Rust 1.100.1）上复跑两种引擎：
各 74/74 单测、46 张快照、全部断言通过；43/46 逐字节相同，差异为 `keys-1-paste.png`、
`menu-2-about.png`、`menu-2-about-2.png`（1,552 / 1,902 / 1,902 个像素，最大单通道差
97 / 48 / 48）。Windows 的 EPS 也由其内置 stet 载入，默认引擎与 `gpui-fast` 的离屏 PNG 仍无
文字；两种引擎的 clippy 与 release 构建均零本项目警告。Windows 基准、真实桌面和打包未复测。
2026-12-19 在 WSL2 / Ubuntu 24.04.2（Rust 1.100.1，12 核）上复跑两种引擎：各 73/73 单测、
46 张快照、全部断言通过，clippy 与 release 构建也零本项目警告。两引擎只有 8/46 张逐字节相同：
其余 38 张的像素差集中在文字区域（最少 1,982、最多 8,993 个像素，最大单通道差 228），布局与
全部断言一致，具体原因尚未定位。本机有 gs 10.02.1，内置 stet 单测与 Ghostscript 回退单测通过，
两个引擎的 `formats: eps loaded` 均成功；WSL 的真实窗口与打包未复测。
基准复核使用以下命令，
其中 EPS 基准需要 PATH 中的 `gs`。两个目录参数用于保存对照文件。

```sh
cargo bench --locked --profile dev --bench vector -- target/vector-comparison
cargo bench --locked --profile dev --bench eps -- target/eps-comparison
```

复现本轮 macOS 测试（使用本地可用的 Metal 设备）。测试时为缩短编译时间，依赖优化和调试信息设置如下。性能基准另用项目默认 dev 配置。

```sh
cargo check --locked --all-targets
cargo check --locked --all-targets --features gpui-fast
cargo clippy --locked --all-targets -- -D warnings
unset G3DATA_VECTOR
G3DATA_SNAPSHOT_DIR="$(mktemp -d)" cargo test --locked \
  --config 'profile.test.package."*".opt-level=0' --config 'profile.test.debug=0'
G3DATA_SNAPSHOT_DIR="$(mktemp -d)" cargo test --locked --features gpui-fast \
  --config 'profile.test.package."*".opt-level=0' --config 'profile.test.debug=0'
```

查看日志中的 `formats: eps loaded`、`values: the table window opened` 和 `resize:`。
不设 `G3DATA_SNAPSHOT_DIR` 时，快照程序会直接退出。若报 `accessing a compatible Metal device`，
先确认当前进程有权限访问 GPU，单元测试可用 `cargo test --locked --lib` 单独运行。
Linux 使用同一组命令；离屏渲染走 WGPU，需要可用的 Vulkan 设备（无硬件时可走 lavapipe），
不需要 Metal。

### 1.2 接手时先看这些代码

| 模块 | 当前实现 | 回归风险 |
| --- | --- | --- |
| [Cargo.toml](Cargo.toml)、[src/lib.rs](src/lib.rs) | GPUI Kit、Base、Component 1.0.0，GPUI 0.3.0，备选 gpui-fast 0.1.23。Windows 默认引擎的离屏测试使用 gpui_renderer_wgpu 0.3.0；`gpui-fast` 使用平台自己的 D3D11HeadlessRenderer | `open_window` 返回异步任务。主窗口需保留任务执行，Values 在创建时读取最新数据，快照在前台执行器等待窗口 |
| [src/window_view.rs](src/window_view.rs)、[src/values_view.rs](src/values_view.rs) | 画布共享 `Rc<Vec<_>>`，Values 用弱引用标识点集，并比较标定、对数开关和排序。鼠标移动先判断是否需要重建表格 | 改点集时使用 `Rc::make_mut` 或替换整个容器。检查增删点、排序、改轴值、连续点 View、关闭主窗口后表格是否同步 |
| [PDF](src/vector/pdf.rs)、[SVG](src/vector/svg.rs)、[src/image_doc.rs](src/image_doc.rs) | hayro 0.9.0、resvg 0.49.0 交出 RGBA，image 0.25.10 复用缓冲区。SVG 先解除预乘，再铺白、缩放、转 BGRA | 高倍重绘后检查标定和取点，半透明红色不能变暗或变蓝 |
| [src/vector/postscript.rs](src/vector/postscript.rs) | stet 0.13.0 解释第一页，禁用主机访问。解释器限时 5 秒、VM 预算 128 MiB，光栅上限单边 16,000 像素、总计 6,400 万像素 | 保留 `keep_partial_pages()` 和 `last_error()` 配对检查。解释器预算不覆盖外部进程和全部光栅内存。失败时先试 Ghostscript，再按 `PS_CONVERTERS` 顺序回退 |

选点高亮由 `src/theme.rs::paint_highlight` 绘制。选中点用透明中心的双圆环替换红方块，半径按屏幕逻辑像素计算。
离屏测试选择第二行，输出 `values-6-selected.png` 和 `selection-detail.png`，检查圆环可见且中心像素保持不变。

### 1.3 建议接手顺序

1. **验证干净检出**。先在没有 Ghostscript 的机器上用默认模式打开 `tests/fixtures/example_figure.eps`，检查坐标轴、文字、误差棒及缩放。装好 Ghostscript 后运行 `cargo test --locked --lib ghostscript_handles_a_job_rejected_by_stet`。该用例在找不到 gs 时提前返回，不能凭绿色结果断言回退已运行。
2. **复测真实桌面和 WSLg**。Linux 自动测试（2026-12-18）以及 Windows、WSL 自动测试（2026-12-19）都已用新依赖通过（Linux/WSL 73/73，Windows 74/74，各 46 张快照、两种引擎；WSL 两引擎快照有大量文字像素差，见 §4.3），但仍需在真实 WM / Windows 桌面 / WSLg 可见窗口下检查截图、文件对话框、字体和剪贴板。再测 `gpui-fast` 的 Values 窗口与异步关闭行为。旧版本的平台风险见 §6。
3. **补充文档样本**。测试复杂 Illustrator EPS、带嵌入字体的 PS、多页 PS、损坏或不完整文档。核对实际曲线和标定点。手动对照时可用 `G3DATA_VECTOR=external cargo run --locked -- tests/fixtures/example_figure.eps`，该变量会跳过全部内置渲染器。
4. **发布前**。复跑 release、打包与真实窗口验证，记录工具链、测试输出和缺失的场景，再按发布流程更新版本号和 Changelog。

### 1.4 历史平台基线（2026-12-10）

以下记录来自 GPUI Kit 0.11、gpui-pre 0.3.14。当时 EPS 依赖外部解释器。

| 平台 | 构建 | 自动测试 | 界面 / 运行 |
| --- | --- | --- | --- |
| macOS | ✅ 零本项目警告 | ✅ **67/67** + 离屏快照 44 张（2026-12-10 复跑） | ✅ `.app` 可启动；PNG/JPEG/PDF/SVG/EPS 正常；颜色正确；Open/Save、剪贴板图片实机确认。⚠️ 未签名 `.app` 从网络下载会被 Gatekeeper 拦（见 P2-9） |
| Linux / X11 | ✅ 零警告（2026-12-10 复跑） | ✅ **67/67** + 离屏快照 44 张（2026-12-10 复跑：Ubuntu 20.04 / Rust 1.100.0 / X11） | ✅ 真实窗口，五种格式正常；菜单为 `Ctrl+…`；X11 剪贴板图片、zenity 回退、ASCII 字体验证通过（2026-12-09） |
| WSL2 / Ubuntu 24.04 | ✅ 零警告 | ✅ **67/67** + 快照 44 张（2026-12-10 复跑，含 EPS） | 🟡 进程可启动并持续运行；**WSLg 显示没挂到非交互会话**（X 屏幕 131072×1），窗口无法肉眼确认，见 §4.3 |
| Windows 11 | ✅ 零警告（2026-12-10 复跑） | ✅ **68/68** + 离屏快照 42 张（2026-12-10 复跑；EPS 跳过，无 Ghostscript；快照**不含文字**，见 P2-7） | ✅ GUI 子系统；PDF/SVG 进程内渲染（不依赖 `%TEMP%`，见 P2-12）；`CF_DIB` 粘贴实机验证；200% 缩放下界面清晰；无框选截图。⚠️ 未签名 `.exe` 被 SmartScreen 拦（见 P2-9） |

- 旧套件中 Windows 多一个系统磁盘工具识别用例。CI 按断言和退出码判断，不固定测试总数。
- Linux Wayland、真实 GNOME/KDE 桌面尚未实测；逐平台待补测项见 §4.3。
- 可选引擎 `gpui-fast`：只是 feature flag，命令与默认引擎相同（`--features gpui-fast`）。
  macOS 2026-12-10：67/67，44 张快照与默认引擎**逐字节相同**；Linux X11 2026-12-09：65/65 + 44，
  About 两帧各差 1 像素（单通道差 1）、其余 42 张逐字节相同；2026-12-06 曾有一次冷跑在全部
  断言通过后退出时 SIGSEGV，之后 6 次及 2026-12-09 的复跑均正常。CI 不覆盖这套引擎；
  当时 Windows / WSL 未测，两者的结果已由 2026-12-19 的复跑补上（见 §4.3）。
- 本机 Linux X11 还验证了 P1-7（X11 剪贴板图片）与 P2-3（ASCII 文案/极简字体）；Wayland、
  截图、F11/滚轮/拖放、原生 portal、高 DPI 仍待真实桌面复测。
- WSL 本轮补测并修掉两处只在最小化系统上暴露的问题：SVG `<text>` 无字形（P2-3 的延伸）与
  Rust 1.96 clippy 的 `needless_range_loop`；Windows 本轮补上了离屏快照的渲染器缺口（P2-7）、
  打包（P2-2）、`convert.exe` 顶替（P2-10）、临时目录依赖（P2-12）。

## 2. 环境准备

### 2.1 通用

- 本轮实测 Rust 1.100.0。hayro 与 stet 的最低版本要求不能代替整套依赖的最低工具链验证。
- 三个平台**不要共用 `target/`**：WSL/Linux 用默认目录，Windows 用
  `CARGO_TARGET_DIR=target-windows`；可选引擎的产物也不要和默认引擎混用同一个目录。
- macOS 只需要 Xcode Command Line Tools：绑定由 `gpui_platform_apple` 的 build script 用
  **cbindgen**（纯 Rust，不调用 libclang）生成，不需要 bindgen，也不需要
  `BINDGEN_EXTRA_CLANG_ARGS` 之类的环境变量。
- 版本、依赖和 feature 以 `Cargo.toml` / `Cargo.lock` 为准，不要手动 pin 旧依赖。

### 2.2 macOS

- Xcode 命令行工具即可；`cargo build -r`，打包用 `./scripts/make-macOS-app.sh`。
- PDF/SVG 在进程内渲染，不需要外部工具；EPS/PS 默认使用 stet，外部回退优先尝试 Ghostscript。
- `File > Capture Screen…` 需要给可执行文件「屏幕录制」权限；完整框选未授权时只能验证错误分支。
- 脚本从 Windows/WSL 拷回会丢可执行位，报 `permission denied` 时 `chmod +x scripts/*.sh`。
- 自动化截图注意 Retina 2x：`screencapture -l<window id>` 的像素坐标要除以 2；同名进程可能
  有两个窗口完全重合，操作前先核对 pid + window id。

- **对外分发要先过 Gatekeeper**（P2-9）：未签名/未公证的 `.app` 带上 `com.apple.quarantine`
  后双击会被拦成「无法验证开发者」；本机编译、`open -n` 启动不会被拦。
- **保存对话框不会补后缀**（P2-13）：用户输入 `data` 就得到 `data`（纯文本），要按扩展名
  决定格式的逻辑必须有默认分支。

### 2.3 Linux / WSL

依赖（以 Debian/Ubuntu 为例；Fedora 对应 `*-devel`）：

```sh
sudo apt install build-essential pkg-config clang libclang-dev \
    libssl-dev libzstd-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
    libx11-xcb-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev \
    libglib2.0-dev libvulkan1 mesa-vulkan-drivers
```

- **glibc 基线 = 构建机的 glibc**：二进制链接的是编译时的 libc，所以在 22.04（2.35）/24.04（2.39）
  上编出来的产物在 Ubuntu 20.04（2.31）上会因 `GLIBC_2.35 not found` 直接起不来。CI 的 Linux
  job 因此跑在 `buildpack-deps:focal`（Ubuntu 20.04，glibc 2.31）容器里，产物最低要求 2.31；
  本地/其它 CI 想在更老的系统上跑，就要在相应的容器或旧发行版里编，交叉编译解决不了这个。
  **不要把 `.github/workflows/build.yml` 的 Linux 容器从 `buildpack-deps:focal` 换成更新的
  Ubuntu 版本**：本机是 Ubuntu 20.04（glibc 2.31），GitHub 在 22.04/24.04 上编出的产物下载到
  本机会报 `GLIBC_2.35 not found` / `GLIBC_2.39 not found`，直接无法运行。
- 默认 PDF、SVG、PS/EPS 均为内置渲染。需要复测外部回退或运行 EPS 对比基准时再安装 `ghostscript`。
- **PDF/SVG 不写临时文件**（P2-12）：内置渲染输出到内存，所以在 `/tmp` 只读的容器里也能用。
  外部转换器（`gs` / `pdftocairo`）仍要写 `/tmp`，那类环境只能靠内置渲染。
- **文件对话框没有类型过滤**（P2-13）：portal 分支（ashpd 支持 `FileFilter` 但 gpui 没传）和
  zenity/kdialog 分支都没有过滤；保存不自动补后缀，靠 `model::encode_export` 按扩展名兜底。
  只有 `src/file_dialog.rs` 这条 zenity/kdialog 分支能加 `--file-filter`。
- **SVG 文字要有一款「通用族」字体**。`fontdb` 的 `sans-serif`/`serif`/`monospace` 默认是三个
  字符串常量，系统里没有同名族时整段 `<text>` 会被静默丢弃（WSL 只有 DejaVu + Liberation，
  没有 Arial/Helvetica，原实现因此渲染出空图）。`src/vector/svg.rs` 的 `bind_generic_families()` 现在把
  三个通用族绑定到实际装有的字体，并把 `Options::font_family` 设成选中的族。
- 文件对话框优先走 `xdg-desktop-portal`。没有 `XDG_CURRENT_DESKTOP` 的 SSH/X 转发会话里
  portal backend 常连不上显示，`file_dialog` 会直接使用已安装的 `zenity` / `kdialog`。
  桌面会话里，portal 明确报错时才自动回退。`G3DATA_FILE_DIALOG=portal|fallback`
  可强制选择。
- 某些终端/SSH 会话导出空的 `DBUS_SESSION_BUS_ADDRESS`；zbus 会把它解析成非法地址并报
  `address error: invalid address`。启动时 `repair_dbus_session_address()` 会清掉空值，让 zbus
  回退到 `$XDG_RUNTIME_DIR/bus`。
- WSLg：程序在启动前删除 `WAYLAND_DISPLAY` 改走 X11，绕开 WSLg Weston 的
  `xdg_wm_base` 版本问题。强制后端用 `G3DATA_DISPLAY=wayland` / `G3DATA_DISPLAY=x11`。
  本轮在 gpui-pre 0.3.14 上 `G3DATA_DISPLAY=wayland` 也能启动并持续运行 10 s 不 panic，
  老的 `xdg_wm_base` 崩溃没有复现；但没有可见窗口可确认，见下一条。
- 从非交互会话（CI、服务方式调起的 `wsl.exe`）运行，X 服务器若报
  `your 131072x1 screen size is bogus`，是 WSLg 桌面没挂到该会话，不是程序问题。
  **本轮实测确认**：这类会话里 X socket 可连、`msrdc` 在跑，程序保持存活 76 线程，
  但窗口不会出现在 Windows 桌面上；用 `zenity` 做对照同样看不到窗口（日志只有
  `libEGL warning: DRI3 error` / `MESA: error: ZINK: failed to choose pdev`）。
  验证界面请用离屏快照（`G3DATA_SNAPSHOT_DIR`），或在真实桌面的终端里启动。
- 框选截图按顺序探测：`gnome-screenshot` → `spectacle` → `flameshot` → `grim` + `slurp`
  → `scrot` → `maim`。参数差异：`spectacle -r -b -n -o <file>`、`flameshot gui -r -s`、
  `grim` 需要先跑 `slurp` 取 geometry。工具与协议/版本强相关（见 §3）。

### 2.4 Windows

- **Rust stable**（本轮 macOS 用 1.100.0）；VS Build Tools 2022「使用 C++ 的桌面开发」+ Windows SDK。`cl.exe` /
  `link.exe` 不必在 PATH，rustc 通过 vswhere 查找。
- **`rc.exe`**：两处需要资源编译器 —— `gpui` 默认 feature `windows-manifest` 把
  `gpui.manifest.xml` 编进 `gpui.lib`，本仓库的 `build.rs` 把 `.ico` 和版本信息编进可执行文件。
  两者都通过 `embed-resource` 调 `rc.exe`，SDK 在就自动找到，不在 PATH 也可以。
- **不要再自己嵌入 manifest**。`gpui` 的清单已经包含 asInvoker、Common-Controls 6、
  `PerMonitorV2` DPI 感知、Windows 10 `supportedOS` 和 SegmentHeap；再嵌一个同名（name 1）
  清单会链接失败：`CVTRES: fatal error CVT1100: duplicate resource ... type MANIFEST, name 1`。
  要改这些设置只能改上游，或者用 `windows-manifest` feature 关掉后自己提供。
- **不需要 `fxc.exe` / `GPUI_FXC_PATH`**：构建只嵌入 Windows manifest，着色器在运行时
  编译，依赖树里没有 fxc 步骤。
- 独立 target 目录：

  ```powershell
  $env:CARGO_TARGET_DIR = "target-windows"
  cargo build -r     # 产物 target-windows\release\g3data-rs.exe
  ```

- 不需要 Linux 那批图形库；Windows 后端依赖系统与 SDK。
- **release 是 GUI 子系统**，双击不弹控制台；代价是终端里 `--help` 看不到输出，需要时用
  `cargo run -r -- --help` 或 debug 版。
- `Win+Shift+S` 截图发布的是 `CF_DIB`，GPUI 自带的剪贴板读取只认 PNG/GIF/JFIF/SVG；
  `src/clipboard_image.rs` 负责把 DIB 转 PNG。框选截图本身未实现，菜单项置灰、快捷键不绑定。
  本轮实机验证：PowerShell `Clipboard.SetImage()` 放一张位图后 `Ctrl+Shift+V`，窗口标题从
  `g3data-rs - no file` 变成 `Pasted image - g3data-rs`，图正常显示。
- EPS/PS 的 Ghostscript 在 Windows 上名为 `gswin64c.exe` / `gswin32c.exe`；`vector` 的查找
  同时接受这两个名字和 `gs.exe`。即使没有 Ghostscript，也应验证内置 EPS 渲染。
- **`cargo test --test snapshot` 在 Windows 默认引擎需要 `gpui_renderer_wgpu`**（`Cargo.toml` 的
  Windows dev-dependency）：GPUI 默认平台的 `current_headless_renderer()` 在 Windows 返回
  `Ok(None)`，缺了它会 panic `no HeadlessRenderer configured`。`gpui-fast` 不要走这个 WGPU
  分支：它的 `current_headless_renderer()` 返回原生 `D3D11HeadlessRenderer`，把一个引擎的
  renderer 强转成另一个引擎的 `PlatformHeadlessRenderer` 会编译失败。两种引擎的 Windows
  离屏渲染都**只画布局不画文字**（P2-7），看字形要用真实窗口。
- 打包：`.\scripts\make-windows-app.cmd`（推荐）或 `.\scripts\make-windows-app.ps1`
  （`-NoBuild` / `-NoZip` / `-Features gpui-fast` / `-Offline`），产出
  `dist\g3data-rs-<version>-windows-<arch>\` 与同名 `.zip`。脚本会自检 `Windows GUI` 子系统与
  `VERSIONINFO`，但**不签名**。
- **`.ps1` 在默认策略下跑不起来**：Windows 客户端默认执行策略是 `Restricted`，加载前就拒绝
  所有 `.ps1`（与 MOTW 无关），报「因为在此系统上禁止运行脚本」。`.cmd` 包装器用
  `-ExecutionPolicy Bypass` 只放行那一个子进程，所以两条路都行：
  `powershell -ExecutionPolicy Bypass -File .\scripts\make-windows-app.ps1`，或
  `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`（只放开本地脚本，不需要管理员）。
  若 `Get-ExecutionPolicy -List` 里 `MachinePolicy` 非 `Undefined`（域策略强制），命令行参数
  会被覆盖，只能找管理员。
- **下载来的 `.exe` 会被 SmartScreen 拦**（P2-9）：这是签名/信誉问题，不是程序坏了。自己
  编译的副本没有 Mark-of-the-Web，双击不弹；从浏览器/IM/网盘拿到解压后会弹。
- **原生文件对话框没有类型过滤、也不补后缀**（P2-13）：保存时用户写 `data` 就会得到
  `data`（纯文本格式），写 `data.csv` 才是 CSV。不要假设对话框会帮忙补 `.csv`。
- **`%TEMP%` 不可写时也要能干活**（P2-12）：内置 PDF/SVG 渲染已经不写临时文件；如果你改了
  `src/vector/` 里的渲染代码，注意别再往 `std::env::temp_dir()` 写东西。

## 3. 仍需关注的问题

| # | 问题 | 位置 | 影响 / 检查方向 |
| --- | --- | --- | --- |
| P1-2 | Linux 截图工具链与协议/版本强耦合 | `src/screenshot.rs` | 找不到工具、参数不兼容、Snap/Flatpak 私有 `/tmp`。检查 `which gnome-screenshot spectacle flameshot grim slurp scrot maim` + `$XDG_SESSION_TYPE`；Wayland 下 `scrot`/`maim` 只能截 X11，`grim` 只能截 Wayland；`is_incompatible_flag_error()` 只认少量英文关键字 |
| P1-3 | Linux 截图后窗口可能不回前台 | `src/window_view.rs` `do_capture_screen` | 目前截图前最小化、结束后 `activate_window()`；Wayland 下 compositor 可能拒绝激活。检查 X11/Wayland 各一次，必要时改为不最小化或等待激活 token |
| P1-4 | macOS 快速拖拽缩放后偶尔丢失原生标题栏 | `gpui_platform_macos` live resize；应用侧 `repair_native_titlebar()` | 已加缓解：窗口重新激活或拖拽停止 300ms 后重设标题栏可见性，全屏切换 600ms 防抖。上游没有 getter 可查询隐藏状态，无法彻底修复；回归时快速拖拽窗口边缘后检查红绿灯与标题 |
| P1-5 | macOS 拖动窗口边缘实时缩放时内容短暂被拉伸 | `gpui_platform_macos` live resize 合成 | 默认 gpui 与 `gpui-fast` 都复现，确认是 macOS 合成层行为；应用布局正常（`resize_stability` 通过）。后续只能走 macOS 图层补丁或上报上游，应用侧不要再加布局绕过 |
| P1-7 | Linux 剪贴板图片：X11 已验证，Wayland 未测 | `src/window_view.rs` | X11 上用临时 `image/png` clipboard owner 验证：`Ctrl+Shift+V` 读图并载入为 `Pasted image`；Wayland 仍需用 `wl-copy` 复测 |
| P2-2 | ✅ Windows 打包已补齐（2026-12-01） | `build.rs`、`scripts/make-windows-app.ps1` | `.exe` 已内嵌 `.ico`（7 个 `RT_ICON` + 1 个 `RT_GROUP_ICON`）与 `VERSIONINFO`（`0.3.2`、ProductName、GPL-2.0-or-later），清单来自 `gpui`；脚本产出 `dist\g3data-rs-<ver>-windows-<arch>\` 与 `.zip`（约 14 MB），并自检子系统为 `Windows GUI` |
| P2-3 | 极简字体环境 | 界面文案 + `src/vector/svg.rs` | 可见文案已改为 ASCII（`X1` / `log10` / `>`, 不再依赖 U+2080/U+25B8）；用缺少这些字形的字体族验证无方块。**已修**：SVG `<text>` 的通用族（`sans-serif` 等）现在绑定到系统实有字体，WSL（只有 DejaVu/Liberation）也能画出刻度文字。**上游限制仍在**：系统若完全没有 GPUI fallback 列表中的字体（如只有 Liberation Sans），GPUI 仍会在启动时 panic |
| P2-4 | Windows 路径/编码 | `src/vector/external.rs` `resolve_arg` / `temp_path` | 中文用户名、带空格路径、`-sOutputFile=` 拼接未实测（本轮用户名为 ASCII）；`{in}`/`{out}` 整参数走 `OsString`，但 `-sOutputFile={out}` 这类模板会经 `to_string_lossy`（临时路径为 ASCII，源路径仍是整参数），不要新增字符串拼接 |
| P2-5 | 高 DPI | `src/window_view.rs` 的 `zoom * screen_scale` | Windows 125%/150% 与 Linux 分数缩放下，矢量重渲染时机和标记/准星对齐需确认。本轮在 200%（`AppliedDPI=192`）实机确认窗口与文字清晰、无位图拉伸（P2-2 的清单声明 `PerMonitorV2`）；125%/150% 与拖动跨屏仍未测 |
| P2-6 | F11 / Ctrl+滚轮 / 拖放 | 各平台后端 | Wayland 全屏依赖 compositor；修饰键映射、拖放 URI、Ctrl+滚轮缩放各平台各测一次 |
| P2-7 | Windows 离屏快照只有布局、没有文字 | `tests/snapshot.rs`、`Cargo.toml` | 默认引擎的 `gpui_platform::current_headless_renderer()` 在 Windows 返回 `Ok(None)`（只有 macOS Metal / Linux WGPU），原来直接 panic。`tests/snapshot.rs` 现在只在 Windows 且未启用 `gpui-fast` 时自建 `gpui_wgpu::WgpuHeadlessRenderer`；`gpui-fast` 的 `current_headless_renderer()` 返回原生 `D3D11HeadlessRenderer`，两套 renderer 属于不同引擎的 GPUI，**不能强转为对方的 `PlatformHeadlessRenderer`**。2026-12-19 两种引擎各 46 张、断言全部通过，但**PNG 里都没有字形**：Windows 的文本系统走 DirectWrite，离屏输出不上传字形（macOS/Linux 用 cosmic-text，正常）。判界面文字仍以真实窗口为准；不要拿 Windows 快照当文字回归基线 |
| P2-8 | WSLg 非交互会话看不到窗口 | `src/lib.rs` `select_display_backend` | 从 `wsl.exe` 直接调起的会话里 X 屏幕是 `131072×1`，程序能启动并持续运行但窗口不出现在 Windows 桌面；`zenity` 对照同样看不到，属会话显示未挂载。要肉眼验证请用真实桌面终端启动，或用离屏快照 |
| P2-9 | 未签名构建被系统拦截（Windows SmartScreen / macOS Gatekeeper） | 分发方式，不是代码 | **不是 bug**，是发布者身份 + 信誉门禁。Windows：`.exe` 没有 Authenticode 签名且带 Mark-of-the-Web（浏览器下载、解压下载的 zip、IM/邮件传输、网络盘拷贝）就弹「Microsoft Defender SmartScreen 阻止了无法识别的应用启动」；本机 `cargo` 直接产出的 exe 没有 MOTW，双击不会弹。解除：`Unblock-File .\g3data-rs.exe`、右键属性→解除锁定，或「更多信息→仍要运行」。macOS：未签名/未公证的 `.app` 带 `com.apple.quarantine` 时提示「无法验证开发者」，`xattr -d -r com.apple.quarantine g3data-rs.app` 或右键→打开。根治只有签名（Windows OV/EV 证书 + `signtool`；macOS Developer ID + `codesign`/`notarytool`）。内嵌 `.ico`/`VERSIONINFO`（P2-2）**不影响**这个判断 |
| P2-10 | ✅ Windows 上 `convert` 被系统磁盘工具顶替（2026-12-01） | `src/vector/external.rs` `find_program` / `render` | `%SystemRoot%\System32\convert.exe` 是 FAT→NTFS 转换工具，与 ImageMagick 6 的 `convert` 同名且永远在 `PATH` 上。原实现有两处都会命中它：`find_program` 先返回该路径；即使没找到，`Command::new(name)` 的兜底又让 OS 按 `PATH` 解析一次。结果 EPS 报 “this EPS document could not be rendered. The file may be damaged…”，把“没装 Ghostscript”伪装成“文件损坏”。已改为：跳过 `%SystemRoot%`/`System32`/`SysWOW64` 下的同名程序；查找失败直接 `continue`，不再回退；错误文案先给内置渲染器原因，Windows 上没有任何转换器时追加 `winget install ArtifexSoftware.GhostScript` |
| P2-11 | 内置渲染器不支持的文件可能需要外部工具 | `src/vector/mod.rs`、`src/vector/postscript.rs` | PDF 默认 hayro，EPS/PS 默认 stet。Windows 上先看内置错误，再确认是否能找到 `gswin64c.exe`。外部工具也可能无法处理损坏或加密的文件。 |
| P2-12 | ✅ 内置渲染器依赖可写 `%TEMP%`（2026-12-01） | `src/vector/mod.rs`、`src/image_doc.rs` | 内置 PDF/SVG 渲染原本把 PNG `save_png` 到 `std::env::temp_dir()`，再让解码器按路径读。在不能写 `%TEMP%` 的进程里（受限令牌、只读配置、低完整性进程写用户 Temp）PDF/SVG 全部失败，报 `the rendered page could not be written: 拒绝访问。(os error 5)`，而 PNG/JPG 正常——极易被误判成渲染器不支持该文件。现在内置渲染器直接把 RGBA 像素交给 `image_doc::load`，完全不碰临时目录；只有外部转换器（gs / pdftocairo 等）仍需要临时文件，成功后会解码并删除。回归：`the_in_process_renderers_write_no_temporary_file`，以及把 `TEMP` 指向 `C:\no-such-temp-dir` / `C:\Windows\System32` 后仍能打开 PDF/SVG |
| P2-13 | 原生文件对话框不支持后缀过滤（**决定不改**，2026-12-01） | `gpui-kit 0.11` / `gpui-pre 0.3.14`；`src/window_view.rs`、`src/values_view.rs` | `PathPromptOptions` 只有 `files` / `directories` / `multiple` / `prompt`，`prompt_for_new_path(directory, suggested_name)` 只能给「建议文件名」，**没有 extensions/filters 参数**；三个后端也都没传：macOS 不设 `allowedContentTypes`，Windows 打开框不设 `SetFileTypes`、保存框硬编码 `All files (*.*)` 且不设 `SetDefaultExtension`，Linux 的 ashpd 请求不带 `.filter(...)`。后果：打开框能看到任意文件；保存框不会自动补后缀，用户删掉后缀也拦不住。**必须靠应用层兜底**：`model::encode_export` 按扩展名选格式（`.csv` / `.npy` / 其它纯文本），打开侧由 `image_doc` 校验并给出可读错误。想真正过滤只有三条路：Linux 自己弹 zenity/kdialog 时加 `--file-filter=…`；`[patch.crates-io]` fork gpui-pre 三个后端（各 10–20 行）；或换 `rfd`（注意主线程/COM 初始化与阻塞 UI） |

**日常最容易被绊到的几点（速查）**

1. **失败信息先看后半句**：矢量文档的错误现在会先说内置渲染器的原因，再看「装什么」。看到
   `os error 5` / `拒绝访问` 是写文件被拒（P2-12），不是文件损坏。
2. **Windows 上 `convert` 不是 ImageMagick**（P2-10）：排查「EPS 说文件损坏」先跑
   `Get-Command convert`。
3. **EPS/PS 默认使用 stet**（P2-11）。需额外验证回退时可用 `winget install ArtifexSoftware.GhostScript`，
   然后确认程序能找到 `gswin64c.exe`。
4. **未签名产物必被拦**（P2-9）：SmartScreen / Gatekeeper，解除是 `Unblock-File` /
   `xattr -d com.apple.quarantine`；双击本机 `cargo` 产物不会拦，说明拦的是下载来的副本。
5. **原生对话框没有类型过滤、也不补后缀**（P2-13）：任何「按扩展名决定格式」的逻辑都要能在
   用户输入 `data` 时补默认后缀，并在打开侧做校验。
6. **测试总数按平台不同**。2026-12-18 macOS 与 Linux 均为 73 项；2026-12-19 Windows 为
   74 项（含额外的 Windows 专属用例）；WSL 的 67 项还是旧套件的结果，尚未用新依赖复测。
7. **快照测试前置条件**：`G3DATA_SNAPSHOT_DIR` 必设；Linux 需要 Vulkan（WSL 用 lavapipe）；
   Windows 快照**不含文字**（P2-7）；系统剪贴板里不能有图片（`keys-*` 场景会跳过）。
8. **clippy 结果随工具链变**：Rust 1.96 报过 `needless_range_loop`、1.100 报过
   `manual_find`。升级工具链后要重跑 `cargo clippy -r --all-targets`，不要以为以前零警告就一直是零。
9. **未激活的 App 收不到键盘事件**：macOS 只把按键发给激活的 App。鼠标停在 g3data 窗口上、
   但标题栏是灰的（别的 App 激活）时，方向键根本到不了程序，准星不会出现；这时指针消失是
   系统/当前 App 的行为（多见于辅助功能「打字时隐藏指针」），不是本程序。测准星功能要先点一下
   窗口让它激活。
10. **打包脚本是 `.ps1`，默认策略不让跑**：`Get-ExecutionPolicy` 为 `Restricted` 时报
    「因为在此系统上禁止运行脚本」，用 `.\scripts\make-windows-app.cmd`（内部走
    `-ExecutionPolicy Bypass -File`）或 `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`。
    与文件是否来自网络无关；`MachinePolicy` 非 `Undefined` 时命令行参数会被域策略覆盖。
11. **`.cmd` 必须 CRLF + 纯 ASCII**：仓库里其它文件是 LF/UTF-8，但 `.cmd` 交给 `cmd.exe` 解析，
    LF 换行和中文注释会让它把 `rem` 注释的碎片当命令执行（实测报
    `'---' is not recognized`）。改这个文件时保持 UTF-8 无 BOM、CRLF、ASCII 正文。

平台能力差异：

- Windows 没有框选截图，`File > Capture Screen…` 置灰、快捷键不绑定；用 `Win+Shift+S` 截图后
  `Ctrl+Shift+V` 粘贴。
- Linux 的 Capture Screen 始终可用；没装任何工具时会提示安装或改用系统截图 + 粘贴。
- 菜单/输入框的快捷键：macOS 用 `Cmd`，Linux/Windows 用 `Ctrl`；不要再给 `Cmd` 在非 macOS
  绑定，否则会占用 Win+Q / Win+O / Win+Shift+S 等系统键。
- 文件对话框：macOS/Windows 走系统面板（无过滤，见 P2-13）；Linux 有 `zenity`/`kdialog` 回退，
  只有这条分支能加 `--file-filter`。

## 4. 回归检查清单

### 4.1 自动检查

```sh
cargo build -r                 # 零本项目警告
cargo test --locked -r --lib   # 按当前平台编译的用例执行
cargo clippy -r --all-targets  # 目标零警告（2026-12-18 macOS/Linux、2026-12-19 Windows 两种引擎均为零）

# 方向键准星 + 五种格式 + 菜单/对话框/Values/resize 断言；不设目录时该测试自动跳过
G3DATA_SNAPSHOT_DIR=/tmp/g3shots cargo test -r --test snapshot

# 可选引擎：单元测试与同一套快照
cargo test -r --features gpui-fast --lib
G3DATA_SNAPSHOT_DIR=/tmp/g3shots-fast cargo test -r --features gpui-fast --test snapshot
```

- 2026-12-09 的 Linux 复跑在 `src/window_view.rs` 报过 1 个 `needless_range_loop`（四个角点的
  `for index in 0..4`，`eeeab8e` 引入）；该循环已改成直接遍历标记，2026-12-10 与 2026-12-18 的
  macOS/Linux 复跑均零警告（2026-12-18 同时检查默认与 `gpui-fast`）；2026-12-19 Windows 的
  默认引擎与 `gpui-fast` 也都通过 `cargo clippy --all-targets -- -D warnings`，release 构建零本项目
  警告。升级工具链后仍要重跑 clippy。
- 快照测试必须 `harness = false` 在平台主线程运行；Linux 用 WGPU 离屏渲染，macOS 用 Metal，
  默认引擎在 Windows 由 `tests/snapshot.rs` 自己建 `WgpuHeadlessRenderer`，`gpui-fast` 用
  GPUI Fast 平台提供的原生 `D3D11HeadlessRenderer`（P2-7）。
- **CI 已落地**：`.github/workflows/build.yml` 在三个目标上跑「构建 + 单测 + clippy
  （`-D warnings`）」—— Linux x86-64（`runs-on: ubuntu-latest`，实际在 `buildpack-deps:focal`
  容器里构建，Ubuntu 20.04 / glibc 2.31）、Windows x86-64（`windows-latest`）、
  macOS（`macos-latest`，架构由 `uname -m` 运行时探测）。**不要把 workflow 的 Linux 容器提高到
  更新的 Ubuntu 版本**（例如 `ubuntu-22.04` 或更新的 `buildpack-deps` 镜像）：这台本机是
  Ubuntu 20.04（glibc 2.31），GitHub 用更高 glibc 编出的文件会因 `GLIBC_2.35 not found` 在本地
  跑不起来，必须保持 `buildpack-deps:focal`。**不要写死编号的 macOS 镜像**：
  `macos-14` 退役后 job 直接报 `The configuration 'macos-14-arm64-us-default' is not
  supported`，整个 workflow 红掉。**离屏快照只在本地跑，CI 一律跳过**：托管
  runner 没有可靠的 GPU/软件适配器，Windows 快照本身也没有文字（P2-7），硬留在 CI 里只会让
  构建随机变红，所以 CI 里不会产生快照 PNG。每个平台随后用对应脚本打包（Linux
  二进制 tar.gz + `AppImage.tar.gz`、Windows 免安装 zip、macOS `.app` zip）并作为 artifact 上传；
  推 `v*` tag 会
  建 release 并附上这四个包。CI 用 stable 工具链（本地验证过 1.96 / 1.100）。
- **跑快照前清空剪贴板**：`keys-*` 场景用「粘贴空剪贴板会弹提示」来证明快捷键到了 action，
  而离屏平台读的是**真实系统剪贴板**，里面已有一张图时粘贴会成功、断言失败（2026-12-01 在
  Windows 上踩过：手动粘贴测试留下的图）。现在检测到剪贴板里有图会打印 `keys: skipped` 并跳过，
  但想验证这条断言就得先清空（Windows：`[Windows.Forms.Clipboard]::Clear()`）。
- EPS 快照不再探测 gs。只有专门的 Ghostscript 回退单测在缺少外部工具时提前返回。
- 在 macOS/Linux 上 `cargo tree -i clipboard-win` 必须为空，Windows 专属依赖不能漏进其他构建。
- 对比内置渲染与外部工具：`G3DATA_VECTOR=external` 强制走 poppler/rsvg/gs。
- 目录整理后，用 `rustfmt --edition 2021 --check src/vector/mod.rs benches/*.rs` 单独检查新模块和基准程序。
  全仓 `cargo fmt --check` 仍涉及 `src/clipboard_image.rs`、`src/screenshot.rs`、`src/window_view.rs`。
  本轮交接保留原有代码格式。
- 本机 `~/.cargo/config` 是老式文件名，cargo 1.96 每次都会打印
  ``warning: `/home/<user>/.cargo/config` is deprecated in favor of `config.toml` ``；那是环境提示，
  不是本项目警告，改名 `config.toml` 即可消失。

Windows（PowerShell；离线环境加 `--offline`，依赖先 `cargo fetch` 一次）：

```powershell
$env:CARGO_TARGET_DIR = "target-windows"
cargo build -r
cargo test -r --lib
cargo clippy -r --all-targets

$env:G3DATA_SNAPSHOT_DIR = "$env:TEMP\g3shots"
cargo test -r --test snapshot            # 断言全过；PNG 无文字，见 P2-7
```

- Windows 上 `cargo build`/`clippy` 会跑 `build.rs`，需要 `rc.exe`（VS Build Tools 或 SDK 自带，
  不必在 PATH）。打包时用同一个脚本自检子系统与版本资源：`.\scripts\make-windows-app.ps1`。
- 2026-12-19 在 Windows 11 / Rust 1.100.1 上复跑：单测 **74/74**（默认引擎与 `gpui-fast` 各一次），
  `cargo clippy --locked --offline --all-targets -- -D warnings` 与两种引擎的 release 构建均零本项目
  警告；两种引擎的离屏快照各 **46 张**、全部断言通过。`gpui-fast` 的 46 张中 43 张与默认引擎逐
  字节相同，差异为 `keys-1-paste.png`、`menu-2-about.png`、`menu-2-about-2.png`
  （1,552 / 1,902 / 1,902 个像素，最大单通道差 97 / 48 / 48）。`formats: eps loaded` 由内置
  stet 完成，系统没有 Ghostscript；两种引擎的 Windows 快照仍无文字（P2-7）。真实桌面、打包和
  `gpui-fast` 的真实窗口本轮未测。历史：2026-12-10 默认引擎 68/68 + 42 张（EPS 跳过）。
- 2026-12-19 在 WSL2 / Ubuntu 24.04.2 / Rust 1.100.1 上复跑：默认引擎与 `gpui-fast` 各
  **73/73** 单测、**46 张**离屏快照，全部断言通过；两种引擎的 clippy 与 release 构建均零本项目
  警告。五种格式全部 `loaded`，本机 `/usr/bin/gs` 10.02.1；内置 stet 的 EPS 单测与 Ghostscript
  回退单测都通过。两引擎只有 **8/46** 张逐字节相同，其余 38 张的像素差集中在文字区域（最少
  1,982、最多 8,993 个像素，最大单通道差 228），布局与断言一致，原因尚未定位；不能把 WSL
  两引擎快照当作字节基线。WSL 真实窗口未在新依赖下复测。历史：2026-12-10 旧套件 67/67 + 44 张。
- `cargo build -r` 要求零本项目警告；Windows、WSL（2026-12-19，两种引擎）与 macOS/Linux
  （2026-12-18）均为 0。

### 4.2 容易回退的跨平台修复

本轮新增检查包括 `values_key_tracks_edits_with_and_without_a_live_canvas`（点集变更）、
`svg_composites_translucent_color_once_before_bgra_conversion`（透明度与通道顺序）、
`ps_uses_only_the_first_page`（页选择）和 `errors_and_empty_jobs_allow_fallback`（错误与半成品）。
另有 Matplotlib EPS 偏移裁剪和 Ghostscript 实际回退测试，见 `src/vector/postscript.rs`、`src/vector/external.rs`。

2026-12-18 在 macOS 与 Linux X11 上复跑默认引擎与 `gpui-fast`：每个平台均为 73/73 单测、
46 张快照、全部断言通过；两种引擎在各自平台上 45/46 逐字节相同（仅 `keys-1-paste.png` 的
OK 按钮焦点框，1,620 像素、最大单通道差 97）。Linux 的 `format-eps` 由内置 stet 成功载入。
2026-12-19 在 Windows 11（Rust 1.100.1）上复跑默认引擎与 `gpui-fast`：各 74/74 单测、46 张
快照、全部断言通过；两引擎 43/46 逐字节相同（`keys-1-paste.png` 与两个 About 对话框帧有差异，
像素数与差值见 §4.3）。Windows 的 `format-eps` 也由内置 stet 载入。Windows 的 `gpui-fast`
快照使用 GPUI Fast 原生 `D3D11HeadlessRenderer`；`gpui_wgpu::WgpuHeadlessRenderer` 只属于
Windows 默认引擎，不能转成另一引擎的 trait。改 `tests/snapshot.rs::headless_renderer` 时要保留
这两个分支。
2026-12-19 在 WSL2 / Ubuntu 24.04.2（Rust 1.100.1）上复跑默认引擎与 `gpui-fast`：各 73/73
单测、46 张快照、全部断言通过；clippy 与 release 构建零本项目警告。两引擎只有 8/46 张逐字节
相同，其余 38 张的像素差集中在文字区域（最大单通道差 228），与 Linux X11 的 45/46 相同不同；
布局与断言一致，原因尚未定位。本机 gs 10.02.1，内置 stet 单测与 Ghostscript 回退单测通过。
2026-12-10 在 macOS 上通过 67 项单元测试（44 张快照，默认与 `gpui-fast` 两种引擎）；同一天
在 Linux X11 复跑默认引擎：67/67、44 张快照、全部断言通过。2026-12-09
在 Linux X11（Ubuntu 20.04 / Rust 1.100.0 / Ghostscript 9.50 / X11）复跑了默认与 `gpui-fast`
两种引擎：均 65/65、44 张快照、全部断言通过
（`gpui-fast` 只有 About 两帧各差 1 像素/1 个通道）。标定与后台加载改动后的默认引擎离屏测试
生成了 44 张快照，覆盖五种输入格式。当天后续的焦点、等宽字体和清除数据点改动已通过单元测试，
仍需按下表在真实桌面复测。§4.3 的既有平台结果保留各自的测试日期。

| 近期改动 | 跨平台复测 |
| --- | --- |
| 开图与关闭的时序 | 在 macOS、Windows、Linux X11/Wayland 分别用命令行、Open 和拖放打开 PNG、PDF/SVG。装有 Ghostscript 时加测 EPS。加载较大的文件时检查窗口仍能响应，随后在同一空窗口连续打开两张图，或在加载完成前关闭窗口，确认较早的结果不会覆盖新图。Windows 加测带空格、中文字符的路径。 |
| 斜交轴与矢量重渲染 | 在旋转 90° 或斜交的图表上标定并取点，确认读数有效。在标定未完成时放大矢量图，确认尚未放置的标定点仍可正常选择。完成标定后，比较放大重渲染前后的导出值。Retina、Windows 125%/150% 和 Wayland 分数缩放下检查标记与图像对齐。 |
| 标定焦点与清除数据点 | 先输入 X1，再通过按钮和 `Alt+2` 分别选择 X2，确认 X1 插入符立即消失，放点后 X2 数值框得到焦点。在 Linux 桌面确认窗口管理器未拦截快捷键。打开 Values 后点 Remove all points，确认表格更新、四个标定点和刻度仍在，并能直接继续取点。 |
| Values 等宽字体 | 在 macOS、Linux 和 Windows 的真实窗口分别查看 Scientific / General 格式，确认主题等宽字体可用、数字右对齐且窄窗口仍可阅读。Linux 加测字体较少的环境。Windows 离屏快照缺少 DirectWrite 字形，字体效果需在真实窗口确认。 |
| Linux portal 回退 | 在 X11/Wayland 桌面分别测试 Open、主窗口 Save As 和 Values Save As。正常面板停留超过 10 秒应保持单一对话框，取消后应安静返回。portal 明确报错时检查是否回退到已安装的辅助对话框，卡住时用 `G3DATA_FILE_DIALOG=fallback` 启动并验证。 |

| 检查点 | 怎么查 |
| --- | --- |
| PDF/SVG 进程内渲染，无外部工具 | 最小 `PATH` 下打开 `tests/fixtures/example_figure.pdf` / `.svg`；或 `PATH=/usr/bin:/bin`；`G3DATA_VECTOR=external` 可对比外部工具；单测 `a_pdf_renders_without_an_external_converter`、`an_svg_renders_finer_at_a_higher_density` |
| SVG `<text>` 使用系统字体 | 单测 `svg_text_is_drawn_with_system_fonts`；打开带刻度文字的 SVG，字形不能为空。该单测在只有 DejaVu/Liberation 的 WSL 上是硬门槛：`bind_generic_families()` 一旦失效就会失败 |
| 图片通道为 BGRA | 单测检查红像素以 `00 00 ff` 到达渲染器；实机 PDF/SVG 的红绿蓝不能互换 |
| 文件对话框失败不再静默 | 无 portal 的环境点 Open / Save As（含 Values 窗），必须弹错误；用户取消时静默。代码在 `window_view.rs` `do_open` / `do_save_as` 与 `values_view.rs` `do_save_as` |
| 原生对话框不设超时 | 各平台打开 Open/Save 后**停留 10 s 再选文件**，必须正常返回。Linux 上也应只显示一个对话框 |
| 空 `DBUS_SESSION_BUS_ADDRESS` | 单测 `a_blank_dbus_session_address_is_treated_as_unset`；在 `DBUS_SESSION_BUS_ADDRESS=` 的终端里启动，Open 应正常打开对话框而不是地址错误 |
| 无桌面会话的 Open / Save | `XDG_CURRENT_DESKTOP` 未设置时按 `Ctrl+O` 直接弹 zenity/kdialog；本机已在 Xephyr 下用 zenity 选中文件并成功载入。portal 卡住时用 `G3DATA_FILE_DIALOG=fallback` 强制走辅助对话框 |
| X11 剪贴板图片 | 用自建 `image/png` selection owner 放一张图，`Ctrl+Shift+V` 应载入 `Pasted image`；本机已验证 |
| 极简字体 UI | 用 fontconfig 只暴露缺少 `₁`/`▸` 的字体族，窗口文案仍应完整显示（`X1` / `log10` / `>`）；本机已用 Liberation 字形伪造 `DejaVu Sans` 验证 |
| 加速键按平台绑定 | Linux/Windows File 菜单显示 `Ctrl+O` / `Ctrl+Shift+V` / `Ctrl+Shift+S`；macOS 显示 `⌘`；不应出现 `Win+…`。Linux 快照已直接从图上读出 `Ctrl+…`（`graph-empty.png` 的提示行） |
| Windows DIB 粘贴 | 单测 `a_packed_bitmap_becomes_png_bytes`；实机：PowerShell `Clipboard.SetImage()` 放一张 24 位位图 → 启动程序 → `Ctrl+Shift+V`，窗口标题必须变成 `Pasted image - g3data-rs`（2026-12-01 通过） |
| Windows Ghostscript 可执行名 | 单测 `windows_ghostscript_uses_its_console_executable_names`；Windows 上装 Ghostscript 后打开 EPS（`gswin64c.exe` / `gswin32c.exe`） |
| Windows 系统工具不被当成转换器 | 单测 `a_windows_system_utility_is_not_taken_for_a_converter`、`the_windows_disk_utility_is_never_used_as_imagemagick`；实机没装 Ghostscript 时打开 `.eps`，必须看到 “no converter for EPS documents was found … install Ghostscript”，**不能**是 “this EPS document could not be rendered / the file may be damaged”（后者说明 `%SystemRoot%\System32\convert.exe` 又被当成了 ImageMagick） |
| 矢量文档失败原因可读 | 单测 `a_rejected_pdf_explains_the_built_in_renderer_first`；拿一个坏 PDF（`echo "%PDF-1.7 junk" > bad.pdf`）打开，错误框第一句必须是内置渲染器的原因（`could not be parsed` 之类），而不是只有 “no converter” |
| 矢量渲染不依赖 `%TEMP%` | 单测 `the_in_process_renderers_write_no_temporary_file`；实机把 `TEMP` 指向不可写目录（`$env:TEMP='C:\Windows\System32'`）后启动并打开 `tests\fixtures\example_figure.pdf` / `.svg`，必须能正常载入。看到 `could not be written: 拒绝访问 (os error 5)` 就说明又退回写临时文件了 |
| WSLg 走 X11 | WSLg 中直接启动；用 `G3DATA_DISPLAY=wayland/x11` 覆盖。非交互 `wsl.exe` 会话没有可用显示，见 §2.3 |
| Windows 默认保存目录 | 单测 `save_directory_for_images_without_a_path_is_usable`；Windows 优先 `USERPROFILE`，Unix 优先 `HOME` |
| 快照样例与标定坐标 | 样例在 `tests/fixtures/example_figure.*`；Values 场景的 X 两点同排、Y 两点同列，表内必须是有限读数而不是 `-nan`/`-inf` |
| 方向键微调准星 | 打开图片 → 鼠标移到图上 → 按方向键：应出现 1px 十字准星、系统指针被隐藏，点击落在准星上；移动鼠标恢复指针。绑定挂在窗口上下文 `G3data` 上（图像、菜单栏、根视图有焦点都生效），轴值输入框的 `Input` 上下文更深、仍优先，光标正常移动。步长在 100 % 及以上是 1 个图像像素，缩小时至少 1 个屏幕像素（否则准星看起来不动）。**不带 `Shift` 的方向键被准星占用，滚动改为 `Shift`+方向键**。准星激活后 `Space`/`Enter` 在准星位置落点（控制点待定时落下控制点），不用点鼠标。指针不在图像上时按键不会被消耗（不会出现“指针消失但准星没出现”），此时方向键仍然滚动。单测 `arrow_nudges_move_one_image_pixel…`、`arrow_nudge_steps_are_visible_at_every_zoom`、`a_click_follows_the_nudged_crosshair`；快照 `nudge-*` |
| Windows release 无控制台 | 双击 `.exe` 只出窗口；`dumpbin /headers` 的 `Subsystem` 为 Windows GUI（打包脚本用 PE 头自检，2026-12-01 输出 `Windows GUI`） |
| Windows 资源已嵌入 | `[System.Diagnostics.FileVersionInfo]::GetVersionInfo("g3data-rs.exe")` 应有 `FileVersion=0.3.2` / `ProductName=g3data-rs`；`EnumResourceNames` 应看到 `RT_ICON` / `RT_GROUP_ICON` / `RT_VERSION` / `RT_MANIFEST`（各 1 组以上） |
| SVG 通用族字体 | 单测 `svg_text_is_drawn_with_system_fonts`；WSL（只有 DejaVu/Liberation）必须通过，改坏 `bind_generic_families()` 会退回“刻度文字消失” |
| View zoom 的两个按钮等宽 | 快照测试 `zoom_buttons_are_the_same_size`（会打印 `zoom: the - and + buttons are both 26x23`）。`gpui-component` 的 `Button` 宽度跟随标签，`-` 的字宽只有 `+` 的一半，所以两个按钮必须各自显式设宽（`ZOOM_BUTTON_WIDTH`）；改回内容宽度会让这对按钮一大一小 |
| Values 表列宽跟随窗口 | 快照 `values-7-width-*` 断言 y 表头在 420 px 窗口里位于 210 px、在 860 px 窗口里位于 430 px。列宽来自 `on_children_prepainted` 量到的表格实际宽度（不是 `viewport_size`），减去 `TABLE_BORDER` 后均分，低于 `COLUMN_MIN_WIDTH` 时夹住；`DataTable::scrollbar_visible(true, false)` 关掉永远用不上的横向滚动条。改回固定宽度，窗口拉宽时右半边会空着、并常驻一条横向滚动条 |
| 取点误差用解析梯度 | `model::calc_point_error` 返回 `0.5 * \|∇V\|`（`dV/dalpha · dalpha/dp`，对数轴再乘 `ln10·V`）。竖直轴上正好等于原版「对角线 ±1 px、差值 /4」的结果（单测 `point_error_is_half_a_pixel_of_the_value_gradient` 的 0.05 / 0.625），但轴一倾斜两者就分道：y 轴 45° 时原版给出的 x 误差是 **0**（表格会印 8 位小数），反方向则高 41%。单测 `a_skewed_axis_keeps_the_error_honest`、`a_logarithmic_axis_scales_the_error_with_the_reading` 锁住这两点。改回对角线采样这两条会挂 |

### 4.3 跨平台历史验证与待复测项（截至 2026-12-19）

> **每个平台的数字是它自己最后一次实跑的结果**。**2026-12-18**：macOS 与 Linux X11 都按新依赖
> 复跑默认与 `gpui-fast`，各 **73/73 + 46 帧**；两种引擎在各自平台上 45/46 逐字节相同，仅
> `keys-1-paste.png` 差 OK 按钮外的焦点框（1,620 像素、最大单通道差 97）。Linux 的 EPS 由内置
> stet 载入，Ghostscript 回退单测在 gs 9.50 上通过。
>
> **2026-12-19**：Windows 11（Rust 1.100.1）用 GPUI Kit 1.0.0 复跑默认引擎与 `gpui-fast`，各
> **74/74 + 46 帧**；两引擎 43/46 逐字节相同，差异在 `keys-1-paste.png`、`menu-2-about.png`、
> `menu-2-about-2.png`（1,552 / 1,902 / 1,902 个像素，最大单通道差 97 / 48 / 48）。EPS 由内置
> stet 载入，两种引擎的 Windows 快照仍无文字；真实桌面与打包未复测。
>
> **2026-12-19（WSL2）**：Ubuntu 24.04.2 / Rust 1.100.1 / 12 核，默认引擎与 `gpui-fast` 各
> **73/73 + 46 帧**，clippy 与 release 构建零本项目警告；两引擎仅 8/46 帧逐字节相同，其余 38 帧的
> 差异集中在文字渲染（最大单通道差 228），断言全部通过、原因尚未定位。`formats: eps loaded`
> 成功，本机 gs 10.02.1 且 Ghostscript 回退单测通过；真实窗口与打包未复测。
>
> 2026-12-05 的改动（Values 表列宽跟随窗口、打包只留应用本体、CI 产出 AppImage）在 Windows 与
> WSL 上复跑过：Windows **68/68 + 42 帧**、WSL **67/67 + 44 帧**（含
> `values: the columns follow the window width (210px -> 430px)`）。macOS 与 Linux X11 的
> 2026-12-10 记录（67/67 + 44 帧）是升级前的最后一次复跑，列宽单测
> （`columns_split_…`、`columns_stop_shrinking_…`、`both_columns_are_resized_together`）与 4 帧
> `values-7-width-*` 均通过。
>
> 2026-12-05 复跑的是 **WSL**（64/64、快照 44 张、五种格式、只读 `TMPDIR` 下的 PDF/SVG）。
> **Linux X11 已于 2026-12-18 复跑**：73/73 + 46 张，默认与 `gpui-fast` 均通过（见上）；
> 其余界面项仍需真实 WM/Wayland。下表是 macOS / Linux Wayland / WSL / Windows 上
> **不能假设随之成立**的检查点。
> 2026-12-01 的 Windows 与 WSL 两轮是按本节逐条走的，
> 结论写在各自的表里；2026-12-05 的复跑只覆盖测试数与打包。
>
> 这里的测试数量仅对应当时的套件。新版本请按 §1.1 和 §4.1 复测。

**macOS（2026-12-10：67/67 + 快照 44 张全过）**

| 检查点 | 状态 | 怎么查 |
| --- | --- | --- |
| 当时 67 项 + 快照 | ✅ | `cargo test -r --lib` 67/67；快照 44 张、全部场景全过：`zoom: the - and + buttons are both 26x23`、`nudge: the arrow keys drew the crosshair…`、`values: the columns follow the window width (210px -> 430px)`、五种格式与 resize 断言；`X1` / `log10` / `>`、Values 控件排版正常。**新增用例**：`a_windows_system_utility_is_not_taken_for_a_converter`、`a_rejected_pdf_explains_the_built_in_renderer_first`、`a_document_no_converter_ran_on_still_asks_for_one`、`a_failed_external_converter_keeps_the_damaged_file_wording`、`the_in_process_renderers_write_no_temporary_file`、`arrow_nudges_move_one_image_pixel_and_stop_at_the_edges`、`arrow_nudge_steps_are_visible_at_every_zoom`、`a_click_follows_the_nudged_crosshair`、`columns_split_…`、`columns_stop_shrinking_…`、`both_columns_are_resized_together`、`point_error_is_half_a_pixel_of_the_value_gradient`、`a_skewed_axis_keeps_the_error_honest`、`a_logarithmic_axis_scales_the_error_with_the_reading` |
| 内置渲染不再写临时文件（P2-12） | ✅ | 2026-12-06 复验：用 release 二进制分别打开 PDF/SVG/EPS，运行期间 `$TMPDIR` 没有新增 `g3data-rs-*`，退出后也无 `.png` 残留（外链 EPS 的临时文件读回后被删掉）。注：`$TMPDIR` 里有一个 2026-11-28 的旧目录 `g3data-rs-svgtext-<pid>`，是多轮前测试进程留下的残留，不在本轮产物里 |
| EPS / PS | ✅ | 本机 `gs` 可用：快照的 `formats: eps loaded` 通过，bundle 用 `open -n … example_figure.eps` 启动正常、无错误框；「写出文件 → 读回内存 → 删除」的新路径没有留下临时文件 |
| 原生 Open / Save As | ✅ 历史 | 实机确认正常（2026-11-30）。原生面板会等待用户完成选择 |
| Open 首次冷启动 | ✅ 已测量，非本项目代码 | 新进程第一次构造 `NSOpenPanel` 519–569 ms（第二次 130 ms），面板可见再 +60–190 ms；`NSSavePanel` 冷启动 690 ms；要消除只能在启动后预热面板（需 macOS 专属 `unsafe` FFI），当前不做 |
| 文件对话框没有类型过滤（P2-13） | 🟡 代码核对 | `model::encode_export` 对无后缀路径走纯文本分支（`unwrap_or_default()` → `_`），单测已覆盖 `.txt`/`.CSV`/`.npy`；真正的保存框交互（含 Sequoia 双后缀 workaround）未实机点。保存时输入不带后缀的文件名（例如 `data`）→ 应以纯文本格式落盘，不能报错、也不能写出 `data.` 之类怪名字；打开对话框能看到非图片文件属正常（上游无过滤）。还要留意 Sequoia 双后缀 bug：`a.sql` 可能变成 `a.sql.s`，`gpui_platform_macos` 里已有 workaround，升级系统后复验 |
| 未签名 `.app` 的 Gatekeeper（P2-9） | ⏳ | 把 bundle 用浏览器/网盘/邮件传到另一台机器（带 `com.apple.quarantine`）双击，应被拦；`xattr -d -r com.apple.quarantine <app>` 后能开。本机 `cargo` 产物 + `open -n` 不拦属正常 |
| 剪贴板图片 / 文本 | ✅ | 实机确认：Preview / 浏览器复制图片后 `⌘⇧V` 能载入；无图提示使用 macOS 文案（`Control+Shift+Command+4`） |
| Capture Screen | 🟡 | 菜单项与 `⇧⌘C` 提示已在快照中确认；有/无屏幕录制权限的实际框选未跑 |
| 方向键微调准星 | ✅ 快照/单测 | 打开图片、鼠标停在图上按方向键：快照 `nudge-2-crosshair` 与单测通过；准星激活后按 `Space`/`Enter` 应在准星处落点（快照用纯红标记像素数验证），**系统指针是否真的隐藏需要肉眼确认**（隐藏依赖 AppKit 的 `setHiddenUntilMouseMoves`，无头环境无法验证） |
| P1-4 / P1-5 | ⏳ | 依赖肉眼：快速拖拽窗口边缘看标题栏与中间帧 |
| 打包 | ✅ | 2026-12-06 用 0.3.0 重跑：`./scripts/make-macOS-app.sh` 产出 28.0 MB bundle（`build.rs` 在 macOS 是空操作，构建零警告）；`open -n` LaunchServices 启动正常；最小 `PATH` 打开 PDF/SVG/EPS 均正常；`--features gpui-fast` 独立 bundle（30.6 MB，id `org.g3data-rs.app.gpui-fast`）也能启动 |
| 可选引擎 | ✅ | `cargo test -r --features gpui-fast --lib` 67/67；快照 44 张与默认引擎逐字节相同（2026-12-10） |

**Linux X11（2026-12-18 复跑：73/73 + 快照 46 张；桌面项为 2026-12-09 结果）**

| 检查点 | 状态 | 怎么查 |
| --- | --- | --- |
| 73 项 + 快照 | ✅ | 2026-12-18：`cargo test -r --lib` **73/73**，默认与 `gpui-fast` 均通过；`G3DATA_SNAPSHOT_DIR=… cargo test -r --test snapshot` **46 张**、全部断言通过，两种引擎 45/46 逐字节相同（`keys-1-paste.png` 差 1,620 像素、最大单通道差 97）；五种格式全 `loaded`（EPS 由内置 stet 渲染，本机也有 gs 9.50），`keys: the paste shortcut reached the action handler`（剪贴板无图，未跳过）、方向键准星/落点、`values: the columns follow the window width (210px -> 430px)`、`zoom: the - and + buttons are both 26x23` 与 resize 断言全过 |
| clippy | ✅ 零警告 | 2026-12-18：默认与 `gpui-fast` 的 `cargo check --locked --all-targets` 和 `cargo clippy --locked --all-targets -- -D warnings` 均通过；2026-12-09 报的 `src/window_view.rs` `needless_range_loop` 已随 `eeeab8e` 的循环改写消失，`cargo build -r` 本身零本项目警告 |
| 矢量错误文案 | 🟡 单测通过 | 单测 `a_rejected_pdf_explains_the_built_in_renderer_first` 通过；实际打开坏 PDF 的对话框未点 |
| `/tmp` 只读时也能开 PDF/SVG（P2-12） | ✅ | 用 `TMPDIR=/proc`、无 `gs` 的 PATH 跑 0.3.0 快照：PDF/SVG 正常载入（42 张，EPS 按设计跳过）；内置渲染不写临时文件 |
| `convert` 名冲突（P2-10） | ✅ 不适用 | Linux 上 `convert` 通常就是 ImageMagick；该修复只排除 `%SystemRoot%` 下的同名程序，Linux 不受影响。但要确认装了 ImageMagick 时 EPS 仍走 `convert` 成功（不是被误跳过） |
| zenity/kdialog 回退 + 后缀（P2-13） | 🟡 | 回退已复测：`XDG_CURRENT_DESKTOP` 未设置时 `Ctrl+O` 直接弹 zenity；桌面会话下还需复测 portal 报错时的回退。**保存不带后缀**的交互仍未点 |
| 可选引擎 `gpui-fast` | ✅ 2026-12-18 复跑正常 | 2026-12-18：**73/73 + 46 张**全过，45 张与默认引擎逐字节相同，`keys-1-paste.png` 与 macOS 相同只差 OK 按钮外的焦点框（1,620 像素、最大单通道差 97、x 1278–1359、y 378–445）；退出正常。历史：2026-12-09 为 65/65 + 44 张（About 两帧各差 1 像素），2026-12-06 曾冷跑后 SIGSEGV 一次，之后复跑均正常；CI 不覆盖 |
| 文件对话框 / 截图 / F11 / 拖放 | ⏳ | 真实 WM 下各测一次；Wayland 相关项见下表 |

**Linux Wayland（本机没有 Wayland 会话）**

| 检查点 | 状态 | 怎么查 |
| --- | --- | --- |
| 剪贴板图片（P1-7） | ⏳ | `wl-copy < tests/fixtures/example_figure.png` 后 `Ctrl+Shift+V`；X11 已通过，Wayland flavor 未测 |
| 原生 portal Open / Save | ⏳ | 在 GNOME/KDE 的 Wayland 会话点 Open/Save；`XDG_CURRENT_DESKTOP` 有值时程序优先 portal，取消不应弹错；停留 10 s 后仍应只有原生对话框；portal 明确报错时应回退至已安装的辅助对话框 |
| 截图（P1-2/P1-3） | ⏳ | `grim`+`slurp` / `flameshot` / `spectacle` 各试一款；框选、取消、截图后窗口回前台 |
| F11 / Ctrl+滚轮 / 拖放（P2-6） | ⏳ | 全屏受 compositor 控制；滚轮应触发 XInput2 scroll；拖放走 Wayland DnD |
| 分数缩放（P2-5） | ⏳ | 125%/150% 下检查图像、标记、准星和矢量重渲染 |
| 应用菜单图标 | ⏳ | `make-linux-app.sh --install --prefix ~/.local` 后在 GNOME/KDE 中确认图标与 `StartupWMClass` |
| 后端选择 | ⏳ | 直接启动应走 Wayland；`G3DATA_DISPLAY=x11` / `wayland` 强制切换；WSLg 仍应自动走 X11 |
| 原生文件对话框的类型过滤（P2-13） | ⏳ 已知不支持 | ashpd 的 `OpenFileRequest`/`SaveFileRequest` 支持 `.filter(FileFilter)`，但 `gpui-pre-linux` 没调用；真实 GNOME/KDE 里应确认「能看到所有文件」「保存不自动补后缀」这两个现状，应用层按扩展名兜底即可 |

**WSL2 / Ubuntu 24.04.2（2026-12-19 自动测试复跑：Rust 1.100.1，12 核；真实窗口项为旧记录）**

| 检查点 | 状态 | 怎么查 / 结论 |
| --- | --- | --- |
| 构建 + 73 项 | ✅ | 默认与 `gpui-fast` 的 `cargo test --locked --offline -r --lib` 各 **73/73**（Windows 专属用例在 Linux 上不计入）；两种引擎的 `cargo build --locked --offline -r` 均零本项目警告（Rust 1.100.1 / GPUI Kit 1.0.0） |
| 快照 46 张 | ✅ | 2026-12-19：默认引擎与 `gpui-fast` 各 **46 张**、全部断言通过；png/jpg/pdf/svg/eps 全部 `loaded`，`keys:` 未跳过（剪贴板无图），`nudge:`、`zoom:`、`values:` 列宽与 resize 断言全过；**文字正常**。两引擎只有 **8/46 张逐字节相同**：其余 38 张的差异集中在文字区域（主窗口帧 8,993 个像素，Values 窗口 6,827，`keys-1-paste.png` 2,343，About 两帧各 1,982；最大单通道差 228），布局与断言一致，具体原因尚未定位；不能当作两引擎的字节基线。与 Linux X11 的 45/46 相同不同 |
| clippy | ✅ | 2026-12-19：默认与 `gpui-fast` 的 `cargo clippy --locked --offline --all-targets -- -D warnings` 均零本项目警告。历史：2026-12-10 修掉 2 个 `needless_range_loop`（Rust 1.96 的 clippy 会报） |
| SVG 文字字体 | ✅ | 2026-12-19：`svg_text_is_drawn_with_system_fonts` 通过，快照中刻度文字正常。历史修复：此前无 Arial/Helvetica 时通用族解析为空，`bind_generic_families()` 修复后通过 |
| EPS / Ghostscript | ✅ | 2026-12-19：两个引擎的 `formats: eps loaded` 通过，内置 stet 的 `matplotlib_eps_uses_the_offset_box_and_draws_colored_data` 通过；WSL 自带 `/usr/bin/gs` 10.02.1，`ghostscript_handles_a_job_rejected_by_stet` 通过 |
| `%TEMP%` 不可写（P2-12） | ✅ | 内置渲染不再碰临时目录；容器里 `TMPDIR` 只读时也应能开 PDF/SVG（Linux 侧可用 `TMPDIR=/proc` 复测） |
| `clipboard-win` 不进 Linux 构建 | ✅ | `cargo tree -i clipboard-win` 输出 “nothing to print” |
| 真实窗口 / WSLg | 🟡 | 进程能启动并持续运行（76 线程），但非交互 `wsl.exe` 会话的 X 屏幕是 `131072×1`，窗口不出现在桌面；`zenity` 对照同样不可见 → 环境问题，见 §2.3 |
| 文件对话框 / 截图 / F11 / 拖放 | ⏳ | 需要真实桌面会话，本轮无法验证 |

除构建、单测、clippy、离屏快照与 EPS 单测外，本表其余条目仍是 2026-12-10 或更早的记录，
2026-12-19 没有复测（包括只读 `TMPDIR`、`clipboard-win` 依赖检查、真实窗口和文件对话框）。

**Windows 11（2026-12-19 自动测试复跑：Rust 1.100.1 / MSVC 14.42 / SDK 10.0.22621；桌面/打包项为旧记录）**

| 检查点 | 状态 | 怎么查 / 结论 |
| --- | --- | --- |
| 单测 / 构建 | ✅ | 2026-12-19：默认与 `gpui-fast` 的 `cargo build --locked --offline -r` 均零本项目警告；`cargo test --locked --offline -r --lib` 两种引擎各 **74/74**（含 3 个方向键准星单测、3 个 Values 列宽单测与 Windows 专属的 `the_windows_disk_utility_is_never_used_as_imagemagick`）。历史：2026-12-10 为 68/68 |
| clippy | ✅ | 2026-12-19：默认与 `gpui-fast` 的 `cargo clippy --locked --offline --all-targets -- -D warnings` 均零警告。历史：修掉 `clipboard_image.rs` 的 `clippy::manual_find`（只在 Windows 编译，Linux 看不到） |
| 离屏快照 | ✅ | 2026-12-19：默认引擎（WGPU）与 `gpui-fast`（原生 D3D11）各 **46 张** PNG、全部断言通过；五种格式均 `loaded`（EPS 由内置 stet 载入），`keys:` 加速键、`nudge:` 方向键准星、`zoom:` 按钮等宽、`values:` 列宽/resize 断言全过。两种引擎 43/46 逐字节相同，差异为 `keys-1-paste.png` 与两个 About 帧（1,552 / 1,902 / 1,902 个像素，最大单通道差 97 / 48 / 48）。**PNG 无文字**（P2-7）。历史：2026-12-10 默认引擎 42 张、EPS 因无 Ghostscript 跳过 |
| 菜单加速键 | ✅ | 真实窗口 File 菜单为 `File / View / Help`，无 `Win+…`；Linux 快照里 `Ctrl+O`、`Ctrl+Shift+V`、`Ctrl+Shift+C` 显示正常 |
| 原生文件对话框 / 默认目录 | ⏳ | 未点开面板（自动化会阻塞在模态框上）。**已知无类型过滤**（P2-13）：打开框能看到任意文件，保存框是 `All files (*.*)` 且不补后缀 |
| 保存不带后缀（P2-13 的应用层兜底） | ⏳ | 在保存框里输入 `data`（不写 `.csv`）→ 应写出纯文本格式；输入 `data.csv` → CSV 头；`data.npy` → NumPy。这是唯一能拦住“对话框不补后缀”的地方 |
| 未签名产物的 SmartScreen（P2-9） | ⏳ | 把 `dist\…\g3data-rs.exe` 通过浏览器/网盘/IM 传到另一处（带 MOTW）再双击 → 应弹「无法识别的应用」；`Unblock-File .\g3data-rs.exe` 后正常。本机 `cargo` 产物双击不弹属正常 |
| `%TEMP%` 不可写（P2-12） | ✅ | `TEMP=C:\Windows\System32` / 不存在的目录下打开 PDF、SVG、PNG 全部成功（2026-12-01 实测） |
| 剪贴板截图（`CF_DIB`） | ✅ | `Clipboard.SetImage()` + `Ctrl+Shift+V` → `Pasted image - g3data-rs`，图正常显示（2026-12-01） |
| EPS / Ghostscript | ⏳ | 本机未装 Ghostscript，按设计跳过；装好后应命中 `gswin64c.exe` / `gswin32c.exe` |
| P2-4 / P2-5 / P2-6 | 🟡 | 200% 缩放下窗口、文字、图形清晰（P2-5 部分验证）；中文用户名/带空格路径、125%/150%、F11、Ctrl+滚轮、拖放仍未测 |
| 打包（P2-2） | ✅ | `.\scripts\make-windows-app.cmd`（`-NoBuild` 等参数原样透传）或 `.ps1` → `dist\g3data-rs-0.3.2-windows-x86_64\` + `.zip`（约 12.9 MB，**只含 `g3data-rs.exe`**，不带 README/PORTING/许可文本）；默认 `Restricted` 策略下 `.cmd` 可用、直接跑 `.ps1` 会被拒；`Windows GUI` 子系统；`RT_ICON`×7 / `RT_GROUP_ICON`×1 / `RT_VERSION`×1 / `RT_MANIFEST`×1 |
| 字体 | ✅ | 默认 Segoe UI；真实窗口中文/ASCII 均正常，无方块 |

本节除构建、单测、clippy 与离屏快照外的条目（菜单、原生对话框、SmartScreen、临时目录、剪贴板、
打包、字体）仍是 2026-12-10 或更早的实机记录，本轮没有复测。

**三平台共同**

- 本轮把可见文案改成了 ASCII（`X1` / `log10` / `>`）；任何平台复跑快照都会得到新的 PNG，
  不存在需要更新的基线图片。
- `src/file_dialog.rs` 的 zenity/kdialog 逻辑只在 Linux 生效；macOS/Windows 使用桩，回归时
  不应出现“文件对话框未响应”的兜底错误。
- 新脚本名是 `scripts/make-macOS-app.sh`；旧文档/脚本里的 `make-app.sh` 已全部替换。
- 原生文件对话框会一直等到用户作答。GPUI Kit 的选择结果无法区分 portal 卡住和用户仍在操作。
  Linux 上可用 `G3DATA_FILE_DIALOG=fallback` 绕过卡住的 portal。
- **headless 里改窗口大小要补 `window.bounds_changed(cx)`**：`window.resize()` 只改平台窗口，
  `viewport_size` 不会刷新，布局也就不重排——断言会“通过”，但读到的还是旧布局。`resize_stability`
  与 `values_window` 的两次改宽都成对调用；漏掉它，Values 列宽这类“跟随窗口”的断言会永远看到
  同一个宽度（这一轮踩过：先怀疑实现，实际是测试没通知窗口）。
- **不要把“能编译”当“能用”**：本轮两个最耗时的坑（P2-10 `convert.exe`、P2-12 临时目录）都
  只在“真实打开一个矢量文件”时才暴露，单测和构建全绿也照样中招。改完 `src/vector/` 一定要在
  Windows 上真机开一次 PDF/EPS/SVG（命令行、`File > Open`、拖放各一次）。

### 4.4 打包与分发

- macOS：`scripts/make-macOS-app.sh`；可选 `--features gpui-fast` 生成独立 bundle，两者可共存。
  未签名/未公证的 bundle 对外分发会被 Gatekeeper 拦（P2-9），要么让用户右键→打开/去掉
  quarantine，要么 Developer ID 签名 + `notarytool` 公证。
- Linux：CI 在 `buildpack-deps:focal`（Ubuntu 20.04 / glibc 2.31）容器里构建，所以产物能在 20.04
  及更新版本上跑；本地直接编则受本机 glibc 限制（见 §2.3）。**不要把 workflow 的 Linux 容器升级
  到更高 Ubuntu 版本**，否则这台 Ubuntu 20.04（glibc 2.31）机器无法运行 GitHub 编译的产物。
  `./scripts/make-linux-app.sh` 产出**两个压缩包**，每个里面只有一个可执行物：
  - `dist/g3data-rs-<ver>-linux-<arch>.tar.gz` —— cargo 原始产物 `target/release/g3data-rs`
    （单个文件，`-rwxr-xr-x`，解包即可运行）。
  - `dist/g3data-rs-<ver>-linux-<arch>.AppImage.tar.gz` —— AppImage（有 `appimagetool` 时）。
    压成 tar.gz 是为了让 x 位在丢 Unix 权限的下载/解压流程里不丢；包内就一个 `.AppImage`，
    `-rwxr-xr-x`。
  `dist/g3data-rs.AppDir/`（`AppRun`、`usr/bin/g3data-rs`、`.desktop`、hicolor 图标集）只是
  `appimagetool` 需要的中间目录树，留在 dist 里但不交付；图标用 `find … -exec chmod` 归一化成
  0644，避免 Windows 挂载目录的 777 混进去。没有 `appimagetool` 时只产出二进制压缩包。在真实
  GNOME/KDE 中确认 `--install` 后的图标与 `StartupWMClass`。Linux 没有 SmartScreen 类的信誉拦截。
- **CI 里的 Linux 打包**：workflow 先下载 `appimagetool`（自身也是 AppImage，用
  `APPIMAGE_EXTRACT_AND_RUN=1` 运行，不依赖 FUSE），再跑打包脚本；随后一步分别解包两个 tar.gz，
  用 `file` + `test -x` 确认 AppImage 与二进制都还是可执行文件。`--no-appstream` 只在工具支持时
  传（缺 appdata 时不算错误）。appimagetool 失败时脚本只警告并删掉 AppImage 相关产物，不阻断
  二进制压缩包。
- Windows：`scripts\make-windows-app.cmd`（对 `.ps1` 的启动器，绕开默认 `Restricted` 执行策略）
  生成免安装目录与 `.zip`，目录里只有 `g3data-rs.exe`（图标已由 `build.rs` 嵌进 exe，不含 README/许可文本）；
  manifest 由 `gpui` 提供，`.ico` 与版本资源由 `build.rs` 嵌入（P2-2 已完成）。`-NoBuild`
  只打包已编译产物，`-Offline` 用于没有网络的构建机。
- **Windows 分发前必须知道的事**（P2-9）：免安装包没有签名，用户从浏览器/IM/网盘拿到 zip
  并解压后，`.exe` 会带 Mark-of-the-Web，双击会被 SmartScreen 拦成「无法识别的应用」。
  要么在发布说明里写清 `Unblock-File` / 「更多信息→仍要运行」，要么买证书用 `signtool` 签
  （本机已有 `signtool.exe`，路径在 `Windows Kits\10\bin\…\x64\`）。签名脚本目前**没有**
  集成进 `make-windows-app.ps1`；要加就加 `-Sign -PfxPath/-Thumbprint -TimestampUrl`。
- 图标：`scripts/make-platform-icons.sh` 从 `.icns` 采样 `.ico` 与 hicolor PNG；Windows 上用
  1024×1024 PNG 作为输入。

## 5. 平台相关代码索引

| 位置 | 内容 |
| --- | --- |
| `Cargo.toml` | `gpui-kit`、`resvg`/`hayro`/`stet`、Windows `clipboard-win`、Windows `embed-resource`（构建脚本）、Windows `gpui_renderer_wgpu`（仅在测试目标、默认引擎，见 P2-7；`gpui-fast` 用平台自带 D3D11 headless renderer）、`anyhow`（测试用的 `anyhow::Result`，全平台 dev-dependency）、`[[test]] snapshot`、`strip = true`、`gpui-fast` feature |
| `build.rs` | Windows 下把 `assets/g3data.ico` 与 `VERSIONINFO` 编进可执行文件；manifest 由 `gpui` 提供，不要重复嵌入 |
| `src/main.rs` | Windows release 使用 GUI 子系统；其余只调 `g3data_rs::run()` |
| `src/lib.rs` | 参数解析、GPUI Kit 初始化、`select_display_backend()`、`repair_dbus_session_address()`、`bind_keys()`、开窗 |
| [`src/vector/mod.rs`](src/vector/mod.rs) | 识别格式、设置默认 150 DPI、分派第一页渲染及回退 |
| [`src/vector/pdf.rs`](src/vector/pdf.rs) | 用 hayro 渲染 PDF，直接传递 RGBA 像素 |
| [`src/vector/svg.rs`](src/vector/svg.rs) | 用 resvg 渲染 SVG，处理系统字体和透明度 |
| [`src/vector/postscript.rs`](src/vector/postscript.rs) | 用 stet 解释 EPS/PS，限制资源并检查不完整页面 |
| [`src/vector/external.rs`](src/vector/external.rs) | 查找外部转换器，处理参数、临时文件和错误信息 |
| `src/image_doc.rs` | 文件/内存解码；内置渲染的矢量页直接接收 RGBA 像素，缩放、透明底铺白、BGRA 转换 |
| `src/clipboard_image.rs` | Windows `CF_DIB` / `CF_BITMAP` / `CF_DIBV5` → PNG |
| `src/screenshot.rs` | `is_supported()`、macOS `screencapture`、Linux 工具探测与结果分类 |
| `src/file_dialog.rs` | Linux 文件对话框：portal 报错 / 无桌面会话时回退 `zenity` / `kdialog`；**唯一能加 `--file-filter` 的地方**（P2-13） |
| `src/window_view.rs` | 主界面、菜单、图像拾取、缩放、截图/粘贴、文件与保存对话框（Linux 回退；无类型过滤，P2-13） |
| `src/values_view.rs` | Values 表格窗口、排序/格式、表格保存错误提示（同样走无过滤的保存框） |
| `src/model.rs` | 标定/读数、`encode_export()` 按扩展名选 `.csv` / `.npy` / 纯文本——P2-13 的应用层兜底 |
| `src/theme.rs` | GTK2 灰调配色、组件 token、字号/布局常量 |
| `tests/snapshot.rs` | 五种格式、菜单/对话框、Values、交互与 resize 断言；`headless_renderer()` 给 Windows 默认引擎补上 WGPU 离屏渲染器，`gpui-fast` 用平台自带的原生 D3D11 headless renderer；剪贴板有图时跳过 `keys-*` |
| [`tests/fixtures/gnuplot.eps`](tests/fixtures/gnuplot.eps) | Gnuplot 生成的 EPS 样本，用于渲染对比 |
| `tests/fixtures/example_figure.*`、`tests/make_example_figure.py` | 快照输入与生成脚本；EPS 默认使用 stet |
| [`benches/vector.rs`](benches/vector.rs) | 测量 PDF/SVG 加载耗时，可选输出原始 BGRA 像素 |
| [`benches/eps.rs`](benches/eps.rs) | 对比 Ghostscript 与 stet 耗时，保存成对的 PNG |
| `scripts/make-macOS-app.sh` | macOS 打包；支持 `--features <list>` |
| `scripts/make-linux-app.sh` | Linux 二进制 tar.gz + AppImage.tar.gz（后者需 `appimagetool`）；`--install` 安装图标与 `.desktop` |
| `scripts/make-windows-app.cmd` | 上面 `.ps1` 的启动器：`-ExecutionPolicy Bypass -File`，绕开 Windows 默认 `Restricted` 策略 |
| `scripts/make-windows-app.ps1` | Windows 免安装目录 + `.zip`（只含 `g3data-rs.exe`）；自检 GUI 子系统与版本资源（签名未集成） |
| `scripts/make-platform-icons.sh` | 由 `.icns` 生成 Windows/Linux 图标 |
| `assets/g3data.ico`、`assets/icons/`、`assets/g3data-rs.desktop` | Windows/Linux 图标与桌面项 |

## 6. 尚未覆盖的验证与阻塞

本轮升级后的优先事项见 §1.3。以下列出此前各平台的验证边界，日期对应当次实测，升级后仍需复核。

- **macOS、Linux X11（2026-12-18）、Windows 与 WSL（2026-12-19）均已按新依赖复跑自动测试**：
  macOS 与 Linux 均为 73/73、快照 46 张（默认与 `gpui-fast` 两种引擎），两种引擎在各自平台上
  45/46 逐字节相同；Linux 的 `format-eps` 由内置 stet 载入，Ghostscript 回退单测通过。macOS
  打包与最小 `PATH` 启动于 2026-12-06 通过；Windows 的两种引擎各 74/74、46 张快照，clippy 与
  release 构建零本项目警告；43/46 逐字节相同，`format-eps` 由内置 stet 载入，快照仍无文字。
  **WSL** 的两种引擎各 73/73、46 张快照，clippy 与 release 构建零本项目警告；两引擎仅 8/46
  张逐字节相同，38 张的文字像素差最大单通道 228，原因尚未定位（见下）；本机 gs 10.02.1，
  Ghostscript 回退单测通过。历史：2026-12-10 WSL 旧套件 67/67 + 44 张（只读 `TMPDIR` 下的
  PDF/SVG 通过），Linux 只读 `TMPDIR` 下的 PDF/SVG 于 2026-12-06 通过。仍未覆盖：Linux 真实
  WM 下的截图框选、F11、Ctrl+滚轮、拖放、分数缩放与原生 portal，Linux/WSL 真实窗口与打包复测，
  Windows 真实桌面与打包复测；`src/window_view.rs` 的 `needless_range_loop` 已修，2026-12-18
  复跑零警告。
- **WSL 两引擎快照的文字像素差（2026-12-19）**：WSL2 Ubuntu 24.04.2 上默认引擎与 `gpui-fast`
  只有 8/46 张逐字节相同，其余 38 张的差异集中在文字字形/抗锯齿（最少 1,982、最多 8,993 个像素，
  最大单通道差 228），布局和全部断言通过。与 Ubuntu 20.04 X11 的 45/46 相同不同，原因尚未定位；
  不要拿 WSL 两引擎快照互相做逐字节文字基线。
- **Wayland / 真实 GNOME/KDE**：截图、窗口恢复、全屏、剪贴板图片、拖放、分数缩放、菜单图标
  全部未实测；Xephyr 验证不能替代。
- **原生 portal 文件对话框**：X11 下已验证 zenity 回退；原生 portal 在真实 GNOME/KDE 未复测。
  无 portal 且无 zenity/kdialog 的错误提示只核对了代码路径。
- **Linux X11 的 WM/XInput2 相关**：截图框选与最小化/恢复、F11、Ctrl+滚轮、拖放、125%/150%
  缩放还没有在真实 WM 下测过。
- **极简字体**：界面字形已 ASCII 化，SVG 通用族也已绑定实有字体；系统若没有任何 GPUI
  fallback 字体（例如只有 Liberation Sans）仍会启动 panic，属上游 `text_system` 行为，
  未 bundle 字体（P2-3）。
- **Windows**：2026-12-19 已复跑默认与 `gpui-fast` 的 74/74 单测、各 46 张快照、clippy 与
  release 构建；EPS 由内置 stet 在离屏快照中载入；真实桌面与打包仍是 2026-12-10 的记录。
  仍未覆盖：中文用户名/带空格路径（P2-4）、125%/150% 缩放与跨屏拖动（P2-5）、F11/Ctrl+滚轮/
  拖放（P2-6）、Ghostscript 回退、真实窗口中的 stet 默认 EPS、原生 Open/Save 面板的交互
  （自动化会卡在模态框）。
- **Windows 离屏快照无文字**（P2-7）：断言能证明布局与交互，但像素级文字回归只能用真实窗口
  或 macOS/Linux X11 的快照（WSL 快照有文字，但两引擎之间有文字像素差，见上）。
- **WSLg**：非交互 `wsl.exe` 会话的 X 屏幕无效，无法肉眼确认窗口；需要真实桌面终端再验一次
  截图、文件对话框、F11 与拖放。
- **文件对话框没有类型过滤**（P2-13，决定不修）：三平台都只能靠应用层兜底；如果以后要给
  用户「只看图片」的体验，需要 fork `gpui` 的后端或换对话框库。
- **未签名分发**（P2-9）：Windows SmartScreen / macOS Gatekeeper 会拦；签名流程尚未接入打包
  脚本，也没有证书。
- **macOS 仍未测**：完整框选截图（屏幕录制权限后的正向路径）、P1-4/P1-5 的肉眼检查；Gatekeeper
  分发（P2-9）需要在另一台机器上验证「带 quarantine 被拦 → 解除后能开」。
- P1-4/P1-5 依赖上游修复；P1-2/P1-3 依赖真实桌面环境复现。

## PDF 与 SVG 加载基准（2026-12-18）

在同一台 macOS 机器上，用 GPUI Kit 1.0.0 和相同的 Cargo dev 配置（应用 opt-level 1，依赖 3）分别测试旧的内存 PNG 流程和直接传递 RGBA 的流程。使用仓库中的 `tests/fixtures/example_figure.pdf` 和 `tests/fixtures/example_figure.svg`，每组预热一次，取 11 次加载的中位数。计时从读取文件到生成 GPUI RenderImage，不包含 GPU 上传和窗口绘制。六组预热帧的 BGRA 字节均与原版完全一致。

| 格式 | DPI | 像素 | 原耗时 (ms) | 新耗时 (ms) | 加速比 |
|---|---:|---:|---:|---:|---:|
| PDF | 150 | 1050x600 | 10.32 | 4.04 | 2.55× |
| PDF | 300 | 2100x1200 | 29.28 | 7.08 | 4.14× |
| PDF | 600 | 4200x2400 | 98.28 | 24.91 | 3.95× |
| SVG | 150 | 1200x686 | 26.56 | 16.60 | 1.60× |
| SVG | 300 | 2400x1371 | 81.49 | 48.41 | 1.68× |
| SVG | 600 | 4800x2743 | 301.91 | 176.02 | 1.72× |

在项目根目录运行 `cargo bench --locked --profile dev --bench vector` 可测当前版本。请保持 `G3DATA_VECTOR` 未设置，确保使用内置渲染器。若需核对像素，可在命令后加 `-- 输出目录`，传入已存在的空目录。比较两个版本时，使用相同的基准程序和不同输出目录，逐个用 `cmp` 检查同名的 `.bgra` 文件。样例数据仅反映这两张图的热加载耗时。

## EPS 与 PS 内置渲染（2026-12-18）

默认使用 stet 0.13.0。若解释器报错、没有输出页或返回不完整的页，沿用外部转换器顺序，首先尝试 Ghostscript。早期平台测试记录中的 Ghostscript 安装要求仅适用于旧版本或外部模式。可用 `G3DATA_VECTOR=external` 强制使用外部转换器。stet 可能在 EPS 中途出错时仍返回绘图指令，因此要启用 `keep_partial_pages` 并检查 `last_error`，防止把只画出一部分的图交给用户取点。

macOS 实测使用 `tests/fixtures/gnuplot.eps`（Gnuplot）和 `tests/fixtures/example_figure.eps`（Matplotlib）。在项目目录运行 `cargo bench --locked --profile dev --bench eps -- 输出目录`，需要 `gs` 在 PATH 中。测试程序分别直接调用两个后端，交替顺序，每组预热一次，统计 11 次的中位数。使用项目 dev 配置，计时从读取文件到取得 RGBA，包含 Ghostscript 10.03.1 进程启动、临时 PNG 的写入、解码和删除，以及 stet 每次新建解释器的耗时。保存对照图的时间不计入。结果反映两条应用加载路径的成本，不代表独立光栅器的速度。

| 样本 | DPI | Ghostscript (ms) | stet (ms) | 加速比 |
|---|---:|---:|---:|---:|
| Gnuplot | 150 | 179.06 | 25.77 | 6.95× |
| Gnuplot | 300 | 209.55 | 28.26 | 7.42× |
| Gnuplot | 600 | 317.72 | 33.87 | 9.38× |
| Matplotlib | 150 | 49.69 | 21.86 | 2.27× |
| Matplotlib | 300 | 96.44 | 25.40 | 3.80× |
| Matplotlib | 600 | 273.69 | 38.39 | 7.13× |

六组画布尺寸相同。取 RGB 最大与最小通道差大于 42 的像素作为彩色前景，双向检查另一图的 3×3 邻域，最低覆盖率为 99.81%，5×5 邻域覆盖率均为 100%。该指标只检查彩色图形是否在邻近位置出现，不测量文字、灰度图或取点误差。Gnuplot 的字体、细线及 Matplotlib 的抗锯齿有可见差异。Linux 2026-12-18 与 Windows 2026-12-19 的自动测试已覆盖内置 stet 路径：两种引擎的离屏快照中 `formats: eps loaded` 通过，单测包含 `example_figure.eps` 的偏移框与彩色数据检查，Linux 上的 Ghostscript 回退用例（本机 gs 9.50）通过。Windows 没有 Ghostscript，回退仍待实机；Linux 与 Windows 的真实窗口人工核对尚未复测。
