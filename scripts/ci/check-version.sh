#!/bin/sh
# Tag vX.Y.Z phải khớp phiên bản trong Cargo.toml.
set -eu
cd "$(dirname "$0")/../.."
want="${1#v}"
have="$(scripts/ci/version.sh)"
if [ "$have" != "$want" ]; then
  echo "Phiên bản trong Cargo.toml là '$have', tag là v$want." >&2
  echo "Dùng 'make release VERSION=$want' để đổi phiên bản." >&2
  exit 1
fi
echo "Phiên bản $want khớp tag."
