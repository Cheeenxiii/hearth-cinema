#!/usr/bin/env bash
# Checks that the application opens on an Android TV, that a film plays, that it
# obeys the remote, and that it shows the films of a drive once the viewer lets it
# read them. It needs `ffmpeg` and an emulator, the only device that adb sees.
# Usage: check.sh <file> <directory for the pictures of the screen>
set -euo pipefail

application=io.github.hearth_console.hearth_cinema
# Where every application can read what adb writes.
film=/data/local/tmp/film.mkv
pictures=$2
mkdir --parents "$pictures"
work=$(mktemp --directory)
trap 'rm --recursive "$work"' EXIT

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
  adb exec-out screencap -p > "$pictures/failure.png" || true
  adb logcat -d --uid "$(adb shell cmd package list packages -U "$application" | sed 's/.*uid://')" >&2 || true
  adb logcat -d -t 400 >&2
  exit 1
}

leave() {
  adb shell input keyevent KEYCODE_BACK
  ! runs 20 || fail 'the remote does not go back'
  is_sound
}

is_sound() {
  # What a lost device does not tell would pass for a good answer.
  adb get-state > /dev/null || fail 'the device is gone'
  crashes=$(adb logcat -d -b crash)
  ! grep "$application" <<< "$crashes" || fail 'it crashed'
}

# moves: whether the picture of the screen changes within a second.
moves() {
  adb exec-out screencap > "$work/before"
  sleep 1
  adb exec-out screencap > "$work/after"
  ! cmp --silent "$work/before" "$work/after"
}

stands() {
  ! moves
}

# plays: whether the film moves, for longer than the controls take to go away:
# they move over a frozen film too.
plays() {
  for ((change = 0; change < 8; change++)); do
    moves || return 1
  done
}

# shows: whether the film is on the screen, which would be darker than this
# without its test pattern, even with the controls shown.
shows() {
  light=$(adb exec-out screencap -p |
    ffmpeg -v error -f image2pipe -i - \
      -vf 'format=yuv420p,signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-' \
      -f null - |
    sed --quiet 's/.*YAVG=\([0-9]*\).*/\1/p')
  [ "$light" -gt 50 ]
}

# waits <command>...: until it succeeds, for half a minute at most.
waits() {
  for ((second = 0; second < 30; second++)); do
    ! "$@" || return 0
    sleep 1
  done
  return 1
}

in_system() {
  adb shell dumpsys activity activities | grep topResumedActivity | grep --quiet com.android.tv.settings
}

# reach: goes down the applications of the page of the system to this one.
reach() {
  row=$(adb exec-out uiautomator dump /dev/tty | tr '>' '\n' |
    grep --after-context 10 'focused="true"' | grep --max-count 1 --only-matching ' text="[^"]\+"')
  [ "$row" != ' text="Hearth Cinema"' ] || return 0
  adb shell input keyevent KEYCODE_DPAD_DOWN
  return 1
}

is_allowed() {
  adb shell appops get --uid "$application" MANAGE_EXTERNAL_STORAGE | grep --quiet allow
}

# is_new <process>: whether another one runs the application now.
is_new() {
  local now
  now=$(adb shell pidof "$application") && [ "$now" != "$1" ]
}

has_disk() {
  disk=$(adb shell sm list-disks | head -n 1) && [ -n "$disk" ]
}

is_mounted() {
  volume=$(adb shell sm list-volumes public | grep ' mounted ')
}

# prepare <film>: a drive with it, which is not plugged in yet.
prepare() {
  # Visible to adb too.
  adb shell sm set-force-adoptable on
  adb shell sm set-virtual-disk true
  waits has_disk || fail 'there is no drive'
  adb shell sm partition "$disk" public
  waits is_mounted || fail 'the drive is not mounted'
  adb push "$1" "/storage/${volume##* }/"
  adb shell sm unmount "${volume%% *}"
}

# plug: as most drives are, hidden from the applications that may not read all
# the files. The system then finds its drives again.
plug() {
  adb shell sm set-force-adoptable off
}

adb install -r "$1"
open
runs 20 || fail 'it does not open'
adb exec-out screencap -p > "$pictures/interface.png"
leave

ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=24:duration=60 \
  -f lavfi -i sine=duration=60 -c:v libx264 -pix_fmt yuv420p -c:a aac -y "$work/film.mkv"
adb push "$work/film.mkv" "$film"
adb shell chmod 644 "$film"
open --es applicationArguments "$film"
waits shows || fail 'the film does not show'
waits plays || fail 'the film does not play'
adb exec-out screencap -p > "$pictures/film.png"
adb shell input keyevent KEYCODE_MEDIA_PLAY_PAUSE
waits stands || fail 'the remote does not pause the film'
adb exec-out screencap -p > "$pictures/paused.png"
shows || fail 'the film goes away when it is paused'
adb shell input keyevent KEYCODE_MEDIA_PLAY_PAUSE
waits plays || fail 'the remote does not go on with the film'
leave

prepare "$work/film.mkv"
open
runs 20 || fail 'it does not open again'
plug
waits is_mounted || fail 'the drive is not plugged in'
sleep 5
adb exec-out screencap -p > "$pictures/question.png"
adb shell input keyevent KEYCODE_DPAD_CENTER
waits in_system || fail 'the system does not ask the viewer'
waits reach || fail 'the system does not know the application'
adb exec-out screencap -p > "$pictures/system.png"
process=$(adb shell pidof "$application")
adb shell input keyevent KEYCODE_DPAD_CENTER
waits is_allowed || fail 'the viewer cannot let it read the drive'
adb shell input keyevent KEYCODE_BACK
waits is_new "$process" || fail 'it does not start again'
runs 20 || fail 'it does not stay open with the drive'
adb exec-out screencap -p > "$pictures/drive.png"
adb shell input keyevent KEYCODE_DPAD_CENTER
sleep 5
adb exec-out screencap -p > "$pictures/title.png"
adb shell input keyevent KEYCODE_DPAD_CENTER
waits shows || fail 'the film of the drive does not show'
waits plays || fail 'the film of the drive does not play'
is_sound
