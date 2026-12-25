import QtQuick
import Hearth.Design

// The colours of the cover over the whole screen, dark enough to read on.
Item {
    id: root

    // Its address, without the width; empty for none.
    required property string cover

    Rectangle {
        anchors.fill: parent
        color: Tokens.bgBase
    }

    // So few pixels are a blur by themselves, which costs nothing to draw.
    Image {
        anchors.fill: parent
        source: root.cover !== "" ? `${root.cover}16` : ""
        fillMode: Image.PreserveAspectCrop
        retainWhileLoading: true
        visible: status !== Image.Error
        opacity: 0.35
    }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop {
                position: 0.5
                color: Qt.alpha(Tokens.bgBase, 0)
            }
            GradientStop {
                position: 1
                color: Qt.alpha(Tokens.bgBase, 0.8)
            }
        }
    }
}
