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

    // The last one stays under the next until that is wholly there.
    Colours {
        id: last

        opacity: 1
    }

    Colours {
        id: next

        source: root.cover !== "" ? `${root.cover}16` : ""
        opacity: 0

        onStatusChanged: {
            if (status === Image.Ready)
                arrival.restart();
        }

        NumberAnimation on opacity {
            id: arrival

            running: false
            from: 0
            to: 1
            duration: Tokens.durationSlow
            onFinished: last.source = next.source
        }
    }

    // So few pixels are a blur by themselves, which costs nothing to draw.
    component Colours: Image {
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.alpha(Tokens.bgBase, 0.65)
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
