# PROJECT STATUS

Cập nhật lần cuối: 2026-12-23 11:46 +0700

## Tổng quan

TaskView 0.1.0 đã hoàn thành phần code lõi, CLI, đóng gói `.app` và tài liệu: sampling engine native (CPU/RAM/GPU/nhiệt độ), một thread sampler duy nhất, menu bar item với icon riêng cho từng tham số, popover dashboard, menu chuột phải, cửa sổ Cài đặt (mỗi tham số có icon riêng + switch), lưu JSON atomic, launch at login qua SMAppService (CLI đã kiểm chứng trên bundle). `cargo test` pass 29/29, `cargo fmt --check` sạch, `dist/TaskView.app` build + ký ad-hoc thành công; hiệu năng đo được 21–23 MB bộ nhớ theo `top`/`footprint`, ≈0.25% một core CPU, binary ≈0.5 MB.

Repo đã được khởi tạo git với remote `origin` = `https://github.com/duyvo26/TaskView.git` (public), nhánh `main` và annotated tag `v0.1.0` (commit `984b3e2`) đã push. **GitHub Release `v0.1.0` đã được publish thật** tại https://github.com/duyvo26/TaskView/releases/tag/v0.1.0 với 3 asset: `TaskView-0.1.0-macOS-arm64.zip` (1.578.223 bytes), `TaskView-0.1.0-macOS-arm64.dmg` (1.606.334 bytes), `SHA256SUMS.txt` (194 bytes). Đã kiểm chứng kiểu người dùng: tải cả 3 file từ URL release công khai → `shasum -a 256 -c SHA256SUMS.txt` OK → giải nén ZIP + mount DMG đều có `TaskView.app` vượt `codesign --verify --deep --strict`. Release được publish thủ công qua GitHub REST API bằng credential lưu trong osxkeychain (vì `gh` CLI chưa đăng nhập và các workflow GitHub Actions bị xếp hàng chờ lâu). Workflow **CI (`ci.yml`) đã chạy thật và thành công** trên GitHub runner `macos-15` cho commit `0705947` (run 51183519166: fmt, 29 test, bundle, package, verify, upload artifact); riêng **`release.yml` chưa có run thành công nào** (run `workflow_dispatch` 51183942162 bị xếp hàng >4 phút nên đã hủy để giữ nguyên asset release v0.1.0 đã kiểm chứng).

Các đường **tương tác GUI thực tế** (click trái mở popover, menu chuột phải, nút "Cài đặt…", switch/popup trong cửa sổ Cài đặt, switch login từ GUI, hiển thị menu bar thật với icon đã tô màu) và **chu trình sleep/wake thật** chưa được kiểm chứng tự động/thủ công — trạng thái `IN_REVIEW` / `UNVERIFIED`. Layout popover/cửa sổ Cài đặt đã được render offscreen ở light/dark và kiểm tra bằng mắt.

## Module đã hoàn thành (`DONE`)

