# g3data-rs (GPUI Kit rewrite)

**English** | [简体中文](README.zh-CN.md)

[![build](https://github.com/szqtc/g3data-rs/actions/workflows/build.yml/badge.svg)](https://github.com/szqtc/g3data-rs/actions/workflows/build.yml)

![INTERFACE.png](INTERFACE.png)

`g3data-rs` is a cross-platform tool for pulling numbers out of graphs (line charts, scatter
plots, …): open an image, calibrate the X/Y axes with four control points, then click the data
points one by one — the program converts every click into a value with an affine transform and
exports the result.

Besides bitmaps such as PNG/JPEG it can also open vector documents — **PDF, PostScript/EPS and
SVG**. The built-in renderers turn the first page into a bitmap for calibration and digitizing
(see "Vector graphics" below).

The image does not have to come from a file: you can paste one from the clipboard, or call the
desktop's own screen-capture tool and drag out a region, and start digitizing right away.

This directory is a Rust + [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)
rewrite of the original GTK2 g3data: window layout, menus, keyboard shortcuts, mouse handling and
the output format match the original, and it runs on macOS, Linux and Windows. GPUI and the
component library come in through [GPUI Kit](https://gpui-kit.com) (`gpui-kit`): a single
dependency that pins `gpui`, `gpui_platform`, `gpui-base` and `gpui-component` to matching
versions so they cannot drift apart.

- Original g3data: by J. Frantz and P. Novak, <https://github.com/pn2200/g3data>
- This rewrite: by Whale-chan and Z.-Q. Shen, version 0.3.3, project page
  <https://github.com/szqtc/g3data-rs>

What changed between releases is recorded in [CHANGELOG.md](CHANGELOG.md).

## Feature comparison with the original

`✅` = supported, `❌` = not supported. This table only records whether a feature exists; for the
reasoning behind each difference see "Differences from the original" at the end.

| Feature | Original g3data | This version |
| --- | --- | --- |
| Open bitmaps (PNG / JPEG / GIF / BMP / TIFF / WebP / ICO / PNM / TGA) | ✅ (depends on which GdkPixbuf loaders are installed) | ✅ |
| Open vector documents (PDF, SVG, PS and EPS rendered in process) | ❌ | ✅ |
| Re-render a vector page at a higher dpi when you zoom in | ❌ | ✅ |
| Open from the command line, `-w` / `-h` / `-s` scaling | ✅ | ✅ |
| Drag a file onto the window | ❌ | ✅ |
| Paste an image from the clipboard (`Ctrl/Cmd+Shift+V`) | ❌ | ✅ |
| Capture a screen region | ❌ | ✅ (macOS / Linux; Windows has no capture chain) |
| Four-point calibration + axis value fields (`Alt+1`…`Alt+4`) | ✅ | ✅ |
| Logarithmic axes (`log10 x` / `log10 y`) | ✅ | ✅ |
| Click to place a point + error estimate | ✅ | ✅ |
| Keyboard nudging of the placement crosshair (arrows to move, `Space` / `Enter` to drop a point) | ❌ | ✅ |
| Zoom area magnifier (follows the cursor) | ✅ | ✅ (plus a translucent crosshair across the whole viewport) |
| Ordering of the output points (None / By X / By Y) | ✅ | ✅ |
| View zoom (fit on first frame, wheel, `+` / `-` / `0`) | ❌ (fixed 1:1) | ✅ |
| Full screen | ✅ (GTK borderless maximise) | ✅ (native full screen) |
| Plain-text export (two space-separated columns, `%.12g`) | ✅ | ✅ |
| CSV (with header) / NumPy `.npy` export | ❌ | ✅ |
| Error columns / `Include errors` / command-line `-e` | ✅ | ❌ (removed) |
| Values table window (format switch, sorting, copy, delete selected) | ❌ | ✅ |
| Close Image (close the image, keep the window) | ❌ | ✅ |
| Hiding the left panels (`F5` / `F6` / `F7`) | ✅ | ❌ (all three panels are permanent) |
| The Scale image input inside the open dialog | ✅ | ❌ (View zoom replaces it) |
| File-extension filtering in the file dialog | ✅ (GdkPixbuf format filters) | ❌ (GPUI Kit has no such parameter, see "Known limitations") |
| Copy the values table to the clipboard (TSV) | ❌ | ✅ |
| Native packaging (macOS `.app` / Linux AppImage / portable Windows `.exe`) | ❌ | ✅ |

The table uses the error estimate to choose the number of decimal places for each value.

## Platform support

The working tree uses GPUI Kit 1.0.0, with built-in PDF, SVG, PS and EPS rendering. The package
version is 0.3.3. See the [0.3.3 release notes](CHANGELOG.md#033---2026-12-19) and the
[maintainer handoff](PORTING.md).

| Platform | Build | Automated tests | UI / runtime | Packaging |
| --- | --- | --- | --- | --- |
| macOS (Apple Silicon, Rust 1.100) | ✅ no warnings; `cargo check --all-targets` and `cargo clippy --all-targets -- -D warnings` clean for both engines (2026-12-18) | ✅ **73/73** + 46 snapshots, default engine and `gpui-fast` (2026-12-18) | ✅ `.app` launches; all five formats, Open/Save and paste verified on a real machine (2026-12-10) | ✅ `make-macOS-app.sh` |
| Linux X11 (Rust 1.100) | ✅ no warnings; `cargo check --all-targets` and `cargo clippy --all-targets -- -D warnings` clean for both engines (2026-12-18) | ✅ **73/73** + 46 snapshots, default engine and `gpui-fast` (2026-12-18; Ubuntu 20.04, Ghostscript 9.50) | ✅ real window; `Ctrl` shortcuts; X11 clipboard image, zenity fallback and minimal-font UI verified (2026-12-09) | ✅ `make-linux-app.sh` |
| Linux Wayland | builds (`libwayland-dev`) | ⏳ never run inside a Wayland session | ⏳ full screen, drag and drop, fractional scaling and portal dialogs untested | ⏳ same as X11 |
| WSL2 / Ubuntu 24.04.2 (Rust 1.100.1) | ✅ no warnings; `cargo clippy --all-targets -- -D warnings` clean for both engines (2026-12-19) | ✅ **73/73** + 46 snapshots, default engine and `gpui-fast` (2026-12-19; including EPS) | 🟡 starts and keeps running, but a non-interactive `wsl.exe` session has no display attached (earlier record, see below) | — |
| Windows 11 (Rust 1.100.1 / MSVC 14.42 / SDK 10.0.22621) | ✅ no warnings; `cargo clippy --all-targets -- -D warnings` clean for both engines (2026-12-19) | ✅ **74/74** + 46 snapshots, default engine and `gpui-fast` (2026-12-19; EPS loaded by the built-in stet renderer) | ✅ GUI subsystem, sharp at 200 % scaling; `Ctrl+Shift+V` paste verified; **no screen capture** | ✅ `make-windows-app.cmd` |

The macOS and Linux automated runs dated 2026-12-18 and the Windows and WSL runs dated 2026-12-19
were on GPUI Kit 1.0.0. On all four environments both engines passed their unit tests and produced
46 snapshots: 73/73 on macOS, Linux and WSL, and 74/74 on Windows (one extra Windows-only test).
On macOS and Linux 45 of the 46 `gpui-fast` frames are byte-identical to the default engine, and
`keys-1-paste.png` differs only in the blue focus ring around the dialog's OK button, which
`gpui-fast` does not draw (1,620 pixels, maximum channel difference 97). On Windows 43 of the 46
frames are byte-identical; `keys-1-paste.png` and the two About-dialog frames
(`menu-2-about.png`, `menu-2-about-2.png`) differ in 1,552 / 1,902 / 1,902 pixels, with maximum
channel differences of 97 / 48 / 48, and all assertions still pass. On WSL only 8 of the 46 frames
are byte-identical; the other 38 differ mainly in text rendering (up to 8,993 pixels and a maximum
single-channel difference of 228), while layout and all interaction assertions still pass. The
cause has not been located. WSL ran with Rust 1.100.1 and Ghostscript 10.02.1; the built-in stet
EPS tests and the Ghostscript fallback test both passed, and both engines loaded EPS. Windows
loaded EPS through the built-in stet renderer, as Linux did, and the Linux unit suite exercised
the Ghostscript fallback against gs 9.50. Offscreen PNGs from both Windows engines still contain
no text. Except for the macOS rows and the Linux, Windows and WSL build and automated-test entries,
the remaining entries are the 2026-12-10 checks (Linux desktop checks: 2026-12-09) and predate the
GPUI Kit 1.0.0 upgrade and the built-in EPS renderer. Linux/WSL real-window checks, Windows
real-desktop checks and packaging have not been retested on the new dependencies; release
packages have not been rebuilt or verified for this revision.

Test counts vary by platform. Windows has an extra check that the system disk utility
`convert.exe` cannot be selected as ImageMagick.

### Platform differences

**Windows**

- No screen-capture chain: `File > Capture Screen…` is greyed out and its shortcut is not bound.
  Take a screenshot with `Win+Shift+S` and press `Ctrl+Shift+V` instead (`Win+Shift+S` publishes a
  CF_DIB bitmap, which `src/clipboard_image.rs` converts to PNG).
- The release build uses the GUI subsystem, so double-clicking never opens a console; the price is
  that `g3data-rs.exe --help` prints nothing in a terminal — use `cargo run -r -- --help` or a
  debug build when you need help output.
- Ghostscript is an optional fallback for EPS/PS. On Windows it uses `gswin64c.exe` / `gswin32c.exe`
  (a `gs.exe` on `PATH` is accepted too, and `%ProgramFiles%\gs\*\bin` is searched).
- **A downloaded portable package is blocked by SmartScreen** ("unrecognised app"): that is a
  reputation decision caused by the missing code signature, not a damaged binary. A copy you built
  yourself with `cargo build` carries no Mark-of-the-Web and never triggers it; a zip that arrived
  through a browser, a chat app or cloud storage does. Unblock it with
  `Unblock-File .\g3data-rs.exe`, or right-click → Properties → Unblock, or "More info → Run
  anyway" in the dialog.
- File dialogs are the native ones: they **do not filter by extension and do not append one**
  either (see "Known limitations" below).

**macOS**

- Prefer the `.app` produced by `scripts/make-macOS-app.sh`; double-clicking the bare executable
  drags a Terminal window along with it.
- Screen capture needs the "Screen Recording" permission for the app; without it,
  `File > Capture Screen…` can only report the permission error.
- An unsigned / unnotarised `.app` downloaded from the network is blocked by Gatekeeper; release it
  with `xattr -d -r com.apple.quarantine g3data-rs.app` (or right-click → Open).

**Linux / WSL**

- File dialogs go through the XDG portal first. Sessions without `XDG_CURRENT_DESKTOP` (SSH, X
  forwarding, plain X11) use an installed `zenity` / `kdialog` directly. In a desktop session,
  the app falls back if the portal reports an error. Force either path with
  `G3DATA_FILE_DIALOG=portal|fallback`.
- Under WSLg the program switches itself to X11 at startup; override with
  `G3DATA_DISPLAY=x11|wayland`.
- **A non-interactive `wsl.exe` session (CI, started as a service) has no usable display**: the X
  screen reports `131072×1`, the program starts and keeps running, but its window never appears on
  the Windows desktop. That is a session without an attached display, not a program bug; for
  visual checks start it from a real desktop terminal, or use the offscreen snapshots (see
  "Testing").

### Known limitations

1. **PostScript compatibility**. Some PS/EPS files need Ghostscript as a fallback, especially
   when a document relies on interpreter-specific commands.
2. **File dialogs cannot be restricted by extension**: GPUI Kit's (`gpui`) `PathPromptOptions`
   / `prompt_for_new_path` have no extension-filter parameter, and none of the three native
   dialogs passes one. The program therefore picks the save format from the extension (`.csv` /
   `.npy` / plain text) and validates the type when opening; saving without an extension can only
   produce the plain-text format.
3. **On Windows the offscreen snapshots contain layout but no text**: Windows renders text through
   DirectWrite, and the WGPU headless renderer never uploads those glyphs (macOS/Linux go through
   cosmic-text and are fine). The assertions are still meaningful; judging the on-screen text
   requires a real window.
4. **No GPUI-compatible font means no start** (a container with only Liberation Sans, for example):
   this is upstream GPUI behaviour. All visible strings are ASCII now, but the font fallback list
   itself cannot be empty.

The detailed debugging notes, the per-platform checklist of what still needs testing and the
regression list live in [PORTING.md](PORTING.md) (Chinese).

## Building

```sh
# From the directory containing Cargo.toml
cargo build --release      # output: target/release/g3data-rs
cargo test --locked -r --lib
```

### macOS: a double-clickable .app

**Do not double-click `target/release/g3data-rs`**: it is a Unix executable, Finder hands it to
Terminal.app, and a command-line window appears next to the program window. Package it into a real
application bundle instead — double-clicking `g3data-rs.app` then only opens the program window:

```sh
./scripts/make-macOS-app.sh      # writes dist/g3data-rs.app
open dist/g3data-rs.app    # or just double-click it in Finder
```

The script puts the release binary, its icon and an `Info.plist` (application name `g3data-rs`,
version read from `Cargo.toml`) into `Contents/` and refreshes the Launch Services cache — that is
the whole bundle: no README, no licence, no screenshots. The icon can be regenerated with
`scripts/make-icon.swift`.

A working tree copied back from Windows/WSL often loses the executable bit of the scripts; the
symptom is `permission denied: ./scripts/make-macOS-app.sh`, and `chmod +x scripts/*.sh` fixes it
(the git record in the repository does carry the executable bit).

Two things to know before compiling:

- Xcode command-line tools are required (`xcode-select --install`). The macOS bindings are
  generated by `gpui_platform_apple`'s build script with **cbindgen** (pure Rust), so neither libclang
  nor any SDK environment variable is needed.
- gpui compiles its shaders with `metal` at build time by default; the `gpui_platform` dependency
  pulled in by `gpui-kit` enables `runtime_shaders`, which moves that to run time. That is why the
  command-line tools alone (without full Xcode and the Metal Toolchain) are enough to build.

### Linux / WSL

You need a Rust toolchain, `pkg-config`, clang and gpui's graphics dependencies (package names
differ slightly between distributions):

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

A binary links against the glibc of the machine that built it, so **a build is only as portable as
its build host**. The CI artifacts are built inside an Ubuntu 20.04 container, which keeps the
requirement at **glibc ≥ 2.31** (Ubuntu 20.04 and newer); building on a newer distribution raises it
to that distribution's glibc (22.04 → 2.35, 24.04 → 2.39). **Do not raise the Ubuntu version of that
container in `.github/workflows/build.yml`**: the maintainer's local machine is Ubuntu 20.04
(glibc 2.31), so GitHub-built binaries that require a newer glibc will not start there.

GPUI's text stack needs at least one common sans-serif font (DejaVu Sans / Noto Sans / Ubuntu /
Segoe UI …). All visible strings are ASCII (`X1`, `log10`, `>`) and no longer depend on subscripts
or geometric symbols, but if a container only has a font that is missing from GPUI's fallback list
(such as Liberation), GPUI panics at startup (upstream behaviour).

Open/Save go through the XDG Desktop Portal first (`xdg-desktop-portal` plus the desktop
environment's backend, installed by default on mainstream desktops). In sessions without
`XDG_CURRENT_DESKTOP` — SSH, X forwarding, plain X11 — the portal backend often cannot reach the
display, so the program uses an installed `zenity` (or `kdialog`) directly. In a desktop session,
the app waits for the user to finish selecting a file. If the portal reports an error, the app
tries an installed helper. If the portal hangs, start the app with the helper override below.

`G3DATA_FILE_DIALOG=portal` forces the native portal, `G3DATA_FILE_DIALOG=fallback` forces
zenity/kdialog.

Under WSLg the program switches to X11 by itself (WSLg's Wayland version is incompatible with the
backend); force it with `G3DATA_DISPLAY=x11` or `G3DATA_DISPLAY=wayland` when needed.

Some terminals/SSH sessions export `DBUS_SESSION_BUS_ADDRESS` as an empty string; zbus treats it as
an invalid address and Open/Save As fail with `ZBus Error: address error: invalid address`. At
startup the program removes the empty value so zbus falls back to `$XDG_RUNTIME_DIR/bus`.

`File > Capture Screen…` probes the desktop's own region-capture tools in this order (most of them
are front ends for the Screenshot portal) and uses the first one it finds:

```
gnome-screenshot → spectacle → flameshot → grim + slurp → scrot → maim
```

If none is installed it suggests the system screenshot shortcut plus `File > Paste Image`. A
capture is written to a temporary PNG, read into memory and deleted immediately; before capturing,
the window minimises itself to clear the view and restores afterwards.

### Windows

Use stable Rust (tested with 1.100.0 on macOS), the "Desktop development with C++" workload of VS 2022 Build Tools and the
Windows SDK. `cl.exe` / `link.exe` do not have to be on `PATH`; rustc finds them by itself.

- **`rc.exe`**: the resource compiler is needed in two places — `gpui`'s default
  `windows-manifest` feature links the application manifest into `gpui.lib`, and this repository's
  `build.rs` links the icon and version information into the executable. Both find the SDK on their
  own; `rc.exe` does not have to be on `PATH`.
- **Do not embed a second manifest**: the one from `gpui` already declares asInvoker,
  Common-Controls 6, `PerMonitorV2` DPI awareness and the Windows 10 `supportedOS` entry. A second
  manifest with the same resource name fails to link (`CVTRES: fatal error CVT1100: duplicate
  resource ... type MANIFEST`).
- **No fxc needed**: shaders are compiled at run time, so the build does not depend on `fxc.exe` /
  `GPUI_FXC_PATH`.
- Keep the artefacts separate from Linux:

  ```powershell
  $env:CARGO_TARGET_DIR = "target-windows"
  cargo build -r
  ```

  The output is `target-windows\release\g3data-rs.exe`. None of the Linux graphics libraries are
  needed.
- The release build is a **GUI subsystem** binary, so double-clicking never shows a console. The
  downside is that `g3data-rs.exe --help` prints nothing in a terminal; use
  `cargo run -r -- --help` or a debug build when you need help output.
- Windows has no usable region-capture chain, so `File > Capture Screen…` is **greyed out** and its
  shortcut is not bound. Take a screenshot with `Win+Shift+S` and press `Ctrl+Shift+V`; the empty
  window's hint does not mention the capture entry either.
- Ghostscript is optional for EPS/PS. The installed executables are called
  `gswin64c.exe` / `gswin32c.exe`; the program looks for them on `PATH` and in
  `%ProgramFiles%\gs\*\bin` (a `gs.exe` is accepted as well).
- **Packaging**: `.\scripts\make-windows-app.cmd` (recommended) or
  `.\scripts\make-windows-app.ps1` builds the portable folder and the `.zip` (`-NoBuild` packages
  only, `-NoZip` skips compression, `-Features gpui-fast` packages the alternative engine,
  `-Offline` uses the local crate cache). The folder holds nothing but `g3data-rs.exe` — no
  README, no licence files; the script checks the GUI subsystem and the version resource itself. The artefacts are unsigned — see the SmartScreen note above.
- **If `.ps1` reports that running scripts is disabled**: Windows clients default to the
  `Restricted` execution policy, which rejects every PowerShell script before it is loaded,
  regardless of where the file came from. The `.cmd` wrapper already passes
  `-ExecutionPolicy Bypass` for that one process, so simply use the `.cmd`; to drive the `.ps1`
  directly:

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\make-windows-app.ps1
  # or allow local scripts for the current user only (no admin rights, one-time change)
  Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
  ```

- **`cargo test -r --test snapshot` needs an extra dev-dependency** (`gpui_renderer_wgpu` in
  `Cargo.toml`): GPUI's platform layer provides no offscreen renderer on Windows, so the test builds
  its own WGPU renderer. Without it the test panics with `no HeadlessRenderer configured`.

## Icons and desktop integration

All three platforms show the same picture in different formats: `assets/g3data.icns` on macOS,
`assets/g3data.ico` on Windows and the PNGs under `assets/icons/hicolor/` on Linux. The latter two
are resampled from the 1024×1024 image inside the `.icns`, so regenerate them after changing the
artwork:

```sh
./scripts/make-platform-icons.sh           # needs ImageMagick 7; unpacking .icns also needs macOS iconutil
./scripts/make-platform-icons.sh icon.png  # on Windows / Linux, pass a 1024×1024 PNG instead
```

| File | Purpose |
| --- | --- |
| `assets/g3data.ico` | Windows icon: seven sizes 16/24/32/48/64/128/256; 256 is a PNG entry, the rest are 32-bit DIBs with an AND mask |
| `assets/icons/hicolor/<N>x<N>/apps/g3data-rs.png` | freedesktop icon theme, 16…512 |
| `assets/g3data-rs.desktop` | application menu entry: `Icon=g3data-rs`, `Exec=g3data-rs %f`, `StartupWMClass=g3data-rs` |

### Windows: icon and version information (already embedded)

Explorer, the taskbar and Alt+Tab read the resources **embedded in the executable**; dropping an
`.ico` next to it is not enough. This project's `build.rs` already does that: for a Windows target
it generates an `.rc` file that links `assets/g3data.ico` and a `VERSIONINFO` block (file version,
product name, GPL-2.0-or-later copyright) into `g3data-rs.exe`. After building you can verify it
with:

```powershell
[System.Diagnostics.FileVersionInfo]::GetVersionInfo(".\g3data-rs.exe") |
    Select-Object FileVersion, ProductName, FileDescription
```

On macOS / Linux `build.rs` compiles to nothing: it tests the **target** platform via
`CARGO_CFG_TARGET_OS` rather than `#[cfg(windows)]`, because a build script is compiled for the
*host* and the latter would be false when cross-compiling. The application manifest (DPI awareness,
Common-Controls 6) comes from `gpui`; this project does **not** embed another one, because a
duplicate resource name fails to link.

If you build an installer with Inno Setup / NSIS, those can reference `assets/g3data.ico` directly
as the shortcut icon.

### Linux: a binary tarball and an AppImage tarball

```sh
./scripts/make-linux-app.sh                  # build release and package
./scripts/make-linux-app.sh --install        # install into ~/.local
./scripts/make-linux-app.sh --features gpui-fast
```

Default output — two tarballs, each holding one runnable artefact:

- `dist/g3data-rs-<version>-linux-<arch>.tar.gz`: the plain build output, `target/release/g3data-rs`,
  as a single executable file. `tar -xzf …` and run it; its arguments are the usual ones.
- `dist/g3data-rs-<version>-linux-<arch>.AppImage.tar.gz`: the **AppImage** — one executable file
  that also carries the desktop entry and icon set, so it needs no installation. It is tarballed so
  its executable bit survives downloads that drop Unix modes; the CI workflow installs
  `appimagetool`, so every release has one. The AppImage is a **thin** bundle: system libraries
  (GTK/Vulkan/X11/Wayland …) still come from the host.

`dist/g3data-rs.AppDir/` is assembled on the way — `appimagetool` needs a tree with `AppRun`,
`usr/bin/g3data-rs`, the `.desktop` entry and the icon set — and left on disk, but it is an
intermediate, not a deliverable. Without `appimagetool` only the binary tarball is produced.

The `--features gpui-fast` artefacts carry a suffix, but they share the `app_id` / desktop entry
with the regular build, so `--install` overwrites the regular entry.

`--install` copies the binary, the `.desktop` file and all hicolor icons from 16 to 512 into
`--prefix` (default `~/.local`) and refreshes the icon/desktop databases where possible; for a
system-wide install:

```sh
cargo build --release
sudo ./scripts/make-linux-app.sh --no-build --install --prefix /usr/local
```

### Linux: installing icons and the .desktop file by hand

If you would rather not use the script, copy things yourself (this is what the script does):

```sh
install -Dm755 target/release/g3data-rs ~/.local/bin/g3data-rs   # make sure it is on PATH
for s in 16 24 32 48 64 128 256 512; do
    install -Dm644 "assets/icons/hicolor/${s}x${s}/apps/g3data-rs.png" \
        "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/g3data-rs.png"
done
install -Dm644 assets/g3data-rs.desktop "$HOME/.local/share/applications/g3data-rs.desktop"
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
```

For a system-wide install replace `~/.local` with `/usr/local` (with `sudo`). The window's `app_id`
is `g3data-rs` (`WindowOptions` in `src/lib.rs`), matching the `.desktop` file's `StartupWMClass`
and its file name — that is what makes the taskbar and Alt+Tab use this icon instead of a generic
gear. If the icon does not appear after installing, log out and back in so the desktop rescans the
icon theme.

## Vector graphics (PDF / PostScript / EPS / SVG)

GPUI draws bitmaps. The built-in renderers handle PDF, SVG, PS and EPS without extra software.

| Format | Renderer | External dependency |
| --- | --- | --- |
| PDF | built-in `hayro` (pure-Rust PDF rasteriser), first page, white background | none |
| SVG | built-in `resvg` / `usvg` | none |
| PS / EPS | built-in `stet` with embedded fonts | none |

On Windows the `convert` entry skips the disk utility with the same name in the system directory
(see the details below).

Only when the built-in renderer fails (a damaged file, an unsupported PDF feature) does the program
fall back to the external converter table below, using the first one that succeeds:

| Format | Tried in order |
| --- | --- |
| PDF | `pdftocairo` → `pdftoppm` → `mutool` → `gs` → `sips` |
| PS / EPS | `gs` → `magick` / `convert` → `sips` |
| SVG | `rsvg-convert` → `magick` / `convert` → `inkscape` |

PostScript uses a fresh stet interpreter per document with host access disabled, a five-second interpreter deadline and a 128 MiB PostScript VM budget. The built-in raster is limited to 16,000 pixels per side and 64 million pixels overall. External converters have separate limits. Use `G3DATA_VECTOR=external` to bypass built-in renderers for comparison.

```sh
# Optional fallback for EPS/PS
brew install ghostscript          # macOS
sudo apt install ghostscript      # Debian / Ubuntu
sudo dnf install ghostscript      # Fedora
```

After installing Ghostscript on Windows there is no need to touch `PATH`: the program looks for
`gswin64c.exe` / `gswin32c.exe` in `%ProgramFiles%\gs\*\bin` (and accepts a `gs.exe` on `PATH`).
The empty window always lists PostScript / EPS. The built-in stet renderer does not need
Ghostscript; `G3DATA_VECTOR=external` only changes the rendering path used when loading a document.

Details:

- The initial render is **150 dpi** (screen resolution): an A4 page becomes about 1240×1754 pixels,
  roughly 8.7 MB once decoded to RGBA, so it opens fast and uses little memory.
- **Sharpness comes from re-rendering on demand, not from stacking resolution up front**: when one
  image pixel is stretched beyond one physical pixel (zooming in, or an image smaller than the
  window), the vector page is re-rendered in the background at the density currently needed and the
  sharper version replaces it after a few hundred milliseconds, without moving the picture or the
  control points. The limits are 64 megapixels / 12000 pixels per side / 1600 dpi — A4 reaches
  about 1000 dpi; beyond that it would cost hundreds of MB. Command-line `-s 2` asks for that many
  times more pixels when opening; normally you just zoom with View zoom and the resolution follows.
- **Only the first page is rendered**: g3data handles one graph at a time and the original had no
  notion of multiple pages either. Split multi-page PDFs first.
- PDF is rendered by page size (user space is 72 dpi, so the requested dpi becomes a scale factor).
- SVG has no physical page size, so it is converted at **8 inches wide** (150 dpi → 1200 px); that
  makes it gain resolution with zoom exactly like PDF.
- `<text>` inside an SVG is laid out with **system fonts**: `usvg`'s font database is empty by
  default, so the program scans the system fonts once on first render (and reuses them), which is
  why axis ticks and legend labels are not lost; a missing family falls back through the SVG
  generic names (serif / sans-serif).
- `sips` is the macOS **last resort** and can only render at the page's own 72 dpi (about 595×842
  for A4), so it is imprecise. Both PDF and EPS/PS can end up there; but once an external converter
  **has been installed and run** (even if it failed), `sips` is not used to silently degrade the
  output — you get an error instead of a blurry page with no explanation.
- **Launching the `.app` from Finder** gives the process a minimal `PATH` (usually something like
  `/usr/bin:/bin`) without Homebrew's `/opt/homebrew/bin`, so Ghostscript / ImageMagick would be
  misdetected as "not installed" and the program would silently fall back to `sips`. That is why
  the common install prefixes (Apple Silicon / Intel Homebrew, MacPorts, Linuxbrew) are searched
  explicitly: double-clicking and running from a terminal see the same tools.
- Failures say which stage failed: if the **built-in renderer rejected the document** you get its
  reason (e.g. `could not be parsed`) followed by what external converter could be installed; if a
  converter **was installed but failed**, the file may be damaged or use unsupported features.
  Seeing only "no converter was found" means no external converter exists at all.
- **PDF/SVG write no temporary files**: the built-in renderers pass their pixel buffers directly
  to the viewer, skipping PNG encoding and decoding. PDF and SVG still open when `%TEMP%` is not writable or `/tmp`
  is read-only in a container (this was a real bug: earlier versions wrote the PNG to the system
  temp directory, and when that failed every PDF/SVG was reported as broken while PNG/JPEG kept
  working). Only the external converters (Ghostscript, `pdftocairo`, …) still need a temp file,
  which is read back into memory and deleted immediately afterwards.
- On Windows, ImageMagick 6's `convert` collides with the system's own
  `C:\Windows\System32\convert.exe` (the FAT→NTFS disk utility); the program skips the latter, so an
  EPS file is never handed to the disk tool and "no Ghostscript installed" is never misreported as
  "damaged file".

## Running

```sh
g3data-rs [OPTIONS] [FILE]...
```

The command-line options are essentially the original ones (`-e` was removed, see below):

| Option | Meaning |
| --- | --- |
| `-w`, `--width <W>` | maximum image width; larger images are scaled down to it |
| `-h`, `--height <H>` | maximum image height (note: `-h` is height here, not help) |
| `-s`, `--scale <S>` | scale the image by a factor |
| `--lgx` / `--lgy` | base-10 logarithmic scale for the X / Y axis (the old `--lnx` / `--lny` still work as aliases) |
| `--x0 --x1 --y0 --y1` | preset the control-point values (you still have to click their positions on the image) |

Every packaged form takes the same arguments, because each one ends up running the same binary:

```sh
./g3data-rs-0.3.3-linux-x86_64.AppImage graph.png          # Linux, single file
./g3data-rs-0.3.3-linux-x86_64.AppImage --help
./g3data-rs-0.3.3-linux-x86_64.AppImage --lgx --lgy --x0 0 --x1 10 fig.pdf
g3data-rs.exe graph.png                                    # Windows
```

The AppImage is an ordinary executable: its `AppRun` is `exec …/usr/bin/g3data-rs "$@"`, so
options, several files and `--help` all arrive unchanged. (Needs FUSE at runtime; without it, use
`APPIMAGE_EXTRACT_AND_RUN=1`.)

A macOS `.app` is a directory, so the shell cannot run it directly — run the executable inside it,
which is the same binary:

```sh
./g3data-rs.app/Contents/MacOS/g3data-rs graph.png     # full argv, output stays on the terminal
open -n -a "$PWD/g3data-rs.app" --args graph.png       # launched as a real app (no terminal)
```

`open` alone only asks LaunchServices to start the bundle — it forwards no arguments unless `--args`
is used, and `-n` forces a new process so the arguments are not silently dropped when an instance is
already running. Use the `Contents/MacOS` form whenever you want to see `--help` or any output.

## Using the program

Shortcuts use `Cmd` on macOS and `Ctrl` on Linux / Windows; below they are written `Ctrl/Cmd`.

Menus: File (Open `Ctrl/Cmd+O`, Paste Image `Ctrl/Cmd+Shift+V`, Capture Screen…
`Ctrl/Cmd+Shift+C`, Save As `Ctrl/Cmd+Shift+S`, Close Image, Close `Ctrl/Cmd+W`), View (Zoom in
`Ctrl/Cmd++`, Zoom out `Ctrl/Cmd+-`, Fit to window `Ctrl/Cmd+0`, Full Screen `F11`), Help (About).
The three panels in the left column are permanent; there is no way to hide them.

| Action | Effect |
| --- | --- |
| Left click on the image | record a data point (or drop the pending control point) |
| Arrow keys (pointer over the image) | nudge the placement crosshair: one image pixel per press at 100 % and above, at least one screen pixel when zoomed out; once the crosshair is shown a left click lands on it instead of the mouse position, and moving the mouse returns control. With an axis value field focused, the arrow keys still move the caret |
| `Space` / `Enter` (crosshair active) | place a point at the crosshair, equivalent to left-clicking it, without touching the mouse; if a control point is pending, that point is dropped instead |
| Middle click on the image | place the X1, then the X2 control point |
| Right click on the image | place the Y1, then the Y2 control point |
| `Alt+1 … Alt+4` | choose which control point to place next |
| Drag an image or vector document onto the window | opens it in an empty window; with an image already loaded it opens a new window |
| `Ctrl/Cmd+Shift+V` / File > Paste Image | open the clipboard image as a new image |
| `Ctrl/Cmd+Shift+C` / File > Capture Screen… | call the system capture tool, select a region, and start digitizing when the mouse is released |
| Wheel / `Shift`+arrow keys / `PageUp`, `PageDown` / `Home` | scroll the image (unshifted arrows belong to the crosshair) |
| `Ctrl/Cmd` + wheel | zoom in / out around the cursor (1 % – 800 %) |
| `Ctrl/Cmd` + `+` / `-` / `0` | zoom in / out / fit the whole image |
| Drag the scrollbars | scroll the image; clicking the empty part of a scrollbar pages |

The left column contains, top to bottom: the Remove buttons, Zoom area (4× magnifier that follows
the cursor, with a translucent crosshair crossing the whole viewport whose intersection is the
pixel under the cursor), **Sort output points** (which axis the exported points are sorted by;
three short options `None` / `By X` / `By Y` on one row; the `View` below lists the digitized
points in a table (see below), and `Save As…` exports them — identical to `File > Save As…`), and
View zoom. The upper right holds Axis points and Processing information; the latter has the
`log10 x` / `log10 y` checkboxes under Number of points, which switch that axis to a base-10
logarithmic scale (`--lgx` / `--lgy` on the command line).

A few usage details:

- **Logarithmic axes are base-10**: the `log10 x` / `log10 y` checkboxes (command line `--lgx` /
  `--lgy`, with the old `--lnx` / `--lny` kept as aliases) put that axis on a common-logarithmic
  scale. The base cancels out in the interpolation (`v = v₁·(v₂/v₁)^t`), so the numbers are
  identical to the original C code's `log()`/`exp()`; calling it `log10` everywhere just stops the
  label, the option name and the implementation from contradicting each other (`ln` is easily
  misread as natural logarithm).
- **You can digitize without starting from a file**: `File > Paste Image` (`Ctrl/Cmd+Shift+V`)
  reads the clipboard image directly, and `File > Capture Screen…` (`Ctrl/Cmd+Shift+C`) moves the
  window out of the way, hands over to the system capture tool and loads the selection as soon as
  the mouse is released. An empty window shows it in place, a window that already has an image
  opens a new one, exactly like File > Open. Such images have no source file: the title shows
  `Pasted image` or `Screenshot`, zooming never triggers a vector re-render (a screenshot is a
  bitmap), and `Save As` falls back to the user's home directory. On macOS it runs
  `/usr/sbin/screencapture -i -s -c -x` (region only, to the clipboard, silent); if the system
  blocks it, grant the permission under "System Settings > Privacy & Security > Screen Recording".
  On Linux see the tool list above. Cancelling the selection quietly returns to the window without
  an error. On Windows a `Win+Shift+S` screenshot pastes directly: the framework's clipboard reader
  only understands PNG/GIF/JFIF/SVG while the Windows capture tool publishes `CF_DIB`, so the
  program reads `CF_DIB`/`CF_DIBV5` itself (see `src/clipboard_image.rs`) and converts it to PNG.
  One known limitation: when the macOS clipboard holds text *and* an image (copying an image
  straight from a web page, for instance) the framework only sees the text, so `Paste Image` says
  there is no image; use the system capture, or save the image to a file and `Open…` it.
- **File > Close Image closes the image, not the window**: the image, the four control points, the
  data points and the readout are cleared and the window returns to its freshly started
  "No image loaded" state with the title `g3data-rs - no file`. A later File > Open then loads the
  new image **into the same window** (no extra window), and so does a drop. `File > Close`
  (`Ctrl/Cmd+W`) still closes the whole window.
- **Remove all points** clears the picked data and keeps the four axis reference points and
  their values. The button is disabled when there are no data points.
- **Files load in the background** when opened from the command line, the file dialog, or drag
  and drop. The image is fitted once loading completes.
- **The image fits the window automatically**: opening (or dropping) an image scales it down to
  fit, so the whole graph is visible at once; an image smaller than the window stays at 1:1
  without being enlarged. After that you can zoom with `Ctrl/Cmd`+wheel or `+`/`-`, and `0` returns
  to the fit.
- **100 % in View zoom means "the whole image just fills the window"**, not 1:1 original pixels. It
  is the reference so the number does not jump when the render resolution changes — what you see
  stays the same size. The `−`, `+` and `Fit` buttons sit at the bottom of the left column.
- **Vector pages sharpen themselves when zoomed**: once one image pixel is stretched beyond one
  physical screen pixel (on Retina roughly above 100 %), the program re-renders the PDF/EPS/SVG at
  a higher resolution in the background and swaps the display bitmap. The reference points and data
  points keep their document coordinates, so exported readings stay the same.
- **Choosing a reference point moves focus to the image**. Click its Set point button or press
  `Alt+1 … Alt+4` to leave the current value field. After you click the point on the image, its
  own value field gets focus and selects the text so you can type the new value directly.
- **Processing information switches to scientific notation when needed**: everyday magnitudes keep
  the original `%.5f` (`12.34568`), while values below `1e-4` or at or above `1e6` switch to
  scientific notation, avoiding `0.00000` or a long string of zeros: `1e-6`, `2.3456e7`, `1.3e-32`.
  The mantissa keeps at most five decimals, trailing zeros trimmed.
- **Transparent backgrounds are composited onto white**: PNG/GIF files with alpha are blended with
  white before display, otherwise the grey viewport would show through and thin curves would be
  almost invisible. The compositing happens before scaling and introduces no dark fringes.
- **Saving and the table require valid calibration**. Place all four reference points and supply
  two distinct finite values for each axis. Logarithmic axes require positive values. The two
  points on each axis must be distinct, and the axes must be sufficiently far from parallel.
  Save As and View report invalid calibration before checking whether you have picked data points.
- **View opens a separate values-table window**: the table is `gpui-component`'s `DataTable`, with
  `x` / `y` columns and one row per data point. The two columns split the width the table is laid
  out at, so widening the window widens the readout instead of leaving empty space on the right;
  there is no horizontal scrollbar to chase, because the columns always fit.
- **The number of decimals comes from the digitizing precision**, not from fixed significant
  digits: the picking error — half a pixel times the gradient of the value field, so half a pixel of
  value on an upright linear axis, which is the number the original `CalcPointValue` produced there
  — decides the precision, and every row and column keeps **one digit more than the first
  significant digit of that error**: an error of `±0.004` shows `0.0001`, `±0.064` shows `0.001`.
  On a logarithmic axis the error changes with magnitude (one digit per decade), so each row is
  computed from its own pixel instead of making "the high-magnitude rows all noise digits". When no
  error is available (a degenerate transform) it falls back to 8 decimals.
- Two settings share **one row** under the table: **Sort data:** (`None` / `By X` / `By Y`) on the
  left and **Format:** (`Scientific` / `General`) on the right. `Scientific` is fixed scientific
  notation (`1.2345e0`); `General` is `%g`-style (`12.345`, `12.000`, `-34532.000`, `1.2340E24`);
  integer values keep a decimal point, and `E` is used only for very large or very small
  magnitudes. The table right-aligns numbers in the theme's monospace font. Both formats pad
  the fractional part to the precision shown for that reading.
- **The three `Sort data` options are the same setting as Sort output points in the main window**:
  choosing one in either window updates the other, and the main window's `Save As…` exports in that
  order too.
- Below the table there are three equal-width buttons, centred: `Save As…`, `Copy table` and
  `Delete`. The first uses exactly the same export formats, default directory and extension rules as
  the main window; `Copy table` puts the whole table (header included) on the clipboard as
  tab-separated text, which pastes into a spreadsheet or Origin as two columns with the numbers in
  the currently selected format and precision.
- **Select a row to locate its point on the graph.** A hollow red double ring replaces the small
  square at the selected point. The center stays clear at every zoom level. Selecting another row
  moves the ring. Clearing the selection, changing the sort order or closing Values restores the square.
- **Click a row to select it; `Delete` removes that point from the main window as well** (the
  selected row is highlighted, and the button is greyed out when nothing is selected). After the
  last point is gone the window closes itself, since there is nothing left to show. The window does
  not block the main window (you can keep digitizing while looking at the table), it follows points
  and calibration changes in real time, and it closes when the main window closes; `Ctrl/Cmd+W`
  alone closes just the table, and clicking `View` again reopens it (reusing the same window instead
  of stacking a second one).
- **Save As picks the output format from the extension**, numbers always at `%.12g`, one point per
  line:

  ```
  x  y              # .txt / .dat etc., the original format (space-separated)
  x,y               # .csv: header row x,y, comma-separated
  ```

  `.npy` is supported as well: it writes a NumPy 1.0 float64 array of shape `(n, 2)`, so
  `np.load(f)` yields the `(x, y)` columns and `data[:, 0]` / `data[:, 1]` work directly.

## Differences from the original

This section records *why* things are done this way and the implementation trade-offs; for whether
a feature exists, see the comparison table above. To keep the look and feel without GTK, the
following are equivalent reimplementations or added conveniences:

- **Four-point calibration uses an affine transform.** The line through X1 and X2 defines the
  X axis, and the line through Y1 and Y2 defines the Y axis. The axes may be rotated or oblique.
  To read X, project the picked point onto the X axis along a line parallel to the Y axis, then
  interpolate between the X reference values. Apply the same rule with the axes exchanged to
  read Y. The C version already handled many oblique axes, but its formula divided by the
  horizontal component of the X axis and the vertical component of the Y axis. Either component
  could be zero on a valid chart, for example after a 90° rotation. The Rust version solves both
  directions using their determinant and rejects parallel or nearly parallel axes.

- Widgets come from `gpui-component`: the menu bar is three `Button`s with dropdown menus (menu
  item actions, shortcut hints, disabled and checked states are generated by the component), axis
  value fields are `Input`/`InputState`, checkboxes and radio groups are `Checkbox` / `RadioGroup`,
  About and errors use `Dialog`/`AlertDialog`, and the values window uses `DataTable`.
  `src/theme.rs` maps their design tokens onto the GTK2 grey palette and reduces the corner radius
  to 3 px. Component font sizes derive from the window rem, which this project sets to **14**, so
  the component library's uniform `Size::Small` tier is `text_sm ≈ 12.25 px` (menu items, buttons,
  checkboxes, inputs, table cells) — matching the 12 px of the custom-drawn parts; buttons are then
  explicitly padded to the original 23 px row height and 8 px horizontal padding. **Do not** set the
  rem to 12: that drops `text_sm` to 10.5 px and `text_xs` to 9 px, which is what made the menus and
  checkboxes look too small before. Only the image viewport itself is still custom-drawn: the
  picture, control-point/data-point markers, the zoom lens and the scrollbars — all pure canvas
  content. Radio-button text (`None` / `By X` / `By Y`, `Scientific` / `General`) is one step
  smaller than the headings (`OPTION_FONT_SIZE` = 11 px) so that `Sort data:`, `Format:` and
  `Sort output points` stay visually dominant.
