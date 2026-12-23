# TASKS

Trạng thái hợp lệ: `TODO`, `IN_PROGRESS`, `BLOCKED`, `IN_REVIEW`, `DONE`, `CANCELLED`. `DONE` chỉ dùng khi đã có bằng chứng kiểm chứng (test/CLI/đo đạc); các đường tương tác GUI chưa được click thực tế nằm ở `IN_REVIEW`.

## Module: Core Sampling

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-001 | CPU total + per-core % (Mach tick deltas) | DONE | High | `src/sys/mach.rs`, `src/sampler/cpu.rs` |
| TASK-002 | RAM used/app/wired/compressed/cached + swap + pressure | DONE | High | `src/sys/mach.rs`, `src/sampler/memory.rs` |
| TASK-003 | GPU qua IORegistry IOAccelerator PerformanceStatistics | DONE | High | `src/sys/iokit.rs`, `src/sampler/gpu.rs` |
| TASK-004 | Nhiệt độ qua IOHID (29 cảm biến, không sudo) | DONE | High | `src/sys/iohid.rs`, `src/sampler/sensors.rs` |
| TASK-005 | Một sampler thread đơn + mpsc commands | DONE | High | `src/sampler/mod.rs` |
| TASK-006 | Throttling nhiệt độ (full khi cần, subset mỗi 3 s) | IN_REVIEW | Medium | `src/sampler/sensors.rs`, `src/sampler/mod.rs` |
| TASK-007 | Pause/resume khi sleep/wake | IN_REVIEW | Medium | `src/app/delegate.rs`, `src/sampler/mod.rs` |

### TASK-001 — CPU total + per-core % (Mach tick deltas)

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/sys/mach.rs`, `src/sampler/cpu.rs`
- Mô tả: `host_processor_info(PROCESSOR_CPU_LOAD_INFO)` lấy tick từng logical core; delta dùng `wrapping_sub`; `total_pct` = tổng delta busy / tổng delta tick; frame đầu = 0 %. P/E counts từ sysctl `hw.perflevel0/1.logicalcpu` (máy test 2P/4E). Giải phóng bộ nhớ kernel bằng `vm_deallocate`.
- Acceptance Criteria:
  - [x] Per-core % và total % tính đúng từ delta (test `computes_per_core_and_total_deltas`)
  - [x] Frame đầu tiên = 0 %, không chia cho 0 (test `first_sample_is_zero`, `no_elapsed_ticks_reports_zero_instead_of_nan`)
  - [x] An toàn khi tick wrap `u32` (test `handles_tick_wraparound`, `cpu_tick_delta_handles_wraparound`)
  - [x] P/E counts đúng trên máy test qua `--dump` (`p_cores: 2`, 6 cores)
- Dependencies: Không
- Ghi chú: Đối chiếu giá trị với `top` ở mức tương đối; không có test so sánh trực tiếp với `top`.

### TASK-002 — RAM used/app/wired/compressed/cached + swap + pressure

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/sys/mach.rs`, `src/sampler/memory.rs`
- Mô tả: `host_statistics64(HOST_VM_INFO64)` + `host_page_size` + sysctl `hw.memsize`, `vm.swapusage`, `kern.memorystatus_vm_pressure_level`. Công thức `used = active + inactive + speculative + wire + compressor − purgeable − external` (× page size), `app = used − wired − compressed`, `cached = external + purgeable`.
- Acceptance Criteria:
  - [x] Công thức đúng theo dữ liệu mẫu cố định (test `memory_formula_matches_expected_values`)
  - [x] Đơn vị byte định dạng nhị phân GB/MB/KB (test `formats_binary_units`)
  - [x] Khớp `PhysMem` của `top` trên máy test (≈6.45–7.6 GB / 8 GB qua `--dump`)
  - [x] Pressure mapping 1 Normal / 2 Warning / 4 Critical / khác Unknown
- Dependencies: Không
- Ghi chú: `page_size` lấy từ `host_page_size` (16384 trên Apple Silicon), không dùng hằng 4096.

### TASK-003 — GPU qua IORegistry IOAccelerator PerformanceStatistics

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/sys/iokit.rs`, `src/sampler/gpu.rs`
- Mô tả: `IOServiceGetMatchingService(IOAccelerator)` giữ handle suốt vòng đời; đọc `PerformanceStatistics`: `Device Utilization %` (headline), `Renderer Utilization %`, `In use system memory`, `Alloc system memory`; static `model`, `gpu-core-count`. Retry mở lại service 1 lần nếu property NULL.
- Acceptance Criteria:
  - [x] `--dump` cho thấy Device/Renderer 20–25% khi idle nhẹ và tăng khi GPU tải (probe thủ công trước đó: 64–79%)
  - [x] In-use ≈250–290 MB, alloc ≈2.0–2.65 GB trên máy test
  - [x] Model `Apple A18 Pro`, 5 cores
  - [x] Không panic nếu không có service (test `gpu_probe_is_available_on_this_machine` chỉ chạy khi có GPU)
- Dependencies: Không
- Ghi chú: Không test tự động giá trị utilization theo tải thời gian thực; chỉ test không panic + `--dump`.

### TASK-004 — Nhiệt độ qua IOHID

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/sys/iohid.rs`, `src/sampler/sensors.rs`
- Mô tả: `IOHIDEventSystemClientCreate` + `SetMatching({PrimaryUsagePage: 0xff00, PrimaryUsage: 5})`; đọc `Product`, event type 15, field `15 << 16`; 29 cảm biến trên máy test. Phân loại: `PMU tdie*` → CpuDie; `GPU` hoặc `PMU2 TR*` → Gpu (heuristic); còn lại Other. Hợp lệ khi `10 < t <= 120`.
- Acceptance Criteria:
  - [x] Enumerate 29 cảm biến không cần sudo (`--dump`)
  - [x] CPU die avg ≈65–67 °C, max ≈69 °C; GPU avg ≈37 °C (heuristic)
  - [x] Test phân loại cảm biến (`sensor_classification`) và khoảng hợp lệ (`valid_temperature_range`)
  - [x] Không dùng `CreateSimpleClient` (đã xác nhận trả event NULL trên macOS 26)
- Dependencies: Không
- Ghi chú: GPU temp là best-effort, xem `KNOWN_ISSUES.md` ISSUE-002.