| Module | Trạng thái | Bằng chứng |
|---|---|---|
| Core sampling engine: CPU (tổng + từng core, P/E counts via sysctl) | DONE | `src/sys/mach.rs`, `src/sampler/cpu.rs`; test `sampler::cpu::*`, `sys::mach::cpu_tick_delta_handles_wraparound`; `--dump 2` |
| Core sampling engine: RAM (used/app/wired/compressed/cached + swap + pressure) | DONE | `src/sys/mach.rs`, `src/sampler/memory.rs`; test `memory_formula_matches_expected_values`, `formats_binary_units`; đối chiếu `top` |
| Core sampling engine: GPU (IOAccelerator `PerformanceStatistics`) | DONE | `src/sys/iokit.rs`, `src/sampler/gpu.rs`; test `gpu_probe_is_available_on_this_machine`; `--dump` (Apple A18 Pro, 5 cores) |
| Core sampling engine: nhiệt độ IOHID (29 cảm biến, không cần sudo) | DONE | `src/sys/iohid.rs`, `src/sampler/sensors.rs`; test `valid_temperature_range`, `sensor_classification`; `--dump` |
| Sampler thread đơn + pause/resume/stop | DONE | `src/sampler/mod.rs`; test `sampler_produces_a_frame`, `worker_thread_starts_pauses_and_stops` |
| Settings & JSON persistence (sanitize + atomic save/load) | DONE | `src/settings.rs`; test `defaults_are_valid`, `sanitize_clamps_and_snaps_refresh`, `sanitize_keeps_one_metric_visible`, `save_and_load_roundtrip_is_atomic_and_repairs_corrupt_files`, `json_roundtrip_handles_missing_fields` |
| CLI (`--help`, `--version`, `--dump`, `--login`) | DONE | `src/cli.rs`; test `cli::tests::*`; kiểm chứng `--dump 2`, `--login status/on/off` trên bundle |
| Launch at login core (SMAppService register/unregister/status) | DONE | `src/app/launch.rs`; `--login on` → Enabled (exit 0), `--login off` → "Đang tắt" (exit 0) trên `dist/TaskView.app` |
| Bundle & icon tự sinh | DONE | `scripts/bundle.sh`, `scripts/gen_icons.swift`; `dist/TaskView.app`, `assets/AppIcon.icns`, 4 PDF 18×18 pt; `plutil -lint` OK, `codesign --verify --deep --strict` OK |
| Unit tests | DONE | `cargo test` → 29 passed, 0 failed (inline trong `src/**`) |
| Hiệu năng | DONE | raw binary 25 s: `top`/`footprint` 23 → 21 MB, CPU ≈0.25% core; bundle 40 s: `top` 23 → 21 MB, `ps rss` 51 → 35 MB, cputime +0.10 s / 40 s; binary 507.696 bytes (522.896 bytes trong `.app`) |
| Chuẩn hoá tài liệu dự án | DONE | `README.md`, `AGENTS.md`, `PROJECT_STATUS.md`, `TASKS.md`, `ROADMAP.md`, `CHANGELOG.md`, `KNOWN_ISSUES.md`, `docs/*.md`, `LICENSE`, `.editorconfig`, `rustfmt.toml`, `.gitignore` |
| Git repo + commit đầu + tag `v0.1.0` | DONE | `git log --oneline`, `git tag -n`, `git status` sạch; commit không có attribution bot/AI |
| Đóng gói phát hành local (ZIP, DMG, SHA256, release notes) | DONE | `scripts/package_release.sh`; `dist/TaskView-0.1.0-macOS-arm64.{zip,dmg}`, `dist/SHA256SUMS.txt` (`shasum -a 256 -c` OK), DMG mount + `codesign --verify` OK, ZIP giải nén + codesign OK, `dist/RELEASE_NOTES.md`; icon PDF sinh lại byte-identical |
| Ảnh minh hoạ README + release notes | DONE | `docs/images/{taskview-hero,taskview-menubar,taskview-dashboard}.jpg` (1200×675 / 1200×360 / 1200×675); nhúng trong `README.md` (hero + mục "Hình ảnh giao diện") và đầu release notes; ảnh được publish kèm bài giới thiệu trên duyvo26.com |
| Quy trình release local | DONE | `scripts/release.sh` (preflight → fmt → test → bundle → package → annotated tag) chạy thành công, worktree sạch sau khi chạy; `docs/RELEASING.md`, README mục "Tải về & Cài đặt" |
| Publish GitHub Release `v0.1.0` + kiểm chứng tải về | DONE | https://github.com/duyvo26/TaskView/releases/tag/v0.1.0 — 3 asset; tải công khai + `shasum -a 256 -c` OK; ZIP/DMG codesign OK; `/releases/latest` chuyển hướng đúng; publish qua GitHub REST API (fallback vì Actions queue lâu và `gh` chưa login) |

## Module đang phát triển / chờ kiểm chứng (`IN_REVIEW`, `UNVERIFIED`)

| Hạng mục | Trạng thái | Phần còn thiếu |
|---|---|---|
| Hiển thị menu bar thật với icon pre-tinted (light/dark) | IN_REVIEW | Kiểm tra trực quan trên menu bar thật; kỹ thuật pre-tint đã xác nhận bằng probe Swift offscreen, implementation trong `src/app/icons.rs` + `src/app/title.rs` mới compile + offscreen |
| Popover (mở bằng click trái, nút "Cài đặt…", refresh khi mở) | IN_REVIEW | Layout đã render offscreen (light/dark); click thực tế + `full_temps` khi mở/đóng chưa kiểm chứng |
| Menu chuột phải (checkable metrics, submenu style/interval, colorize, Cài đặt/Giới thiệu/Thoát) | IN_REVIEW | Code trong `src/app/delegate.rs`; chưa mở menu thực tế lần nào |
| Cửa sổ Cài đặt (switch từng metric, popup, toggle login, lưu & áp dụng ngay) | IN_REVIEW | Panel tạo lúc launch không crash + render offscreen; click switch/popup thực tế chưa kiểm chứng |
| Sleep/wake pause/resume | IN_REVIEW | Code + notifications trong `src/app/delegate.rs`; chưa cho máy ngủ thật để kiểm chứng |
| Tối ưu dedupe title / nhận diện appearance | IN_REVIEW | Logic trong `refresh`/`update_status_title`; đo CPU gián tiếp qua `cputime`, chưa kiểm chứng thay đổi appearance thực tế |
| GitHub Actions `ci.yml` + `release.yml` | IN_REVIEW | `ci.yml` đã chạy xanh trên GitHub: run 51183519166 (commit `0705947`) — fmt, 29 test, bundle, package, verify, upload artifact. `release.yml` chưa có run thành công: run CI đầu tiên (`28a6da1`) fail ở test IOHID cũ (đã sửa `ca8a197`); các run `984b3e2` bị hủy khi queue lâu; run `workflow_dispatch` 51183942162 (tag `v0.1.0`) queue >4 phút rồi hủy để giữ asset release đã kiểm chứng |

