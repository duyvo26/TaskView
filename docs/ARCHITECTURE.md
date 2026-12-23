# Kiến trúc TaskView 0.1.0

Tài liệu này mô tả kiến trúc phần mềm của TaskView: các module, luồng dữ liệu (data flow), vòng đời (lifecycle), nguồn dữ liệu và cơ chế xử lý lỗi/fallback. Mọi thông số đều được đối chiếu với source code hiện tại.

## 1. Tổng quan kiến trúc

TaskView là một ứng dụng native macOS chạy trên nền AppKit (qua `objc2`), không sử dụng async runtime, Electron hay WebView. Toàn bộ việc lấy mẫu hệ thống (sampling) chạy trên một background thread duy nhất; toàn bộ thao tác UI (AppKit) chạy trên main thread.

- **Không shell-out**: không gọi `ioreg`, `vm_stat`, `top`, `ps` hay bất kỳ lệnh hệ thống nào. Mọi dữ liệu lấy trực tiếp qua FFI (`mach`, `IOKit`, `IOHID`, `sysctl`).
- **Không global mutable state** cho sampling; dữ liệu chia sẻ qua `Arc<Mutex<Option<Snapshot>>>` + `AtomicU64` serial (sampler ghi với `Release`, main thread đọc với `Acquire`).
- **Không regex**: phân loại cảm biến bằng so khớp chuỗi đơn giản.

## 2. Sơ đồ module

```mermaid
flowchart TD
    Main["src/main.rs<br/>CLI dispatch"] --> Cli["src/cli.rs"]
    Main --> AppRun["src/app/mod.rs<br/>run()"]

    Cli --> Sampler["src/sampler/mod.rs<br/>Sampler"]
    Cli --> Launch["src/app/launch.rs"]

    AppRun --> Delegate["src/app/delegate.rs<br/>AppDelegate"]
    Delegate --> Panels["src/app/panels.rs<br/>PopoverUi / SettingsUi"]
    Delegate --> Title["src/app/title.rs"]
    Delegate --> Render["src/app/render.rs"]
    Delegate --> Icons["src/app/icons.rs"]
    Delegate --> UI["src/app/ui.rs"]
    Delegate --> Launch

    Delegate --> SamplerHandle["src/sampler/mod.rs<br/>SamplerHandle (thread)"]
    SamplerHandle --> Sampler["Sampler::sample"]
    Sampler --> CpuS["src/sampler/cpu.rs"]
    Sampler --> MemS["src/sampler/memory.rs"]
    Sampler --> GpuS["src/sampler/gpu.rs"]
    Sampler --> TempS["src/sampler/sensors.rs"]

    CpuS --> SysMach
    MemS --> SysMach
    GpuS --> SysIokit["src/sys/iokit.rs"]
    TempS --> SysIohid["src/sys/iohid.rs"]

    SysIokit --> SysCf["src/sys/cf.rs"]
    SysIohid --> SysCf
    Sampler --> Snapshot["src/sampler/snapshot.rs<br/>Snapshot"]
```

## 3. Luồng dữ liệu (Data flow)

1. **Sampler thread**: `SamplerHandle::spawn(options, on_snapshot)` tạo background thread tên `taskview-sampler`. Thread gọi `Sampler::sample` lặp lại theo `interval_ms`.
2. **Chia sẻ snapshot**: sau mỗi lần sample, callback ghi `Snapshot` vào `Arc<Mutex<Option<Snapshot>>>` và tăng `AtomicU64` serial.
3. **Main thread timer**: `NSTimer` (interval = `refresh_ms`) đọc serial trên main thread. Nếu serial và appearance không đổi thì bỏ qua công việc; nếu đổi thì:
   - Cập nhật status title (`app/title.rs`) dựa trên `StatusModel` được build từ `render::build_status`.
   - Cập nhật nội dung popover nếu đang mở (`app/panels.rs` / `app/delegate.rs`).

```text
[sys::*]  --sample-->  [Sampler thread]  --Snapshot-->  [Arc<Mutex<Option<Snapshot>>>]
                                                              |
                                                      [main thread NSTimer]
                                                              |
                                              +---------------+---------------+
                                              v                               v
                                     Status title (title.rs)         Popover (nếu mở)
```

## 4. Threading & vòng đời (Lifecycle)

