# What the checks of the music on an emulator share, with those of `emulator.sh`.

# make_album: two songs with their cover, longer than the checks on a slow
# emulator.
make_album() {
  mkdir "$work/Tides"
  ffmpeg -v error -f lavfi -i testsrc2=size=600x600 -frames:v 1 "$work/Tides/cover.jpg"
  for number in 1 2; do
    ffmpeg -v error -f lavfi -i "sine=frequency=$((number * 220)):duration=600" -metadata "title=Song $number" \
      -metadata album=Tides -metadata artist=Nobody -metadata "track=$number" "$work/Tides/$number.flac"
  done
}

# sings: whether the application makes some sound.
sings() {
  local process tracks
  process=$(adb shell pidof "$application") &&
    tracks=$(adb shell dumpsys audio | grep "AudioTrack u/pid:[0-9]*/$process ") &&
    [[ $tracks == *state:started* ]]
}

is_silent() {
  adb shell pidof "$application" > /dev/null && ! sings
}

# asks <play, pause, next or previous>: as the buttons of headphones do.
asks() {
  adb shell cmd media_session dispatch "$1"
}

# shows_song <title>: whether the system does.
shows_song() {
  [[ $(adb shell dumpsys media_session) == *"description=$1, "* ]]
}
