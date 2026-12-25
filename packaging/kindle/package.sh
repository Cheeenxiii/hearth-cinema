#!/usr/bin/env bash
# Builds Hearth Reader for a Kindle, and packs what is to be copied to it.
# Usage: package.sh <directory of dependencies.sh> <file to make>
set -euo pipefail

root=$(realpath "$(dirname "$0")/../..")
fbink=$(realpath "$1")
file=$(realpath --canonicalize-missing "$2")
target=armv7-unknown-linux-musleabihf
work=$(mktemp --directory)
trap 'rm --recursive --force "$work"' EXIT

cd "$root"
# What Rust brings is static, so that the libraries of the firmware do not matter.
FBINK_SOURCE="$fbink" CARGO_PROFILE_RELEASE_STRIP=true cargo zigbuild --release --locked \
  --target "$target" --package hearth-reader-kindle --package hearth-reader-pdf

extension="$work/extensions/hearth-reader"
mkdir --parents "$extension/licenses" "$work/documents" "$work/books"
cp packaging/kindle/extension/{config.xml,menu.json,start.sh} "$extension"
cp "target/$target/release/"{hearth-reader-kindle,hearth-reader-pdf} "$extension"
cp packaging/kindle/hearth-reader.sh "$work/documents"
cp LICENSE "$extension/licenses/hearth-reader.txt"
cp "$fbink/LICENSE" "$extension/licenses/fbink.txt"
cp reader/core/assets/literata/OFL.txt "$extension/licenses/literata.txt"
cp kit-ui/assets/manrope/OFL.txt "$extension/licenses/manrope.txt"
echo "fbink https://github.com/NiLuJe/FBInk/tree/$(git -C "$fbink" rev-parse HEAD)" \
  > "$extension/licenses/sources.txt"

mkdir --parents "$(dirname "$file")"
rm --force "$file"
(cd "$work" && zip --quiet --recurse-paths "$file" extensions documents books)
