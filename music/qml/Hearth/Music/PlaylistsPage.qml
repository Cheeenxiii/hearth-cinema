pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Music

// All the playlists.
CoverGrid {
    id: root

    entries: music.browse.playlists
    place: music.browse.focus

    delegate: CoverCard {
        required property int index

        readonly property var playlist: root.music.edition, root.music.playlistAt(index)

        width: root.cardWidth
        metrics: root.metrics
        covers: playlist.covers ?? []
        title: Words.playlist(playlist)
        subtitle: Words.songs(playlist.count ?? 0)
        downloaded: playlist.downloaded === true
        focused: !root.music.browse.inMenu && index === root.music.browse.focus
        onChosen: root.music.touch(Touching.Cell, index, 0)
        onHeld: root.music.hold(Touching.Cell, index, 0)
    }
}
