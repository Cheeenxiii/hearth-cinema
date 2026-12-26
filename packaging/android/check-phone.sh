#!/usr/bin/env bash
# Checks that the application stays upright on a phone, off the bars of the
# system, that its films lie down, go on in a small window over another application
# and wait when they are paused or the screen goes off, that it shows a drive without
# a network, and that a tablet turns freely.
# Usage: check-phone.sh <file> <directory for the pictures of the screen>
set -euo pipefail

application=io.github.hearth_console.hearth_cinema
activity=.CinemaActivity
pictures=$2
launcher=LAUNCHER
source "$(dirname "$0")/emulator.sh"

is_small() {
  local activities
  activities=$(adb shell dumpsys activity activities) && grep -qi 'mode=pinned' <<< "$activities"
}

# press_in_window <words of the button>: of the small window, which shows its
# buttons once touched.
press_in_window() {
  local left top right bottom place
  read -r left top right bottom < <(adb shell am stack list | grep -i -m 1 -B 3 'mode=pinned' |
    sed --quiet 's/.*bounds=\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\].*/\1 \2 \3 \4/p' | tail -n 1)
  adb shell input tap $(((left + right) / 2)) $(((top + bottom) / 2))
  sleep 1
  adb shell rm -f /data/local/tmp/window.xml
  adb shell uiautomator dump --windows /data/local/tmp/window.xml > /dev/null
  place=$(adb shell cat /data/local/tmp/window.xml |
    grep -o "content-desc=\"$1\"[^>]*bounds=\"\[[0-9,]*\]\[[0-9,]*\]\"" |
    sed 's/.*bounds="\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]"/\1 \2 \3 \4/') ||
    fail "the small window has no button $1"
  read -r left top right bottom <<< "$place"
  picture "small-window-$1"
  adb shell input tap $(((left + right) / 2)) $(((top + bottom) / 2))
  # The buttons hide again, and leave the picture alone to move.
  sleep 12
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
come_back

push_film
open --es applicationArguments "$film"
waits lies_down || fail 'the film does not lie down'
waits shows || fail 'the film does not show'
waits plays || fail 'the film does not play'
tap 50 30
sleep 1
picture film
# The buttons of the small window stay long enough to be read and pressed.
adb shell settings put secure accessibility_interactive_ui_timeout_ms 10000
adb shell input keyevent KEYCODE_HOME
waits is_small || fail 'the film does not go to a small window'
waits plays || fail 'the film does not go on in the small window'
picture small-window
press_in_window Pause
waits stands || fail 'the small window does not pause the film'
press_in_window Play
waits plays || fail 'the small window does not play the film again'
# Nobody sees it any more.
adb shell input keyevent KEYCODE_SLEEP
sleep 3
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard
sleep 3
waits stands || fail 'the film has gone on with the screen off'
open
waits lies_down || fail 'the film is not there any more'
waits shows || fail 'the film came back black'
picture back
# Paused, it leaves the screen.
waits stands || fail 'the film has gone on without the viewer'
adb shell input keyevent KEYCODE_HOME
waits is_hidden || fail 'the film does not leave the screen'
! is_small || fail 'a paused film stays in a small window'
open
waits lies_down || fail 'the paused film is not there any more'
waits shows || fail 'the paused film came back black'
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
# Android keeps the first key of a remote after a touch.
adb shell input keyevent KEYCODE_DPAD_DOWN
sleep 1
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
