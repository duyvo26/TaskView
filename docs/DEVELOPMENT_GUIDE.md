# Hướng dẫn Phát triển TaskView 0.1.0

## 1. Yêu cầu môi trường

- **Hệ điều hành**: macOS 13.0 trở lên theo khai báo `LSMinimumSystemVersion`; thực tế mới kiểm chứng trên macOS 26.7.3 (build 25G342), MacBook Neo (`Mac17,5`), Apple A18 Pro, 6 logical core (2P + 4E), GPU 5 core, 8 GB RAM. macOS 13–15 và Intel Mac là `UNVERIFIED`.
- **Rust**: 1.85+ (đã test 1.100.0), edition 2024, target `aarch64-apple-darwin`.
- **Xcode Command Line Tools** (đã test Xcode 27.3): cần `swiftc` + `iconutil` cho `scripts/gen_icons.swift` / `scripts/bundle.sh`, cùng `codesign` và `plutil`.
- **rustfmt** (tùy chọn): `rustup component add rustfmt` để chạy `cargo fmt`.
- **Không cần sudo** cho build, test hay chạy app.

## 2. Cài đặt & build

```bash
cd "/Volumes/USB MACOS/DEV/Rust/TaskView"   # đường dẫn có dấu cách: luôn quote
cargo build --release                        # binary: target/release/TaskView
cargo run --release                          # chạy UI menu bar từ binary dev
bash scripts/bundle.sh                       # sinh icon + build + đóng gói + ký ad-hoc
open dist/TaskView.app                       # chạy bản .app
```

- Binary dev (`cargo run` / `target/release/TaskView`) chạy được menu bar, popover, cài đặt và CLI, nhưng **không** bật được "Khởi động cùng hệ thống" (SMAppService cần `.app` bundle có bundle ID; xem mục 7).
- `scripts/bundle.sh` (4 bước): `[1/4]` sinh icon — compile `scripts/gen_icons.swift` vào `_tmp/gen_icons` rồi chạy để sinh `assets/icons/{cpu,ram,gpu,temp}.pdf` (18×18 pt), `assets/AppIcon-1024.png`, `assets/AppIcon.icns` (iconset trong `_tmp/iconset/` + `iconutil`); `[2/4]` `cargo build --release`; `[3/4]` tạo mới `dist/TaskView.app` (binary, `AppIcon.icns`, `Info.plist` với `LSUIElement=true`, `CFBundleIdentifier com.duyvo26.taskview`, `LSMinimumSystemVersion 13.0`, `NSHighResolutionCapable`, `CFBundleShortVersionString 0.1.0`, `NSHumanReadableCopyright "Copyright © 2026 duyvo26"`, `PkgInfo`, `plutil -lint`); `[4/4]` `codesign --force --deep --sign -` + `codesign --verify --deep --strict`.
- `assets/` là output sinh tự động — không sửa tay; thay đổi thiết kế trong `scripts/gen_icons.swift` rồi chạy lại `bundle.sh`.

### Đóng gói phát hành & release local

```bash
bash scripts/package_release.sh     # ZIP + DMG + SHA256SUMS.txt + RELEASE_NOTES.md trong dist/
bash scripts/release.sh --dry-run   # xem trước quy trình release (không tạo tag)
bash scripts/release.sh             # fmt + test + bundle + package + annotated tag v<version> (cần working tree sạch)
```

Quy trình publish GitHub Release (repo/remote, tag, Actions, `gh release create` thủ công) và rollback: [RELEASING.md](./RELEASING.md).

## 3. Kiểm thử & xác minh

### Unit test

```bash
cargo test -- --list        # danh sách test
cargo test                  # 29 passed, 0 failed (đo trên máy test)
cargo fmt --check
```

29 test nằm inline trong `src/**` (`#[cfg(test)] mod tests`, không có thư mục `tests/`):

