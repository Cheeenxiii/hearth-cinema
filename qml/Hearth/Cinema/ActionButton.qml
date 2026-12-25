import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// A round button of the player: an icon, with its name, if it has one, above it
// while it has the focus.
Rectangle {
    id: root

    required property Metrics metrics
    // Path data, from Icons or KitIcons.
    required property string icon
    property string label
    required property bool focused
    // Its list is open above it.
    property bool open: false

    // The distance of the icon from the button's edge.
    readonly property real inset: (width - drawing.width) / 2

    implicitWidth: metrics.buttonHeight
    implicitHeight: implicitWidth
    radius: width / 2
    color: {
        if (focused)
            return Tokens.focusFill;
        return open ? Qt.rgba(1, 1, 1, 0.26) : "transparent";
    }

    PathShape {
        id: drawing

        anchors.centerIn: parent
        path: root.icon
        drawingSize: Icons.viewBoxSize
        size: root.metrics.iconRow
        color: root.focused ? Tokens.textOnFocus : Tokens.textPrimary
    }

    UiText {
        x: root.inset
        anchors.bottom: parent.top
        anchors.bottomMargin: root.metrics.space2
        visible: root.focused
        text: root.label
        metrics: root.metrics
        textStyle: UiText.Label
    }
}
