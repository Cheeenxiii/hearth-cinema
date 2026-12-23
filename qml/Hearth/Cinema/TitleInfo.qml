import QtQuick
import Hearth.Design

// What a title is: its logo or its name, and in a few words.
Column {
    id: root

    // As Browser.titleAt() or Browser.openedTitle() describes it.
    required property var title
    required property Metrics metrics

    function duration(minutes: int): string {
        if (minutes < 60)
            //: How long a film lasts, in minutes.
            return qsTr("%1 min").arg(minutes);
        //: How long a film lasts, in hours and minutes, such as 1h 5m.
        return qsTr("%1h %2m").arg(Math.floor(minutes / 60)).arg(minutes % 60);
    }

    component Line: Text {
        width: root.width
        textFormat: Text.PlainText
        elide: Text.ElideRight
        color: Tokens.textPrimary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        lineHeightMode: Text.FixedHeight
    }

    spacing: root.metrics.space3

    TitleName {
        width: root.width
        title: root.title
        logoWidth: 600 * root.metrics.unit
        logoHeight: 150 * root.metrics.unit
        metrics: root.metrics
    }

    Line {
        visible: text !== ""
        text: [root.title.genre, root.title.year, root.title.minutes && root.duration(root.title.minutes), root.title.seasons && qsTr("%n season(s)", "", root.title.seasons)].filter(Boolean).join(" · ")
        color: Tokens.textSecondary
        font.pixelSize: root.metrics.captionSize
        lineHeight: root.metrics.captionLine
    }

    // Of a series, the episode to watch next.
    Line {
        visible: text !== ""
        text: root.title.episodeName ?? ""
        font.weight: Font.Medium
        font.pixelSize: root.metrics.bodySize
        lineHeight: root.metrics.bodyLine
    }

    Line {
        visible: text !== ""
        text: root.title.episodeSynopsis || (root.title.synopsis ?? "")
        wrapMode: Text.WordWrap
        maximumLineCount: 3
        font.pixelSize: root.metrics.bodySize
        lineHeight: root.metrics.bodyLine
    }
}
