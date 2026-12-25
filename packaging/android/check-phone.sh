#!/usr/bin/env bash
# Checks that the application stays upright on a phone, off the bars of the
# system, that its films lie down and wait while another application is shown, that
# it shows a drive without a network, and that a tablet turns freely.
# Usage: check-phone.sh <file> <directory for the pictures of the screen>
set -euo pipefail

pictures=$2
launcher=LAUNCHER
source "$(dirname "$0")/emulator.sh"

# picture <name>
picture() {
  adb exec-out screencap -p > "$pictures/$1.png"
}

# size: the width and the height of the screen, which a picture starts with.
size() {
  adb exec-out screencap | od --address-radix n --format u4 --read-bytes 8
}

is_upright() {
  local width height
  read -r width height < <(size) && [ "$width" -lt "$height" ]
}

lies_down() {
  local width height
  read -r width height < <(size) && [ "$width" -gt "$height" ]
}

# hold <quarters of a turn>: turns the device in the hands of the viewer.
hold() {
  adb shell settings put system accelerometer_rotation 0
  adb shell settings put system user_rotation "$1"
}

# tap <percents of the width> <percents of the height>
tap() {
  local width height
  read -r width height < <(size)
  adb shell input tap $((width * $1 / 100)) $((height * $2 / 100))
}

adb install -r "$1"
open
runs 20 || fail 'it does not open'
picture interface
is_upright || fail 'the pages are not upright'
hold 1
sleep 3
is_upright || fail 'the pages turn with the phone'
hold 0
leave

push_film
open --es applicationArguments "$film"
waits lies_down || fail 'the film does not lie down'
waits shows || fail 'the film does not show'
waits plays || fail 'the film does not play'
tap 50 30
sleep 1
picture film
adb shell input keyevent KEYCODE_HOME
sleep 5
open
waits lies_down || fail 'the film is not there any more'
sleep 5
stands || fail 'the film has gone on without the viewer'
shows || fail 'the film came back black'
picture back
adb shell input keyevent KEYCODE_MEDIA_PLAY_PAUSE
waits plays || fail 'the film does not go on'
adb shell am force-stop "$application"

adb shell cmd connectivity airplane-mode enable
prepare "$work/film.mkv"
adb shell appops set --uid "$application" MANAGE_EXTERNAL_STORAGE allow
plug
waits is_mounted || fail 'the drive is not plugged in'
# As a newer version does.
adb install -r "$1"
open
runs 20 || fail 'it does not open with the drive'
picture drive
tap 90 95
sleep 3
picture list
adb shell input keyevent KEYCODE_BACK
sleep 3
adb shell input keyevent KEYCODE_DPAD_CENTER
sleep 5
picture title
adb shell input keyevent KEYCODE_DPAD_CENTER
waits lies_down || fail 'the film of the drive does not lie down'
waits shows || fail 'the film of the drive does not show'
waits plays || fail 'the film of the drive does not play'
adb shell input keyevent KEYCODE_BACK
waits is_upright || fail 'the pages do not come back upright'
adb shell am force-stop "$application"

adb shell wm size 1600x2560
adb shell wm density 320
open
runs 10 || fail 'it does not open on a tablet'
is_upright || fail 'a tablet is not upright'
picture tablet
hold 1
waits lies_down || fail 'a tablet does not turn'
sleep 3
picture tablet-lying-down
is_sound
