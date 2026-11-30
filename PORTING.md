# 跨平台移植与调试笔记（macOS / Linux / Windows）

> 基线（2026-11-30）：`g3data-rs 0.2.0`、`gpui-kit 0.11`（`gpui-pre 0.3.14` /
> `gpui-base 0.11` / `gpui-component 0.11`）、`image 0.25`、Clap 4、Rust ≥ 1.92。
>
> 已验证：macOS Apple Silicon（Rust 1.100）、Linux X11（Rust 1.100，lavapipe Vulkan）、
> Windows 11（Rust 1.100.1 / MSVC 14.42 / SDK 10.0.22621；当前 53 项套件未复测）。
>
> 本文只保留当前状态、跨平台风险和回归检查。迁移过程、发布整理和一次性验证记录不再重复。

## 1. 当前状态

| 平台 | 构建 | 自动测试 | 界面 / 运行 |
| --- | --- | --- | --- |
| macOS | ✅ 零本项目警告 | ✅ 53/53 + 离屏快照（2026-11-30 复跑） | ✅ `.app` 可启动；PNG/JPEG/PDF/SVG/EPS 正常；颜色正确；Open/Save、剪贴板图片实机确认 |
| Linux / X11 | ✅ 零警告 | ✅ 53/53 + 离屏快照 | ✅ 真实窗口，五种格式正常；菜单为 `Ctrl+…`；X11 剪贴板图片、zenity 回退、ASCII 字体验证通过 |
| Windows 11 | ✅ 零警告（历史） | ✅ 49/49（历史；当前 53 未复测） | ✅ GUI 子系统；PDF/SVG 进程内渲染；`CF_DIB` 粘贴可用；无框选截图 |

- Linux Wayland、真实 GNOME/KDE 桌面尚未实测；逐平台待补测项见 §4.3。
- 可选引擎 `gpui-fast`：macOS 与 Linux X11 的单元测试、全部快照断言均通过，35 张快照与默认
  引擎逐字节相同（macOS 本轮按新代码复跑）；Windows 未测。
- 本机 Linux X11 还验证了 P1-7（X11 剪贴板图片）与 P2-3（ASCII 文案/极简字体）；Wayland、
  截图、F11/滚轮/拖放、原生 portal、高 DPI 仍待真实桌面复测。

## 2. 环境准备

### 2.1 通用

- **Rust ≥ 1.92**（`hayro` 的 MSRV）。
- 三个平台**不要共用 `target/`**：WSL/Linux 用默认目录，Windows 用
  `CARGO_TARGET_DIR=target-windows`；可选引擎的产物也不要和默认引擎混用同一个目录。
- macOS 的 bindgen SDK 参数放在 `.cargo/config.toml`，变量名必须带目标三元组：

  ```toml
  [env]
  BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_darwin = { value = "-isysroot …/MacOSX.sdk", force = false }
  BINDGEN_EXTRA_CLANG_ARGS_x86_64_apple_darwin  = { value = "-isysroot …/MacOSX.sdk", force = false }
  ```

  bindgen 先查目标专用变量，再退到通用名；因此 Linux/Windows 构建不会读到 macOS SDK 路径。
  `force = false` 允许用环境变量覆盖，只装 Command Line Tools 时用
  `xcrun --show-sdk-path` 取实际 SDK。
- 版本、依赖和 feature 以 `Cargo.toml` / `Cargo.lock` 为准，不要手动 pin 旧依赖。

### 2.2 macOS

- Xcode 命令行工具即可；`cargo build -r`，打包用 `./scripts/make-macOS-app.sh`。
- PDF/SVG 在进程内渲染，不需要外部工具；EPS/PS 依赖系统 `sips` 或 Ghostscript。
- `File > Capture Screen…` 需要给可执行文件「屏幕录制」权限；完整框选未授权时只能验证错误分支。
- 脚本从 Windows/WSL 拷回会丢可执行位，报 `permission denied` 时 `chmod +x scripts/*.sh`。
- 自动化截图注意 Retina 2x：`screencapture -l<window id>` 的像素坐标要除以 2；同名进程可能
  有两个窗口完全重合，操作前先核对 pid + window id。