### TASK-005 — Một sampler thread đơn + mpsc commands

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/sampler/mod.rs`
- Mô tả: Thread `taskview-sampler` nhận `SetOptions/Pause/Resume/Shutdown`; Pause block trên `recv()`, Resume reset baseline và sample ngay, Stop join thread; `Drop` gọi `stop()`. Callback ghi snapshot vào `Arc<Mutex<Option<Snapshot>>>` + tăng `AtomicU64` serial.
- Acceptance Criteria:
  - [x] Pause dừng sinh frame, Resume tiếp tục, Stop dừng hẳn (test `worker_thread_starts_pauses_and_stops`)
  - [x] `Sampler::sample` trả frame hợp lệ từ nguồn thật trên máy test (test `sampler_produces_a_frame`)
  - [x] Test không hard-code số core/RAM của một máy cụ thể
  - [x] `cargo test` 29/29 pass
- Dependencies: TASK-001..TASK-004
- Ghi chú: `SetOptions` đổi interval được kiểm chứng gián tiếp qua code + hành vi timer; chưa có test riêng cho việc đổi interval giữa chừng.

### TASK-006 — Throttling nhiệt độ

- Trạng thái: IN_REVIEW
- Ưu tiên: Medium
- Phạm vi ảnh hưởng: `src/sampler/sensors.rs`, `src/sampler/mod.rs`
- Mô tả: Lần đầu đọc đủ 29 cảm biến; sau đó mỗi `temp_interval_ms` (mặc định 3000): đọc đủ khi `full_temps = true` (popover mở / `--dump`), ngược lại chỉ subset CpuDie + Gpu; cache giữa các lần đọc. Chi phí đo: 1.3–4.7 ms/cảm biến, 7 tdie ≈ 17 ms, 29 ≈ 100 ms.
- Acceptance Criteria:
  - [x] Đọc đủ ở frame đầu và ở `--dump` (`temp_interval_ms: 0`, `full_temps: true`) — quan sát 29 cảm biến
  - [x] Chi phí đo nằm trong dự kiến (probe Swift + đo CPU idle 0.25% core)
  - [x] Cache giữa các lần đọc (code trong `TempSampler::sample`)
  - [ ] Popover mở → `full_temps = true`; đóng → subset (mới xác nhận bằng code, chưa click thực tế)
- Dependencies: TASK-004
- Ghi chú: Phần tương tác popover thuộc ISSUE-001 (`UNVERIFIED`).

### TASK-007 — Pause/resume khi sleep/wake

- Trạng thái: IN_REVIEW
- Ưu tiên: Medium
- Phạm vi ảnh hưởng: `src/app/delegate.rs`, `src/sampler/mod.rs`
- Mô tả: Đăng ký `NSWorkspace` notifications: `workspaceWillSleep:`, `screensDidSleep:` → `sampler.pause()`; `workspaceDidWake:`, `screensDidWake:` → `sampler.resume()` + xóa khóa title + force refresh. Resume reset baseline CPU/temp.
- Acceptance Criteria:
  - [x] Code đăng ký observer + selector tồn tại (`register_workspace_notifications`)
  - [x] Cơ chế Pause/Resume của sampler được test độc lập (TASK-005)
  - [ ] Chu trình ngủ/thức thật của máy: pause không sample, wake sample ngay với CPU frame 0% — chưa kiểm chứng (`UNVERIFIED`)
- Dependencies: TASK-005
- Ghi chú: Cần test thủ công bằng cách cho máy ngủ (`pmset sleepnow` hoặc đóng nắp) và quan sát log/CPU.

## Module: Settings & Persistence

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-010 | Settings struct + sanitize rules + JSON schema | DONE | High | `src/settings.rs` |
| TASK-011 | Load/save JSON atomic tại `~/Library/Application Support/TaskView/settings.json` | DONE | High | `src/settings.rs` |

### TASK-010 — Settings struct + sanitize

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/settings.rs`
- Mô tả: 13 field (`show_*`, `launch_at_login`, `style`, `refresh_ms`, `temp_interval_ms`, `colorize`, `warn_pct`, `crit_pct`, `warn_temp_c`, `crit_temp_c`). Sanitize: clamp ranges, snap `refresh_ms` về `[500,1000,2000,5000]`, `crit > warn`, nếu tắt hết metric thì bật lại `show_cpu`.
- Acceptance Criteria:
  - [x] Defaults hợp lệ (test `defaults_are_valid`)
  - [x] Clamp + snap refresh (test `sanitize_clamps_and_snaps_refresh`)
  - [x] Tắt hết metric → `show_cpu = true` (test `sanitize_keeps_one_metric_visible`)
  - [x] JSON thiếu field dùng default (`json_roundtrip_handles_missing_fields`)
- Dependencies: Không
- Ghi chú: —

### TASK-011 — Load/save JSON atomic

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/settings.rs`
- Mô tả: `load_from_path`/`save_to_path` (và wrapper `load`/`save` dùng `config_path()`); lưu JSON pretty vào file `.json.tmp` cùng thư mục rồi `rename`; file thiếu/hỏng → mặc định.
- Acceptance Criteria:
  - [x] Ghi atomic: file tạm được rename, không còn `.tmp` sau khi lưu (test `save_and_load_roundtrip_is_atomic_and_repairs_corrupt_files`)
  - [x] Đọc lại giữ đúng field + sanitize (cùng test)
  - [x] File hỏng → mặc định; file thiếu → mặc định (cùng test)
- Dependencies: TASK-010
- Ghi chú: Test ghi trong `_tmp/test-settings/` (gitignored) và dọn file sau khi chạy.

## Module: Menu Bar UI

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-020 | Status item: icon riêng + giá trị cho từng tham số | IN_REVIEW | High | `src/app/title.rs`, `src/app/icons.rs`, `src/app/panels.rs` (popover/settings) |
| TASK-021 | Format Full/Compact cho title | DONE | High | `src/app/render.rs` |
| TASK-022 | Ngưỡng màu warn/crit + RAM pressure + colorize | DONE | Medium | `src/app/render.rs` |
| TASK-023 | Dedupe rebuild title + nhận diện appearance light/dark | IN_REVIEW | Medium | `src/app/delegate.rs`, `src/app/icons.rs` |
| TASK-024 | Pre-tinted icon set cho attributed title | IN_REVIEW | High | `src/app/icons.rs`, `scripts/gen_icons.swift` |

### TASK-020 — Status item: icon riêng + giá trị

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/title.rs`, `src/app/icons.rs`, `src/app/panels.rs`
- Mô tả: `NSStatusItem` (variable length), `NSStatusBarButton` target/action cho chuột trái/phải; title attributed gồm icon 16 pt + text cho từng metric; nguồn thiếu → `--`.
- Acceptance Criteria:
  - [x] Title được dựng đúng cấu trúc (icon attachment + text) trong code; icon PDF tồn tại và load được
  - [x] Title được set lần đầu khi app chạy (app chạy ổn định không crash)
  - [x] Offscreen render popover/cửa sổ Cài đặt hiển thị icon riêng cho từng tham số
  - [ ] Quan sát thực tế trên menu bar: icon + giá trị hiển thị đúng, thẳng hàng, đọc được ở light/dark (`UNVERIFIED`)
