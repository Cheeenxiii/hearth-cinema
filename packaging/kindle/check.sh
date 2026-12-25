#!/usr/bin/env bash
# Checks that a package starts, and that the Kindle gets back all that it lent, whatever
# becomes of the application. The commands of its system only write that they were called.
# Usage: check.sh <file of package.sh>
set -euo pipefail

file=$(realpath "$1")
work=$(mktemp --directory)
trap 'rm --recursive --force "$work"' EXIT

unzip -q "$file" -d "$work/us"
extension="$work/us/extensions/hearth-reader"
qemu-arm-static "$extension/hearth-reader-kindle" --version
python3 -m json.tool "$extension/menu.json" > "$work/menu.json"

mkdir "$work/commands"
for command in killall lipc-set-prop sleep start stop; do
  printf '#!/bin/sh\necho "%s $*" >> "%s/calls"\n' "$command" "$work" > "$work/commands/$command"
done
mv "$extension/hearth-reader-kindle" "$work/program"

calls() { grep --count --line-regexp "$1" "$work/calls" || true; }

# The application becomes this, and the status of the script is to be 0 or not.
launch() {
  printf '#!/bin/sh\necho "read $*" >> "%s/calls"\n%s\n' "$work" "$1" \
    > "$extension/hearth-reader-kindle"
  chmod +x "$work/commands/"* "$extension/hearth-reader-kindle"
  : > "$work/calls"
  local status=0
  PATH="$work/commands:$PATH" "$extension/start.sh" || status=$?
  [ "$((status != 0))" -eq "$2" ]
  [ "$(calls 'stop .*')" -gt 0 ]
  [ "$(calls 'stop .*')" -eq "$(calls 'start .*')" ]
  [ "$(calls 'killall -STOP .*')" -eq "$(calls 'killall -CONT .*')" ]
  [ "$(calls "read --kept $extension/kept $work/us/books")" -eq 1 ]
  [ "$(tail --lines 1 "$work/calls")" = \
    "lipc-set-prop com.lab126.appmgrd start app://com.lab126.booklet.home" ]
}

# The reader leaves.
launch 'exit 0' 0
# The system ends it.
launch 'kill -9 $$' 1
# It is chosen again while it starts or runs.
launch "\"$extension/start.sh\"" 0
# The last run was cut short, and left its mark.
mkdir /var/tmp/hearth-reader
echo 0 > /var/tmp/hearth-reader/pid
launch 'exit 0' 0
# Nothing here is the screen of a Kindle.
launch "exec qemu-arm-static \"$work/program\" \"\$@\"" 1
grep --quiet "cannot take the screen" "$extension/log.txt"