### 2.3 Linux / WSL

依赖（以 Debian/Ubuntu 为例；Fedora 对应 `*-devel`）：

```sh
sudo apt install build-essential pkg-config clang libclang-dev \
    libssl-dev libzstd-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
    libx11-xcb-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev \
    libglib2.0-dev libvulkan1 mesa-vulkan-drivers
```

- 矢量只需要 `ghostscript`（仅 EPS/PS）；PDF/SVG 不再依赖 poppler / librsvg / ImageMagick。
- 文件对话框优先走 `xdg-desktop-portal`。没有 `XDG_CURRENT_DESKTOP` 的 SSH/X 转发会话里
  portal backend 常连不上显示，`file_dialog` 会直接用 `zenity` / `kdialog`（桌面会话里 portal
  超过 `PORTAL_TIMEOUT` 也回退）；两者都缺时才弹错误。`G3DATA_FILE_DIALOG=portal|fallback`
  可强制选择。
- 某些终端/SSH 会话导出空的 `DBUS_SESSION_BUS_ADDRESS`；zbus 会把它解析成非法地址并报
  `address error: invalid address`。启动时 `repair_dbus_session_address()` 会清掉空值，让 zbus
  回退到 `$XDG_RUNTIME_DIR/bus`。
- WSLg：程序在启动前删除 `WAYLAND_DISPLAY` 改走 X11，绕开 WSLg Weston 的
  `xdg_wm_base` 版本问题。强制后端用 `G3DATA_DISPLAY=wayland` / `G3DATA_DISPLAY=x11`。
- 从非交互会话（CI、服务方式调起的 `wsl.exe`）运行，X 服务器若报
  `your 131072x1 screen size is bogus`，是 WSLg 桌面没挂到该会话，不是程序问题。
- 框选截图按顺序探测：`gnome-screenshot` → `spectacle` → `flameshot` → `grim` + `slurp`
  → `scrot` → `maim`。参数差异：`spectacle -r -b -n -o <file>`、`flameshot gui -r -s`、
  `grim` 需要先跑 `slurp` 取 geometry。工具与协议/版本强相关（见 §3）。

### 2.4 Windows

- **Rust ≥ 1.92**；VS Build Tools 2022「使用 C++ 的桌面开发」+ Windows SDK。`cl.exe` /
  `link.exe` 不必在 PATH，rustc 通过 vswhere 查找。
- **`rc.exe`**：`gpui-pre` 默认 feature `windows-manifest` 通过 `embed-resource` 嵌入清单，
  需要资源编译器。
- **已过期：`fxc.exe` / `GPUI_FXC_PATH`**。旧版 `gpui 0.2.2` 用 HLSL，需要 fxc；当前
  `gpui-pre 0.3.14` 的构建只嵌入 Windows manifest，渲染走 `wgpu`/`naga`，依赖树里已没有 fxc
  步骤。Windows 构建失败仍提示找不到 fxc 时，说明用的是旧 gpui 或旧文档。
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
- EPS/PS 的 Ghostscript 在 Windows 上名为 `gswin64c.exe` / `gswin32c.exe`；`vector` 的查找
  同时接受这两个名字和 `gs.exe`。

## 3. 仍需关注的问题