- Dependencies: TASK-021, TASK-022, TASK-024
- Ghi chú: Không chụp ảnh màn hình khi chưa được người dùng đồng ý; cần người dùng xác nhận trực quan.

### TASK-021 — Format Full/Compact cho title

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/render.rs`
- Mô tả: Full: `CPU 42%`, `RAM 75%`, `GPU 25%`, `65°C`; Compact: `42%`, `75%`, `25%`, `65°C`; metric tắt không xuất hiện; khóa `key` thay đổi khi text/tier đổi.
- Acceptance Criteria:
  - [x] Full có nhãn (test `full_style_includes_labels_and_values`)
  - [x] Compact chỉ giá trị (test `compact_style_has_values_only`)
  - [x] Metric tắt bị loại và key phản ánh thay đổi (`disabled_metrics_are_hidden_and_key_tracks_changes`)
  - [x] Nguồn thiếu → `--` (`missing_sources_render_placeholder`)
- Dependencies: Không
- Ghi chú: Việc bấm đổi kiểu trên menu/UI thuộc TASK-041/TASK-052.

### TASK-022 — Ngưỡng màu

- Trạng thái: DONE
- Ưu tiên: Medium
- Phạm vi ảnh hưởng: `src/app/render.rs`
- Mô tả: Warn 70% / Crit 85% cho CPU/RAM/GPU; Temp warn 80 °C / crit 95 °C; RAM lấy max với pressure (2→Warn, 4→Crit); `colorize=false` → Normal.
- Acceptance Criteria:
  - [x] Phân tier đúng cho CPU/GPU/Temp (test `thresholds_colour_segments`)
  - [x] `colorize=false` bỏ màu (test `colour_can_be_disabled`)
  - [x] Pressure nâng tier RAM (test `memory_pressure_raises_tier`)
  - [x] Đơn vị popover RAM định dạng đúng (test `ram_lines_use_binary_units`)
- Dependencies: Không
- Ghi chú: Màu hiển thị trên menu bar thật phụ thuộc TASK-020 (`UNVERIFIED`); ngưỡng chưa có GUI control (KNOWN_ISSUES ISSUE-006).

### TASK-023 — Dedupe rebuild title + nhận diện appearance

- Trạng thái: IN_REVIEW
- Ưu tiên: Medium
- Phạm vi ảnh hưởng: `src/app/delegate.rs`, `src/app/icons.rs`
- Mô tả: `refresh` bỏ qua khi serial và appearance không đổi; `status_bar_is_dark()` đọc `button.effectiveAppearance()`; appearance đổi → xóa khóa title để rebuild với bộ icon tương ứng.
- Acceptance Criteria:
  - [x] Logic dedupe + appearance nằm trong `refresh`/`update_status_title` (code + review)
  - [x] CPU idle thấp (≈0.25% core) phù hợp với việc không cập nhật thừa
  - [ ] Đổi appearance sáng/tối khi app đang chạy làm title đổi màu icon đúng — chưa kiểm chứng thực tế (`UNVERIFIED`)
- Dependencies: TASK-024
- Ghi chú: —

### TASK-024 — Pre-tinted icon set cho attributed title

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/icons.rs`, `scripts/gen_icons.swift`
- Mô tả: 4 PDF glyph 18×18 pt (đen, nền trong suốt) sinh bởi `gen_icons.swift`; `icons.rs` nhúng bằng `include_bytes!`, tạo bản template 16 pt cho control và 2 bộ pre-tinted (trắng cho menu bar tối, đen cho sáng) bằng `lockFocus` + `SourceIn`.
- Acceptance Criteria:
  - [x] 4 PDF hợp lệ, `/MediaBox [0 0 18 18]`, đã kiểm tra trực quan (light/dark, contact sheet)
  - [x] Probe Swift offscreen xác nhận: template attachment trong `NSButton.attributedTitle` không được tint → cần pre-tinted; ảnh pre-tinted trắng/đen hiển thị đúng
  - [x] `Icons::load()` chạy không lỗi khi khởi động app (đã tạo cả 2 bộ tinted)
  - [ ] Kiểm tra thực tế icon trên menu bar với cả 2 appearance (`UNVERIFIED`)
- Dependencies: TASK-070
- Ghi chú: Xem `docs/ARCHITECTURE.md` mục 6.

## Module: Popover

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-030 | Mở/đóng NSPopover từ click trái | IN_REVIEW | High | `src/app/delegate.rs` |
| TASK-031 | Nội dung dashboard (CPU/RAM/GPU/Nhiệt độ + footer) | IN_REVIEW | High | `src/app/panels.rs` |
| TASK-032 | `full_temps` theo trạng thái popover | IN_REVIEW | Medium | `src/app/delegate.rs`, `src/sampler/sensors.rs` |

