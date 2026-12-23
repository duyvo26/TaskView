# TaskView

TaskView 0.1.0 là ứng dụng macOS menu bar system monitor tinh gọn, viết bằng Rust với AppKit native qua `objc2` (không Electron/Tauri/WebView, không async runtime). Ứng dụng hiển thị CPU, RAM, GPU và nhiệt độ theo thời gian thực trên thanh trạng thái, kèm popover chi tiết và cửa sổ cài đặt.

| Mục | Giá trị |
|---|---|
| Tác giả | duyvo26 |
| Phiên bản | 0.1.0 |
| License | MIT (`LICENSE`) |
| Bundle ID | `com.duyvo26.taskview` |
| Nền tảng đã test | macOS 26.7.3, Apple A18 Pro (MacBook Neo), Apple Silicon |

![TaskView 0.1.0 — theo dõi CPU, RAM, GPU và nhiệt độ trên menu bar macOS](./docs/images/taskview-hero.jpg)

## Tải về & Cài đặt (người dùng cuối)

GitHub Releases: https://github.com/duyvo26/TaskView/releases/latest (repo công khai `duyvo26/TaskView`). Bản `v0.1.0` đã được phát hành với các asset sau:

| Asset | Dùng để |
|---|---|
| `TaskView-<version>-macOS-arm64.dmg` | Mở DMG, kéo `TaskView.app` vào `Applications` (khuyên dùng) |
| `TaskView-<version>-macOS-arm64.zip` | Giải nén rồi copy `TaskView.app` vào `Applications` |
| `SHA256SUMS.txt` | Kiểm tra toàn vẹn: `shasum -a 256 -c SHA256SUMS.txt` |
| `RELEASE_NOTES.md` | Ghi chú bản phát hành + hướng dẫn cài |

1. Tải DMG (hoặc ZIP) và tùy chọn `SHA256SUMS.txt`; kiểm tra checksum nếu cần.
2. Cài `TaskView.app` vào `/Applications` rồi mở. App chỉ nằm trên menu bar (không có icon trên Dock).
3. Lần đầu mở bản ký ad-hoc (chưa notarize) có thể bị Gatekeeper chặn: chuột phải `TaskView.app` → **Open** → **Open**; hoặc **System Settings → Privacy & Security → Open Anyway**; hoặc Terminal: `xattr -dr com.apple.quarantine /Applications/TaskView.app`.


## 1. Tổng quan

- **Menu bar**: mỗi tham số bật hiển thị icon riêng + giá trị, ví dụ `[cpu] CPU 42%  [ram] RAM 75%  [gpu] GPU 25%  [thermo] 65°C`; kiểu Gọn chỉ còn icon + số.
- **Nguồn dữ liệu native, không shell-out**: Mach (`host_processor_info`, `host_statistics64`), IOKit (`IOAccelerator` / `PerformanceStatistics`), IOHID (cảm biến nhiệt độ), sysctl. Không gọi `ioreg`, `vm_stat`, `top` hay `ps`.
- **Popover chi tiết (click trái)**: CPU (tổng + P/E cores + 6 thanh core), RAM (thanh sử dụng + App/Wired/Compressed/Cache + Swap + áp lực bộ nhớ), GPU (utilization, renderer, bộ nhớ GPU, model, số core), Nhiệt độ (CPU die avg/max + danh sách cảm biến theo nhóm), footer `TaskView 0.1.0 · duyvo26`.
- **Menu chuột phải**: bật/tắt từng tham số, kiểu hiển thị (Đầy đủ/Gọn), tần suất làm mới (0.5/1/2/5 giây), tô màu theo ngưỡng, Cài đặt, Giới thiệu, Thoát.
- **Cửa sổ Cài đặt**: mỗi tham số có icon riêng + mô tả + switch bật/tắt; chọn kiểu hiển thị, tần suất làm mới, tô màu ngưỡng; bật/tắt **Khởi động cùng hệ thống** (SMAppService); lưu tự động vào JSON.
- **Tối ưu RAM/CPU**: một thread sampler duy nhất, tạm dừng khi máy/màn hình ngủ, chỉ đọc đủ 29 cảm biến khi popover mở (thường chỉ đọc nhóm CPU die/GPU mỗi 3 giây), chỉ rebuild tiêu đề menu bar khi nội dung/màu/appearance thay đổi.
- **Đóng gói tự động**: `scripts/bundle.sh` luôn sinh lại 4 icon menu bar (PDF), AppIcon 1024 px + `.icns` rồi build, tạo `dist/TaskView.app` và ký ad-hoc.

