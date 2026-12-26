import QtQuick
import Hearth.Design
import Hearth.Kit

// The picture of the viewer, cut to a disc; an icon for one who has none.
Rectangle {
    id: root

    // As the `picture` of Browser.viewer(), or empty.
    required property string address

    height: width
    radius: width / 2
    color: picture.status === Image.Ready ? "transparent" : Tokens.bgElevated

    Rounded {
        anchors.fill: parent
        radius: root.radius

        Image {
            id: picture

            readonly property int side: Math.ceil(root.width * Screen.devicePixelRatio)

            anchors.fill: parent
            // The server gives it in one size, whatever the width asked for.
            source: root.address && side > 0 ? root.address + "0" : ""
            sourceSize: Qt.size(side, side)
            fillMode: Image.PreserveAspectCrop
        }
    }

    Icon {
        anchors.centerIn: parent
        visible: picture.status !== Image.Ready && picture.status !== Image.Loading
        name: "user"
        size: Math.round(root.width * 0.6)
        color: Tokens.textPrimary
    }
}
