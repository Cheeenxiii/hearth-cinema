#!/usr/bin/env bash
# Gathers the notices and the addresses of the sources of what the package of an
# application for Android holds from elsewhere. For Hearth Cinema and Hearth
# Music, it builds, from Linux, what decodes the films and the songs and draws
# the films, with only what it uses. The program holds it all: the libraries are
# static.
# Usage: dependencies.sh <application> <arm64-v8a, armeabi-v7a or x86_64> \
#   <directory to install to> <directory to work in>
# `ANDROID_NDK_ROOT` is the directory of the NDK.
set -euo pipefail

application=$1
abi=$2
prefix=$(realpath --canonicalize-missing "$3")
work=$(realpath --canonicalize-missing "$4")
sources="$prefix/share/licenses/sources.txt"
mkdir --parents "$prefix/share/licenses" "$work"
: > "$sources"

# The first version that Qt runs on.
api=28
case $abi in
  arm64-v8a) target=aarch64-linux-android family=aarch64 openssl=android-arm64 ;;
  armeabi-v7a) target=armv7a-linux-androideabi family=arm openssl=android-arm ;;
  x86_64) target=x86_64-linux-android family=x86_64 openssl=android-x86_64 ;;
esac
tools="$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/bin"
export PATH="$tools:$PATH"
compiler="$target$api-clang"

cat > "$work/ndk.ini" <<FILE
[binaries]
c = '$compiler'
cpp = '$compiler++'
ar = 'llvm-ar'
strip = 'llvm-strip'
pkg-config = 'pkg-config'

[host_machine]
system = 'android'
cpu_family = '$family'
cpu = '$family'
endian = 'little'
FILE
meson_options=(--cross-file "$work/ndk.ini" --default-library static
  -Db_staticpic=true)
# Nothing of the system that builds.
export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"

source "$(dirname "$0")/../sources.sh"

# The library of C++ of the NDK goes in the package.
mkdir --parents "$prefix/share/licenses/ndk"
cp "$ANDROID_NDK_ROOT/NOTICE.toolchain" "$prefix/share/licenses/ndk"
echo "ndk https://android.googlesource.com/platform/ndk/+/refs/tags/ndk-r26b" >> "$sources"

if [ "$application" != hearth-reader ]; then
  fetch openssl https://github.com/openssl/openssl/releases/download/openssl-3.5.9/openssl-3.5.9.tar.gz \
    603f5602e2eef00d77fbd429d34dcd5822bb301757a1bc9cdb24c670f1eb859a
  (
    cd "$work/openssl"
    ./Configure "$openssl" -D__ANDROID_API__="$api" no-shared no-tests no-apps no-docs no-module \
      --prefix="$prefix" --libdir=lib
    make --jobs="$(nproc)"
    make install_sw
  )

  fetch expat https://github.com/libexpat/libexpat/releases/download/R_2_8_1/expat-2.8.1.tar.xz \
    10b195ee78160a908388180a8fe3603d4e9a12f4755fbf5f3816b23a9d750da0
  with_configure expat --host="$target" CC="$compiler" --enable-static --disable-shared \
    --without-xmlwf --without-examples --without-tests --without-docbook

  get uchardet
  cmake -S "$work/uchardet" -B "$work/uchardet/build" -G Ninja \
    -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_ROOT/build/cmake/android.toolchain.cmake" \
    -DANDROID_ABI="$abi" -DANDROID_PLATFORM="$api" \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
    -DBUILD_BINARY=OFF -DBUILD_STATIC=ON -DBUILD_SHARED_LIBS=OFF
  cmake --build "$work/uchardet/build" --target install

  get freetype
  with_meson freetype -Dzlib=system

  get fribidi
  with_meson fribidi -Dbin=false -Ddocs=false -Dtests=false

  get harfbuzz
  with_meson harfbuzz -Dfreetype=enabled -Dtests=disabled -Dutilities=disabled

  # It finds the typefaces of the system, for the subtitles, without a
  # configuration: Android has none.
  fetch fontconfig https://www.freedesktop.org/software/fontconfig/release/fontconfig-2.15.0.tar.xz \
    63a0658d0e06e0fa886106452b58ef04f21f58202ea02a94c39de0d3335d7c0e
  with_meson fontconfig -Ddoc=disabled -Dtests=disabled -Dtools=disabled -Dcache-build=disabled \
    -Ddefault-fonts-dirs=/system/fonts

  get dav1d
  with_meson dav1d -Denable_tools=false -Denable_tests=false

  get ffmpeg
  with_configure ffmpeg --enable-cross-compile --target-os=android --arch="$family" \
    --cc="$compiler" --cxx="$compiler++" --ar=llvm-ar --nm=llvm-nm --ranlib=llvm-ranlib \
    --strip=llvm-strip --pkg-config=pkg-config --pkg-config-flags=--static \
    --enable-static --disable-shared --enable-pic \
    --enable-gpl --enable-version3 --disable-autodetect --disable-programs --disable-doc \
    --disable-avdevice --disable-encoders --disable-muxers \
    --enable-libdav1d --enable-openssl --enable-jni --enable-mediacodec --enable-zlib \
    --extra-cflags="-I$prefix/include" --extra-ldflags="-L$prefix/lib"
  # FFmpeg installs this header although it is built without Vulkan, and
  # ffmpeg-sys-next, which binds whatever is there, rejects it on 32 bits.
  rm "$prefix/include/libavutil/hwcontext_vulkan.h"

  get libass
  with_meson libass -Dfontconfig=enabled

  get libplacebo
  with_meson libplacebo -Dopengl=enabled -Ddemos=false

  get mpv
  with_meson mpv -Dcplayer=false -Dlibmpv=true -Dlua=disabled -Dbuild-date=false \
    -Diconv=enabled -Duchardet=enabled -Dzlib=enabled \
    -Daudiotrack=enabled -Daaudio=disabled \
    -Dgl=enabled -Dplain-gl=enabled -Degl-android=enabled -Dandroid-media-ndk=enabled
fi

# Qt comes built.
get qtbase
get qtdeclarative
