pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// The cover of what is read or listened to, or an icon in its place.
Card {
    id: root

    // Their addresses, without the width: that of the cover, or of four that make a
    // square.
    required property list<string> covers
    // Of KitIcons, where there is no picture.
    required property string icon

    readonly property bool isSquare: covers.length === 4
    // How high the picture is for its width, or 0 as long as it is not known.
    readonly property real shape: isSquare ? 1 : pictureShape

    focused: false
    address: isSquare ? "" : covers[0] ?? ""
    // The first piece of a strip starts at its top.
    verticalAlignment: Image.AlignTop

    component Missing: PathShape {
        anchors.centerIn: parent
        path: KitIcons.path(root.icon)
        drawingSize: Icons.viewBoxSize
        size: Math.min(root.metrics.emptyStateIcon, parent.width / 3)
        color: Tokens.textTertiary
    }

    Missing {
        visible: !root.isSquare && (root.address === "" || root.status === Image.Error)
    }

    Grid {
        columns: 2

        Repeater {
            model: root.isSquare ? root.covers : []

            Image {
                id: quarter

                required property string modelData

                width: root.width / 2
                height: width
                source: width > 0 ? modelData + Math.ceil(width * Screen.devicePixelRatio) : ""
                fillMode: Image.PreserveAspectCrop

                Missing {
                    visible: quarter.status === Image.Error
                }
            }
        }
    }
}
