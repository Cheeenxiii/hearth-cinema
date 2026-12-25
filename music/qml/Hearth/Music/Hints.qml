import QtQuick
import Hearth.Design
import Hearth.Music

// What the buttons do.
HintBar {
    id: root

    required property Music music

    readonly property bool onMenu: music.browse.leaf === Browse.Nothing && music.browse.inMenu === true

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
        if (onMenu || music.browse.pages === 0 || music.browse.leaf === Browse.Settings)
            return qsTr("Choose");
        if (music.browse.leaf !== Browse.Album)
            return qsTr("Open");
        return music.browse.spot === Browse.Shuffle ? qsTr("Shuffle") : qsTr("Listen");
    }

    // Where the listener goes from there.
    function leave(): string {
        const browse = music.browse;
        if (browse.leaf !== Browse.Nothing)
            return qsTr("Back");
        if (browse.section === Browse.Home && (onMenu || browse.pages === 0))
            return qsTr("Quit");
        if (onMenu)
            return qsTr("Home");
        //: The bar at the top of the pages.
        return qsTr("Menu");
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
        if (music.typing) {
            // The accents of a letter close first.
            return [music.textEntry.variants.length > 0 ? back : hint(HintBar.Back, qsTr("Cancel"))];
        }
        if (!music.onPlayer) {
            const browse = music.browse;
            const waits = browse.pages === 0 && !onMenu && (music.awaitingServer || !music.ready);
            const out = hint(HintBar.Back, leave());
            return waits ? [out] : [out, hint(HintBar.Accept, choose())];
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
