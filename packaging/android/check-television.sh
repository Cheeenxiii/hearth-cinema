#!/usr/bin/env bash
# Checks that the application opens on an Android TV, that a film plays, that it
# obeys the remote, and that it shows the films of a drive once the viewer lets it
# read them.
# Usage: check-television.sh <file> <directory for the pictures of the screen>
set -euo pipefail

application=io.github.hearth_console.hearth_cinema
activity=.CinemaActivity
pictures=$2
launcher=LEANBACK_LAUNCHER
source "$(dirname "$0")/emulator.sh"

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

adb install -r "$1"
open
runs 20 || fail 'it does not open'
adb exec-out screencap -p > "$pictures/interface.png"
leave

push_film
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
# A process has another name for a moment while it starts.
sleep 2
runs 20 || fail 'it does not stay open with the drive'
adb exec-out screencap -p > "$pictures/drive.png"
adb shell input keyevent KEYCODE_DPAD_CENTER
sleep 5
adb exec-out screencap -p > "$pictures/title.png"
adb shell input keyevent KEYCODE_DPAD_CENTER
waits shows || fail 'the film of the drive does not show'
waits plays || fail 'the film of the drive does not play'
is_sound