| Nhóm | Test |
|---|---|
| CPU (`sampler::cpu`) | `first_sample_is_zero`, `computes_per_core_and_total_deltas`, `handles_tick_wraparound`, `no_elapsed_ticks_reports_zero_instead_of_nan` |
| RAM & tiện ích (`sampler::memory`, `sys::mach`) | `formats_binary_units`, `cpu_tick_delta_handles_wraparound`, `memory_formula_matches_expected_values` |
| Cảm biến (`sys::iohid`) | `valid_temperature_range`, `sensor_classification` |
| GPU (`sys::iokit`) | `gpu_probe_is_available_on_this_machine` (chỉ kiểm tra không panic nếu máy có GPU service) |
| Settings (`settings`) | `defaults_are_valid`, `sanitize_clamps_and_snaps_refresh`, `sanitize_keeps_one_metric_visible`, `save_and_load_roundtrip_is_atomic_and_repairs_corrupt_files`, `json_roundtrip_handles_missing_fields` |
| Render/threshold (`app::render`) | `full_style_includes_labels_and_values`, `compact_style_has_values_only`, `disabled_metrics_are_hidden_and_key_tracks_changes`, `thresholds_colour_segments`, `colour_can_be_disabled`, `memory_pressure_raises_tier`, `missing_sources_render_placeholder`, `sensor_report_wraps_and_groups`, `ram_lines_use_binary_units` |
| CLI (`cli`) | `unknown_argument_returns_error_code`, `version_flag_is_handled`, `empty_args_mean_launch_ui` |
| Sampler thật (`sampler::tests`) | `sampler_produces_a_frame` (chạy nguồn native thật; chỉ assert core > 0, RAM total > 0, nguồn nhiệt độ có thể `None`), `worker_thread_starts_pauses_and_stops` (spawn thread, pause, resume, stop, đếm frame) |

Lưu ý: `sampler::tests` đọc dữ liệu hệ thống thật (Mach/IOKit/IOHID) và có `sleep` vài trăm ms, nên chạy trên macOS; test không hard-code số core/RAM của máy test. Không có test nào cần quyền root.

### Kiểm chứng thủ công bằng CLI & bundle

```bash
cargo run --release -- --dump 2                      # 2 frame, mỗi frame 1 giây
dist/TaskView.app/Contents/MacOS/TaskView --dump 2
dist/TaskView.app/Contents/MacOS/TaskView --login status
plutil -lint dist/TaskView.app/Contents/Info.plist
codesign --verify --deep --strict dist/TaskView.app
(cd dist && shasum -a 256 -c SHA256SUMS.txt)          # sau khi chạy package_release.sh
```

- `--dump`: frame 1 CPU 0.0% (chưa có baseline), frame 2 phản ánh tải thật; RAM/GPU/nhiệt độ phải ra giá trị hợp lý (xem bảng ở `docs/TECHNICAL_SPECIFICATION.md` mục 9).
- `--login on` / `--login off` chỉ thành công khi chạy binary bên trong `.app`; raw binary trả lỗi `Invalid argument` (exit 1) — đây là hành vi mong đợi.
- Kiểm chứng tương tác GUI (click popover, menu chuột phải, switch trong Cài đặt, switch login từ GUI) và chu trình sleep/wake thật hiện là `UNVERIFIED` — xem `KNOWN_ISSUES.md`.

## 4. Debug & đo hiệu năng

Chạy raw binary với log ra terminal để thấy lỗi `eprintln!`:

```bash
dist/TaskView.app/Contents/MacOS/TaskView > _tmp/run.log 2>&1 &
PID=$!
```

Đo bộ nhớ/CPU của tiến trình đang chạy (`--login`/`pgrep` hoặc PID vừa spawn):

```bash
ps -p "$PID" -o rss=,%cpu=,cputime=,etime=
top -l 1 -pid "$PID" -stats pid,mem,cpu,time
footprint -p "$PID" | grep -E "Footprint:|phys_footprint:"
```

