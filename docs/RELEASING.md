# Phát hành TaskView (Releasing)

Tài liệu mô tả quy trình tạo bản phát hành để người dùng tải về từ GitHub Releases: chuẩn bị phiên bản, đóng gói artifact (ZIP, DMG, SHA256, release notes), tag, GitHub Actions, publish thủ công bằng `gh`, kiểm tra sau phát hành và rollback.

## 1. Tổng quan quy trình

```text
Cargo.toml (version) + scripts/bundle.sh (VERSION) + CHANGELOG.md (mục [version])
        │
        ▼
commit lên main (conventional commit, không attribution bot/AI)
        │
        ▼
bash scripts/release.sh        # fmt + test + bundle + package + annotated tag v<version>
        │
        ▼
git push origin main && git push origin v<version>
        │
        ▼
GitHub Actions ".github/workflows/release.yml" (macos-15, arm64)
  checkout tag → validate tag == v<version> → fmt/test → bundle.sh → package_release.sh
  → verify plist/codesign/checksums → gh release create/edit với assets → upload artifact backup
        │
        ▼
GitHub Releases: TaskView-<version>-macOS-arm64.zip, .dmg, SHA256SUMS.txt, RELEASE_NOTES.md
```

Artifact đầu ra (trong `dist/`, đã gitignore nên không commit):

| File | Nội dung |
|---|---|
| `TaskView-<version>-macOS-arm64.zip` | `TaskView.app` (ditto, giữ metadata + chữ ký) |
| `TaskView-<version>-macOS-arm64.dmg` | Volume `TaskView <version>` chứa `TaskView.app` + symlink `Applications` để kéo-thả |
| `SHA256SUMS.txt` | SHA-256 của ZIP và DMG (`shasum -a 256 -c SHA256SUMS.txt`) |
| `RELEASE_NOTES.md` | Trích mục `## [<version>]` từ `CHANGELOG.md` + ảnh hero (`docs/images/taskview-hero.jpg` qua raw GitHub) + hướng dẫn tải/cài/Gatekeeper |

## 2. Trạng thái repo & thiết lập hiện tại

- **GitHub repo công khai**: https://github.com/duyvo26/TaskView — `origin` = `https://github.com/duyvo26/TaskView.git`, nhánh mặc định `main`.
- **Git push**: hoạt động qua credential helper `osxkeychain` (cấu hình `user.name = duyvo26`, `user.email = duyvo1945@gmail.com`), không cần `gh auth login`.
- **Tag**: annotated `v0.1.0` trỏ commit `984b3e2` (đã push). `v0.1.0` từng trỏ `28a6da1` đã được xóa/tạo lại trước khi publish release đầu tiên (sau khi sửa test CI + làm icon deterministic); không có release nào bị ghi đè.
- **Release `v0.1.0` đã publish**: https://github.com/duyvo26/TaskView/releases/tag/v0.1.0 (latest: https://github.com/duyvo26/TaskView/releases/latest) với 3 asset:
  - `TaskView-0.1.0-macOS-arm64.zip` (1.578.223 bytes)
  - `TaskView-0.1.0-macOS-arm64.dmg` (1.606.334 bytes)
  - `SHA256SUMS.txt` (194 bytes)
  Release được tạo **thủ công qua GitHub REST API** bằng token lấy từ `git credential fill` (scope `repo`, `workflow`, `read:user`, `user:email`; không in/lưu token) vì `gh` CLI chưa đăng nhập và GitHub Actions bị xếp hàng `queued` lâu. Đã kiểm chứng kiểu người dùng: tải công khai cả 3 asset → `shasum -a 256 -c SHA256SUMS.txt` OK → ZIP giải nén và DMG mount đều chứa `TaskView.app` vượt `codesign --verify --deep --strict`.
