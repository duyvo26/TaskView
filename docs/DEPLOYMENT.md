# Triển khai TaskView 0.1.0

Tài liệu này mô tả quy trình build, bundle, cài đặt, bật/tắt tính năng khởi động cùng hệ thống (launch at login), xác minh, rollback và gỡ cài đặt cho TaskView 0.1.0 trên macOS.

## 1. Build & Bundle Flow

```bash
bash scripts/bundle.sh
```

Script chạy 4 bước chính thức:

### [1/4] Generate icons
- Chạy `scripts/gen_icons.swift` (Swift/CoreGraphics).
- Sinh 4 template PDF glyph (18×18 pt) cho CPU, RAM, GPU, Temperature.
- Sinh PNG app icon 1024 px (`AppIcon-1024.png`).
- Sinh iconset `.icns` qua `iconutil`, lưu thành `assets/AppIcon.icns`.

### [2/4] Build release
- `cargo build --release`
- Binary tại `target/release/TaskView` (≈507,696 bytes).
- Release profile: `opt-level = "s"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`.

### [3/4] Assemble `dist/TaskView.app`
Tạo bundle với các key `Info.plist` sau:

| Key | Value |
|---|---|
| `CFBundleIdentifier` | `com.duyvo26.taskview` |
| `LSMinimumSystemVersion` | `13.0` |
| `LSUIElement` | `true` |
| `NSHighResolutionCapable` | `true` |
| `CFBundleShortVersionString` | `0.1.0` |
| `NSHumanReadableCopyright` | `Copyright © 2026 duyvo26` |
| `CFBundleIconFile` | `AppIcon` |

Kèm `PkgInfo` và binary đã build.

### [4/4] Ad-hoc codesign
- `codesign` ad-hoc ký `dist/TaskView.app`.
- Binary bên trong bundle ≈522,896 bytes.

## 2. Code Signing

- Ký **ad-hoc** (không có developer certificate, không notarization).
- Không có App Store readiness; không có sandbox.
- Chỉ phù hợp chạy local hoặc phân phối nội bộ trên macOS đã cho phép.

## 3. Install to /Applications

1. Kiểm tra bundle trước khi cài:
   ```bash
   plutil -lint dist/TaskView.app/Contents/Info.plist
   codesign --verify --deep --strict dist/TaskView.app
   ```
2. Copy vào `/Applications`:
   ```bash
   cp -R dist/TaskView.app /Applications/
   ```
3. Mở ứng dụng:
   ```bash
   open /Applications/TaskView.app
   ```

**Lưu ý:** Để `SMAppService` đăng ký ổn định, ứng dụng nên nằm tại `/Applications/TaskView.app`. Nếu di chuyển `.app` sau khi đã bật login item, cần tắt rồi bật lại (toggle off/on) để đăng ký lại. (Hành vi di chuyển app sau khi bật login item là **UNVERIFIED**.)

## 4. Enable / Disable Launch-at-Login

### CLI

```bash
APP="/Applications/TaskView.app/Contents/MacOS/TaskView"   # hoặc dist/TaskView.app/...
"$APP" --login status
"$APP" --login on
"$APP" --login status
"$APP" --login off
```

- Khi chạy từ bundle: `on` in ra "Đang bật — TaskView sẽ tự khởi động khi đăng nhập" (exit 0), `off` in ra "Đang tắt" (exit 0); `status` in thêm `bundled_app: yes`.
- Trước khi bật lần đầu, `status` in "Đang tắt — bật để TaskView tự khởi động cùng hệ thống" (khi chạy từ bundle).
- Khi chạy raw binary (`target/release/TaskView --login on` hoặc `cargo run --release -- --login on`): không có bundle → `SMAppService` lỗi (`... Invalid argument`), exit 1.

### GUI

1. Mở app từ `/Applications/TaskView.app`.
2. Chuột phải vào icon trên menu bar → **Cài đặt…** (hoặc `⌘,`).
3. Trong section **HỆ THỐNG**, bật/tắt switch "Khởi động cùng hệ thống".
4. Nhấn **Đóng** để ẩn cửa sổ.

Khi thao tác thất bại, UI hiển thị "Không thể thay đổi: <error>" và trả switch về trạng thái thực tế.

## 5. Verify

### Kiểm tra bundle & chữ ký

```bash
plutil -lint dist/TaskView.app/Contents/Info.plist
codesign --verify --deep --strict dist/TaskView.app
```

### Kiểm tra runtime

```bash
open /Applications/TaskView.app
PID="$(pgrep -x TaskView | head -1)"
ps -p "$PID" -o rss=,%cpu=,cputime=,etime=
top -l 1 -pid "$PID" -stats pid,mem,cpu,time
footprint -p "$PID" | grep -E "Footprint:|phys_footprint:"
```

Kết quả mong đợi trên máy test:
- Binary: 507.696 bytes (`target/release/TaskView`) / 522.896 bytes (binary đã ký trong `.app`).
- `top` / `footprint`: 23 MB lúc mới chạy → 21 MB sau 25–40 giây (đỉnh khởi động 54 MB).
- `ps -o rss`: raw binary 47–51 MB; bản bundle 51 MB lúc 6 giây → 35 MB sau 40 giây (bao gồm shared clean framework pages).
- `%CPU`: 0.0; CPU time tăng khoảng +0.10 giây trên 40 giây (≈0.25% một core).

