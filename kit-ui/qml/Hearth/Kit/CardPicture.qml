import QtQuick
import Hearth.Design

// A picture with round corners, and what is written over it.
Item {
    id: root

    required property Metrics metrics
    // Of the picture, without its width; empty for none.
    required property string address
    // How wide the picture is where the card does not cut it.
    property real pictureWidth: width
    property alias verticalAlignment: picture.verticalAlignment
    property bool dimmed: false
    property real radius: metrics.radiusMedium

    readonly property alias status: picture.status
    default property alias overlay: content.data

    Rounded {
        anchors.fill: parent
        radius: root.radius

        Rectangle {
            anchors.fill: parent
            color: Tokens.bgElevated
        }

        Image {
            id: picture

            anchors.fill: parent
            source: root.address !== "" && root.pictureWidth > 0 ? root.address + Math.ceil(root.pictureWidth * Screen.devicePixelRatio) : ""
            fillMode: Image.PreserveAspectCrop
            opacity: status !== Image.Ready ? 0 : root.dimmed ? 0.45 : 1

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }
        }

        Item {
            id: content

            anchors.fill: parent
        }
    }
}