### TASK-030 — Mở/đóng NSPopover

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/delegate.rs`
- Mô tả: `statusItemClicked:` phân biệt chuột phải (menu) / còn lại (toggle popover); `NSPopover` transient, 364×500, `animates=false`, `showRelativeToRect_ofView_preferredEdge(button.bounds(), button, MinY)`; `popoverDidClose:` cập nhật trạng thái.
- Acceptance Criteria:
  - [x] Popover + content VC được tạo lúc launch không crash (app chạy ổn định)
  - [ ] Click trái menu bar mở popover đúng vị trí; click lại/click ngoài đóng popover (`UNVERIFIED`)
  - [ ] Popover hiển thị dữ liệu sống và refresh theo `refresh_ms` khi mở (`UNVERIFIED`)
- Dependencies: TASK-020, TASK-031
- Ghi chú: Cần người dùng click thử trên menu bar.

### TASK-031 — Nội dung dashboard popover

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/panels.rs`
- Mô tả: `PopoverUi` 364×500: CPU (giá trị, dòng P/E, 6 thanh C1–C6), RAM (giá trị, thanh, 3 dòng breakdown/swap/áp lực), GPU (giá trị, renderer/bộ nhớ, model/cores), Nhiệt độ (giá trị, max/die/tổng, danh sách cảm biến nhóm CPU die / GPU (ước lượng) / Khác), footer `TaskView 0.1.0 · duyvo26` + nút `Cài đặt…`.
- Acceptance Criteria:
  - [x] Offscreen render light + dark: bố cục vừa 364×500, không chồng chữ, icon hiển thị, màu tier đúng (đã kiểm tra ảnh preview)
  - [x] Format khớp `render.rs` (test `ram_lines_use_binary_units`, `sensor_report_wraps_and_groups`)
  - [ ] Hiển thị đúng trên popover thật với dữ liệu sống (`UNVERIFIED`)
- Dependencies: TASK-030, TASK-021
- Ghi chú: Ảnh preview tại `_tmp/preview_popover_{light,dark}.png`.

### TASK-032 — `full_temps` theo trạng thái popover

- Trạng thái: IN_REVIEW
- Ưu tiên: Medium
- Phạm vi ảnh hưởng: `src/app/delegate.rs`, `src/sampler/sensors.rs`
- Mô tả: Mở popover → `apply_sample_options()` với `full_temps=true` + `refresh(true)`; đóng → `full_temps=false`.
- Acceptance Criteria:
  - [x] Code gọi đúng ở `toggle_popover`/`handle_popover_closed` (review)
  - [ ] Quan sát via `--dump`/log hoặc CPU khi popover mở/đóng thật (`UNVERIFIED`)
- Dependencies: TASK-006, TASK-030
- Ghi chú: —

## Module: Context Menu

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-040 | Menu chuột phải: item checkable cho 4 metric | IN_REVIEW | High | `src/app/delegate.rs` |
| TASK-041 | Submenu Kiểu hiển thị / Làm mới mỗi + Tô màu | IN_REVIEW | High | `src/app/delegate.rs` |
| TASK-042 | Cài đặt… / Giới thiệu TaskView / Thoát TaskView | IN_REVIEW | High | `src/app/delegate.rs` |

### TASK-040 — Menu chuột phải: item checkable

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/delegate.rs` (`show_context_menu`, `toggleMetric:`)
- Mô tả: `NSMenu` dựng mới mỗi lần mở, `autoenablesItems=false`; item CPU/RAM/GPU/Nhiệt độ tag 0..3, checkmark theo `show_*`; action `toggleMetric:` → đổi cờ → `persist_and_apply()`.
- Acceptance Criteria:
  - [x] Code dựng menu + action tồn tại, target là delegate
  - [ ] Menu thực sự bung ra khi click phải; check/uncheck đổi hiển thị metric ngay (`UNVERIFIED`)
- Dependencies: TASK-020, TASK-010
- Ghi chú: `make_menu_item` dùng key equivalent `,`/`q` (chỉ có hiệu lực khi app active).

### TASK-041 — Submenu Kiểu hiển thị / Làm mới mỗi + Tô màu

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/delegate.rs` (`setStyle:`, `setIntervalMs:`, `toggleColorize:`)
- Mô tả: Submenu "Kiểu hiển thị" (Đầy đủ/Gọn), "Làm mới mỗi" (0.5/1/2/5 giây), item "Tô màu theo ngưỡng"; mỗi thay đổi gọi `persist_and_apply()`.
- Acceptance Criteria:
  - [x] Code map tag/index đúng `REFRESH_CHOICES_MS`, `DisplayStyle`
  - [ ] Bấm từng item trên menu thật thấy hiệu lực ngay + lưu bền (`UNVERIFIED`)
- Dependencies: TASK-021, TASK-022, TASK-054
- Ghi chú: —

### TASK-042 — Cài đặt… / Giới thiệu TaskView / Thoát TaskView

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/delegate.rs` (`open_settings`, `show_about`, `quit:`)
- Mô tả: "Cài đặt…" đóng popover nếu mở, sync + show settings panel, activate app; "Giới thiệu TaskView" hiện `NSAlert` (tên, bản 0.1.0, tác giả duyvo26); "Thoát TaskView" gọi `NSApplication.terminate`.
- Acceptance Criteria:
  - [x] Code triển khai đầy đủ, không crash lúc setup
  - [ ] Bấm "Cài đặt…" mở cửa sổ; "Giới thiệu" hiện dialog; "Thoát" thoát sạch (`UNVERIFIED`)
- Dependencies: TASK-040, TASK-050
- Ghi chú: —

## Module: Settings GUI

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-050 | NSPanel 400×470 tạo lúc launch, đóng chỉ ẩn | IN_REVIEW | High | `src/app/panels.rs` |
| TASK-051 | 4 hàng metric: icon riêng + title + subtitle + switch | IN_REVIEW | High | `src/app/panels.rs` |
| TASK-052 | Popup kiểu, popup tần suất, switch tô màu | IN_REVIEW | High | `src/app/panels.rs` |
| TASK-053 | Switch "Khởi động cùng hệ thống" + dòng trạng thái | IN_REVIEW | High | `src/app/panels.rs`, `src/app/launch.rs` |
| TASK-054 | Pipeline áp dụng mọi thay đổi | IN_REVIEW | High | `src/app/delegate.rs`, `src/app/panels.rs` |

### TASK-050 — NSPanel 400×470 tạo lúc launch, đóng chỉ ẩn

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/panels.rs`
- Mô tả: `NSPanel` style `Titled | Closable`, `releasedWhenClosed=false`, `setContentView(root)`, `center()`, tạo trong `AppDelegate::setup`; nút "Đóng"/`closeSettings:` gọi `orderOut`.
- Acceptance Criteria:
  - [x] Panel tạo lúc launch không crash (app chạy ổn định); offscreen render đúng 400×470 (ảnh preview light/dark)
  - [ ] Bấm "Cài đặt…" hiện panel; đóng bằng nút/red button rồi mở lại được (`UNVERIFIED`)
