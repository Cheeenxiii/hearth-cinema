#!/usr/bin/env bash
# Checks that the application opens on an Android TV, obeys the remote, and asks
# before it reads a drive.
# Usage: check-television.sh <file> <directory for the pictures of the screen>
set -euo pipefail

application=io.github.hearth_console.hearth_music
activity=io.github.hearth_console.kit.HearthActivity
launcher=LEANBACK_LAUNCHER
pictures=$2
here=$(dirname "$0")
source "$here/../../../packaging/android/emulator.sh"
source "$here/songs.sh"

in_system() {
  adb shell dumpsys activity activities | grep topResumedActivity | grep --quiet com.android.tv.settings
}

is_back() {
  ! in_system
}

adb install -r "$1"
open
runs 20 || fail 'it does not open'
picture interface
adb shell input keyevent KEYCODE_BACK
sleep 2
picture question
# From the answer that changes nothing to the other.
adb shell input keyevent KEYCODE_DPAD_RIGHT
adb shell input keyevent KEYCODE_DPAD_CENTER
! runs 20 || fail 'the remote does not close it'
is_sound

make_album
prepare "$work/Tides"
open
runs 20 || fail 'it does not open again'
plug
waits is_mounted || fail 'the drive is not plugged in'
sleep 5
picture drive
adb shell input keyevent KEYCODE_DPAD_RIGHT
adb shell input keyevent KEYCODE_DPAD_CENTER
waits in_system || fail 'the system does not ask the listener'
adb shell input keyevent KEYCODE_BACK
# Its page would come back in place of the application.
waits is_back || fail 'the system does not lead back'
adb shell am force-stop "$application"
adb shell appops set --uid "$application" MANAGE_EXTERNAL_STORAGE allow
open
runs 20 || fail 'it does not open with the drive'
adb shell input keyevent KEYCODE_DPAD_CENTER
sleep 5
picture album
adb shell input keyevent KEYCODE_DPAD_CENTER
waits sings || fail 'the music of the drive does not play'
adb shell input keyevent KEYCODE_MEDIA_PLAY_PAUSE
waits is_silent || fail 'the remote does not pause the music'
picture paused
is_sound
