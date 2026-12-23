#!/usr/bin/env bash
# package_release.sh - Create distributable artifacts from dist/TaskView.app.
#
# Inputs : dist/TaskView.app (run scripts/bundle.sh first), CHANGELOG.md
# Outputs: dist/TaskView-<version>-macOS-arm64.zip
#          dist/TaskView-<version>-macOS-arm64.dmg
#          dist/SHA256SUMS.txt
#          dist/RELEASE_NOTES.md
#
# Author: duyvo26

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="$ROOT/dist/TaskView.app"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"

if [ -z "$VERSION" ]; then
    echo "error: cannot read version from Cargo.toml" >&2
    exit 1
fi
if [ ! -d "$APP" ]; then
    echo "error: $APP not found. Run 'bash scripts/bundle.sh' first." >&2
    exit 1
fi

ARTIFACT="TaskView-${VERSION}-macOS-arm64"
ZIP="$ROOT/dist/${ARTIFACT}.zip"
DMG="$ROOT/dist/${ARTIFACT}.dmg"
NOTES="$ROOT/dist/RELEASE_NOTES.md"
SUMS="$ROOT/dist/SHA256SUMS.txt"
STAGE="$ROOT/_tmp/dmg-stage"

echo "==> Validating bundle"
plutil -lint "$APP/Contents/Info.plist" >/dev/null
codesign --verify --deep --strict "$APP" 2>/dev/null
ARCHS="$(lipo -archs "$APP/Contents/MacOS/TaskView")"
case "$ARCHS" in
    *arm64*) ;;
    *)
        echo "error: bundle binary is '$ARCHS', expected arm64 (Apple Silicon)" >&2
        exit 1
        ;;
esac
echo "    version=$VERSION archs=$ARCHS"

echo "==> [1/4] Building ZIP (ditto, preserves bundle metadata and signature)"
rm -f "$ZIP"
ditto -c -k --keepParent --sequesterRsrc "$APP" "$ZIP"

echo "==> [2/4] Building DMG (drag TaskView.app to Applications)"
rm -rf "$STAGE"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/TaskView.app"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "TaskView $VERSION" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$STAGE"

echo "==> [3/4] Writing RELEASE_NOTES.md from CHANGELOG.md"
awk -v ver="$VERSION" '
    BEGIN { capture = 0 }
    $0 ~ "^## \\[" ver "\\]" {
        capture = 1
        print "# TaskView " ver
        print ""
        next
    }
    capture && /^## / { exit }
    capture { print }
' "$ROOT/CHANGELOG.md" > "$NOTES"

if ! grep -q "^# TaskView ${VERSION}" "$NOTES"; then
    echo "error: CHANGELOG.md has no '## [${VERSION}]' section" >&2
    exit 1
fi

# Remove trailing blank lines before appending download instructions.
awk 'NF { last = NR } { lines[NR] = $0 } END { for (i = 1; i <= last; i++) print lines[i] }' "$NOTES" > "$NOTES.tmp"
mv "$NOTES.tmp" "$NOTES"

cat >> "$NOTES" <<EOF

![TaskView ${VERSION}](https://raw.githubusercontent.com/duyvo26/TaskView/main/docs/images/taskview-hero.jpg)

---

## Tải về

- \`${ARTIFACT}.dmg\` (khuyên dùng): mở DMG, kéo \`TaskView.app\` vào Applications.
- \`${ARTIFACT}.zip\`: giải nén rồi copy \`TaskView.app\` vào Applications.
- \`SHA256SUMS.txt\`: mã băm SHA-256 của DMG và ZIP.

## Cài đặt

1. Tải một trong hai file ở trên (và tùy chọn \`SHA256SUMS.txt\` để kiểm tra).
2. Kiểm tra checksum (tùy chọn):
   \`\`\`bash
   cd ~/Downloads && shasum -a 256 -c SHA256SUMS.txt
   \`\`\`
3. Cài đặt: mở DMG và kéo \`TaskView.app\` vào \`/Applications\`, hoặc giải nén ZIP rồi copy vào \`/Applications\`.
4. Lần đầu mở: bản phát hành được ký **ad-hoc** (chưa notarize). Nếu macOS chặn:
   - Chuột phải \`TaskView.app\` → **Open** → **Open**; hoặc
   - **System Settings → Privacy & Security → Open Anyway**; hoặc
   - Terminal: \`xattr -dr com.apple.quarantine /Applications/TaskView.app\`.

## Yêu cầu

- macOS 13.0 trở lên (đã kiểm chứng trên macOS 26.7.3, Apple Silicon Apple A18 Pro).
- TaskView chạy trên menu bar (không có icon trên Dock). Click trái để mở popover, click phải để mở menu/Cài đặt.
- Bật "Khởi động cùng hệ thống" trong **Cài đặt** (hoặc \`/Applications/TaskView.app/Contents/MacOS/TaskView --login on\`).
EOF

echo "==> [4/4] Writing SHA256SUMS.txt"
(
    cd "$ROOT/dist"
    shasum -a 256 "$(basename "$ZIP")" "$(basename "$DMG")" > "$SUMS"
)

echo "==> Artifacts ready in dist/"
ls -lh "$ZIP" "$DMG" "$SUMS" "$NOTES" | awk '{print "    " $5 "\t" $9}'
