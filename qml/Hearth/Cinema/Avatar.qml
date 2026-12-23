import QtQuick
import QtQuick.Shapes
import Hearth.Design

// The picture of the viewer, cut to a disc; an icon for one who has none.
Rectangle {
    id: root

    // As the `picture` of Browser.viewer(), or empty.
    required property string address

    height: width
    radius: width / 2
    color: picture.status === Image.Ready ? "transparent" : Tokens.bgElevated

    Image {
        id: picture

        readonly property int side: Math.ceil(root.width * Screen.devicePixelRatio)

        visible: false
        // The server gives it in one size, whatever the width asked for.
        source: root.address && side > 0 ? root.address + "0" : ""
        sourceSize: Qt.size(side, side)
    }

    Shape {
        anchors.fill: parent
        visible: picture.status === Image.Ready
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeWidth: -1
            fillItem: picture
            fillTransform: {
                const factor = root.width / Math.max(1, Math.min(picture.implicitWidth, picture.implicitHeight));
                return PlanarTransform.fromAffineMatrix(factor, 0, 0, factor, (root.width - picture.implicitWidth * factor) / 2, (root.height - picture.implicitHeight * factor) / 2);
            }

            PathRectangle {
                width: root.width
                height: root.height
                radius: root.radius
            }
        }
    }

    Icon {
        anchors.centerIn: parent
        visible: picture.status !== Image.Ready && picture.status !== Image.Loading
        name: "user"
        size: Math.round(root.width * 0.6)
        color: Tokens.textPrimary
    }
}