- **Một background thread duy nhất** (tên `taskview-sampler`) nhận lệnh qua `std::sync::mpsc`:
  - `SetOptions`: cập nhật `SampleOptions` (`interval_ms`, `temp_interval_ms`, `full_temps`).
  - `Pause`: thread block trên `recv` cho đến khi nhận `Resume` hoặc `Shutdown`.
  - `Resume`: đánh thức sampler.
  - `Shutdown`: dừng thread (cũng được gọi trong `Drop` của `SamplerHandle`).
- **Sleep/Wake**: `AppDelegate` đăng ký `NSWorkspace` notifications:
  - `workspaceWillSleep:`, `screensDidSleep:` → `sampler.pause()`.
  - `workspaceDidWake:`, `screensDidWake:` → `sampler.resume()` + force refresh.
  - Khi resume, `reset_baselines()` được gọi để baseline CPU/temp reset: frame CPU tiếp theo sẽ là 0 % và temp thực hiện full read. Runtime thực tế của sleep/wake là `UNVERIFIED` (mới xác nhận bằng code).
- **Dedupe**: main thread chỉ rebuild title khi key (text + tier + appearance) thay đổi.
- **`applicationWillTerminate:`** gọi `sampler.stop()`.

## 5. Bảng nguồn dữ liệu & công thức

| Metric | Nguồn | Công thức / logic |
|---|---|---|
| CPU ticks | `host_processor_info` | Delta tick per-core dùng `wrapping_sub` (an toàn với u32 wrap). Tổng % = tổng delta / tổng tick. Frame đầu = 0 %. |
| CPU core counts | sysctl `hw.perflevel0/1.logicalcpu` | P-core từ perflevel0, E-core từ perflevel1 (trên máy test: P=2, E=4). |
| RAM | `host_statistics64` + `host_page_size` + sysctl | `used_pages = active + inactive + speculative + wire + compressor − purgeable − external`; `used = used_pages × page_size`; `app = used − wired − compressed`; `cached = (external + purgeable) × page_size`; `wired = wire × page_size`; `compressed = compressor × page_size`; `total` từ `hw.memsize`. |
| Swap | sysctl `vm.swapusage` | `swap.total` và `swap.used`. |
| Memory pressure | `kern.memorystatus_vm_pressure_level` | 1 Normal, 2 Warning, 4 Critical, còn lại Unknown. |
| GPU | IORegistry `IOAccelerator` → `PerformanceStatistics` | Các key: `Device Utilization %`, `Renderer Utilization %`, `In use system memory`, `Alloc system memory`; `model`, `gpu-core-count` lấy tĩnh từ service. Retry 1 lần khi stale. |
| Temperature | `IOHIDEventSystemClientCreate` (không dùng `SimpleClient` vì trả NULL trên macOS 26) | Matching `PrimaryUsagePage: 0xff00`, `PrimaryUsage: 5`; service `Product`; event type 15; value field `15 << 16`; hợp lệ khi `10 < t <= 120`. |
| Phân loại sensor | Chuỗi `Product` | `PMU tdie*` → CpuDie; chứa `GPU` hoặc prefix `PMU2 TR*` → Gpu (heuristic); còn lại → Other. |
| Headline temp | `HidSensors::read_headline_subset` / `read_all` | CPU headline = trung bình các CpuDie hợp lệ; `cpu_max_c` = max; `gpu_avg_c` = trung bình nhóm Gpu (best effort). |

### Throttling temperature
- Lần đầu: luôn full read.
- Sau đó mỗi `temp_interval_ms` (mặc định 3000 ms):
  - Full read nếu `full_temps = true` (popover đang mở hoặc chế độ `--dump`).
  - Ngược lại chỉ đọc subset CpuDie + Gpu.
- Giữa các lần đọc, dùng giá trị cached.

## 6. Thiết kế icon tinting trên status bar

Vì attributed title của `NSButton` không tint template image attachment, `src/app/icons.rs`:
- Embed 4 glyph PDF qua `include_bytes!`.
- Load template 16 pt images.
- Tạo sẵn các bộ ảnh pre-tinted cho light/dark theme (`TintedIcons`, `Icons::tinted_for`).
- `src/app/title.rs` dựng attributed string cho từng metric: icon attachment (dùng bộ pre-tinted trắng/đen theo appearance của menu bar, không đổi theo tier) + text + màu chữ theo tier (`labelColor` / `systemOrange` / `systemRed`).

## 7. Pipeline áp dụng Settings

