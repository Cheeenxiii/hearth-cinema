#!/usr/bin/env bash
# Builds the application, and packs it in one file with all that it brings.
# Beside it goes the list of where the sources of its content are.
# Usage: package.sh <directory of dependencies.sh> <file to make>
set -euo pipefail

root=$(realpath "$(dirname "$0")/../..")
dependencies=$(realpath "$1")
file=$(realpath --canonicalize-missing "$2")
work=$(mktemp --directory)
trap 'rm --recursive --force "$work"' EXIT

cd "$root"
PKG_CONFIG_PATH="$dependencies/lib/pkgconfig" LD_LIBRARY_PATH="$dependencies/lib" \
  cargo build --release --locked --package hearth-cinema
cargo xtask bundle linux --dependencies "$dependencies" "$work/hearth-cinema"

mksquashfs "$work/hearth-cinema" "$work/content" -root-owned -noappend -comp zstd -quiet
mkdir --parents "$(dirname "$file")"
cat "$dependencies/runtime" "$work/content" > "$file"
chmod +x "$file"
cp "$work/hearth-cinema/usr/share/licenses/sources.txt" "$file.sources.txt"