| # | 问题 | 位置 | 影响 / 检查方向 |
| --- | --- | --- | --- |
| P1-2 | Linux 截图工具链与协议/版本强耦合 | `src/screenshot.rs` | 找不到工具、参数不兼容、Snap/Flatpak 私有 `/tmp`。检查 `which gnome-screenshot spectacle flameshot grim slurp scrot maim` + `$XDG_SESSION_TYPE`；Wayland 下 `scrot`/`maim` 只能截 X11，`grim` 只能截 Wayland；`is_incompatible_flag_error()` 只认少量英文关键字 |
| P1-3 | Linux 截图后窗口可能不回前台 | `src/window_view.rs` `do_capture_screen` | 目前截图前最小化、结束后 `activate_window()`；Wayland 下 compositor 可能拒绝激活。检查 X11/Wayland 各一次，必要时改为不最小化或等待激活 token |
| P1-4 | macOS 快速拖拽缩放后偶尔丢失原生标题栏 | `gpui-pre-macos` live resize；应用侧 `repair_native_titlebar()` | 已加缓解：窗口重新激活或拖拽停止 300ms 后重设标题栏可见性，全屏切换 600ms 防抖。上游没有 getter 可查询隐藏状态，无法彻底修复；回归时快速拖拽窗口边缘后检查红绿灯与标题 |
| P1-5 | macOS 拖动窗口边缘实时缩放时内容短暂被拉伸 | `gpui-pre-macos` live resize 合成 | 默认 gpui 与 `gpui-fast` 都复现，确认是 macOS 合成层行为；应用布局正常（`resize_stability` 通过）。后续只能走 macOS 图层补丁或上报上游，应用侧不要再加布局绕过 |
| P1-7 | Linux 剪贴板图片：X11 已验证，Wayland 未测 | `src/window_view.rs` | X11 上用临时 `image/png` clipboard owner 验证：`Ctrl+Shift+V` 读图并载入为 `Pasted image`；Wayland 仍需用 `wl-copy` 复测 |
| P2-2 | Windows 打包仍缺 | `scripts/` | 图标已齐；Linux 已有 `make-linux-app.sh`（AppDir / tar.gz / 可选 AppImage，`--install` 装图标与 `.desktop`）；仍缺 Windows manifest、免安装目录与 `.exe` 内嵌 `.ico` |
| P2-3 | 极简字体环境 | 界面文案 | 可见文案已改为 ASCII（`X1` / `log10` / `>`, 不再依赖 U+2080/U+25B8）；用缺少这些字形的字体族验证无方块。**上游限制**：系统若完全没有 GPUI fallback 列表中的字体（如只有 Liberation Sans），GPUI 仍会在启动时 panic |
| P2-4 | Windows 路径/编码 | `src/vector.rs` `resolve_arg` / `temp_path` | 中文用户名、带空格路径、`-sOutputFile=` 拼接未实测；`{in}`/`{out}` 整参数走 `OsString`，但 `-sOutputFile={out}` 这类模板会经 `to_string_lossy`（临时路径为 ASCII，源路径仍是整参数），不要新增字符串拼接 |
| P2-5 | 高 DPI | `src/window_view.rs` 的 `zoom * screen_scale` | Windows 125%/150% 与 Linux 分数缩放下，矢量重渲染时机和标记/准星对齐需确认 |
| P2-6 | F11 / Ctrl+滚轮 / 拖放 | 各平台后端 | Wayland 全屏依赖 compositor；修饰键映射、拖放 URI、Ctrl+滚轮缩放各平台各测一次 |

平台能力差异：

- Windows 没有框选截图，`File > Capture Screen…` 置灰、快捷键不绑定；用 `Win+Shift+S` 截图后
  `Ctrl+Shift+V` 粘贴。
- Linux 的 Capture Screen 始终可用；没装任何工具时会提示安装或改用系统截图 + 粘贴。
- 菜单/输入框的快捷键：macOS 用 `Cmd`，Linux/Windows 用 `Ctrl`；不要再给 `Cmd` 在非 macOS
  绑定，否则会占用 Win+Q / Win+O / Win+Shift+S 等系统键。

## 4. 回归检查清单

### 4.1 自动检查

```sh
cargo build -r                 # 零本项目警告
cargo test -r --lib            # 53/53
cargo clippy -r --all-targets  # 零警告

# 五种格式 + 菜单/对话框/Values/resize 断言；不设目录时该测试自动跳过
G3DATA_SNAPSHOT_DIR=/tmp/g3shots cargo test -r --test snapshot

# 可选引擎：单元测试与同一套快照
cargo test -r --features gpui-fast --lib
G3DATA_SNAPSHOT_DIR=/tmp/g3shots-fast cargo test -r --features gpui-fast --test snapshot
```