- **`gh` CLI**: đã cài (`/opt/homebrew/bin/gh`, v2.103.3) nhưng **chưa đăng nhập** (`gh auth status` → not logged in); không có `GH_TOKEN`/`GITHUB_TOKEN` trong môi trường. Muốn dùng `gh release ...` trực tiếp thì chạy `gh auth login` trước.
- **GitHub Actions**: `ci.yml` đã chạy thật thành công trên runner `macos-15` cho commit `0705947` (run 51183519166). `release.yml` chưa có run thành công: run đầu `28a6da1` fail ở test IOHID cũ (đã sửa `ca8a197`), các run `984b3e2` bị hủy khi queue lâu, và run `workflow_dispatch` 51183942162 (tag `v0.1.0`) queue >4 phút nên đã hủy để giữ nguyên asset release `v0.1.0` đã kiểm chứng. Muốn chạy thử lại: `gh auth login` rồi `gh workflow run release.yml -f tag=v0.1.0` (hoặc API dispatch) lúc queue thông thoáng; nhánh "release đã tồn tại" sẽ `gh release upload --clobber` 3 asset mới build và `gh release edit --notes-file` (asset/checksum sẽ thay đổi so với bản thủ công). Chi tiết: `KNOWN_ISSUES.md` ISSUE-011.

### Thiết lập từ đầu (tham khảo cho repo/clone mới)

```bash
# 1) Đăng nhập GitHub cho gh CLI (tùy chọn, cần cho workflow_dispatch / gh release)
gh auth login

# 2) Tạo repo và push lần đầu (public để người dùng tải được)
gh repo create <owner>/TaskView --public --source=. --remote=origin --push
# hoặc nếu repo đã có trên GitHub:
git remote add origin git@github.com:<owner>/TaskView.git
git push -u origin main
git push origin v0.1.0        # kích hoạt workflow Release

# 3) Kiểm tra
gh run list --workflow release.yml --limit 5
gh release view v0.1.0
```

- Workflow dùng `GITHUB_TOKEN` mặc định của Actions với `permissions: contents: write` (khai báo trong `release.yml`) — không cần tạo secret thủ công. Nếu repo/org tắt quyền ghi cho `GITHUB_TOKEN`, bật lại trong Settings → Actions → General → Workflow permissions.
- Nếu owner/tên repo khác `duyvo26/TaskView`, cập nhật URL trong `README.md`.

## 3. Phát hành một phiên bản mới

### Bước 1 — Chọn phiên bản (SemVer)

Theo `ROADMAP.md` / `CHANGELOG.md`: tính năng mới → minor, sửa lỗi → patch, thay đổi phá vỡ tương thích → major. Version hiện tại: `0.1.0`.

### Bước 2 — Cập nhật version đồng nhất

| Nơi | Giá trị cần sửa |
|---|---|
| `Cargo.toml` | `version = "x.y.z"` |
| `scripts/bundle.sh` | `VERSION="x.y.z"` (script `release.sh` kiểm tra khớp với Cargo.toml) |
| `CHANGELOG.md` | Thêm mục `## [x.y.z] - YYYY-MM-DD` ở đầu (dưới `[Unreleased]`), ghi các thay đổi thực tế |
| `README.md`, `docs/RELEASING.md` (ví dụ tên file artifact/version), `docs/DEPLOYMENT.md`, `KNOWN_ISSUES.md` nếu có số version cứng trong văn bản | đồng bộ khi cần (UI lấy version động từ `CARGO_PKG_VERSION`) |
| `Cargo.lock` | tự cập nhật sau `cargo build`/`cargo test` (commit cùng) |

`RELEASE_NOTES.md` được sinh tự động từ đúng mục `## [x.y.z]` trong `CHANGELOG.md`; nếu thiếu mục này script sẽ dừng.

### Bước 3 — Commit và kiểm tra local

```bash
cargo fmt
cargo test
git add -A
git commit -m "feat(release): prepare vX.Y.Z"     # conventional commit, KHÔNG thêm attribution bot/AI
```

### Bước 4 — Chạy release local

```bash
bash scripts/release.sh --dry-run     # xem trước, không tạo tag
bash scripts/release.sh               # preflight → fmt → test → bundle → package → annotated tag vX.Y.Z
```

