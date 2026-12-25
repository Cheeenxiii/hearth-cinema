#!/bin/sh
# Gives the screen to Hearth Reader, and then back to the system of the Kindle.

extension=$(cd "$(dirname "$0")" && pwd)
storage=${extension%/extensions/*}
running=/var/tmp/hearth-reader
screen=$running/screen
services="stored webreader kfxreader kfxview todo tmd rcm archive scanner otav3 otaupd"
[ -e /etc/upstart/statusbar.conf ] && services="$services statusbar"

# It takes a moment to come: a second touch on it does nothing. What a run that was
# cut short has left there does not count.
if ! mkdir "$running" 2> /dev/null; then
  pidof hearth-reader-kindle > /dev/null && exit 0
  grep -q start.sh "/proc/$(cat "$running/pid")/cmdline" 2> /dev/null && exit 0
fi
echo $$ > "$running/pid"

# The language of the reader.
if [ -r /var/local/system/locale ]; then
  . /var/local/system/locale
  export LANG
fi

give_back() {
  trap '' HUP INT TERM
  trap - EXIT
  killall -CONT volumd
  for service in $services; do
    start "$service"
  done
  killall -CONT awesome
  [ -s "$screen" ] && cat "$screen" > /dev/fb0
  lipc-set-prop com.lab126.pillow disableEnablePillow enable
  lipc-set-prop com.lab126.appmgrd start app://com.lab126.booklet.home
  rm -rf "$running"
}
trap give_back EXIT
trap 'exit 1' HUP INT TERM

# The menu that started this has closed.
sleep 1
cat /dev/fb0 > "$screen"
lipc-set-prop com.lab126.pillow disableEnablePillow disable
# The window manager would draw over the pages.
killall -STOP awesome
for service in $services; do
  stop "$service"
done
# A computer would take the books away while they are read.
killall -STOP volumd

mkdir -p "$storage/books" "$extension/kept"
"$extension/hearth-reader-kindle" --kept "$extension/kept" "$storage/books" 2> "$extension/log.txt"
