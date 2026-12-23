import QtQuick
import Hearth.Design

// An entry of a list that stands on its own: white while it has the focus.
Rectangle {
    id: root

    required property Metrics metrics
    // Path data; empty for none.
    property string icon
    required property string label
    // At its end.
    property string value
    required property bool focused
    // What is beside the list is about it.
    property bool current

    readonly property real padding: metrics.rowPadding

    implicitWidth: content.width + padding + 36 * metrics.unit
    implicitHeight: 72 * metrics.unit
    radius: height / 2
    color: {
        if (focused)
            return Tokens.focusFill;
        return current ? Tokens.bgElevated : "transparent";
    }

    component Label: Text {
        anchors.verticalCenter: parent.verticalCenter
        textFormat: Text.PlainText
        color: root.focused ? Tokens.textOnFocus : root.current ? Tokens.textPrimary : Tokens.textSecondary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.bodySize
    }

    Row {
        id: content

        x: root.padding
        height: parent.height
        spacing: root.metrics.iconGap

        PathShape {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.icon !== ""
            path: root.icon
            drawingSize: Icons.viewBoxSize
            size: 38 * root.metrics.unit
            color: name.color
        }

        Label {
            id: name

            text: root.label
        }
    }

    Label {
        anchors.right: parent.right
        anchors.rightMargin: root.padding
        text: root.value
        color: root.focused ? Tokens.textOnFocus : Tokens.textSecondary
        font.pixelSize: root.metrics.captionSize
    }
}
