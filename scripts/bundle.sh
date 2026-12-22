#!/usr/bin/env bash
# bundle.sh - Build TaskView.app with auto-generated icons.
#
# Steps:
#   1. Generate menu-bar template icons (PDF) + app icon (PNG/ICNS) via scripts/gen_icons.swift
#   2. cargo build --release
#   3. Assemble dist/TaskView.app (menu-bar-only: LSUIElement=true)
#   4. Ad-hoc code signing
#
# Usage: bash scripts/bundle.sh
# Author: duyvo26

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_NAME="TaskView"
VERSION="0.1.0"
BUNDLE_ID="com.duyvo26.taskview"
APP="$ROOT/dist/$APP_NAME.app"
GEN_SRC="$ROOT/scripts/gen_icons.swift"
GEN_BIN="$ROOT/_tmp/gen_icons"

echo "==> [1/4] Generating icons (menu-bar templates + app icon)"
mkdir -p "$ROOT/_tmp" "$ROOT/assets/icons"
if [ ! -x "$GEN_BIN" ] || [ "$GEN_SRC" -nt "$GEN_BIN" ]; then
    swiftc -O "$GEN_SRC" -o "$GEN_BIN"
fi
"$GEN_BIN" "$ROOT"

echo "==> [2/4] Building release binary"
(cd "$ROOT" && cargo build --release)

BIN="$ROOT/target/release/$APP_NAME"
if [ ! -x "$BIN" ]; then
    echo "error: release binary not found at $BIN" >&2
    exit 1
fi

echo "==> [3/4] Assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/$APP_NAME"
chmod +x "$APP/Contents/MacOS/$APP_NAME"
cp "$ROOT/assets/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
printf 'APPL????' > "$APP/Contents/PkgInfo"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>TaskView</string>
    <key>CFBundleExecutable</key>
    <string>TaskView</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>TaskView</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>Copyright © 2026 duyvo26</string>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
PLIST

plutil -lint "$APP/Contents/Info.plist"

echo "==> [4/4] Ad-hoc code signing"
if command -v codesign >/dev/null 2>&1; then
    if codesign --force --deep --sign - "$APP" >/dev/null 2>&1; then
        codesign --verify --deep --strict "$APP" 2>/dev/null && echo "    signature: valid (ad-hoc)"
    else
        echo "    warning: ad-hoc codesign failed; app is still runnable" >&2
    fi
fi

echo "Bundle ready: $APP"
echo "Run: open \"$APP\""
