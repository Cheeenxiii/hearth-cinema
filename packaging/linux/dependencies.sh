#!/usr/bin/env bash
# Gathers the notices and the addresses of the sources of what the file of an
# application holds from elsewhere. For Hearth Cinema and Hearth Music, it builds
# what decodes the films and the songs and draws the films, with only what it uses.
# Usage: dependencies.sh <application> <directory to install to> \
#   <directory to work in>
set -euo pipefail

application=$1
prefix=$(realpath --canonicalize-missing "$2")
work=$(realpath --canonicalize-missing "$3")
sources="$prefix/share/licenses/sources.txt"
mkdir --parents "$prefix/share/licenses" "$work"
: > "$sources"
meson_options=()
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig"

source "$(dirname "$0")/../sources.sh"

if [ "$application" != hearth-reader ]; then
  get dav1d
  with_meson dav1d -Denable_tools=false -Denable_tests=false

  get ffmpeg
  (
    cd "$work/ffmpeg"
    ./configure --prefix="$prefix" --enable-shared --disable-static \
      --enable-gpl --enable-version3 --disable-autodetect --disable-programs --disable-doc \
      --disable-avdevice --disable-encoders --disable-muxers \
      --enable-libdav1d --enable-openssl --enable-vaapi --enable-libdrm --enable-zlib
    make --jobs="$(nproc)"
    make install
  )

  get libass
  with_meson libass -Dfontconfig=enabled

  get libplacebo
  with_meson libplacebo -Dopengl=enabled -Ddemos=false

  get mpv
  with_meson mpv -Dcplayer=false -Dlibmpv=true -Dlua=disabled -Dbuild-date=false \
    -Diconv=enabled -Duchardet=enabled -Dzlib=enabled \
    -Dpipewire=enabled -Dpulse=enabled \
    -Dplain-gl=enabled -Degl=enabled -Dwayland=enabled -Ddrm=enabled \
    -Dvaapi=enabled -Dvaapi-drm=enabled -Dvaapi-wayland=enabled
fi

# Qt comes built, with the ICU that it uses.
get qtbase
get qtdeclarative
fetch qtwayland "$qt/qtwayland-everywhere-src-6.8.3.tar.xz" \
  20fe385887d21190165a3180c17dcfc8b9a0e1da4ec76865b6334bdc709994b0
fetch icu https://github.com/unicode-org/icu/releases/download/release-73-2/icu4c-73_2-src.tgz \
  818a80712ed3caacd9b652305e01afc7fa167e6f2e94996da44b90c2ab604ce1

# So does the program that mounts the rest of the file, and starts what it
# holds.
runtime=https://github.com/AppImage/type2-runtime
fetch runtime "$runtime/archive/refs/tags/20251108.tar.gz" \
  4c4f6df4647c9f01f871d7edd3716d8aeeffda9d22ffbebe3fccd95a6ab52c95
system=$(uname --machine)
curl --fail --silent --show-error --location --retry 3 --output "$prefix/runtime" \
  "$runtime/releases/download/20251108/runtime-$system"
case $system in
  x86_64) sum=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64) sum=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
esac
echo "$sum  $prefix/runtime" | sha256sum --check --quiet
