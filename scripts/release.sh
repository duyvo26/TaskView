#!/usr/bin/env bash
# release.sh - Local release flow for TaskView.
#
# Steps: preflight (version/changelog/git) -> fmt -> tests -> bundle -> package -> annotated tag.
# The tag push (git push origin v<version>) triggers .github/workflows/release.yml, which
# builds the same artifacts and publishes the GitHub Release. Use --dry-run to preview.
#
# Usage: bash scripts/release.sh [--dry-run]
# Author: duyvo26

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

DRY_RUN=0
for arg in "$@"; do
    case "$arg" in
        --dry-run) DRY_RUN=1 ;;
        -h|--help)
            sed -n '2,10p' "$0"
            exit 0
            ;;
        *)
            echo "error: unknown argument '$arg' (supported: --dry-run, --help)" >&2
            exit 2
            ;;
    esac
done

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
TAG="v${VERSION}"
echo "==> TaskView release ${VERSION} (tag ${TAG})"

# ---- Preflight -------------------------------------------------------------
echo "==> [1/6] Preflight checks"
if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    echo "error: not a git repository" >&2
    exit 1
fi
if ! grep -q "^## \[${VERSION}\]" CHANGELOG.md; then
    echo "error: CHANGELOG.md has no '## [${VERSION}]' section" >&2
    exit 1
fi
if ! grep -q "^VERSION=\"${VERSION}\"" scripts/bundle.sh; then
    echo "error: scripts/bundle.sh VERSION does not match Cargo.toml (${VERSION})" >&2
    exit 1
fi
if [ -n "$(git status --porcelain)" ]; then
    echo "error: working tree is not clean. Commit or stash changes before releasing." >&2
    git status --short >&2
    exit 1
fi
BRANCH="$(git rev-parse --abbrev-ref HEAD)"
echo "    version=${VERSION} branch=${BRANCH} worktree=clean"

# ---- Format & tests --------------------------------------------------------
echo "==> [2/6] cargo fmt --check"
cargo fmt --check
echo "==> [3/6] cargo test"
cargo test

# ---- Bundle & package ------------------------------------------------------
echo "==> [4/6] scripts/bundle.sh (icons + release build + dist/TaskView.app + ad-hoc codesign)"
bash scripts/bundle.sh
echo "==> [5/6] scripts/package_release.sh (ZIP + DMG + checksums + release notes)"
bash scripts/package_release.sh

# ---- Tag -------------------------------------------------------------------
echo "==> [6/6] Annotated tag ${TAG}"
if git rev-parse -q --verify "refs/tags/${TAG}" >/dev/null; then
    echo "    tag ${TAG} already exists locally; keeping it"
elif [ "$DRY_RUN" -eq 1 ]; then
    echo "    [dry-run] would create tag ${TAG}"
else
    git tag -a "${TAG}" -m "TaskView ${VERSION}" -m "Release notes: CHANGELOG.md muc ${VERSION}. Huong dan phat hanh: docs/RELEASING.md."
    echo "    created annotated tag ${TAG} at $(git rev-parse --short HEAD)"
fi

# ---- Next steps ------------------------------------------------------------
echo
echo "Local release artifacts:"
echo "  dist/TaskView-${VERSION}-macOS-arm64.zip"
echo "  dist/TaskView-${VERSION}-macOS-arm64.dmg"
echo "  dist/SHA256SUMS.txt"
echo "  dist/RELEASE_NOTES.md"
echo
if git remote get-url origin >/dev/null 2>&1; then
    REMOTE_URL="$(git remote get-url origin)"
    echo "Next (publish to GitHub Releases):"
    echo "  git push origin ${BRANCH}"
    echo "  git push origin ${TAG}    # triggers .github/workflows/release.yml"
    echo
    echo "Manual alternative (same artifacts, requires 'gh auth login'):"
    echo "  gh release create ${TAG} --title \"TaskView ${TAG}\" --notes-file dist/RELEASE_NOTES.md --verify-tag \\"
    echo "    dist/TaskView-${VERSION}-macOS-arm64.zip dist/TaskView-${VERSION}-macOS-arm64.dmg dist/SHA256SUMS.txt"
    echo "  (origin: ${REMOTE_URL})"
else
    echo "No git remote 'origin' configured yet. To publish:"
    echo "  1. git remote add origin git@github.com:<owner>/<repo>.git"
    echo "  2. git push -u origin ${BRANCH}"
    echo "  3. git push origin ${TAG}    # GitHub Actions builds and publishes the Release"
    echo "Or manual: gh auth login && gh repo create <owner>/TaskView --private|--public --source=. --remote=origin --push"
    echo "then create the release with the gh command shown in docs/RELEASING.md."
fi
