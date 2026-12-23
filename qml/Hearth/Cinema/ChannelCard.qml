import QtQuick
import Hearth.Design
import Hearth.Cinema

// A channel, and what it shows now.
Item {
    id: root

    // As Browser.channelAt() and Browser.programmeShown() describe them.
    required property var channel
    required property var programme
    // It is the one that plays.
    required property bool current
    required property bool focused
    required property Metrics metrics

    Card {
        id: card

        width: parent.width
        height: 220 * root.metrics.unit
        address: root.programme.picture ?? ""
        focused: root.focused
        metrics: root.metrics

        Rectangle {
            anchors.fill: parent
            visible: card.status === Image.Ready
            color: Qt.rgba(0, 0, 0, 0.45)
        }

        Image {
            id: logo

            anchors.centerIn: parent
            width: 200 * root.metrics.unit
            height: 90 * root.metrics.unit
            source: root.channel.logo && width > 0 ? root.channel.logo + Math.ceil(width * Screen.devicePixelRatio) : ""
            fillMode: Image.PreserveAspectFit
        }

        UiText {
            anchors.centerIn: parent
            width: parent.width - 2 * root.metrics.space3
            visible: logo.status === Image.Null || logo.status === Image.Error
            text: root.channel.name ?? ""
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            metrics: root.metrics
            textStyle: UiText.Heading
        }

        UiText {
            x: root.metrics.space3
            y: root.metrics.space2
            visible: root.current
            //: This channel is the one that plays.
            text: qsTr("Watching now")
            metrics: root.metrics
            textStyle: UiText.Caption
        }
    }

    Column {
        anchors.top: card.bottom
        anchors.topMargin: 18 * root.metrics.unit
        width: parent.width

        UiText {
            width: parent.width
            text: [root.channel.number, root.channel.name].filter(Boolean).join(" · ")
            elide: Text.ElideRight
            color: root.focused ? Tokens.textPrimary : Tokens.textSecondary
            metrics: root.metrics
            textStyle: UiText.Label
        }

        UiText {
            width: parent.width
            text: root.programme.name ?? ""
            elide: Text.ElideRight
            color: Tokens.textSecondary
            metrics: root.metrics
            textStyle: UiText.Caption
        }
    }
}
