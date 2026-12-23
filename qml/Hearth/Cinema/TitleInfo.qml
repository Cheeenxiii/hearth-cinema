import QtQuick
import Hearth.Design

// What a title is: its logo or its name, and in a few words.
Column {
    id: root

    // As Browser.titleAt() describes it.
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

    Image {
        id: logo

        readonly property real maxWidth: 600 * root.metrics.unit

        width: maxWidth
        height: 150 * root.metrics.unit
        visible: status === Image.Ready
        source: root.title.logo && maxWidth > 0 ? root.title.logo + Math.ceil(maxWidth * Screen.devicePixelRatio) : ""
        fillMode: Image.PreserveAspectFit
        horizontalAlignment: Image.AlignLeft
        verticalAlignment: Image.AlignBottom
    }

    Line {
        // Not for the time that the logo takes.
        visible: logo.status === Image.Null || logo.status === Image.Error
        text: root.title.name ?? ""
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        font.pixelSize: root.metrics.displaySize
        lineHeight: root.metrics.displayLine
    }

    Line {
        visible: text !== ""
        text: [root.title.genre, root.title.year, root.title.minutes && root.duration(root.title.minutes)].filter(Boolean).join(" · ")
        color: Tokens.textSecondary
        font.pixelSize: root.metrics.captionSize
        lineHeight: root.metrics.captionLine
    }

    Line {
        visible: text !== ""
        text: root.title.synopsis ?? ""
        wrapMode: Text.WordWrap
        maximumLineCount: 3
        font.pixelSize: root.metrics.bodySize
        lineHeight: root.metrics.bodyLine
    }
}
