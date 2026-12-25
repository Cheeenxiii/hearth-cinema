import QtQuick
import Hearth.Design
import Hearth.Kit

// Opens the options of the row that it ends, for a finger.
Item {
    id: root

    required property Metrics metrics

    signal chosen

    width: visible ? 88 * metrics.unit : 0
    height: 88 * metrics.unit
    visible: Touch.used

    Rectangle {
        anchors.centerIn: parent
        width: 72 * root.metrics.unit
        height: width
        radius: width / 2
        color: tap.pressed ? Tokens.strokeStrong : "transparent"
    }

    PathShape {
        anchors.centerIn: parent
        path: KitIcons.path("dots-three")
        drawingSize: Icons.viewBoxSize
        size: root.metrics.iconRow
        color: Tokens.textSecondary
    }

    Tap {
        id: tap

        // Not the row under it.
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: root.chosen()
    }
}
