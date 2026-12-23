import QtQuick
import Hearth.Design
import Hearth.Cinema

// A round button of the player: an icon, with its name, if it has one, above it
// while it has the focus.
Rectangle {
    id: root

    required property Metrics metrics
    // Path data, from Player.icon() or Icons.
    required property string icon
    property string label
    required property bool focused

    // The distance of the icon from the button's edge.
    readonly property real inset: (width - drawing.width) / 2

    implicitWidth: metrics.buttonHeight
    implicitHeight: implicitWidth
    radius: width / 2
    color: focused ? Tokens.focusFill : "transparent"

    PathShape {
        id: drawing

        anchors.centerIn: parent
        path: root.icon
        drawingSize: Icons.viewBoxSize
        size: root.metrics.iconRow
        color: root.focused ? Tokens.textOnFocus : Tokens.textPrimary
    }

    Text {
        x: root.inset
        anchors.bottom: parent.top
        anchors.bottomMargin: root.metrics.space2
        visible: root.focused
        text: root.label
        color: Tokens.textPrimary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.labelSize
    }
}