- Open/Save use the native dialogs (macOS `NSOpenPanel`/`NSSavePanel`, Windows `IFileDialog`, Linux
  XDG portal or zenity/kdialog); native dialogs cannot host extra controls. The original's **Scale
  image** field inside the open dialog is gone: the resampling it did is exactly what View zoom does
  (same position, same image, same pixels), and keeping it would only make the two zoom systems
  fight each other. Zooming is handled by View zoom alone, with `−` `+` `Fit` buttons at the bottom
  of the left column and the same via keyboard shortcuts and the mouse wheel. The command-line `-s`
  still scales the bitmap while opening, with the original semantics.
- The original's **Value errors / Include errors** export columns are gone: exports now have just
  the `x y` columns, and the `-e` option was removed with them. The error estimate itself is not
  lost — it decides how many decimals the table shows (see "View" above), because "how far can this
  reading be trusted" is its only reliable use; writing it into the file as an error column would
  be misleading.
- Full screen uses the native system full screen instead of GTK's borderless maximise.
- The file dialog has no extension filtering (the original filtered by GdkPixbuf-supported formats;
  GPUI's `prompt_for_paths` has no extension/UTI parameter, and none of the three native dialogs
  passes filters); decoding uses the `image` crate, supporting png/jpeg/gif/bmp/tiff/webp/ico/pnm/tga,
  plus pdf/ps/eps/svg through external converters (see "Vector graphics" above). Because the dialog
  never appends a suffix for the user, the save format follows the **extension**: `.csv` gets a
  header, `.npy` a NumPy float64 array, anything else the original space-separated text — so saving
  without an extension produces plain text, which matches the original behaviour rather than losing
  the format.
