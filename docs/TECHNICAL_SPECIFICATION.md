# TaskView 0.1.0 — Technical Specification

Tài liệu mô tả chính xác hành vi kỹ thuật của TaskView 0.1.0 theo source code hiện tại: metric & công thức, ngưỡng màu, định dạng menu bar/popover, menu chuột phải, cửa sổ Cài đặt, file cấu hình JSON, CLI, launch-at-login, sleep/wake, ngân sách hiệu năng và giới hạn. Các giá trị được đối chiếu với `src/app/render.rs`, `src/app/panels.rs`, `src/app/title.rs`, `src/app/delegate.rs`, `src/settings.rs`, `src/cli.rs`, `src/sampler/*`, `src/sys/*`.

## 1. Tính năng

- **CPU**: % tổng, % từng logical core, số P-core/E-core (từ sysctl).
- **RAM**: % đã dùng, App/Wired/Compressed/Cache, Swap (used/total), mức áp lực bộ nhớ.
- **GPU**: % utilization (headline), % renderer, bộ nhớ GPU (in use/alloc), model, số core.
- **Nhiệt độ**: CPU die avg/max (headline), danh sách toàn bộ cảm biến IOHID theo nhóm; GPU avg là best-effort.
- **Menu bar**: hai kiểu hiển thị Đầy đủ/Gọn; icon riêng cho từng tham số; tô màu theo ngưỡng (bật/tắt).
- **Popover chi tiết**, **menu chuột phải**, **cửa sổ Cài đặt** (mỗi tham số có icon riêng + switch), lưu JSON, **khởi động cùng hệ thống** qua SMAppService.
- **CLI**: `--help`, `--version`, `--dump [SECONDS]`, `--login [status|on|off]`.

## 2. Định nghĩa metric & công thức

### CPU (`src/sys/mach.rs`, `src/sampler/cpu.rs`)

- Nguồn: `host_processor_info(mach_host_self(), PROCESSOR_CPU_LOAD_INFO, ...)` → mảng tick `i32` (USER=0, SYSTEM=1, IDLE=2, NICE=3) cho từng logical core; giải phóng bằng `vm_deallocate`.
- Delta từng core dùng `wrapping_sub` trên `u32` (an toàn khi bộ đếm tràn/wrap).
- `per_core_pct = Δbusy / (Δbusy + Δidle) × 100`, clamp `0..=100`; `total_pct` tính từ **tổng delta** của tất cả core (không phải trung bình các %). Frame đầu tiên (chưa có baseline) = 0 %. Core không có tick nào trong khoảng = 0 %.
- P/E: sysctl `hw.perflevel0.logicalcpu` (P) và `hw.perflevel1.logicalcpu` (E); máy test = 2P/4E. Nếu `perflevel1` không có (ví dụ Intel) → `p_cores = 0`, UI chỉ hiện tổng số core. `CpuStats::p_core_avg()` / `e_core_avg()` lấy trung bình `p_cores` phần tử đầu / phần còn lại của `per_core_pct`.

### RAM (`src/sys/mach.rs`, `src/sampler/memory.rs`)

| Thành phần | Công thức / nguồn |
|---|---|
| `page_size` | `host_page_size` (máy test: 16384 bytes; không dùng hằng 4096) |
| `total_bytes` | sysctl `hw.memsize` |
| `used_pages` | `active + inactive + speculative + wire + compressor − purgeable − external` (saturating) |
| `used_bytes` | `used_pages × page_size` |
| `wired_bytes` | `wire_count × page_size` |
| `compressed_bytes` | `compressor_page_count × page_size` |
| `app_bytes` | `used_bytes − wired_bytes − compressed_bytes` (saturating) |
| `cached_bytes` | `(external_page_count + purgeable_count) × page_size` |
| `swap_total_bytes`, `swap_used_bytes` | sysctl `vm.swapusage` (`xsw_usage.xsu_total`, `xsu_used`) |
| `pressure_level` | sysctl `kern.memorystatus_vm_pressure_level`: 1 Normal, 2 Warning, 4 Critical, khác → Unknown |

Công thức `used` được kiểm chứng khớp với `PhysMem` của `top` trên máy test (khoảng 6.45–7.6 GB / 8 GB tùy thời điểm).

### GPU (`src/sys/iokit.rs`, `src/sampler/gpu.rs`)

