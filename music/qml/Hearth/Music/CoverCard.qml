import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// An album, an artist or a playlist by a cover, and what is written under it.
Item {
    id: root

    required property Metrics metrics
    // The address of the cover, without the width; empty for none.
    property string cover
    // A playlist has those of several albums.
    property list<string> covers: cover !== "" ? [cover] : []
    required property string title
    property string subtitle
    required property bool focused
    // Artists are round.
    property bool round: false
    // All its songs were copied from the server.
    property bool downloaded: false

    // A finger touched it, or stayed on it.
    signal chosen
    signal held

    implicitHeight: width + metrics.space3 + 2 * metrics.captionLine

    Tap {
        onTapped: root.chosen()
        onLongPressed: root.held()
    }

    Card {
        id: picture

        width: root.width
        height: width
        metrics: root.metrics
        address: mosaic.address
        focused: root.focused
        radius: root.round ? width / 2 : root.metrics.radiusMedium

        Mosaic {
            id: mosaic

            covers: root.covers
            failed: picture.status === Image.Error
        }

        Rectangle {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.margins: root.metrics.space3
            width: root.metrics.playerDot
            height: width
            radius: root.metrics.radiusSmall
            color: Tokens.bgElevated
            visible: root.downloaded

            Icon {
                anchors.centerIn: parent
                name: "download-simple"
                size: 26 * root.metrics.unit
                color: Tokens.textPrimary
            }
        }
    }

    CardWords {
        anchors.top: picture.bottom
        anchors.topMargin: root.metrics.space3
        width: parent.width
        metrics: root.metrics
        title: root.title
        subtitle: root.subtitle
        focused: picture.lit
        centered: root.round
    }
}