- The original always displayed an opened image at 1:1 and had no zooming; this version fits the
  image to the window on first open and supports `Ctrl/Cmd`+wheel and `+`/`-`/`0`, and raises the
  render resolution for vector documents as you zoom in. The original also had no drag-and-drop and
  no "focus the value field after placing a control point"; both are new.
- The original's X/Y readout was fixed at `%.5f`, degenerating into `0.00000` or very long numbers
  for very small or very large values; this version switches to scientific notation outside
  `1e-4 ≤ |v| < 1e6` (see above). Exported data files still use the original `%.12g` and are
  unchanged.
- The original drew the GdkPixbuf straight into the canvas, so transparent pixels showed the window
  background; this version composites onto white first.
- **Arrow-key nudging of the placement position** is new: with the pointer over the image the arrow
  keys move a crosshair (one image pixel per press at 100 % and above, at least one screen pixel
  when zoomed out; the system pointer is hidden temporarily and a thin crosshair is drawn), and a
  left click or `Space`/`Enter` drops the point at the crosshair without touching the mouse; moving
  the mouse returns control. Scrolling moved to `Shift`+arrows. Handy for getting roughly right
  first and then landing exactly on the centre of a data point.
- The original had no "close the image, keep the window" action; this version adds **Close Image**
  to the File menu, which clears the image and every calibration/point while keeping the window, so
  the next graph can follow immediately. Zoom area also gained a translucent crosshair spanning the
  viewport, whose intersection is exactly the pixel under the cursor — together with the existing red
  centre marker it makes aiming at data points easier.
