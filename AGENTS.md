# AGENTS.md — TaskView 0.1.0

Project-level instructions for AI agents and developers working on TaskView. Global OpenCode rules still apply; this file only covers what is specific to this repository.

## Scope

TaskView is a native macOS menu-bar system monitor written in Rust (edition 2024, rust-version 1.85) using AppKit through `objc2`. No Electron, Tauri, WebView, async runtime, or shell-outs during sampling. Author: duyvo26. Bundle ID: `com.duyvo26.taskview`. Current version: 0.1.0. Git repository on `main` with remote `origin` = `https://github.com/duyvo26/TaskView.git` (public); annotated tag `v0.1.0` pushed and GitHub Release `v0.1.0` published with downloadable assets. `git push` works via the osxkeychain credential helper; `gh` CLI itself is not logged in. GitHub Actions: `ci.yml` ran green on commit `0705947` (run 51183519166: fmt, 29 tests, bundle, package, verify, artifact upload); `release.yml` has no successful GitHub-hosted run yet (dispatch run 51183942162 stayed queued >4 min and was cancelled to keep the verified manual v0.1.0 assets unchanged).

Verified baseline (macOS 26.7.3, MacBook Neo `Mac17,5`, Apple A18 Pro, 6 cores 2P+4E, 5-core GPU, 8 GB RAM, Rust 1.100.0, Xcode 27.3): 29 unit tests pass, `cargo fmt --check` clean, release binary ≈0.5 MB, idle memory 21–23 MB (`top`/`footprint`, 23→21 MB over the first minute), CPU ≈0.25% of one core at 1 s refresh with popover closed.

## Architecture boundaries

- `src/sys/` — FFI only: `cf.rs` (CoreFoundation helpers + `CfOwned`), `mach.rs` (CPU ticks, memory, swap, pressure, sysctls), `iokit.rs` (GPU `IOAccelerator` → `PerformanceStatistics`), `iohid.rs` (temperature sensors). No AppKit, no threads, no printing.
- `src/sampler/` — one sampler thread + `Sampler`; produces `Snapshot` (`snapshot.rs`); modules `cpu.rs`, `memory.rs`, `gpu.rs`, `sensors.rs`. No AppKit calls. Callback runs on the sampler thread and only stores the snapshot in `Arc<Mutex<Option<Snapshot>>>` + bumps `AtomicU64` (Release); the main thread reads with Acquire.
- `src/app/` — AppKit UI on the main thread only (`MainThreadMarker`, `#[thread_kind = MainThreadOnly]`): `delegate.rs` (status item, context menu, popover toggle, settings panel, timer, NSWorkspace notifications), `panels.rs` (`PopoverUi` 364×500, `SettingsUi` 400×470), `render.rs` (pure formatting/thresholds), `title.rs` (attributed title), `icons.rs` (embedded PDFs + template + pre-tinted light/dark sets), `ui.rs` (helpers), `launch.rs` (SMAppService).
- `src/settings.rs` — pure data: `Settings`, `sanitize`, JSON load/save; no AppKit.
- `src/cli.rs` + `src/main.rs` — `--help`, `--version`, `--dump [SECONDS]`, `--login [status|on|off]`; otherwise launch `app::run()`.
- `scripts/gen_icons.swift` + `scripts/bundle.sh` — icon generation and `.app` bundling; `assets/` is generated output (regenerate, do not hand-edit).

## Commands

- `cargo build --release` — release build (`target/release/TaskView`).
- `cargo test` — 29 inline unit tests (`#[cfg(test)]` in `src/**`, no `tests/` directory).
- `cargo fmt` / `cargo fmt --check` — formatting (rustfmt installed, config in `rustfmt.toml`).
- `cargo run --release` — dev binary UI; launch-at-login is unavailable in this mode.
- `bash scripts/bundle.sh` — always regenerates icons, builds release, writes `dist/TaskView.app` (`Info.plist` with `LSUIElement=true`, ad-hoc codesign).
- `open dist/TaskView.app` — launch the bundled app.
- `dist/TaskView.app/Contents/MacOS/TaskView --dump 2` — print two sampled frames one second apart.
- `dist/TaskView.app/Contents/MacOS/TaskView --login status|on|off` — view/enable/disable the login item (verified on the bundle; raw dev binary fails gracefully with exit 1).
- `bash scripts/package_release.sh` — from `dist/TaskView.app` build `dist/TaskView-<version>-macOS-arm64.zip`, `.dmg`, `SHA256SUMS.txt`, `RELEASE_NOTES.md` (extracted from the CHANGELOG section).
- `bash scripts/release.sh [--dry-run]` — clean-tree preflight, `cargo fmt --check`, `cargo test`, bundle, package, annotated tag `v<version>`. Pushing the tag runs `.github/workflows/release.yml` (macos-15 arm64) which publishes the GitHub Release; `ci.yml` runs on `main`/PRs.

