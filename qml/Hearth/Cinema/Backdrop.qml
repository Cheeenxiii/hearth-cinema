pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The picture of a title, over the whole screen, dark where text is written.
// Another one takes its place once it is read.
Item {
    id: root

    required property Browser browser
    // Of a picture, without its width; empty for none.
    required property string address
    required property WindowMetrics metrics
    // Over all of an upright window, it only has the top.
    readonly property real pictureHeight: metrics.upright ? Math.min(0.58 * height, 1060 * metrics.unit) : height
    // What it scrolls with; null for what does not scroll.
    required property Flickable page
    // Room for the rows of the home at the bottom, or else for the page of the
    // title on the left.
    readonly property bool rows: browser.depth === 0

    readonly property real scrolled: page === null ? 0 : page.contentY - page.originY

    // The page that is open. It is asked for each time, never kept: `scrolled` may
    // already be about another one.
    function place(): string {
        return `${browser.depth}/${browser.page}`;
    }

    Passage {
        anchors.fill: parent
        covers: true
        // A picture never moves from a page to another.
        showing: `${root.place()} ${root.address}`

        Scene {
            id: scene

            readonly property string address: showing.slice(showing.indexOf(" ") + 1)
            // How much of it its page has scrolled away. It stays there once
            // another page is opened.
            property real scrolled: 0
            readonly property real followed: follows() ? root.scrolled : scrolled

            function follows(): bool {
                return current && showing.startsWith(`${root.place()} `);
            }

            onFollowedChanged: scrolled = followed

            ready: picture.status !== Image.Loading
            patience: 0
            layer.enabled: opacity > 0 && opacity < 1
            layer.live: true

            Rectangle {
                anchors.fill: parent
                color: Tokens.bgBase
            }

            // As the content of the page, whose ends a finger may pull.
            Item {
                // Where the picture starts there, under the bar of the system.
                readonly property real start: scene.follows() && root.page !== null ? root.page.originY - SafeArea.top : 0

                y: -scene.scrolled - start
                width: parent.width
                transform: Stretch {
                    view: scene.follows() ? root.page : null
                }

                Image {
                    id: picture

                    y: parent.start
                    width: parent.width
                    height: root.pictureHeight
                    source: scene.address !== "" && width > 0 ? scene.address + Math.ceil(Math.max(width, height * 16 / 9) * Screen.devicePixelRatio) : ""
                    fillMode: Image.PreserveAspectCrop
                    horizontalAlignment: root.metrics.upright ? Image.AlignHCenter : Image.AlignRight
                }

                Rectangle {
                    y: picture.y + picture.height - height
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
