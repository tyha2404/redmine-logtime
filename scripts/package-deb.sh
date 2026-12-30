#!/usr/bin/env bash
# Đóng gói bản Ubuntu/Debian thành target/publish/redmine-logtime_<version>_<kiến trúc>.deb,
# đúng tên mà install.sh và cập nhật trong app tải về. Chạy trên Ubuntu 22.04 (release.yml):
#   ./scripts/package-deb.sh                 build rồi đóng gói
#   ./scripts/package-deb.sh --program FILE  đóng gói file chạy có sẵn, không build
# LOGTIME_PUBLISH_DIR đổi thư mục ra.
#
# Bản 0.11 cập nhật bằng `dpkg -i`, không tải thêm gói. Vì vậy Depends chỉ gồm những gói bản cũ
# đã kéo về, còn hai thư viện bản cũ không có thì đi kèm trong /usr/lib/redmine-logtime.
set -euo pipefail
cd "$(dirname "$0")/.."

info() { printf '\033[1;34m==>\033[0m \033[1m%s\033[0m\n' "$*"; }
die() { printf '\033[31mLỗi:\033[0m %s\n' "$*" >&2; exit 1; }

PROGRAM=""
while [ $# -gt 0 ]; do
  case "$1" in
    --program) [ $# -ge 2 ] || die "--program cần đường dẫn file chạy"; PROGRAM="$2"; shift ;;
    *) die "Tham số không hợp lệ: $1" ;;
  esac
  shift
done
for tool in dpkg-deb patchelf; do
  command -v "$tool" >/dev/null || die "Cần $tool: sudo apt-get install dpkg patchelf"
done

VERSION="$(scripts/ci/version.sh)"
ARCH="$(dpkg --print-architecture)"
PACKAGE=redmine-logtime
OUT="${LOGTIME_PUBLISH_DIR:-target/publish}"
ROOT="$OUT/deb"

if [ -z "$PROGRAM" ]; then
  [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
  info "Build Redmine Logtime $VERSION"
  cargo build --release --locked -p logtime-app
  PROGRAM=target/release/logtime-app
fi

info "Đóng gói $PACKAGE $VERSION ($ARCH)"
rm -rf "$ROOT"
LIBS="$ROOT/usr/lib/$PACKAGE"
DOC="$ROOT/usr/share/doc/$PACKAGE"
mkdir -p "$ROOT/DEBIAN" "$LIBS" "$DOC"
install -D -m 755 "$PROGRAM" "$ROOT/usr/bin/$PACKAGE"
patchelf --set-rpath "/usr/lib/$PACKAGE" "$ROOT/usr/bin/$PACKAGE"

SYSTEM_LIBS="/usr/lib/$(uname -m)-linux-gnu"
for lib in libxkbcommon-x11.so.0:libxkbcommon-x11-0 libxcb-xkb.so.1:libxcb-xkb1; do
  file="${lib%%:*}" from="${lib##*:}"
  [ -f "$SYSTEM_LIBS/$file" ] || die "Thiếu $file: sudo apt-get install $from"
  install -m 644 "$(readlink -f "$SYSTEM_LIBS/$file")" "$LIBS/$file"
  install -m 644 "/usr/share/doc/$from/copyright" "$DOC/$from.copyright"
done
# RUNPATH của file chạy không áp dụng cho thư viện mà thư viện khác cần.
patchelf --set-rpath '$ORIGIN' "$LIBS/libxkbcommon-x11.so.0"

# Cùng tên file .desktop với bản cũ: giữ biểu tượng đã ghim.
install -D -m 644 packaging/linux/redmine-logtime.desktop "$ROOT/usr/share/applications/Redmine Logtime.desktop"
for icon in 32x32:32x32 128x128:128x128 256x256@2:128x128@2x; do
  install -D -m 644 "packaging/icons/${icon##*:}.png" \
    "$ROOT/usr/share/icons/hicolor/${icon%%:*}/apps/$PACKAGE.png"
done
install -m 644 packaging/linux/copyright "$DOC/copyright"

cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: $PACKAGE
Version: $VERSION
Architecture: $ARCH
Maintainer: Redmine Logtime <noreply@github.com>
Installed-Size: $(du -sk "$ROOT/usr" | cut -f1)
Depends: libc6, libgcc-s1, libfontconfig1, libfreetype6, libx11-6, libx11-xcb1, libxcb1, libxkbcommon0, libwayland-client0
Section: utils
Priority: optional
Homepage: https://github.com/tyha2404/redmine-logtime
Description: Lịch logtime Redmine, nhập báo cáo bằng AI
CONTROL

ASSET="${PACKAGE}_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$ROOT" "$OUT/$ASSET" >/dev/null
info "Đã đóng gói $OUT/$ASSET"