- 快照测试必须 `harness = false` 在平台主线程运行；Linux 用 WGPU 离屏渲染，macOS 用 Metal。
- EPS 分支需要系统 Ghostscript，没有时自动跳过；PDF/SVG 必须在内置渲染器路径下通过。
- 在 macOS/Linux 上 `cargo tree -i clipboard-win` 必须为空，Windows 专属依赖不能漏进其他构建。
- 对比内置渲染与外部工具：`G3DATA_VECTOR=external` 强制走 poppler/rsvg/gs。
- `cargo fmt --check` 目前仍会报告 5 个未改动文件的历史格式差异
  （`clipboard_image.rs`、`image_doc.rs`、`model.rs`、`screenshot.rs`、`vector.rs`）。
  不要把全仓 `cargo fmt --check` 当门禁；改动的文件单独 `rustfmt` 即可。

### 4.2 容易回退的跨平台修复

| 检查点 | 怎么查 |
| --- | --- |
| PDF/SVG 进程内渲染，无外部工具 | 最小 `PATH` 下打开 `tests/example_figure.pdf` / `.svg`；或 `PATH=/usr/bin:/bin`；`G3DATA_VECTOR=external` 可对比外部工具；单测 `a_pdf_renders_without_an_external_converter`、`an_svg_renders_finer_at_a_higher_density` |
| SVG `<text>` 使用系统字体 | 单测 `svg_text_is_drawn_with_system_fonts`；打开带刻度文字的 SVG，字形不能为空 |
| 图片通道为 BGRA | 单测检查红像素以 `00 00 ff` 到达渲染器；实机 PDF/SVG 的红绿蓝不能互换 |
| 文件对话框失败不再静默 | 无 portal 的环境点 Open / Save As（含 Values 窗），必须弹错误；用户取消时静默。代码在 `window_view.rs` `do_open` / `do_save_as` 与 `values_view.rs` `do_save_as` |
| 原生对话框不设超时 | macOS/Windows 打开 Open/Save 后**停留 10 s 再选文件**，必须正常返回，不能弹 “native file dialog did not respond”；只有 Linux 走 `file_dialog::portal_timeout()`（5 s → zenity/kdialog）。三个调用点见上一行 |
| 空 `DBUS_SESSION_BUS_ADDRESS` | 单测 `a_blank_dbus_session_address_is_treated_as_unset`；在 `DBUS_SESSION_BUS_ADDRESS=` 的终端里启动，Open 应正常打开对话框而不是地址错误 |
| 无桌面会话的 Open / Save | `XDG_CURRENT_DESKTOP` 未设置时按 `Ctrl+O` 应直接弹 zenity/kdialog；本机在 Xephyr 下用 zenity 选中文件并成功载入。`G3DATA_FILE_DIALOG=portal` 可强制 portal。`portal_timeout()` 重构后应再点一次确认回退仍生效 |
| X11 剪贴板图片 | 用自建 `image/png` selection owner 放一张图，`Ctrl+Shift+V` 应载入 `Pasted image`；本机已验证 |
| 极简字体 UI | 用 fontconfig 只暴露缺少 `₁`/`▸` 的字体族，窗口文案仍应完整显示（`X1` / `log10` / `>`）；本机已用 Liberation 字形伪造 `DejaVu Sans` 验证 |
| 加速键按平台绑定 | Linux/Windows File 菜单显示 `Ctrl+O` / `Ctrl+Shift+V` / `Ctrl+Shift+S`；macOS 显示 `⌘`；不应出现 `Win+…` |
| Windows DIB 粘贴 | 单测 `a_packed_bitmap_becomes_png_bytes`；Windows 上用 `Win+Shift+S` 截图后粘贴 |
| Windows Ghostscript 可执行名 | 单测 `windows_ghostscript_uses_its_console_executable_names`；Windows 上装 Ghostscript 后打开 EPS（`gswin64c.exe` / `gswin32c.exe`） |
| WSLg 走 X11 | WSLg 中直接启动；用 `G3DATA_DISPLAY=wayland/x11` 覆盖 |
| Windows 默认保存目录 | 单测 `save_directory_for_images_without_a_path_is_usable`；Windows 优先 `USERPROFILE`，Unix 优先 `HOME` |
| 快照样例与标定坐标 | 样例在 `tests/example_figure.*`；Values 场景的 X 两点同排、Y 两点同列，表内必须是有限读数而不是 `-nan`/`-inf` |
| Windows release 无控制台 | 双击 `.exe` 只出窗口；`dumpbin /headers` 的 `Subsystem` 为 Windows GUI |

