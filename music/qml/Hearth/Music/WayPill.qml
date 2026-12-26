import QtQuick
import Hearth.Design
import Hearth.Kit

// A button with an icon and a name.
Rectangle {
    id: root

    required property WindowMetrics metrics
    // Path data, from KitIcons.
    required property string icon
    property alias text: label.text
    required property bool focused

    readonly property bool lit: focused && !Touch.used

    signal chosen

    implicitWidth: row.width + 2 * metrics.rowPadding
    implicitHeight: 72 * metrics.unit
    radius: height / 2
    color: lit ? Tokens.focusFill : Tokens.stroke
    transform: Lift {
        target: root
        focused: root.lit
    }

    Tap {
        margin: Math.max(0, (root.metrics.touchTarget - root.height) / 2)
        onTapped: root.chosen()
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
            color: root.lit ? Tokens.textOnFocus : Tokens.textPrimary
        }
    }
}