- The original could only load images from files; this version adds **Paste Image** and
  **Capture Screen…**: clipboard images and screen selections go through the same in-memory decode
  path, and calibration, digitizing and export work identically. When an image has no source file,
  `Save As` defaults to the user's home directory.
- The original's left column had "Logarithmic scales" (two checkboxes with long labels) and "Point
  ordering", and the View menu could hide the three panels (`F5` / `F6` / `F7`). This version
  shrinks the logarithmic toggles to `log10 x` / `log10 y` and moves them next to the readout,
  renames the ordering to **Sort output points** and puts the export button right under it; the
  panels are permanent and the corresponding menu items and shortcuts are gone.
- The original had no UI for inspecting the digitized values; this version adds **View** to Sort
  output points, which opens a window listing every point's x / y in a table, with a number-format
  switch (scientific / `%g` style), sorting, export, copying the whole table to the clipboard and
  deleting the selected point. All widgets in that window (table, radio buttons, buttons, error bar)
  come from `gpui-component`.
- On macOS, prefer the `g3data-rs.app` produced by `scripts/make-macOS-app.sh` (see above);
  double-clicking the bare executable drags a Terminal window along with it.

## Testing

For repeatable performance checks, run these commands from the crate root with
`G3DATA_VECTOR` unset. Each case has one warm-up and 11 timed loads at each of 150, 300
and 600 DPI. See [PORTING.md](PORTING.md) for timings, sample coverage and limitations.