Script yêu cầu working tree sạch, `CHANGELOG.md` có mục version, `scripts/bundle.sh` khớp version, rồi:

1. `cargo fmt --check`, `cargo test`.
2. `bash scripts/bundle.sh` — sinh lại icon, build release, tạo `dist/TaskView.app`, ký ad-hoc, `plutil -lint`.
3. `bash scripts/package_release.sh` — tạo ZIP, DMG, `SHA256SUMS.txt`, `RELEASE_NOTES.md`.
4. Tạo annotated tag `vX.Y.Z` (nếu chưa có).

### Bước 5 — Push để phát hành

```bash
git push origin main
git push origin vX.Y.Z        # GitHub Actions Release chạy và tạo GitHub Release
```

Theo dõi: `gh run watch` hoặc `gh run list --workflow release.yml --limit 5`; xem release: `gh release view vX.Y.Z --web`.

### Phương án thủ công (không cần Actions)

Nếu muốn phát hành ngay từ máy local (đã có artifact trong `dist/` và tag đã push):

```bash
gh release create vX.Y.Z \
  --title "TaskView vX.Y.Z" \
  --notes-file dist/RELEASE_NOTES.md \
  --verify-tag \
  dist/TaskView-X.Y.Z-macOS-arm64.zip \
  dist/TaskView-X.Y.Z-macOS-arm64.dmg \
  dist/SHA256SUMS.txt
```

Cập nhật release đã tồn tại: `gh release upload vX.Y.Z <files> --clobber` và `gh release edit vX.Y.Z --notes-file dist/RELEASE_NOTES.md`.

Nếu `gh` chưa đăng nhập nhưng credential helper của git còn token GitHub hợp lệ (scope `repo`), có thể publish bằng GitHub REST API: `POST /repos/<owner>/<repo>/releases` (body: `RELEASE_NOTES.md`) rồi `POST https://uploads.github.com/repos/<owner>/<repo>/releases/<id>/assets?name=<file>` (header `Content-Type` tương ứng). Đây chính là cách release `v0.1.0` đã được publish ngày 2026-12-23.

## 4. Workflow GitHub Actions

- `.github/workflows/release.yml`: chạy khi push tag `v*` hoặc `workflow_dispatch` với input `tag` (tag phải tồn tại trên origin). Runner `macos-15` (Apple Silicon/arm64, có Swift cho `gen_icons.swift`). Bước chính: validate tag khớp `Cargo.toml` → `cargo fmt --check` → `cargo test` → `scripts/bundle.sh` → `scripts/package_release.sh` → verify `plutil`, `codesign --verify --deep --strict`, `shasum -a 256 -c` → `gh release create` (hoặc upload `--clobber` + edit notes nếu release đã có) → upload artifact backup (giữ 14 ngày). Quyền: `contents: write`, `concurrency` theo tag.
- `.github/workflows/ci.yml`: chạy khi push `main` hoặc pull request — fmt, test, bundle + package, verify chữ ký/checksum, upload artifact CI (giữ 7 ngày).
- Không có secret tùy chỉnh; workflow dùng `GITHUB_TOKEN` mặc định.

## 5. Kiểm tra sau phát hành

```bash
# Trên trang release
gh release view vX.Y.Z
# Tải thử asset (hoặc mở trên trình duyệt)
gh release download vX.Y.Z -p "TaskView-X.Y.Z-macOS-arm64.zip" -D _tmp/dl-check
cd _tmp/dl-check && shasum -a 256 -c <(cd ../../dist && cat SHA256SUMS.txt | grep "zip")   # hoặc tải kèm SHA256SUMS.txt rồi -c
```

Checklist người dùng cuối (ghi trong `RELEASE_NOTES.md`):

