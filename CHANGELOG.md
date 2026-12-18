# Changelog

All notable changes to this project are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Entries describe user-visible behaviour;
the platform-by-platform status and the remaining gaps live in [PORTING.md](PORTING.md).

## [Unreleased]

## [0.3.3] - 2026-12-19

### Added

- Open EPS and PostScript files with the built-in stet renderer and its bundled fonts.
  Ghostscript remains the first external fallback. Set `G3DATA_VECTOR=external` to compare
  the external rendering path for all vector formats.
- Added [PDF/SVG](benches/vector.rs) and [EPS](benches/eps.rs) benchmarks.
  Both EPS samples ship in `tests/fixtures/`. The EPS benchmark saves matching Ghostscript and stet images.

### Changed

- Split vector rendering into [format-specific modules](src/vector/). Run the benchmarks with
  `cargo bench --bench vector` and `cargo bench --bench eps`.
- Selecting a Values row now marks its point with a hollow red double ring. A light outline
  keeps the ring visible over curves while the center stays clear.
- Upgraded GPUI Kit to 1.0.0 and resvg to 0.49.0. Graph and Values windows now open
  asynchronously. Repeated clicks while Values is opening reuse the pending request.
- Built-in PDF and SVG renderers pass pixels directly to the viewer, skipping PNG encoding
  and decoding. Loading an RGBA image also reuses the decoded buffer.
- Moving the pointer with Values open skips coordinate conversion and sorting when the
  measurements and ordering are unchanged. Canvas redraws share the point list.

### Fixed

- An EPS interpreter error can leave a partially drawn graph. The viewer checks the
  interpreter's recorded error and tries an external converter before displaying the graph.
- The empty-window format hint now writes `PostScript / EPS` with spaces around the slash and
  always lists it. With stet built in, the hint no longer probes for Ghostscript/ImageMagick
  just to decide whether to show the PostScript/EPS entry.
- Windows snapshot tests now use GPUI Fast's native Direct3D 11 headless renderer when the
  `gpui-fast` feature is enabled, instead of passing the default engine's WGPU renderer to the
  other engine's incompatible `PlatformHeadlessRenderer` trait. Both 46-frame suites run again.

### Documentation

- Both READMEs and PORTING.md record the 2026-12-19 Windows rerun on GPUI Kit 1.0.0: both engines
  passed 74/74 unit tests and produced 46 snapshots, with clippy and release builds clean. EPS was
  loaded by the built-in stet renderer. On Windows 43/46 frames are byte-identical between the two
  engines; `keys-1-paste.png`, `menu-2-about.png`, and `menu-2-about-2.png` differ in
  1,552 / 1,902 / 1,902 pixels (maximum channel differences 97 / 48 / 48). The Windows headless
  PNGs still contain no text; real-desktop and packaging results remain the earlier records.
- Both READMEs and PORTING.md record the 2026-12-19 WSL2 / Ubuntu 24.04.2 rerun on Rust 1.100.1:
  both engines passed 73/73 unit tests and produced 46 snapshots each, with clippy and release
  builds clean. The built-in stet EPS test and the Ghostscript 10.02.1 fallback test passed.
  Only 8/46 frames are byte-identical between the two WSL engines; the other 38 differ mainly in
  text glyph rendering (up to 8,993 pixels, maximum single-channel difference 228), while every
  assertion still passes. The cause is not yet identified; WSL real-window and packaging checks
  remain on the earlier records.
- Both READMEs and PORTING.md record the 2026-12-18 macOS and Linux reruns of the restructured
  suite. Each platform passed 73/73 unit tests and produced 46 snapshots on both the default
  engine and `gpui-fast`, with `cargo check --all-targets` and Clippy (`-D warnings`) clean for
  both engines. The `gpui-fast` snapshots differ in one frame, `keys-1-paste.png`, which lacks the
  blue focus ring around the dialog's OK button (1,620 pixels, maximum channel difference 97).
  Linux ran on Ubuntu 20.04 with Ghostscript 9.50; the EPS snapshot was loaded by the built-in
  stet renderer.
