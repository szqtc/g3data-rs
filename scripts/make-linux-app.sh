#!/usr/bin/env bash
#
# Build the Linux deliverables.
#
# Two tarballs come out of this script, each holding one runnable artefact and
# nothing else:
#
#   dist/g3data-rs-<version>-linux-<arch>.tar.gz
#       the plain build output: `target/release/g3data-rs` (or `debug/`), one file.
#   dist/g3data-rs-<version>-linux-<arch>.AppImage.tar.gz
#       the AppImage, a single-file executable built from an AppDir with the
#       desktop entry and the freedesktop icon set (only when appimagetool is
#       available). Tarballing it keeps its executable bit across downloads that
#       do not preserve Unix modes.
#
# An AppDir (`dist/g3data-rs.AppDir/`) is assembled on the way — appimagetool
# needs it — and left on disk, but it is an intermediate, not a deliverable.
# `--install` instead copies the binary, desktop entry and icons into a prefix so
# the application menu shows the icon.
#
# Usage:
#   ./scripts/make-linux-app.sh
#       Build release and write the two tarballs above.
#
#   ./scripts/make-linux-app.sh --install
#       Install to ~/.local (binary, .desktop, all hicolor icons).
#
#   ./scripts/make-linux-app.sh --install --prefix /usr/local
#   ./scripts/make-linux-app.sh --features gpui-fast
#   ./scripts/make-linux-app.sh --debug --no-build
#
# The AppImage is a thin bundle: it carries the binary, desktop file and icons,
# but the GPUI/GTK/Vulkan system libraries still come from the host, exactly
# like the normal build. appimagetool is not shipped here; install it from
# https://github.com/AppImage/AppImageKit if you want the single-file output.
set -euo pipefail

cd "$(dirname "$0")/.."

APP_NAME="g3data-rs"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
VERSION="${VERSION:-0.0.0}"
ICON_SIZES=(16 24 32 48 64 128 256 512)
ICON_SRC="assets/icons/hicolor"
DESKTOP_SRC="assets/g3data-rs.desktop"

INSTALL=0
PREFIX="$HOME/.local"
BUILD=1
PROFILE="release"
FEATURES=""

usage() {
    cat <<'EOF'
Build a Linux AppDir with the desktop entry and hicolor icons, then package it
as a .tar.gz and (when appimagetool is installed) an AppImage.

Usage:
  ./scripts/make-linux-app.sh
      Build release and write:
        dist/g3data-rs.AppDir/
        dist/g3data-rs-<version>-linux-<arch>.tar.gz
        dist/g3data-rs-<version>-linux-<arch>.AppImage   (if appimagetool exists)

  ./scripts/make-linux-app.sh --install
      Install to ~/.local (binary, .desktop, all hicolor icons).

  ./scripts/make-linux-app.sh --install --prefix /usr/local
  ./scripts/make-linux-app.sh --features gpui-fast
  ./scripts/make-linux-app.sh --debug --no-build
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --install)
            INSTALL=1
            shift
            ;;
        --prefix)
            [[ $# -ge 2 ]] || { echo "error: --prefix needs a directory" >&2; exit 2; }
            PREFIX="$2"
            INSTALL=1
            shift 2
            ;;
        --debug)
            PROFILE="debug"
            shift
            ;;
        --features)
            [[ $# -ge 2 ]] || { echo "error: --features needs a list" >&2; exit 2; }
            FEATURES="$2"
            shift 2
            ;;
        --no-build)
            BUILD=0
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "error: unknown argument: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

[[ "$(uname -s)" == "Linux" ]] || {
    echo "error: this script builds Linux packages; use scripts/make-macOS-app.sh on macOS" >&2
    exit 1
}

case "$(uname -m)" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="aarch64" ;;
    *) ARCH="$(uname -m)" ;;
esac

FEATURES_SAFE="${FEATURES//,/-}"
OUT_NAME="$APP_NAME"
if [[ -n "$FEATURES_SAFE" ]]; then
    OUT_NAME="$APP_NAME-$FEATURES_SAFE"
fi

BIN="target/$PROFILE/$APP_NAME"
APPDIR="dist/$OUT_NAME.AppDir"
ARCHIVE="dist/$OUT_NAME-$VERSION-linux-$ARCH.tar.gz"
APPIMAGE="dist/$OUT_NAME-$VERSION-linux-$ARCH.AppImage"
APPIMAGE_ARCHIVE="$APPIMAGE.tar.gz"

for size in "${ICON_SIZES[@]}"; do
    [[ -f "$ICON_SRC/${size}x${size}/apps/$APP_NAME.png" ]] || {
        echo "error: missing $ICON_SRC/${size}x${size}/apps/$APP_NAME.png" >&2
        echo "       run ./scripts/make-platform-icons.sh first" >&2
        exit 1
    }
done
[[ -f "$DESKTOP_SRC" ]] || { echo "error: $DESKTOP_SRC not found" >&2; exit 1; }

