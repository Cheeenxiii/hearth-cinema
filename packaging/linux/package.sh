#!/usr/bin/env bash
# Builds the application, and packs it in one file with all that it brings.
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
cargo xtask bundle --dependencies "$dependencies" "$work/hearth-cinema"

# The program that mounts the rest of the file, and starts what it holds.
curl --fail --silent --show-error --location --retry 3 --output "$work/runtime" \
  https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
echo "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  $work/runtime" \
  | sha256sum --check --quiet

mksquashfs "$work/hearth-cinema" "$work/content" -root-owned -noappend -comp zstd -quiet
mkdir --parents "$(dirname "$file")"
cat "$work/runtime" "$work/content" > "$file"
chmod +x "$file"
