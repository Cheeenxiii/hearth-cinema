#!/usr/bin/env bash
# Checks that the application stays upright on a phone, that its books are read as
# the phone is held, that they are still there after another application, and that
# it draws a PDF.
# Usage: check-phone.sh <file> <directory for the pictures of the screen>
set -euo pipefail

application=io.github.hearth_console.hearth_reader
activity=io.github.hearth_console.kit.HearthActivity
launcher=LAUNCHER
pictures=$2
here=$(dirname "$0")
source "$here/../../../packaging/android/emulator.sh"

# Where every application can read what adb writes.
books=/data/local/tmp/books

# page <number>: the picture of a page, which is not black.
page() {
  ffmpeg -v error -f lavfi -i testsrc2=size=1000x1500 -frames:v 1 -vf "hue=h=$(($1 * 60))" \
    -y "$work/$1.jpg"
}

# opens: whether the button of a series has opened its book, which lies down. It
# does nothing before the books of the series are read.
opens() {
  adb shell input keyevent KEYCODE_DPAD_CENTER
  sleep 3
  lies_down
}

for number in 1 2 3; do
  page "$number"
done
(cd "$work" && zip --quiet comic.cbz 1.jpg 2.jpg 3.jpg)
adb shell mkdir -p "$books/Comic" "$books/Drawn"
adb push "$work/comic.cbz" "$books/Comic/Comic 1.cbz"
adb push "$here/../../core/tests/pdf/pages.pdf" "$books/Drawn/Drawn 1.pdf"
adb shell chmod -R a+rX "$books"

adb install -r "$1"
open
runs 20 || fail 'it does not open'
picture interface
is_upright || fail 'the pages are not upright'
come_back

open --es applicationArguments "$books"
runs 10 || fail 'it does not open with books'
hold 1
sleep 3
is_upright || fail 'the pages of the application turn with the phone'
picture books
# The first series, and its first book.
adb shell input keyevent KEYCODE_DPAD_CENTER
sleep 5
picture series
waits opens || fail 'the book does not turn with the phone'
waits shows || fail 'the book does not show'
picture lying-down
hold 0
waits is_upright || fail 'the book does not come back upright'
sleep 2
shows || fail 'the book does not show upright'
picture upright
tap 90 50
sleep 2
picture second-page
adb shell input keyevent KEYCODE_HOME
sleep 5
open
sleep 5
shows || fail 'the book is not there any more'
picture back
adb shell input keyevent KEYCODE_BACK
sleep 2
adb shell input keyevent KEYCODE_BACK
sleep 2
is_sound

# The PDF, whose pages another program draws.
adb shell input keyevent KEYCODE_DPAD_RIGHT
sleep 2
adb shell input keyevent KEYCODE_DPAD_CENTER
sleep 3
adb shell input keyevent KEYCODE_DPAD_CENTER
waits shows || fail 'the PDF does not show'
picture pdf
adb shell am force-stop "$application"

adb shell wm size 1600x2560
adb shell wm density 320
open --es applicationArguments "$books"
runs 10 || fail 'it does not open on a tablet'
picture tablet
hold 1
waits lies_down || fail 'a tablet does not turn'
sleep 3
picture tablet-lying-down
is_sound
