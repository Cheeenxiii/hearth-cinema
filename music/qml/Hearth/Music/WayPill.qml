import QtQuick
import Hearth.Design
import Hearth.Kit

// The way to another face: an icon and a name.
Rectangle {
    id: root

    required property Metrics metrics
    // Path data, from KitIcons.
    required property string icon
    property alias text: label.text
    required property bool focused

    implicitWidth: row.width + 2 * metrics.rowPadding
    implicitHeight: 72 * metrics.unit
    radius: height / 2
    color: focused ? Tokens.focusFill : Tokens.stroke
    transform: Lift {
        target: root
        focused: root.focused
    }

    Row {
        id: row

        anchors.centerIn: parent
        spacing: root.metrics.space3

        PathShape {
            anchors.verticalCenter: parent.verticalCenter
            path: root.icon
            drawingSize: Icons.viewBoxSize
            size: root.metrics.chevronSize
            color: label.color
        }

        UiText {
            id: label

            metrics: root.metrics
            textStyle: UiText.Label
            color: root.focused ? Tokens.textOnFocus : Tokens.textPrimary
        }
    }
}
