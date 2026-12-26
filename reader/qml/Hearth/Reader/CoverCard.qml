import QtQuick
import Hearth.Design
import Hearth.Kit

// A book or a series by its cover, and its name under it.
CaptionedCard {
    id: root

    // As `book` or `series` of `src/bridge/view.rs` describes it.
    required property var card

    covers: card.cover ? [card.cover] : []
    icon: card.more ? "arrow-right" : "books"
    coverShape: 1.42
    dimmed: card.finished === true

    ProgressLine {
        anchors.bottom: parent.bottom
        width: parent.width
        height: root.metrics.space2
        visible: root.card.started === true
        progress: root.card.read ?? 0
    }

    Badge {
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.margins: root.metrics.space3
        visible: root.card.copy !== undefined
        metrics: root.metrics
        opacity: root.card.copy === "waiting" ? 0.6 : 1
        //: How much of a book is downloaded.
        text: root.card.copy === "part" ? qsTr("%1%").arg(Math.floor(100 * root.card.copied)) : ""
        icon: {
            switch (root.card.copy) {
            case "part":
                return "";
            case "failed":
                return "warning-circle";
            default:
                return "download-simple";
            }
        }
    }

    Badge {
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: root.metrics.space3
        visible: root.card.finished === true || (root.card.unread ?? 0) > 0
        metrics: root.metrics
        text: root.card.finished ? "" : root.card.unread ?? ""
        icon: root.card.finished ? "check" : ""
    }
}
