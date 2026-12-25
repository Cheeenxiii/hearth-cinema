#!/usr/bin/env bash
# Builds an application for Android, from Linux, and packs it for these
# architectures. Beside it goes the list of where the sources of its content are.
# Usage: package.sh <application> <directory of toolchain.sh> \
#   <directory with one of dependencies.sh for each architecture> \
#   <file to make> <arm64-v8a, armeabi-v7a or x86_64>...
# `KEYSTORE` is the file of the key that signs it, `KEYSTORE_PASSWORD` its
# password: Android only replaces an application with one of the same key.
# Without, the key is made for this file alone.
set -euo pipefail

here=$(realpath "$(dirname "$0")")
application=$1
toolchain=$(realpath "$2")
dependencies=$(realpath "$3")
file=$(realpath --canonicalize-missing "$4")
shift 4
KEYSTORE=${KEYSTORE:+$(realpath "$KEYSTORE")}
work=$(mktemp --directory)
trap 'rm --recursive --force "$work"' EXIT

cd "$here/../.."
packages=(--package "$application-android")
if [ "$application" = hearth-reader ]; then
  packages+=(--package hearth-reader-pdf)
fi
abis=()
for abi in "$@"; do
  case $abi in
    arm64-v8a) system=aarch64-linux-android ;;
    armeabi-v7a) system=armv7-linux-androideabi ;;
    x86_64) system=x86_64-linux-android ;;
  esac
  "$here/run.sh" "$abi" "$toolchain" "$dependencies/$abi" \
    cargo build --release --locked "${packages[@]}" --target "$system"
  abis+=(--abi "$abi")
done
cargo xtask bundle android "${abis[@]}" --dependencies "$dependencies" \
  --toolchain "$toolchain" "$application" "$work/$application"

if [ -z "$KEYSTORE" ]; then
  KEYSTORE="$work/key" KEYSTORE_PASSWORD=unused
  keytool -genkeypair -keystore "$KEYSTORE" -storepass "$KEYSTORE_PASSWORD" -alias "$application" \
    -dname "CN=$application" -keyalg RSA -keysize 4096 -validity 10000
fi
qmake=${QMAKE:-$(command -v qmake6)}
"$("$qmake" -query QT_HOST_BINS)/androiddeployqt" --input "$work/$application/settings.json" \
  --output "$work/$application/package" --android-platform android-35 --gradle --release
unsigned="$work/$application/package/build/outputs/apk/release/package-release-unsigned.apk"
tools="$toolchain/sdk/build-tools/35.0.0"
mkdir --parents "$(dirname "$file")"
"$tools/zipalign" -f -p 4 "$unsigned" "$work/aligned.apk"
KEYSTORE_PASSWORD="$KEYSTORE_PASSWORD" "$tools/apksigner" sign \
  --v4-signing-enabled false --ks "$KEYSTORE" \
  --ks-pass env:KEYSTORE_PASSWORD --out "$file" "$work/aligned.apk"
cp "$work/$application/source/assets/licenses/sources.txt" "$file.sources.txt"
