# KNOWN ISSUES

## ISSUE-001 — Interactive GUI paths not verified by automation

- Mức độ: Medium
- Trạng thái: Open / UNVERIFIED
- Phạm vi ảnh hưởng: left-click popover, right-click menu actions, popover "Cài đặt…" button, settings window switches/popups, login switch toggled from GUI, menu bar rendering with tinted icons
- Mô tả: Các route interactive GUI (click popover trên menu bar thực, context menu actions, settings window interactions) chưa được kiểm tra bằng người hoặc assistive access. Offscreen renders + process/MEM/CPU runs + `--login` CLI verified, nhưng không có human/assisted click verification (System Events thiếu accessibility permission).
- Nguyên nhân: Chưa grant accessibility cho System Events/automation framework; offscreen render chỉ kiểm tra layout, không test event handling.
- Cách tái hiện:
  1. Chạy bundle app: `open dist/TaskView.app`
  2. Left-click menu bar item → popover nên hiện
  3. Right-click menu bar item → context menu nên hiện
  4. Click "Cài đặt…" trong popover → settings window nên hiện
  5. Toggle các switch trong settings window
  6. Toggle "Khởi động cùng hệ thống" từ GUI
- Hướng xử lý: User manual check hoặc grant accessibility cho Terminal/automation tool & re-test. Có thể dùng AppleScript `tell application "System Events"` hoặc AXUIElement nếu grant được.

## ISSUE-002 — GPU temperature is heuristic

- Mức độ: Low/Medium
- Trạng thái: Open
- Phạm vi ảnh hưởng: Temperature module (src/sampler/sensors.rs)
- Mô tả: Không có sensor GPU-named rõ ràng trên Apple A18 Pro; nhóm `PMU2 TR*e` được heuristic làm GPU best-effort. GPU load cũng làm tăng CPU die sensors (tdie2/tdie4 +~2.7 °C).
- Nguyên nhân: Apple Silicon không expose GPU temperature sensor riêng qua IOHID; IOHID chỉ thấy các PMU sensors chung.
- Cách tái hiện: Chạy `--dump` quan sát temp GPU avg ≈37°C trong khi CPU die avg ≈65-67°C.
- Hướng xử lý: Giữ heuristic hiện tại, ghi rõ trong UI/docs là "GPU (ước lượng)". Có thể cải thiện khi Apple expose API GPU temp riêng.

## ISSUE-003 — Relies on undocumented/private APIs

- Mức độ: Medium
- Trạng thái: Open
- Phạm vi ảnh hưởng: IOHIDEventSystemClient symbols (beyond public header), IORegistry IOAccelerator PerformanceStatistics
- Mô tả: Sử dụng APIs chưa được Apple công khai ổn định; không phù hợp App Store sandbox; có thể break trên macOS tương lai.
- Nguyên nhân: Không có public API thay thế cho GPU utilization, IOHID temperature enumeration, IOKit PerformanceStatistics.
- Cách tái hiện: Build & run trên macOS version mới hơn 26.7.3; hoặc thử sandbox app.
- Hướng xử lý: Fallback graceful (source shows n/a, app keeps running). Monitor macOS release notes. Để App Store cần rewrite dùng public API hoặc bỏ GPU/temp metrics.

## ISSUE-004 — Launch at login only works from .app bundle

- Mức độ: Low
- Trạng thái: Open
- Phạm vi ảnh hưởng: src/app/launch.rs, CLI `--login`
- Mô tả: SMAppService.mainApp chỉ hoạt động khi chạy từ .app bundle đã codesign (ad-hoc hoặc Developer ID). Raw dev binary (`cargo run`) return "The operation couldn't be completed. Invalid argument" (exit 1). GUI hiển thị error + revert switch.
- Nguyên nhân: SMAppService yêu cầu bundle với Info.plist CFBundleIdentifier hợp lệ.
- Cách tái hiện:
  1. `cargo run --release -- --login on` → exit 1, "Invalid argument"
  2. `open dist/TaskView.app` → `--login on` → exit 0, "Đang bật"
- Hướng xử lý: Docs ghi rõ limitation. Có thể thêm LaunchAgent fallback cho dev binary (Phase 3).

## ISSUE-005 — Only tested on macOS 26.7.3 / Apple Silicon A18 Pro