### 4.3 其他平台必须补测（交接重点）

> Linux X11 本轮已验：53/53、五种格式、菜单 `Ctrl`、文件对话框 zenity 回退、X11 剪贴板图片、
> ASCII 极简字体 UI。下表是 macOS / Linux Wayland / Windows 上**不能假设随之成立**的检查点。

**macOS（2026-11-30 晚按 Linux 改动复跑：53/53 + 快照全过）**

| 检查点 | 状态 | 怎么查 |
| --- | --- | --- |
| 当前 53 项 + 快照 | ✅ | `cargo test --lib` 53/53；快照六组场景全过，`X1` / `log10` / `>`、Values 控件排版正常 |
| 原生 Open / Save As | ✅ | 实机确认正常（2026-11-30）。本轮修掉一个回归：`PORTAL_TIMEOUT`（5 s）原先无条件套在 `prompt_for_paths` / `prompt_for_new_path` 上，macOS 用户挑文件超过 5 s 就会被判超时、走 macOS 桩报 “native file dialog did not respond”；现在 `file_dialog::portal_timeout()` 只在 Linux 返回 `Some(5 s)` |
| Open 首次冷启动 | ✅ 已测量，非本项目代码 | 新进程第一次构造 `NSOpenPanel` 519–569 ms（第二次 130 ms），面板可见再 +60–190 ms；`NSSavePanel` 冷启动 690 ms。首次点 Open 的“卡一下”就是主线程在构造面板，第二次明显更快；要消除只能在启动后预热面板（需 macOS 专属 `unsafe` FFI），当前不做 |
| 剪贴板图片 / 文本 | ✅ | 实机确认：Preview / 浏览器复制图片后 `⌘⇧V` 能载入；无图提示使用 macOS 文案（`Control+Shift+Command+4`） |
| Capture Screen | 🟡 | 菜单项与 `⇧⌘C` 提示已在快照中确认；有/无屏幕录制权限的实际框选未跑 |
| P1-4 / P1-5 | ⏳ | 依赖肉眼：快速拖拽窗口边缘看标题栏与中间帧；本轮未做 |
| 打包 | ✅ | `./scripts/make-MacOS-app.sh` 产出 27.98 MB bundle；最小 `PATH` 打开 PDF/SVG 正常；`--features gpui-fast` 的独立 bundle 也能起；`open -n` 走 LaunchServices 正常 |
| 可选引擎 | ✅ | `cargo test -r --features gpui-fast --lib` 53/53；35 张快照与默认引擎逐字节相同 |

**Linux Wayland（本机没有 Wayland 会话）**