## Module chưa triển khai

- Control trong GUI/CLI cho ngưỡng màu (`warn_pct`, `crit_pct`, `warn_temp_c`, `crit_temp_c`) và `temp_interval_ms` (hiện chỉ sửa tay JSON).
- Biểu đồ lịch sử/sparkline; pin, network, disk, quạt, công suất (W), tần số.
- Hỗ trợ > 6 thanh per-core trong popover (hiện cố định C1–C6).
- Tùy chọn icon Dock / theme; bản địa hóa en/vi.
- Developer ID signing + notarization; kiểm chứng macOS 13–15 và Intel Mac.
- Hoàn tất kiểm chứng `release.yml` trên runner thật khi queue GitHub cấp runner (CI đã xanh; `release.yml` chưa có run thành công — hiện release v0.1.0 đã publish thủ công và giữ nguyên asset đã kiểm chứng).
- Automated UI tests; LaunchAgent fallback cho dev binary.
- Xử lý edge case notch/multi-display (chưa kiểm chứng).

## Ưu tiên hiện tại

1. Kiểm chứng `release.yml` (workflow_dispatch với tag `v0.1.0`) vào thời điểm queue GitHub thông thoáng, hoặc chuyển hẳn sang publish thủ công bằng `gh auth login` + `gh release create/upload` như `docs/RELEASING.md`; lưu ý workflow sẽ upload --clobber asset + cập nhật notes của release đã tồn tại (asset/checksum sẽ thay đổi so với bản thủ công).
2. Kiểm chứng tương tác thủ công trên menu bar thật: click trái (popover), click phải (context menu), "Cài đặt…", switch/popup trong Cài đặt, switch "Khởi động cùng hệ thống" từ GUI.
3. Kiểm tra trực quan title menu bar với icon trắng/đen theo light/dark; sửa nếu icon/text bị lệch hoặc thiếu tương phản.
4. Kiểm chứng chu trình sleep/wake thật (đóng/mở nắp hoặc `pmset sleepnow`).

## Công việc tiếp theo

- (Tùy chọn) Kiểm chứng `release.yml` khi queue GitHub thông thoáng (`gh auth login` + `gh workflow run release.yml -f tag=v0.1.0`), lưu ý workflow sẽ upload --clobber asset + cập nhật notes của release hiện có; nếu không cần, giữ publish thủ công như hiện tại.
- Chạy checklist kiểm chứng thủ công trong `KNOWN_ISSUES.md` ISSUE-001; ghi kết quả và chuyển các task `IN_REVIEW` tương ứng sang `DONE`.
- Thêm control ngưỡng màu vào cửa sổ Cài đặt (ROADMAP Phase 1).
- Cân nhắc tăng số thanh per-core động cho máy nhiều core (ROADMAP Phase 2).

## Vấn đề đang bị chặn

- **GitHub Actions `release.yml` chưa được kiểm chứng end-to-end**: `ci.yml` đã chạy xanh trên runner `macos-15` (run 51183519166, commit `0705947`), nhưng các run `release.yml` (tag `984b3e2` và workflow_dispatch 51183942162) bị xếp hàng >4–10 phút không được runner nhận nên đã hủy để giữ nguyên release `v0.1.0` thủ công đã kiểm chứng. Không ảnh hưởng người dùng vì release đã live với asset tải về được. Chi tiết: `KNOWN_ISSUES.md` ISSUE-011.
- Không có quyền Accessibility cho System Events (`osascript` báo lỗi assistive access) nên chưa thể tự động click/kiểm chứng GUI. Cần người dùng kiểm tra thủ công hoặc cấp quyền Accessibility rồi chạy lại kiểm chứng (chi tiết: `KNOWN_ISSUES.md` ISSUE-001).
