pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// A cover with round corners, or four of them in a square, or notes in their place.
CardPicture {
    id: root

    // Their addresses, without the width.
    required property list<string> covers

    readonly property bool isSquare: covers.length === 4

    address: isSquare ? "" : covers[0] ?? ""

    NoCover {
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

                NoCover {
                    visible: quarter.status === Image.Error
                }
            }
        }
    }
}
