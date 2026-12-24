#!/usr/bin/env bash
# Runs a command with what it takes to build for Windows, from Linux.
# Usage: run.sh <directory of toolchain.sh> <directory of dependencies.sh> \
#   <command>...
# `QMAKE` is the qmake of the same version of Qt for Linux, whose tools run.
set -euo pipefail

toolchain=$(realpath "$1/llvm-mingw")
qt=$(realpath "$1/qt")
dependencies=$(realpath "$2")
qmake=$(realpath "${QMAKE:-$(command -v qmake6)}")
# Always the same one: the build starts over when the path of qmake changes.
work=$(realpath "$(dirname "$0")/../..")/target/windows
mkdir --parents "$work"

cat > "$work/qt.conf" <<CONF
[Paths]
Prefix = $qt
HostPrefix = $(dirname "$(dirname "$qmake")")
HostData = $qt
HostSpec = linux-g++
TargetSpec = win32-clang-g++
CONF
cat > "$work/qmake" <<SCRIPT
#!/bin/sh
exec '$qmake' -qtconf '$work/qt.conf' "\$@"
SCRIPT
chmod +x "$work/qmake"
export QMAKE="$work/qmake"
# The Qt of Windows cannot read what its tools would compress with it.
export CXX_QT_AUTORCC_OPTIONS=--no-zstd

export PATH="$toolchain/bin:$PATH"
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR="$dependencies/lib/pkgconfig"
compiler=x86_64-w64-mingw32
export CC_x86_64_pc_windows_gnullvm="$compiler-clang"
export CXX_x86_64_pc_windows_gnullvm="$compiler-clang++"
export AR_x86_64_pc_windows_gnullvm="$compiler-ar"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$compiler-clang"
# The headers of Windows bring the instructions of the processor, which bindgen
# cannot describe, and nothing uses.
export BINDGEN_EXTRA_CLANG_ARGS_x86_64_pc_windows_gnullvm="--target=$compiler \
  --sysroot=$toolchain/$compiler -D__X86INTRIN_H"

exec "${@:3}"