```sh
cargo bench --locked --bench vector
cargo bench --locked --bench eps -- target/eps-comparison
```

The EPS benchmark needs `gs` on PATH. It renders the bundled Gnuplot and Matplotlib
samples and saves paired PNGs in `target/eps-comparison` by default. Pass another directory
after `--` to change it. The vector benchmark only writes raw BGRA frames if you pass a directory.
Cargo uses the bench profile by default. Add `--profile dev` before `--bench` to match the
measurements in [PORTING.md](PORTING.md).

Run the unit tests and lint checks separately.

```sh
cargo test --locked -r --lib
cargo clippy --locked --all-targets -- -D warnings
```

The 2026-12-09 Linux run reported one `needless_range_loop` warning in `src/window_view.rs` (the
loop over the four marker corners); the loop now iterates the markers directly, and the 2026-12-10
and 2026-12-18 runs are clean on both engines. `cargo build -r` itself has no warnings. Re-run
clippy after a toolchain upgrade — the lints change.

Unit tests in `src/model.rs` cover affine calibration (including axes rotated by 90° and
parallel axes), logarithmic axes, complete finite axis-value parsing, number formatting, sorting,
and export formats. `src/vector/` tests vector-format detection, argument
substitution, converter probing, the Windows Ghostscript executable names, that a same-named disk
utility in the Windows system directory is never taken for ImageMagick, that the first sentence of
an error message is the built-in renderer's reason, **in-process rendering** (using the repository's
`tests/fixtures/example_figure.pdf` and a temporary SVG, checking that the resolution follows the dpi) and
that rendering a page leaves no file in the temporary directory. `src/image_doc.rs` tests
compositing transparency onto white and in-memory decoding (path-less images, scaling, bad data).
`src/clipboard_image.rs` uses a hand-written 2×2 DIB to test clipboard bitmap decoding (including
the bottom-up row order). `src/screenshot.rs` classifies results through a plain `Run` value, so it
also runs on Windows, where there is no `sh`. `src/window_view.rs` covers clipboard-entry detection
and the default save directory. System screenshots still depend on external tools and are not
automated.