- Service: `IOServiceGetMatchingService(0, IOServiceMatching("IOAccelerator"))` (máy test: `AGXAcceleratorG17P`), giữ handle suốt vòng đời sampler.
- Static (đọc một lần): `model` (CFString, `Apple A18 Pro`), `gpu-core-count` (CFNumber, 5).
- Mỗi frame: đọc property `PerformanceStatistics` (CFDictionary) và các khóa:
  - `Device Utilization %` → `GpuStats::utilization_pct` (clamp 0–100; giá trị headline).
  - `Renderer Utilization %` → `renderer_pct`.
  - `In use system memory` → `in_use_memory_bytes`.
  - `Alloc system memory` → `alloc_memory_bytes`.
- Số được đọc bằng `CFNumberGetValue` với `kCFNumberDoubleType`. Nếu property trả NULL, mở lại service một lần rồi đọc lại; nếu vẫn thất bại → `None` cho frame đó.

### Nhiệt độ (`src/sys/iohid.rs`, `src/sampler/sensors.rs`)

- Client: `IOHIDEventSystemClientCreate(NULL)` + `IOHIDEventSystemClientSetMatching` với dictionary `{ PrimaryUsagePage: 0xff00, PrimaryUsage: 5 }`. **Không** dùng `IOHIDEventSystemClientCreateSimpleClient` (trả event NULL trên macOS 26).
- `IOHIDEventSystemClientCopyServices` → mảng service; đọc tên `Product` một lần (`PMU tdie1..7`, `PMU tdev1..5`, `PMU2 tdev1..4`, `PMU2 TR1e..4e`, `PMU tcal`, `PMU2 tcal`, `gas gauge battery` ×4, `Charger TQ0j`, `Charger TQ0d`, `NAND CH0 temp` — 29 cảm biến trên máy test).
- Mỗi lần đọc: `IOHIDServiceClientCopyEvent(service, 15, 0, 0)` → `IOHIDEventGetFloatValue(event, 15 << 16)` (°C) → giải phóng event. Không cần sudo.
- Phân loại theo tên (heuristic): `PMU tdie*` → `TempGroup::CpuDie`; tên chứa `GPU` hoặc bắt đầu bằng `PMU2 TR` → `TempGroup::Gpu`; còn lại → `TempGroup::Other`.
- Giá trị dùng để tính trung bình/max: chỉ khi `10 < t <= 120`. `celsius: Option<f32>` lưu giá trị đọc được (finite, > 0) hoặc `None` nếu event NULL/không hợp lệ.
- `cpu_avg_c` = trung bình các cảm biến CpuDie hợp lệ; `cpu_max_c` = max; `gpu_avg_c` = trung bình nhóm Gpu (best-effort; máy test không có cảm biến tên GPU riêng, nhóm này gồm `PMU2 TR*e`, ≈37 °C; GPU load thực nghiệm làm tăng `tdie2`/`tdie4` khoảng 2.7 °C).
- **Throttling** (`TempSampler::sample(temp_interval_ms, full_temps)`):
  - Lần gọi đầu tiên luôn đọc **toàn bộ** cảm biến (bất kể `full_temps`).
  - Sau đó, khi `now − lần đọc gần nhất ≥ temp_interval_ms` (mặc định 3000 ms; `0` = mỗi frame):
    - Nếu `full_temps = true` (popover mở hoặc `--dump`): đọc toàn bộ cảm biến.
    - Ngược lại: chỉ đọc subset `CpuDie` + `Gpu`; các cảm biến `Other` giữ giá trị cached.
  - Giữa các lần đọc, `TempStats` được trả từ cache (cùng `sensors`, cùng giá trị).
  - Chi phí đo: 1.3–4.7 ms/cảm biến; 7 cảm biến tdie ≈ 17 ms; 29 cảm biến ≈ 100 ms.
- Nếu không tạo được client hoặc không có service → `Snapshot.temps = None` (không panic).

## 3. Quy tắc ngưỡng màu

| Ngưỡng | Mặc định | Áp dụng |
|---|---|---|
| `warn_pct` | 70 | CPU, RAM, GPU: `pct ≥ warn_pct` → `systemOrange` |
| `crit_pct` | 85 | CPU, RAM, GPU: `pct ≥ crit_pct` → `systemRed` (ưu tiên hơn warn) |
| `warn_temp_c` | 80 °C | Nhiệt độ headline (CPU die avg): `≥ warn_temp_c` → `systemOrange` |
| `crit_temp_c` | 95 °C | Nhiệt độ headline: `≥ crit_temp_c` → `systemRed` |

