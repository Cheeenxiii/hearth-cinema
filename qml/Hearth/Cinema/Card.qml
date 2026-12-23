import QtQuick
import QtQuick.Effects
import Hearth.Design

// A picture with round corners, and a ring around it while it has the focus.
Item {
    id: root

    // Of a picture, without its width; empty for none.
    required property string address
    required property bool focused
    required property Metrics metrics
    // How wide the picture is where the card does not cut it.
    property real pictureWidth: width

    readonly property alias status: picture.status
    default property alias overlay: content.data

    transform: Lift {
        target: root
        focused: root.focused
        focusScale: Tokens.tileFocusScale
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -(root.metrics.focusGap + root.metrics.focusRingWidth)
        visible: root.focused
        radius: root.metrics.radiusMedium - anchors.margins
        color: Tokens.focusRing

        Rectangle {
            anchors.fill: parent
            anchors.margins: root.metrics.focusRingWidth
            radius: parent.radius - anchors.margins
            color: Tokens.bgBase
        }
    }

    Item {
        id: content

        anchors.fill: parent
        layer.enabled: true
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: corners
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1
        }

        Rectangle {
            anchors.fill: parent
            color: Tokens.bgElevated
        }

        Image {
            id: picture

            readonly property int pixels: Math.ceil(root.pictureWidth * Screen.devicePixelRatio)

            anchors.fill: parent
            source: root.address && width > 0 ? root.address + pixels : ""
            sourceSize.width: pixels
            fillMode: Image.PreserveAspectCrop
            opacity: status === Image.Ready ? 1 : 0

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }
        }
    }

    Rectangle {
        id: corners

        anchors.fill: parent
        visible: false
        layer.enabled: true
        radius: root.metrics.radiusMedium
    }
}
