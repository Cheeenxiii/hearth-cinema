#!/usr/bin/env bash
# Builds an application, and packs it in one file with all that it brings.
# Beside it goes the list of where the sources of its content are.
# Usage: package.sh <application> <directory of dependencies.sh> <file to make>
set -euo pipefail

root=$(realpath "$(dirname "$0")/../..")
application=$1
dependencies=$(realpath "$2")
file=$(realpath --canonicalize-missing "$3")
work=$(mktemp --directory)
trap 'rm --recursive --force "$work"' EXIT

packages=(--package "$application")
if [ "$application" = hearth-reader ]; then
  packages+=(--package hearth-reader-pdf)
fi

cd "$root"
PKG_CONFIG_PATH="$dependencies/lib/pkgconfig" LD_LIBRARY_PATH="$dependencies/lib" \
  cargo build --release --locked "${packages[@]}"
cargo xtask bundle linux --dependencies "$dependencies" "$application" "$work/program"

mksquashfs "$work/program" "$work/content" -root-owned -noappend -comp zstd -quiet
mkdir --parents "$(dirname "$file")"
cat "$dependencies/runtime" "$work/content" > "$file"
chmod +x "$file"
cp "$work/program/usr/share/licenses/sources.txt" "$file.sources.txt"
