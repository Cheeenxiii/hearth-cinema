import QtQuick
import Hearth.Design

// What a title is about.
Column {
    id: root

    // As that of ItemPage.
    required property var item
    required property Metrics metrics

    component Line: UiText {
        width: root.width
        elide: Text.ElideRight
        metrics: root.metrics
    }

    spacing: root.metrics.space3

    Line {
        visible: text !== ""
        text: root.item.lead ?? ""
        font.weight: Font.Medium
        textStyle: UiText.Body
    }

    Line {
        visible: text !== ""
        text: root.item.summary ?? ""
        wrapMode: Text.WordWrap
        maximumLineCount: 3
        textStyle: UiText.Body
    }

    Line {
        visible: text !== ""
        text: root.item.credits ?? ""
        color: Tokens.textSecondary
        textStyle: UiText.Caption
    }
}