- `top`/`footprint` (`phys_footprint`) phản ánh mức chiếm dụng thực (21–23 MB trên máy test); `ps -o rss` cao hơn (khoảng 35–58 MB) vì tính cả trang framework sạch dùng chung.
- CPU trung bình: so sánh `cputime` giữa hai thời điểm (ví dụ +0.10 giây trên 40 giây ≈ 0.25% một core).
- Khi cần xem nhanh dữ liệu từng giây mà không mở UI: `--dump N`.
- Ảnh render offscreen của popover/cửa sổ Cài đặt (light + dark) từ harness tạm thời (đã xóa khỏi repo) còn lưu tại `_tmp/preview_*.png` để tham chiếu layout.

## 5. Quy ước code

- Rust 2024, `rustfmt.toml` (`max_width = 100`), chạy `cargo fmt` trước khi bàn giao.
- `snake_case` cho hàm/biến, `PascalCase` cho type; `///` rustdoc cho item public; `// SAFETY:` cho mọi block `unsafe`/FFI; comment giải thích "vì sao" cho magic number.
- Không `unwrap()`/`expect()` trên đường FFI; lỗi → `None`/giá trị mặc định; không để `print!` debug trong code production (chỉ CLI in ra stdout, hai `eprintln!` cho lỗi lưu settings và thiếu UI).
- Không emoji trong code, comment, config, tài liệu.
- Giữ ranh giới module: FFI trong `src/sys/`; sampler trong `src/sampler/` (không gọi AppKit); UI trong `src/app/` (chỉ main thread); logic thuần trong `render.rs`/`snapshot.rs`/`settings.rs` để test không cần AppKit.
- Không thêm dependency khi chưa cần; nếu thêm feature AppKit, bật feature tối thiểu trong `Cargo.toml` và giữ `cargo check` không warning.

## 6. Thêm một metric mới (ví dụ Battery)

1. **Nguồn dữ liệu** (`src/sys/`): viết module đọc dữ liệu (FFI + RAII, trả `Option`), thêm SAFETY comment.
2. **Snapshot** (`src/sampler/snapshot.rs`): thêm struct field (ví dụ `battery: Option<BatteryStats>`) vào `Snapshot`.
3. **Sampler** (`src/sampler/`): thêm module sampler (nếu cần state/throttle) và gọi trong `Sampler::new()` / `Sampler::sample()` (`src/sampler/mod.rs`).
4. **Settings** (`src/settings.rs`): thêm `show_battery: bool` (mặc định `true`) + cập nhật `sanitize` (điều kiện "ít nhất một metric" phải tính cả metric mới).
5. **Render** (`src/app/render.rs`): thêm biến thể `Metric::Battery`, cập nhật `Metric::ALL` (index dùng làm tag cho menu/switch), `full_label`/`title`/`subtitle`/`enabled`/`set_enabled`, nhánh format trong `build_status` + `tier_*`, và test.
6. **Icon** (`scripts/gen_icons.swift` + `src/app/icons.rs`): vẽ glyph mới (PDF 18×18 pt) + tile trong app icon, thêm `const ..._PDF`/`include_bytes!`, field trong `Icons`/`TintedIcons`, nhánh `for_metric`; chạy `bash scripts/bundle.sh` để regenerate PDF/PNG/ICNS.
7. **UI** (`src/app/panels.rs`, `src/app/delegate.rs`):
   - Popover: thêm khối trong `PopoverUi::new` (icon + tiêu đề + giá trị + control) và nhánh cập nhật trong `PopoverUi::update`.
   - Cửa sổ Cài đặt: vòng lặp `for (index, metric) in Metric::ALL.iter().enumerate()` tự thêm hàng (icon + title + subtitle + `NSSwitch` tag = index); `metricSwitchChanged:` đọc tag → `Metric::ALL[index]` nên không cần sửa nếu metric thêm vào cuối `ALL`.
   - Menu chuột phải: vòng lặp `Metric::ALL` cũng tự thêm item checkable với tag tương ứng.
8. **CLI & docs**: cập nhật `format_frame` trong `src/cli.rs`; cập nhật `README.md`, `docs/*.md`, `CHANGELOG.md`.
9. Chạy `cargo fmt`, `cargo test`, `bash scripts/bundle.sh`, đo lại bộ nhớ/CPU.