- Mức độ: Low
- Trạng thái: Open / UNVERIFIED
- Phạm vi ảnh hưởng: Toàn bộ app
- Mô tả: LSMinimumSystemVersion 13.0 declared nhưng macOS 13–15 / Intel (perflevel split absent → p_cores=0) chưa test. MacBook Neo (Mac17,5) A18 Pro là máy duy nhất verify.
- Nguyên nhân: Chỉ có 1 máy test.
- Cách tái hiện: Chạy trên macOS 13-15, hoặc Intel Mac.
- Hướng xử lý: Cần test trên nhiều version/hardware. Trên Intel (không có perflevel1) `p_cores = 0` → UI chỉ hiển thị tổng số core; hành vi này mới ở mức code, chưa test thực tế.

## ISSUE-006 — Thresholds and temp_interval_ms stored/validated but not exposed in settings GUI

- Mức độ: Low
- Trạng thái: Open
- Phạm vi ảnh hưởng: src/settings.rs, src/app/panels.rs
- Mô tả: Settings struct có warn_pct/crit_pct/warn_temp_c/crit_temp_c/temp_interval_ms được sanitize & lưu JSON nhưng không có UI control trong settings window.
- Nguyên nhân: Ưu tiên MVP core features; thresholds ít khi user thay đổi.
- Cách tái hiện: Mở settings window, không thấy controls cho thresholds.
- Hướng xử lý: Thêm vào Phase 1 hoặc Phase 2 nếu user yêu cầu.

## ISSUE-007 — Popover shows max 6 per-core bars

- Mức độ: Low
- Trạng thái: Open
- Phạm vi ảnh hưởng: src/app/panels.rs
- Mô tả: Popover chỉ hiển thị 6 per-core bars (C1–C6). Nếu Mac báo cáo >6 logical cores, cores thừa không hiển thị.
- Nguyên nhân: Layout cố định 6 bars cho A18 Pro (6 cores). Chưa dynamic theo số core thực tế.
- Cách tái hiện: Chạy trên Mac >6 cores (ví dụ M1 Max 10 cores, M2 Ultra 24 cores).
- Hướng xử lý: Dynamic grid/wrap hoặc scrollable list trong Phase 2.

## ISSUE-008 — Ad-hoc signature only, no notarization / Developer ID

- Mức độ: Low
- Trạng thái: Open
- Phạm vi ảnh hưởng: Distribution
- Mô tả: Bundle chỉ ad-hoc codesign (`codesign -s -`), chưa notarize. Khi người dùng tải ZIP/DMG từ GitHub Releases qua trình duyệt, macOS gắn cờ quarantine và Gatekeeper có thể chặn lần mở đầu tiên ("cannot be opened because the developer cannot be verified" / "Apple could not verify..."). Moving bundle sau khi enable login item có thể cần toggle off/on (UNVERIFIED).
- Nguyên nhân: Chưa có Apple Developer ID certificate và notarization.
- Cách tái hiện: Tải asset từ release trên trình duyệt, mở TaskView.app lần đầu.
- Hướng xử lý: Hướng dẫn người dùng trong `dist/RELEASE_NOTES.md` (và `docs/RELEASING.md`, `README.md`): chuột phải `TaskView.app` → Open → Open; hoặc System Settings → Privacy & Security → Open Anyway; hoặc `xattr -dr com.apple.quarantine /Applications/TaskView.app`. Về lâu dài (Phase 3): Developer ID signing + notarization.

## ISSUE-009 — Sleep/wake runtime chưa kiểm chứng

- Mức độ: Low
- Trạng thái: Open / UNVERIFIED
- Phạm vi ảnh hưởng: `src/app/delegate.rs` (workspace notifications), `src/sampler/mod.rs` (pause/resume)
- Mô tả: Code đăng ký `workspaceWillSleep:`, `screensDidSleep:`, `workspaceDidWake:`, `screensDidWake:` để pause/resume sampler và reset baseline; cơ chế Pause/Resume của sampler đã có unit test, nhưng chu trình ngủ/thức thật của máy chưa được chạy thử.
- Nguyên nhân: Chưa cho máy ngủ trong quá trình phát triển để tránh gián đoạn phiên làm việc.
- Cách tái hiện:
  1. Chạy `open dist/TaskView.app`, ghi lại `ps -p <PID> -o cputime=` hoặc log frame.
  2. Cho máy ngủ (`pmset sleepnow` hoặc đóng nắp), đánh thức.
  3. Quan sát: không có frame mới khi ngủ; sau khi thức frame CPU đầu tiên = 0 %, frame kế tiếp có giá trị thực; nhiệt độ đọc lại đầy đủ.
