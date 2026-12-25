import QtQuick
import Hearth.Design

// How much of a video is watched, or of a book is read.
Rectangle {
    id: root

    // From 0 to 1.
    required property real progress

    color: Qt.rgba(1, 1, 1, 0.3)

    Rectangle {
        width: parent.width * root.progress
        height: parent.height
        radius: root.radius
        color: Tokens.textPrimary
    }
}
