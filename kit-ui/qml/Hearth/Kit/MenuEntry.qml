import QtQuick
import Hearth.Design
import Hearth.Kit

// An entry of the menu of the home: a name, an icon, or what is put in it.
Rectangle {
    id: root

    required property Metrics metrics
    required property bool focused
    // Its page is open.
    property bool current: false
    // Of KitIcons, or else of Icons.
    property string icon
    property string text
    // Over what a finger touches too, which does nothing more than this.
    property bool overPicture: false

    readonly property bool lit: focused && !Touch.used

    signal chosen

    implicitWidth: text !== "" ? label.implicitWidth + 52 * metrics.unit : 86 * metrics.unit
    implicitHeight: 60 * metrics.unit
    radius: height / 2
    color: {
        if (lit)
            return Tokens.focusFill;
        return current || tap.pressed ? Tokens.strokeStrong : "transparent";
    }

    Tap {
        id: tap

        gesturePolicy: root.overPicture ? TapHandler.ReleaseWithinBounds : TapHandler.DragThreshold
        onTapped: root.chosen()
    }

    PathShape {
        anchors.centerIn: parent
        visible: root.icon !== ""
        path: KitIcons.path(root.icon) || Icons.path(root.icon)
        drawingSize: Icons.viewBoxSize
        size: root.metrics.iconRow
        color: root.lit ? Tokens.textOnFocus : Tokens.textPrimary
    }

    UiText {
        id: label

        anchors.centerIn: parent
        text: root.text
        color: root.lit ? Tokens.textOnFocus : Tokens.textPrimary
        metrics: root.metrics
    }
}
