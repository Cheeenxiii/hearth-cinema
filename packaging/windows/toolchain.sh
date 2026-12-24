#!/usr/bin/env bash
# Fetches what builds for Windows from Linux: llvm-mingw, and Qt built with it.
# Usage: toolchain.sh <directory to make>
set -euo pipefail

directory=$(realpath --canonicalize-missing "$1")
mkdir --parents "$directory/llvm-mingw" "$directory/qt"
archive=$(mktemp)
trap 'rm "$archive"' EXIT

# fetch <address> <sha256>
fetch() {
  curl --fail --silent --show-error --location --retry 3 --output "$archive" "$1"
  echo "$2  $archive" | sha256sum --check --quiet
}

fetch https://github.com/mstorsjo/llvm-mingw/releases/download/20250528/llvm-mingw-20250528-ucrt-ubuntu-22.04-x86_64.tar.xz \
  b6a446193e65ef43ac393dd0767824e4a2c0a6a099505d990a5e56b867a47b40
tar --extract --file "$archive" --directory "$directory/llvm-mingw" --strip-components 1

qt=https://download.qt.io/online/qtsdkrepository/windows_x86/desktop/qt6_683/qt6_683/qt.qt6.683.win64_llvm_mingw
system=Windows-Windows_11_23H2-Clang-Windows-Windows_11_23H2-X86_64
fetch "$qt/6.8.3-202503201308qtbase-$system.7z" \
  c26bf42dbc7264279e8cd02aae6da2119e21647dc5d25fdbf18436b87889a060
7z x -y -bd -bso0 "-o$directory/qt" "$archive"
fetch "$qt/6.8.3-202503201308qtdeclarative-$system.7z" \
  c764fc29b7a98a7b448eec01fc0ee1d4fa3905f4123c6e7f9f58403e093ea90c
7z x -y -bd -bso0 "-o$directory/qt" "$archive"