## Coding conventions

- Rust 2024 (`unsafe extern "C"` blocks), snake_case functions/variables, PascalCase types, `Result`/`Option` over panics; never `unwrap`/`expect` on FFI results.
- `///` rustdoc on public items, `// SAFETY:` on every `unsafe` block or FFI call, comments explain "why" for magic numbers.
- No emoji in code, comments, config, or Markdown. No `print!` debugging left in production paths (CLI output and two `eprintln!` error logs are the only stdout/stderr users).
- Keep modules inside their boundary (FFI in `sys`, pure logic in `render`/`snapshot`/`settings` are unit-testable without AppKit).
- Do not add dependencies without a clear need; current set is pinned in `Cargo.toml` (objc2 0.6.5, objc2-app-kit 0.3.2 with explicit features, objc2-foundation/core-foundation 0.3.2, objc2-service-management 0.3.2, mach2 0.8.1, libc 0.2.192, serde/serde_json 1.0). Release profile: `opt-level="s"`, `lto="fat"`, `codegen-units=1`, `panic="abort"`, `strip="symbols"`.
- When adding an AppKit binding type/method, enable only the needed `objc2-app-kit` / `objc2-foundation` features and keep `cargo check` warning-free.

## Invariants and pitfalls

- Settings: always `sanitize()` before save/apply — clamp ranges, snap `refresh_ms` to `[500,1000,2000,5000]`, enforce `crit > warn`, force `show_cpu = true` if no metric is visible. Saves are atomic (tmp + rename). `launch_at_login` mirrors actual SMAppService state, not just the switch.
- Single sampler thread `taskview-sampler`: `Pause` blocks on `recv` until `Resume`/`Shutdown`; `Resume` resets CPU/temp baselines (next CPU frame 0%, first temp read full); `stop()` joins; `Drop` calls `stop()`.
- Temperatures: use `IOHIDEventSystemClientCreate` + `SetMatching({PrimaryUsagePage: 0xff00, PrimaryUsage: 5})`; `CreateSimpleClient` returns NULL events on macOS 26. `PMU tdie*` → CPU die headline; `GPU` name or `PMU2 TR*` → GPU group (heuristic); readings valid for averaging only when `10 < t <= 120`. Reading costs ~1.3–4.7 ms/sensor, so first call reads all; afterwards every `temp_interval_ms` (default 3000) read all only when `full_temps` is true (popover open or `--dump`), otherwise only CPU die + GPU subset; cache between reads.
- Status title: each metric = icon attachment + text; icons are pre-tinted per menu-bar appearance (`Icons::tinted_for(dark)`), because `NSButton` attributed titles do not tint template attachments. Rebuild only when key (texts + tiers + appearance) changes; detect appearance via `effectiveAppearance` each refresh.
- Popover open → `full_temps=true`, close (`popoverDidClose:`) → false; popover labels update only while open. Sleep/screen sleep (`NSWorkspace` notifications) → `sampler.pause()`; wake → `sampler.resume()` + forced refresh. Runtime sleep/wake path is code-verified only (`UNVERIFIED` on a real sleep cycle).
- Launch at login: `SMAppService.mainApp` works only from a `.app` bundle; raw binary errors are surfaced in the settings status line and the switch reverts to actual state.
- Fonts/colours: monospaced digit font on the menu bar; tier colours `labelColor` / `systemOrange` / `systemRed`; compact style drops the CPU/RAM/GPU labels.
- Do not edit generated icon assets by hand: change `scripts/gen_icons.swift` and run `bash scripts/bundle.sh`.

## Verification status (keep docs honest)

