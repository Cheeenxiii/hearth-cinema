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

        NoCover {
            visible: picture.status === Image.Error || root.cover === ""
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
        anchors.fill: parent
        visible: picture.status !== Image.Error
        source: picture
        maskEnabled: true
        maskSource: corners
        maskThresholdMin: 0.5
        maskSpreadAtMin: 1
    }

    Item {
        id: corners

        anchors.fill: parent
        visible: false
        layer.enabled: true

        // The picture may be higher or wider than a square.
        Rectangle {
            anchors.centerIn: parent
            width: picture.paintedWidth
            height: picture.paintedHeight
            radius: root.metrics.radiusLarge
        }
    }
}
