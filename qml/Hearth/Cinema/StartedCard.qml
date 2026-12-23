import QtQuick
import Hearth.Design
import Hearth.Cinema

// What the viewer has not finished: how much was watched, and what is left.
Item {
    id: root

    // As Browser.titleAt() and Browser.startedAt() describe them.
    required property var title
    required property var started
    required property bool focused
    required property Metrics metrics

    Card {
        anchors.fill: parent
        address: root.started.still ?? ""
        focused: root.focused
        metrics: root.metrics

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop {
                    position: 0.35
                    color: Qt.rgba(0, 0, 0, 0)
                }
                GradientStop {
                    position: 1
                    color: Qt.rgba(0, 0, 0, 0.75)
                }
            }
        }

        Image {
            id: logo

            x: root.metrics.space3
            anchors.bottom: parent.bottom
            anchors.bottomMargin: root.metrics.space4
            width: 200 * root.metrics.unit
            height: 80 * root.metrics.unit
            source: root.title.logo && width > 0 ? root.title.logo + Math.ceil(width * Screen.devicePixelRatio) : ""
            fillMode: Image.PreserveAspectFit
            horizontalAlignment: Image.AlignLeft
            verticalAlignment: Image.AlignBottom
        }

        Text {
            x: root.metrics.space3
            anchors.bottom: logo.bottom
            width: parent.width - 2 * x
            visible: logo.status === Image.Null || logo.status === Image.Error
            text: root.title.name ?? ""
            textFormat: Text.PlainText
            elide: Text.ElideRight
            color: Tokens.textPrimary
            font.family: Tokens.fontFamily
            font.weight: Tokens.fontWeight
            font.pixelSize: root.metrics.labelSize
        }

        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: root.metrics.space2
            visible: root.started.progress !== undefined
            color: Qt.rgba(1, 1, 1, 0.3)

            Rectangle {
                width: parent.width * (root.started.progress ?? 0)
                height: parent.height
                color: Tokens.textPrimary
            }
        }
    }

    Text {
        anchors.top: parent.bottom
        anchors.topMargin: 18 * root.metrics.unit
        width: parent.width
        text: {
            const parts = [];
            if (root.started.season !== undefined)
                //: The season and the episode of a series.
                parts.push(qsTr("S%1 E%2").arg(root.started.season).arg(root.started.episode));
            if (root.started.minutesLeft !== undefined)
                //: How much of the film is left to watch.
                parts.push(qsTr("%1 min left").arg(root.started.minutesLeft));
            return parts.join(" · ");
        }
        elide: Text.ElideRight
        color: root.focused ? Tokens.textPrimary : Tokens.textSecondary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.captionSize
    }
}
