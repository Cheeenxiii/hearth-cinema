import QtQuick
import Hearth.Design

// An episode of a list: its picture, and what it is about.
Item {
    id: root

    // As Browser.episodeAt() describes it.
    required property var episode
    required property bool focused
    required property Metrics metrics

    component Label: Text {
        width: parent.width
        textFormat: Text.PlainText
        elide: Text.ElideRight
        color: Tokens.textSecondary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.captionSize
    }

    Card {
        id: card

        width: 392 * root.metrics.unit
        height: 220 * root.metrics.unit
        address: root.episode.still ?? ""
        focused: root.focused
        metrics: root.metrics

        Rectangle {
            anchors.fill: parent
            visible: place.visible
            gradient: Gradient {
                GradientStop {
                    position: 0.5
                    color: Qt.rgba(0, 0, 0, 0)
                }
                GradientStop {
                    position: 1
                    color: Qt.rgba(0, 0, 0, 0.7)
                }
            }
        }

        Label {
            id: place

            x: 18 * root.metrics.unit
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 22 * root.metrics.unit
            width: implicitWidth
            visible: root.episode.season !== undefined
            //: The season and the episode of a series.
            text: qsTr("S%1 E%2").arg(root.episode.season).arg(root.episode.episode)
            color: Tokens.textPrimary
        }

        ProgressLine {
            anchors.bottom: parent.bottom
            width: parent.width
            height: root.metrics.space2
            visible: root.episode.progress !== undefined
            progress: root.episode.progress ?? 0
        }
    }

    Column {
        anchors.left: card.right
        anchors.leftMargin: 36 * root.metrics.unit
        anchors.right: parent.right
        anchors.verticalCenter: card.verticalCenter
        spacing: 6 * root.metrics.unit

        Label {
            text: {
                const name = root.episode.name ?? "";
                if (root.episode.episode === undefined)
                    return name;
                //: The number of an episode, and its name.
                return qsTr("%1. %2").arg(root.episode.episode).arg(name);
            }
            color: Tokens.textPrimary
            font.pixelSize: 34 * root.metrics.unit
        }

        Label {
            visible: text !== ""
            text: root.episode.synopsis ?? ""
            wrapMode: Text.WordWrap
            maximumLineCount: 3
            font.pixelSize: 28 * root.metrics.unit
            lineHeightMode: Text.FixedHeight
            lineHeight: 36 * root.metrics.unit
        }

        Row {
            spacing: root.metrics.space2

            Label {
                width: implicitWidth
                visible: text !== ""
                //: How long an episode lasts, in minutes.
                text: root.episode.minutes === undefined ? "" : qsTr("%1 min").arg(root.episode.minutes)
            }

            Label {
                width: implicitWidth
                visible: root.episode.watched === true && root.episode.minutes !== undefined
                text: "·"
            }

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.episode.watched === true
                name: "check"
                size: root.metrics.captionSize
                color: Tokens.textSecondary
            }

            Label {
                width: implicitWidth
                visible: root.episode.watched === true
                //: The viewer has seen this episode to its end.
                text: qsTr("Watched")
            }
        }
    }
}