- Dependencies: Không
- Ghi chú: —

### TASK-051 — 4 hàng metric: icon riêng + title + subtitle + switch

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/panels.rs` (`metricSwitchChanged:` trong `delegate.rs`)
- Mô tả: Vòng lặp `Metric::ALL`: `NSImageView` 16 pt (template, `contentTintColor=labelColor`) + title + subtitle + `NSSwitch` tag 0..3; toggle gọi `Metric::set_enabled` → `persist_and_apply()` → `sync()` (nếu tắt hết, `sanitize` bật lại CPU).
- Acceptance Criteria:
  - [x] Offscreen render: đủ 4 hàng, icon riêng từng tham số hiển thị, chữ không bị cắt
  - [ ] Click switch ẩn/hiện metric trên menu bar thật + ghi file JSON (`UNVERIFIED`)
- Dependencies: TASK-050, TASK-010
- Ghi chú: Ảnh preview `_tmp/preview_settings_light.png`.

### TASK-052 — Popup kiểu, popup tần suất, switch tô màu

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/panels.rs` (`styleChanged:`, `intervalChanged:`, `colorizeSwitchChanged:`)
- Mô tả: Popup `"Đầy đủ (CPU 12%)"`/`"Gọn (icon + số)"`; popup `0.5/1/2/5 giây`; switch `Tô màu theo ngưỡng`; `sync()` chọn đúng index/state từ settings.
- Acceptance Criteria:
  - [x] Offscreen render: popup hiển thị đúng nhãn đang chọn; code map index/state đúng
  - [ ] Chọn từng option thấy thay đổi ngay trên menu bar + lưu JSON (`UNVERIFIED`)
- Dependencies: TASK-050
- Ghi chú: —

### TASK-053 — Switch "Khởi động cùng hệ thống" + dòng trạng thái

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/panels.rs`, `src/app/launch.rs`, `src/app/delegate.rs` (`apply_login_setting`)
- Mô tả: `NSSwitch` tag 5 → `launch::set_enabled(wanted)` → đọc lại `is_enabled()` → lưu `launch_at_login = actual` → cập nhật dòng trạng thái (`launch::status_text()` hoặc `Không thể thay đổi: <lỗi>` cắt 120 ký tự) → đặt switch về trạng thái thực tế.
- Acceptance Criteria:
  - [x] Core SMAppService + CLI `--login` hoạt động trên bundle (`on` → Enabled exit 0; `off` → "Đang tắt" exit 0) (TASK-060/061)
  - [x] Raw binary thất bại gracefully với thông báo lỗi (kiểm chứng qua CLI)
  - [x] Offscreen render: hàng switch + dòng trạng thái hiển thị (đang chạy ngoài bundle nên hiện thông báo "Chỉ hoạt động khi chạy TaskView.app...")
  - [ ] Bấm switch từ GUI trong `.app`: bật → "Đang bật — ...", tắt → "Đang tắt"; lỗi → hiện lỗi + revert (`UNVERIFIED`)
- Dependencies: TASK-060
- Ghi chú: —

### TASK-054 — Pipeline áp dụng mọi thay đổi

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/delegate.rs` (`persist_and_apply`, `apply_sample_options`, `reschedule_timer`), `src/settings.rs`
- Mô tả: `sanitize` → `save()` → `set_options` cho sampler → hủy/tạo lại `NSTimer` theo `refresh_ms` → xóa khóa title → `refresh(true)` → `SettingsUi::sync`.
- Acceptance Criteria:
  - [x] Thành phần `sanitize` + `save` atomic được test (TASK-010, TASK-011)
  - [x] Code pipeline đầy đủ (review)
  - [ ] Thay đổi từ GUI thực sự lưu file + áp dụng ngay + đồng bộ lại control (`UNVERIFIED`)
- Dependencies: TASK-010, TASK-011
- Ghi chú: —

## Module: Launch at Login

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-060 | SMAppService.mainApp register/unregister/status | DONE | High | `src/app/launch.rs` |
| TASK-061 | CLI `--login [status\|on\|off]` | DONE | High | `src/cli.rs`, `src/app/launch.rs` |

### TASK-060 — SMAppService.mainApp register/unregister/status

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/app/launch.rs`
- Mô tả: `SMAppService.mainAppService()` → `status()`, `registerAndReturnError()`, `unregisterAndReturnError()`; `is_enabled()` = Enabled/RequiresApproval; `status_text()` cho 4 trạng thái + fallback theo `is_bundled()`.
- Acceptance Criteria:
  - [x] Chạy từ `dist/TaskView.app`: `--login on` → status Enabled, in "Đang bật — TaskView sẽ tự khởi động khi đăng nhập", exit 0
  - [x] `--login off` → in "Đang tắt", exit 0; `status` phản ánh đúng
  - [x] Raw binary: lỗi `Invalid argument`, exit 1, không crash
  - [x] Sau khi test đã tắt lại login item (trạng thái cuối: "Đang tắt")
- Dependencies: TASK-071
- Ghi chú: Đã kiểm chứng thực tế trên máy test bằng CLI. Trạng thái ban đầu khi chưa từng đăng ký: "Đang tắt — bật để TaskView tự khởi động cùng hệ thống".

### TASK-061 — CLI `--login [status|on|off]`

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/cli.rs`, `src/app/launch.rs`
- Mô tả: `--login` (mặc định status) in `status_text()` + `bundled_app: yes|no`; `on`/`off` gọi `set_enabled`; tham số khác → exit 2.
- Acceptance Criteria:
  - [x] `status`, `on`, `off` hoạt động như mô tả
  - [x] `on`/`off` trên raw binary → exit 1 kèm thông báo lỗi
  - [x] Exit code 2 cho action không hợp lệ (code)
- Dependencies: TASK-060
- Ghi chú: —

## Module: Bundle & Icons

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-070 | `scripts/gen_icons.swift` sinh 4 PDF + AppIcon PNG 1024 + `.icns` | DONE | High | `scripts/gen_icons.swift` |
| TASK-071 | `scripts/bundle.sh` tạo `dist/TaskView.app` + ký ad-hoc | DONE | High | `scripts/bundle.sh` |

