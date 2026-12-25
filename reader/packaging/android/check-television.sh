#!/usr/bin/env bash
# Checks that the application opens on an Android TV and obeys the remote.
# Usage: check-television.sh <file> <directory for the pictures of the screen>
set -euo pipefail

application=io.github.hearth_console.hearth_reader
activity=io.github.hearth_console.kit.HearthActivity
launcher=LEANBACK_LAUNCHER
pictures=$2
source "$(dirname "$0")/../../../packaging/android/emulator.sh"

adb install -r "$1"
open
runs 20 || fail 'it does not open'
picture interface
# To the menu, then out.
adb shell input keyevent KEYCODE_BACK
sleep 2
adb shell input keyevent KEYCODE_BACK
sleep 2
picture question
# From the answer that changes nothing to the other.
adb shell input keyevent KEYCODE_DPAD_RIGHT
adb shell input keyevent KEYCODE_DPAD_CENTER
! runs 20 || fail 'the remote does not close it'
is_sound
