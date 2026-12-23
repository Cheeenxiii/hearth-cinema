import QtQuick
import Hearth.Design

// The picture of a title, over the whole screen, dark where text is written.
// Another one takes its place once it is read.
Item {
    id: root

    // Of a picture, without its width.
    required property string address
    required property Metrics metrics
    // Room for the rows of the home at the bottom, or else for the page of the
    // title on the left.
    required property bool rows

    property Image shown: first

    function look() {
        const next = shown === first ? second : first;
        next.source = address && width > 0 ? address + Math.ceil(width * Screen.devicePixelRatio) : "";
        if (next.status !== Image.Loading)
            shown = next;
    }

    onAddressChanged: look()
    onWidthChanged: look()

    component Picture: Image {
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        horizontalAlignment: Image.AlignRight
        opacity: root.shown === this && status === Image.Ready ? 1 : 0
        onStatusChanged: {
            if (root.shown !== this && status !== Image.Loading)
                root.shown = this;
        }

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationSlow
            }
        }
    }

    Picture {
        id: first
    }

    Picture {
        id: second
    }

    component Veil: Rectangle {
        id: veil

        // How dark it is, from its start to its end.
        required property real start
        required property real middle
        // Where the middle is.
        required property real at

        gradient: Gradient {
            orientation: veil.width < root.width ? Gradient.Horizontal : Gradient.Vertical

            GradientStop {
                position: 0
                color: Qt.alpha(Tokens.bgBase, veil.start)
            }
            GradientStop {
                position: veil.at
                color: Qt.alpha(Tokens.bgBase, veil.middle)
            }
            GradientStop {
                position: 1
                color: Qt.alpha(Tokens.bgBase, 0)
            }
        }
    }

    component Veils: Item {
        anchors.fill: parent

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationSlow
            }
        }
    }

    Veils {
        opacity: root.rows ? 1 : 0

        Veil {
            width: root.width * 0.68
            height: root.height
            start: 0.92
            middle: 0.6
            at: 0.56
        }

        Veil {
            width: root.width
            height: 170 * root.metrics.unit
            start: 0.75
            middle: 0.375
            at: 0.5
        }

        // From the bottom up.
        Veil {
            y: root.height - 300 * root.metrics.unit - height
            width: root.width
            height: 400 * root.metrics.unit
            rotation: 180
            start: 1
            middle: 0.75
            at: 0.325
        }

        Rectangle {
            anchors.bottom: parent.bottom
            width: root.width
            height: 300 * root.metrics.unit
            color: Tokens.bgBase
        }
    }

    Veils {
        opacity: root.rows ? 0 : 1

        Veil {
            width: root.width * 0.72
            height: root.height
            start: 0.94
            middle: 0.7
            at: 0.56
        }

        // From the bottom up.
        Veil {
            y: root.height - 120 * root.metrics.unit - height
            width: root.width
            height: 300 * root.metrics.unit
            rotation: 180
            start: 1
            middle: 0.5
            at: 0.5
        }

        Rectangle {
            anchors.bottom: parent.bottom
            width: root.width
            height: 120 * root.metrics.unit
            color: Tokens.bgBase
        }
    }
}
