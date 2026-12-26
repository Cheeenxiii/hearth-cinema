import QtQuick
import Hearth.Kit

// An album, an artist or a playlist by a cover, and what is written under it.
CaptionedCard {
    id: root

    // The address of the only cover, without the width; empty for none.
    property string cover
    // All its songs were copied from the server.
    property bool downloaded: false

    covers: cover !== "" ? [cover] : []
    icon: "music-notes"

    Badge {
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.margins: root.metrics.space3
        visible: root.downloaded
        metrics: root.metrics
        icon: "download-simple"
    }
}
