import QtQuick
import Hearth.Design
import Hearth.Kit

// Where the reader is in a book, which a finger can change.
Item {
    id: root

    required property WindowMetrics metrics
    // From 0 to `last`.
    required property int value
    required property int last
    required property bool focused
    // Whether the end is on the left.
    property bool goesLeft: false
    // The place under the finger that looks for one, or -1.
    property int sought: -1

    readonly property real share: (sought < 0 ? value : sought) / Math.max(1, last)

    signal chosen(place: int)

    implicitHeight: metrics.sliderKnob * 2

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: root.metrics.sliderTrack
        radius: height / 2
        color: Tokens.strokeStrong

        Rectangle {
            x: root.goesLeft ? parent.width - width : 0
            width: root.share * parent.width
            height: parent.height
            radius: parent.radius
            color: Tokens.accent
        }
    }

    Rectangle {
        id: knob

        x: (root.goesLeft ? 1 - root.share : root.share) * root.width - width / 2
        anchors.verticalCenter: parent.verticalCenter
        width: root.metrics.sliderKnob
        height: width
        radius: width / 2
        color: Tokens.accent

        FocusRing {
            visible: root.focused
            metrics: root.metrics
            targetRadius: knob.radius
            surface: Tokens.bgOverlay
        }
    }

    MultiPointTouchArea {
        function seek(points) {
            const at = Math.min(Math.max(0, points[0].x / width), 1);
            root.sought = Math.round((root.goesLeft ? 1 - at : at) * root.last);
        }

        anchors.fill: parent
        maximumTouchPoints: 1
        mouseEnabled: false
        onPressed: points => seek(points)
        onUpdated: points => seek(points)
        onReleased: {
            root.chosen(root.sought);
            root.sought = -1;
        }
        onCanceled: root.sought = -1
    }
}