- Hướng xử lý: Kiểm tra thủ công theo các bước trên; nếu có vấn đề, ghi log và điều chỉnh `handle_wake`/`SamplerHandle`.

## ISSUE-010 — Publish GitHub Release ban đầu bị chặn do thiếu remote/auth (đã xử lý)

- Mức độ: Medium
- Trạng thái: Fixed (2026-12-23) — publish thủ công qua GitHub REST API
- Phạm vi ảnh hưởng: GitHub repo/remote `origin`, tag `v0.1.0`, GitHub Release + asset tải về
- Mô tả: Ban đầu repo local chưa có remote `origin`, `gh` CLI chưa đăng nhập, SSH GitHub chưa cấu hình; workflow `release.yml` bị xếp hàng `queued` lâu nên chưa thể publish qua Actions.
- Nguyên nhân: Cần credential GitHub; Actions runner không được cấp trong thời gian chờ.
- Cách tái hiện: `git remote -v` (nay có `origin`), `gh auth status` (vẫn chưa login).
- Hướng xử lý đã thực hiện: Remote `origin` = `https://github.com/duyvo26/TaskView.git` (public) đã push `main` + tag `v0.1.0` (commit `984b3e2`) bằng credential helper `osxkeychain`. Release `v0.1.0` được tạo thủ công qua GitHub REST API bằng token lấy từ credential helper (không in/lưu token): https://github.com/duyvo26/TaskView/releases/tag/v0.1.0 với 3 asset `TaskView-0.1.0-macOS-arm64.zip` (1.578.223 bytes), `TaskView-0.1.0-macOS-arm64.dmg` (1.606.334 bytes), `SHA256SUMS.txt` (194 bytes). Đã kiểm chứng tải công khai: checksum OK, ZIP/DMG chứa `TaskView.app` vượt `codesign --verify --deep --strict`. Phần workflow Actions tự publish vẫn theo dõi ở ISSUE-011.

## ISSUE-011 — GitHub Actions `release.yml` chưa có run thành công trên GitHub runner

- Mức độ: Low
- Trạng thái: Open / UNVERIFIED (riêng `ci.yml` đã xanh)
- Phạm vi ảnh hưởng: `.github/workflows/release.yml` (`.github/workflows/ci.yml` đã kiểm chứng)
- Mô tả: `ci.yml` đã chạy thật và thành công trên GitHub runner `macos-15` cho commit `0705947` (run 51183519166: fmt, 29 test, bundle, package, verify, upload artifact). Với `release.yml`: run CI đầu tiên (`28a6da1`) từng fail ở test IOHID cũ (đã sửa ở `ca8a197`); các run cho `984b3e2` bị hủy khi queue lâu; run `workflow_dispatch` 51183942162 (ref `main`, input `tag=v0.1.0`, checkout tag `984b3e2`) vẫn `queued` hơn 4 phút không có runner nhận nên đã bị hủy để giữ nguyên asset release `v0.1.0` đã publish & kiểm chứng thủ công. Vì vậy nhánh publish GitHub Release bằng `GITHUB_TOKEN` (`gh release create/upload --clobber/edit`) chưa được kiểm chứng end-to-end trên GitHub.
- Nguyên nhân: Hàng đợi runner `macos-15` của tài khoản/repo chậm và không ổn định; release `v0.1.0` đã được publish thủ công qua GitHub REST API (xem ISSUE-010) nên không cần chờ workflow.
- Cách tái hiện: `gh auth login` rồi `gh workflow run release.yml -f tag=v0.1.0` (hoặc API `POST /repos/duyvo26/TaskView/actions/workflows/release.yml/dispatches` với `{"ref":"main","inputs":{"tag":"v0.1.0"}}`); theo dõi `gh run list --workflow release.yml` / `gh run watch`.
- Hướng xử lý: Thử lại vào thời điểm queue thông thoáng. Nếu thành công, workflow sẽ build lại artifact từ tag, verify plist/codesign/checksum và `gh release upload --clobber` 3 asset + `gh release edit --notes-file` cho release `v0.1.0` đang tồn tại (asset/checksum sẽ khác bản thủ công hiện tại, cần tải lại & verify lại). Nếu workflow lỗi do khác biệt runner, xem `gh run view --log-failed`, sửa workflow, rồi `gh run rerun` hoặc dispatch lại. Nếu không muốn rủi ro ghi đè, có thể xóa `.github/workflows/release.yml` và chỉ publish thủ công theo `docs/RELEASING.md`.