`tests/snapshot.rs` is the offscreen UI test: it uses GPUI's headless platform and the platform's
offscreen renderer (Metal on macOS, WGPU on Linux, a self-built WGPU renderer on Windows) to open
real windows, simulate clicks and key presses and save every frame as a PNG, so the interface can be
checked where no screen exists (CI, headless sessions). Without `G3DATA_SNAPSHOT_DIR` it does
nothing; the test must run with `harness = false` on the platform's main thread:

```sh
G3DATA_SNAPSHOT_DIR=/tmp/g3shots cargo test -r --test snapshot
```

On Windows: `$env:G3DATA_SNAPSHOT_DIR="$env:TEMP\g3shots"`. Two preconditions: Linux needs a working
Vulkan (lavapipe inside WSL); and **the system clipboard must not hold an image** — the `keys-*`
scenario proves that the shortcut reaches the action handler by pasting an *empty* clipboard, which
must raise the "no image" alert; with an image already on the clipboard the scenario prints
`keys: skipped` and steps aside.

It renders, in order: the empty window, a window with an image, the three menus, the About/error
dialogs, the arrow-key crosshair, the five input formats (PNG / JPEG / PDF / SVG / EPS),
the Values table window, the graph after selecting a Values row (plus an enlarged crop of its
marker), the same table at 420 px and 860 px
wide, and asserts that "Help > About opens
the dialog", "`Ctrl/⌘+Shift+V` triggers the paste action", "`View` opens the table window", "every
format opens without raising an error dialog", "the `-` and `+` buttons under View zoom are the same
size", "the arrow keys show a crosshair, `Space`/`Enter` drop a point at it and moving the mouse
hides it again", "selecting a row draws the double ring at its point without covering the measured
pixel", "the `x`/`y` columns follow the values window as it is resized", and that the fixed
chrome does not move through repeated resizes. On Windows all
of these assertions pass as well, but the PNGs contain **no text** (see "Known limitations" item 3),
so they cannot serve as a text baseline there.