- RAM: `tier = max(tier_theo_% , tier_theo_pressure)` với pressure 2 → Warn, 4 → Crit.
- Bình thường → `NSColor.labelColor` (màu động theo light/dark).
- `colorize = false` → mọi tier trở về Normal (không tô màu).
- Các ngưỡng **không** có control trong GUI/CLI; chỉ có thể sửa tay trong `settings.json` (được `sanitize` khi load/lưu). Giá trị cảm biến thô không hợp lệ vẫn được liệt kê trong popover nhưng không tham gia trung bình/max.

## 4. Menu bar (status bar)

Font: monospaced digit 12.5, weight medium. Mỗi đoạn metric gồm **icon 16 pt** (NSTextAttachment, bounds `(0, -3.5, 16, 16)`) + khoảng trắng + text; các đoạn cách nhau hai dấu cách. Icon được tô sẵn trắng (menu bar tối) hoặc đen (menu bar sáng) theo `effectiveAppearance`; khi appearance đổi, title được rebuild.

| Kiểu | CPU | RAM | GPU | Nhiệt độ |
|---|---|---|---|---|
| **Full** (mặc định) | `[cpu] CPU 42%` | `[ram] RAM 75%` | `[gpu] GPU 25%` | `[thermo] 65°C` |
| **Compact** | `[cpu] 42%` | `[ram] 75%` | `[gpu] 25%` | `[thermo] 65°C` |

- Giá trị % làm tròn 0 chữ số thập phân (`{:.0}%`); nhiệt độ `{:.0}°C`.
- Nguồn không khả dụng (`None`) → text `--` (ví dụ `CPU --`, `GPU --`, `--` cho nhiệt độ), màu `labelColor`.
- Metric bị tắt (`show_* = false`) không xuất hiện. `sanitize` đảm bảo luôn còn ít nhất một metric.
- Title chỉ được tạo lại khi khóa `(text từng đoạn + tier từng đoạn + appearance)` thay đổi; giữa các frame không đổi thì không gọi `setAttributedTitle`.

## 5. Popover dashboard (click trái, 364 × 500 pt, transient, không animation)

| Khối | Nội dung / định dạng chính xác |
|---|---|
| Tiêu đề mỗi khối | Icon 16 pt + tên khối (`CPU`, `RAM`, `GPU`, `Nhiệt độ`) font 13 semibold; giá trị lớn căn phải (rộng 150 pt, mono semibold 13.5) màu theo tier |
| **CPU** | Giá trị `{:.0}%`; dòng phụ: `P-cores {p:.0}% · E-cores {e:.0}% · {n} cores` (nếu biết P/E), hoặc `{n} cores`, hoặc `CPU không khả dụng`; 6 thanh ngang C1–C6 (2 cột × 3 hàng, `NSProgressIndicator` bar, max 100) theo `per_core_pct[0..min(6, n)]`; thanh không có dữ liệu bị ẩn |
| **RAM** | Giá trị `{:.0}%`; thanh ngang 332 pt; 3 dòng: `Đã dùng {used} / {total} ({pct:.0}%)`; `App {app} · Wired {wired} · Comp {compressed} · Cache {cached}`; `Swap {used} / {total} ({swap_pct:.0}%) · Áp lực: {Normal\|Warning\|Critical\|Unknown}` |
| **GPU** | Giá trị `{:.0}%`; dòng 1: `Renderer {pct:.0%\|n/a} · Bộ nhớ GPU {in_use} / {alloc}` (nếu chỉ có in-use thì chỉ in in-use; thiếu cả hai → `n/a`); dòng 2: `{model} · {cores} cores` hoặc `GPU không xác định` |
| **Nhiệt độ** | Giá trị `{cpu_avg:.0}°C`; dòng phụ: `Max {cpu_max:.1}°C · {die} cảm biến CPU die · {total} tổng`; báo cáo cảm biến chia nhóm `CPU die:`, `GPU (ước lượng):`, `Khác:`, mỗi mục `{name} {celsius:.1}°` hoặc `{name} n/a`, ngăn bằng ` · `, tự xuống dòng ở 56 ký tự (dòng tiếp theo thụt 2 dấu cách), font 10 |
| Footer | `TaskView 0.1.0 · duyvo26` (font 10) + nút `Cài đặt…` (bên phải) |