- The directory layouts in both READMEs follow the new structure: `src/vector/` is split by
  format, vector samples live in `tests/fixtures/`, and the vector/EPS benchmarks live in
  `benches/`.
- Both READMEs and PORTING.md warn not to raise the Ubuntu version or container in
  `.github/workflows/build.yml`: the Linux job must stay on `buildpack-deps:focal` (Ubuntu 20.04,
  glibc 2.31) so GitHub-built binaries keep running on the maintainer's Ubuntu 20.04 machine.

## [0.3.2] - 2026-12-10

### Changed

- Files opened from the command line, the file dialog, or drag and drop now load in the
  background. A superseded load cannot replace the current image.
- **Remove all points** clears only data points and keeps the four axis reference points and
  their values. The button is disabled when there are no data points.
- Numeric cells in the Values table use the theme's monospace font and remain right-aligned.

### Fixed

- Four-point calibration uses the lines through each pair of axis reference points and solves
  the affine transform with a determinant. Rotated and oblique axes work, including 90° rotations
  that produced `NaN` with the original formula. Parallel or nearly parallel axes are rejected.
- Axis value fields require complete, finite numbers and positive values on logarithmic axes.
  Invalid input invalidates calibration in the readout, Values table, and export.
- Rerendering a vector image at a higher resolution preserves existing measurements and leaves
  unset reference points unset.
- Choosing a reference point with a button or shortcut moves focus from the previous value
  field to the image. Placing the point focuses its value field.
- Linux file dialogs wait for the user's selection. The app falls back to an installed
  helper if the portal reports an error. Use `G3DATA_FILE_DIALOG=fallback` if the portal hangs.

### Documentation

- Both READMEs explain rotated and oblique axis calibration, how it differs from the original C
  implementation, and the rules for valid reference points and axis values.
- Both READMEs and PORTING.md describe the updated Linux file-dialog fallback.
- The 2026-12-10 Linux X11 rerun is recorded in both READMEs and PORTING.md: 67/67 unit tests,
  44 snapshots, clippy clean. The `gpui-fast` numbers remain the 2026-12-09 run (65/65).

## [0.3.1] - 2026-12-06

### Added

- The Linux job now builds inside an Ubuntu 20.04 container (glibc 2.31) instead of on the
  `ubuntu-22.04` runner, so the binary and the AppImage run on Ubuntu 20.04 and newer instead of
  demanding `GLIBC_2.35`. A new check step prints the highest glibc symbol version the binary needs.
- The Linux deliverables are two tarballs with one runnable artefact each:
  `g3data-rs-<version>-linux-x86_64.tar.gz` (the plain `target/release/g3data-rs` binary) and
  `g3data-rs-<version>-linux-x86_64.AppImage.tar.gz` (the AppImage). The CI workflow installs
  `appimagetool` to produce the second, then unpacks both and checks that the binary and the
  AppImage kept their executable bits. The AppDir is now an intermediate tree for `appimagetool`,
  not something that gets shipped.

### Documentation

- README (both languages): how to pass a file and options to each packaged form — the AppImage, the
  executable inside a macOS `.app`, the Windows `.exe` — plus what each package contains and the
  current test counts (67 unit tests / 44 snapshots on WSL, 68 / 42 on Windows; macOS and Linux X11
  last ran the 65-test suite on 2026-12-09).
- PORTING.md: the Values column sizing and the headless `Window::bounds_changed` trap are in the
  regression list, and every per-platform section says which numbers were measured when.

### Changed

- The picking error is now the analytic gradient of the value field (half a pixel times `|dV/dp|`)
  instead of the original's one-pixel-either-side sample along the *diagonal*. The two agree exactly
  on upright axes, but the diagonal mixes the axes once one of them is skewed: at a 45° y-axis tilt
  it reported an x error of 0 (eight decimals in the table) and up to 41 % too much in the other
  direction. On a logarithmic axis the estimate is now the local derivative, which differs from the
  old secant by a few parts per million.
