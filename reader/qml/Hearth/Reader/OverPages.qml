import QtQuick
import Hearth.Design

// A surface over the pages: a finger on it does not touch them.
Rectangle {
    color: Qt.alpha(Tokens.bgOverlay, 0.96)

    MultiPointTouchArea {
        anchors.fill: parent
        mouseEnabled: false
    }
}
