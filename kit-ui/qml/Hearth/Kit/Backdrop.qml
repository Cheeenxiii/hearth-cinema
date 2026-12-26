pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// The picture of a title, over the whole screen, dark where text is written.
// Another one takes its place once it is read.
Item {
    id: root

    // Of a picture, without its width; empty for none.
    required property string address
    required property WindowMetrics metrics
    // It is a cover, of which only the colours are seen.
    property bool soft: false
    // What the picture scrolls with, whose ends a finger may pull; null for what
    // does not scroll.
    property Flickable page: null
    // Room for the rows of the home at the bottom, or else for the page of a
    // title on the left.
    property bool rows: false
    // What it is in can be seen: before, a picture does not fade in.
    property bool seen: true
    // The height of the screen, of which an upright window gives it the top.
    property real screenHeight: height

    readonly property bool ready: address === "" || pictures.front !== null
    readonly property real pictureHeight: metrics.upright ? Math.min(0.58 * screenHeight, 1060 * metrics.unit) : height

    Item {
        // Where the picture starts in the page, under the bar of the system.
        readonly property real start: root.page === null ? 0 : root.page.originY - SafeArea.top

        y: root.page === null ? 0 : SafeArea.top - root.page.contentY
        width: parent.width
        transform: Stretch {
            view: root.page
        }

        Passage {
            id: pictures

            y: parent.start
            width: parent.width
            height: root.pictureHeight
            covers: true
            showing: root.address || "none"

            Scene {
                id: scene

                ready: picture.status !== Image.Loading
                patience: 0
                coming: root.seen ? Tokens.durationSlow : 0

                Rectangle {
                    anchors.fill: parent
                    color: Tokens.bgBase
                }

                Image {
                    id: picture

                    // Larger is not seen behind the words of a phone.
                    readonly property real wanted: Math.max(width, height * 16 / 9) * Screen.devicePixelRatio

                    anchors.fill: parent
                    source: {
                        if (scene.showing === "none" || width <= 0)
                            return "";
                        // So few pixels are a blur by themselves, which costs nothing to draw.
                        return scene.showing + (root.soft ? 16 : Math.ceil(root.metrics.upright ? Math.min(1920, wanted) : wanted));
                    }
                    fillMode: Image.PreserveAspectCrop
                    horizontalAlignment: root.metrics.upright ? Image.AlignHCenter : Image.AlignRight
                }

                Rectangle {
                    anchors.fill: parent
                    visible: root.soft
                    color: Qt.alpha(Tokens.bgBase, 0.45)
                }
            }
        }

        Rectangle {
            y: pictures.y + pictures.height - height
            width: parent.width
            height: 0.6 * root.pictureHeight
            visible: root.metrics.upright
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: Qt.alpha(Tokens.bgBase, 0)
                }
                GradientStop {
                    position: 0.6
                    color: Qt.alpha(Tokens.bgBase, 0.8)
                }
                GradientStop {
                    position: 1
                    color: Tokens.bgBase
                }
            }
        }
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
        visible: !root.metrics.upright

        CrossFade on opacity {}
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
