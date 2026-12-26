#!/usr/bin/env bash
# Builds Hearth Reader for a Kindle, and packs what is to be copied to it.
# Usage: package.sh <directory of dependencies.sh> <file to make>
set -euo pipefail

root=$(realpath "$(dirname "$0")/../..")
fbink=$(realpath "$1")
file=$(realpath --canonicalize-missing "$2")
work=$(mktemp --directory)
trap 'rm --recursive --force "$work"' EXIT

cd "$root"
# What Rust brings is static, so that the libraries of the firmware do not matter.
FBINK_SOURCE="$fbink" CARGO_PROFILE_RELEASE_STRIP=true cargo zigbuild --release --locked \
  --target armv7-unknown-linux-musleabihf --package hearth-reader-kindle --package hearth-reader-pdf

cargo xtask bundle kindle --fbink "$fbink" "$work/drive"

mkdir --parents "$(dirname "$file")"
rm --force "$file"
(cd "$work/drive" && zip --quiet --recurse-paths "$file" .)
cp "$work/drive/extensions/hearth-reader/licenses/sources.txt" "$file.sources.txt"