- Nguồn `None`: CPU hiển thị `--` + `CPU không khả dụng` + ẩn thanh core; RAM `--` + `RAM không khả dụng`; GPU `--` + `GPU không khả dụng`; nhiệt độ `--` + `Không đọc được cảm biến nhiệt độ`.
- Đơn vị byte: nhị phân với nhãn GB/MB/KB (`1024³`, `1024²`, `1024`), 2 chữ số cho GB, 1 cho MB.
- Mở popover → `SampleOptions.full_temps = true` + refresh ngay; đóng (`popoverDidClose:`) → `full_temps = false`. Nội dung popover chỉ được cập nhật khi popover đang mở; mở lại luôn dùng snapshot mới nhất.
- `TempStats.gpu_avg_c` có trong snapshot và CLI `--dump`, nhưng popover không có dòng GPU avg riêng — nhóm `GPU (ước lượng)` trong danh sách cảm biến thể hiện các giá trị đó.

## 6. Menu chuột phải (NSMenu dựng mới mỗi lần mở, `autoenablesItems = false`)

```text
[x] CPU
[x] RAM
[x] GPU
[x] Nhiệt độ
--------------
Kiểu hiển thị >  [x] Đầy đủ   [ ] Gọn
Làm mới mỗi >    0.5 giây / 1 giây / 2 giây / 5 giây  ([x] theo refresh_ms)
[x] Tô màu theo ngưỡng
--------------
Cài đặt…            (⌘,)
Giới thiệu TaskView
Thoát TaskView      (⌘Q)
```

- Item metric: tag 0..3 (CPU, RAM, GPU, Nhiệt độ), action `toggleMetric:`, trạng thái check theo `show_*`. Tag `setStyle:` (0 = Đầy đủ, 1 = Gọn); `setIntervalMs:` (tag = chỉ số trong `[500, 1000, 2000, 5000]`); `toggleColorize:`; `openSettings:`; `showAbout:` (NSAlert: tên, phiên bản, tác giả duyvo26, mô tả); `quit:` (`NSApplication.terminate`).
- Thay đổi từ menu đi qua cùng pipeline với cửa sổ Cài đặt (sanitize → lưu JSON → áp dụng → reschedule timer → rebuild title → sync controls).

## 7. Cửa sổ Cài đặt (NSPanel 400 × 470 pt, tạo một lần lúc launch)

- Tiêu đề `Cài đặt TaskView` (15 semibold); phụ đề `Phiên bản 0.1.0 · Tác giả duyvo26` (10.5 secondary). Window style `Titled | Closable`, `releasedWhenClosed = false`; đóng chỉ ẩn (`orderOut`), mở lại bằng `Cài đặt…`.
- **HIỂN THỊ TRÊN THANH TRẠNG THÁI**: 4 hàng cho CPU, RAM, GPU, Nhiệt độ. Mỗi hàng: icon riêng 16 pt (template, `contentTintColor = labelColor`), tiêu đề (12.5 medium), mô tả (10.5 secondary), `NSSwitch` (tag 0..3, action `metricSwitchChanged:`). Bật/tắt gọi `Metric::set_enabled` → `persist_and_apply()`.
- **KIỂU HIỂN THỊ & LÀM MỚI**:
  - `NSPopUpButton` kiểu hiển thị: `Đầy đủ (CPU 12%)` (index 0) / `Gọn (icon + số)` (index 1), action `styleChanged:`.
  - `NSPopUpButton` tần suất: `0.5 giây`, `1 giây`, `2 giây`, `5 giây` ứng với `[500, 1000, 2000, 5000]` ms, action `intervalChanged:`.
  - `NSSwitch` `Tô màu theo ngưỡng` (tag 4, action `colorizeSwitchChanged:`).
