import QtQuick
import Hearth.Design

// What a channel shows, in a few words.
Column {
    id: root

    // As Browser.programmeAt() and Browser.channelAt() describe them.
    required property var programme
    required property var channel
    // The programme may be known soon.
    required property bool pending
    required property Metrics metrics

    function time(moment: real): string {
        return new Date(moment).toLocaleTimeString(Qt.locale(), Locale.ShortFormat);
    }

    component Line: UiText {
        width: root.width
        elide: Text.ElideRight
        metrics: root.metrics
    }

    spacing: root.metrics.space3

    Line {
        text: {
            if (root.programme.name !== undefined)
                return root.programme.name;
            return root.pending ? "" : (root.channel.name ?? "");
        }
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        textStyle: UiText.Title
    }

    Line {
        visible: root.programme.name !== undefined
        text: {
            if (!visible)
                return "";
            //: When a programme of the television starts and ends, such as 20:50 – 22:30.
            const times = qsTr("%1 – %2").arg(root.time(root.programme.start)).arg(root.time(root.programme.end));
            return [root.channel.name, times].join(" · ");
        }
        color: Tokens.textSecondary
        textStyle: UiText.Caption
    }

    Line {
        visible: text !== ""
        text: root.programme.episode ?? ""
        font.weight: Font.Medium
        textStyle: UiText.Body
    }

    Line {
        visible: text !== ""
        text: root.programme.synopsis ?? ""
        wrapMode: Text.WordWrap
        maximumLineCount: 3
        textStyle: UiText.Body
    }
}
