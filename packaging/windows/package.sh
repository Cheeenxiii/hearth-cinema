#!/usr/bin/env bash
# Builds the application for Windows, from Linux, and makes its installer.
# Beside it goes the list of where the sources of its content are.
# Usage: package.sh <directory of toolchain.sh> <directory of dependencies.sh> \
#   <file to make>
set -euo pipefail

here=$(realpath "$(dirname "$0")")
toolchain=$(realpath "$1")
dependencies=$(realpath "$2")
file=$(realpath --canonicalize-missing "$3")
work=$(mktemp --directory)
trap 'rm --recursive --force "$work"' EXIT

cd "$here/../.."
for_windows=("$here/run.sh" "$toolchain" "$dependencies")
"${for_windows[@]}" cargo build --release --locked --package hearth-cinema \
  --target x86_64-pc-windows-gnullvm
"${for_windows[@]}" cargo xtask bundle windows --dependencies "$dependencies" \
  --toolchain "$toolchain/llvm-mingw" "$work/hearth-cinema"

version=$(cargo pkgid --package hearth-cinema)
mkdir --parents "$(dirname "$file")"
makensis -V2 -WX -DPROGRAM="$work/hearth-cinema" -DVERSION="${version##*[#@]}" -DFILE="$file" \
  "$here/installer.nsi"
cp "$work/hearth-cinema/licenses/sources.txt" "$file.sources.txt"