- The Values table's `x` and `y` columns split the width the table is laid out at instead of
  sitting at a fixed 200 px each, so the readout follows the window as it is resized — and the
  horizontal scrollbar that used to appear at every size is gone.
- Packages now carry the application and nothing else beside it: no README, PORTING, CHANGELOG,
  licence text or screenshots at the top level. The Windows `.zip` is a single `g3data-rs.exe` (its
  icon is embedded in the executable), the macOS `.app` holds the binary, `Info.plist` and its
  `.icns`, and each Linux tarball holds one file (the binary, or the AppImage) — the resources each
  platform needs to look and launch like an app.

## [0.3.0] - 2026-12-01

Windows becomes a supported platform, alongside macOS and Linux. The three platforms are now
built, tested and packaged on every push (see *Added* → Continuous integration).

### Added

- **Windows support**: the GUI subsystem build, `%ProgramFiles%\gs\*\bin` handling for Ghostscript
  and the `CF_DIB` clipboard path are documented and covered by tests and real-machine checks.
- **Windows packaging**: `scripts/make-windows-app.ps1` writes a portable folder and a `.zip`, and
  `build.rs` embeds `assets/g3data.ico` plus a `VERSIONINFO` block (version, product name, licence)
  into the executable. `scripts/make-windows-app.cmd` is a launcher for it, because a stock
  Windows client blocks every `.ps1` under the default `Restricted` execution policy.
- **Linux packaging**: `scripts/make-linux-app.sh` builds an AppDir, a `.tar.gz` and (when
  `appimagetool` is present) a thin AppImage, or installs the binary, desktop entry and icons into
  a prefix with `--install`.
- **Keyboard nudging of the placement crosshair**: with the pointer over the image the arrow keys
  move a crosshair (one image pixel per press at 100 % and above, at least one screen pixel when
  zoomed out), `Space` / `Enter` drop a point at it without touching the mouse, and moving the
  mouse hands control back. Scrolling moved to `Shift`+arrows. The Zoom area gained a translucent
  crosshair spanning the viewport, whose intersection is the pixel under the cursor.
- **Linux file dialogs that cannot hang**: `src/file_dialog.rs` falls back to `zenity` / `kdialog`
  when a session has no `XDG_CURRENT_DESKTOP` (SSH, X forwarding) or the XDG portal does not answer
  within five seconds; `G3DATA_FILE_DIALOG=portal|fallback` forces either path.
- **WSLg and broken D-Bus sessions**: the program switches to X11 at startup under WSLg
  (`G3DATA_DISPLAY=wayland|x11` overrides), and clears an empty `DBUS_SESSION_BUS_ADDRESS` so zbus
  falls back to `$XDG_RUNTIME_DIR/bus` instead of failing with `address error: invalid address`.
- **Continuous integration**: `.github/workflows/build.yml` builds and tests Linux x86-64, Windows
  x86-64 and macOS, packages each platform, uploads the packages and, on a `v*` tag, attaches them
  to a GitHub release. Runner images are the moving `*-latest` labels (a pinned numbered macOS
  image stops working the moment GitHub retires it), and the macOS architecture is detected at run
  time so the package is named after whatever the runner is.
- **New tests**: the arrow-key crosshair and `Space`/`Enter` placement, the two View-zoom buttons
  having the same size, "rendering a page leaves no file in the temp directory", the Windows system
  disk utility never being taken for ImageMagick, and the vector failure messages naming the
  built-in renderer's reason first.
- **Bilingual documentation**: this `CHANGELOG.md`, an English `README.md`, a Chinese
  `README.zh-CN.md`, and a rewritten `PORTING.md` (current status, per-platform caveats, regression
  checklist, what is still untested).

### Changed

