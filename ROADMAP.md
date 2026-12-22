# ROADMAP

Định hướng phát triển TaskView. Không gắn thời hạn ngày tháng; thứ tự phase phản ánh mức ưu tiên.

## Phase 0 — 0.1.0 (đã triển khai): Core Monitor MVP

Đã hoàn thành và có bằng chứng (xem `PROJECT_STATUS.md`, `TASKS.md`):

- Sampling engine native: CPU tổng + từng core, RAM (used/app/wired/compressed/cached + swap + pressure), GPU (utilization/renderer/memory/model/cores), nhiệt độ IOHID (29 cảm biến, CPU die avg/max headline, GPU avg best-effort).
- Một thread sampler duy nhất, pause/resume khi sleep/wake, throttle đọc nhiệt độ.
- Menu bar status item với icon riêng cho từng tham số, hai kiểu hiển thị Đầy đủ/Gọn, tô màu theo ngưỡng.
- Popover dashboard, menu chuột phải, cửa sổ Cài đặt (mỗi tham số có icon riêng + switch), lưu JSON, launch at login qua SMAppService (CLI `--login` đã kiểm chứng).
- CLI `--dump`, `--help`, `--version`, `--login`; 29 unit test; bundle `dist/TaskView.app` + icon tự sinh.
- Hiệu năng đạt mục tiêu: 21–23 MB bộ nhớ (top/footprint), ≈0.25% một core CPU, binary ≈0.5 MB.

## Phase 1 — Interactive verification và hoàn thiện (đang thực hiện)

- Kiểm chứng tương tác thủ công trên menu bar thật: click trái mở popover, click phải mở menu ngữ cảnh, nút "Cài đặt…" trong popover, switch/popup trong cửa sổ Cài đặt, switch "Khởi động cùng hệ thống" từ GUI (hiện `IN_REVIEW` / `UNVERIFIED`).
- Kiểm tra trực quan thanh trạng thái với icon pre-tinted ở cả light/dark và màn hình có notch.
- Kiểm chứng chu trình sleep/wake thật (hiện chỉ xác nhận bằng code).
- Bổ sung control trong GUI cho ngưỡng màu (`warn_pct`, `crit_pct`, `warn_temp_c`, `crit_temp_c`) và `temp_interval_ms` nếu cần.
- Bổ sung automated UI smoke test (nếu cấp quyền Accessibility cho công cụ test).

Điều kiện hoàn thành: các mục trên được kiểm chứng thực tế hoặc điều chỉnh thiết kế tương ứng; tài liệu cập nhật trạng thái `DONE` chỉ khi có bằng chứng.

## Phase 2 — Mở rộng metric và trải nghiệm

- Pin (IOPowerSource), network (thống kê interface), disk (dung lượng, I/O), quạt/tần số/công suất (W) nếu có nguồn dữ liệu ổn định và chi phí thấp.
- Biểu đồ lịch sử/sparkline cho CPU, RAM, GPU, nhiệt độ trong popover (lưu vòng tròn, không tăng bộ nhớ đáng kể).
- Hỗ trợ nhiều hơn 6 thanh per-core trong popover (hiện cố định 6 thanh C1–C6).
- Tùy chọn hiển thị icon trên Dock / theme.

Điều kiện hoàn thành: không vượt ngân sách hiệu năng (bộ nhớ idle ≤ 25 MB theo top/footprint, CPU ≤ 0.5% một core ở 1 giây, vẫn 1 thread sampler) và có test cho logic mới.

## Phase 3 — Phân phối và tương thích

- Đã publish GitHub Release `v0.1.0` (repo công khai `duyvo26/TaskView`): https://github.com/duyvo26/TaskView/releases/tag/v0.1.0 với ZIP, DMG, SHA256SUMS — người dùng đã tải về và kiểm tra checksum được (TASK-095, DONE; publish thủ công qua GitHub REST API khi Actions bị xếp hàng).
- `ci.yml` đã chạy xanh trên GitHub runner (run 51183519166, commit `0705947`). Hoàn tất kiểm chứng `release.yml` trên runner thật khi queue thông thoáng (hiện chưa có run thành công; run dispatch đã hủy để giữ asset thủ công của v0.1.0 ổn định) — TASK-093, IN_REVIEW; ISSUE-011.
- Ký Developer ID + notarization (hiện chỉ ký ad-hoc, người dùng phải vượt Gatekeeper lần đầu; chưa sẵn sàng App Store).
- Kiểm chứng trên macOS 13–15 và Intel Mac (hiện chỉ `LSMinimumSystemVersion 13.0` được khai báo; Intel dự kiến `p_cores = 0`, chỉ hiển thị tổng số core).
- Bản địa hóa en/vi (hiện UI tiếng Việt, nhãn kỹ thuật tiếng Anh).
- LaunchAgent fallback cho bản dev binary (SMAppService hiện chỉ hoạt động từ `.app` bundle).

Đã chuẩn bị trong Phase 3: `scripts/package_release.sh` (ZIP/DMG/SHA256/release notes), `scripts/release.sh`, `.github/workflows/ci.yml` + `release.yml`, `docs/RELEASING.md`; packaging local + checksum + mount DMG + chữ ký đã kiểm chứng; icon PDF sinh lại deterministic; release `v0.1.0` đã được tải thử thành công từ GitHub Releases. Workflow `ci.yml` đã chạy xanh trên GitHub; `release.yml` chưa có run thành công (queue lâu).

## Phụ thuộc và điều kiện hoàn thành

- Phase 1 là critical path: kiểm chứng tương tác xong trước khi mở rộng tính năng.
- Mọi thay đổi ở Phase 2/3 phải giữ 29 test hiện có pass (bổ sung test mới khi thêm logic) và giữ pipeline `bash scripts/bundle.sh` + `cargo fmt --check` sạch.
- Tài liệu trạng thái (`PROJECT_STATUS.md`, `TASKS.md`, `CHANGELOG.md`, `KNOWN_ISSUES.md`) phải được cập nhật cùng mỗi thay đổi có ý nghĩa.
- Không đánh dấu `DONE` nếu chưa có bằng chứng kiểm chứng; ghi rõ `UNVERIFIED` khi cần.
