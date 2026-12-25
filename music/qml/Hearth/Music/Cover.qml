import QtQuick
import QtQuick.Effects
import Hearth.Design
import Hearth.Music

// The cover of an album, whole, or notes in its place.
Item {
    id: root

    required property Metrics metrics
    // Its address, without the width; empty for none.
    required property string cover

    Rectangle {
        anchors.fill: parent
        visible: picture.status !== Image.Ready
        radius: root.metrics.radiusLarge
        color: Tokens.stroke

        PathShape {
            anchors.centerIn: parent
            visible: picture.status === Image.Error || root.cover === ""
            path: MusicIcons.path("music-notes")
            drawingSize: Icons.viewBoxSize
            size: root.width / 3
            color: Tokens.textTertiary
        }
    }

    Image {
        id: picture

        anchors.fill: parent
        source: root.cover !== "" ? `${root.cover}${Math.ceil(width * Screen.devicePixelRatio)}` : ""
        fillMode: Image.PreserveAspectFit
        retainWhileLoading: true
        visible: false
    }

    MultiEffect {
        anchors.centerIn: parent
        width: picture.paintedWidth
        height: picture.paintedHeight
        visible: picture.status !== Image.Error
        source: picture
        maskEnabled: true
        maskSource: corners
        maskThresholdMin: 0.5
        maskSpreadAtMin: 1
    }

    Rectangle {
        id: corners

        width: picture.paintedWidth
        height: picture.paintedHeight
        visible: false
        layer.enabled: true
        radius: root.metrics.radiusLarge
    }
}
