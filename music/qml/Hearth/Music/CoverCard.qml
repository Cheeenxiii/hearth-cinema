import QtQuick
import Hearth.Design
import Hearth.Kit

// An album or an artist by a cover, and what is written under it.
Item {
    id: root

    required property Metrics metrics
    // The address of the cover, without the width; empty for none.
    required property string cover
    required property string title
    property string subtitle
    required property bool focused
    // Artists are round.
    property bool round: false

    implicitHeight: width + metrics.space3 + 2 * metrics.captionLine

    Card {
        id: cover

        width: root.width
        height: width
        metrics: root.metrics
        address: root.cover
        focused: root.focused
        radius: root.round ? width / 2 : root.metrics.radiusMedium

        NoCover {
            visible: root.cover === "" || cover.status === Image.Error
        }
    }

    CardWords {
        anchors.top: cover.bottom
        anchors.topMargin: root.metrics.space3
        width: parent.width
        metrics: root.metrics
        title: root.title
        subtitle: root.subtitle
        focused: root.focused
        centered: root.round
    }
}