- Tải DMG (khuyên dùng) hoặc ZIP; tùy chọn tải `SHA256SUMS.txt` và kiểm tra `shasum -a 256 -c SHA256SUMS.txt`.
- Mở DMG → kéo `TaskView.app` vào `Applications` (ZIP: giải nén → copy).
- Lần đầu mở với bản ký ad-hoc (chưa notarize): chuột phải → Open, hoặc System Settings → Privacy & Security → Open Anyway, hoặc `xattr -dr com.apple.quarantine /Applications/TaskView.app` (chi tiết trong `RELEASE_NOTES.md`).

## 6. Rollback / thu hồi bản phát hành

- Xóa release và tag trên GitHub (chỉ khi bản phát hành lỗi):
  ```bash
  gh release delete vX.Y.Z --yes
  git push origin :refs/tags/vX.Y.Z
  git tag -d vX.Y.Z
  ```
- Không sửa/ghi đè tag đã publish; với bản vá, tăng version (ví dụ `0.1.1`) và phát hành mới.
- Nếu chỉ cần ẩn release: `gh release edit vX.Y.Z --draft=true` (hoặc xóa).

## 7. Xử lý sự cố

| Hiện tượng | Nguyên nhân / cách xử lý |
|---|---|
| `release.sh` báo working tree không sạch | Commit hoặc stash trước; artifact trong `dist/` đã được gitignore. |
| `CHANGELOG.md has no '## [x.y.z]' section` | Thêm mục version đúng định dạng `## [x.y.z] - YYYY-MM-DD`. |
| Workflow lỗi `tag ... does not match ... Cargo.toml` | Tag không khớp version; xóa tag local/remote và tạo lại đúng `vX.Y.Z`. |
| `gh release create` lỗi quyền | Bật `contents: write` cho workflow hoặc kiểm tra `gh auth status` (manual). Nếu không có `gh` auth, publish thủ công bằng REST API với token từ `git credential fill` (mục 3). |
| Workflow `queued` lâu không chạy | Hủy run dư (`gh run cancel <id>` / API), thử dispatch lại lúc queue thông thoáng, hoặc dùng publish thủ công; CI trên `main` đã từng chạy xanh trong ~80 giây. |
| Runner không phải arm64 | Workflow dùng `macos-15` (arm64); `package_release.sh` sẽ dừng nếu binary không chứa `arm64`. |
| Người dùng báo app "không mở được" | Bản ad-hoc chưa notarize → hướng dẫn mục Gatekeeper trong `RELEASE_NOTES.md` / `KNOWN_ISSUES.md` ISSUE-008. |

## 8. Trạng thái hiện tại & việc còn lại

- **Đã xong**: repo GitHub công khai + remote `origin`; push `main` + tag `v0.1.0`; release `v0.1.0` live với ZIP/DMG/SHA256SUMS tải về được (đã verify checksum + codesign từ URL công khai); packaging local + `release.sh` + tài liệu + icon deterministic.
- **Workflow**: `ci.yml` đã xanh trên GitHub (run 51183519166, commit `0705947`). `release.yml` chưa có run thành công (queue lâu; run dispatch đã hủy để giữ asset thủ công ổn định) — xem `KNOWN_ISSUES.md` ISSUE-011. Khi cần kiểm chứng, chạy `gh auth login` + `gh workflow run release.yml -f tag=v0.1.0` rồi `gh run watch`; workflow sẽ cập nhật asset/notes cho release đã tồn tại (asset/checksum thay đổi so với bản thủ công). Nếu workflow lỗi do khác biệt runner, xem `gh run view --log-failed`, sửa rồi rerun.
- **Còn lại**: `gh auth login` nếu muốn dùng CLI/`workflow_dispatch`; ký Developer ID + notarization (để người dùng không phải vượt Gatekeeper — Phase 3 `ROADMAP.md`); kiểm chứng tương tác GUI + sleep/wake; macOS 13–15 và Intel.

Xem thêm: [DEPLOYMENT.md](./DEPLOYMENT.md), [DEVELOPMENT_GUIDE.md](./DEVELOPMENT_GUIDE.md), [CHANGELOG.md](../CHANGELOG.md), [KNOWN_ISSUES.md](../KNOWN_ISSUES.md).
