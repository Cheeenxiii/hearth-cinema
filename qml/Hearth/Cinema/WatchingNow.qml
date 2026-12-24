import QtQuick
import Hearth.Design

// Marks the picture of what plays, among others.
Rectangle {
    id: root

    required property Metrics metrics

    x: metrics.space3
    y: metrics.space2
    width: label.width + 2 * metrics.space2
    height: label.height + metrics.space1
    radius: metrics.radiusSmall
    color: Qt.rgba(0, 0, 0, 0.7)

    UiText {
        id: label

        anchors.centerIn: parent
        //: This episode or this channel is the one that plays.
        text: qsTr("Watching now")
        metrics: root.metrics
        textStyle: UiText.Caption
    }
}
