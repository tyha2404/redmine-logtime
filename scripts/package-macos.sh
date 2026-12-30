#!/usr/bin/env bash
# Đóng gói bản macOS thành target/publish/Redmine-Logtime_<version>_macos-universal.tar.gz,
# đúng tên mà install.sh và cập nhật trong app tải về. Chạy trong release.yml hoặc trên máy Mac:
#   ./scripts/package-macos.sh                 universal (Apple Silicon + Intel)
#   ./scripts/package-macos.sh --host          chỉ cho máy này, để cài từ mã nguồn
#   ./scripts/package-macos.sh --program FILE  đóng gói file chạy có sẵn, không build
# App để lại ở <thư mục ra>/macos. LOGTIME_PUBLISH_DIR đổi thư mục ra.
set -euo pipefail
cd "$(dirname "$0")/.."

info() { printf '\033[1;34m==>\033[0m \033[1m%s\033[0m\n' "$*"; }
die() { printf '\033[31mLỗi:\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || die "Chỉ đóng gói được bản macOS trên máy Mac."

TARGETS="aarch64-apple-darwin x86_64-apple-darwin"
PROGRAM=""
while [ $# -gt 0 ]; do
  case "$1" in
    --host) TARGETS="" ;;
    --program) [ $# -ge 2 ] || die "--program cần đường dẫn file chạy"; PROGRAM="$2"; shift ;;
    *) die "Tham số không hợp lệ: $1" ;;
  esac
  shift
done

VERSION="$(scripts/ci/version.sh)"
APP_NAME="Redmine Logtime"
OUT="${LOGTIME_PUBLISH_DIR:-target/publish}"
APP="$OUT/macos/$APP_NAME.app"
mkdir -p "$OUT/macos"

if [ -z "$PROGRAM" ]; then
  [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
  export MACOSX_DEPLOYMENT_TARGET=11.0
  if [ -z "$TARGETS" ]; then
    info "Build $APP_NAME $VERSION"
    cargo build --release --locked -p logtime-app
    PROGRAM=target/release/logtime-app
  else
    command -v rustup >/dev/null || die "Cần rustup: curl https://sh.rustup.rs -sSf | sh"
    parts=()
    for target in $TARGETS; do
      info "Build $APP_NAME $VERSION ($target)"
      rustup target add "$target" >/dev/null
      cargo build --release --locked -p logtime-app --target "$target"
      parts+=("target/$target/release/logtime-app")
    done
    PROGRAM="$OUT/macos/redmine-logtime"
    lipo -create -output "$PROGRAM" "${parts[@]}"
  fi
fi

info "Đóng gói $APP_NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
sed "s/@VERSION@/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
cp packaging/icons/icon.icns "$APP/Contents/Resources/icon.icns"
install -m 755 "$PROGRAM" "$APP/Contents/MacOS/redmine-logtime"
# Ký ad-hoc: máy Apple Silicon không chạy file chưa ký.
codesign --force --sign - "$APP"

ASSET="Redmine-Logtime_${VERSION}_macos-universal.tar.gz"
COPYFILE_DISABLE=1 tar -czf "$OUT/$ASSET" -C "$OUT/macos" "$APP_NAME.app"
info "Đã đóng gói $OUT/$ASSET"
