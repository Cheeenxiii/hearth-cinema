#!/usr/bin/env bash
# Checks that the application stays upright on a phone, that its music goes on
# while the screen is off, obeys the headphones and waits for a call to end, that it
# plays the music of the phone itself, and that of a drive without a network, and that it ends as its owner closes
# it.
# Usage: check-phone.sh <file> <directory for the pictures of the screen>
set -euo pipefail

application=io.github.hearth_console.hearth_music
activity=io.github.hearth_console.kit.HearthActivity
launcher=LAUNCHER
pictures=$2
here=$(dirname "$0")
source "$here/../../../packaging/android/emulator.sh"
source "$here/songs.sh"

# Where every application can read what adb writes.
songs=/data/local/tmp/songs
kept=/sdcard/Music/Tides

# scan: has the system know the music that is in the phone now.
scan() {
  adb shell content call --uri content://media --method scan_volume --arg external_primary
}

# agrees: answers the question of the system.
agrees() {
  local button
  button=$(adb exec-out uiautomator dump /dev/tty | tr '>' '\n' | grep permission_allow_button |
    sed 's/.*bounds="\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]".*/\1 \2 \3 \4/')
  [ -n "$button" ] || return 1
  read -r left top right bottom <<< "$button"
  adb shell input tap $(((left + right) / 2)) $(((top + bottom) / 2))
}

make_album
adb push "$work/Tides" "$kept"
scan
adb install -r "$1"
open
runs 20 || fail 'it does not open'
picture interface
is_upright || fail 'the pages are not upright'
hold 1
sleep 3
is_upright || fail 'the pages turn with the phone'
hold 0
sleep 3
adb shell input keyevent KEYCODE_DPAD_RIGHT
adb shell input keyevent KEYCODE_DPAD_CENTER
waits agrees || fail 'the system does not ask for the music of the phone'
sleep 5
picture phone
adb shell input keyevent KEYCODE_DPAD_DOWN
sleep 1
# The album, and its first song.
adb shell input keyevent KEYCODE_DPAD_CENTER
sleep 5
adb shell input keyevent KEYCODE_DPAD_CENTER
waits sings || fail 'the music of the phone does not play'
adb shell am force-stop "$application"
adb shell rm -r "$kept"
scan
open
runs 10 || fail 'it does not open without music'
# Android ends the application while another one is shown, for its memory.
adb shell input keyevent KEYCODE_HOME
waits is_ended || fail 'Android does not end it'
open
runs 20 || fail 'it does not open again'
picture come-back
adb shell am force-stop "$application"

adb shell mkdir -p "$songs"
adb push "$work/Tides" "$songs/"
adb shell chmod -R a+rX "$songs"
open --es applicationArguments "'--play $songs'"
waits sings || fail 'the music does not play'
sleep 5
picture playing
adb shell input keyevent KEYCODE_HOME
sleep 5
adb shell input keyevent KEYCODE_SLEEP
sleep 20
sings || fail 'the music stops with the screen'
shows_song 'Song 1' || fail 'the system does not show the song'
asks pause
waits is_silent || fail 'the headphones do not pause the music'
asks play
waits sings || fail 'the headphones do not go on with the music'
asks next
waits shows_song 'Song 2' || fail 'the headphones do not go to the next song'
adb emu gsm call 5550100
waits is_silent || fail 'the music goes on over a call'
adb emu gsm cancel 5550100
waits sings || fail 'the music does not come back after a call'
# The headphones are unplugged during a call.
adb root
adb wait-for-device
adb emu gsm call 5550100
waits is_silent || fail 'the music goes on over another call'
adb shell am broadcast -a android.media.AUDIO_BECOMING_NOISY
adb emu gsm cancel 5550100
sleep 10
is_silent || fail 'the music comes back without the headphones'
asks play
waits sings || fail 'the music does not come back when asked to'
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard
open
sleep 5
picture back
is_sound
task=$(adb shell am stack list | sed --quiet "s|.*taskId=\([0-9]*\): $application/.*|\1|p")
adb shell am stack remove "$task"
! runs 20 || fail 'it does not end as its owner closes it'
is_sound

adb shell cmd connectivity airplane-mode enable
prepare "$work/Tides"
adb shell appops set --uid "$application" MANAGE_EXTERNAL_STORAGE allow
plug
waits is_mounted || fail 'the drive is not plugged in'
# As a newer version does.
adb install -r "$1"
open
runs 20 || fail 'it does not open with the drive'
picture drive
# Android keeps the first key of a remote after a touch.
adb shell input keyevent KEYCODE_DPAD_DOWN
sleep 1
# The album, and its first song.
adb shell input keyevent KEYCODE_DPAD_CENTER
sleep 5
picture album
adb shell input keyevent KEYCODE_DPAD_CENTER
waits sings || fail 'the music of the drive does not play'
adb shell am force-stop "$application"

adb shell wm size 1600x2560
adb shell wm density 320
open
runs 10 || fail 'it does not open on a tablet'
picture tablet
hold 1
waits lies_down || fail 'a tablet does not turn'
sleep 3
picture tablet-lying-down
is_sound