Hiệu năng đo trên máy test (1 giây/làm mới, popover đóng): bộ nhớ 21–23 MB theo `top`/`footprint` (Activity Monitor), CPU trung bình khoảng 0.25% một core, binary release khoảng 0.5 MB. Chi tiết xem mục 6 và [docs/TECHNICAL_SPECIFICATION.md](./docs/TECHNICAL_SPECIFICATION.md).

### Hình ảnh giao diện

![Minh hoạ thanh trạng thái TaskView trên menu bar macOS](./docs/images/taskview-menubar.jpg)

![Popover chi tiết và cửa sổ Cài đặt của TaskView](./docs/images/taskview-dashboard.jpg)

## 2. Yêu cầu hệ thống

- **Chạy app**: macOS 13.0 trở lên theo khai báo `LSMinimumSystemVersion`; thực tế mới kiểm chứng trên macOS 26.7.3 / Apple Silicon (Apple A18 Pro). Các phiên bản macOS cũ hơn và Intel Mac là `UNVERIFIED`.
- **Build từ source**:
  - Rust 1.85+ (đã test với 1.100.0, edition 2024, target `aarch64-apple-darwin`).
  - Xcode Command Line Tools (đã test Xcode 27.3) — cần `swiftc` và `iconutil` cho `scripts/bundle.sh`.
  - `rustfmt` (tùy chọn, cho `cargo fmt`).
- **Không cần quyền root / sudo** cho bất kỳ nguồn dữ liệu nào.

## 3. Cài đặt & Chạy thử cục bộ

```bash
# Từ thư mục gốc dự án (đường dẫn có dấu cách nên luôn đặt trong ngoặc kép)
cargo build --release          # build binary release
cargo test                     # 29 unit test
```

### Chạy bản dev (không có bundle)

```bash
cargo run --release            # mở UI menu bar từ target/release/TaskView
```

Bản dev chạy được UI, popover, cài đặt và CLI, nhưng **không** bật được "Khởi động cùng hệ thống" vì `SMAppService` yêu cầu `.app` bundle có bundle ID (xem mục 6).

### Build bản đóng gói `.app`

```bash
bash scripts/bundle.sh         # sinh icon, build release, tạo dist/TaskView.app, ký ad-hoc
open dist/TaskView.app         # chạy app từ bundle
```

`scripts/bundle.sh` thực hiện 4 bước: sinh icon (`scripts/gen_icons.swift`) → `cargo build --release` → ghép `dist/TaskView.app/Contents/{MacOS,Resources}` + `Info.plist` (`LSUIElement=true`) + `PkgInfo` → `codesign --force --deep --sign -`. Kết quả kiểm chứng: `plutil -lint` OK, `codesign --verify --deep --strict` OK.

### CLI kiểm tra nhanh

```bash
dist/TaskView.app/Contents/MacOS/TaskView --dump 2      # in 1 frame mỗi giây, 2 frame
dist/TaskView.app/Contents/MacOS/TaskView --login status
dist/TaskView.app/Contents/MacOS/TaskView --help
```

## 4. Cấu hình

### Biến môi trường

Ứng dụng **không** sử dụng biến môi trường nào; không có `.env` / `.env.example`. Toàn bộ cấu hình nằm trong file JSON và cờ CLI dưới đây.

### File cấu hình JSON

Đường dẫn: `~/Library/Application Support/TaskView/settings.json` (ghi atomic: file tạm cùng thư mục rồi rename). File thiếu hoặc hỏng → dùng mặc định. Mọi giá trị được `sanitize` trước khi lưu/áp dụng.

