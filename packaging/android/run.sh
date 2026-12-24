#!/usr/bin/env bash
# Runs a command with what it takes to build for Android, from Linux.
# Usage: run.sh <arm64-v8a, armeabi-v7a or x86_64> <directory of toolchain.sh> \
#   <directory of dependencies.sh> <command>...
# `QMAKE` is the qmake of the same version of Qt for Linux, whose tools run.
set -euo pipefail

abi=$1
qt=$(realpath "$2/qt/$abi")
tools=$(realpath "$2"/sdk/ndk/*/toolchains/llvm/prebuilt/linux-x86_64)
dependencies=$(realpath "$3")
qmake=$(realpath "${QMAKE:-$(command -v qmake6)}")
# Always the same one: the build starts over when the path of qmake changes.
work=$(realpath "$(dirname "$0")/../..")/target/android/$abi
mkdir --parents "$work/lib"

case $abi in
  arm64-v8a) system=aarch64-linux-android compiler=$system ;;
  armeabi-v7a) system=armv7-linux-androideabi compiler=armv7a-linux-androideabi ;;
  x86_64) system=x86_64-linux-android compiler=$system ;;
esac
# The first version that Qt runs on.
compiler="$tools/bin/${compiler}28-clang"

# The names of the libraries of Qt end with the architecture, which cxx-qt does
# not know. The programs keep the names that the libraries give themselves.
for library in "$qt"/lib/libQt6*_"$abi".so; do
  name=$(basename "$library")
  ln --symbolic --force "$library" "$work/lib/${name%_"$abi".so}.so"
done

cat > "$work/qt.conf" <<CONF
[Paths]
Prefix = $qt
HostPrefix = $(dirname "$(dirname "$qmake")")
HostData = $qt
HostSpec = linux-g++
TargetSpec = android-clang
CONF
cat > "$work/qmake" <<SCRIPT
#!/bin/sh
exec '$qmake' -qtconf '$work/qt.conf' "\$@"
SCRIPT
chmod +x "$work/qmake"
export QMAKE="$work/qmake"
# The Qt of Android cannot read what its tools would compress with it.
export CXX_QT_AUTORCC_OPTIONS=--no-zstd

export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR="$dependencies/lib/pkgconfig"
variable=${system//-/_}
export "CC_$variable=$compiler" "CXX_$variable=$compiler++" "AR_$variable=$tools/bin/llvm-ar"
export "BINDGEN_EXTRA_CLANG_ARGS_$variable=--sysroot=$tools/sysroot"
export "CARGO_TARGET_${variable^^}_LINKER=$compiler"
# What is missing in a library is otherwise only known as it is opened.
export "CARGO_TARGET_${variable^^}_RUSTFLAGS=-Lnative=$work/lib -Clink-arg=-Wl,--no-undefined"

exec "${@:4}"
