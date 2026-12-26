pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Music

// All the artists.
CoverGrid {
    id: root

    entries: music.browse.artists
    place: music.browse.focus

    delegate: CoverCard {
        required property int index

        readonly property var artist: root.music.edition, root.music.artistAt(index)

        width: root.cardWidth
        metrics: root.metrics
        round: true
        cover: artist.cover ?? ""
        title: artist.name ?? ""
        //: How many albums an artist has.
        subtitle: artist.count > 0 ? qsTr("%n album(s)", "", artist.count) : ""
        downloaded: artist.downloaded === true
        focused: !root.music.browse.inMenu && index === root.music.browse.focus
        onChosen: root.music.touch(Touching.Cell, index, 0)
        onHeld: root.music.hold(Touching.Cell, index, 0)
    }
}
