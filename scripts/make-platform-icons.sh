#!/usr/bin/env bash
#
# Build the Windows and Linux icons from the macOS artwork.
#
# `assets/g3data.icns` is what `scripts/make-icon.swift` draws. Windows wants a
# multi-resolution `.ico`, Linux wants a freedesktop icon-theme tree; both are
# resampled from the 1024x1024 image inside that `.icns`, so the three platforms
# show the same picture.
#
# Usage: ./scripts/make-platform-icons.sh [source.icns | 1024px.png]
#
# Writes:
#   assets/g3data.ico                               16…256 (256 stored as PNG)
#   assets/icons/hicolor/<N>x<N>/apps/g3data-rs.png 16…512, for installation
#
# Needs ImageMagick 7 (`magick`), plus `iconutil` when the source is a `.icns`.
# `iconutil` only exists on macOS; elsewhere pass a 1024×1024 PNG.
set -euo pipefail

cd "$(dirname "$0")/.."

SRC="${1:-assets/g3data.icns}"
[[ -f "$SRC" ]] || { echo "error: $SRC not found" >&2; exit 1; }
command -v magick >/dev/null || {
    echo "error: ImageMagick 7 ('magick') is required" >&2
    exit 1
}

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

case "$SRC" in
    *.icns)
        command -v iconutil >/dev/null || {
            echo "error: 'iconutil' (macOS) is needed to unpack a .icns;" >&2
            echo "       pass a 1024x1024 PNG instead" >&2
            exit 1
        }
        iconutil -c iconset "$SRC" -o "$TMP/src.iconset"
        MASTER="$TMP/src.iconset/icon_512x512@2x.png"
        ;;
    *)
        MASTER="$SRC"
        ;;
esac

echo "==> resampling from $MASTER"
for size in 16 24 32 48 64 128 256 512; do
    # Every size is a fresh Lanczos resample of the master rather than a resize
    # of the next size up, which would accumulate the softness of each step.
    # 24 and 48 are not in the .icns but are what Windows uses for the small
    # and large views in Explorer.
    magick "$MASTER" -filter Lanczos -resize "${size}x${size}" -strip \
        -define png:color-type=6 "$TMP/$size.png"
done

echo "==> assets/g3data.ico"
# 256 goes in as a PNG-compressed entry (what Vista and later expect for the
# large sizes); the rest are 32-bit DIBs with an AND mask, which is what older
# shell code paths and most packaging tools read.
magick "$TMP/256.png" "$TMP/128.png" "$TMP/64.png" "$TMP/48.png" \
       "$TMP/32.png" "$TMP/24.png" "$TMP/16.png" assets/g3data.ico

echo "==> assets/icons/hicolor"
for size in 16 24 32 48 64 128 256 512; do
    dir="assets/icons/hicolor/${size}x${size}/apps"
    mkdir -p "$dir"
    cp "$TMP/$size.png" "$dir/g3data-rs.png"
done

echo
magick identify assets/g3data.ico
