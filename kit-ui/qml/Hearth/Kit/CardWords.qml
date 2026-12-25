import QtQuick
import Hearth.Design

// What is written under a card: its name, and something about it.
Column {
    id: root

    required property Metrics metrics
    required property string title
    property string subtitle
    // The card has the focus.
    required property bool focused
    property bool centered: false

    Line {
        text: root.title
        color: root.focused ? Tokens.textPrimary : Tokens.textSecondary
        // Two lines for a name that is alone.
        maximumLineCount: root.subtitle === "" ? 2 : 1
        wrapMode: maximumLineCount > 1 ? Text.Wrap : Text.NoWrap
    }

    Line {
        visible: root.subtitle !== ""
        text: root.subtitle
        color: Tokens.textTertiary
    }

    component Line: UiText {
        width: root.width
        metrics: root.metrics
        textStyle: UiText.Caption
        elide: Text.ElideRight
        horizontalAlignment: root.centered ? Text.AlignHCenter : Text.AlignLeft
    }
}