The build can also switch to GPUI Kit's alternative engine (`gpui-fast`) without touching the code
or the imports:

```sh
cargo run --release --features gpui-fast      # straight from cargo
./scripts/make-macOS-app.sh --features gpui-fast    # packaged as dist/g3data-rs-gpui-fast.app
```

The engine switch is a feature flag, so the same commands exercise the same code:
`cargo test -r --features gpui-fast --lib` and `G3DATA_SNAPSHOT_DIR=… cargo test -r --features
gpui-fast --test snapshot`. On macOS and Linux (2026-12-18) 73/73 and all 46 snapshots passed;
on each platform 45 frames were byte-identical to the default engine and `keys-1-paste.png`
differed only in the blue focus ring around the dialog's OK button (the default engine draws it,
`gpui-fast` does not). On Windows (2026-12-19) 74/74 and all 46 snapshots passed; 43 frames were
byte-identical, and `keys-1-paste.png` plus the two About-dialog frames differed in
1,552 / 1,902 / 1,902 pixels with maximum channel differences of 97 / 48 / 48. The Windows runs
use the WGPU headless renderer for the default engine and `gpui-fast`'s native Direct3D 11
headless renderer for the alternative engine. On WSL (2026-12-19, Rust 1.100.1) 73/73 and all 46
snapshots passed for both engines. Only 8 of the 46 frames are byte-identical between the engines;
the other 38 differ mainly in text rendering (maximum single-channel difference 228), so the WSL
output is not a cross-engine text-pixel baseline. Earlier runs: on 2026-12-10, 67/67 and 44
snapshots passed and were byte-identical; on Linux X11 (2026-12-09) 65/65 + 44 passed, with the
two About-dialog frames differing from the default engine by one pixel each (a single channel
step) and the other 42 byte-identical. One cold Linux snapshot run (2026-12-06) ended with a
SIGSEGV during exit after all assertions had passed; subsequent runs exited cleanly. CI does not
cover this engine; all four environments have now been run.