| 检查点 | 状态 | 怎么查 |
| --- | --- | --- |
| 剪贴板图片（P1-7） | ⏳ | `wl-copy < tests/example_figure.png` 后 `Ctrl+Shift+V`；X11 已通过，Wayland flavor 未测 |
| 原生 portal Open / Save | ⏳ | 在 GNOME/KDE 的 Wayland 会话点 Open/Save；`XDG_CURRENT_DESKTOP` 有值时程序优先 portal，取消不应弹错；portal 卡住时应在 5 s 后回退 zenity/kdialog，而不是一直没反应 |
| 截图（P1-2/P1-3） | ⏳ | `grim`+`slurp` / `flameshot` / `spectacle` 各试一款；框选、取消、截图后窗口回前台 |
| F11 / Ctrl+滚轮 / 拖放（P2-6） | ⏳ | 全屏受 compositor 控制；滚轮应触发 XInput2 scroll；拖放走 Wayland DnD |
| 分数缩放（P2-5） | ⏳ | 125%/150% 下检查图像、标记、准星和矢量重渲染 |
| 应用菜单图标 | ⏳ | `make-linux-app.sh --install --prefix ~/.local` 后在 GNOME/KDE 中确认图标与 `StartupWMClass` |
| 后端选择 | ⏳ | 直接启动应走 Wayland；`G3DATA_DISPLAY=x11` / `wayland` 强制切换；WSLg 仍应自动走 X11 |

**Windows 11（最后实测 49/49，当前 53 未复测）**

| 检查点 | 状态 | 怎么查 |
| --- | --- | --- |
| 当前 53 项 / 构建 | ⏳ | `cargo test -r`、`cargo build -r` 零警告；新增的 DBus/Ghostscript 命名单测应同时通过 |
| 菜单加速键 | ⏳ | File 菜单应是 `Ctrl+O` / `Ctrl+Shift+V` / `Ctrl+Shift+S`，不能出现 `Win+…` |
| 原生文件对话框 / 默认目录 | ⏳ | Open/Save As；**在选择框里停留超过 5 s 再选文件**（不能被超时打断）；无源文件时 Save As 应落在 `USERPROFILE` |
| 剪贴板截图 | ⏳ | `Win+Shift+S` 后 `Ctrl+Shift+V`，确认 `CF_DIB` 路径 |
| EPS / Ghostscript | ⏳ | 装 Ghostscript 后打开 EPS；查找应命中 `gswin64c.exe` / `gswin32c.exe` |
| P2-4 / P2-5 / P2-6 | ⏳ | 中文用户名/带空格路径；125%/150% 缩放；F11、Ctrl+滚轮、拖放 |
| 打包 | ⏳ | manifest、免安装目录、`.exe` 内嵌 `.ico`（P2-2）；release 双击不弹控制台 |
| 字体 | ⏳ | 默认 Segoe UI 在 GPUI fallback 列表中；确认 ASCII 文案与下标不再出现方块 |

**三平台共同**

- 本轮把可见文案改成了 ASCII（`X1` / `log10` / `>`）；任何平台复跑快照都会得到新的 PNG，
  不存在需要更新的基线图片。
- `src/file_dialog.rs` 的 zenity/kdialog 逻辑只在 Linux 生效；macOS/Windows 使用桩，回归时
  不应出现“文件对话框未响应”的兜底错误。
- 新脚本名是 `scripts/make-macOS-app.sh`；旧文档/脚本里的 `make-app.sh` 已全部替换。
- **原生文件对话框不能套 5 s 超时**：`PORTAL_TIMEOUT` 只对 Linux 的 XDG portal 有意义。macOS/
  Windows 的面板在用户作答前一直挂着，超时会把正常操作误判成“对话框没响应”。统一走
  `file_dialog::portal_timeout()`（Linux 返回 `Some(5 s)`，其它平台 `None`）。

### 4.4 打包

- macOS：`scripts/make-macOS-app.sh`；可选 `--features gpui-fast` 生成独立 bundle，两者可共存。
- Linux：`./scripts/make-linux-app.sh` 生成 AppDir / tar.gz（有 `appimagetool` 时再生成
  AppImage）；`--install --prefix ~/.local` 安装图标与 `.desktop`。在真实 GNOME/KDE 中确认
  图标和 `StartupWMClass`。
- Windows：manifest、免安装目录、`.exe` 内嵌 `.ico` 尚未完成（P2-2）。
- 图标：`scripts/make-platform-icons.sh` 从 `.icns` 采样 `.ico` 与 hicolor PNG；Windows 上用
  1024×1024 PNG 作为输入。

