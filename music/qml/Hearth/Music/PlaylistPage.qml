pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// A playlist and its songs.
SongsPage {
    id: root

    readonly property int place: browse.playlist ?? -1
    readonly property var playlist: music.edition, music.playlistAt(place)

    title: Words.playlist(playlist)
    about: Words.about(playlist)
    //: Said of a playlist.
    downloaded: qsTr("Downloaded")
    count: playlist.count ?? 0
    rowHeight: 104 * metrics.unit

    cover: CardPicture {
        id: picture

        metrics: root.metrics
        radius: root.metrics.radiusLarge
        address: mosaic.address

        Mosaic {
            id: mosaic

            covers: root.playlist.covers ?? []
            failed: picture.status === Image.Error
        }
    }

    delegate: SongRow {
        required property int index

        readonly property var song: (root.music.edition, root.music.song, root.music.listedAt(root.place, index))

        width: ListView.view.width
        height: root.rowHeight
        metrics: root.metrics
        focused: root.browse.spot === Browse.Song && root.browse.song === index
        cover: song.cover ?? ""
        title: song.title ?? ""
        about: [song.artist, song.album].filter(Boolean).join(" · ")
        length: song.length ?? 0
        playing: song.playing === true
        downloaded: song.downloaded === true
    }
}
