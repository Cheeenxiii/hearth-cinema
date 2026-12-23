import QtQuick
import QtQuick.Shapes
import Hearth.Design
import Hearth.Cinema

// A picture of the film, grey until it is made.
Rectangle {
    id: root

    required property int index
    required property Player player
    required property Metrics metrics
    required property bool chosen

    property bool made: player.hasThumbnail(index)

    radius: metrics.radiusMedium
    color: Tokens.bgElevated
    opacity: chosen ? 1 : 0.62
    scale: chosen ? 1 : 0.8

    Behavior on scale {
        NumberAnimation {
            duration: Tokens.durationFast
        }
    }

    Connections {
        target: root.player

        function onThumbnailMade(index: int) {
            if (index === root.index)
                root.made = true;
        }
    }

    Image {
        id: picture

        visible: false
        asynchronous: true
        // Another film has others at the same addresses.
        cache: false
        source: root.made ? "image://thumbnail/" + root.index : ""
    }

    // The picture covers the rounded rectangle, whatever its proportions.
    Shape {
        anchors.fill: parent
        visible: picture.status === Image.Ready
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeWidth: -1
            fillItem: picture
            fillTransform: {
                const factor = Math.max(root.width / picture.implicitWidth, root.height / picture.implicitHeight);
                return PlanarTransform.fromAffineMatrix(factor, 0, 0, factor, (root.width - picture.implicitWidth * factor) / 2, (root.height - picture.implicitHeight * factor) / 2);
            }

            PathRectangle {
                width: root.width
                height: root.height
                radius: root.radius
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -(root.metrics.focusGap + root.metrics.focusRingWidth)
        visible: root.chosen
        radius: root.radius - anchors.margins
        color: "transparent"
        border.color: Tokens.focusRing
        border.width: root.metrics.focusRingWidth
    }
}