| Field | Kiểu | Mặc định | Ý nghĩa / ràng buộc | Chỉnh trong GUI? |
|---|---|---|---|---|
| `show_cpu` | bool | `true` | Hiện CPU trên menu bar | Có |
| `show_ram` | bool | `true` | Hiện RAM trên menu bar | Có |
| `show_gpu` | bool | `true` | Hiện GPU trên menu bar | Có |
| `show_temp` | bool | `true` | Hiện nhiệt độ trên menu bar | Có |
| `style` | string | `"full"` | `"full"` (kèm nhãn CPU/RAM/GPU) hoặc `"compact"` (chỉ giá trị) | Có |
| `refresh_ms` | int | `1000` | Tần suất làm mới: `500`, `1000`, `2000`, `5000` (snap về giá trị gần nhất) | Có |
| `temp_interval_ms` | int | `3000` | Chu kỳ đọc nhiệt độ, clamp `1000..30000` | Không |
| `colorize` | bool | `true` | Tô màu theo ngưỡng | Có |
| `launch_at_login` | bool | `false` | Phản ánh trạng thái login item thực tế của hệ thống | Có (switch) |
| `warn_pct` | float | `70.0` | Ngưỡng cảnh báo % (clamp `1..99`) | Không |
| `crit_pct` | float | `85.0` | Ngưỡng nguy hiểm % (clamp `warn_pct+1..100`) | Không |
| `warn_temp_c` | float | `80.0` | Ngưỡng cảnh báo nhiệt độ °C (clamp `20..140`) | Không |
| `crit_temp_c` | float | `95.0` | Ngưỡng nguy hiểm nhiệt độ °C (clamp `warn_temp_c+1..150`) | Không |

Quy tắc bổ sung: nếu cả 4 `show_*` đều `false` thì tự bật lại `show_cpu = true`; `sanitize` luôn đảm bảo `crit > warn`.

### Cờ CLI

| Lệnh | Mô tả |
|---|---|
| `TaskView` | Chạy ứng dụng menu bar |
| `TaskView --dump [SECONDS]` | In `SECONDS` frame (mặc định 1, phạm vi 1..3600), mỗi frame cách 1 giây; lỗi tham số → exit 2 |
| `TaskView --login [status\|on\|off]` | Xem/bật/tắt khởi động cùng hệ thống qua `SMAppService` (mặc định `status`) |
| `TaskView --version` / `-V` | In `TaskView 0.1.0` |
| `TaskView --help` / `-h` | In hướng dẫn |

## 5. Cấu trúc thư mục

```text
TaskView/
├── Cargo.toml, Cargo.lock        # package taskview, bin TaskView, lib taskview
├── rustfmt.toml, .editorconfig   # định dạng code
├── .gitignore                    # /target, /dist, /_tmp, .DS_Store, editor
├── LICENSE                       # MIT (2026 duyvo26)
├── README.md, AGENTS.md
├── PROJECT_STATUS.md, TASKS.md, ROADMAP.md, CHANGELOG.md, KNOWN_ISSUES.md
├── docs/
│   ├── images/
│   │   ├── taskview-hero.jpg      # ảnh hero (README, release notes, bài giới thiệu)
│   │   ├── taskview-menubar.jpg   # minh hoạ tiêu đề menu bar
│   │   └── taskview-dashboard.jpg # popover + cửa sổ Cài đặt
│   ├── ARCHITECTURE.md           # module, data flow, threading, công thức
│   ├── TECHNICAL_SPECIFICATION.md# đặc tả chi tiết tính năng, UI, CLI, JSON
│   ├── DEVELOPMENT_GUIDE.md      # setup, test, debug, thêm metric
│   ├── DEPLOYMENT.md             # bundle, cài đặt, login item, rollback
│   └── RELEASING.md              # quy trình phát hành GitHub Releases
├── .github/workflows/
│   ├── ci.yml                    # fmt + test + bundle/package trên macOS arm64
│   └── release.yml               # push tag v* → build & tạo GitHub Release
├── scripts/
│   ├── gen_icons.swift           # sinh 4 PDF icon + AppIcon-1024.png + AppIcon.icns
│   ├── bundle.sh                 # build & đóng gói dist/TaskView.app
│   ├── package_release.sh        # ZIP + DMG + SHA256SUMS.txt + RELEASE_NOTES.md
│   └── release.sh                # preflight + test + bundle + package + tag vX.Y.Z
├── assets/
│   ├── icons/{cpu,ram,gpu,temp}.pdf
│   ├── AppIcon-1024.png
│   └── AppIcon.icns
├── dist/TaskView.app             # sản phẩm sau khi chạy bundle.sh
├── src/
│   ├── main.rs                   # dispatch CLI → app::run()
│   ├── lib.rs                    # modules: app, cli, sampler, settings, sys
│   ├── cli.rs                    # --dump, --login, --help, --version
│   ├── settings.rs               # Settings, sanitize, load/save JSON
│   ├── sys/                      # cf.rs, mach.rs, iokit.rs, iohid.rs (FFI)
│   ├── sampler/                  # snapshot.rs, cpu.rs, memory.rs, gpu.rs, sensors.rs, mod.rs
│   └── app/                      # mod, delegate, icons, launch, panels, render, title, ui
└── _tmp/                         # scratch, gitignored
```