To regenerate the five Matplotlib fixtures, run the following from the crate root with NumPy
and Matplotlib installed. The script always writes to `tests/fixtures/` and leaves
`gnuplot.eps` untouched.

```sh
python3 tests/make_example_figure.py
```

### Continuous integration

`.github/workflows/build.yml` builds and tests three targets — Linux x86-64, Windows x86-64 and
macOS — and fails on any warning (`clippy -D warnings`). The Windows and macOS jobs run on
`windows-latest` and `macos-latest`; pinning a numbered macOS image breaks as soon as GitHub
retires it (`The configuration 'macos-14-arm64-us-default' is not supported`), so the macOS
architecture is detected at run time with `uname -m` and the package named after it. It does
**not** run the offscreen snapshots: they need a real GPU or a working software adapter, which the
hosted runners cannot provide reliably, so they stay a local check (`G3DATA_SNAPSHOT_DIR=… cargo
test --test snapshot`, see above) and no snapshot files are produced in CI.

Each job then packages its own platform with the script described above and uploads the result:

| Target | Artifact |
| --- | --- |
| `linux-x86_64` | `g3data-rs-<version>-linux-x86_64.tar.gz` (the plain binary) |
| `linux-x86_64` | `g3data-rs-<version>-linux-x86_64.AppImage.tar.gz` (the AppImage; the job installs `appimagetool` first) |
| `windows-x86_64` | `g3data-rs-<version>-windows-x86_64.zip` (just `g3data-rs.exe`) |
| `macos-<arch>` | `g3data-rs-<version>-macos-<arch>.app.zip` (double-clickable bundle; `<arch>` is `aarch64` or `x86_64` depending on the runner) |

Pushing a `v*` tag runs the same matrix and attaches every package to a GitHub release. The Linux
job must keep building inside an Ubuntu 20.04 container (`buildpack-deps:focal`, glibc 2.31):
**do not raise the Ubuntu/container version in `.github/workflows/build.yml`** (for example to
`ubuntu-22.04` or a newer `buildpack-deps` image). The maintainer's local machine is Ubuntu 20.04
with glibc 2.31, and artifacts built against a newer glibc fail there with `GLIBC_2.35 not found`
(22.04 → 2.35, 24.04 → 2.39). The 20.04 container keeps the requirement at 2.31 so downloaded
GitHub binaries run locally and on 20.04 and newer. The Linux job then downloads `appimagetool`
(itself an AppImage, so the step runs it with `APPIMAGE_EXTRACT_AND_RUN=1` and no FUSE is needed)
and finally checks that both the AppImage and the binary are executable, and which glibc version
the binary demands. The macOS bundles are built on GitHub's macOS runners (no local Mac needed) and
are unsigned, so a downloaded copy is subject to Gatekeeper (see "Platform differences").

## Directory layout

| File | Responsibility |
| --- | --- |
| `src/main.rs` | thin entry point: just calls `g3data_rs::run()` |
| `src/lib.rs` | command-line parsing, GPUI startup, window and key bindings (`init()` lets tests reuse the same setup) |
| `src/model.rs` | numeric computation and formatting (the error estimate is kept, but only to decide the table's decimals; includes the txt/csv/npy export and unit tests) |
| `src/image_doc.rs` | image decoding and proportional scaling (file and in-memory entry points; built-in PDF/SVG rendering supplies RGBA pixels directly) |
| `src/file_dialog.rs` | Linux file-dialog fallback: `zenity` / `kdialog` when there is no desktop session or the portal reports an error (the only place where `--file-filter` could be added) |
| [`src/vector/mod.rs`](src/vector/mod.rs) | Format detection, default 150 DPI, first-page dispatch and fallback policy |
| [`src/vector/pdf.rs`](src/vector/pdf.rs) | PDF rasterisation with hayro and direct RGBA transfer |
| [`src/vector/svg.rs`](src/vector/svg.rs) | SVG rasterisation with resvg, system font selection and alpha conversion |
| [`src/vector/postscript.rs`](src/vector/postscript.rs) | EPS/PS interpretation with stet, resource limits and incomplete-page checks |
| [`src/vector/external.rs`](src/vector/external.rs) | External converter discovery, arguments, temporary files and error reporting |
| `src/clipboard_image.rs` | Windows clipboard `CF_DIB` / `CF_DIBV5` reading (GPUI only understands PNG and friends) |
| `src/screenshot.rs` | platform glue for one-shot screen capture (macOS `screencapture`, Linux desktop tool probing) |
| `src/window_view.rs` | main view: layout, mouse/keyboard interaction, menus, scrolling, drag and drop, fit-to-window, output |
| `src/values_view.rs` | the "Values" window: `gpui-component` table, number format, sorting (shared with the main window), export, copy, delete selected, closing with the main window |
| `src/theme.rs` | GTK2 palette; maps it onto `gpui-component` design tokens; canvas marker drawing |
| `src/actions.rs` | menu action definitions |
| `tests/snapshot.rs` | offscreen UI snapshots and interaction assertions (`harness = false`, on the platform's main thread) |
| [`tests/fixtures/gnuplot.eps`](tests/fixtures/gnuplot.eps) | Gnuplot EPS used by the comparison benchmark |
| `tests/fixtures/example_figure.*` | the same error-bar figure in PNG/JPEG/PDF/SVG/EPS, so the snapshot test covers every input path |
| `tests/make_example_figure.py` | regenerates the five Matplotlib fixtures in `tests/fixtures/` |
| [`benches/vector.rs`](benches/vector.rs) | PDF/SVG load timings and optional raw BGRA output |
| [`benches/eps.rs`](benches/eps.rs) | Ghostscript and stet timings with paired PNG output |
| `scripts/make-macOS-app.sh` | packages the macOS application (`dist/g3data-rs.app`) |
| `scripts/make-linux-app.sh` | builds the Linux binary tarball and the AppImage tarball, or `--install` installs the icons and `.desktop` |
| `scripts/make-windows-app.cmd` | launcher for the `.ps1` below: `-ExecutionPolicy Bypass` works around Windows' default `Restricted` policy |
| `scripts/make-windows-app.ps1` | builds the portable Windows folder and `.zip`, self-checks the GUI subsystem and version resource (no signing) |
| `build.rs` | embeds `assets/g3data.ico` and `VERSIONINFO` into the executable on Windows; a no-op elsewhere |
| `scripts/make-icon.swift` | generates the application icon `assets/g3data.icns` (macOS) |
| `scripts/make-platform-icons.sh` | samples the Windows `.ico` and the Linux icons from the `.icns` |
| `assets/g3data.ico` | Windows icon (16…256) |
| `assets/icons/hicolor/` | Linux freedesktop icons (16…512) |
| `assets/g3data-rs.desktop` | Linux application menu entry |

## License

This project is released under the **GNU General Public License, version 2 or later**
(`GPL-2.0-or-later`):

- [LICENSE](LICENSE): the full GPL version 2 text
- [LICENSE-GPLv3](LICENSE-GPLv3): the full GPL version 3 text

The original GTK2 g3data (by J. Frantz and P. Novak) is released under the GPL version 2 or later;
this rewrite is a derivative work built on it.
