pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Music

// What is over a picture of covers: four of them in a square, or notes in place of
// the only one.
Item {
    id: root

    // Their addresses, without the width.
    required property list<string> covers
    // The picture cannot show the only one.
    required property bool failed

    readonly property bool isSquare: covers.length === 4
    // What the picture shows itself, without the width; empty for none.
    readonly property string address: isSquare ? "" : covers[0] ?? ""

    anchors.fill: parent

    NoCover {
        visible: !root.isSquare && (root.address === "" || root.failed)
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

                NoCover {
                    visible: quarter.status === Image.Error
                }
            }
        }
    }
}