- **HỆ THỐNG**: `NSSwitch` `Khởi động cùng hệ thống` (tag 5, action `loginSwitchChanged:`) + dòng trạng thái (10.5 secondary, 2 dòng, rộng 360 pt) lấy từ `launch::status_text()` hoặc thông báo lỗi `Không thể thay đổi: <error>` (cắt còn 120 ký tự, thêm `…`).
- **Footer**: `TaskView 0.1.0 · duyvo26` + nút `Đóng` (action `closeSettings:`).
- **Pipeline mỗi thay đổi** (`persist_and_apply`): `Settings::sanitize()` → `save()` JSON atomic → `SamplerHandle::set_options(SampleOptions { interval_ms = refresh_ms, temp_interval_ms, full_temps = popover_open })` → hủy và tạo lại `NSTimer` theo `refresh_ms` → xóa khóa title để rebuild → `refresh(true)` → `SettingsUi::sync` đẩy lại toàn bộ trạng thái control (kể cả khi `sanitize` sửa giá trị, ví dụ bật lại CPU khi tắt hết metric).

## 8. Settings JSON

Đường dẫn: `~/Library/Application Support/TaskView/settings.json`. `Settings::load()`: file thiếu/hỏng → `Settings::default()`; đọc được → `sanitize()`. `Settings::save()`: clone → `sanitize()` → `serde_json::to_string_pretty` → ghi `settings.json.tmp` cùng thư mục → `rename`.

```json
{
  "show_cpu": true,
  "show_ram": true,
  "show_gpu": true,
  "show_temp": true,
  "launch_at_login": false,
  "style": "full",
  "refresh_ms": 1000,
  "temp_interval_ms": 3000,
  "colorize": true,
  "warn_pct": 70.0,
  "crit_pct": 85.0,
  "warn_temp_c": 80.0,
  "crit_temp_c": 95.0
}
```

Thiếu field → dùng mặc định của field đó (`#[serde(default)]`); field lạ bị bỏ qua. Field không có trong GUI: `temp_interval_ms`, `warn_pct`, `crit_pct`, `warn_temp_c`, `crit_temp_c`.

### Quy tắc `sanitize` (đúng theo `src/settings.rs`)

| Quy tắc | Chi tiết |
|---|---|
| `refresh_ms` | Clamp `500..=5000`, sau đó snap về giá trị gần nhất trong `[500, 1000, 2000, 5000]` |
| `temp_interval_ms` | Clamp `1000..=30000` |
| `warn_pct`, `crit_pct` | `warn_pct` clamp `1..=99`; `crit_pct` clamp `(warn_pct + 1)..=100` |
| `warn_temp_c`, `crit_temp_c` | `warn_temp_c` clamp `20..=140`; `crit_temp_c` clamp `(warn_temp_c + 1)..=150` |
| Ít nhất một metric | Nếu `show_cpu`, `show_ram`, `show_gpu`, `show_temp` đều `false` → đặt `show_cpu = true` |
| `launch_at_login` | Chỉ được ghi bằng trạng thái thực tế `launch::is_enabled()` sau mỗi lần toggle (GUI) |

## 9. CLI (`src/cli.rs`)

| Lệnh | Hành vi | Exit code |
|---|---|---|
| `TaskView` (không đối số) | `try_run` trả `None` → `app::run()` mở UI menu bar | — |
| `--help`, `-h` | In hướng dẫn (tên, phiên bản, tác giả duyvo26, các lệnh) | 0 |
| `--version`, `-V` | In `TaskView 0.1.0` | 0 |
| `--dump` | Mặc định 1 giây, dùng `Sampler::new()` trực tiếp với `interval_ms: 1000`, `temp_interval_ms: 0`, `full_temps: true`; mỗi frame cách 1 giây (không sleep sau frame cuối) | 0 |
| `--dump SECONDS` | `SECONDS` là số nguyên `1..=3600`; `0`/không phải số → lỗi stderr; `> 3600` → lỗi stderr | 0 / 2 |
| `--login` hoặc `--login status` | In `launch::status_text()` + `bundled_app: yes\|no` | 0 |
| `--login on` | `SMAppService` register; thành công in trạng thái mới (`Đang bật — TaskView sẽ tự khởi động khi đăng nhập`); lỗi → stderr `TaskView: could not enable launch at login: <error>` | 0 / 1 |
| `--login off` | Unregister; thành công in `Đang tắt`; lỗi → stderr `TaskView: could not disable launch at login: <error>` | 0 / 1 |
| `--login <khác>` | stderr `TaskView: --login expects status, on or off` | 2 |
| Đối số lạ | stderr `TaskView: unknown argument \`<arg>\`` + gợi ý `--help` | 2 |

