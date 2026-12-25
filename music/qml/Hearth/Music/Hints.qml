import QtQuick
import Hearth.Design
import Hearth.Music

// What the buttons do.
HintBar {
    id: root

    required property Music music
    // There is nothing to play.
    required property bool silent

    function toggle(): string {
        return music.playing ? qsTr("Pause") : qsTr("Listen");
    }

    // What the focused element beside the cover does.
    function act(): string {
        switch (music.focus) {
        case Playing.Shuffle:
            //: Plays the songs in the order of the album again.
            return music.shuffled ? qsTr("Play in order") : qsTr("Shuffle");
        case Playing.ToPrevious:
            //: The song before.
            return qsTr("Previous");
        case Playing.ToNext:
            //: The song after.
            return qsTr("Next");
        case Playing.Repeat:
            if (music.repeating === Playing.RepeatOff)
                return qsTr("Repeat");
            //: Repeats a single song.
            return music.repeating === Playing.RepeatAll ? qsTr("Repeat one") : qsTr("Stop repeating");
        case Playing.ToWords:
        case Playing.ToQueue:
            return qsTr("Open");
        default:
            return toggle();
        }
    }

    function hint(button: int, label: string): var {
        return {
            button: button,
            label: label
        };
    }

    anchors.right: parent.right
    anchors.rightMargin: metrics.marginX
    buttonLabels: music.buttonLabels
    confirmsRight: music.confirmsRight
    hints: {
        const back = hint(HintBar.Back, qsTr("Back"));
        if (music.face === Playing.Words) {
            return [hint(HintBar.Action, qsTr("Cover")), back,
                //: Goes on from the line of the song that is chosen.
                hint(HintBar.Accept, music.onLine ? qsTr("Listen from here") : toggle())];
        }
        if (music.face === Playing.Queue) {
            if (music.upcoming === 0)
                return [back];
            return [back, hint(HintBar.Accept, music.onRemoval ? qsTr("Remove from the queue") : qsTr("Listen"))];
        }
        const quit = hint(HintBar.Back, qsTr("Quit"));
        if (silent || !music.ready)
            return [quit];
        const words = music.words.length > 0 ? [hint(HintBar.Action, qsTr("Lyrics"))] : [];
        return [...words, quit, hint(HintBar.Accept, act())];
    }
}
