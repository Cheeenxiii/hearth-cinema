pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Music

// All the albums, or those of an artist.
Item {
    id: root

    required property Music music
    required property Metrics metrics
    // The place of the artist; -1 for all the albums.
    property int artist: -1

    readonly property var maker: music.edition, music.artistAt(artist)

    UiText {
        x: root.metrics.marginX
        y: root.metrics.marginTop
        width: parent.width - 2 * x
        visible: root.artist >= 0
        metrics: root.metrics
        textStyle: UiText.Title
        elide: Text.ElideRight
        text: root.maker.name ?? ""
    }

    CoverGrid {
        id: grid

        anchors.fill: parent
        anchors.topMargin: 110 * root.metrics.unit
        // Above the hints.
        anchors.bottomMargin: 110 * root.metrics.unit
        music: root.music
        metrics: root.metrics
        entries: root.artist >= 0 ? root.maker.count ?? 0 : root.music.browse.albums
        place: root.music.browse.focus

        delegate: CoverCard {
            required property int index

            readonly property var album: root.music.edition, root.artist >= 0 ? root.music.albumOf(root.artist, index) : root.music.albumAt(index)

            width: grid.cardWidth
            metrics: root.metrics
            cover: album.cover ?? ""
            title: Words.title(album)
            subtitle: root.artist >= 0 ? album.year ?? "" : Words.artist(album)
            focused: root.music.browse.entry < 0 && index === root.music.browse.focus
        }
    }
}
