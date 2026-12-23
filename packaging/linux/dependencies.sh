#!/usr/bin/env bash
# Builds what decodes and draws the films, with only what the application uses,
# and gathers the notices and the addresses of the sources of what the file
# holds from elsewhere.
# Usage: dependencies.sh <directory to install to> <directory to work in>
set -euo pipefail

prefix=$(realpath --canonicalize-missing "$1")
work=$(realpath --canonicalize-missing "$2")
sources="$prefix/share/licenses/sources.txt"
mkdir --parents "$prefix/share/licenses" "$work"
: > "$sources"
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig"

# fetch <name> <address> <sha256>
fetch() {
  local archive="$work/$1.tar"
  curl --fail --silent --show-error --location --retry 3 --output "$archive" "$2"
  echo "$3  $archive" | sha256sum --check --quiet
  rm --recursive --force "${work:?}/$1"
  mkdir "$work/$1"
  tar --extract --file "$archive" --directory "$work/$1" --strip-components 1
  credit "$1" "$2"
}

# credit <name> <address>
# Keeps the notices of a source, and tells where it is.
credit() {
  local place="$prefix/share/licenses/$1"
  mkdir --parents "$place"
  (
    cd "$work/$1"
    find . -type f \( -iname '*licen[cs]e*' -o -iname 'copying*' -o -iname 'copyright*' \
      -o -path './LICENSES/*' \) -not -name '*.cmake' -not -name '*.yaml' -not -name '*.png' \
      -exec cp --parents --target-directory "$place" {} +
  )
  echo "$1 $2" >> "$sources"
}

# with_meson <name> <option>...
with_meson() {
  local source="$work/$1"
  shift
  meson setup "$source/build" "$source" --prefix "$prefix" --libdir lib \
    --buildtype release --auto-features disabled "$@"
  meson install -C "$source/build"
}

fetch dav1d https://code.videolan.org/videolan/dav1d/-/archive/1.5.1/dav1d-1.5.1.tar.gz \
  fa635e2bdb25147b1384007c83e15de44c589582bb3b9a53fc1579cb9d74b695
with_meson dav1d -Denable_tools=false -Denable_tests=false

fetch ffmpeg https://ffmpeg.org/releases/ffmpeg-7.1.3.tar.xz \
  f0bf043299db9e3caacb435a712fc541fbb07df613c4b893e8b77e67baf3adbe
(
  cd "$work/ffmpeg"
  ./configure --prefix="$prefix" --enable-shared --disable-static \
    --enable-gpl --enable-version3 --disable-autodetect --disable-programs --disable-doc \
    --disable-avdevice --disable-encoders --disable-muxers \
    --enable-libdav1d --enable-openssl --enable-vaapi --enable-libdrm --enable-zlib
  make --jobs="$(nproc)"
  make install
)

fetch libass https://github.com/libass/libass/releases/download/0.17.4/libass-0.17.4.tar.xz \
  78f1179b838d025e9c26e8fef33f8092f65611444ffa1bfc0cfac6a33511a05a
with_meson libass -Dfontconfig=enabled

# Its archives leave out the sources that it brings with it.
libplacebo=https://code.videolan.org/videolan/libplacebo.git
rm --recursive --force "$work/libplacebo"
git clone --quiet --depth 1 --branch v7.360.1 --recurse-submodules --shallow-submodules \
  "$libplacebo" "$work/libplacebo"
test "$(git -C "$work/libplacebo" rev-parse HEAD)" = cee9b076f2c63104ccfd497fa79c39a867293ec4
credit libplacebo "${libplacebo%.git}/-/tree/v7.360.1"
with_meson libplacebo -Dopengl=enabled -Ddemos=false

fetch mpv https://github.com/mpv-player/mpv/archive/refs/tags/v0.41.0.tar.gz \
  ee21092a5ee427353392360929dc64645c54479aefdb5babc5cfbb5fad626209
with_meson mpv -Dcplayer=false -Dlibmpv=true -Dlua=disabled -Dbuild-date=false \
  -Diconv=enabled -Duchardet=enabled -Dzlib=enabled \
  -Dpipewire=enabled -Dpulse=enabled \
  -Dplain-gl=enabled -Degl=enabled -Dwayland=enabled -Ddrm=enabled \
  -Dvaapi=enabled -Dvaapi-drm=enabled -Dvaapi-wayland=enabled

# Qt comes built, with the ICU that it uses.
qt=https://download.qt.io/archive/qt/6.8/6.8.3/submodules
fetch qtbase "$qt/qtbase-everywhere-src-6.8.3.tar.xz" \
  56001b905601bb9023d399f3ba780d7fa940f3e4861e496a7c490331f49e0b80
fetch qtdeclarative "$qt/qtdeclarative-everywhere-src-6.8.3.tar.xz" \
  1f03a2b8f5588b4face7da87926e9b2c1372b3a32157c52df07a75067a9db1af
fetch qtwayland "$qt/qtwayland-everywhere-src-6.8.3.tar.xz" \
  20fe385887d21190165a3180c17dcfc8b9a0e1da4ec76865b6334bdc709994b0
fetch icu https://github.com/unicode-org/icu/releases/download/release-73-2/icu4c-73_2-src.tgz \
  818a80712ed3caacd9b652305e01afc7fa167e6f2e94996da44b90c2ab604ce1

# So does the program that mounts the rest of the file, and starts what it
# holds.
runtime=https://github.com/AppImage/type2-runtime
fetch runtime "$runtime/archive/refs/tags/20251108.tar.gz" \
  4c4f6df4647c9f01f871d7edd3716d8aeeffda9d22ffbebe3fccd95a6ab52c95
curl --fail --silent --show-error --location --retry 3 --output "$prefix/runtime" \
  "$runtime/releases/download/20251108/runtime-x86_64"
echo "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  $prefix/runtime" \
  | sha256sum --check --quiet