## 6. Tham chiếu tính năng

### Menu bar

- **Đầy đủ (mặc định)**: mỗi tham số = icon riêng 16 pt + nhãn + giá trị: `CPU 42%`, `RAM 75%`, `GPU 25%`, `65°C` (nhiệt độ không lặp nhãn).
- **Gọn**: icon + giá trị: `42%`, `75%`, `25%`, `65°C`.
- Nguồn không khả dụng → `--`. Font monospaced digits 12.5 medium. Icon được nạp từ PDF nhúng sẵn và tô sẵn trắng/đen theo appearance sáng/tối của menu bar.
- **Màu theo ngưỡng** (khi `colorize=true`): bình thường `labelColor`; cảnh báo `systemOrange` khi % ≥ `warn_pct` (70) hoặc nhiệt độ ≥ `warn_temp_c` (80°C); nguy hiểm `systemRed` khi % ≥ `crit_pct` (85) hoặc nhiệt độ ≥ `crit_temp_c` (95°C). RAM còn bị nâng mức theo áp lực bộ nhớ (2 → cảnh báo, 4 → nguy hiểm).

### Tương tác

- **Click trái** menu bar → đóng/mở popover dashboard (364 × 500 pt).
- **Click phải** → menu ngữ cảnh: chọn tham số hiển thị, kiểu hiển thị, tần suất làm mới, tô màu, Cài đặt…, Giới thiệu TaskView, Thoát TaskView.
- **Cửa sổ Cài đặt** (400 × 470 pt): "HIỂN THỊ TRÊN THANH TRẠNG THÁI" (4 hàng, mỗi hàng icon riêng + tiêu đề + mô tả + switch), "KIỂU HIỂN THỊ & LÀM MỚI" (popup kiểu, popup tần suất, switch tô màu), "HỆ THỐNG" (switch "Khởi động cùng hệ thống" + dòng trạng thái), nút "Đóng". Mỗi thay đổi được lưu và áp dụng ngay.

> Lưu ý kiểm chứng: layout popover/cửa sổ cài đặt đã được render offscreen ở cả light/dark và kiểm tra bằng mắt; các thao tác click thực tế trên menu bar, menu chuột phải, switch trong cửa sổ Cài đặt và switch login từ GUI chưa được kiểm chứng tự động (xem [KNOWN_ISSUES.md](./KNOWN_ISSUES.md) ISSUE-001).

### Khởi động cùng hệ thống

- Dùng `SMAppService.mainApp` (`registerAndReturnError` / `unregisterAndReturnError` / `status`), yêu cầu chạy từ `TaskView.app`.
- Đã kiểm chứng qua CLI trên bundle: `--login on` → "Đang bật — TaskView sẽ tự khởi động khi đăng nhập" (exit 0), `--login off` → "Đang tắt" (exit 0).
- Chạy raw binary: lệnh trả lỗi gracefully (`... Invalid argument`, exit 1); trong GUI, switch được trả về trạng thái thực tế và dòng trạng thái hiển thị "Không thể thay đổi: ...".

### Hiệu năng (đo trên máy test)

