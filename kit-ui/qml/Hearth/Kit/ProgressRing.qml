import QtQuick
import QtQuick.Shapes
import Hearth.Design

// How far something is, around a round button.
Rectangle {
    id: root

    required property Metrics metrics
    // From 0 to 1.
    required property real progress
    // Of the button that it is on.
    required property bool lit

    radius: height / 2
    color: "transparent"
    // What is left.
    border.width: 4 * metrics.unit
    border.color: Qt.alpha(lit ? Tokens.textOnFocus : Tokens.textPrimary, 0.2)

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: root.lit ? Tokens.textOnFocus : Tokens.textPrimary
            strokeWidth: root.border.width
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap

            PathAngleArc {
                centerX: root.width / 2
                centerY: root.height / 2
                radiusX: (root.width - root.border.width) / 2
                radiusY: radiusX
                startAngle: -90
                sweepAngle: 360 * root.progress
            }
        }
    }
}
