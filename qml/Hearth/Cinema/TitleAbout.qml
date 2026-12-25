import QtQuick
import Hearth.Design

// What a title is about, and who plays in it.
Column {
    id: root

    // As Browser.titleAt() or Browser.openedTitle() describes it.
    required property var title
    required property Metrics metrics

    component Line: UiText {
        width: root.width
        elide: Text.ElideRight
        metrics: root.metrics
    }

    spacing: root.metrics.space3

    // Of a series, the episode to watch next.
    Line {
        visible: text !== ""
        text: root.title.episodeName ?? ""
        font.weight: Font.Medium
        textStyle: UiText.Body
    }

    Line {
        visible: text !== ""
        text: root.title.episodeSynopsis || (root.title.synopsis ?? "")
        wrapMode: Text.WordWrap
        maximumLineCount: 3
        textStyle: UiText.Body
    }

    Line {
        visible: text !== ""
        //: %1 is the names of the main actors.
        text: root.title.actors ? qsTr("With %1").arg(root.title.actors) : ""
        color: Tokens.textSecondary
        textStyle: UiText.Caption
    }
}
