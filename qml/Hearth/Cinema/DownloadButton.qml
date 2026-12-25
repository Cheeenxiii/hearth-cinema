import QtQuick
import QtQuick.Shapes
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// Downloads an episode, or tells how far its download is.
Rectangle {
    id: root

    // As Browser.episodeDownload() describes it.
    required property var download
    required property bool focused
    required property Metrics metrics

    readonly property bool pending: download.state !== undefined && download.state !== Browse.Downloaded
    readonly property bool stuck: download.state === Browse.NoRoom || download.state === Browse.Gone

    implicitWidth: 72 * metrics.unit
    implicitHeight: implicitWidth
    radius: height / 2
    transform: Lift {
        target: root
        focused: root.focused
    }
    color: focused ? Tokens.focusFill : Tokens.bgElevated
    // What is left of the ring.
    border.width: ring.visible ? 4 * metrics.unit : 0
    border.color: Qt.alpha(focused ? Tokens.textOnFocus : Tokens.textPrimary, 0.2)

    Icon {
        anchors.centerIn: parent
        // Under the focus, what the button does; or else what there is.
        name: {
            if (root.download.state === undefined)
                return "download-simple";
            if (root.focused)
                return root.pending ? "x" : "trash";
            if (root.stuck)
                return "warning";
            // A finger has no focus to tell that it stops the download.
            if (root.pending)
                return Touch.used ? "x" : "download-simple";
            return "check";
        }
        size: 34 * root.metrics.unit
        color: root.focused ? Tokens.textOnFocus : Tokens.textPrimary
    }

    Shape {
        id: ring

        anchors.fill: parent
        visible: root.pending && !root.stuck
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: root.focused ? Tokens.textOnFocus : Tokens.textPrimary
            strokeWidth: 4 * root.metrics.unit
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap

            PathAngleArc {
                centerX: root.width / 2
                centerY: root.height / 2
                radiusX: root.width / 2 - 2 * root.metrics.unit
                radiusY: radiusX
                startAngle: -90
                sweepAngle: 360 * (root.download.progress ?? 0)
            }
        }
    }
}
