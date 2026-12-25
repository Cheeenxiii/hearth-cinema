import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// Stops the song that plays, or goes on with it, for a finger: the buttons have A for
// it.
RoundButton {
    required property Music music

    visible: Touch.used
    icon: music.playing ? KitIcons.path("pause") : Icons.path("play")
    focused: false
    // What is under it is not touched.
    alone: true
    onChosen: music.toggle()
}
