import QtQuick
import Hearth.Design
import Hearth.Kit

// A round button of the player: an icon alone. Its name is in the hints.
Rectangle {
    id: root

    required property WindowMetrics metrics
    // Path data, from Icons or KitIcons.
    required property string icon
    required property bool focused
    // The one that plays, which always stands out.
    property bool main: false
    // What it turns on is on.
    property bool on: false
    // It has nothing to do for now.
    property bool held: false

    // Over what a finger touches too, which does nothing more than this.
    property bool alone: false

    readonly property bool lit: focused && !Touch.used

    signal chosen

    implicitWidth: (main ? 128 : 88) * metrics.unit
    implicitHeight: implicitWidth
    radius: width / 2
    color: main || lit ? Tokens.focusFill : "transparent"
    transform: Lift {
        target: root
        focused: root.lit
    }

    Tap {
        margin: Math.max(0, (root.metrics.touchTarget - root.height) / 2)
        gesturePolicy: root.alone ? TapHandler.ReleaseWithinBounds : TapHandler.DragThreshold
        onTapped: root.chosen()
    }

    PathShape {
        anchors.centerIn: parent
        path: root.icon
        drawingSize: Icons.viewBoxSize
        size: (root.main ? 60 : 48) * root.metrics.unit
        color: {
            if (root.main || root.lit)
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
        visible: root.main && root.lit
        metrics: root.metrics
        targetRadius: root.radius
    }
}
