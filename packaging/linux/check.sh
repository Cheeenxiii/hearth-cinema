#!/usr/bin/env bash
# Checks that the interface opens on a system that has nothing more than what
# Hearth promises to the programs it runs. It needs Docker and Xvfb.
# Usage: check.sh <file>
set -euo pipefail

work=$(mktemp --directory)
screen=
trap 'rm --recursive --force "$work"; if [ -n "$screen" ]; then kill "$screen"; fi' EXIT
file=$(realpath "$1")
(cd "$work" && "$file" --appimage-extract > /dev/null)

docker build --tag hearth-check - <<'IMAGE'
FROM debian:13-slim
RUN apt-get update --quiet && apt-get install --yes --quiet --no-install-recommends \
  libdrm2 libegl1 libfontconfig1 libfreetype6 libgbm1 libgl1 libgl1-mesa-dri \
  libgles2 libopengl0 \
  libpipewire-0.3-0t64 libva-drm2 libva-wayland2 libva2 libvulkan1 \
  libwayland-client0 libwayland-cursor0 libwayland-egl1 libxkbcommon0
IMAGE
docker run --rm --network none --volume "$work/squashfs-root:/program:ro" \
  --interactive hearth-check sh -eu <<'CHECK'
missing=$(find /program/usr/bin /program/usr/lib /program/usr/plugins /program/usr/qml -type f \
  \( -perm /111 -o -name '*.so*' \) -exec ldd {} + \
  | grep 'not found' | sort --unique || true)
if [ -n "$missing" ]; then
  echo "$missing"
  exit 1
fi
CHECK

# It writes the number of the display once it listens.
mkfifo "$work/display"
Xvfb -displayfd 3 -screen 0 1280x720x24 -ac 3> "$work/display" &
screen=$!
read -r display < "$work/display"
# It ends by itself only when it cannot open.
status=0
docker run --rm --network none --volume "$work/squashfs-root:/program:ro" \
  --volume /tmp/.X11-unix:/tmp/.X11-unix --env "DISPLAY=:$display" --env HOME=/tmp \
  hearth-check timeout 10 /program/AppRun || status=$?
test "$status" = 124
