# What the checks on an emulator share. They set `application` and its
# `activity`, `launcher`, the category of what opens it, and `pictures`, the
# directory for those of the screen. They need `ffmpeg`, and the emulator to be
# the only device that adb sees.

# Where every application can read what adb writes.
film=/data/local/tmp/film.mkv
mkdir --parents "$pictures"
work=$(mktemp --directory)
trap 'rm --recursive "$work"' EXIT

# The system shows these over the application, which then hears no key: how to
# leave the whole screen, the first time, and what went wrong elsewhere.
adb shell settings put secure immersive_mode_confirmations confirmed
adb shell settings put global hide_error_dialogs 1

# open <argument>...
open() {
  adb shell am start -W -a android.intent.action.MAIN \
    -c "android.intent.category.$launcher" -n "$application/$activity" "$@"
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

is_hidden() {
  local shown
  shown=$(adb shell dumpsys activity activities | grep topResumedActivity) && [[ "$shown" != *"$application"* ]]
}

is_ended() {
  # Only what is hidden.
  adb shell am kill "$application"
  ! adb shell pidof "$application" > /dev/null
}

# come_back: Android ends the application while another one is shown, for its
# memory, and it opens again; only one that is drawn hears the remote.
come_back() {
  adb shell input keyevent KEYCODE_HOME
  waits is_ended || fail 'Android does not end it'
  open
  runs 20 || fail 'it does not open again'
  picture come-back
  leave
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

# push_film: a film where the application can read it, longer than the checks on
# a slow emulator.
push_film() {
  ffmpeg -v error -f lavfi -i testsrc2=size=1280x720:rate=24:duration=300 \
    -f lavfi -i sine=duration=300 -c:v libx264 -preset veryfast -pix_fmt yuv420p -c:a aac -y "$work/film.mkv"
  adb push "$work/film.mkv" "$film"
  adb shell chmod 644 "$film"
}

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

# hold <quarters of a turn>: turns the device in the hands of its owner.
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
