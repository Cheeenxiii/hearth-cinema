import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The films and the episodes that are on the console: all of them, or those of a
// series.
DownloadList {
    id: root

    required property Browser browser
    // The one whose episodes are listed; empty for all the downloads.
    required property string series

    entries: browser.downloadsEdition >= 0 ? browser.copyCount(series) : 0
    place: 0
    edition: browser.edition + browser.downloadsEdition
    covers: series === ""
    onAction: browser.copyOnAction
    describe: index => {
        const copy = browser.copyAt(series, index);
        const icon = copy.series !== undefined ? "" : copy.state === Browse.Downloaded ? "trash" : "x";
        return {
            //: The number of an episode, and its name.
            name: series !== "" && copy.number !== undefined ? qsTr("%1. %2").arg(copy.number).arg(copy.name) : copy.name,
            about: about(copy),
            picture: copy.picture,
            icon: icon,
            progress: copy.progress
        };
    }
    onLineChosen: line => browser.touch(Browse.CopyLine, 0, line)
    onActionChosen: line => browser.touch(Browse.CopyAction, 0, line)

    function size(bytes: real): string {
        return Qt.locale().formattedDataSize(bytes, 1, Locale.DataSizeSIFormat);
    }

    function about(copy: var): string {
        if (copy.series !== undefined)
            //: The episodes of a series on the disk: how many, and their size.
            return qsTr("%n episode(s), %1", "", copy.count).arg(size(copy.size));
        const words = [];
        if (series === "" && copy.season !== undefined)
            //: The season and the episode of a series.
            words.push(qsTr("S%1 E%2").arg(copy.season).arg(copy.number));
        if (copy.minutes !== undefined)
            //: How long a film or an episode lasts, in minutes.
            words.push(qsTr("%1 min").arg(copy.minutes));
        words.push(DownloadWords.progress(copy));
        return words.join(" · ");
    }

    // The list under an open series keeps the focus it had.
    Binding {
        target: root
        property: "place"
        value: root.browser.copyPlace
        when: root.browser.copiedSeries === root.series
        restoreMode: Binding.RestoreNone
    }

    // What the downloads take, and what there is left for more.
    footer: UiText {
        x: root.metrics.lineX
        visible: root.series === "" && root.entries > 0
        text: {
            const taken = root.browser.downloadsEdition >= 0 ? root.browser.copiedSize() : 0;
            //: What the downloads take on the disk, and what is left of it.
            return qsTr("%1 downloaded · %2 free").arg(root.size(taken)).arg(root.size(root.browser.freeSpace()));
        }
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Caption
    }
}