## 5. 平台相关代码索引

| 位置 | 内容 |
| --- | --- |
| `Cargo.toml` | `gpui-kit`、`resvg`/`hayro`、Windows `clipboard-win`、`[[test]] snapshot`、`strip = true`、`gpui-fast` feature |
| `.cargo/config.toml` | macOS bindgen SDK 参数，按目标三元组命名 |
| `src/main.rs` | Windows release 使用 GUI 子系统；其余只调 `g3data_rs::run()` |
| `src/lib.rs` | 参数解析、GPUI Kit 初始化、`select_display_backend()`、`repair_dbus_session_address()`、`bind_keys()`、开窗 |
| `src/vector.rs` | `rasterize()`：内置 PDF/SVG 渲染、EPS 外部工具、转换器探测（含 Windows `gswin64c.exe` / `gswin32c.exe`）、PATH 扩展 |
| `src/image_doc.rs` | 文件/内存解码、缩放、透明底铺白、BGRA 转换 |
| `src/clipboard_image.rs` | Windows `CF_DIB` / `CF_BITMAP` / `CF_DIBV5` → PNG |
| `src/screenshot.rs` | `is_supported()`、macOS `screencapture`、Linux 工具探测与结果分类 |
| `src/file_dialog.rs` | Linux 文件对话框：portal 超时 / 无桌面会话时回退 `zenity` / `kdialog` |
| `src/window_view.rs` | 主界面、菜单、图像拾取、缩放、截图/粘贴、文件与保存对话框（超时 + 回退） |
| `src/values_view.rs` | Values 表格窗口、排序/格式、表格保存错误提示 |
| `src/theme.rs` | GTK2 灰调配色、组件 token、字号/布局常量 |
| `tests/snapshot.rs` | 五种格式、菜单/对话框、Values、交互与 resize 断言 |
| `tests/example_figure.*`、`tests/make_example_figure.py` | 快照输入与生成脚本；EPS 需要 Ghostscript |
| `scripts/make-macOS-app.sh` | macOS 打包；支持 `--features <list>` |
| `scripts/make-linux-app.sh` | Linux AppDir / tar.gz / 可选 AppImage；`--install` 安装图标与 `.desktop` |
| `scripts/make-platform-icons.sh` | 由 `.icns` 生成 Windows/Linux 图标 |
| `assets/g3data.ico`、`assets/icons/`、`assets/g3data-rs.desktop` | Windows/Linux 图标与桌面项 |

## 6. 尚未覆盖的验证与阻塞

逐平台的补测表在 §4.3；这里只列阻塞点和当前无法下结论的项。

- **Wayland / 真实 GNOME/KDE**：截图、窗口恢复、全屏、剪贴板图片、拖放、分数缩放、菜单图标
  全部未实测；Xephyr 验证不能替代。
- **原生 portal 文件对话框**：X11 下已验证 zenity 回退；原生 portal 在真实 GNOME/KDE 未复测。
  无 portal 且无 zenity/kdialog 的错误提示只核对了代码路径。
- **Linux X11 的 WM/XInput2 相关**：截图框选与最小化/恢复、F11、Ctrl+滚轮、拖放、125%/150%
  缩放还没有在真实 WM 下测过。
- **极简字体**：界面字形已 ASCII 化；系统若没有任何 GPUI fallback 字体（例如只有 Liberation
  Sans）仍会启动 panic，属上游 `text_system` 行为，未 bundle 字体（P2-3）。
- **Windows**：当前 53 项、`gpui-fast`、P2-4/P2-5/P2-6、P2-2 打包均未复测。
- **macOS**：53 项/快照已复跑；Open/Save、剪贴板图片已实机确认；仍未测完整框选截图
  （屏幕录制权限后的正向路径）与 P1-4/P1-5 的肉眼检查。首次 Open 的冷启动已测量并归因
  AppKit 的一次性面板构造成本。
- P1-4/P1-5 依赖上游修复；P1-2/P1-3 依赖真实桌面环境复现。