### Định dạng frame `--dump`

```text
[frame 1]
  CPU: 0.0%  cores(6): 0.0 0.0 0.0 0.0 0.0 0.0  p_cores: 2
  RAM: 6.45 GB / 8.00 GB (80.6%)  app 2.11 GB  wired 2.11 GB  compressed 2.23 GB  cached 1.01 GB  swap 13.43 GB / 14.00 GB (95.9%)  pressure Normal
  GPU: 25%  renderer 25%  in use 287.8 MB  alloc 2.65 GB  Apple A18 Pro (5 cores)
  TEMP: CPU avg 65.1 C  max 68.3 C  GPU avg 37.3 C  (29 sensors)
    PMU tdie7                   64.63 C  [CpuDie]
    ...
```

- Frame 1 luôn có CPU 0.0% (chưa có baseline delta); frame 2 trở đi phản ánh tải thật.
- Nguồn `None` → dòng tương ứng in `n/a`. Tên cảm biến và giá trị lấy từ lần đọc đầy đủ (vì `temp_interval_ms: 0` và `full_temps: true`).
- Giá trị đo thực tế trên máy test: RAM ≈ 6.45–6.77 GB / 8.00 GB (80–85%), swap ≈ 9.8–13.4 / 11–14 GB, pressure Normal/Warning; GPU 20–25% (renderer tương đương), in-use ≈ 250–290 MB, alloc ≈ 2.0–2.65 GB, model `Apple A18 Pro` (5 cores); nhiệt độ CPU avg ≈ 65–67 °C, max ≈ 69 °C, GPU avg ≈ 37 °C, 29 cảm biến.

## 10. Khởi động cùng hệ thống (`src/app/launch.rs`)

- Dùng `objc2-service-management`: `SMAppService::mainAppService()` → `status()`, `registerAndReturnError()`, `unregisterAndReturnError()`.
- `is_enabled()` = `Enabled` hoặc `RequiresApproval`.
- `status_text()`:
  - `Enabled`: `Đang bật — TaskView sẽ tự khởi động khi đăng nhập`
  - `RequiresApproval`: `Đang chờ phê duyệt trong Cài đặt Hệ thống › Đăng nhập`
  - `NotRegistered`: `Đang tắt`
  - Khác (`NotFound`...): nếu đang chạy trong bundle → `Đang tắt — bật để TaskView tự khởi động cùng hệ thống`; nếu không → `Chỉ hoạt động khi chạy TaskView.app (bản .app đã đóng gói)`
- `set_enabled(true)`: nếu đã `Enabled`/`RequiresApproval` → `Ok(())`; ngược lại gọi `registerAndReturnError`. `set_enabled(false)`: gọi `unregisterAndReturnError`; nếu lỗi nhưng trạng thái hiện tại đã là `NotRegistered` → `Ok(())`.
- Đã kiểm chứng trên bundle `dist/TaskView.app` bằng CLI: ban đầu `bundled_app: yes` + "Đang tắt — bật để TaskView tự khởi động cùng hệ thống"; `on` → "Đang bật — …" (exit 0), status `Enabled`; `off` → "Đang tắt" (exit 0). Raw dev binary: `on` → lỗi `The operation couldn't be completed. Invalid argument` (exit 1), không crash.
- Trong GUI (`loginSwitchChanged:`): gọi `launch::set_enabled(wanted)`, đọc lại `launch::is_enabled()`, lưu `settings.launch_at_login = actual`, cập nhật dòng trạng thái (hoặc `Không thể thay đổi: <lỗi>`) và đặt switch về `actual`.
- Đường GUI (bấm switch) là `UNVERIFIED` — chỉ CLI được kiểm chứng thực tế.

## 11. Sleep / Wake

- `AppDelegate` đăng ký qua `NSWorkspace.sharedWorkspace().notificationCenter()`: `workspaceWillSleep:`, `screensDidSleep:` → `sampler.pause()`; `workspaceDidWake:`, `screensDidWake:` → `sampler.resume()`, xóa khóa title, `refresh(true)`.
- Cơ chế thread: `Pause` làm thread block trên `recv()` (không sample); `Resume` đánh thức, gọi `reset_baselines()` (xóa baseline CPU + timer/cache nhiệt độ) rồi sample ngay: frame CPU kế tiếp = 0 %, lần đọc nhiệt độ kế tiếp là full read.
- `applicationWillTerminate:` gọi `sampler.stop()`.
- Trạng thái: logic đã được đọc/review trong code; chu trình ngủ/thức thật trên máy là `UNVERIFIED` (chưa test bằng cách cho máy ngủ).

