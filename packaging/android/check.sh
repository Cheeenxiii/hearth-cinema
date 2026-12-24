#!/usr/bin/env bash
# Checks that the application opens on an Android TV, that a film plays, and that
# the remote goes back. It needs `ffmpeg` and one device that adb sees.
# Usage: check.sh <file> <directory for the pictures of the screen>
set -euo pipefail

application=io.github.cheeenxiii.hearth_cinema
files=/sdcard/Android/data/$application/files
pictures=$2
mkdir --parents "$pictures"
film=$(mktemp --suffix .mkv)
trap 'rm "$film"' EXIT

# open <argument>...
open() {
  adb shell am start -W -a android.intent.action.MAIN \
    -c android.intent.category.LEANBACK_LAUNCHER -n "$application/.CinemaActivity" "$@"
}

# runs <seconds>: whether it does for so long.
runs() {
  for ((second = 0; second < $1; second++)); do
    adb shell pidof "$application" > /dev/null || return 1
    sleep 1
  done
}

# fail <reason>
fail() {
  echo "$1" >&2
  adb logcat -d -t 400 >&2
  exit 1
}

leave() {
  adb shell input keyevent KEYCODE_BACK
  ! runs 20 || fail 'the remote does not go back'
}

adb install -r "$1"
open
runs 20 || fail 'it does not open'
adb exec-out screencap -p > "$pictures/interface.png"
leave

ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=24:duration=60 \
  -f lavfi -i sine=duration=60 -c:v libx264 -pix_fmt yuv420p -c:a aac -y "$film"
adb shell mkdir -p "$files"
adb push "$film" "$files/film.mkv"
open --es applicationArguments "$files/film.mkv"
runs 15 || fail 'the film does not open'
adb exec-out screencap -p > "$pictures/film.png"
