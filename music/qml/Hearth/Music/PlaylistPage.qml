pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// A playlist and its songs.
SongsPage {
    id: root

    readonly property int playlistAt: browse.playlist ?? -1
    readonly property var playlist: music.edition, music.playlistAt(playlistAt)

    item: ({
            name: Words.playlist(playlist),
            facts: Words.about(playlist),
            covers: playlist.covers ?? [],
            trouble: trouble()
        })
    //: Said of a playlist.
    downloaded: qsTr("Downloaded")
    entries: playlist.count ?? 0
    lineHeight: 104 * metrics.unit

    delegate: Item {
        id: cell

        required property int index

        width: GridView.view.cellWidth
        height: GridView.view.cellHeight

        SongRow {
            readonly property var song: (root.music.edition, root.music.song, root.music.listedAt(root.playlistAt, cell.index))

            // Its words are where those of the page are.
            x: -root.metrics.rowPadding
            width: cell.GridView.view.cardWidth + 2 * root.metrics.rowPadding
            height: parent.height
            metrics: root.metrics
            focused: root.browse.spot === Browse.Song && root.browse.song === cell.index
            cover: song.cover ?? ""
            title: song.title ?? ""
            about: [song.artist, song.album].filter(Boolean).join(" · ")
            length: song.length ?? 0
            playing: song.playing === true
            downloaded: song.downloaded === true
            onChosen: root.music.touch(Touching.Song, cell.index, 0)
            onAsked: root.music.hold(Touching.Song, cell.index, 0)
        }
    }
}