## 12. Threading, đồng bộ & dedupe

- Một thread duy nhất `taskview-sampler` (tạo bằng `thread::Builder`), nhận lệnh qua `std::sync::mpsc::channel`: `SetOptions`, `Pause`, `Resume`, `Shutdown`. Sau mỗi frame, thread chờ `recv_timeout` tới deadline `interval_ms` (clamp `100..=10_000`); `SetOptions` đặt lại deadline; `Pause`/`Shutdown` phản hồi ngay.
- Callback (chạy trên sampler thread): `*shared.snapshot.lock() = Some(snapshot); shared.serial.fetch_add(1, Release);`. Main thread: `serial.load(Acquire)`.
- `NSTimer` trên main run loop (interval = `refresh_ms`): mỗi tick, `refresh(false)`:
  - Kiểm tra `status_bar_is_dark()` qua `button.effectiveAppearance()`; nếu appearance đổi → xóa khóa title.
  - Nếu serial không đổi và appearance không đổi → bỏ qua toàn bộ (không đụng UI).
  - Ngược lại đọc snapshot mới nhất (clone), rebuild title nếu khóa đổi, cập nhật `PopoverUi::update` nếu `popover_open`.
- Timer được hủy/tạo lại khi `refresh_ms` đổi. Không có async runtime, không busy loop, không shell-out.

## 13. Ngân sách hiệu năng & kết quả đo

| Hạng mục | Mục tiêu | Đo thực tế (máy test) |
|---|---|---|
| Bộ nhớ (top / Activity Monitor) | ≤ 25 MB | 23 MB lúc mới chạy → 21 MB sau 25–40 s (`footprint` phys_footprint 23 → 21 MB; đỉnh khởi động 54 MB) |
| `ps -o rss` | — | Raw binary: 47–51 MB; bundle: 51 MB lúc 6 s → 35 MB sau 40 s (bao gồm shared clean framework pages) |
| CPU | ≤ 0.5 % một core ở 1 s | `top %CPU` 0.0; CPU time +0.05 s / 20 s (raw) và +0.10 s / 40 s (bundle) ≈ 0.25 % một core |
| Binary release | ≤ 3 MB | 507.696 bytes (`target/release/TaskView`), 522.896 bytes trong `.app` (đã ký) |
| Đọc nhiệt độ | không làm tăng CPU đáng kể | 1.3–4.7 ms/cảm biến; 7 tdie ≈ 17 ms; 29 cảm biến ≈ 100 ms (chỉ dùng khi popover mở/`--dump`) |

Các mục tiêu trên đều đạt trong điều kiện đo: `refresh_ms = 1000`, popover đóng, 1 thread sampler; phép đo dùng `top -l 1 -pid <PID> -stats pid,mem,cpu,time`, `ps -p <PID> -o rss=,%cpu=,cputime=`, `footprint -p <PID>`.

## 14. Bảo mật & private API

- Không cần sudo, không shell-out, không đọc/ghi ngoài `~/Library/Application Support/TaskView/settings.json`.
- Dùng API không được Apple đảm bảo ổn định cho bên thứ ba: các biểu tượng IOHID ngoài public header (`IOHIDEventSystemClientCreate`, `SetMatching`, `IOHIDServiceClientCopyEvent`, `IOHIDEventGetFloatValue`) và `IOAccelerator` → `PerformanceStatistics`. Không phù hợp App Store sandbox; có thể thay đổi ở macOS tương lai (khi đó nguồn tương ứng trả `None`, UI hiển thị `--`/`n/a`).
- Bundle chỉ ký **ad-hoc** (`codesign --force --deep --sign -`), không có Developer ID/notarization, không sandbox. `LSMinimumSystemVersion` = 13.0.
- Không có secret, không có biến môi trường, không có kết nối mạng.

## 15. Hạn chế đã biết

