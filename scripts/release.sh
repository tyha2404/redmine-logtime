#!/usr/bin/env bash
# Đổi phiên bản trong Cargo.toml, commit và tạo tag. Sau đó: git push --follow-tags
#   ./scripts/release.sh 0.2.0
#   NOTES_FILE=/tmp/ghi-chu.md ./scripts/release.sh 0.2.0
# NOTES_FILE (tuỳ chọn, để ngoài repo): mục "Có gì mới" hiện trong hộp cập
# nhật của app và trên GitHub Release; được lưu trong tag.
set -euo pipefail
cd "$(dirname "$0")/.."

die() { printf '\033[31mLỗi:\033[0m %s\n' "$*" >&2; exit 1; }

VERSION="${1:-}"
VERSION="${VERSION#v}"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Dùng: ./scripts/release.sh X.Y.Z (ví dụ 0.2.0)"
[ -z "$(git status --porcelain)" ] || die "Còn thay đổi chưa commit. Commit hoặc stash trước."
git rev-parse "v$VERSION" >/dev/null 2>&1 && die "Tag v$VERSION đã có."
NOTES_FILE="${NOTES_FILE:-}"
[ -z "$NOTES_FILE" ] || [ -s "$NOTES_FILE" ] || die "Không đọc được NOTES_FILE: $NOTES_FILE"

sed -i.bak "/^\[workspace.package\]/,/^\[/s/^version = \".*\"$/version = \"$VERSION\"/" Cargo.toml && rm Cargo.toml.bak

# Cargo.lock ghi phiên bản của các crate trong workspace.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if command -v cargo >/dev/null; then cargo metadata --format-version 1 >/dev/null; fi

scripts/ci/check-version.sh "v$VERSION"
git add Cargo.toml Cargo.lock
# Phiên bản có thể đã được đặt từ trước.
git diff --cached --quiet || git commit -q -m "chore: release v$VERSION"
if [ -n "$NOTES_FILE" ]; then
  git tag -a "v$VERSION" -m "Redmine Logtime $VERSION" -m "$(cat "$NOTES_FILE")"
else
  git tag -a "v$VERSION" -m "Redmine Logtime $VERSION"
fi
echo "Đã tạo tag v$VERSION. Đẩy lên GitHub để Actions build và phát hành:"
echo "  git push --follow-tags"
