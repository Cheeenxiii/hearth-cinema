import QtQuick
import Hearth.Design
import Hearth.Kit

// A line of the list of the voices or of the subtitles; the one that plays has
// a check mark.
Rectangle {
    id: root

    // As `Player.listRowAt` describes it.
    required property var track
    required property bool subtitles
    required property bool focused
    required property Metrics metrics

    readonly property bool isTrack: track.channels !== undefined
    readonly property color ink: {
        if (focused)
            return Tokens.textOnFocus;
        return track.current ? Tokens.textPrimary : Tokens.textSecondary;
    }

    signal tapped

    radius: height / 2
    color: focused ? Tokens.focusFill : "transparent"

    Tap {
        onTapped: root.tapped()
    }

    function capitalized(text: string): string {
        return text.charAt(0).toLocaleUpperCase() + text.slice(1);
    }

    function name(): string {
        if (track.allLanguages)
            return qsTr("All languages");
        if (track.clearVoices)
            //: Raises the voices over the music and the noises, and softens the loud scenes, as to watch in the evening.
            return qsTr("Clearer voices");
        if (track.second)
            //: Opens the list of the subtitles that can show at the top of the picture, with the others at the bottom, for two viewers who read different languages.
            return qsTr("Second language");
        if (track.noSecond)
            //: Only one language of subtitles is shown.
            return qsTr("No second language");
        if (!isTrack)
            //: No subtitles are shown.
            return qsTr("Off");
        const language = track.language ?? qsTr("Unknown language");
        //: The voices in which the film was made; %1 is their language, written as in the middle of a sentence.
        const spoken = track.original && !subtitles ? qsTr("Original: %1").arg(language) : language;
        const parts = [spoken];
        if (track.impaired)
            //: After the language: subtitles that also describe what is heard, and voices that also tell what is seen.
            parts.push(subtitles ? qsTr("for the hard of hearing") : qsTr("audio description"));
        if (track.commentary)
            //: Voices or subtitles where the makers of the film comment on it.
            parts.push(qsTr("commentary"));
        if (track.title)
            parts.push(track.title);
        return capitalized(parts.join(", "));
    }

    function detail(): string {
        if (track.clearVoices)
            //: The voices are clearer.
            return track.chosen ? qsTr("On") : "";
        if (track.second)
            return track.chosen ? capitalized(track.language ?? qsTr("Unknown language")) : "";
        switch (track.channels) {
        case 1:
            //: The sound has one channel.
            return qsTr("Mono");
        case 2:
            return qsTr("Stereo");
        case 6:
            return "5.1";
        case 8:
            return "7.1";
        default:
            return "";
        }
    }

    Icon {
        x: 24 * root.metrics.unit
        anchors.verticalCenter: parent.verticalCenter
        visible: root.track.current ?? false
        name: "check"
        size: 32 * root.metrics.unit
        color: root.ink
    }

    UiText {
        id: label

        anchors.left: parent.left
        anchors.leftMargin: 76 * root.metrics.unit
        anchors.right: detail.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        text: root.name()
        elide: Text.ElideRight
        color: root.ink
        metrics: root.metrics
        textStyle: UiText.Body
    }

    UiText {
        id: detail

        anchors.right: parent.right
        anchors.rightMargin: 28 * root.metrics.unit
        anchors.verticalCenter: parent.verticalCenter
        text: root.detail()
        color: root.ink
        metrics: root.metrics
        textStyle: UiText.Caption
    }
}
