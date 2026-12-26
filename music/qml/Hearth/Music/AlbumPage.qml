pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// An album and its songs.
SongsPage {
    id: root

    readonly property int place: browse.album ?? -1
    readonly property var album: music.edition, music.albumAt(place)

    title: Words.title(album)
    about: Words.about(album)
    //: Said of an album.
    downloaded: qsTr("Downloaded")
    count: album.count ?? 0

    cover: Cover {
        metrics: root.metrics
        cover: root.album.cover ?? ""
    }

    delegate: RowFrame {
        id: row

        required property int index

        readonly property var song: (root.music.edition, root.music.song, root.music.songOf(root.place, index))

        width: ListView.view.width
        height: Math.max(implicitHeight, root.rowHeight)
        metrics: root.metrics
        leadingWidth: root.metrics.iconRow
        textHeight: names.height
        focused: root.browse.spot === Browse.Song && root.browse.song === index && !Touch.used

        Tap {
            onTapped: root.music.touch(Touching.Song, row.index, 0)
            onLongPressed: root.music.hold(Touching.Song, row.index, 0)
        }

        Icon {
            anchors.left: parent.left
            anchors.leftMargin: root.metrics.rowPadding
            anchors.verticalCenter: parent.verticalCenter
            visible: row.song.playing === true
            name: "speaker-high"
            size: root.metrics.iconRow
            color: Tokens.textPrimary
        }

        UiText {
            anchors.left: parent.left
            anchors.leftMargin: root.metrics.rowPadding
            anchors.verticalCenter: parent.verticalCenter
            visible: row.song.playing !== true
            metrics: root.metrics
            color: Tokens.textTertiary
            text: row.song.number ?? ""
        }

        Column {
            id: names

            anchors.left: parent.left
            anchors.leftMargin: row.contentX
            anchors.right: mark.visible ? mark.left : length.left
            anchors.rightMargin: root.metrics.space4
            anchors.verticalCenter: parent.verticalCenter

            UiText {
                width: parent.width
                metrics: root.metrics
                elide: Text.ElideRight
                text: row.song.title ?? ""
            }

            UiText {
                width: parent.width
                visible: text !== ""
                metrics: root.metrics
                textStyle: UiText.Caption
                color: Tokens.textSecondary
                elide: Text.ElideRight
                text: row.song.artist ?? ""
            }
        }

        Icon {
            id: mark

            anchors.right: length.left
            anchors.rightMargin: root.metrics.space3
            anchors.verticalCenter: parent.verticalCenter
            visible: row.song.downloaded === true
            name: "download-simple"
            size: root.metrics.chevronSize
            color: Tokens.textSecondary
        }

        UiText {
            id: length

            anchors.right: more.left
            anchors.rightMargin: more.visible ? 0 : root.metrics.rowPadding
            anchors.verticalCenter: parent.verticalCenter
            metrics: root.metrics
            textStyle: UiText.Label
            color: Tokens.textSecondary
            text: row.song.length > 0 ? Clock.time(row.song.length) : ""
            font.features: ({
                    "tnum": 1
                })
        }

        MoreButton {
            id: more

            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            metrics: root.metrics
            onChosen: root.music.hold(Touching.Song, row.index, 0)
        }
    }
}
