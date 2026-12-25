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
    // The name under the icon, as at the bottom of an upright window, where the
    // icon and the ink tell which page is open.
    property bool stacked: false

    // An icon on a disc of its own, which shows over a picture.
    property bool disc: false

    // How far around it a finger may be, where nothing else is.
    property real reach: 0

    readonly property bool lit: focused && !Touch.used
    readonly property color ink: {
        if (lit)
            return Tokens.textOnFocus;
        return stacked && !current ? Tokens.textSecondary : Tokens.textPrimary;
    }
    readonly property string drawing: stacked && current && KitIcons.path(`${icon}-fill`) || KitIcons.path(icon) || Icons.path(icon)

    signal chosen

    implicitWidth: disc ? implicitHeight : text !== "" ? label.implicitWidth + 52 * metrics.unit : 86 * metrics.unit
    implicitHeight: (stacked ? 108 : disc ? 88 : 60) * metrics.unit
    radius: stacked ? metrics.radiusMedium : height / 2
    color: {
        if (lit)
            return Tokens.focusFill;
        if (current && !stacked || tap.pressed)
            return Tokens.strokeStrong;
        return disc ? Qt.alpha(Tokens.bgElevated, 0.8) : "transparent";
    }

    Tap {
        id: tap

        margin: root.reach
        gesturePolicy: root.overPicture ? TapHandler.ReleaseWithinBounds : TapHandler.DragThreshold
        onTapped: root.chosen()
    }

    PathShape {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: root.stacked ? -18 * root.metrics.unit : 0
        visible: root.icon !== "" && (root.text === "" || root.stacked)
        path: root.drawing
        drawingSize: Icons.viewBoxSize
        size: root.metrics.iconRow
        color: root.ink
    }

    UiText {
        id: label

        anchors.centerIn: parent
        anchors.verticalCenterOffset: root.stacked ? 30 * root.metrics.unit : 0
        text: root.text
        color: root.ink
        metrics: root.metrics
        textStyle: root.stacked ? UiText.Caption : UiText.Body
    }
}