Mọi thay đổi từ GUI (menu chuột phải hoặc cửa sổ Cài đặt) đều theo chuỗi (CLI `--login` chỉ register/unregister login item, không ghi file settings):
1. `Settings::sanitize` (clamp, snap, ràng buộc `crit > warn`, đảm bảo ít nhất 1 metric được hiển thị).
2. Lưu JSON atomically (ghi file tạm + rename) vào `~/Library/Application Support/TaskView/settings.json`.
3. Gửi `SetOptions` cho `SamplerHandle`.
4. Reschedule `NSTimer` theo `refresh_ms`.
5. Force rebuild status title và sync lại controls trên UI.

## 8. Kích thước bố cục (Layout)

| Thành phần | Kích thước | Loại |
|---|---|---|
| Popover | 364 × 500 | `NSPopover` (transient) |
| Settings window | 400 × 470 | `NSPanel` |
| Icon glyph | 18 × 18 pt (PDF template), hiển thị 16 pt | `include_bytes!` |

Popover và Settings được tạo trên main thread. Settings window chỉ tạo một lần và khi đóng sẽ hide thay vì destroy.

## 9. Xử lý lỗi & fallback

- **Nguồn dữ liệu không sẵn sàng** (GPU, temp sensor không có): hiển thị `--`.
- **Settings hỏng hoặc thiếu**: `Settings::load` dùng giá trị mặc định.
- **Khởi động trực tiếp bằng raw binary**: `SMAppService.mainApp` báo lỗi (không có bundle); CLI trả exit code 1, UI hiển thị trạng thái lỗi và trả switch về trạng thái thực tế.
- **FFI**: mọi lời gọi unsafe có SAFETY comment; kết quả null được xử lý thay vì `unwrap`.
- **Sleep/Wake**: pause sampler khi ngủ, resume + reset baseline khi thức.

## 10. File map

| File | Trách nhiệm |
|---|---|
| `src/main.rs` | Entry point, dispatch CLI. |
| `src/cli.rs` | Xử lý đối số, format frame cho `--dump`. |
| `src/settings.rs` | `Settings`, `sanitize`, load/save tệp cấu hình. |
| `src/sys/cf.rs` | CoreFoundation FFI tối thiểu, `CfOwned` RAII. |
| `src/sys/mach.rs` | CPU ticks, RAM, swap, pressure, core counts. |
| `src/sys/iokit.rs` | GPU stats qua `IOAccelerator`. |
| `src/sys/iohid.rs` | Nhiệt độ qua `IOHID`. |
| `src/sampler/*` | Sample logic, `Snapshot`, thread handle. |
| `src/app/mod.rs` | Khởi tạo `NSApplication`, chạy main loop. |
| `src/app/delegate.rs` | `AppDelegate`: status item, popover, window, timer, notifications. |
| `src/app/render.rs` | Logic thuần: `Metric`, `Tier`, `StatusModel`, format popover. |
| `src/app/icons.rs` | Load và tint icon sets. |
| `src/app/title.rs` | Dựng attributed status title. |
| `src/app/ui.rs` | Helper xây dựng AppKit. |
| `src/app/panels.rs` | PopoverUi và SettingsUi. |
| `src/app/launch.rs` | `SMAppService` wrapper. |
| `scripts/package_release.sh` | Đóng gói ZIP, DMG, SHA256SUMS.txt, RELEASE_NOTES.md từ `dist/TaskView.app`. |
| `scripts/release.sh` | Quy trình release local: preflight, fmt, test, bundle, package, annotated tag `v<version>`. |
| `.github/workflows/ci.yml`, `.github/workflows/release.yml` | CI (fmt/test/bundle/package) và phát hành GitHub Release khi push tag `v*` hoặc `workflow_dispatch`. |
| `docs/RELEASING.md` | Hướng dẫn phát hành, publish bằng `gh`, rollback, xử lý sự cố. |
| `docs/images/*.jpg` | Ảnh minh hoạ giao diện dùng cho README, release notes và bài giới thiệu (hero, menu bar, popover + Cài đặt). |

Xem thêm: [TECHNICAL_SPECIFICATION.md](./TECHNICAL_SPECIFICATION.md), [DEVELOPMENT_GUIDE.md](./DEVELOPMENT_GUIDE.md), [DEPLOYMENT.md](./DEPLOYMENT.md), [RELEASING.md](./RELEASING.md).
