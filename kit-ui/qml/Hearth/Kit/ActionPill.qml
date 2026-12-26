import QtQuick
import Hearth.Design
import Hearth.Kit

// An entry of a list that stands on its own: white while it has the focus.
Rectangle {
    id: root

    required property WindowMetrics metrics
    // Path data; empty for none.
    property string icon
    required property string label
    // At its end.
    property string value
    required property bool focused
    // What is beside the list is about it.
    property bool current
    // There, a finger does nothing more than this.
    property bool overFilm: false
    // What one comes for: a finger, which has no focus, sees it first.
    property bool primary: false

    // In the middle of a button that is wider than what it says.
    property bool centered: false

    readonly property bool lit: Touch.used ? primary : focused

    readonly property real padding: metrics.rowPadding

    signal tapped

    implicitWidth: Math.ceil(name.x + name.implicitWidth + 2 * padding)
    // A finger needs more of a small window.
    implicitHeight: (metrics.upright ? 88 : 72) * metrics.unit
    radius: height / 2
    transform: Lift {
        target: root
        focused: root.lit
    }
    color: {
        if (lit)
            return Tokens.focusFill;
        return current ? Tokens.bgElevated : "transparent";
    }

    Tap {
        margin: root.metrics.touchReach(root.height)
        gesturePolicy: root.overFilm ? TapHandler.ReleaseWithinBounds : TapHandler.DragThreshold
        onTapped: root.tapped()
    }

    component Label: UiText {
        anchors.verticalCenter: parent.verticalCenter
        color: root.lit ? Tokens.textOnFocus : root.current ? Tokens.textPrimary : Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Body
    }

    Row {
        id: content

        x: root.centered ? (parent.width - width) / 2 : root.padding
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

            width: Math.min(implicitWidth, root.width - 2 * root.padding - x)
            elide: Text.ElideRight
            text: root.label
        }
    }

    Label {
        anchors.right: parent.right
        anchors.rightMargin: root.padding
        text: root.value
        color: root.lit ? Tokens.textOnFocus : Tokens.textSecondary
        textStyle: UiText.Caption
    }
}