if (( BUILD )); then
    BUILD_ARGS=()
    [[ "$PROFILE" == "release" ]] && BUILD_ARGS+=(--release)
    [[ -n "$FEATURES" ]] && BUILD_ARGS+=(--features "$FEATURES")
    echo "==> cargo build ${BUILD_ARGS[*]}"
    cargo build "${BUILD_ARGS[@]}"
fi

[[ -f "$BIN" ]] || {
    echo "error: $BIN not found" >&2
    echo "       build it first or drop --no-build" >&2
    exit 1
}

install_app() {
    local prefix="$1"
    local size icon

    echo "==> installing into $prefix"
    install -Dm755 "$BIN" "$prefix/bin/$APP_NAME"
    install -Dm644 "$DESKTOP_SRC" "$prefix/share/applications/$APP_NAME.desktop"
    for size in "${ICON_SIZES[@]}"; do
        icon="$ICON_SRC/${size}x${size}/apps/$APP_NAME.png"
        install -Dm644 "$icon" \
            "$prefix/share/icons/hicolor/${size}x${size}/apps/$APP_NAME.png"
    done

    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "$prefix/share/icons/hicolor" 2>/dev/null || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$prefix/share/applications" 2>/dev/null || true
    fi

    echo
    echo "installed $APP_NAME to $prefix"
    echo "launcher: $prefix/share/applications/$APP_NAME.desktop"
    if [[ ":$PATH:" != *":$prefix/bin:"* ]]; then
        echo
        echo "note: $prefix/bin is not in PATH; the .desktop file uses Exec=$APP_NAME"
        echo "      add it to PATH, or install into a prefix that already is."
    fi
    if [[ -n "$FEATURES" ]]; then
        echo "note: --features variants share the same app id; this replaced the base entry."
    fi
}

if (( INSTALL )); then
    install_app "$PREFIX"
    exit 0
fi

echo "==> assembling $APPDIR ($VERSION, $ARCH)"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons"

install -Dm755 "$BIN" "$APPDIR/usr/bin/$APP_NAME"
# The AppDir carries the application and its own resources: `AppRun` (the entry
# point), the binary, the desktop entry and the icon set. Nothing else — no
# README, no licence text. The desktop entry and icons at the root are what the
# AppImage spec asks for; the usr/share copies make an extracted AppDir usable as
# a normal tree.
install -Dm644 "$DESKTOP_SRC" "$APPDIR/$APP_NAME.desktop"
install -Dm644 "$ICON_SRC/512x512/apps/$APP_NAME.png" "$APPDIR/$APP_NAME.png"
ln -s "$APP_NAME.png" "$APPDIR/.DirIcon"
install -Dm644 "$DESKTOP_SRC" "$APPDIR/usr/share/applications/$APP_NAME.desktop"
cp -a "$ICON_SRC" "$APPDIR/usr/share/icons/"
# `cp -a` keeps whatever mode the working tree has; on a filesystem without Unix
# permissions (a Windows checkout mounted into WSL, for instance) that is 777 for
# everything. Normalise, so the archive only marks the two executables as such.
find "$APPDIR/usr/share/icons" -type d -exec chmod 755 {} +
find "$APPDIR/usr/share/icons" -type f -exec chmod 644 {} +

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
set -e
HERE=$(dirname "$(readlink -f "$0")")
exec "$HERE/usr/bin/g3data-rs" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"

echo "==> archiving the binary"
# One executable, nothing else: this is the plain cargo output.
tar -C "$(dirname "$BIN")" -czf "$ARCHIVE" "$(basename "$BIN")"

if command -v appimagetool >/dev/null 2>&1; then
    echo "==> AppImage"
    # appimagetool is itself an AppImage: without /dev/fuse it has to unpack
    # itself first, which is what this env var asks for (it is a no-op when FUSE
    # is available). `--no-appstream` is passed when the tool knows it, so a
    # missing appdata file is not reported as an error.
    extra=()
    if APPIMAGE_EXTRACT_AND_RUN=1 appimagetool --help 2>&1 | grep -q -- '--no-appstream'; then
        extra+=(--no-appstream)
    fi
    if ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 appimagetool "${extra[@]}" "$APPDIR" "$APPIMAGE"; then
        chmod 755 "$APPIMAGE"
        # Tarballed, so the executable bit survives browsers and file managers
        # that drop Unix modes on extraction.
        echo "==> archiving the AppImage"
        tar -C dist -czf "$APPIMAGE_ARCHIVE" "$(basename "$APPIMAGE")"
    else
        echo "warning: appimagetool failed; keeping the binary tarball only" >&2
        rm -f "$APPIMAGE" "$APPIMAGE_ARCHIVE"
    fi
else
    echo "note: appimagetool not found; keeping the binary tarball only"
    echo "      install appimagetool to also get the AppImage"
fi

echo
echo "built:"
echo "  $ARCHIVE            (the binary)"
[[ -f "$APPIMAGE_ARCHIVE" ]] && echo "  $APPIMAGE_ARCHIVE   (the AppImage)"
[[ -f "$APPIMAGE" ]] && echo "  $APPIMAGE   (same file, not tarballed)"
echo "  $APPDIR   (intermediate tree; appimagetool needs it)"
echo
echo "install into the menu:  ./scripts/make-linux-app.sh --install"
