import QtQuick
import Hearth.Design
import Hearth.Music

// How much of the song has played.
Rectangle {
    id: root

    required property Music music
    readonly property real reached: music.length > 0 ? Math.min(1, music.position / music.length) : 0

    radius: height / 2
    color: Qt.alpha(Tokens.textPrimary, 0.28)

    Rectangle {
        width: Math.max(parent.height, root.reached * parent.width)
        height: parent.height
        radius: parent.radius
        color: Tokens.accent
    }
}
