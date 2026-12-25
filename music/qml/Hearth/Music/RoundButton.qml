import QtQuick
import Hearth.Design
import Hearth.Kit

// A round button of the player: an icon alone. Its name is in the hints.
Rectangle {
    id: root

    required property Metrics metrics
    // Path data, from Icons or KitIcons.
    required property string icon
    required property bool focused
    // The one that plays, which always stands out.
    property bool main: false
    // What it turns on is on.
    property bool on: false
    // It has nothing to do for now.
    property bool held: false

    implicitWidth: (main ? 128 : 88) * metrics.unit
    implicitHeight: implicitWidth
    radius: width / 2
    color: main || focused ? Tokens.focusFill : "transparent"
    transform: Lift {
        target: root
        focused: root.focused
    }

    PathShape {
        anchors.centerIn: parent
        path: root.icon
        drawingSize: Icons.viewBoxSize
        size: (root.main ? 60 : 48) * root.metrics.unit
        color: {
            if (root.main || root.focused)
                return Tokens.textOnFocus;
            return root.held ? Tokens.textDisabled : Tokens.textPrimary;
        }
    }

    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.bottom
        anchors.topMargin: root.metrics.space2
        visible: root.on
        width: root.metrics.space2
        height: width
        radius: width / 2
        color: Tokens.accent
    }

    FocusRing {
        visible: root.main && root.focused
        metrics: root.metrics
        targetRadius: root.radius
    }
}
