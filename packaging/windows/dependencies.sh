#!/usr/bin/env bash
# Builds for Windows, from Linux, what decodes and draws the films, with only
# what the application uses, and gathers the notices and the addresses of the
# sources of what the installer holds from elsewhere.
# Usage: dependencies.sh <directory of toolchain.sh> <directory to install to> \
#   <directory to work in>
set -euo pipefail

here=$(realpath "$(dirname "$0")")
toolchain=$(realpath "$1/llvm-mingw")
prefix=$(realpath --canonicalize-missing "$2")
work=$(realpath --canonicalize-missing "$3")
export PATH="$toolchain/bin:$PATH"
sources="$prefix/share/licenses/sources.txt"
mkdir --parents "$prefix/share/licenses" "$work"
: > "$sources"
target=x86_64-w64-mingw32
meson_options=(--cross-file "$here/llvm-mingw.ini" --default-library shared
  -Dc_args="-I$prefix/include" -Dc_link_args="-L$prefix/lib"
  -Dcpp_args="-I$prefix/include" -Dcpp_link_args="-L$prefix/lib")
# Nothing of the system that builds.
export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"

source "$here/../sources.sh"

# with_configure <name> <option>...
with_configure() {
  (
    cd "$work/$1"
    ./configure --prefix="$prefix" "${@:2}"
    make --jobs="$(nproc)"
    make install
  )
}

# What every program that it builds holds.
place="$prefix/share/licenses/llvm-mingw"
mkdir --parents "$place"
cp "$toolchain/LICENSE.TXT" "$toolchain/$target/share/mingw32/"COPYING* "$place"
echo "llvm-mingw https://github.com/mstorsjo/llvm-mingw/tree/20250528" >> "$sources"

fetch zlib https://github.com/madler/zlib/releases/download/v1.3.1/zlib-1.3.1.tar.xz \
  38ef96b8dfe510d42707d9c781877914792541133e1870841463bfa73f883e32
make -C "$work/zlib" -f win32/Makefile.gcc --jobs="$(nproc)" PREFIX="$target-" SHARED_MODE=1 \
  BINARY_PATH="$prefix/bin" INCLUDE_PATH="$prefix/include" LIBRARY_PATH="$prefix/lib" install

fetch libiconv https://ftp.gnu.org/gnu/libiconv/libiconv-1.18.tar.gz \
  3b08f5f4f9b4eb82f151a7040bfd6fe6c6fb922efe4b1659c66ea933276965e8
with_configure libiconv --host="$target" --enable-shared --disable-static --disable-nls

fetch uchardet https://www.freedesktop.org/software/uchardet/releases/uchardet-0.0.8.tar.xz \
  e97a60cfc00a1c147a674b097bb1422abd9fa78a2d9ce3f3fdcc2e78a34ac5f0
cmake -S "$work/uchardet" -B "$work/uchardet/build" -G Ninja \
  -DCMAKE_SYSTEM_NAME=Windows -DCMAKE_C_COMPILER="$target-clang" \
  -DCMAKE_CXX_COMPILER="$target-clang++" -DCMAKE_RC_COMPILER="$target-windres" \
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
  -DBUILD_BINARY=OFF -DBUILD_STATIC=OFF
cmake --build "$work/uchardet/build" --target install

fetch freetype https://download.savannah.gnu.org/releases/freetype/freetype-2.13.3.tar.xz \
  0550350666d427c74daeb85d5ac7bb353acba5f76956395995311a9c6f063289
with_meson freetype -Dzlib=system

fetch fribidi https://github.com/fribidi/fribidi/releases/download/v1.0.16/fribidi-1.0.16.tar.xz \
  1b1cde5b235d40479e91be2f0e88a309e3214c8ab470ec8a2744d82a5a9ea05c
with_meson fribidi -Dbin=false -Ddocs=false -Dtests=false

fetch harfbuzz https://github.com/harfbuzz/harfbuzz/releases/download/11.2.1/harfbuzz-11.2.1.tar.xz \
  093714c8548a285094685f0bdc999e202d666b59eeb3df2ff921ab68b8336a49
with_meson harfbuzz -Dfreetype=enabled -Dtests=disabled -Dutilities=disabled

get dav1d
with_meson dav1d -Denable_tools=false -Denable_tests=false

get ffmpeg
with_configure ffmpeg --enable-cross-compile --cross-prefix="$target-" --target-os=mingw32 \
  --arch=x86_64 --cc="$target-clang" --cxx="$target-clang++" --pkg-config=pkg-config \
  --enable-shared --disable-static \
  --enable-gpl --enable-version3 --disable-autodetect --disable-programs --disable-doc \
  --disable-avdevice --disable-encoders --disable-muxers \
  --enable-libdav1d --enable-schannel --enable-d3d11va --enable-dxva2 --enable-zlib \
  --extra-cflags="-I$prefix/include" --extra-ldflags="-L$prefix/lib"

get libass
with_meson libass -Ddirectwrite=enabled -Dfontconfig=disabled

get libplacebo
with_meson libplacebo -Dopengl=enabled -Ddemos=false

get mpv
with_meson mpv -Dcplayer=false -Dlibmpv=true -Dlua=disabled -Dbuild-date=false \
  -Diconv=enabled -Duchardet=enabled -Dzlib=enabled \
  -Dwin32-threads=enabled -Dwasapi=enabled -Dgl=enabled -Dgl-win32=enabled -Dplain-gl=enabled \
  -Dd3d-hwaccel=enabled -Dd3d9-hwaccel=enabled -Dgl-dxinterop=enabled

# Qt comes built.
get qtbase
get qtdeclarative