- Verified: `cargo test` (29 pass), `cargo fmt --check`, `--dump`, `--help`, `--version`, `--login on/off/status` on the bundle and graceful failure on the raw binary, bundle build + `plutil -lint` + ad-hoc `codesign --verify --deep --strict`, idle memory/CPU measurements, offscreen renders of popover and settings window in light/dark (temporary harness, removed; previews under `_tmp/`), local release packaging (`scripts/package_release.sh`: ZIP/DMG mount + signature check + `shasum -a 256 -c`), deterministic icon regeneration (byte-identical PDFs), annotated tag `v0.1.0`, public GitHub Release `v0.1.0` published with ZIP/DMG/SHA256SUMS and verified by downloading from the release URL (checksums OK, ZIP/DMG app codesign OK).
- `UNVERIFIED` (report as such, do not mark `DONE`): real left-click popover on the menu bar, right-click menu actions, popover "Cài đặt…" button, clicking settings switches/popups, login switch toggled from the GUI, real menu bar visual appearance with tinted icons, real sleep/wake cycle, macOS 13–15 and Intel Macs, multi-display/notch edge cases, moving the `.app` after enabling the login item. Also unverified: the `release.yml` workflow has not completed a GitHub-hosted run (dispatch run 51183942162 was queued >4 min and cancelled; earlier runs for `984b3e2` were cancelled while queued, and the first CI run on `28a6da1` failed on the old IOHID-sensor assertion that was fixed in `ca8a197`). CI (`ci.yml`) is verified green on `0705947`. The v0.1.0 GitHub Release was published manually via the GitHub REST API using the stored git credential, not by the workflow.
- Status terms: `DONE` only with implementation + test/evidence + confirmed acceptance; use `IN_REVIEW` / `UNVERIFIED` for the items above.

## Workflow for changes

1. Inspect the relevant `src/` module and its tests; keep changes within the module boundary.
2. Update affected docs: `README.md`, `docs/ARCHITECTURE.md`, `docs/TECHNICAL_SPECIFICATION.md`, `docs/DEVELOPMENT_GUIDE.md`, `docs/DEPLOYMENT.md`, and if status/version changes also `PROJECT_STATUS.md`, `TASKS.md`, `ROADMAP.md`, `CHANGELOG.md`, `KNOWN_ISSUES.md`.
3. Run `cargo fmt`, `cargo test`, and `bash scripts/bundle.sh` when UI resources or runtime behaviour changed (do not run tests/builds unless the task requires verification). For a release also run `bash scripts/release.sh` and follow `docs/RELEASING.md`.
4. Git: repository is initialized on `main`. Use Conventional Commits (`<type>(<scope>): <summary>`), author/committer must be the human identity configured in git (`duyvo26`), and never add bot/AI attribution or `Co-authored-by` trailers (`no-bot-attribution`). Do not push, create remote tags, or publish GitHub Releases unless the user explicitly asks. Never commit secrets, `_tmp/`, `dist/`, or `target/`.
5. Version bumps must stay in sync: `Cargo.toml` `version`, `scripts/bundle.sh` `VERSION`, and a `## [x.y.z] - YYYY-MM-DD` section in `CHANGELOG.md` (UI version/subtitle come from `CARGO_PKG_VERSION` at runtime).

## File map

- `README.md` — overview, setup, config, features, deployment.
- `docs/ARCHITECTURE.md` — modules, data flow, threading, formulas, file map.
- `docs/TECHNICAL_SPECIFICATION.md` — exact formats, thresholds, settings JSON, CLI, limits.
- `docs/DEVELOPMENT_GUIDE.md` — setup, tests, debugging, adding a metric.
- `docs/DEPLOYMENT.md` — bundle flow, install, login item, verify, rollback.
- `docs/RELEASING.md` — versioning, `scripts/release.sh`, artifacts, GitHub Actions release flow, publishing with `gh`/API, rollback, current publish status.
- `docs/images/` — screenshots used in README, release notes and the introduction article (`taskview-hero.jpg`, `taskview-menubar.jpg`, `taskview-dashboard.jpg`); regenerate/tweak only when UI design changes.
- `PROJECT_STATUS.md`, `TASKS.md`, `ROADMAP.md`, `CHANGELOG.md`, `KNOWN_ISSUES.md` — status and planning docs.
- `scripts/bundle.sh`, `scripts/gen_icons.swift`, `scripts/package_release.sh`, `scripts/release.sh` — packaging and release pipeline.
- `.github/workflows/ci.yml`, `.github/workflows/release.yml` — CI and tag-triggered GitHub Release pipeline.
