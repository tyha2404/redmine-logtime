#!/bin/sh
# In phiên bản của app; chỉ khai ở [workspace.package] trong Cargo.toml.
set -eu
cd "$(dirname "$0")/../.."
sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1
