#!/usr/bin/env bash
#
# Build a Linux application directory (AppDir) with the desktop entry and the
# freedesktop icon set, then package it as a .tar.gz and, when appimagetool is
# available, as an AppImage. `--install` instead copies the binary, desktop
# entry and icons into a prefix so the application menu shows the icon.
#
# Usage:
#   ./scripts/make-linux-app.sh
#       Build release and write:
#         dist/g3data-rs.AppDir/
#         dist/g3data-rs-<version>-linux-<arch>.tar.gz
#         dist/g3data-rs-<version>-linux-<arch>.AppImage   (if appimagetool exists)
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

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
set -e
HERE=$(dirname "$(readlink -f "$0")")
exec "$HERE/usr/bin/g3data-rs" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"

echo "==> archiving"
tar -C dist -czf "$ARCHIVE" "$(basename "$APPDIR")"

if command -v appimagetool >/dev/null 2>&1; then
    echo "==> AppImage"
    ARCH="$ARCH" appimagetool "$APPDIR" "$APPIMAGE"
else
    echo "note: appimagetool not found; leaving AppDir and .tar.gz only"
    echo "      install appimagetool to also get a single-file AppImage"
fi

echo
echo "built:"
echo "  $APPDIR"
echo "  $ARCHIVE"
[[ -f "$APPIMAGE" ]] && echo "  $APPIMAGE"
echo
echo "run without installing: $APPDIR/AppRun"
echo "install into the menu:  ./scripts/make-linux-app.sh --install"
