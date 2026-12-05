#!/usr/bin/env bash
#
# Build g3data-rs.app — a real macOS application bundle.
#
# Double-clicking a bare Unix executable (target/release/g3data-rs) makes the
# Finder hand it to Terminal.app, which is why a console window appeared next
# to the program. A bundle with an Info.plist is launched by LaunchServices
# directly, so the app just opens its window.
#
# Usage: ./scripts/make-macOS-app.sh [--debug] [--features <list>]
#
#   --features gpui-fast   bundle the alternative GPUI engine as
#                          dist/g3data-rs-gpui-fast.app (a separate bundle name
#                          and identifier, so both can be installed side by side)
#
set -euo pipefail

cd "$(dirname "$0")/.."

PROFILE="release"
CARGO_FLAGS=(--release)
FEATURES=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --debug)
            PROFILE="debug"
            CARGO_FLAGS=()
            shift
            ;;
        --features)
            FEATURES="$2"
            CARGO_FLAGS+=(--features "$2")
            shift 2
            ;;
        *)
            echo "error: unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

APP_NAME="g3data-rs"
BUNDLE_NAME="$APP_NAME"
BUNDLE_ID="org.g3data-rs.app"
if [[ -n "$FEATURES" ]]; then
    SUFFIX="${FEATURES//,/-}"
    BUNDLE_NAME="$APP_NAME-$SUFFIX"
    BUNDLE_ID="$BUNDLE_ID.$SUFFIX"
fi
APP="dist/$BUNDLE_NAME.app"
BIN="target/$PROFILE/$APP_NAME"

# Keep the bundle version in step with Cargo.toml.
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

echo "==> cargo build ${CARGO_FLAGS[*]}"
cargo build "${CARGO_FLAGS[@]}"

if [[ ! -f "$BIN" ]]; then
    echo "error: $BIN not found" >&2
    exit 1
fi

echo "==> assembling $APP ($VERSION)"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

# The bundle carries the application and nothing else: the executable, its icon
# and Info.plist (which is what makes LaunchServices treat the directory as an
# app). No documentation travels inside it.
# The executable inside the bundle is called g3data-rs, so the process and the
# Dock show the same name as the app.
cp "$BIN" "$APP/Contents/MacOS/$APP_NAME"
chmod +x "$APP/Contents/MacOS/$APP_NAME"

if [[ -f assets/g3data.icns ]]; then
    cp assets/g3data.icns "$APP/Contents/Resources/g3data.icns"
else
    echo "warning: assets/g3data.icns is missing; the bundle gets a generic icon" >&2
fi

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>$BUNDLE_NAME</string>
    <key>CFBundleExecutable</key>
    <string>$APP_NAME</string>
    <key>CFBundleIconFile</key>
    <string>g3data</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$BUNDLE_NAME</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$VERSION</string>
    <key>CFBundleVersion</key>
    <string>$VERSION</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.utilities</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
PLIST

# Make the Finder pick up the new name and icon straight away.
LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
[[ -x "$LSREGISTER" ]] && "$LSREGISTER" -f "$APP" >/dev/null 2>&1 || true

echo
echo "built $APP"
echo "double-click it in the Finder, or run: open \"$APP\""
if [[ "$PROFILE" == "debug" ]]; then
    echo
    echo "note: --debug bundles the debug build, which needs the terminal to"
    echo "      print panics; use the default release bundle for real use."
fi
