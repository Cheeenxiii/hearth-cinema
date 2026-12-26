import QtQuick
import Hearth.Design
import Hearth.Kit

// One of the things to do with what a page is about, besides the main one: its
// icon on a disc, over its name.
Item {
    id: root

    required property Metrics metrics
    // Path data.
    required property string icon
    // A few words, on two lines at most.
    required property string label
    required property bool focused
    // Of the disc.
    required property real size
    // How far what it started is, from 0 to 1, or -1 without a ring.
    property real progress: -1

    readonly property bool lit: focused && !Touch.used

    signal chosen

    implicitWidth: 200 * metrics.unit
    implicitHeight: name.y + name.height

    Tap {
        id: tap

        onTapped: root.chosen()
    }

    Rectangle {
        id: disc

        anchors.horizontalCenter: parent.horizontalCenter
        width: root.size
        height: width
        radius: width / 2
        color: {
            if (root.lit)
                return Tokens.focusFill;
            return tap.pressed ? Tokens.strokeStrong : Tokens.bgElevated;
        }
        transform: Lift {
            target: disc
            focused: root.lit
            focusScale: Tokens.buttonFocusScale
        }

        PathShape {
            anchors.centerIn: parent
            path: root.icon
            drawingSize: Icons.viewBoxSize
            size: root.metrics.iconRow
            color: root.lit ? Tokens.textOnFocus : Tokens.textPrimary
        }

        ProgressRing {
            anchors.fill: parent
            // Apart from the ring of the focus.
            anchors.margins: root.lit ? root.metrics.focusGap : 0
            visible: root.progress >= 0
            metrics: root.metrics
            progress: Math.max(0, root.progress)
            lit: root.lit
        }

        FocusRing {
            visible: root.lit
            metrics: root.metrics
            targetRadius: disc.radius
        }
    }

    UiText {
        id: name

        y: disc.height + root.metrics.space2
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        text: root.label
        color: root.lit ? Tokens.textPrimary : Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Caption
    }
}
