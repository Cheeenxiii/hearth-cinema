#!/usr/bin/env bash
# Builds what decodes and draws the films, with only what the application uses.
# Usage: dependencies.sh <directory to install to> <directory to work in>
set -euo pipefail

prefix=$(realpath --canonicalize-missing "$1")
work=$(realpath --canonicalize-missing "$2")
mkdir --parents "$prefix" "$work"
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig"

# fetch <name> <address> <sha256>
fetch() {
  local archive="$work/$1.tar"
  curl --fail --silent --show-error --location --retry 3 --output "$archive" "$2"
  echo "$3  $archive" | sha256sum --check --quiet
  rm --recursive --force "${work:?}/$1"
  mkdir "$work/$1"
  tar --extract --file "$archive" --directory "$work/$1" --strip-components 1
}

# licences <name> <file>...
licences() {
  local source="$work/$1"
  local place="$prefix/share/licenses/$1"
  shift
  install -D --mode 0644 --target-directory "$place" "${@/#/$source/}"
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
licences dav1d COPYING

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
licences ffmpeg LICENSE.md COPYING.GPLv3 COPYING.LGPLv3

fetch libass https://github.com/libass/libass/releases/download/0.17.4/libass-0.17.4.tar.xz \
  78f1179b838d025e9c26e8fef33f8092f65611444ffa1bfc0cfac6a33511a05a
with_meson libass -Dfontconfig=enabled
licences libass COPYING

# Its archives leave out the sources that it brings with it.
libplacebo=cee9b076f2c63104ccfd497fa79c39a867293ec4
rm --recursive --force "$work/libplacebo"
git clone --quiet --depth 1 --branch v7.360.1 --recurse-submodules --shallow-submodules \
  https://code.videolan.org/videolan/libplacebo.git "$work/libplacebo"
test "$(git -C "$work/libplacebo" rev-parse HEAD)" = "$libplacebo"
with_meson libplacebo -Dopengl=enabled -Ddemos=false
licences libplacebo LICENSE

fetch mpv https://github.com/mpv-player/mpv/archive/refs/tags/v0.41.0.tar.gz \
  ee21092a5ee427353392360929dc64645c54479aefdb5babc5cfbb5fad626209
with_meson mpv -Dcplayer=false -Dlibmpv=true -Dlua=disabled -Dbuild-date=false \
  -Diconv=enabled -Duchardet=enabled -Dzlib=enabled \
  -Dpipewire=enabled -Dpulse=enabled \
  -Dplain-gl=enabled -Degl=enabled -Dwayland=enabled -Ddrm=enabled \
  -Dvaapi=enabled -Dvaapi-drm=enabled -Dvaapi-wayland=enabled
licences mpv Copyright LICENSE.GPL LICENSE.LGPL