| Chỉ số | Kết quả | Ghi chú |
|---|---|---|
| Bộ nhớ (top/Activity Monitor) | 23 MB lúc mới chạy → 21 MB sau 25–40 giây | `footprint` phys_footprint tương ứng 23 → 21 MB; đỉnh khởi động 54 MB |
| Bộ nhớ (ps RSS) | ~35–58 MB | Bao gồm trang framework dùng chung (shared clean pages), không phải mức chiếm dụng thực |
| CPU | `top %CPU` 0.0; CPU time +0.10 giây / 40 giây ≈ 0.25% một core | Popover đóng, `refresh_ms=1000`, 1 thread sampler |
| Binary | 507.696 bytes (`target/release/TaskView`) / 522.896 bytes trong `.app` | Release đã strip, LTO |
| Chi phí đọc nhiệt độ | ~1.3–4.7 ms/cảm biến; 7 CPU die ≈ 17 ms; 29 cảm biến ≈ 100 ms | Vì vậy chỉ đọc đủ 29 cảm biến khi popover mở; mặc định đọc nhóm CPU die/GPU mỗi 3 giây |

Kết quả `--dump 2` thực tế trên máy test: CPU frame 1 = 0% (chưa có delta), frame 2 phản ánh tải thật; RAM ≈ 6.45–6.77 GB / 8.00 GB (80–85%), Swap ≈ 9.8–13.4 / 11–14 GB, Pressure Normal/Warning; GPU 20–25%, renderer tương đương, in-use ≈ 250–290 MB, alloc ≈ 2.0–2.65 GB, model `Apple A18 Pro` (5 cores); nhiệt độ CPU die avg ≈ 65–67°C (max ≈ 69°C), GPU avg ≈ 37°C, 29 cảm biến.

## 7. Triển khai

1. **Build bundle**: `bash scripts/bundle.sh` → `dist/TaskView.app` (tự sinh lại icon và ký ad-hoc).
2. **Cài đặt**: `cp -R dist/TaskView.app /Applications/` rồi `open /Applications/TaskView.app`. Nên đặt cố định trong `/Applications` để `SMAppService` đăng ký ổn định.
3. **Khởi động cùng hệ thống**: mở Cài đặt từ menu chuột phải (hoặc nút "Cài đặt…" trong popover) → bật "Khởi động cùng hệ thống"; hoặc CLI: `"/Applications/TaskView.app/Contents/MacOS/TaskView" --login on`.
4. **Kiểm tra**: `plutil -lint`, `codesign --verify --deep --strict`, mở app và xem menu bar.
5. **Gỡ cài đặt**: thoát app (menu chuột phải → Thoát TaskView), tắt login item (`--login off`), xóa `/Applications/TaskView.app` và (tùy chọn) `~/Library/Application Support/TaskView/`.

### Phát hành bản mới (GitHub Releases)

Repo đã khởi tạo git (nhánh `main`, commit đầu, tag `v0.1.0`). Quy trình đầy đủ: [docs/RELEASING.md](./docs/RELEASING.md). Tóm tắt:

```bash
# 1) Tăng version trong Cargo.toml + scripts/bundle.sh, thêm mục ## [x.y.z] vào CHANGELOG.md, commit
# 2) Kiểm tra, build bundle, đóng gói ZIP/DMG/checksums/release notes và tạo tag local
bash scripts/release.sh
# 3) Push lên GitHub → workflow Release (macos-15, arm64) tự build và đính kèm asset cho người dùng tải
git push origin main && git push origin vX.Y.Z
```

Repo GitHub: https://github.com/duyvo26/TaskView (remote `origin` đã cấu hình, nhánh `main` và tag `v0.1.0` đã push; release `v0.1.0` đã publish). Trạng thái workflow GitHub Actions và cách publish thủ công: xem [docs/RELEASING.md](./docs/RELEASING.md).

Chi tiết quy trình, xác minh và rollback: [docs/DEPLOYMENT.md](./docs/DEPLOYMENT.md).

---

Xem thêm: [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) · [docs/TECHNICAL_SPECIFICATION.md](./docs/TECHNICAL_SPECIFICATION.md) · [docs/DEVELOPMENT_GUIDE.md](./docs/DEVELOPMENT_GUIDE.md) · [docs/DEPLOYMENT.md](./docs/DEPLOYMENT.md) · [docs/RELEASING.md](./docs/RELEASING.md) · [CHANGELOG.md](./CHANGELOG.md) · [KNOWN_ISSUES.md](./KNOWN_ISSUES.md) · [AGENTS.md](./AGENTS.md)
