import QtQuick

// Makes what is written at the bottom of a picture readable.
Rectangle {
    anchors.fill: parent
    gradient: Gradient {
        GradientStop {
            position: 0.35
            color: Qt.rgba(0, 0, 0, 0)
        }
        GradientStop {
            position: 1
            color: Qt.rgba(0, 0, 0, 0.75)
        }
    }
}