### Kiểm tra login item

Có thể kiểm tra qua System Settings → General → Login Items, hoặc CLI:

```bash
"/Applications/TaskView.app/Contents/MacOS/TaskView" --login status
```

## 6. Rollback & Uninstall

1. Thoát TaskView: menu bar → chuột phải → **Thoát TaskView** (`⌘Q`).
2. Nếu đã bật login item, tắt trước khi xóa app:
   ```bash
   "/Applications/TaskView.app/Contents/MacOS/TaskView" --login off
   ```
3. Gỡ app:
   ```bash
   rm -rf /Applications/TaskView.app
   ```
4. Gỡ cấu hình (tùy chọn):
   ```bash
   rm ~/Library/Application\ Support/TaskView/settings.json
   ```

## 7. Operational Limits / Known Risks

### UNVERIFIED

Các hành vi dưới đây được xác nhận bằng mã nguồn nhưng chưa được kiểm tra tương tác bằng tay trên môi trường thực:

- Thao tác click chuột trái vào menu bar để mở popover (click phải để mở menu ngữ cảnh).
- Thao tác trên các mục menu chuột phải (toggle, mở Cài đặt, Giới thiệu, Thoát).
- Nút "Cài đặt…" trong popover.
- Các switch/popup trong cửa sổ Settings khi click bằng tay.
- Bật/tắt switch "Khởi động cùng hệ thống" từ GUI.
- Hiển thị thực tế của status bar với icon đã tint (light/dark).
- Các phiên bản macOS/hardware khác (Intel, macOS cũ, máy khác cấu hình).
- Nhiều màn hình / màn hình có notch.

### Rủi ro & giới hạn vận hành

- Không notarization, không App Store readiness, ký ad-hoc.
- Không sandbox.
- Sử dụng private API (`IOHIDEventSystemClientCreate`, `IOAccelerator`) — có thể thay đổi giữa các phiên bản macOS.
- Nếu di chuyển `.app` sau khi đã bật login item, có thể phải tắt rồi bật lại (UNVERIFIED).
- File cấu hình nằm tại `~/Library/Application Support/TaskView/settings.json`; nếu file bị xóa, app dùng giá trị mặc định.

## 8. Phát hành artifact cho người dùng (GitHub Releases)

Sau khi bundle (hoặc tự động qua `bash scripts/release.sh`), tạo gói phân phối:

```bash
bash scripts/package_release.sh
# dist/TaskView-0.1.0-macOS-arm64.zip   (TaskView.app, nén bằng ditto)
# dist/TaskView-0.1.0-macOS-arm64.dmg   (volume TaskView 0.1.0 + symlink Applications)
# dist/SHA256SUMS.txt                   (SHA-256 của zip + dmg)
# dist/RELEASE_NOTES.md                 (mục CHANGELOG + hướng dẫn tải/cài)
```

- Kiểm tra local: `(cd dist && shasum -a 256 -c SHA256SUMS.txt)`; mount DMG để chắc chắn có `TaskView.app` + symlink `Applications` và `codesign --verify --deep --strict` app bên trong; giải nén ZIP bằng `ditto -x -k` và verify chữ ký.
- Publish: push `main` + tag `v0.1.0` → workflow `.github/workflows/release.yml` (runner `macos-15`, arm64) build lại artifact, verify và tạo GitHub Release kèm 3 asset; hoặc thủ công `gh release create ... --notes-file dist/RELEASE_NOTES.md` (xem `docs/RELEASING.md` mục 3–4).
- Người dùng tải DMG/ZIP từ trang Releases, kiểm tra checksum, kéo app vào `/Applications`; bản ký ad-hoc có thể bị Gatekeeper gắn quarantine khi tải qua trình duyệt — hướng dẫn vượt trong `RELEASE_NOTES.md` / mục 7.
- Trạng thái publish: **đã publish** release `v0.1.0` tại https://github.com/duyvo26/TaskView/releases/tag/v0.1.0 (ZIP, DMG, SHA256SUMS; đã tải thử công khai, `shasum -a 256 -c` OK, app trong ZIP/DMG vượt `codesign --verify --deep --strict`). Repo `origin` = `https://github.com/duyvo26/TaskView.git`. `ci.yml` đã chạy xanh trên GitHub (run 51183519166, commit `0705947`); `release.yml` chưa có run thành công (queue lâu, đã hủy run dispatch để giữ asset thủ công ổn định — `KNOWN_ISSUES.md` ISSUE-011). Chi tiết: `docs/RELEASING.md`.

---
Xem thêm: [TECHNICAL_SPECIFICATION.md](./TECHNICAL_SPECIFICATION.md), [DEVELOPMENT_GUIDE.md](./DEVELOPMENT_GUIDE.md), [ARCHITECTURE.md](./ARCHITECTURE.md), [RELEASING.md](./RELEASING.md), [README.md](../README.md).
