#!/usr/bin/env bash
# Fetches what builds for Android from Linux: its SDK with the NDK, whose licence
# (https://developer.android.com/studio/terms) this accepts, and Qt.
# Usage: toolchain.sh <directory to make> <arm64-v8a, armeabi-v7a or x86_64>...
set -euo pipefail

directory=$(realpath --canonicalize-missing "$1")
shift
work=$(mktemp --directory)
trap 'rm --recursive "$work"' EXIT

# fetch <address> <sha256>
fetch() {
  curl --fail --silent --show-error --location --retry 3 --output "$work/archive" "$1"
  echo "$2  $work/archive" | sha256sum --check --quiet
}

fetch https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip \
  2d2d50857e4eb553af5a6dc3ad507a17adf43d115264b1afc116f95c92e5e258
unzip -q "$work/archive" -d "$work"
manager=("$work/cmdline-tools/bin/sdkmanager" "--sdk_root=$directory/sdk")
# It closes the pipe once all is accepted.
(yes || true) | "${manager[@]}" --licenses > "$work/log"
"${manager[@]}" "platforms;android-35" "build-tools;35.0.0" "platform-tools" \
  "ndk;26.1.10909125" > "$work/log"

qt=https://download.qt.io/online/qtsdkrepository/all_os/android/qt6_683
for abi in "$@"; do
  # The system that built it is in the name, and does not matter.
  case $abi in
    arm64-v8a)
      name=arm64_v8a built=MacOS-MacOS_13-Clang-Android-Android_ANY-ARM64
      base=83b195dc06e8543011c7a0abe4442789027bf110ba37d28dc2574d3401e537c1
      declarative=fb69160afade9386dd5a93eabdf5c95e67fecfeb766b258be3fe360a725a0937
      ;;
    armeabi-v7a)
      name=armv7 built=Windows-Windows_10_22H2-Clang-Android-Android_ANY-ARMv7
      base=6df0243dd4850c942ed13a62e01680eb0ce7ea68f1ed58a5e384cfb239e41905
      declarative=a2d9d7631dc1f6615049eb3747ab0130ef8cee7e311b6b92c2adfc1999ed3b3a
      ;;
    x86_64)
      name=x86_64 built=Linux-RHEL_8_10-Clang-Android-Android_ANY-X86_64
      base=15daf309da20896f59f66dd8e3eff6d94c678609081de0aa3ac5342dfa94a64c
      declarative=8dab231f15f4bf0223606cd116b8217e9075a2f664b3d1ac25ce5d9d094165ac
      ;;
  esac
  archives="$qt/qt6_683_$name/qt.qt6.683.android_$name/6.8.3-0-202503201334"
  fetch "${archives}qtbase-$built.7z" "$base"
  7z x -y -bd -bso0 "-o$directory/qt/$abi" "$work/archive"
  fetch "${archives}qtdeclarative-$built.7z" "$declarative"
  7z x -y -bd -bso0 "-o$directory/qt/$abi" "$work/archive"
done