Ràng buộc hiệu năng khi thêm metric: vẫn chỉ 1 background thread, không shell-out, không async runtime; nếu nguồn đọc tốn kém (> vài ms) phải throttle/cache như `TempSampler`; mục tiêu idle ≤ 25 MB (top/footprint) và ≤ 0.5% một core ở 1 giây.

## 7. Troubleshooting

| Hiện tượng | Nguyên nhân / cách xử lý |
|---|---|
| `--login on` trên raw binary lỗi `Invalid argument` | Đúng thiết kế: SMAppService cần `.app` bundle. Chạy `bash scripts/bundle.sh` rồi dùng `dist/TaskView.app/Contents/MacOS/TaskView --login on`. |
| Icon menu bar không hiện / sinh lỗi khi build | Kiểm tra `assets/icons/*.pdf` tồn tại (chạy `bash scripts/bundle.sh` để regenerate từ `scripts/gen_icons.swift`); icon được nhúng lúc compile bằng `include_bytes!` nên phải build lại sau khi sinh icon. |
| Frame đầu `--dump` có CPU 0.0% | Đúng thiết kế: cần 2 mẫu tick để tính delta; frame 2 mới có % thực. |
| Nhiệt độ/GPU hiển thị `--` hoặc `n/a` | Nguồn không khả dụng trên máy/OS đó (IOHID không có cảm biến, IORegistry không có `IOAccelerator`); app vẫn chạy, không crash. |
| GPU avg thấp (~37 °C) trong khi CPU ~65 °C | Nhóm GPU là heuristic (`PMU2 TR*e`), không phải cảm biến GPU chuyên dụng; xem `KNOWN_ISSUES.md` ISSUE-002. |
| CPU cao bất thường khi đo | Đảm bảo popover đang đóng (mở popover → đọc đủ 29 cảm biến mỗi 3 giây ≈ 100 ms/lần); tăng `refresh_ms`; đo lại bằng `cputime` delta thay vì `ps %cpu` tức thời. |
| Popover/cửa sổ Cài đặt không phản hồi khi click | Kiểm tra không có panic trong log (`_tmp/run.log`), chắc chắn chạy bản mới nhất sau `bundle.sh`; mọi thao tác AppKit phải ở main thread. Nếu vẫn lỗi, ghi lại bước tái hiện vào `KNOWN_ISSUES.md`. |
| `time`/`top` không tìm thấy PID | Dùng `pgrep -f "TaskView.app/Contents/MacOS/TaskView"`; app là `LSUIElement` (không có icon Dock). |
| `settings.json` hỏng | App tự quay về mặc định; xóa file `~/Library/Application Support/TaskView/settings.json` để reset. |

## 8. Checklist trước khi bàn giao

- [ ] `cargo fmt --check` sạch, `cargo check` không warning.
- [ ] `cargo test` pass toàn bộ.
- [ ] `bash scripts/bundle.sh` thành công, `codesign --verify --deep --strict` và `plutil -lint` OK (nếu thay đổi UI/bundle).
- [ ] `--dump 2` cho số liệu hợp lý; `--login` trên bundle hoạt động (nếu có thay đổi liên quan).
- [ ] Đo lại bộ nhớ/CPU nếu thay đổi sampler/UI.
- [ ] Cập nhật tài liệu liên quan (`README.md`, `docs/*`, `PROJECT_STATUS.md`, `TASKS.md`, `CHANGELOG.md`, `KNOWN_ISSUES.md`) và đánh dấu `UNVERIFIED` cho phần chưa kiểm chứng.

Xem thêm: [TECHNICAL_SPECIFICATION.md](./TECHNICAL_SPECIFICATION.md), [DEPLOYMENT.md](./DEPLOYMENT.md), [ARCHITECTURE.md](./ARCHITECTURE.md), [RELEASING.md](./RELEASING.md), [README.md](../README.md).
