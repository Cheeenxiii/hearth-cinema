pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// How the text of novels is shown: it changes beside this.
Appearing {
    id: root

    required property Reader reader
    required property WindowMetrics metrics

    readonly property var view: reader.reading

    OverPages {
        id: panel

        readonly property bool beside: root.view.textBeside === true

        // Its colour goes to the edges of the screen.
        anchors.left: parent.left
        anchors.leftMargin: beside ? parent.width - Math.round(parent.width / 3) : -SafeArea.left
        anchors.right: parent.right
        anchors.rightMargin: -SafeArea.right
        anchors.bottom: parent.bottom
        anchors.bottomMargin: -SafeArea.bottom
        height: SafeArea.bottom + (beside ? parent.height + SafeArea.top : column.height + 2 * root.metrics.panelPaddingY)
        color: Tokens.bgOverlay

        Column {
            id: column

            anchors.left: parent.left
            anchors.leftMargin: panel.beside ? root.metrics.space4 : root.metrics.lineX + SafeArea.left
            anchors.right: parent.right
            anchors.rightMargin: (panel.beside ? root.metrics.space4 : root.metrics.lineX) + SafeArea.right
            y: root.metrics.panelPaddingY + (panel.beside ? SafeArea.top : 0)

            UiText {
                leftPadding: root.metrics.rowPadding
                bottomPadding: root.metrics.space4
                metrics: root.metrics
                textStyle: UiText.Title
                //: Settings of how the text of a novel looks.
                text: qsTr("Text")
            }

            Setting {
                id: size

                place: 0
                //: Of the letters.
                label: qsTr("Size")

                Row {
                    anchors.right: parent?.right
                    anchors.verticalCenter: parent?.verticalCenter

                    Letter {
                        scaling: 0.7
                        row: 1
                    }

                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 190 * root.metrics.unit
                        height: root.metrics.sliderTrack
                        radius: height / 2
                        color: Tokens.strokeStrong

                        Rectangle {
                            width: (root.view.size ?? 0) * parent.width
                            height: parent.height
                            radius: parent.radius
                            color: Tokens.accent
                        }
                    }

                    Letter {
                        scaling: 1.2
                        row: 0
                    }
                }
            }

            Setting {
                place: 1
                label: qsTr("Margins")
                value: [
                    //: The margins of a page.
                    qsTr("Narrow"),
                    //: The margins of a page.
                    qsTr("Medium"),
                    //: The margins of a page.
                    qsTr("Wide")][root.view.margins] ?? ""
            }

            Setting {
                place: 2
                label: qsTr("Line spacing")
                value: [
                    //: The space between the lines.
                    qsTr("Tight"),
                    //: The space between the lines.
                    qsTr("Normal"),
                    //: The space between the lines.
                    qsTr("Loose")][root.view.spacing] ?? ""
            }

            Setting {
                place: 3
                label: qsTr("Theme")
                value: {
                    switch (root.view.theme) {
                    case "sepia":
                        //: The colours of a page.
                        return qsTr("Sepia");
                    case "light":
                        //: The colours of a page.
                        return qsTr("Light");
                    default:
                        //: The colours of a page.
                        return qsTr("Dark");
                    }
                }
            }

            Setting {
                place: 4
                label: qsTr("Page number")

                Toggle {
                    anchors.right: parent?.right
                    anchors.rightMargin: root.metrics.rowPadding
                    anchors.verticalCenter: parent?.verticalCenter
                    metrics: root.metrics
                    on: root.view.isCounted === true
                }
            }
        }
    }

    component Setting: SettingRow {
        required property int place

        width: parent.width
        height: Math.max(implicitHeight, root.metrics.leastTouch)
        metrics: root.metrics
        focused: !Touch.used && root.view.over === "text" && root.view.control === place
        onTapped: {
            // Its letters are what one touches there.
            if (place !== 0)
                root.reader.choose(0, place);
        }
    }

    // Makes the text smaller, or larger.
    component Letter: Item {
        id: letter

        required property real scaling
        required property int row

        width: Math.max(72 * root.metrics.unit, root.metrics.leastTouch)
        height: size.height

        UiText {
            anchors.centerIn: parent
            metrics: root.metrics
            scale: letter.scaling
            text: "A"
        }

        Tap {
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: root.reader.choose(letter.row, 0)
        }
    }
}