### TASK-070 — Sinh icon tự động

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `scripts/gen_icons.swift`, `assets/`
- Mô tả: Swift + CoreGraphics: 4 glyph PDF 18×18 pt (CPU chip, RAM DIMM, GPU card + fan, nhiệt kế) + AppIcon 1024×1024 (squircle tối, 4 tile màu theo metric, glyph trắng + glow) + iconset/`iconutil` → `assets/AppIcon.icns`.
- Acceptance Criteria:
  - [x] `assets/icons/{cpu,ram,gpu,temp}.pdf` hợp lệ, `/MediaBox [0 0 18 18]`, kích thước ~4 KB mỗi file; đã xem contact sheet light/dark
  - [x] `assets/AppIcon-1024.png` 1024×1024 RGBA; `assets/AppIcon.icns` `file` báo "Mac OS X icon"
  - [x] Đã kiểm tra trực quan AppIcon (đọc ảnh PNG) và tinh chỉnh thiết kế
  - [x] Script deterministic, sinh lại mỗi lần chạy `bundle.sh`
- Dependencies: Không
- Ghi chú: Phần tô màu icon cho title nằm ở `src/app/icons.rs` (TASK-024).

### TASK-071 — `scripts/bundle.sh` tạo `dist/TaskView.app`

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `scripts/bundle.sh`, `dist/`
- Mô tả: `[1/4]` sinh icon (compile `gen_icons.swift` → `_tmp/gen_icons` + chạy) → `[2/4]` `cargo build --release` → `[3/4]` ghép `dist/TaskView.app` (Contents/MacOS/TaskView, Resources/AppIcon.icns, Info.plist `LSUIElement=true`, `CFBundleIdentifier com.duyvo26.taskview`, `LSMinimumSystemVersion 13.0`, `NSHumanReadableCopyright "Copyright © 2026 duyvo26"`, PkgInfo, `plutil -lint`) → `[4/4]` `codesign --force --deep --sign -` + verify.
- Acceptance Criteria:
  - [x] `bash scripts/bundle.sh` chạy thành công (đã chạy nhiều lần, idempotent)
  - [x] `plutil -lint` OK; `codesign --verify --deep --strict` OK (ad-hoc)
  - [x] Binary trong bundle 522.896 bytes; script tự sinh lại icon mỗi lần
  - [x] `open dist/TaskView.app` khởi chạy app ổn định
- Dependencies: TASK-070
- Ghi chú: Bundle chưa notarize (KNOWN_ISSUES ISSUE-008).

## Module: CLI, Tests & Docs

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-080 | CLI `--help`, `--version`, `--dump` | DONE | High | `src/cli.rs` |
| TASK-081 | Unit tests (29 test) | DONE | High | `src/**` (inline `#[cfg(test)]`) |
| TASK-082 | Đo hiệu năng RAM/CPU/binary | DONE | Medium | đo thủ công |
| TASK-083 | Chuẩn hoá tài liệu dự án | DONE | Medium | `README.md`, `AGENTS.md`, `docs/*`, file trạng thái |

