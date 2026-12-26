import QtQuick
import QtQuick.Effects

// What it holds, with round corners. A Shape filled with a picture would not do:
// Qt draws it at the wrong size on a screen that scales the interface.
Item {
    id: root

    property real radius: 0
    default property alias content: held.data

    Item {
        id: held

        anchors.fill: parent
        layer.enabled: true
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: corners
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1
        }
    }

    Rectangle {
        id: corners

        anchors.fill: parent
        visible: false
        layer.enabled: true
        radius: root.radius
    }
}
