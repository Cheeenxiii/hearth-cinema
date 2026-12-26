pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// All the albums, or those of an artist.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics
    required property real footHeight
    // How far down a finger left it, or -1 to open it on what has the focus.
    required property real kept
    // The place of the artist; -1 for all the albums.
    property int artist: -1

    readonly property real scrolled: grid.scrolled
    readonly property var maker: music.edition, music.artistAt(artist)

    CoverGrid {
        id: grid

        anchors.fill: parent
        footHeight: root.footHeight
        kept: root.kept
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
            downloaded: album.downloaded === true
            focused: !root.music.browse.inMenu && index === root.music.browse.focus
            onChosen: root.music.touch(Touching.Cell, index, 0)
            onHeld: root.music.hold(Touching.Cell, index, 0)
        }
    }

    // The page of the menu has its own.
    TopShade {
        visible: root.artist >= 0 && root.metrics.upright
        metrics: root.metrics
        scrolled: root.scrolled
    }

    UiText {
        // After the way back.
        x: root.metrics.marginX + (Touch.used ? 112 * root.metrics.unit : 0)
        y: root.metrics.upright ? 34 * root.metrics.unit : root.metrics.marginTop
        height: root.metrics.upright ? 88 * root.metrics.unit : 72 * root.metrics.unit
        width: parent.width - x - root.metrics.marginX
        verticalAlignment: Text.AlignVCenter
        visible: root.artist >= 0
        metrics: root.metrics
        textStyle: UiText.Title
        elide: Text.ElideRight
        text: root.maker.name ?? ""
    }
}
