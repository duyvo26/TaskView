# CHANGELOG

Mọi thay đổi đáng chú ý của TaskView được ghi tại đây. Định dạng theo [Keep a Changelog](https://keepachangelog.com/vi/1.1.0/), phiên bản theo [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Git repository initialized (`main` branch, initial commit, annotated tag `v0.1.0`).
- Release pipeline: `scripts/package_release.sh` (ZIP, DMG with Applications symlink, `SHA256SUMS.txt`, `RELEASE_NOTES.md` extracted from CHANGELOG), `scripts/release.sh` (preflight + fmt + tests + bundle + package + tag, `--dry-run`), GitHub Actions `.github/workflows/ci.yml` and `.github/workflows/release.yml` (macos-15 arm64; tag `v*` or `workflow_dispatch` publishes the GitHub Release with assets).
- Release documentation: `docs/RELEASING.md`, README section "Tải về & Cài đặt (người dùng cuối)", Gatekeeper guidance for the ad-hoc signed build.
- Interface screenshots in `docs/images/` (`taskview-hero.jpg`, `taskview-menubar.jpg`, `taskview-dashboard.jpg`) embedded in README and in release notes (hero image).

### Changed

- Popover/settings footer and settings subtitle now format version/author from `CARGO_PKG_VERSION` instead of hard-coded `0.1.0`.

### Fixed

- Sampler unit tests no longer require IOHID temperature sensors (absent on GitHub Actions macOS runners) and wait for frames with a timeout instead of fixed sleeps, removing CI flakiness.
- `scripts/gen_icons.swift` now normalizes Quartz PDF timestamps and trailer `/ID`, so regenerated icon PDFs are byte-identical and `bundle.sh` leaves the git working tree clean.
- README/Gatekeeper instructions for the ad-hoc signed release now cover right-click Open, System Settings → Privacy & Security → Open Anyway, and `xattr -dr com.apple.quarantine`.

### Release

- v0.1.0 published on GitHub Releases (https://github.com/duyvo26/TaskView/releases/tag/v0.1.0) with `TaskView-0.1.0-macOS-arm64.zip`, `TaskView-0.1.0-macOS-arm64.dmg`, `SHA256SUMS.txt`; download + checksum + codesign verified from the public URLs.

## [0.1.0] - 2026-12-23

Phiên bản đầu tiên. Tác giả: duyvo26.

### Added

- **Sampling engine native** (Rust, FFI trực tiếp, không shell-out, không cần sudo):
  - CPU tổng + từng logical core từ `host_processor_info` tick deltas (`wrapping_sub`), số P-core/E-core từ sysctl `hw.perflevel0/1.logicalcpu` (2P/4E trên máy test).
  - RAM: `used/app/wired/compressed/cached` từ `host_statistics64` + `host_page_size`, swap từ sysctl `vm.swapusage`, áp lực bộ nhớ từ `kern.memorystatus_vm_pressure_level` (1 Normal / 2 Warning / 4 Critical).
  - GPU từ IORegistry `IOAccelerator` → `PerformanceStatistics`: `Device Utilization %`, `Renderer Utilization %`, `In use system memory`, `Alloc system memory`, `model`, `gpu-core-count`.
  - Nhiệt độ IOHID (`IOHIDEventSystemClientCreate` + `SetMatching` usage page `0xff00` / usage `5`): 29 cảm biến trên máy test, headline CPU die avg/max (`PMU tdie1..7`), GPU avg best-effort (`PMU2 TR*e`), toàn bộ cảm biến được nhóm và liệt kê.
  - Throttling nhiệt độ: lần đầu đọc đủ; sau đó mỗi `temp_interval_ms` (mặc định 3000 ms) chỉ đọc đủ khi popover mở/`--dump`, còn lại đọc subset CPU die + GPU và cache giữa các lần đọc (chi phí đo 1.3–4.7 ms/cảm biến, 29 cảm biến ≈ 100 ms).
- **Một thread sampler duy nhất** (`taskview-sampler`) nhận lệnh qua `mpsc` (`SetOptions`, `Pause`, `Resume`, `Shutdown`); snapshot chia sẻ qua `Arc<Mutex<Option<Snapshot>>>` + `AtomicU64` serial.
- **Menu bar item** với icon vector riêng cho từng tham số (CPU, RAM, GPU, nhiệt độ) + giá trị; kiểu Đầy đủ (`CPU 42%`, `RAM 75%`, `GPU 25%`, `65°C`) và Gọn (chỉ giá trị); font monospaced digits; `--` khi nguồn không khả dụng.
- **Tô màu theo ngưỡng**: mặc định cảnh báo 70% / 80 °C (cam), nguy hiểm 85% / 95 °C (đỏ); RAM lấy thêm tier theo áp lực bộ nhớ; tắt/bật bằng `colorize`. Icon menu bar được tô sẵn trắng/đen theo appearance sáng/tối.
- **Popover dashboard** (364 × 500 pt, click trái): CPU (giá trị, P/E cores, 6 thanh core), RAM (giá trị, thanh, App/Wired/Comp/Cache, Swap + áp lực), GPU (giá trị, renderer/bộ nhớ GPU, model + số core), Nhiệt độ (giá trị, max, số cảm biến, danh sách cảm biến theo nhóm), footer `TaskView 0.1.0 · duyvo26` + nút `Cài đặt…`.
- **Menu chuột phải**: bật/tắt từng tham số (checkmark), submenu Kiểu hiển thị (Đầy đủ/Gọn), submenu Làm mới mỗi (0.5/1/2/5 giây), Tô màu theo ngưỡng, Cài đặt…, Giới thiệu TaskView, Thoát TaskView.
- **Cửa sổ Cài đặt** (NSPanel 400 × 470 pt): mỗi tham số có icon riêng + mô tả + switch bật/tắt; popup kiểu hiển thị; popup tần suất làm mới; switch tô màu; switch **Khởi động cùng hệ thống** + dòng trạng thái; nút Đóng. Mọi thay đổi được sanitize, lưu JSON, áp dụng ngay và đồng bộ lại control.
- **Lưu cấu hình JSON** tại `~/Library/Application Support/TaskView/settings.json`: ghi atomic (file tạm + rename), file thiếu/hỏng dùng mặc định, sanitize (clamp, snap `refresh_ms`, `crit > warn`, luôn còn ít nhất một metric).
- **Khởi động cùng hệ thống** qua `SMAppService.mainApp` (register/unregister/status) + CLI `--login [status|on|off]`; hoạt động trong `.app` bundle (đã kiểm chứng bật/tắt thực tế), raw dev binary báo lỗi gracefully.
- **Sleep/Wake**: đăng ký `NSWorkspace` notifications để pause khi máy/màn hình ngủ và resume + reset baseline khi thức.
- **CLI**: `--help`/`-h`, `--version`/`-V`, `--dump [SECONDS]` (1..3600), `--login [status|on|off]`; exit code 2 cho tham số sai.
- **Đóng gói & icon tự sinh**: `scripts/gen_icons.swift` sinh 4 template PDF 18×18 pt, `assets/AppIcon-1024.png` và `assets/AppIcon.icns`; `scripts/bundle.sh` sinh lại icon, build release, tạo `dist/TaskView.app` (`LSUIElement=true`, `CFBundleIdentifier com.duyvo26.taskview`, `LSMinimumSystemVersion 13.0`, copyright `© 2026 duyvo26`) và ký ad-hoc.
- **Kiểm thử**: 29 unit test (`cargo test` → 29 passed, 0 failed) bao phủ CPU ticks/wrap, công thức RAM, format byte, phân loại/giới hạn cảm biến, settings/sanitize/JSON/atomic save-load, render/thresholds/sensor report, sampler thread pause/resume/stop và CLI.
- **Tài liệu dự án**: `README.md`, `AGENTS.md`, `PROJECT_STATUS.md`, `TASKS.md`, `ROADMAP.md`, `KNOWN_ISSUES.md`, `docs/ARCHITECTURE.md`, `docs/TECHNICAL_SPECIFICATION.md`, `docs/DEVELOPMENT_GUIDE.md`, `docs/DEPLOYMENT.md`, `LICENSE` (MIT), `.editorconfig`, `rustfmt.toml`, `.gitignore`.
- **Hiệu năng đo trên máy test** (macOS 26.7.3, Apple A18 Pro, 1 s refresh, popover đóng): bộ nhớ 23 MB lúc mới chạy → 21 MB sau 25–40 giây (`top`/`footprint`; đỉnh khởi động 54 MB); `ps rss` 47–51 MB (raw) / 51 → 35 MB (bundle, gồm shared clean pages); CPU ≈0.25% một core (cputime +0.10 s / 40 s); binary 507.696 bytes (522.896 bytes trong `.app`).

### Changed

- Không có (phiên bản đầu).

### Fixed

- Không có (phiên bản đầu).

### Security

- Không dùng sudo, không shell-out, không kết nối mạng, không lưu secret; chỉ đọc/ghi file cấu hình trong `~/Library/Application Support/TaskView/`. Bundle ký ad-hoc, không sandbox/notarization.

### Ghi chú kiểm chứng

- Đã kiểm chứng: unit tests, `cargo fmt --check`, bundle build + `plutil -lint` + `codesign --verify --deep --strict`, `--dump`, `--help`, `--version`, `--login on/off/status` trên bundle, đo bộ nhớ/CPU, render offscreen popover/cửa sổ Cài đặt (light/dark).
- `UNVERIFIED`: thao tác click thực tế trên menu bar (popover, menu chuột phải, nút Cài đặt, switch/popup trong cửa sổ Cài đặt, switch login từ GUI), hiển thị menu bar thật với icon pre-tinted, chu trình sleep/wake thật, macOS 13–15 / Intel. Xem `KNOWN_ISSUES.md`.