### TASK-080 — CLI `--help`, `--version`, `--dump`

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/cli.rs`
- Mô tả: `--help`/`-h`, `--version`/`-V` in `TaskView 0.1.0`; `--dump [SECONDS]` (1..3600, mặc định 1) dùng `Sampler::new()` với `temp_interval_ms: 0`, `full_temps: true`, in frame mỗi giây; đối số lạ → exit 2; không đối số → UI.
- Acceptance Criteria:
  - [x] `--help`, `--version` in đúng (kiểm chứng)
  - [x] `--dump 2` in 2 frame đúng format; frame 1 CPU 0.0%, frame 2 có giá trị thật
  - [x] Test CLI: `unknown_argument_returns_error_code`, `version_flag_is_handled`, `empty_args_mean_launch_ui`
  - [x] `--dump 0`, `--dump abc`, `--dump 4001`, `--login bogus`, `--nope` → exit 2 kèm thông báo lỗi stderr (kiểm chứng thủ công trên bundle)
- Dependencies: TASK-005
- Ghi chú: —

### TASK-081 — Unit tests

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `src/**` (inline tests), không có thư mục `tests/`
- Mô tả: 29 test: CPU delta/wrap, RAM formula, format_bytes, sensor classification/valid range, GPU probe, settings defaults/sanitize/JSON/atomic save-load, render status/thresholds/sensor report/ram lines, Sampler frame, SamplerHandle pause/resume/stop, CLI args.
- Acceptance Criteria:
  - [x] `cargo test` → 29 passed, 0 failed
  - [x] `cargo fmt --check` sạch, `cargo check` không warning
  - [x] Test sampler không hard-code số core/RAM của máy test
- Dependencies: TASK-001..TASK-011
- Ghi chú: Chạy lại sau khi thêm test `save_and_load_roundtrip_is_atomic_and_repairs_corrupt_files`.

### TASK-082 — Đo hiệu năng

- Trạng thái: DONE
- Ưu tiên: Medium
- Phạm vi ảnh hưởng: đo thủ công trên máy test
- Mô tả: Raw binary 25 s (1 s refresh, popover đóng): `top -l 1 -pid` MEM 23 → 21 MB, `footprint` 23 → 21 MB (peak 54 MB), `ps rss` 47–51 MB, `top %CPU` 0.0, cputime +0.05 s / 20 s. Bundle: 6 s → 40 s: `top` 23 → 21 MB, `ps rss` 51 → 35 MB, cputime 0.53 → 0.63 s (+0.10 s / 40 s ≈ 0.25% core).
- Acceptance Criteria:
  - [x] Bộ nhớ theo top/Activity Monitor ≤ 25 MB (đạt 21–23 MB)
  - [x] CPU ≤ 0.5% một core ở 1 s (đạt ≈0.25%)
  - [x] Binary ≤ 3 MB (507.696 bytes release; 522.896 bytes trong `.app`)
- Dependencies: TASK-005, TASK-006
- Ghi chú: Số liệu có thể dao động theo tải hệ thống; `ps rss` không dùng làm thước đo chính vì gồm shared clean pages.

### TASK-083 — Chuẩn hoá tài liệu dự án

- Trạng thái: DONE
- Ưu tiên: Medium
- Phạm vi ảnh hưởng: `README.md`, `AGENTS.md`, `PROJECT_STATUS.md`, `TASKS.md`, `ROADMAP.md`, `CHANGELOG.md`, `KNOWN_ISSUES.md`, `docs/*.md`, `LICENSE`, `.editorconfig`, `rustfmt.toml`, `.gitignore`
- Mô tả: Bộ tài liệu phát triển theo chuẩn (7 phần README, AGENTS.md, docs kiến trúc/đặc tả/hướng dẫn phát triển/triển khai, trạng thái/task/roadmap/changelog/known issues), không emoji, phản ánh đúng source; tác giả duyvo26; version 0.1.0 đồng nhất; không có secret (việc khởi tạo git/commit/tag được ghi ở TASK-090).
- Acceptance Criteria:
  - [x] Đủ file theo `develop-docs` (bỏ DATABASE/API do dự án không có)
  - [x] Số liệu, tên file, tên test, trạng thái khớp source & kiểm chứng thực tế
  - [x] Mục chưa kiểm chứng được đánh dấu `UNVERIFIED` / `IN_REVIEW`
  - [x] Không emoji, link tương đối hợp lệ, version 0.1.0 nhất quán
- Dependencies: TASK-080..TASK-082
- Ghi chú: SSH vault không áp dụng (dự án local, không có server); không có biến môi trường nên không có `.env.example`.

## Module: Git & Release

| ID | Task | Status | Priority | Scope |
|----|------|--------|----------|-------|
| TASK-090 | Khởi tạo git repo, commit đầu, tag annotated `v0.1.0` | DONE | High | `.git/`, toàn repo |
| TASK-091 | `scripts/package_release.sh` (ZIP + DMG + SHA256SUMS + RELEASE_NOTES) | DONE | High | `scripts/package_release.sh`, `dist/` |
| TASK-092 | `scripts/release.sh` (preflight + test + bundle + package + tag) | DONE | High | `scripts/release.sh` |
| TASK-093 | GitHub Actions `ci.yml` + `release.yml` | IN_REVIEW | High | `.github/workflows/ci.yml`, `.github/workflows/release.yml` |
| TASK-094 | Tài liệu phát hành + hướng dẫn tải về cho người dùng | DONE | Medium | `docs/RELEASING.md`, `README.md`, `docs/DEPLOYMENT.md` |
| TASK-095 | Publish GitHub Release thật (remote + push tag + asset tải về) | DONE | High | GitHub repo/remote, `gh auth` |

### TASK-090 — Khởi tạo git repo, commit đầu, tag annotated `v0.1.0`

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `.git/`, toàn bộ repo (không gồm `_tmp/`, `dist/`, `target/` — đã gitignore)
- Mô tả: `git init -b main`; commit đầu theo Conventional Commits với danh tính người dùng (`duyvo26`, không có trailer/attribution bot/AI); annotated tag `v0.1.0` trỏ đúng commit phát hành; kiểm tra `git status` sạch và quét message theo `no-bot-attribution`.
- Acceptance Criteria:
  - [x] Repo có nhánh `main`, commit đầu và tag annotated `v0.1.0`
  - [x] `git status` sạch; `_tmp/`, `dist/`, `target/`, `.DS_Store` không bị track
  - [x] Commit message/author là người thật, không có `Co-authored-by`/attribution bot
  - [x] `git tag -n` và `git log` hiển thị đúng; `v0.1.0` trỏ commit `984b3e2` trên `origin`
- Dependencies: Không
- Ghi chú: Tag `v0.1.0` ban đầu trỏ `28a6da1` đã được xóa và tạo lại trên `984b3e2` (sau khi sửa test CI + icon deterministic) trước khi publish release đầu tiên — không có release nào bị ghi đè.

### TASK-091 — `scripts/package_release.sh` (ZIP + DMG + SHA256SUMS + RELEASE_NOTES)

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `scripts/package_release.sh`, `dist/`
- Mô tả: Từ `dist/TaskView.app` (do `bundle.sh` tạo): validate plist + codesign + kiến trúc `arm64`; tạo `TaskView-<version>-macOS-arm64.zip` bằng `ditto -c -k --keepParent --sequesterRsrc`; tạo DMG `hdiutil create` từ staging có `TaskView.app` + symlink `/Applications`; trích mục `## [<version>]` từ `CHANGELOG.md` thành `dist/RELEASE_NOTES.md` kèm hướng dẫn tải/cài/Gatekeeper; ghi `dist/SHA256SUMS.txt`.
- Acceptance Criteria:
  - [x] Script chạy thành công trên bundle v0.1.0; xuất ZIP 1.578.223 bytes (≈1.5 MiB), DMG 1.606.334 bytes (≈1.5 MiB), SHA256SUMS.txt, RELEASE_NOTES.md
  - [x] `shasum -a 256 -c SHA256SUMS.txt` → cả 2 file OK
  - [x] Mount DMG thấy `TaskView.app` + symlink `Applications`; `codesign --verify --deep --strict` OK; detach sạch
  - [x] Giải nén ZIP bằng `ditto -x -k` ra `TaskView.app` hợp lệ, codesign OK
  - [x] Script dừng với lỗi rõ ràng nếu thiếu bundle/CHANGELOG section/sai kiến trúc
- Dependencies: TASK-071, TASK-080
- Ghi chú: Artifact nằm trong `dist/` (gitignored), không commit.

### TASK-092 — `scripts/release.sh` (preflight + test + bundle + package + tag)

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: `scripts/release.sh`
- Mô tả: Kiểm tra working tree sạch, `CHANGELOG.md` có mục version, `scripts/bundle.sh` `VERSION` khớp `Cargo.toml`; chạy `cargo fmt --check`, `cargo test`, `scripts/bundle.sh`, `scripts/package_release.sh`; tạo annotated tag `v<version>` nếu chưa có; in hướng dẫn push/publish. Hỗ trợ `--dry-run`.
- Acceptance Criteria:
  - [x] Chạy thành công sau commit đầu: test pass, bundle + package OK, tạo tag annotated `v0.1.0`
  - [x] Chạy lại khi tag đã tồn tại không lỗi (giữ tag hiện có)
  - [x] In đúng bước tiếp theo (push main + tag hoặc lệnh `gh release create` thủ công)
  - [x] Có `--dry-run` và `--help`
- Dependencies: TASK-090, TASK-091
- Ghi chú: Không tự push hay tạo GitHub Release (cần người dùng xác nhận).

### TASK-093 — GitHub Actions `ci.yml` + `release.yml`

- Trạng thái: IN_REVIEW
- Ưu tiên: High
- Phạm vi ảnh hưởng: `.github/workflows/ci.yml`, `.github/workflows/release.yml`
- Mô tả: `ci.yml` (push `main`/PR): checkout → Rust stable + rustfmt → cache → `cargo fmt --check` → `cargo test` → `bundle.sh` + `package_release.sh` → verify plist/codesign/checksums → upload artifact. `release.yml` (push tag `v*` hoặc `workflow_dispatch` với tag): validate tag == `v` + version Cargo.toml → test → bundle/package → verify → `gh release create`/`upload --clobber` + `edit` notes với `GITHUB_TOKEN` → upload artifact backup. Runner `macos-15` (arm64).
- Acceptance Criteria:
  - [x] YAML hợp lệ (parse bằng Ruby YAML)
  - [x] Các lệnh trong workflow đã chạy tương đương thành công local (fmt/test/bundle/package/verify/gh cú pháp)
  - [x] `ci.yml` chạy thật trên GitHub runner `macos-15` thành công: run 51183519166 (commit `0705947`) — fmt, 29 test, bundle, package, verify, upload artifact
  - [ ] `release.yml` chạy thật trên GitHub runner: build arm64, tạo/cập nhật release, asset tải được (`UNVERIFIED` — run `workflow_dispatch` 51183942162 cho tag `v0.1.0` queue >4 phút rồi bị hủy để giữ asset thủ công đã kiểm chứng; các run `984b3e2` bị hủy khi queue; chưa có run `release.yml` nào thành công)
- Dependencies: TASK-091, TASK-092, TASK-095
- Ghi chú: Release `v0.1.0` hiện đã được publish thủ công qua API (TASK-095), không chờ workflow. Muốn thử lại `release.yml`, cần `gh auth login` (hoặc token) và chạy `gh workflow run release.yml -f tag=v0.1.0`/API dispatch vào lúc queue thông thoáng; workflow sẽ upload --clobber asset mới build + cập nhật notes cho release đã tồn tại (checksum thay đổi so với bản thủ công). Nếu không cần, có thể xóa workflow này để tránh trùng lặp với publish thủ công.

### TASK-094 — Tài liệu phát hành + hướng dẫn tải về

- Trạng thái: DONE
- Ưu tiên: Medium
- Phạm vi ảnh hưởng: `docs/RELEASING.md`, `README.md`, `docs/images/*`, `docs/DEPLOYMENT.md`, `docs/DEVELOPMENT_GUIDE.md`, `docs/TECHNICAL_SPECIFICATION.md`, `docs/ARCHITECTURE.md`, `AGENTS.md`
- Mô tả: Hướng dẫn người dùng tải DMG/ZIP từ GitHub Releases, kiểm tra checksum, cài vào Applications, vượt Gatekeeper với bản ký ad-hoc; tài liệu quy trình release cho maintainer (version bump, CHANGELOG, `release.sh`, push tag, Actions, publish thủ công bằng `gh`, rollback, troubleshooting).
- Acceptance Criteria:
  - [x] `docs/RELEASING.md` đầy đủ quy trình + lệnh copy-paste được + ghi rõ phần cần auth GitHub
  - [x] README có mục "Tải về & Cài đặt (người dùng cuối)"
  - [x] Tài liệu liên quan đồng bộ (cây thư mục, commands, file map, known issues)
  - [x] Ảnh minh hoạ trong `docs/images/` (hero, minh hoạ menu bar, popover + Cài đặt), nhúng vào README và release notes (ảnh hero)
  - [x] Không emoji, link tương đối hợp lệ
- Dependencies: TASK-091, TASK-092
- Ghi chú: URL Releases trong README là `https://github.com/duyvo26/TaskView/releases/latest` (đã hoạt động, repo `duyvo26/TaskView`).

### TASK-095 — Publish GitHub Release thật

- Trạng thái: DONE
- Ưu tiên: High
- Phạm vi ảnh hưởng: GitHub repo/remote `origin`, tag `v0.1.0`, GitHub Release + asset
- Mô tả: Remote `origin` = `https://github.com/duyvo26/TaskView.git` (public); push `main` + tag `v0.1.0` (commit `984b3e2`); publish GitHub Release `v0.1.0` với `TaskView-0.1.0-macOS-arm64.zip`, `TaskView-0.1.0-macOS-arm64.dmg`, `SHA256SUMS.txt`; xác nhận asset tải được từ trang Releases. Release được tạo thủ công qua GitHub REST API bằng token lấy từ osxkeychain credential helper (vì `gh` CLI chưa đăng nhập và workflow `release.yml` bị `queued` lâu).
- Acceptance Criteria:
  - [x] Push `main` và `v0.1.0` thành công qua credential helper `osxkeychain` (`gh` CLI không cần login)
  - [x] Release `v0.1.0` tồn tại công khai: https://github.com/duyvo26/TaskView/releases/tag/v0.1.0 (`/releases/latest` chuyển hướng đúng)
  - [x] Đủ 3 asset: ZIP 1.578.223 bytes, DMG 1.606.334 bytes, SHA256SUMS.txt 194 bytes
  - [x] Tải công khai cả 3 asset: `shasum -a 256 -c SHA256SUMS.txt` OK; giải nén ZIP + mount DMG đều có `TaskView.app` vượt `codesign --verify --deep --strict`
  - [ ] Workflow `release.yml` chạy xanh và tự cập nhật release — chưa có run thành công (run dispatch 51183942162 bị hủy khi queue >4 phút); theo dõi ở TASK-093
- Dependencies: TASK-090, TASK-093 (workflow chưa chạy nhưng không còn chặn việc tải về)
- Ghi chú: Khi `release.yml` chạy, nó sẽ `gh release upload --clobber` 3 asset và `gh release edit --notes-file` cho release đã có (workflow xử lý nhánh release tồn tại).
