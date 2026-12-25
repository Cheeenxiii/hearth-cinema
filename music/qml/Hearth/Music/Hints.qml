import QtQuick
import Hearth.Design
import Hearth.Music

// What the buttons do.
HintBar {
    id: root

    required property Music music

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

    // What the element that has the focus among what there is to play does.
    function choose(): string {
        if (music.browse.entry >= 0)
            return qsTr("Choose");
        if (music.browse.leaf !== Browse.Album)
            return qsTr("Open");
        return music.browse.spot === Browse.Shuffle ? qsTr("Shuffle") : qsTr("Listen");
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
        if (!music.onPlayer) {
            const browse = music.browse;
            const leaves = browse.entries === 0 || browse.entry >= 0 && browse.section === Browse.Home;
            const out = leaves ? hint(HintBar.Back, qsTr("Quit")) : back;
            return browse.entries === 0 ? [out] : [out, hint(HintBar.Accept, choose())];
        }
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
        const words = music.words.length > 0 ? [hint(HintBar.Action, qsTr("Lyrics"))] : [];
        return [...words, back, hint(HintBar.Accept, act())];
    }
}
