# What the scripts that build the dependencies share. They set `prefix`, where
# to install, `work`, where to build, `sources`, the list of where the sources
# are, and `meson_options`, those of every source built with Meson.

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
    --buildtype release --auto-features disabled "${meson_options[@]}" "$@"
  meson install -C "$source/build"
}

# with_configure <name> <option>...
with_configure() {
  (
    cd "$work/$1"
    ./configure --prefix="$prefix" "${@:2}"
    make --jobs="$(nproc)"
    make install
  )
}

qt=https://download.qt.io/archive/qt/6.8/6.8.3/submodules

# get <name>
# Fetches one of those that several systems need.
get() {
  case $1 in
    uchardet)
      fetch uchardet https://www.freedesktop.org/software/uchardet/releases/uchardet-0.0.8.tar.xz \
        e97a60cfc00a1c147a674b097bb1422abd9fa78a2d9ce3f3fdcc2e78a34ac5f0
      ;;
    freetype)
      fetch freetype https://download.savannah.gnu.org/releases/freetype/freetype-2.13.3.tar.xz \
        0550350666d427c74daeb85d5ac7bb353acba5f76956395995311a9c6f063289
      ;;
    fribidi)
      fetch fribidi https://github.com/fribidi/fribidi/releases/download/v1.0.16/fribidi-1.0.16.tar.xz \
        1b1cde5b235d40479e91be2f0e88a309e3214c8ab470ec8a2744d82a5a9ea05c
      ;;
    harfbuzz)
      fetch harfbuzz https://github.com/harfbuzz/harfbuzz/releases/download/11.2.1/harfbuzz-11.2.1.tar.xz \
        093714c8548a285094685f0bdc999e202d666b59eeb3df2ff921ab68b8336a49
      ;;
    dav1d)
      fetch dav1d https://code.videolan.org/videolan/dav1d/-/archive/1.5.1/dav1d-1.5.1.tar.gz \
        fa635e2bdb25147b1384007c83e15de44c589582bb3b9a53fc1579cb9d74b695
      ;;
    ffmpeg)
      fetch ffmpeg https://ffmpeg.org/releases/ffmpeg-7.1.3.tar.xz \
        f0bf043299db9e3caacb435a712fc541fbb07df613c4b893e8b77e67baf3adbe
      ;;
    libass)
      fetch libass https://github.com/libass/libass/releases/download/0.17.4/libass-0.17.4.tar.xz \
        78f1179b838d025e9c26e8fef33f8092f65611444ffa1bfc0cfac6a33511a05a
      ;;
    libplacebo)
      # Its archives leave out the sources that it brings with it.
      local libplacebo=https://code.videolan.org/videolan/libplacebo.git
      rm --recursive --force "$work/libplacebo"
      git clone --quiet --depth 1 --branch v7.360.1 --recurse-submodules --shallow-submodules \
        "$libplacebo" "$work/libplacebo"
      test "$(git -C "$work/libplacebo" rev-parse HEAD)" = cee9b076f2c63104ccfd497fa79c39a867293ec4
      credit libplacebo "${libplacebo%.git}/-/tree/v7.360.1"
      ;;
    mpv)
      fetch mpv https://github.com/mpv-player/mpv/archive/refs/tags/v0.41.0.tar.gz \
        ee21092a5ee427353392360929dc64645c54479aefdb5babc5cfbb5fad626209
      # Without it, films are sometimes black. mpv has it since 0.42, which needs
      # a newer Wayland than the build for Linux has.
      patch --directory "$work/mpv" --strip 1 < "$(dirname "${BASH_SOURCE[0]}")/mpv-scaler-lut.patch"
      echo "mpv https://github.com/mpv-player/mpv/commit/72d43dc9c999a21d867cdc0f934f3e4cd2195aa9" >> "$sources"
      ;;
    qtbase)
      fetch qtbase "$qt/qtbase-everywhere-src-6.8.3.tar.xz" \
        56001b905601bb9023d399f3ba780d7fa940f3e4861e496a7c490331f49e0b80
      ;;
    qtdeclarative)
      fetch qtdeclarative "$qt/qtdeclarative-everywhere-src-6.8.3.tar.xz" \
        1f03a2b8f5588b4face7da87926e9b2c1372b3a32157c52df07a75067a9db1af
      ;;
  esac
}
