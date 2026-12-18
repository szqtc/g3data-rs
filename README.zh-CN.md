# g3data-rs (GPUI Kit 重写版)

**简体中文** | [English](README.md)

[![build](https://github.com/szqtc/g3data-rs/actions/workflows/build.yml/badge.svg)](https://github.com/szqtc/g3data-rs/actions/workflows/build.yml)

![INTERFACE.png](INTERFACE.png)

`g3data-rs` 是一个跨平台工具，用来从图形（曲线图、散点图等）中提取数值：打开一张图片，用四个
控制点标定 X/Y 轴的刻度，然后逐个点击数据点，程序就会按仿射变换换算出每个点的数值并导出。

除了 PNG/JPEG 等位图，它也可以直接打开 **PDF、PostScript/EPS、SVG** 这类矢量文档。
内置渲染器把第一页渲染为位图后，
再照常标定、取点（见下文「矢量图」）。

图像不一定要来自文件：也可以粘贴剪贴板里的图片，或调用系统截图工具框选一块屏幕区域，
直接开始抠点。

本目录是用 Rust + [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) 对原始
GTK2 版 g3data 的重写：界面布局、菜单、快捷键、鼠标操作和输出格式都与原版保持一致，
同时可以在 macOS、Linux 与 Windows 上运行。GPUI 与组件库通过
[GPUI Kit](https://gpui-kit.com)（`gpui-kit`）引入：一个依赖同时锁定 `gpui`、
`gpui_platform`、`gpui-base` 与 `gpui-component` 的版本，避免它们彼此错位。

- 原版 g3data：作者 J. Frantz、P. Novak，主页 <https://github.com/pn2200/g3data>
- 本软件 g3data-rs：作者 Whale-chan、Z.-Q. Shen，版本 0.3.3，项目主页 <https://github.com/szqtc/g3data-rs>

各版本之间的改动记在 [CHANGELOG.md](CHANGELOG.md)。

## 与原版的功能对照

`✅` = 支持，`❌` = 不支持。只列功能有无，具体的实现差异见文末「与原版的差异」。

| 功能 | 原版 g3data | 当前版本 |
| --- | --- | --- |
| 打开位图（PNG / JPEG / GIF / BMP / TIFF / WebP / ICO / PNM / TGA） | ✅（取决于 GdkPixbuf 装了哪些 loader） | ✅ |
| 打开矢量图（PDF / SVG / PS / EPS 均内置渲染器） | ❌ | ✅ |
| 矢量页放大后按更高 dpi 重渲染 | ❌ | ✅ |
| 命令行打开文件、`-w` / `-h` / `-s` 缩放 | ✅ | ✅ |
| 拖放文件到窗口 | ❌ | ✅ |
| 粘贴剪贴板图片（`Ctrl/Cmd+Shift+V`） | ❌ | ✅ |
| 框选屏幕截图 | ❌ | ✅（macOS / Linux；Windows 没有这条链路） |
| 四点标定 + 轴值输入（`Alt+1`…`Alt+4`） | ✅ | ✅ |
| 对数轴（`log10 x` / `log10 y`） | ✅ | ✅ |
| 点击取点 + 误差估计 | ✅ | ✅ |
| 键盘微调取点（方向键移动准星，`空格` / `回车` 落点） | ❌ | ✅ |
| Zoom area 放大镜（跟随光标） | ✅ | ✅（新增贯穿取景框的半透明十字准线） |
| 输出点排序（None / By X / By Y） | ✅ | ✅ |
| 视图缩放（首帧自适应、滚轮、`+` / `-` / `0`） | ❌（固定 1:1） | ✅ |
| 全屏 | ✅（GTK 无边框最大化） | ✅（系统原生全屏） |
| 纯文本导出（两列空格分隔，`%.12g`） | ✅ | ✅ |
| CSV（带表头）/ NumPy `.npy` 导出 | ❌ | ✅ |
| 误差列 / `Include errors` / 命令行 `-e` | ✅ | ❌（已移除） |
| Values 数值表窗口（格式切换、排序、复制、选中删除） | ❌ | ✅ |
| Close Image（只关图片、不关窗口） | ❌ | ✅ |
| 隐藏左侧面板（`F5` / `F6` / `F7`） | ✅ | ❌（三个面板常驻） |
| 打开对话框里的 Scale image 输入框 | ✅ | ❌（改用 View zoom） |
| 文件对话框按扩展名过滤 | ✅（GdkPixbuf 格式过滤） | ❌（GPUI Kit 无此参数，见「已知限制」） |
| 把数值表复制到剪贴板（TSV） | ❌ | ✅ |
| 平台化打包（macOS `.app` / Linux AppImage / Windows 免安装 `.exe`） | ❌ | ✅ |

数值表使用误差估计来决定每个读数的小数位数。

## 平台支持状态

当前工作区已升级到 GPUI Kit 1.0.0，内置 PDF、SVG、PS 和 EPS 渲染；软件包版本为 0.3.3。
详见 [0.3.3 的变更](CHANGELOG.md#033---2026-12-19)和[开发交接](PORTING.md)。

| 平台 | 构建 | 自动化测试 | 界面 / 运行 | 打包 |
| --- | --- | --- | --- | --- |
| macOS（Apple Silicon，Rust 1.100） | ✅ 零警告；两种引擎的 `cargo check --all-targets` 与 `cargo clippy --all-targets -- -D warnings` 均通过（2026-12-18） | ✅ **73/73** + 离屏快照 46 张，默认引擎与 `gpui-fast` 均通过（2026-12-18） | ✅ `.app` 可启动；五种格式、Open/Save、粘贴全部实机确认（2026-12-10） | ✅ `make-macOS-app.sh` |
| Linux X11（Rust 1.100） | ✅ 零警告；两种引擎的 `cargo check --all-targets` 与 `cargo clippy --all-targets -- -D warnings` 均通过（2026-12-18） | ✅ **73/73** + 离屏快照 46 张，默认引擎与 `gpui-fast` 均通过（2026-12-18；Ubuntu 20.04、Ghostscript 9.50） | ✅ 真实窗口；`Ctrl` 快捷键；X11 剪贴板图片、zenity 回退、极简字体验证（2026-12-09） | ✅ `make-linux-app.sh` |
| Linux Wayland | 可构建（`libwayland-dev`） | ⏳ 未在 Wayland 会话跑过 | ⏳ 全屏、拖放、分数缩放、portal 对话框均未实测 | ⏳ 同 X11 |
| WSL2 / Ubuntu 24.04.2（Rust 1.100.1） | ✅ 零警告；两种引擎的 `cargo clippy --all-targets -- -D warnings` 均通过（2026-12-19） | ✅ **73/73** + 离屏快照 46 张，默认引擎与 `gpui-fast` 均通过（2026-12-19；含 EPS） | 🟡 能启动并持续运行，但非交互 `wsl.exe` 会话的显示没挂上（旧记录，见下） | — |
| Windows 11（Rust 1.100.1 / MSVC 14.42 / SDK 10.0.22621） | ✅ 零警告；两种引擎的 `cargo clippy --all-targets -- -D warnings` 均通过（2026-12-19） | ✅ **74/74** + 离屏快照 46 张，默认引擎与 `gpui-fast` 均通过（2026-12-19；EPS 由内置 stet 载入） | ✅ GUI 子系统、200% 缩放下清晰；`Ctrl+Shift+V` 粘贴实测可用；**无框选截图** | ✅ `make-windows-app.cmd` |

2026-12-18 的 macOS、Linux，以及 2026-12-19 的 Windows、WSL 自动测试都在 GPUI Kit 1.0.0 上完成。
四个环境上的两种引擎都通过单元测试并各生成 46 张快照：macOS、Linux 与 WSL 各 73/73，Windows
74/74（多一个 Windows 专属用例）。macOS 与 Linux 上 `gpui-fast` 的 46 张中有 45 张与默认引擎
逐字节相同，`keys-1-paste.png` 只在对话框 OK 按钮外的蓝色焦点框上不同：默认引擎画，`gpui-fast`
不画（1,620 个像素，最大单通道差 97）。Windows 上两种引擎 43/46 张逐字节相同；
`keys-1-paste.png` 与两个 About 对话框帧（`menu-2-about.png`、`menu-2-about-2.png`）不同，
分别有 1,552 / 1,902 / 1,902 个像素不同，最大单通道差 97 / 48 / 48，全部断言仍通过。
WSL 上两种引擎只有 8/46 张逐字节相同；其余 38 张的像素差集中在文字区域（最多 8,993 个像素，
最大单通道差 228），布局与所有交互断言仍一致，具体原因尚未定位。WSL 用 Rust 1.100.1 复测，
本机有 Ghostscript 10.02.1：内置 stet 的 EPS 单测和 Ghostscript 回退单测都通过，两个引擎的
`formats: eps loaded` 也都成功。Windows 快照由内置 stet 渲染器载入 EPS；Linux 快照中的 EPS
也由 stet 载入，单元测试覆盖了本机 gs 9.50 的 Ghostscript 回退。Windows 两种引擎的离屏 PNG
仍没有文字。除 macOS 各行以及 Linux、Windows、WSL 的构建和自动化测试项外，其余条目仍是
2026-12-10 的检查（Linux 桌面项：2026-12-09），早于 GPUI Kit 1.0.0 升级和内置 EPS 渲染器。
Linux/WSL 的真实窗口、Windows 的真实桌面和打包均未在新依赖上复测，本轮没有重新打包或验证
发布产物。

测试项数因平台而异。Windows 额外检查系统磁盘工具 `convert.exe` 不会被误当作 ImageMagick。

### 各平台的差异

**Windows**

- 没有框选截图链路：`File > Capture Screen…` 置灰、快捷键不绑定；用 `Win+Shift+S` 截图后
  `Ctrl+Shift+V` 粘贴（`Win+Shift+S` 放的是 CF_DIB，`src/clipboard_image.rs` 会转成 PNG）。
- release 是 GUI 子系统，双击不弹控制台；代价是终端里 `--help` 没有输出，需要时用
  `cargo run -r -- --help` 或 debug 版。
- EPS/PS 可选装 Ghostscript 作为后备，安装后的可执行名是 `gswin64c.exe` / `gswin32c.exe`（也认
  `PATH` 里的 `gs.exe`，并会扫 `%ProgramFiles%\gs\*\bin`）。
- **下载来的免安装包会被 SmartScreen 拦**（「无法识别的应用」）：这是没有代码签名导致的
  发布者信誉判断，不是程序损坏。自己 `cargo build` 出来的副本没有 Mark-of-the-Web，双击
  不会弹；从浏览器/IM/网盘拿到 zip 解压后才会。解除：`Unblock-File .\g3data-rs.exe`，
  或右键属性→解除锁定，或弹窗里「更多信息→仍要运行」。
- 文件对话框是系统原生的：**不按扩展名过滤，也不会自动补后缀**（见下文「已知限制」）。

**macOS**

- 建议用 `scripts/make-macOS-app.sh` 生成 `.app` 再双击，直接双击可执行文件会附带一个终端窗口。
- 屏幕截图需要给程序「屏幕录制」权限，未授权时 `File > Capture Screen…` 只会报权限错误。
- 未签名/未公证的 `.app` 从网络下载后会被 Gatekeeper 拦，解除是
  `xattr -d -r com.apple.quarantine g3data-rs.app`（或右键→打开）。

**Linux / WSL**

- 文件对话框优先走 XDG portal；没有 `XDG_CURRENT_DESKTOP` 的会话（SSH/X 转发、纯 X11）
  若已安装 `zenity` / `kdialog` 则直接使用。桌面会话里 portal 明确报错时才自动回退。可用
  `G3DATA_FILE_DIALOG=portal|fallback` 强制选择。
- WSLg 下程序启动时自动改走 X11；可用 `G3DATA_DISPLAY=x11|wayland` 覆盖。
- **非交互 `wsl.exe` 会话（CI、服务方式调起）没有可用显示**：X 屏幕是 `131072×1`，程序能
  跑起来但窗口不会出现在 Windows 桌面上。这是会话没挂载显示，不是程序问题；要肉眼验证请在
  真实桌面终端里启动，或用离屏快照（见「测试」）。

### 已知限制

1. **PostScript 兼容性**。使用特定解释器扩展的 EPS/PS 文件可能需要安装 Ghostscript 作为后备。
2. **文件对话框不能指定后缀**：GPUI Kit（`gpui`）的 `PathPromptOptions` /
   `prompt_for_new_path` 没有扩展名过滤参数，三个平台的原生对话框都没传过滤条件。程序因此
   按扩展名决定保存格式（`.csv` / `.npy` / 其它纯文本），打开时也会校验类型；但不带后缀保存
   时只能落到纯文本格式。
3. **Windows 上的离屏快照只有布局、没有文字**：Windows 的文本走 DirectWrite，WGPU 离屏
   渲染器不上传它的字形（macOS/Linux 走 cosmic-text，正常）。断言仍然有效，但判断界面文字
   要看真实窗口。
4. **系统里没有任何 GPUI 认识的字体时无法启动**（例如容器里只有 Liberation Sans）：
   GPUI 的上游行为，界面文案已全部 ASCII 化，但字体回退列表本身不能为空。

更细的排查记录、逐平台待补测清单和回归检查表在 [PORTING.md](PORTING.md)。

## 构建

```sh
# 在包含 Cargo.toml 的目录执行
cargo build --release      # 产物：target/release/g3data-rs
cargo test --locked -r --lib
```

### macOS：生成可以双击的 .app

**不要直接双击 `target/release/g3data-rs`**：那是一个 Unix 可执行文件，Finder 会把它交给
Terminal.app，于是在程序窗口旁边多出一个命令行窗口。用下面的脚本打包成真正的应用包，
双击 `g3data-rs.app` 就只会打开程序窗口：

```sh
./scripts/make-macOS-app.sh      # 生成 dist/g3data-rs.app
open dist/g3data-rs.app    # 或者直接在 Finder 里双击
```

脚本把 release 二进制、它的图标和 `Info.plist`（应用名 `g3data-rs`、从 `Cargo.toml`
读取的版本号）放进 `Contents/`，再刷新 Launch Services 缓存——整个 bundle 就这些，不含
README、许可文本和截图。图标可用 `scripts/make-icon.swift` 重新生成。

从 Windows/WSL 拷回来的工作副本常常丢掉脚本的可执行位，此时会报
`permission denied: ./scripts/make-macOS-app.sh`，`chmod +x scripts/*.sh` 即可（仓库里的 git 记录
本身是带可执行位的）。

编译前需要注意：

- 需要 Xcode 命令行工具（`xcode-select --install`）。macOS 绑定由 `gpui_platform_apple` 的
  build script 用 **cbindgen**（纯 Rust）生成，不需要 libclang，也不需要设置任何 SDK
  环境变量。
- gpui 默认在编译期用 `metal` 编译着色器；`gpui-kit` 的 `gpui_platform` 依赖已经启用了
  `runtime_shaders`，改为运行时编译着色器，因此只装 Xcode 命令行工具（没有完整 Xcode 与
  Metal Toolchain）也能构建。

### Linux / WSL

需要 Rust 工具链、`pkg-config`、clang，以及 gpui 的图形依赖（不同发行版包名略有差异）：

```sh
# Debian / Ubuntu
sudo apt install build-essential pkg-config clang libclang-dev \
    libssl-dev libzstd-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
    libx11-xcb-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev \
    libglib2.0-dev libvulkan1 mesa-vulkan-drivers

# Fedora
sudo dnf install gcc-c++ pkgconf clang clang-devel openssl-devel libzstd-devel \
    libxkbcommon-devel wayland-devel libxcb-devel fontconfig-devel freetype-devel \
    glib2-devel vulkan-loader mesa-vulkan-drivers
```

二进制链接的是**编译它的那台机器**的 glibc，所以「在哪编」决定「能在哪跑」：CI 的产物在 Ubuntu
20.04 容器里构建，要求保持在 **glibc ≥ 2.31**（Ubuntu 20.04 及更新）；在更新的发行版上自己编，
要求就会抬到那个发行版的 glibc（22.04 → 2.35，24.04 → 2.39）。**不要把
`.github/workflows/build.yml` 里的 Ubuntu 版本或容器提高**：本机是 Ubuntu 20.04（glibc 2.31），
GitHub 用更高 glibc 编出的产物在本机跑不起来。

GPUI 的字体栈要求系统至少有一个常见无衬线字体（DejaVu Sans / Noto Sans / Ubuntu / Segoe UI 等）。
界面文案已经全部改为 ASCII（`X1`、`log10`、`>`），不依赖下标或几何符号；但如果容器里只有
Liberation 这类不在 GPUI fallback 列表中的字体，GPUI 会在启动时 panic（上游行为）。

打开/保存优先走 XDG Desktop Portal（`xdg-desktop-portal` + 桌面环境的 backend），主流桌面
环境默认已安装。SSH/X 转发、纯 X11 等没有 `XDG_CURRENT_DESKTOP` 的会话里，portal backend
常常连不上显示，程序会直接使用已安装的 `zenity` 或 `kdialog`。桌面会话里，程序会等待
用户完成选择，portal 明确报错时才自动回退。若 portal 卡住，可以用下面的环境变量强制使用辅助对话框。

可以用 `G3DATA_FILE_DIALOG=portal` 强制原生 portal，或 `G3DATA_FILE_DIALOG=fallback`
强制 zenity/kdialog。

WSLg 下程序会自动改走 X11（WSLg 的 Wayland 版本与后端不兼容）；需要时可强制
`G3DATA_DISPLAY=x11` 或 `G3DATA_DISPLAY=wayland`。

有些终端/SSH 会话会把 `DBUS_SESSION_BUS_ADDRESS` 导出成空字符串；zbus 会把它当成非法地址，
导致 Open/Save As 报 `ZBus Error: address error: invalid address`。程序启动时会清掉空值并
回退到 `$XDG_RUNTIME_DIR/bus`。

`File > Capture Screen…` 会按下面的顺序探测桌面自带的区域截图工具（它们多数正是
Screenshot portal 的前端），找到哪个用哪个：

```
gnome-screenshot → spectacle → flameshot → grim + slurp → scrot → maim
```

没装任何一款时会提示改用系统截图快捷键 + `File > Paste Image`。截图写入临时 PNG，
读入内存后立刻删除；截图前本窗口会最小化让开画面，结束后再恢复。

### Windows

建议使用 Rust stable（本轮 macOS 用 1.100.0），并安装 VS 2022 Build Tools 的「使用 C++ 的桌面开发」和 Windows SDK。`cl.exe` /
`link.exe` 不必在 PATH，rustc 会自己找。

- **`rc.exe`**：两处需要资源编译器 —— `gpui` 默认 feature `windows-manifest` 把应用清单
  编进 `gpui.lib`，本仓库的 `build.rs` 把图标与版本信息编进可执行文件。SDK 装了就自动找到，
  不在 PATH 也可以。
- **不要自己再嵌一份 manifest**：`gpui` 的清单已经包含 asInvoker、Common-Controls 6、
  `PerMonitorV2` DPI 感知和 Windows 10 `supportedOS`。再嵌一个同名清单会链接失败
  （`CVTRES: fatal error CVT1100: duplicate resource ... type MANIFEST`）。
- **不需要 fxc**：着色器在运行时编译，构建不依赖 `fxc.exe` / `GPUI_FXC_PATH`。
- 与 Linux 产物分开：

  ```powershell
  $env:CARGO_TARGET_DIR = "target-windows"
  cargo build -r
  ```

  产物是 `target-windows\release\g3data-rs.exe`。不需要 Linux 那批图形库。
- release 版是 **GUI 子系统**，双击不弹控制台；因此在终端里运行 `g3data-rs.exe --help`
  看不到输出，需要帮助时用 `cargo run -r -- --help` 或 debug 版。
- Windows 没有可用的框选截图链路，`File > Capture Screen…` 在菜单里是**灰色**的、快捷键
  也不绑定；用 `Win+Shift+S` 截图后 `Ctrl+Shift+V` 粘贴即可。空窗口提示同样不会提到这一项。
- EPS/PS 可选装 Ghostscript。安装程序里的可执行名是
  `gswin64c.exe` / `gswin32c.exe`，程序会在 PATH 和 `%ProgramFiles%\gs\*\bin` 里查找它们
  （也接受 `gs.exe`）。
- **打包**：`.\scripts\make-windows-app.cmd`（推荐）或 `.\scripts\make-windows-app.ps1` 生成
  免安装目录与 `.zip`（`-NoBuild` 只打包、`-NoZip` 不压缩、`-Features gpui-fast` 打可选引擎、
  `-Offline` 用本地依赖缓存）。目录里**只有一个 `g3data-rs.exe`**，没有 README、没有许可
  文本；脚本会自检 GUI 子系统和版本资源。产物没有签名，见上文 SmartScreen 说明。
- **如果 `.ps1` 报「在此系统上禁止运行脚本」**：Windows 客户端默认的执行策略是 `Restricted`，
  它在加载前就拦掉所有 PowerShell 脚本（和文件是否来自网络无关）。`.cmd` 包装器已经用
  `-ExecutionPolicy Bypass` 只对那一个进程放行，所以直接用 `.cmd` 即可；想用 `.ps1` 时：

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\make-windows-app.ps1
  # 或者只对当前用户放开本地脚本（不需要管理员，改一次以后都有效）
  Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
  ```

- **`cargo test -r --test snapshot` 需要一个额外的 dev-dependency**（`Cargo.toml` 里
  `gpui_renderer_wgpu`）：GPUI 平台层在 Windows 上没有提供离屏渲染器，测试自己建一个 WGPU
  renderer。没有它这个测试会 panic（`no HeadlessRenderer configured`）。

## 图标与桌面集成

三个平台显示的是同一幅图，只是格式不同：macOS 用 `assets/g3data.icns`，Windows 用
`assets/g3data.ico`，Linux 用 `assets/icons/hicolor/` 下的 PNG。后两者是从 `.icns` 里的
1024×1024 图像重新采样出来的，改了图就跑一遍：

```sh
./scripts/make-platform-icons.sh           # 需要 ImageMagick 7；解 .icns 还要 macOS 的 iconutil
./scripts/make-platform-icons.sh icon.png  # 在 Windows / Linux 上改用一张 1024×1024 PNG
```

| 文件 | 用途 |
| --- | --- |
| `assets/g3data.ico` | Windows 图标：16/24/32/48/64/128/256 七个尺寸，256 是 PNG 条目，其余是带 AND 掩码的 32 位 DIB |
| `assets/icons/hicolor/<N>x<N>/apps/g3data-rs.png` | freedesktop 图标主题，16…512 |
| `assets/g3data-rs.desktop` | 应用菜单项：`Icon=g3data-rs`、`Exec=g3data-rs %f`、`StartupWMClass=g3data-rs` |

### Windows：.exe 的图标与版本信息（已自动嵌入）

资源管理器、任务栏和 Alt+Tab 读的是可执行文件里**嵌进去**的资源，光把 `.ico` 放在旁边不够。
本项目的 `build.rs` 已经做了这件事：Windows 目标下它生成一份 `.rc`，把 `assets/g3data.ico`
和一个 `VERSIONINFO`（文件版本、产品名、GPL-2.0-or-later 版权）编进 `g3data-rs.exe`。
装完可以这样确认：

```powershell
[System.Diagnostics.FileVersionInfo]::GetVersionInfo(".\g3data-rs.exe") |
    Select-Object FileVersion, ProductName, FileDescription
```

macOS / Linux 上 `build.rs` 编译成空操作（用 `CARGO_CFG_TARGET_OS` 判断目标，而不是
`#[cfg(windows)]`——`build.rs` 是给**宿主机**编译的，交叉编译时后者不成立），所以不用为它装
任何额外依赖。应用清单（DPI 感知、Common-Controls 6）由 `gpui` 提供，本项目**不**重复嵌入：
同名资源会链接失败。

如果要用安装包（Inno Setup / NSIS），它们也可以直接引用 `assets/g3data.ico` 作为快捷方式图标。

### Linux：二进制压缩包 与 AppImage 压缩包

```sh
./scripts/make-linux-app.sh                  # 构建 release 并打包
./scripts/make-linux-app.sh --install        # 直接装进 ~/.local
./scripts/make-linux-app.sh --features gpui-fast
```

默认产物是两个压缩包，每个里面只有一个能跑的东西：

- `dist/g3data-rs-<version>-linux-<arch>.tar.gz`：**cargo 的原始产物** —— `target/release/g3data-rs`
  这一个可执行文件。`tar -xzf` 解出来直接跑，参数照旧。
- `dist/g3data-rs-<version>-linux-<arch>.AppImage.tar.gz`：**AppImage** —— 单个可执行文件，里面
  还带着 `.desktop` 和图标集，不需要安装。压成 tar.gz 是为了让可执行位在那些不保留 Unix 权限的
  下载/解压流程里不丢；CI 里装了 `appimagetool`，所以每个 release 都有。属于**瘦包**，系统库
  （GTK/Vulkan/X11/Wayland 等）仍由主机提供。

`dist/g3data-rs.AppDir/` 是中间产物（`appimagetool` 需要一棵带 `AppRun`、`usr/bin/g3data-rs`、
`.desktop` 和图标集的目录树），会留在 dist 里但不作为交付物。机器上没有 `appimagetool` 时，
只产出二进制压缩包。

`--features gpui-fast` 的产物名带后缀，但它和正式版共用 `app_id` / 桌面项，`--install`
会覆盖正式版的入口。

`--install` 会把二进制、`.desktop` 和 16–512 的全部 hicolor 图标装进 `--prefix`
（默认 `~/.local`），并尽量刷新图标/桌面数据库；需要系统级安装时：

```sh
cargo build --release
sudo ./scripts/make-linux-app.sh --no-build --install --prefix /usr/local
```

### Linux：手动安装图标与 .desktop

不想用脚本时，也可以手动复制（脚本做的就是这些步骤）：

```sh
install -Dm755 target/release/g3data-rs ~/.local/bin/g3data-rs   # 保证在 PATH 里
for s in 16 24 32 48 64 128 256 512; do
    install -Dm644 "assets/icons/hicolor/${s}x${s}/apps/g3data-rs.png" \
        "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/g3data-rs.png"
done
install -Dm644 assets/g3data-rs.desktop "$HOME/.local/share/applications/g3data-rs.desktop"
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
```

系统级安装把 `~/.local` 换成 `/usr/local`（配合 `sudo`）。窗口的 `app_id` 就是 `g3data-rs`
（`src/lib.rs` 的 `WindowOptions`），和 `.desktop` 的 `StartupWMClass`、文件名一致，任务栏和
Alt+Tab 才会用这张图标而不是通用齿轮。装完图标不生效时注销重登一次，让桌面重新扫图标主题。

## 矢量图（PDF / PostScript / EPS / SVG）

GPUI 只能绘制位图。PDF、SVG、PS 和 EPS 均有内置渲染器，无需额外安装软件。

| 格式 | 渲染方式 | 外部依赖 |
| --- | --- | --- |
| PDF | 内建 `hayro`（纯 Rust PDF 光栅器），第一页、白底 | 无 |
| SVG | 内建 `resvg` / `usvg` | 无 |
| PS / EPS | 内置 `stet`，自带字体 | 无 |

Windows 上 `convert` 会跳过系统目录里的同名磁盘工具（见下文细节）。

内建渲染失败时（文件损坏、用了不支持的 PDF 特性）才会退回到下面这张外部转换器表，用第一个成功的：

| 格式 | 依次尝试 |
| --- | --- |
| PDF | `pdftocairo` → `pdftoppm` → `mutool` → `gs` → `sips` |
| PS / EPS | `gs` → `magick` / `convert` → `sips` |
| SVG | `rsvg-convert` → `magick` / `convert` → `inkscape` |

每个文档使用独立的 stet 解释器，禁用主机文件访问，解释时间上限为 5 秒，PostScript 虚拟机预算为 128 MiB。内置渲染限制为单边 16,000 像素、总计 6,400 万像素。外部工具有各自的限制。设置 `G3DATA_VECTOR=external` 可跳过所有内置渲染器，方便对照。

```sh
# EPS/PS 可选后备工具
brew install ghostscript          # macOS
sudo apt install ghostscript      # Debian / Ubuntu
sudo dnf install ghostscript      # Fedora
```

Windows 上装完 Ghostscript 不用手动配 `PATH`：程序会在 `%ProgramFiles%\gs\*\bin` 里找
`gswin64c.exe` / `gswin32c.exe`（PATH 里的 `gs.exe` 也接受）。
空窗口始终列出 PostScript / EPS。内置 stet 渲染器不依赖 Ghostscript；
`G3DATA_VECTOR=external` 只改变实际加载时使用的渲染路径。

细节：

- 起手渲染 **150 dpi**（屏幕级）：A4 页面约 1240×1754 像素，解码成 RGBA 约 8.7 MB，
  打开快、内存占用低。
- **清晰度靠“按需重渲染”，不靠起手堆分辨率**：一个图像像素被拉伸到超过一个物理像素时
  （放大，或者图本身比窗口还小），矢量页就在后台按当前需要重新渲染，约几百毫秒后换上更清晰
  的版本，画面大小和标定点都不动。上限是 64 百万像素 / 单边 12000 像素 / 1600 dpi —— A4
  大约能到 1000 dpi，再多就要占几百 MB 内存。命令行 `-s 2` 在打开时按倍数提高渲染
  分辨率；平时直接用 View zoom 放大，程序会自动补上对应分辨率。
- **只渲染第一页**：g3data 一次只处理一张图，原版也没有多页的概念。多页 PDF 请先拆分。
- PDF 按页面尺寸渲染（用户空间 72 dpi，所以请求的 dpi 直接变成缩放倍数）。
- SVG 没有页面物理尺寸，按 **8 英寸宽**折算像素（150 dpi 即 1200 px），所以和 PDF 一样
  能随缩放补分辨率。
- SVG 里的 `<text>` 用**本机系统字体**排版：`usvg` 的字体库默认是空的，程序在第一次渲染时
  扫描一次系统字体（之后复用），所以坐标轴刻度和图例文字不会丢；某个字体不存在时按 SVG 的
  通用族名（serif / sans-serif）回退。
- `sips` 是 macOS 自带的**最后兜底**，只能按页面自身的 72 dpi 出图（A4 约 595×842），
  精度偏低。PDF 与 EPS/PS 都可能落到它；只要某个外部转换器**已安装并运行过**（即使失败），
  就不会再用 `sips` 偷偷降质，而是直接报错，免得给用户一张糊图还看不出原因。
- **从 Finder 双击 `.app` 启动**时，进程继承的 `PATH` 通常只有 `/usr/bin:/bin` 一类，
  不含 Homebrew 的 `/opt/homebrew/bin`，Ghostscript / ImageMagick 会被误判成"没装"，
  于是静默退化到 `sips`。程序因此会额外在常见安装前缀（Apple Silicon / Intel Homebrew、
  MacPorts、Linuxbrew）里查找转换器，双击启动和终端启动看到的是同一套工具。
- 出错时会说清楚是哪一环失败：**内置渲染器拒绝了这份文档**就给出它的原因（例如
  `could not be parsed`），再提示可以装什么外部转换器；**装了但渲染失败**会说文件可能损坏或
  用了不支持的特性。只看到「no converter was found」说明一个外部转换器都没找到。
- **PDF/SVG 不写任何临时文件**：内置渲染器直接交出 RGBA 像素，省去 PNG 编码和解码。所以在
  `%TEMP%` 不可写、或容器里 `/tmp` 只读的环境下，PDF/SVG 照样能打开（这是修过的一个真实
  问题：早期版本会把 PNG 写到系统临时目录，写不进去就把 PDF/SVG 全判成失败，而 PNG/JPG
  不受影响）。只有外部转换器（Ghostscript、`pdftocairo` 等）仍需临时文件，成功后会立刻读回
  内存并删除。
- Windows 上 ImageMagick 6 的 `convert` 与系统自带的 `C:\Windows\System32\convert.exe`
  （FAT→NTFS 磁盘工具）同名，程序会跳过后者，不会把 EPS 交给磁盘工具再把「没装 Ghostscript」
  误报成「文件损坏」。

## 运行

```sh
g3data-rs [OPTIONS] [FILE]...
```

命令行选项与原版基本一致（`-e` 已移除，见下文）：

| 选项 | 说明 |
| --- | --- |
| `-w`, `--width <W>` | 图像最大宽度，超出的图像按此缩放 |
| `-h`, `--height <H>` | 图像最大高度（注意：`-h` 在这里是高度，不是帮助） |
| `-s`, `--scale <S>` | 按比例缩放图像 |
| `--lgx` / `--lgy` | X / Y 轴使用以 10 为底的对数刻度（旧名 `--lnx` / `--lny` 仍作别名可用） |
| `--x0 --x1 --y0 --y1` | 预设控制点的数值（仍需在图上点出位置） |

每种包装形态都能接同样这些参数，因为它们最后跑的都是同一个二进制：

```sh
./g3data-rs-0.3.3-linux-x86_64.AppImage graph.png          # Linux 单文件
./g3data-rs-0.3.3-linux-x86_64.AppImage --help
./g3data-rs-0.3.3-linux-x86_64.AppImage --lgx --lgy --x0 0 --x1 10 fig.pdf
g3data-rs.exe graph.png                                    # Windows
```

AppImage 就是个普通可执行文件，它的 `AppRun` 是 `exec …/usr/bin/g3data-rs "$@"`，所以选项、多个
文件、`--help` 都原样传进去（运行需要 FUSE；没有就用 `APPIMAGE_EXTRACT_AND_RUN=1`）。

macOS 的 `.app` 是目录，shell 不能直接执行，要跑里面的可执行文件——那是同一个二进制：

```sh
./g3data-rs.app/Contents/MacOS/g3data-rs graph.png     # 完整 argv，输出留在终端
open -n -a "$PWD/g3data-rs.app" --args graph.png       # 按真正的 app 启动（没有终端输出）
```

只写 `open` 是让 LaunchServices 启动 bundle，**不会**转发参数；要用 `--args`，并且加 `-n` 强制新
进程，否则已有实例时参数会被静默丢掉。想看 `--help` 或任何输出，就用 `Contents/MacOS` 那种写法。

## 操作方式

快捷键在 macOS 上使用 `Cmd`，在 Linux / Windows 上使用 `Ctrl`；下文统一写作 `Ctrl/Cmd`。

菜单：File（Open `Ctrl/Cmd+O`、Paste Image `Ctrl/Cmd+Shift+V`、
Capture Screen… `Ctrl/Cmd+Shift+C`、Save As `Ctrl/Cmd+Shift+S`、Close Image、
Close `Ctrl/Cmd+W`）、
View（Zoom in `Ctrl/Cmd++`、Zoom out `Ctrl/Cmd+-`、Fit to window `Ctrl/Cmd+0`、
Full Screen `F11`）、Help（About）。三个左栏面板常驻，没有隐藏开关。

| 操作 | 效果 |
| --- | --- |
| 左键点图 | 记录一个数据点（或放下待定的控制点） |
| `方向键`（鼠标停在图上时） | 微调取点准星：100 % 及以上每次 1 个图像像素，缩小时每次至少 1 个屏幕像素；准星出现后左键落在准星上而不是鼠标位置，移动鼠标即恢复。轴值输入框有焦点时方向键仍是移动光标 |
| `空格` / `回车`（准星已激活） | 在准星位置取一个点，等价于左键点准星，不用碰鼠标；控制点待定时则落下那个控制点 |
| 中键点图 | 依次放置 X1、X2 控制点 |
| 右键点图 | 依次放置 Y1、Y2 控制点 |
| `Alt+1 … Alt+4` | 待定要放置的控制点 |
| 把图片或矢量文档拖进窗口 | 空窗口直接打开该文件；已有图像时新开一个窗口 |
| `Ctrl/Cmd+Shift+V` / File > Paste Image | 把剪贴板里的图片作为新图像打开 |
| `Ctrl/Cmd+Shift+C` / File > Capture Screen… | 调系统截图工具框选屏幕，松开鼠标后直接开始抠点 |
| 滚轮 / `Shift`+`方向键` / `PageUp`、`PageDown` / `Home` | 滚动图像（不带 `Shift` 的方向键用于微调准星） |
| `Ctrl/Cmd` + 滚轮 | 以光标为中心放大 / 缩小（1 % – 800 %） |
| `Ctrl/Cmd` + `+` / `-` / `0` | 放大 / 缩小 / 回到“整张图可见” |
| 拖动滚动条 | 滚动图像；点击滚动条空白处翻页 |

左栏依次是：Remove 按钮、Zoom area（跟随光标放大 4 倍，中心有一道半透明十字准线，
横竖贯穿整个取景框，交点就是光标所指的那个像素）、**Sort output points**（决定导出的
数据点按哪个轴排序，三个短选项 `None` / `By X` / `By Y` 排在同一行；下面的 `View` 把已抠出
的点列成表格（见下），`Save As…` 按钮点一下即可导出，与 `File > Save As…` 完全等价）、
View zoom。右上是 Axis points 与 Processing information，后者在 Number of points 下方有
`log10 x` / `log10 y` 两个复选框，勾选后该轴按以 10 为底的对数刻度换算（命令行对应
`--lgx` / `--lgy`）。

几点使用细节：

- **对数轴以 10 为底**：`log10 x` / `log10 y` 复选框（命令行 `--lgx` / `--lgy`，旧名
  `--lnx` / `--lny` 仍作别名兼容）把该轴按常用对数换算。插值时底数会在正反变换中抵消
  （`v = v₁·(v₂/v₁)^t`），因此数值与原版 C 的 `log()`/`exp()` 完全一致；统一写成 `log10`
  只是为了让界面标注、选项名和实现不再互相矛盾（`ln` 容易被误读成自然对数）。
- **不从文件开始也能抠点**：`File > Paste Image`（`Ctrl/Cmd+Shift+V`）直接读剪贴板里的图片；
  `File > Capture Screen…`（`Ctrl/Cmd+Shift+C`）先让本窗口让开，再交给系统截图工具框选，
  松开鼠标后立刻把选区载入。空窗口就地显示，已有图像时新开一个窗口，与 File > Open 一致。
  这类图像没有源文件：标题显示 `Pasted image` 或 `Screenshot`，放大时不会触发矢量页的重新
  渲染（截图本身就是位图），`Save As` 的默认目录回退到用户主目录。macOS 用
  `/usr/sbin/screencapture -i -s -c -x`（只允许框选、送剪贴板、静音），若被系统拦截需在
  「系统设置 > 隐私与安全性 > 屏幕录制」里授权；Linux 见上文的工具探测列表。取消框选会
  安静地回到原窗口，不弹错误。Windows 上 `Win+Shift+S` 截的图能直接粘：框架自带的剪贴板
  只认 PNG/GIF/JFIF/SVG，Windows 截图工具发布的却是 `CF_DIB`，所以程序会自己再读一次
  `CF_DIB`/`CF_DIBV5`（见 `src/clipboard_image.rs`）并转成 PNG。一个已知限制：macOS 的
  剪贴板同时含文本和图片时（例如从网页直接复制图片），框架只会读到文本，`Paste Image`
  会提示没有图片；改用系统截图，或把图片存成文件后 `Open…` 即可。
- **File > Close Image 只关图片、不关窗口**：当前图像、四个控制点、已取的数据点和读数会一并
  清空，窗口回到刚启动时的 "No image loaded" 状态，标题变成 `g3data-rs - no file`。之后再用
  File > Open 会在**同一个窗口**打开新图（而不是另开一个窗口），拖入文件也一样。
  `File > Close`（`Ctrl/Cmd+W`）仍然是关闭整个窗口。
- **Remove all points** 清除已取的数据点，保留四个轴标定点和对应的刻度值。没有数据点时按钮置灰。
- **文件在后台加载**。通过命令行、打开对话框或拖放载入文件后，图像会在加载完成时适应窗口。
- **图像会自动适应窗口**：打开（或拖入）图片时按窗口大小等比缩小，整张图一眼可见；比窗口还
  小的图保持 1:1 不放大。之后可随时用 `Ctrl/Cmd`+滚轮或 `+`/`-` 放大，`0` 回到适应窗口。
- **View zoom 里的 100 % 就是“整张图刚好铺满窗口”**，不是原始像素的 1:1。以它为基准，数字在
  重新渲染分辨率时不会跳变——看到的一直是同一个大小。左栏底下有 `−`、`+`、`Fit` 按钮。
- **矢量图放大后会自动变清楚**：一个图像像素被拉伸到超过一个屏幕物理像素时（Retina 上大致是
  放大到 100 % 以上），程序会在后台把 PDF/EPS/SVG 重新渲染成更高分辨率，再替换掉内存里的
  显示位图。标定点和数据点的文档坐标保持稳定，导出读数也保持一致。
- **选择待放置的标定点时，焦点会移到图像**。点 Set point 按钮或按 `Alt+1 … Alt+4`，
  当前数值框的插入符就会消失。到图上点完位置后，对应的数值框会自动获得焦点并全选，直接输入即可。
- **Processing information 会按需切换科学计数法**：日常量级沿用原版的 `%.5f`
  （`12.34568`），数值小于 `1e-4` 或大于等于 `1e6` 时改用科学计数法，避免出现 `0.00000`
  或一长串零：`1e-6`、`2.3456e7`、`1.3e-32`。尾数最多 5 位小数并去掉多余的 0。
- **透明背景会自动铺白**：带 alpha 的 PNG/GIF 等先与白色合成再显示，否则灰色视口会从图里透
  出来，细曲线几乎看不见。合成发生在缩放之前，也不会在缩放时引入黑边。
- **坐标轴标定有效后才能保存和看表**。请放好四个参考点，并为每条轴输入两个不同的有限数值。
  对数轴的数值必须为正。同一轴上的两个参考点须分开，两条轴也须有足够的夹角。
  Save As 和 View 会先检查标定，再检查是否已经取点。
- **View 会打开一个独立的数值表格窗口**：表格用 `gpui-component` 的 `DataTable` 实现，表头
  `x` / `y` 两列，每个数据点一行。两列按表格实际拿到的宽度均分，窗口拉宽数值区域跟着变宽，
  右边不会留一片空白；列宽总是刚好填满，所以也不需要横向滚动条。
- **小数位数由取点精度决定**，不是写死的有效数字：取点误差按「半个像素 × 数值梯度」算（线性
  竖直轴上正好是半个像素的数值量，与原版 `CalcPointValue` 那段对角线取样给出的数字一致），
  每行每列保留到**比误差首位再高一位**——误差 `±0.004` 就显示到 `0.0001`，`±0.064` 就显示到
  `0.001`。对数轴的误差随量级变化（每个十倍程一位），所以每一行按自己那一像素算，不会出现
  "高量级那几行全是噪声数字"的情况。取不到误差时（退化变换）退回 8 位小数。
- 表格下方**同一行**排布两个设置：左边 **Sort data:**（`None` / `By X` / `By Y`），右边
  **Format:**（`Scientific` / `General`）。`Scientific` 是固定的科学计数法（`1.2345e0`），
  `General` 是 `%g` 风格（`12.345`、`12.000`、`-34532.000`、`1.2340E24`，整数值保留小数点，
  量级过大或过小时才用 `E` 指数）。数值使用主题的等宽字体并右对齐，两种格式都按各读数的精度补齐小数末尾的零。
- **`Sort data` 的三个选项与主窗口的 Sort output points 是同一个设置**：在哪个窗口点，
  另一个窗口都会同步，主窗口的 `Save As…` 也随之按同样的顺序导出。
- 表格窗口下方还有 `Save As…`、`Copy table` 和 `Delete` 三个等宽按钮，居中排布：第一个的导出
  格式、默认目录、扩展名规则与主窗口完全一致；`Copy table` 把整张表（含表头）以制表符分隔放进
  剪贴板，粘到电子表格或 Origin 里正好分成两列，数字按当前选定的格式与精度复制。
- **选中一行，主图中的对应点会从红色小方块变为红色双圆环**。圆心透明，缩放时圆环的屏幕尺寸保持不变。
  选中另一行时圆环随之移动。取消选择、改变排序或关闭数值窗口后，标记恢复为小方块。
- **在表格里点一行选中它，`Delete` 会把那个点同时从主窗口删掉**（选中的行有高亮，没选中时
  按钮是灰的）。删到最后一个点后，这个窗口会自己关掉，因为已经没有可看的内容了。窗口
  不阻挡主窗口（可以一边看表一边继续取点），主窗口里增删点或改标定时表格会实时跟着变；
  关掉主窗口时它也一起关闭，单独 `Ctrl/Cmd+W` 只关它自己，再点 `View` 会重新打开
  （复用同一个窗口，不会叠出第二个）。
- **Save As 按扩展名选择输出格式**，数字统一用 `%.12g` 精度，每行一个点：

  ```
  x  y              # .txt / .dat 等，原版格式（空格分隔）
  x,y               # .csv：首行是表头 x,y，逗号分隔
  ```

  另外支持 `.npy`：写出 NumPy 1.0 格式的 float64 数组，形状 `(n, 2)`，`np.load(f)` 得到
  `(x, y)` 两列，可直接 `data[:, 0]`、`data[:, 1]` 取用。

## 与原版的差异

这里只记「为什么这么做」和实现层面的取舍；功能有无请看上面的对照表。为了在不依赖 GTK 的前提
下保持外观和手感，以下几处是等价的替代实现或新增的便利功能：

- **四点标定使用仿射变换。** X1、X2 的连线定义 X 轴，Y1、Y2 的连线定义 Y 轴。两轴可整体
  旋转，也可以斜交。求 X 时，沿平行于 Y 轴的方向把取点投到 X 轴上，再由 X1、X2 的标定值
  换算；求 Y 时交换两轴。原版 C 已能处理许多斜交情形，但公式分别除以 X 轴的水平分量和
  Y 轴的垂直分量。图表旋转 90° 后，两轴仍然正交，这两个分量却都为零。Rust 版改用二维
  行列式求解，并拒绝平行或近乎平行的轴。

- 控件来自 `gpui-component`：菜单栏是三枚带下拉菜单的 `Button`（菜单项的动作、快捷键提示、
  禁用态与勾选态都由组件生成），轴值输入框是 `Input`/`InputState`，复选框、单选框分别是
  `Checkbox`、`RadioGroup`，About 与错误提示用 `Dialog`/`AlertDialog`，数值窗口用 `DataTable`。
  `src/theme.rs` 把这些组件的设计 token 映射到 GTK2 的灰调配色并圆角收到 3px。组件的字号
  由窗口 rem 决定，本项目把 rem 设成 **14**，于是组件统一的 `Size::Small` 档就是
  `text_sm ≈ 12.25 px`（菜单项、按钮、复选框、输入框、表格单元格），与本窗口自绘部分的
  12 px 一致；按钮再显式补到原版的 23 px 行高与左右 8 px 内边距。**不要**把 rem 设成 12：
  那会让 `text_sm` 掉到 10.5 px、`text_xs` 掉到 9 px，是之前菜单/复选框过小的原因。
  仍然自绘的只有图像视口本身：图片、控制点/数据点标记、缩放镜和滚动条，这些都是纯画布内容。
  单选按钮（`None` / `By X` / `By Y`、`Scientific` / `General`）的文字再比标题小一档
  （`OPTION_FONT_SIZE` = 11 px），让 `Sort data:`、`Format:`、`Sort output points` 这些标题
  保持视觉主位。
- 打开/保存使用系统原生对话框（macOS 的 `NSOpenPanel`/`NSSavePanel`、Windows 的
  `IFileDialog`、Linux 的 XDG portal 或 zenity/kdialog），原生对话框不支持附加控件。原版放在
  "打开图像"对话框里的 **Scale image** 输入框已去掉：它做的重采样与 View zoom 完全等价
  （同一个位置、同一张图，看到的像素一样），留着只会让两套缩放互相干扰。缩放统一由 View
  zoom 负责，左栏底下给了 `−` `+` `Fit` 三个按钮，键盘快捷键和鼠标滚轮同样可用。命令行
  `-s` 仍按原版语义在打开时缩放位图。
- 去掉了原版的 **Value errors / Include errors** 导出列：导出现在只有 `x y` 两列，`-e`
  选项一并移除。那个误差估计本身没有丢——它被用来定表格里小数该留几位（见上文「View」），
  因为"这个读数能信到哪一位"正是它唯一可靠的用途；把它当数据误差写进文件反而会误导。
- 全屏使用系统原生全屏，而不是 GTK 的无边框最大化。
- 文件对话框没有扩展名过滤（原版用 `gdk_pixbuf` 支持的格式过滤，GPUI 的
  `prompt_for_paths` 没有提供扩展名/UTI 参数，三个平台的原生对话框也都没传过滤条件）；
  解码使用 `image` crate，支持 png/jpeg/gif/bmp/tiff/webp/ico/pnm/tga，另外可通过外部转换器
  打开 pdf/ps/eps/svg（见上文「矢量图」）。因为对话框不会替用户补后缀，保存格式按**扩展名**
  决定：`.csv` 带表头、`.npy` 是 NumPy float64 数组、其它一律是原版的空格分隔文本——所以
  不带后缀保存得到的是纯文本，这是可以与原版对齐的行为，不是丢失格式。
- 原版打开图片固定 1:1 显示，也没有缩放；这一版首次打开时自动缩放到适合窗口，并支持
  `Ctrl/Cmd`+滚轮、`+`/`-`/`0` 缩放，矢量图放大时还会自动提高渲染分辨率。原版也没有
  拖放打开和"点完控制点自动聚焦数值框"，这两项是新增的。
- 原版 X/Y 读数固定 `%.5f`，极小/极大值会退化成 `0.00000` 或很长的数字；这一版在
  `1e-4 ≤ |v| < 1e6` 之外改用科学计数法（见上文）。导出的数据文件仍是原版的 `%.12g`，未改动。
- 原版把 GdkPixbuf 直接画到绘图区，透明像素会露出窗口背景；这一版先合成到白底。
- 新增**方向键微调取点位置**：鼠标停在图上时，按方向键移动准星（100 % 及以上每次 1 个图像
  像素，缩小时每次至少 1 个屏幕像素；系统指针会临时隐藏，图上显示一条细十字准星），左键或
  空格/回车都在准星位置落点，不用碰鼠标，移动鼠标即恢复；滚动图像改用 `Shift`+方向键。
  适合先粗调再逐像素对准数据点中心。
- 原版没有"只关图片不关窗口"的操作；这一版在 File 菜单加了 **Close Image**，清空图像与全部
  标定/取点后保留窗口，方便接着处理下一张图。Zoom area 也加了一道半透明十字准线，横竖贯穿
  取景框，交点正是光标所指的像素，配合原有的红色中心标记更容易对准数据点。
- 原版只能从文件加载图像；这一版新增 **Paste Image** 与 **Capture Screen…**：剪贴板图片和
  屏幕框选截图走同一套内存解码路径，后续标定、取点、导出完全一致。图像没有源文件时
  `Save As` 默认落在用户主目录。
- 原版左栏有 "Logarithmic scales"（长文案的两个复选框）和 "Point ordering"，View 菜单里还有
  隐藏这三个面板的开关（`F5` / `F6` / `F7`）。这一版把对数轴开关精简成 `log10 x` / `log10 y` 并移到
  右上读数旁，排序改叫 **Sort output points** 且下方直接放导出按钮；面板改为常驻，去掉了
  相应的菜单项和快捷键。
- 原版没有查看已取点数值的界面；这一版在 Sort output points 里加了 **View**，另开一个窗口用
  表格列出所有点的 x / y，表下可切换数字格式（科学计数法 / `%g` 风格）、排序、导出、把整张表
  复制到剪贴板，或选中某一行直接删掉那个点。整窗控件（表格、单选框、按钮、错误条）都来自
  `gpui-component`。
- macOS 版建议使用 `scripts/make-macOS-app.sh` 生成的 `g3data-rs.app`（见上文），否则直接双击
  可执行文件会连带打开一个终端窗口。

## 测试

在项目根目录运行以下基准，保持 `G3DATA_VECTOR` 未设置。每个样本分别在 150、300、600 DPI
下预热一次，再测 11 次取中位数。实测结果、样本范围和限制见 [PORTING.md](PORTING.md)。

```sh
cargo bench --locked --bench vector
cargo bench --locked --bench eps -- target/eps-comparison
```

EPS 基准需要 PATH 中的 `gs`。两个样本均随仓库提供，默认将 Gnuplot 和 Matplotlib 的对照图写入
`target/eps-comparison`，可在 `--` 后指定其他目录。PDF/SVG 基准仅在指定目录时保存原始 BGRA 像素。
Cargo 默认使用 bench 配置。若要复现 [PORTING.md](PORTING.md) 中的开发配置，在 `--bench` 前加 `--profile dev`。

单元测试和静态检查可单独执行。

```sh
cargo test --locked -r --lib
cargo clippy --locked --all-targets -- -D warnings
```

2026-12-09 的 Linux 复跑在 `src/window_view.rs` 报过 1 个 `needless_range_loop`（四个标记角点的
循环）；该循环已改成直接遍历标记，2026-12-10 与 2026-12-18 的 macOS、Linux 复跑均零警告
（2026-12-18 两种引擎都跑过）。`cargo build -r` 本身没有警告。换 Rust 版本后要重跑 clippy，lint 会变。

`src/model.rs` 的单元测试覆盖仿射标定（包括旋转 90° 与平行轴）、对数轴、完整有限数值
解析、读数格式化、排序和导出格式。`src/vector/`
有矢量格式识别、参数替换、转换器探测、Windows Ghostscript 可执行名、Windows 系统目录里的
同名磁盘工具不会被当成 ImageMagick、错误文案的第一句必须是内置渲染器的原因、**进程内渲染**
（用仓库里的 `tests/fixtures/example_figure.pdf` 和一个临时 SVG，检查分辨率随 dpi 提高）以及
「渲染一页不会在临时目录留下文件」的测试；
`src/image_doc.rs` 有透明底合成到白底、内存解码（无路径图像、缩放、坏数据）的测试；
`src/clipboard_image.rs` 用一段手写的 2×2 DIB 测试剪贴板位图解码（含自下而上的行序）；
`src/screenshot.rs` 的结果分类改用纯值 `Run`，因此在没有 `sh` 的 Windows 上也能跑；
`src/window_view.rs` 有剪贴板条目识别与默认保存目录的测试。
系统截图仍然依赖外部工具，不做自动化测试。

`tests/snapshot.rs` 是离屏界面测试：它用 GPUI 的 headless 平台和平台离屏渲染（macOS 用
Metal、Linux 用 WGPU、Windows 自己建一个 WGPU renderer）打开真实窗口、模拟点击/按键，并把
每一帧存成 PNG，用来在看不到屏幕的环境（CI、无显示器的会话）里检查界面。不设
`G3DATA_SNAPSHOT_DIR` 时它什么都不做；测试必须 `harness = false` 在平台主线程运行：

```sh
G3DATA_SNAPSHOT_DIR=/tmp/g3shots cargo test -r --test snapshot
```

Windows：`$env:G3DATA_SNAPSHOT_DIR="$env:TEMP\g3shots"`。两个前置条件：Linux 需要可用的
Vulkan（WSL 里是 lavapipe）；**系统剪贴板里不要放图片**——`keys-*` 场景用「粘贴空剪贴板会弹
提示」来证明快捷键到了处理函数，剪贴板里已有图时该场景会打印 `keys: skipped` 并跳过。

它依次渲染空窗口、带图片的窗口、三份菜单、About/错误对话框、方向键准星、五种输入格式
（PNG / JPEG / PDF / SVG / EPS）、Values 表格窗口、在 Values 里选中一行后的主窗口（另存一张
标记的放大裁剪），以及把同一个表格窗口拉到 420 px 和 860 px 宽的两帧，并断言
「Help > About 打开对话框」「Ctrl/⌘+Shift+V 触发粘贴动作」「View 打开表格窗口」「每种格式
都能打开、不弹错误对话框」「View zoom 的 `-` 和 `+` 两个按钮一样大」「按方向键出现准星、
`空格`/`回车` 在准星处落点、移动鼠标后准星消失」「选中一行后该点画出双圆环，且不遮住测量
像素」「表格的两列跟着窗口宽度走」，以及连续 resize 后固定元素不移动。
Windows 上这些断言同样全部通过，但 PNG 里**没有文字**（见上文「已知限制」第 3 条），所以它
不能当 Windows 的文字回归基线。

构建时还可以按需切换到 GPUI Kit 的另一套引擎（`gpui-fast`），代码与导入完全不变：

```sh
cargo run --release --features gpui-fast      # 直接用
./scripts/make-macOS-app.sh --features gpui-fast    # 打包成 dist/g3data-rs-gpui-fast.app
```

引擎只是 feature flag，同一套命令跑同一份代码：`cargo test -r --features gpui-fast --lib` 与
`G3DATA_SNAPSHOT_DIR=… cargo test -r --features gpui-fast --test snapshot`。最近的结果：
macOS 与 Linux 2026-12-18 均为 73/73，46 张快照全部通过；各平台上 45 张与默认引擎逐字节相同，
`keys-1-paste.png` 只有对话框 OK 按钮外的蓝色焦点框不同（默认引擎画，`gpui-fast` 不画）。
Windows 2026-12-19 为 74/74，46 张快照全部通过；43 张与默认引擎逐字节相同，差异是
`keys-1-paste.png` 与两个 About 对话框帧（1,552 / 1,902 / 1,902 个像素，最大单通道差
97 / 48 / 48）。WSL 2026-12-19 为 73/73，46 张快照全部通过；但两引擎只有 8 张逐字节相同，
其余 38 张有文字渲染差异（最大单通道差 228，原因尚未定位）。此前的 2026-12-10 macOS 为 67/67，
44 张快照与默认引擎逐字节相同；Linux X11 2026-12-09 的 `gpui-fast` 为 65/65 + 44 张，其中
About 两帧各差 1 个像素（单通道差 1）、其余 42 张逐字节相同。2026-12-06 有一次冷跑在全部断言
通过后退出时 SIGSEGV，之后复跑均正常。CI 不覆盖这套引擎；macOS、Linux X11、Windows、WSL
四个环境均已实跑（WSL 为 Ubuntu 24.04.2 / Rust 1.100.1）。Windows 已于 2026-12-19 用默认引擎
的 WGPU 与 `gpui-fast` 原生的 D3D11 离屏渲染器各跑通 46 张。

安装 NumPy 和 Matplotlib 后，可在项目根目录运行下列命令重新生成五份 Matplotlib 样本。
脚本始终写入 `tests/fixtures/`，不会改动独立的 `gnuplot.eps`。

```sh
python3 tests/make_example_figure.py
```

### 持续集成

`.github/workflows/build.yml` 在三个目标上构建并测试：Linux x86-64、Windows x86-64 和 macOS；任何警告都会让 CI 失败
（`clippy -D warnings`）。Windows 与 macOS 任务分别用 `windows-latest`、`macos-latest`：写死某个
编号的 macOS 镜像会在它退役后直接报 `The configuration 'macos-14-arm64-us-default' is not
supported`，所以 macOS 的架构在运行时用 `uname -m` 探测，包名跟着架构走。**CI 不跑离屏快照**：快照
需要真实 GPU 或可用的软件渲染适配器，托管 runner 无法稳定提供，所以它只是本地检查
（`G3DATA_SNAPSHOT_DIR=… cargo test --test snapshot`，见上文），CI 里不会产生任何快照文件。

每个任务随后用上文对应的脚本打包自己那个平台，并上传产物：

| 目标 | 产物 |
| --- | --- |
| `linux-x86_64` | `g3data-rs-<version>-linux-x86_64.tar.gz`（cargo 原始二进制） |
| `linux-x86_64` | `g3data-rs-<version>-linux-x86_64.AppImage.tar.gz`（AppImage；任务里先装了 `appimagetool`） |
| `windows-x86_64` | `g3data-rs-<version>-windows-x86_64.zip`（只有一个 `g3data-rs.exe`） |
| `macos-<arch>` | `g3data-rs-<version>-macos-<arch>.app.zip`（可直接双击的 `.app`；`<arch>` 是 `aarch64` 或 `x86_64`，取决于镜像） |

推 `v*` tag 会跑同一套矩阵，把所有产物挂到 GitHub release 上。Linux 任务必须继续在 Ubuntu 20.04
容器（`buildpack-deps:focal`，glibc 2.31）里构建：**不要把 `.github/workflows/build.yml` 中的
Ubuntu/容器版本提高**（例如换成 `ubuntu-22.04` 或更新的 `buildpack-deps` 镜像）。本机是
Ubuntu 20.04（glibc 2.31），在更新版 Ubuntu 上编出的产物会因 `GLIBC_2.35 not found` 等错误在
本机无法启动（22.04 → 2.35，24.04 → 2.39）；保持 20.04 容器才能让下载的 GitHub 产物在本机以及
20.04 及更新系统上运行。打包前 Linux 任务会下载 `appimagetool`（它自己也是个 AppImage，所以用
`APPIMAGE_EXTRACT_AND_RUN=1` 运行，不需要 FUSE），打包后再校验 AppImage 带可执行位、tar.gz 里的
`AppRun` 与二进制也带可执行位。macOS 的包由 GitHub 的 macOS runner 构建（本地不需要 Mac），且
**未签名**，下载后受 Gatekeeper 限制（见「各平台的差异」）。

## 目录结构

| 文件 | 职责 |
| --- | --- |
| `src/main.rs` | 薄入口：只调用 `g3data_rs::run()` |
| `src/lib.rs` | 命令行解析、GPUI 应用启动、窗口与快捷键绑定（`init()` 供测试复用同一套初始化） |
| `src/model.rs` | 数值计算与格式化（误差估计保留，但只用于决定表格小数位数；含 txt/csv/npy 输出与单元测试） |
| `src/image_doc.rs` | 图像解码与按比例缩放（文件与内存字节两条入口；内置 PDF/SVG 渲染器直接传递 RGBA 像素） |
| `src/file_dialog.rs` | Linux 文件对话框回退：无桌面会话或 portal 明确报错时用 `zenity` / `kdialog`（唯一能加 `--file-filter` 的地方） |
| [`src/vector/mod.rs`](src/vector/mod.rs) | 识别格式、设置默认 150 DPI、分派第一页渲染及回退 |
| [`src/vector/pdf.rs`](src/vector/pdf.rs) | 用 hayro 渲染 PDF，直接传递 RGBA 像素 |
| [`src/vector/svg.rs`](src/vector/svg.rs) | 用 resvg 渲染 SVG，处理系统字体和透明度 |
| [`src/vector/postscript.rs`](src/vector/postscript.rs) | 用 stet 解释 EPS/PS，限制资源并检查不完整页面 |
| [`src/vector/external.rs`](src/vector/external.rs) | 查找外部转换器，处理参数、临时文件和错误信息 |
| `src/clipboard_image.rs` | Windows 剪贴板 `CF_DIB` / `CF_DIBV5` 读取（GPUI 只认 PNG 等格式） |
| `src/screenshot.rs` | 一键截图的平台适配（macOS `screencapture` / Linux 桌面截图工具探测） |
| `src/window_view.rs` | 主视图：布局、鼠标/键盘交互、菜单、滚动、拖放、自适应缩放、输出 |
| `src/values_view.rs` | "Values" 窗口：`gpui-component` 表格、数字格式、排序（与主窗口共用）、导出、复制、选中删除、随主窗口关闭 |
| `src/theme.rs` | GTK2 配色；把调色板映射到 `gpui-component` 的设计 token；画布上的标记绘制 |
| `src/actions.rs` | 菜单动作定义 |
| `tests/snapshot.rs` | 离屏界面快照与交互断言（`harness = false`，在平台主线程跑） |
| [`tests/fixtures/gnuplot.eps`](tests/fixtures/gnuplot.eps) | Gnuplot 生成的 EPS 样本，用于渲染对比 |
| `tests/fixtures/example_figure.*` | 同一张误差棒图的 PNG/JPEG/PDF/SVG/EPS 五种格式，供快照测试覆盖各输入路径 |
| `tests/make_example_figure.py` | 在 `tests/fixtures/` 中重新生成五份 Matplotlib 样本 |
| [`benches/vector.rs`](benches/vector.rs) | 测量 PDF/SVG 加载耗时，可选输出原始 BGRA 像素 |
| [`benches/eps.rs`](benches/eps.rs) | 对比 Ghostscript 与 stet 耗时，保存成对的 PNG |
| `scripts/make-macOS-app.sh` | 打包 macOS 应用（`dist/g3data-rs.app`） |
| `scripts/make-linux-app.sh` | 生成 Linux 二进制压缩包与 AppImage 压缩包，或 `--install` 安装图标与 `.desktop` |
| `scripts/make-windows-app.cmd` | 上面那个 `.ps1` 的启动器：用 `-ExecutionPolicy Bypass` 绕开 Windows 默认的 `Restricted` 执行策略 |
| `scripts/make-windows-app.ps1` | 生成 Windows 免安装目录与 `.zip`，并自检 GUI 子系统与版本资源（不签名） |
| `build.rs` | Windows 目标下把 `assets/g3data.ico` 与 `VERSIONINFO` 编进可执行文件；其它平台是空操作 |
| `scripts/make-icon.swift` | 生成应用图标 `assets/g3data.icns`（macOS） |
| `scripts/make-platform-icons.sh` | 从 `.icns` 采样出 Windows `.ico` 与 Linux 图标 |
| `assets/g3data.ico` | Windows 图标（16…256） |
| `assets/icons/hicolor/` | Linux freedesktop 图标（16…512） |
| `assets/g3data-rs.desktop` | Linux 应用菜单项 |

## 许可证

本项目以 **GNU General Public License 第 2 版或更新版本**（`GPL-2.0-or-later`）发布：

- [LICENSE](LICENSE)：GPL 第 2 版全文
- [LICENSE-GPLv3](LICENSE-GPLv3)：GPL 第 3 版全文

原始 GTK2 版 g3data（作者 J. Frantz、P. Novak）以 GPL 第 2 版（或更新版本）发布；
本重写版是在其基础上完成的衍生作品。
