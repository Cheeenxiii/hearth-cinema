pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// How the text of novels is shown: it changes beside this.
Appearing {
    id: root

    required property Reader reader
    required property Metrics metrics

    readonly property var view: reader.reading

    OverPages {
        x: parent.width - width
        y: parent.height - height
        width: root.view.textBeside ? Math.round(parent.width / 3) : parent.width
        height: root.view.textBeside ? parent.height : column.height + 2 * column.y
        color: Tokens.bgOverlay

        Column {
            id: column

            x: root.metrics.space4
            y: root.metrics.panelPaddingY
            width: parent.width - 2 * x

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

    component Setting: RowFrame {
        id: setting

        required property int place
        required property string label
        property string value: ""

        width: parent.width
        metrics: root.metrics
        focused: !root.reader.touch && root.view.over === "text" && root.view.control === place

        Tap {
            // Its letters do more than the row.
            enabled: setting.place !== 0
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: root.reader.choose(0, setting.place)
        }

        UiText {
            x: root.metrics.rowPadding
            anchors.verticalCenter: parent.verticalCenter
            metrics: root.metrics
            text: setting.label
        }

        UiText {
            anchors.right: parent.right
            anchors.rightMargin: root.metrics.rowPadding
            anchors.verticalCenter: parent.verticalCenter
            metrics: root.metrics
            color: Tokens.textSecondary
            text: setting.value
        }
    }

    // Makes the text smaller, or larger.
    component Letter: Item {
        id: letter

        required property real scaling
        required property int row

        width: 72 * root.metrics.unit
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
