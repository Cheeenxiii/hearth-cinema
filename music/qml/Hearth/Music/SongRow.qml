import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// A song with its cover, away from its album.
RowFrame {
    id: root

    // The address of the cover, without the width; empty for none.
    required property string cover
    required property string title
    // Who made it, and on which album it is.
    required property string about
    // In seconds; zero when it is not known.
    required property real length
    property bool playing: false
    // It was copied from the server.
    property bool downloaded: false

    // A finger touched it, or asks for its options.
    signal chosen
    signal asked

    leadingWidth: thumb.width
    textHeight: names.height

    Tap {
        onTapped: root.chosen()
        onLongPressed: root.asked()
    }

    CardPicture {
        id: thumb

        anchors.left: parent.left
        anchors.leftMargin: root.metrics.rowPadding
        anchors.verticalCenter: parent.verticalCenter
        width: 64 * root.metrics.unit
        height: width
        radius: root.metrics.radiusSmall
        metrics: root.metrics
        address: root.cover
        dimmed: root.playing

        NoCover {
            visible: !root.playing && (root.cover === "" || thumb.status === Image.Error)
        }

        Icon {
            anchors.centerIn: parent
            visible: root.playing
            name: "speaker-high"
            size: root.metrics.iconRow
            color: Tokens.textPrimary
        }
    }

    Column {
        id: names

        anchors.left: parent.left
        anchors.leftMargin: root.contentX
        anchors.right: mark.visible ? mark.left : time.left
        anchors.rightMargin: root.metrics.space4
        anchors.verticalCenter: parent.verticalCenter

        UiText {
            width: parent.width
            metrics: root.metrics
            elide: Text.ElideRight
            text: root.title
        }

        UiText {
            width: parent.width
            visible: text !== ""
            metrics: root.metrics
            textStyle: UiText.Caption
            color: Tokens.textSecondary
            elide: Text.ElideRight
            text: root.about
        }
    }

    Icon {
        id: mark

        anchors.right: time.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        visible: root.downloaded
        name: "download-simple"
        size: root.metrics.chevronSize
        color: Tokens.textSecondary
    }

    UiText {
        id: time

        anchors.right: more.left
        anchors.rightMargin: more.visible ? 0 : root.metrics.rowPadding
        anchors.verticalCenter: parent.verticalCenter
        metrics: root.metrics
        textStyle: UiText.Label
        color: Tokens.textSecondary
        text: root.length > 0 ? Clock.time(root.length) : ""
        font.features: ({
                "tnum": 1
            })
    }

    MoreButton {
        id: more

        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        metrics: root.metrics
        onChosen: root.asked()
    }
}
