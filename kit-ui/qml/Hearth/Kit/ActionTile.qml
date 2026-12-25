import QtQuick
import Hearth.Design
import Hearth.Kit

// One of the things to do with what an upright page is about, besides the main
// one: its icon over its name, on one line with the others.
Rectangle {
    id: root

    required property WindowMetrics metrics
    // Path data.
    required property string icon
    required property string label
    required property bool focused

    readonly property bool lit: focused && !Touch.used

    signal chosen

    implicitHeight: 136 * metrics.unit
    radius: metrics.radiusMedium
    color: {
        if (lit)
            return Tokens.focusFill;
        return tap.pressed ? Tokens.strokeStrong : Tokens.bgElevated;
    }
    transform: Lift {
        target: root
        focused: root.lit
    }

    Tap {
        id: tap

        onTapped: root.chosen()
    }

    Column {
        anchors.verticalCenter: parent.verticalCenter
        x: root.metrics.space1
        width: parent.width - 2 * x
        spacing: root.metrics.space1

        PathShape {
            anchors.horizontalCenter: parent.horizontalCenter
            path: root.icon
            drawingSize: Icons.viewBoxSize
            size: root.metrics.iconRow
            color: name.color
        }

        UiText {
            id: name

            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            text: root.label
            color: root.lit ? Tokens.textOnFocus : Tokens.textPrimary
            metrics: root.metrics
            textStyle: UiText.Caption
        }
    }
}
