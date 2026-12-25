import QtQuick
import Hearth.Design

// What a title is: its logo or its name, and in a few words.
Column {
    id: root

    // As Browser.titleAt() or Browser.openedTitle() describes it.
    required property var title
    required property Metrics metrics
    // Without what it is about.
    property bool brief: false

    readonly property alias ready: name.ready

    function duration(minutes: int): string {
        if (minutes < 60)
            //: How long a film lasts, in minutes.
            return qsTr("%1 min").arg(minutes);
        //: How long a film lasts, in hours and minutes, such as 1h 5m.
        return qsTr("%1h %2m").arg(Math.floor(minutes / 60)).arg(minutes % 60);
    }

    component Line: UiText {
        width: root.width
        elide: Text.ElideRight
        metrics: root.metrics
    }

    spacing: root.metrics.space3

    TitleName {
        id: name

        width: root.width
        title: root.title
        logoWidth: Math.min(600 * root.metrics.unit, root.width)
        logoHeight: 150 * root.metrics.unit
        metrics: root.metrics
    }

    Line {
        visible: text !== ""
        text: [root.title.genre, root.title.year, root.title.minutes && root.duration(root.title.minutes), root.title.seasons && qsTr("%n season(s)", "", root.title.seasons)].filter(Boolean).join(" · ")
        color: Tokens.textSecondary
        textStyle: UiText.Caption
    }

    // Of a series, the episode to watch next.
    Line {
        visible: text !== "" && !root.brief
        text: root.title.episodeName ?? ""
        font.weight: Font.Medium
        textStyle: UiText.Body
    }

    Line {
        visible: text !== "" && !root.brief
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
