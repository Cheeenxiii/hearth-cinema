#!/usr/bin/env bash
# Checks that the file starts on a system that has nothing more than what
# Hearth promises to the programs it runs.
# Usage: check.sh <file>
set -euo pipefail

work=$(mktemp --directory)
trap 'rm --recursive --force "$work"' EXIT
file=$(realpath "$1")
(cd "$work" && "$file" --appimage-extract > /dev/null)

docker build --tag hearth-cinema-check - <<'IMAGE'
FROM debian:13-slim
RUN apt-get update --quiet && apt-get install --yes --quiet --no-install-recommends \
  libdrm2 libegl1 libfontconfig1 libfreetype6 libgbm1 libgl1 libgles2 libopengl0 \
  libpipewire-0.3-0t64 libva-drm2 libva-wayland2 libva2 libvulkan1 \
  libwayland-client0 libwayland-cursor0 libwayland-egl1 libxkbcommon0
IMAGE
docker run --rm --network none --volume "$work/squashfs-root:/program:ro" \
  --interactive hearth-cinema-check sh -eu <<'CHECK'
/program/AppRun --version
missing=$(find /program/usr/lib /program/usr/plugins /program/usr/qml -name '*.so*' -exec ldd {} + \
  | grep 'not found' | sort --unique || true)
if [ -n "$missing" ]; then
  echo "$missing"
  exit 1
fi
CHECK