| Hạn chế | Chi tiết |
|---|---|
| GPU temp heuristic | Không có cảm biến tên GPU riêng trên máy test; nhóm `PMU2 TR*e` được gắn nhãn "GPU (ước lượng)". Nếu không có cảm biến nhóm Gpu → `gpu_avg_c = None` (CLI in `n/a`; popover không có nhóm GPU). |
| Ngưỡng & `temp_interval_ms` | Có trong JSON + sanitize nhưng chưa có control trong GUI/CLI; sửa tay trong file JSON. |
| Tối đa 6 thanh core | Popover vẽ cố định C1–C6; máy có > 6 logical core sẽ không hiển thị các core thừa. Máy có < 6 core: thanh thiếu bị ẩn. |
| GPU static info | `model` và `gpu-core-count` chỉ đọc một lần lúc mới tạo `GpuSource`. |
| Notch / nhiều màn hình | Chưa kiểm chứng edge case; trên màn hình có notch, title dài có thể bị che nếu menu bar quá hẹp — người dùng có thể chuyển kiểu Gọn hoặc tắt bớt metric. |
| Khung test | Chỉ macOS 26.7.3 / Apple A18 Pro; macOS 13–15 và Intel là `UNVERIFIED`. |
| Ký & phân phối | Ad-hoc signing; copy sang máy khác có thể cần right-click → Open; chưa notarized. |

## 16. Phát hành & phân phối

- **Artifact** (sinh bởi `scripts/package_release.sh` từ `dist/TaskView.app`):
  - `dist/TaskView-<version>-macOS-arm64.zip` — `TaskView.app` nén bằng `ditto -c -k --keepParent --sequesterRsrc` (giữ metadata + chữ ký).
  - `dist/TaskView-<version>-macOS-arm64.dmg` — volume `TaskView <version>` chứa `TaskView.app` + symlink `Applications` (để kéo-thả), nén UDZO bằng `hdiutil create`.
  - `dist/SHA256SUMS.txt` — SHA-256 của ZIP và DMG (`shasum -a 256 -c SHA256SUMS.txt`).
  - `dist/RELEASE_NOTES.md` — mục `## [<version>]` trích từ `CHANGELOG.md` + hướng dẫn tải/cài/Gatekeeper.
- **Release local**: `scripts/release.sh [--dry-run]` kiểm tra working tree sạch + version khớp (`Cargo.toml`, `scripts/bundle.sh`, `CHANGELOG.md`), chạy `cargo fmt --check`, `cargo test`, `scripts/bundle.sh`, `scripts/package_release.sh`, tạo annotated tag `v<version>` (không tự push/publish).
- **CI/CD**: `.github/workflows/ci.yml` (push `main`/PR: fmt, test, bundle, package, verify, upload artifact) và `.github/workflows/release.yml` (push tag `v*` hoặc `workflow_dispatch` với input `tag`: validate tag khớp `v<version>`, test, bundle/package, verify plist/codesign/checksums, `gh release create` hoặc `upload --clobber` + `edit` notes bằng `GITHUB_TOKEN`, upload artifact backup). Runner `macos-15` (Apple Silicon/arm64; có Swift cho `gen_icons.swift`).
- **Phân phối**: người dùng tải từ GitHub Releases. Bản phát hành ký ad-hoc, chưa notarize → có thể phải vượt Gatekeeper lần đầu (chuột phải → Open; System Settings → Privacy & Security → Open Anyway; hoặc `xattr -dr com.apple.quarantine /Applications/TaskView.app`).
- **Trạng thái**: packaging local đã kiểm chứng; release `v0.1.0` đã publish tại https://github.com/duyvo26/TaskView/releases/tag/v0.1.0 và đã tải thử công khai (checksum + codesign OK). `ci.yml` đã chạy xanh trên GitHub (run 51183519166, commit `0705947`); `release.yml` chưa có run thành công (queue lâu, run dispatch đã bị hủy để giữ asset thủ công) — `KNOWN_ISSUES.md` ISSUE-011. Chi tiết quy trình: `docs/RELEASING.md`.

Xem thêm: [ARCHITECTURE.md](./ARCHITECTURE.md), [DEVELOPMENT_GUIDE.md](./DEVELOPMENT_GUIDE.md), [DEPLOYMENT.md](./DEPLOYMENT.md), [RELEASING.md](./RELEASING.md), [README.md](../README.md).