- Rasterising PDF/SVG now encodes straight into memory and decodes from there; only the external
  converters still use a temporary file, which is read back and deleted immediately.
- Vector failure messages lead with the built-in renderer's reason and then say what to install, and
  on Windows they mention `winget install ArtifexSoftware.GhostScript`.
- SVG text is laid out against the fonts actually installed: `sans-serif` / `serif` / `monospace`
  are bound to real families, and the default `font_family` is one of them.
- macOS bindings are generated with cbindgen, so the bindgen `-isysroot` workaround and the
  `.cargo/config.toml` holding it are gone; only the Xcode command-line tools are needed.
- `scripts/make-app.sh` was renamed to `scripts/make-macOS-app.sh`.
- Test counts grew from 53 to 61 (Windows 62, one `cfg(windows)` case) and the offscreen snapshot
  suite from 35 to 40 frames (38 on Windows, where EPS is skipped without Ghostscript).

### Fixed

- **EPS reported as "damaged" on Windows**: `%SystemRoot%\System32\convert.exe` — the FAT→NTFS disk
  utility, which shares its name with ImageMagick 6 — was picked up as a converter, ran, failed, and
  turned "no Ghostscript installed" into "this file could not be rendered". Converter lookup now
  skips the Windows system directories and no longer falls back to a bare program name.
- **PDF and SVG failed with `os error 5`** (`the rendered page could not be written: Access is
  denied`) wherever the process could not write `%TEMP%`, while PNG/JPEG kept working.
- **SVG `<text>` disappeared on machines without Arial/Helvetica** (a minimal Linux install with
  only DejaVu/Liberation): the generic font families resolved to nothing, so every glyph was
  dropped silently.
- **Windows offscreen snapshots panicked** with `no HeadlessRenderer configured`; the test now
  builds its own WGPU renderer (`gpui-pre-wgpu` dev-dependency). Windows frames still carry no text
  (see PORTING.md P2-7).
- **The `-` and `+` buttons under View zoom had different widths**, because each button sized
  itself to its label and a hyphen is about half the width of a plus; both now use an explicit
  width.
- **Clippy warnings** on both toolchains in use: `clippy::manual_find` in the Windows clipboard
  code, two `needless_range_loop`s in the view, and a needless `return` in the build script.
- **The `keys-*` snapshot scenario failed whenever the system clipboard held an image**; it now
  reports `keys: skipped` instead of asserting against a clipboard it does not control.

### Removed

- `.cargo/config.toml` (macOS bindgen SDK variables), superseded by cbindgen.

## [0.2.0] - 2026-11-30

First public release of the GPUI rewrite: a Rust + GPUI port of the GTK2 g3data that keeps the
original's layout, menus, shortcuts, mouse handling and output format.

- Calibrate the axes with four control points, digitize points by clicking, with the original's
  error estimate deciding how many decimals the values table shows.
- Bitmaps (PNG/JPEG/GIF/BMP/TIFF/WebP/ICO/PNM/TGA) as well as vector documents: PDF and SVG
  rasterised in process (hayro / resvg), PostScript/EPS through Ghostscript.
- Logarithmic axes, output ordering, plain-text / CSV / NumPy export, and a Values table window
  with sorting, formatting, copy and delete.
- Images can come from the clipboard or a screen capture as well as from a file; drag and drop,
  Close Image, fit-to-window and zoom (wheel, `+`/`-`/`0`, vector pages re-render sharper).
- Native dialogues, native full screen, GTK2 colours mapped onto `gpui-component`, macOS `.app`
  bundle, and an opt-in `gpui-fast` build of the same code.

[Unreleased]: https://github.com/szqtc/g3data-rs/compare/v0.3.3...HEAD
[0.3.3]: https://github.com/szqtc/g3data-rs/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/szqtc/g3data-rs/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/szqtc/g3data-rs/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/szqtc/g3data-rs/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/szqtc/g3data-rs/releases/tag/v0.2.0
